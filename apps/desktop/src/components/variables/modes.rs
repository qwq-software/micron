use super::*;

pub(super) fn theme_action(ed: Editor, mode: &'static str, title: &'static str) -> View {
    button()
        .test_id(title)
        .h(px(24.))
        .px(px(10.))
        .on_press(move || theme(ed, mode))
        .child(label(title))
}
fn theme(ed: Editor, mode: &str) {
    let Some(selected) = active(ed) else { return };
    let vars = ed.vars.get();
    // Build the two lookups once. Keep the first match for duplicate names.
    use std::collections::HashMap;
    let mut sources = HashMap::new();
    let mut targets = HashMap::new();
    for var in vars
        .iter()
        .filter(|v| v.collection == selected && v.property() == "Fill")
    {
        sources.insert(var.id, var.name.as_str());
        if var.group == mode {
            targets.entry(var.name.as_str()).or_insert(var);
        }
    }
    let changes = ed.layers.with(|ls| {
        ed.order.with(|order| {
            order
                .iter()
                .filter_map(|&i| {
                    let id = ls.get(i)?.bindings.get("Fill")?;
                    let name = sources.get(id)?;
                    let target = *targets.get(*name)?;
                    (target.id != *id).then_some((i, target))
                })
                .collect::<Vec<_>>()
        })
    });
    if changes.is_empty() {
        return;
    }
    ed.checkpoint();
    ed.layers.update(|ls| {
        for (i, v) in changes {
            let mode = ed
                .backgrounds
                .with(|pages| inherited_mode(ls, pages, i).map(str::to_owned));
            v.write(&mut ls[i], mode.as_deref());
            ls[i].bindings.insert("Fill".into(), v.id);
        }
    });
    ed.relayout(None)
}
#[test]
fn alias_links_and_cycles() {
    let mut vars = defaults();
    vars[1].alias = Some(vars[0].id);
    vars[2].alias = Some(vars[1].id);
    assert!(resolve(&mut vars));
    assert_eq!(vars[0].value, vars[2].value);
    vars[0].alias = Some(vars[2].id);
    assert!(!resolve(&mut vars))
}

pub(crate) fn activate(vs: &mut [Variable], name: &str, new: bool) -> bool {
    if vs.is_empty() || name.trim().is_empty() || name.len() > 64 {
        return false;
    }
    let current = vs[0]
        .modes
        .as_ref()
        .map_or("Default", |m| m.active.as_str());
    if current == name {
        return false;
    }
    let exists = vs[0]
        .modes
        .as_ref()
        .is_some_and(|m| m.other.contains_key(name));
    if new == exists || new && vs[0].modes.as_ref().is_some_and(|m| m.other.len() >= 15) {
        return false;
    }
    for v in vs.iter_mut() {
        let modes = v.modes.get_or_insert_with(|| document::Modes {
            active: "Default".into(),
            other: Default::default(),
        });
        modes.other.insert(
            std::mem::replace(&mut modes.active, name.to_owned()),
            (v.value.clone(), v.alias),
        );
        if !new {
            let Some((value, alias)) = modes.other.remove(name) else {
                return false;
            };
            v.value = value;
            v.alias = alias;
        }
    }
    resolve(vs) && document::valid_variables(vs)
}
fn switch_mode(ed: Editor, name: &str, create: bool) {
    let mut vars = ed.vars.get();
    if !activate(&mut vars, name.trim(), create) {
        return;
    }
    ed.checkpoint();
    ed.vars.set(vars);
    ed.relayout(None);
}
fn pin_mode(ed: Editor, name: Option<&str>) {
    let ids = ed.ids();
    if !ed.layers.with(|ls| {
        ids.iter()
            .any(|&i| !ls[i].locked && ls[i].variable_mode.as_deref() != name)
    }) {
        return;
    }
    ed.checkpoint();
    ed.layers.update(|ls| {
        for i in ids {
            if !ls[i].locked {
                ls[i].variable_mode = name.map(str::to_owned)
            }
        }
    });
    ed.relayout(None);
}
pub(super) fn selection_modes(ed: Editor) -> AnyElement {
    dynamic(move || {
        let ids = ed.ids();
        let Some(m) = ed.vars.with(|vs| vs.first().and_then(|v| v.modes.clone())) else {
            return view();
        };
        if ids.is_empty() {
            return view();
        }
        let selected = ed.layers.with(|ls| {
            ids.iter()
                .filter(|&&i| !ls[i].locked)
                .map(|&i| ls[i].variable_mode.clone())
                .collect::<std::collections::BTreeSet<_>>()
        });
        if selected.is_empty() {
            return view();
        }
        let mut bar = row()
            .test_id("selection-modes")
            .px(px(16.))
            .pb(px(8.))
            .gap(px(6.))
            .flex_wrap()
            .child(bold("Selection"));
        for key in std::iter::once(None).chain(
            std::iter::once(m.active)
                .chain(m.other.into_keys())
                .map(Some),
        ) {
            let active = selected.len() == 1 && selected.contains(&key);
            let label = key.as_deref().unwrap_or_else(|| tr("Inherit"));
            let id = key
                .as_ref()
                .map_or_else(|| "inherit-mode".to_string(), |v| format!("pin-mode-{v}"));
            let title = text(label.to_string())
                .text_size(px(11.))
                .number_of_lines(1)
                .text_color(rgb(if active { BLUE } else { tone(INK) }));
            bar = bar.child(
                button()
                    .test_id(&id)
                    .h(px(24.))
                    .px(px(8.))
                    .when(active, |v| v.bg(rgb(tone(SELECT))))
                    .on_press(move || pin_mode(ed, key.as_deref()))
                    .child(title),
            );
        }
        bar
    })
}
pub(super) fn modes_bar(ed: Editor) -> AnyElement {
    dynamic(move || {
        let current = ed.vars.with(|vs| vs.first().and_then(|v| v.modes.clone()));
        let name = current
            .as_ref()
            .map_or("Default".to_string(), |m| m.active.clone());
        let other = current.map(|m| m.other).unwrap_or_default();
        let input_name = signal(String::new());
        let mut bar = row()
            .px(px(16.))
            .py(px(8.))
            .gap(px(8.))
            .flex_wrap()
            .child(bold("Modes"))
            .child(
                row()
                    .px(px(8.))
                    .h(px(24.))
                    .rounded(px(5.))
                    .bg(rgb(tone(SELECT)))
                    .child(text(name).text_size(px(11.)).text_color(rgb(BLUE))),
            );
        for mode in other.into_keys() {
            let key = mode.clone();
            bar = bar.child(
                button()
                    .test_id(&format!("mode-{mode}"))
                    .h(px(24.))
                    .px(px(7.))
                    .on_press(move || switch_mode(ed, &key, false))
                    .child(text(mode).text_size(px(11.)).text_color(rgb(tone(INK)))),
            )
        }
        bar.child(
            outline()
                .h(px(24.))
                .px(px(6.))
                .child(
                    input()
                        .test_id("mode-name")
                        .placeholder(tr("New mode"))
                        .w(px(94.))
                        .text_size(px(11.))
                        .text_color(rgb(tone(INK)))
                        .on_change(move |v: &str| input_name.set(v.to_owned()))
                        .on_submit(move |v: &str| switch_mode(ed, v, true)),
                )
                .child(
                    button()
                        .test_id("create-mode")
                        .on_press(move || switch_mode(ed, &input_name.get(), true))
                        .child(icon(glyph!("plus"), 14., INK)),
                ),
        )
    })
}

