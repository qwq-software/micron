use super::*;

// Imported variables may be the first record of a collection in this file.
fn entries(ed: Editor) -> Vec<(String, usize)> {
    let mut names = ed.collections.get();
    let mut counts: std::collections::HashMap<String, usize> =
        names.iter().cloned().map(|n| (n, 0)).collect();
    ed.vars.with(|vs| {
        for v in vs {
            let count = counts.entry(v.collection.clone()).or_insert_with(|| {
                names.push(v.collection.clone());
                0
            });
            *count += 1;
        }
    });
    names
        .into_iter()
        .map(|name| {
            let count = counts[&name];
            (name, count)
        })
        .collect()
}

pub(super) fn active(ed: Editor) -> Option<String> {
    let requested = ed.var_collection.get();
    ed.collections.with(|names| {
        ed.vars.with(|vs| {
            requested
                .filter(|n| names.contains(n) || vs.iter().any(|v| &v.collection == n))
                .or_else(|| names.first().cloned())
                .or_else(|| vs.first().map(|v| v.collection.clone()))
        })
    })
}

fn select(ed: Editor, name: String) {
    batch(|| {
        ed.var_collection.set(Some(name));
        ed.var_group.set(None)
    })
}

fn edit_name(
    ed: Editor,
    original: Option<String>,
    editing: Signal<Option<Option<String>>>,
) -> View {
    let deleting = original.clone();
    let draft = signal(original.clone().unwrap_or_default());
    let invalid = signal(false);
    let save = move || {
        let name = draft.get().trim().to_owned();
        if name.is_empty()
            || name.len() > 128
            || name.chars().any(char::is_control)
            || entries(ed)
                .iter()
                .any(|(n, _)| n == &name && original.as_ref() != Some(n))
        {
            invalid.set(true);
            return;
        }
        if original.as_ref() != Some(&name) {
            let mut names = entries(ed).into_iter().map(|(s, _)| s).collect::<Vec<_>>();
            if let Some(old) = &original {
                let Some(pos) = names.iter().position(|n| n == old) else {
                    return;
                };
                names[pos] = name.clone();
            } else {
                names.push(name.clone())
            }
            ed.checkpoint();
            batch(|| {
                ed.collections.set(names);
                if let Some(old) = &original {
                    ed.vars.update(|vs| {
                        for v in vs {
                            if &v.collection == old {
                                v.collection = name.clone()
                            }
                        }
                    })
                }
                select(ed, name);
            });
        }
        editing.set(None)
    };
    let submit = save.clone();
    view()
        .px(px(8.))
        .pb(px(8.))
        .child(
            row()
                .h(px(32.))
                .gap(px(4.))
                .child(
                    outline()
                        .border_color(rgb(tone(BLUE)))
                        .px(px(6.))
                        .flex_1()
                        .h(px(24.))
                        .child(
                            input()
                                .flex_1()
                                .test_id("Collection input")
                                .text_size(px(11.))
                                .text_color(rgb(tone(INK)))
                                .select_text_on_focus(true)
                                .placeholder(tr("Collection name"))
                                .value(move || draft.get())
                                .on_change(move |s: &str| {
                                    draft.set(s.into());
                                    invalid.set(false)
                                })
                                .on_submit(move |_: &str| submit()),
                        ),
                )
                .child(
                    button()
                        .test_id("Save collection")
                        .w(px(24.))
                        .h(px(24.))
                        .on_press(save)
                        .child(icon(glyph!("check"), 16., INK)),
                )
                .child(
                    button()
                        .test_id("Cancel collection")
                        .w(px(24.))
                        .h(px(24.))
                        .on_press(move || editing.set(None))
                        .child(icon(glyph!("x"), 16., INK)),
                ),
        )
        .child(dynamic(move || {
            let Some(name) = deleting.clone() else {
                return view();
            };
            if ed.vars.with(|vs| vs.iter().any(|v| v.collection == name)) {
                return view();
            }
            button()
                .test_id("Delete empty collection")
                .h(px(26.))
                .on_press(move || {
                    if ed.vars.with(|vs| vs.iter().any(|v| v.collection == name))
                        || !ed.collections.with(|c| c.contains(&name))
                    {
                        return;
                    }
                    ed.checkpoint();
                    batch(|| {
                        ed.collections.update(|names| names.retain(|n| *n != name));
                        ed.var_collection.set(None);
                        ed.var_group.set(None);
                        editing.set(None);
                    })
                })
                .child(label("Delete empty collection"))
        }))
        .child(when(
            move || invalid.get(),
            || view().px(px(8.)).child(label("Enter a unique name")),
        ))
}

