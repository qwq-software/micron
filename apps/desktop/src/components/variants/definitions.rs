//! Set-wide edits validate every resulting combination before touching the document.
use super::*;

pub(super) fn serialize(fields: &Values) -> String {
    fields
        .iter()
        .map(|(name, value)| format!("{name}={value}"))
        .collect::<Vec<_>>()
        .join(", ")
}

pub(super) fn infer(names: &[String]) -> Result<(String, Vec<Values>), &'static str> {
    let mut title = "Component set".to_owned();
    let fields = if names.iter().any(|name| name.contains('=')) {
        names
            .iter()
            .map(|s| parse(s))
            .collect::<Option<Vec<_>>>()
            .ok_or("Inconsistent variant properties")?
    } else {
        let paths = names
            .iter()
            .map(|s| s.split('/').map(str::trim).collect::<Vec<_>>())
            .collect::<Vec<_>>();
        let first = paths.first().ok_or("Inconsistent variant properties")?;
        if first.len() > 1
            && paths.iter().all(|p| {
                p.len() == first.len()
                    && p[0] == first[0]
                    && p.iter().all(|s| !s.is_empty() && !s.contains(','))
            })
        {
            title = first[0].to_owned();
            paths
                .iter()
                .map(|path| {
                    path.iter()
                        .enumerate()
                        .skip(1)
                        .map(|(n, s)| (format!("Property {n}"), s.to_string()))
                        .collect()
                })
                .collect()
        } else {
            names
                .iter()
                .enumerate()
                .map(|(k, name)| {
                    vec![(
                        "State".into(),
                        if name.trim().is_empty() {
                            (k + 1).to_string()
                        } else {
                            name.trim().replace(',', " / ")
                        },
                    )]
                })
                .collect()
        }
    };
    if let Some(error) = combination_problem(&fields) {
        return Err(error);
    }
    Ok((title, fields))
}

// Duplicate through the normal subtree path so nested parent and prototype
// references are remapped, and one undo removes the complete new variant.
pub(super) fn duplicate(ed: Editor, root: usize, id: usize) {
    let member = ed.get(id);
    if ed.ids() != [id]
        || member.parent != Some(root)
        || member.locked
        || ed.ancestors_match(id, |_, p| p.locked || p.instance)
        || default_member(ed, root).is_none()
    {
        return;
    }
    let Some(mut fields) = parse(&member.name) else {
        return;
    };
    let axis = fields
        .iter()
        .position(|(_, v)| boolean(v).is_none())
        .unwrap_or(0);
    let siblings = ed.children_of(root);
    let Some(bounds) = ed.bounds(&siblings) else {
        return;
    };
    let used = ed.layers.with(|ls| {
        siblings
            .iter()
            .filter_map(|&j| {
                parse(&ls[j].name)?
                    .into_iter()
                    .find(|p| p.0 == fields[axis].0)
                    .map(|p| p.1)
            })
            .collect::<std::collections::HashSet<_>>()
    });
    let mut index = 2;
    while used.contains(&format!("Variant {index}")) {
        index += 1;
    }
    fields[axis].1 = format!("Variant {index}");
    let set = ed.get(root);
    let x = bounds.x + bounds.w + 24;
    let width = (x + member.w + 16 - set.x).max(set.w);
    if width > 100000
        || ed.layers.with(Vec::len) + ed.branch().len() > micron_document::document::MAX_LAYERS
    {
        ed.notify("Too many layers");
        return;
    }
    batch(|| {
        ed.duplicate_at((x - member.x, 0));
        let Some(copy) = ed.selected.get().filter(|&j| j != id) else {
            return;
        };
        ed.layers.update(|ls| {
            ls[copy].name = serialize(&fields);
            if !set.style.container {
                ls[root].w = width;
            }
        });
        ed.relayout(None);
    });
}