#[test]
fn modes_keep_values_and_aliases_independent() {
    let mut vars = defaults();
    assert!(activate(&mut vars, "Compact", true));
    vars[1].alias = Some(vars[0].id);
    vars[0].value = "9".into();
    assert!(resolve(&mut vars));
    assert!(activate(&mut vars, "Default", false));
    assert_eq!(vars[1].alias, None);
    assert_eq!(vars[0].value, "4");
    assert!(activate(&mut vars, "Compact", false));
    assert_eq!(vars[1].value, "9");
    vars[0]
        .modes
        .as_mut()
        .unwrap()
        .other
        .get_mut("Default")
        .unwrap()
        .1 = Some(vars[0].id);
    assert!(!document::valid_variables(&vars));
}

#[test]
fn scoped_modes_follow_nested_frames_aliases_and_reparenting() {
    let mut doc = commands::Document::blank();
    let mut vars = defaults();
    vars[1].alias = Some(vars[0].id);
    assert!(resolve(&mut vars));
    assert!(activate(&mut vars, "Compact", true));
    vars[0].value = "9".into();
    assert!(resolve(&mut vars));
    assert!(activate(&mut vars, "Default", false));
    doc.variables = vars;
    for (i, parent) in [None, None, Some(1), Some(2), Some(0)]
        .into_iter()
        .enumerate()
    {
        let mut layer = Layer::new("Frame", 0);
        layer.kind = if i < 3 { 1 } else { 2 };
        layer.parent = parent;
        if i >= 3 {
            layer.bindings.insert("Radius".into(), doc.variables[1].id);
        }
        doc.layers.push(layer);
        doc.order.push(i);
    }
    let ls = &mut doc.layers;
    ls[1].variable_mode = Some("Compact".into());
    scoped_values(ls, &doc.variables, &doc.backgrounds);
    assert_eq!((ls[3].radius, ls[4].radius), (9, 4));
    ls[2].variable_mode = Some("Default".into());
    assert!(activate(&mut doc.variables, "Compact", false));
    scoped_values(ls, &doc.variables, &doc.backgrounds);
    assert_eq!((ls[3].radius, ls[4].radius), (4, 9));
    ls[2].variable_mode = None;
    assert!(activate(&mut doc.variables, "Default", false));
    scoped_values(ls, &doc.variables, &doc.backgrounds);
    let bytes = project::archive::encode(&doc).unwrap();
    let mut copy = project::archive::read(std::io::Cursor::new(bytes)).unwrap();
    assert_eq!(
        inherited_mode(&copy.layers, &copy.backgrounds, 3),
        Some("Compact")
    );
    assert_eq!(copy.layers[3].radius, 9);
    copy.layers[2].parent = Some(0);
    scoped_values(&mut copy.layers, &copy.variables, &copy.backgrounds);
    assert_eq!(copy.layers[3].radius, 4);
    copy.backgrounds[0].variable_mode = Some("Compact".into());
    copy.layers[4].variable_mode = Some("Default".into());
    scoped_values(&mut copy.layers, &copy.variables, &copy.backgrounds);
    assert_eq!((copy.layers[3].radius, copy.layers[4].radius), (9, 4));
    assert!(document::validate(&copy).is_ok());
    let bytes = project::archive::encode(&copy).unwrap();
    let mut copy = project::archive::read(std::io::Cursor::new(bytes)).unwrap();
    assert_eq!(
        inherited_mode(&copy.layers, &copy.backgrounds, 3),
        Some("Compact")
    );
    assert_eq!(
        inherited_mode(&copy.layers, &copy.backgrounds, 4),
        Some("Default")
    );
    copy.backgrounds[0].variable_mode = Some("missing".into());
    assert!(document::validate(&copy).is_err());
    copy.backgrounds[0].variable_mode = None;
    copy.layers[1].variable_mode = Some("missing".into());
    assert!(document::validate(&copy).is_err());
}