pub fn sidebar(ed: Editor) -> View {
    let editing = signal(None::<Option<String>>);
    let all = computed(move || entries(ed));
    let current = computed(move || active(ed));
    view()
        .flex_1()
        .child(
            row()
                .pl(px(16.))
                .pr(px(6.))
                .h(px(40.))
                .gap(px(2.))
                .child(bold("Collections").text_color(move || {
                    rgb(tone(if current.get().is_none() { MUTED } else { INK }))
                }))
                .child(spacer())
                .child(
                    button()
                        .test_id("Rename collection")
                        .tooltip(tip("Rename collection"))
                        .w(px(24.))
                        .h(px(24.))
                        .pointer_events(move || {
                            if current.get().is_some() {
                                PointerEvents::Auto
                            } else {
                                PointerEvents::None
                            }
                        })
                        .on_press(move || editing.set(current.get().map(Some)))
                        .child(dynamic(move || {
                            icon(
                                glyph!("adjustments"),
                                16.,
                                if current.get().is_some() { INK } else { MUTED },
                            )
                        })),
                )
                .child(
                    button()
                        .w(px(24.))
                        .h(px(24.))
                        .test_id("Create collection")
                        .tooltip(tip("Create collection"))
                        .on_press(move || editing.set(Some(None)))
                        .child(icon(glyph!("plus"), 16., MUTED)),
                ),
        )
        .child(dynamic(move || {
            editing
                .get()
                .map_or_else(view, |old| edit_name(ed, old, editing))
        }))
        .child(
            scroll().flex_1().child(
                view()
                    .child(dynamic(move || {
                        let selected = current.get();
                        view()
                            .px(px(8.))
                            .children(all.get().into_iter().map(|(name, count)| {
                                let on = selected.as_ref() == Some(&name);
                                let key = name.clone();
                                let id = if on {
                                    "Variable collection".to_owned()
                                } else {
                                    format!("Collection {name}")
                                };
                                row()
                                    .test_id(&id)
                                    .h(px(28.))
                                    .px(px(8.))
                                    .gap(px(8.))
                                    .rounded(px(5.))
                                    .bg(rgb(tone(if on { SELECT } else { PAPER })))
                                    .hover(|v| v.bg(rgb(tone(GRAY))))
                                    .on_press(move || select(ed, key.clone()))
                                    .child(icon(
                                        glyph!("nav-vars"),
                                        16.,
                                        if on { BLUE } else { MUTED },
                                    ))
                                    .child(
                                        text(name)
                                            .flex_1()
                                            .number_of_lines(1)
                                            .text_size(px(11.))
                                            .text_color(rgb(tone(INK)))
                                            .when(on, |v| v.test_id("Collection name")),
                                    )
                                    .child(
                                        text(count.to_string())
                                            .text_size(px(11.))
                                            .text_color(rgb(tone(MUTED)))
                                            .when(on, |v| v.test_id("Collection count")),
                                    )
                            }))
                    }))
                    .child(when(
                        move || {
                            current.get().is_some_and(|name| {
                                ed.vars.with(|vs| vs.iter().any(|v| v.collection == name))
                            })
                        },
                        move || group_list(ed),
                    )),
            ),
        )
}
fn group_list(ed: Editor) -> View {
    let group = ed.var_group;
    let expanded = signal(true);
    let entries = computed(move || {
        let name = active(ed).unwrap_or_default();
        ed.vars.with(|vs| groups(vs, &name))
    });
    view()
        .child(divider().mt(px(12.)))
        .child(
            row()
                .test_id("Toggle variable groups")
                .px(px(16.))
                .h(px(40.))
                .on_press(move || expanded.update(|v| *v = !*v))
                .child(bold("Groups"))
                .child(spacer())
                .child(dynamic(move || {
                    icon(
                        if expanded.get() {
                            glyph!("chevron-down")
                        } else {
                            glyph!("chevron-right")
                        },
                        14.,
                        INK,
                    )
                })),
        )
        .child(dynamic(move || {
            let mut body = view().px(px(8.)).gap(px(8.));
            if !expanded.get() {
                return body;
            }
            let entries = entries.get();
            let total = entries.iter().map(|(_, count)| *count).sum::<usize>();
            for (key, count) in
                std::iter::once((None, total)).chain(entries.into_iter().map(|(g, n)| (Some(g), n)))
            {
                let active = key.clone();
                let title = key.as_deref().map_or_else(
                    || tr("All").to_owned(),
                    |g| {
                        GROUPS
                            .iter()
                            .find(|&&k| k == g)
                            .map_or_else(|| g.to_owned(), |k| tr(k).to_owned())
                    },
                );
                let indent = if key.is_some() { 10. } else { 0. };
                body = body.child(
                    row()
                        .test_id(&format!("var-group-{}", key.as_deref().unwrap_or("")))
                        .h(px(24.))
                        .px(px(8.))
                        .rounded(px(5.))
                        .bg(move || {
                            rgb(tone(if group.with(|g| *g == active) {
                                SELECT
                            } else {
                                PAPER
                            }))
                        })
                        .hover(|s| s.bg(rgb(tone(GRAY))))
                        .on_press(move || group.set(key.clone()))
                        .child(
                            text(title)
                                .text_size(px(11.))
                                .text_color(rgb(tone(INK)))
                                .number_of_lines(1)
                                .ml(px(indent)),
                        )
                        .child(spacer())
                        .child(
                            text(count.to_string())
                                .text_size(px(11.))
                                .text_color(rgb(tone(MUTED))),
                        ),
                );
            }
            body
        }))
}