enum Change<'a> {
    Add(&'a str),
    Rename(&'a str, &'a str),
    Value(usize, &'a str, &'a str),
    Remove(&'a str),
    First(&'a str),
    Shift(&'a str, bool),
    RenameValue(&'a str, &'a str, &'a str),
}
fn plan(
    mut all: Vec<(usize, Values)>,
    change: Change<'_>,
) -> Result<Vec<(usize, String)>, &'static str> {
    let invalid = "Invalid variant property";
    let checked = |s: &str| {
        let s = s.trim();
        if s.is_empty() || s.contains([',', '=']) || s.chars().count() > 100 {
            Err(invalid)
        } else {
            Ok(s.to_owned())
        }
    };
    for (id, fields) in &mut all {
        match change {
            Change::Add(key) => fields.push((checked(key)?, "Default".into())),
            Change::Rename(key, next) => {
                fields.iter_mut().find(|p| p.0 == key).ok_or(invalid)?.0 = checked(next)?
            }
            Change::Value(j, key, next) if j == *id => {
                fields.iter_mut().find(|p| p.0 == key).ok_or(invalid)?.1 = checked(next)?
            }
            Change::Value(..) => (),
            Change::Shift(key, down) => {
                let at = fields.iter().position(|p| p.0 == key).ok_or(invalid)?;
                let next = if down {
                    (at + 1).min(fields.len() - 1)
                } else {
                    at.saturating_sub(1)
                };
                fields.swap(at, next);
            }
            Change::RenameValue(key, old, new) => {
                let field = fields.iter_mut().find(|p| p.0 == key).ok_or(invalid)?;
                if field.1 == old {
                    field.1 = checked(new)?;
                }
            }
            Change::First(key) => {
                let at = fields.iter().position(|p| p.0 == key).ok_or(invalid)?;
                let field = fields.remove(at);
                fields.insert(0, field);
            }
            Change::Remove(key) => fields.retain(|p| p.0 != key),
        }
        if fields.is_empty() || parse(&serialize(fields)).is_none() {
            return Err("Inconsistent variant properties");
        }
    }
    if let Some(problem) = combination_problem(all.iter().map(|v| &v.1)) {
        return Err(problem);
    }
    Ok(all.into_iter().map(|(j, v)| (j, serialize(&v))).collect())
}
fn apply(ed: Editor, root: usize, change: Change<'_>) {
    if default_member(ed, root).is_none()
        || ed.get(root).locked
        || ed.ancestors_match(root, |_, l| l.locked)
    {
        return;
    }
    let Some(mut members) = ed.layers.with(|ls| {
        ed.order.with(|order| {
            order
                .iter()
                .copied()
                .filter(|&i| ls[i].parent == Some(root))
                .map(|i| Some((i, parse(&ls[i].name)?)))
                .collect::<Option<Vec<_>>>()
        })
    }) else {
        return;
    };
    // Different members can serialize identical axes in different orders.
    // The inspector follows the default member, so reorder against its axes.
    if matches!(change, Change::Shift(..) | Change::First(_))
        && let Some(default) = default_member(ed, root)
        && let Some((_, fields)) = members.iter().find(|(id, _)| *id == default)
    {
        let order: std::collections::HashMap<_, _> = fields
            .iter()
            .enumerate()
            .map(|(n, (key, _))| (key.clone(), n))
            .collect();
        for (_, values) in &mut members {
            values.sort_by_key(|(key, _)| order.get(key).copied().unwrap_or(usize::MAX));
        }
    }
    let mut edits = match plan(members, change) {
        Ok(e) => e,
        Err(msg) => {
            ed.popup.set(msg);
            return;
        }
    };
    edits.retain(|(j, s)| ed.layers.with(|ls| ls[*j].name != *s));
    if edits.is_empty() || edits.iter().any(|(j, _)| ed.get(*j).locked) {
        return;
    }
    ed.checkpoint();
    ed.layers.update(|ls| {
        let mut updated = std::collections::HashMap::new();
        for (j, name) in edits {
            updated.insert(j, format!("{} instance", ls[j].name));
            ls[j].name = name;
        }
        for j in 0..ls.len() {
            if let Some(src) = ls[j].source
                && updated.get(&src) == Some(&ls[j].name)
            {
                ls[j].name = format!("{} instance", ls[src].name);
            }
        }
    });
}
fn entry(
    id: &str,
    placeholder: &'static str,
    initial: String,
    submit: impl Fn(&str) + 'static,
) -> View {
    crate::properties::field().child(
        input()
            .test_id(id)
            .flex_1()
            .text_size(px(11.))
            .text_color(rgb(tone(INK)))
            .select_text_on_focus(true)
            .placeholder(tr(placeholder))
            .default_value(initial)
            .on_submit(submit),
    )
}
pub(super) fn add(ed: Editor, root: usize) -> View {
    let open = signal(false);
    view()
        .gap(px(4.))
        .child(
            row()
                .h(px(24.))
                .test_id("Add variant property")
                .on_press(move || open.update(|v| *v = !*v))
                .child(bold("Properties"))
                .child(spacer())
                .child(dynamic(move || {
                    icon(
                        if open.get() {
                            glyph!("minus")
                        } else {
                            glyph!("plus")
                        },
                        16.,
                        MUTED,
                    )
                })),
        )
        .child(when(
            move || open.get(),
            move || {
                entry("new-axis", "Property name", String::new(), move |s| {
                    apply(ed, root, Change::Add(s))
                })
            },
        ))
}
pub(super) fn controls(
    ed: Editor,
    root: usize,
    source: usize,
    key: String,
    current: String,
) -> View {
    if source != root {
        return entry("axis-value", "Property value", current, move |s| {
            apply(ed, root, Change::Value(source, &key, s))
        });
    }
    let old = key.clone();
    let first = key.clone();
    let up = key.clone();
    let down = key.clone();
    let mut seen = std::collections::HashSet::new();
    let values = ed
        .children_of(root)
        .into_iter()
        .filter_map(|id| {
            parse(&ed.get(id).name)?
                .into_iter()
                .find(|v| v.0 == key)
                .map(|v| v.1)
        })
        .filter(|v| seen.insert(v.clone()))
        .collect::<Vec<_>>();
    let axis = key.clone();
    view()
        .gap(px(4.))
        .child(entry("axis-name", "Property name", key.clone(), move |s| {
            apply(ed, root, Change::Rename(&old, s))
        }))
        .child(
            row()
                .gap(px(6.))
                .child(
                    button()
                        .test_id("Move property up")
                        .on_press(move || apply(ed, root, Change::Shift(&up, false)))
                        .child(label("↑")),
                )
                .child(
                    button()
                        .test_id("Move property down")
                        .on_press(move || apply(ed, root, Change::Shift(&down, true)))
                        .child(label("↓")),
                )
                .child(
                    button()
                        .test_id("Move property first")
                        .h(px(24.))
                        .on_press(move || apply(ed, root, Change::First(&first)))
                        .child(label("Move property first")),
                ),
        )
        .child(
            button()
                .test_id("Remove property")
                .h(px(24.))
                .on_press(move || apply(ed, root, Change::Remove(&key)))
                .child(label("Remove property")),
        )
        .child(label("Rename values"))
        .children(values.into_iter().enumerate().map(move |(n, value)| {
            let axis = axis.clone();
            entry(
                &format!("rename-option-{n}"),
                "Property value",
                value.clone(),
                move |s| apply(ed, root, Change::RenameValue(&axis, &value, s)),
            )
        }))
        .child(divider())
}
#[test]
fn slash_groups_and_transactional_changes() {
    let (name, fields) = infer(&["Button / S / On".into(), "Button / S / Off".into()]).unwrap();
    assert_eq!(name, "Button");
    let all: Vec<_> = fields.into_iter().enumerate().collect();
    assert!(
        plan(all.clone(), Change::Shift("Property 2", false)).unwrap()[0]
            .1
            .starts_with("Property 2=")
    );
    assert!(
        plan(all.clone(), Change::RenameValue("Property 1", "S", "Small"))
            .unwrap()
            .iter()
            .all(|(_, name)| name.contains("=Small"))
    );
    assert!(plan(all.clone(), Change::RenameValue("Property 2", "Off", "On")).is_err());
    assert!(plan(all.clone(), Change::Remove("Property 2")).is_err());
    assert!(plan(all.clone(), Change::Value(1, "Property 2", "On")).is_err());
    assert!(plan(all.clone(), Change::Rename("Property 2", "Property 1")).is_err());
    assert!(
        plan(all.clone(), Change::Add("Theme")).unwrap()[0]
            .1
            .ends_with("Theme=Default")
    );
    assert_eq!(
        plan(all, Change::Rename("Property 2", "Active")).unwrap()[1].1,
        "Property 1=S, Active=Off"
    );
}
