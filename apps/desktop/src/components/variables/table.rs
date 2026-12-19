use super::*;

fn cell(ed: Editor, i: usize, v: &Variable, field: bool) -> View {
    let color = v.property() == "Fill";
    let id = v.id;
    let original = if field {
        v.alias
            .and_then(|id| {
                ed.vars.with(|vs| {
                    vs.iter()
                        .find(|x| x.id == id)
                        .map(|x| format!("={}/{}", x.group, x.name))
                })
            })
            .unwrap_or_else(|| v.value.clone())
    } else {
        v.name.clone()
    };
    let draft = signal(original.clone());
    let commit = move || {
        let mut s = draft.get().trim().to_string();
        if s.is_empty() || s == original {
            draft.set(original.clone());
            return;
        }
        if !field
            && ed.vars.with(|vs| {
                vs.get(i).is_some_and(|current| {
                    vs.iter()
                        .any(|v| v.id != id && v.group == current.group && v.name == s)
                })
            })
        {
            draft.set(original.clone());
            return;
        }
        let mut alias = None;
        if field {
            if let Some(path) = s.strip_prefix('=') {
                let vars = ed.vars.get();
                let Some(source) = vars
                    .iter()
                    .find(|x| format!("{}/{}", x.group, x.name) == path)
                else {
                    draft.set(original.clone());
                    return;
                };
                alias = Some(source.id);
                s = source.value.clone()
            } else if color {
                s = s.trim_start_matches('#').to_uppercase();
                if s.len() != 6 || u32::from_str_radix(&s, 16).is_err() {
                    draft.set(original.clone());
                    return;
                }
            } else if !s.parse::<i32>().is_ok_and(|n| (0..=10000).contains(&n)) {
                draft.set(original.clone());
                return;
            }
        }
        if ed.vars.with(|vs| {
            vs.get(i).is_none_or(|v| {
                if v.id != id {
                    return true;
                }
                if field {
                    v.value == s && v.alias == alias
                } else {
                    v.name == s
                }
            })
        }) {
            return;
        }
        let old = ed.vars.get();
        let mut vars = old.clone();
        if field {
            vars[i].value = s;
            vars[i].alias = alias
        } else {
            vars[i].name = s
        }
        if !resolve(&mut vars) {
            draft.set(original.clone());
            return;
        }
        ed.checkpoint();
        propagate(ed, &old, vars);
    };
    let submit = commit.clone();
    row()
        .w(px(if field { 280. } else { 200. }))
        .h(px(40.))
        .px(px(16.))
        .gap(px(10.))
        .border_r_1()
        .border_color(rgb(tone(LINE)))
        .when(!field, |r| {
            if color {
                r.child(icon(glyph!("square"), 14., INK))
            } else {
                r.child(bold("#").w(px(14.)))
            }
        })
        .when(field && color, |r| {
            r.child(
                outline()
                    .w(px(16.))
                    .h(px(16.))
                    .bg(rgb(u32::from_str_radix(&v.value, 16).unwrap_or(0))),
            )
        })
        .child(
            input()
                .text_color(rgb(tone(INK)))
                .flex_1()
                .test_id(&format!("var-{i}-{field}"))
                .text_size(px(11.))
                .text_color(rgb(tone(INK)))
                .select_text_on_focus(true)
                .value(move || draft.get())
                .on_change(move |s: &str| draft.set(s.into()))
                .on_submit(move |_: &str| submit())
                .on_blur(commit),
        )
}
pub fn table(ed: Editor) -> View {
    let selected = computed(move || active(ed));
    view().flex_1().child(dynamic(move || {
        let Some(name) = selected.get() else {
            return empty(ed);
        };
        contents(ed, name)
    }))
}

fn empty(ed: Editor) -> View {
    view()
        .flex_1()
        .child(
            row()
                .h(px(64.))
                .px(px(16.))
                .child(bold("Variables"))
                .child(spacer())
                .child(
                    button()
                        .test_id("Close variables")
                        .w(px(24.))
                        .h(px(24.))
                        .on_press(move || ed.tab.set(0))
                        .child(icon(glyph!("arrows-minimize"), 16., INK)),
                ),
        )
        .child(divider())
        .child(
            center()
                .flex_1()
                .gap(px(12.))
                .child(icon(glyph!("nav-vars"), 24., MUTED))
                .child(bold("No variables yet"))
                .child(
                    row()
                        .gap(px(8.))
                        .child(
                            primary_button()
                                .h(px(28.))
                                .px(px(12.))
                                .test_id("Add variable")
                                .on_press(move || add(ed, Filter::Numbers, None))
                                .child(label("Create number").text_color(rgb(PAPER))),
                        )
                        .child(
                            outline()
                                .h(px(28.))
                                .px(px(12.))
                                .test_id("Add color variable")
                                .on_press(move || add(ed, Filter::Colors, None))
                                .child(label("Create color")),
                        ),
                ),
        )
}

fn contents(ed: Editor, collection: String) -> View {
    let q = signal(String::new());
    let group = ed.var_group;
    let filter = signal(Filter::All);
    let picker = signal(false);
    let mode_collection = collection.clone();
    let theme_collection = collection.clone();
    let themes = move || {
        ed.vars.with(|vs| {
            ["Light", "Dark"].iter().all(|mode| {
                vs.iter()
                    .any(|v| v.collection == theme_collection && v.group == *mode)
            })
        })
    };
    let create = move || {
        picker.set(false);
        q.set(String::new());
        add(ed, filter.get(), None);
    };
    view()
        .flex_1()
        .child(
            row()
                .px(px(20.))
                .h(px(65.))
                .child(
                    text(collection.clone())
                        .number_of_lines(1)
                        .max_w(px(180.))
                        .text_size(px(12.))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(rgb(tone(INK))),
                )
                .child(spacer())
                .gap(px(10.))
                .children(
                    [
                        (Filter::All, "All"),
                        (Filter::Colors, "Colors"),
                        (Filter::Numbers, "Numbers"),
                    ]
                    .into_iter()
                    .map(move |(kind, title)| {
                        button()
                            .test_id(&format!("var-filter-{title}"))
                            .h(px(24.))
                            .px(px(6.))
                            .rounded(px(5.))
                            .bg(move || {
                                rgb(tone(if filter.get() == kind { SELECT } else { PAPER }))
                            })
                            .on_press(move || filter.set(kind))
                            .child(label(title))
                    }),
                )
                .child(
                    row()
                        .h(px(24.))
                        .w(px(200.))
                        .px(px(6.))
                        .rounded(px(5.))
                        .bg(rgb(tone(GRAY)))
                        .child(icon(glyph!("search"), 14., MUTED))
                        .child(
                            input()
                                .text_color(rgb(tone(INK)))
                                .flex_1()
                                .placeholder(tr("Search"))
                                .test_id("var-search")
                                .text_size(px(11.))
                                .value(move || q.get())
                                .on_change(move |s: &str| q.set(s.to_owned())),
                        )
                        .child(when(
                            move || q.with(|s| !s.is_empty()),
                            move || {
                                button()
                                    .test_id("Clear variable search")
                                    .w(px(20.))
                                    .h(px(24.))
                                    .on_press(move || q.set(String::new()))
                                    .child(icon(glyph!("x"), 14., MUTED))
                            },
                        )),
                )
                .child(
                    button()
                        .test_id("Close variables")
                        .on_press(move || ed.tab.set(0))
                        .child(icon(glyph!("arrows-minimize"), 16., INK)),
                )
                .child(
                    primary_button()
                        .h(px(32.))
                        .px(px(12.))
                        .on_press(move || ed.popup.set("Share"))
                        .child(label("Share").text_color(rgb(PAPER))),
                ),
        )
        .child(divider())
        .child(when(
            move || {
                ed.vars
                    .with(|vs| vs.iter().any(|v| v.collection == mode_collection))
            },
            move || {
                view()
                    .child(modes_bar(ed))
                    .child(selection_modes(ed))
                    .child(divider())
            },
        ))
        .child(
            row()
                .h(px(40.))
                .child(bold("Name").pl(px(16.)).w(px(200.)))
                .child(bold("Value").pl(px(16.)))
                .child(spacer())
                .child(
                    button()
                        .test_id("Add variable")
                        .w(px(48.))
                        .on_press(create)
                        .child(icon(glyph!("plus"), 16., INK)),
                ),
        )
        .child(divider())
        .child(when(
            move || picker.get(),
            move || {
                let mut menu = view().px(px(12.)).py(px(6.)).gap(px(4.));
                for chunk in GROUPS[1..].chunks(3) {
                    menu = menu.child(row().gap(px(4.)).children(chunk.iter().map(|&key| {
                        button()
                            .flex_1()
                            .h(px(26.))
                            .bg(rgb(tone(GRAY)))
                            .test_id(&format!("New variable {key}"))
                            .on_press(move || {
                                group.set(Some(key.to_owned()));
                                filter.set(Filter::All);
                                create()
                            })
                            .child(label(key))
                    })));
                }
                menu.child(divider())
            },
        ))
        .child(scroll().flex_1().child(dynamic(move || {
            let query = q.get().trim().to_lowercase();
            let kind = filter.get();
            let selected = group.get();
            ed.vars.with(|vars| {
                let selected = selected.filter(|g| {
                    vars.iter()
                        .any(|v| v.collection == collection && v.group == *g)
                });
                let mut body = view();
                let mut count = 0;
                let mut matches = std::collections::HashMap::<&str, Vec<usize>>::new();
                for (i, v) in vars.iter().enumerate() {
                    if v.collection != collection
                        || selected.as_ref().is_some_and(|g| g != &v.group)
                        || !kind.accepts(v.property() == "Fill")
                    {
                        continue;
                    }
                    if !query.is_empty() {
                        let path = format!("{}/{} {}", v.group, v.name, v.value).to_lowercase();
                        if !path.contains(&query)
                            && !(query.contains(' ') && path.replace('/', " ").contains(&query))
                        {
                            continue;
                        }
                    }
                    matches.entry(&v.group).or_default().push(i);
                }
                for (g, _) in groups(vars, &collection) {
                    let Some(indices) = matches.remove(g.as_str()) else {
                        continue;
                    };
                    let bindable = GROUPS[1..].contains(&g.as_str());
                    body = body
                        .child(
                            row().h(px(56.)).pl(px(16.)).pt(px(12.)).child(
                                text(g)
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(rgb(tone(INK)))
                                    .text_size(px(11.)),
                            ),
                        )
                        .child(divider());
                    for i in indices {
                        let v = &vars[i];
                        let id = v.id;
                        count += 1;
                        body = body
                            .child(
                                row()
                                    .h(px(40.))
                                    .hover(|s| s.bg(rgb(tone(GRAY))))
                                    .child(cell(ed, i, v, false))
                                    .child(cell(ed, i, v, true))
                                    .child(spacer())
                                    .when(bindable, |row| {
                                        row.child(
                                            button()
                                                .test_id(&format!("apply-{i}"))
                                                .on_press(move || {
                                                    if let Some(v) = ed.vars.with(|vs| {
                                                        vs.get(i).filter(|v| v.id == id).cloned()
                                                    }) {
                                                        apply(ed, &v)
                                                    }
                                                })
                                                .child(label("Apply").text_color(rgb(tone(MUTED)))),
                                        )
                                    })
                                    .child(
                                        button()
                                            .test_id(&format!("remove-{i}"))
                                            .w(px(44.))
                                            .on_press(move || {
                                                if !ed.vars.with(|vs| {
                                                    vs.get(i).is_some_and(|v| v.id == id)
                                                }) {
                                                    return;
                                                }
                                                ed.checkpoint();
                                                let last = ed.vars.with(|vs| vs.len() == 1);
                                                if last {
                                                    ed.backgrounds.update(|pages| {
                                                        for page in pages {
                                                            page.variable_mode = None;
                                                        }
                                                    });
                                                }
                                                ed.layers.update(|ls| {
                                                    for l in ls {
                                                        if last {
                                                            l.variable_mode = None;
                                                        }
                                                        l.bindings.retain(|_, v| *v != id)
                                                    }
                                                });
                                                ed.properties_clipboard.update(|sample| {
                                                    if let Some(l) = sample {
                                                        l.bindings.retain(|_, v| *v != id);
                                                    }
                                                });
                                                ed.clipboard.update(|ls| {
                                                    for (_, l) in ls {
                                                        if last {
                                                            l.variable_mode = None;
                                                        }
                                                        l.bindings.retain(|_, v| *v != id)
                                                    }
                                                });
                                                ed.vars.update(|vs| {
                                                    let removed = vs.remove(i);
                                                    if !vs.iter().any(|v| {
                                                        v.collection == removed.collection
                                                            && v.group == removed.group
                                                    }) {
                                                        ed.var_group.set(None)
                                                    }
                                                    for v in vs {
                                                        if let Some(m) = &mut v.modes {
                                                            for (_, alias) in m.other.values_mut() {
                                                                if *alias == Some(id) {
                                                                    *alias = None
                                                                }
                                                            }
                                                        }
                                                        if v.alias == Some(id) {
                                                            v.alias = None
                                                        }
                                                    }
                                                })
                                            })
                                            .child(icon(glyph!("minus"), 14., MUTED)),
                                    ),
                            )
                            .child(divider())
                    }
                }
                body.when(count == 0, |v| {
                    v.child(
                        label(if vars.iter().any(|v| v.collection == collection) {
                            "No matching variables"
                        } else {
                            "No variables yet"
                        })
                        .p(px(20.)),
                    )
                })
            })
        })))
        .child(divider())
        .child(
            row()
                .h(px(40.))
                .px(px(16.))
                .gap(px(14.))
                .child(
                    row()
                        .test_id("Create variable")
                        .h(px(36.))
                        .gap(px(10.))
                        .on_press(create)
                        .child(icon(glyph!("plus"), 16., INK))
                        .child(label("Create variable")),
                )
                .child(
                    button()
                        .test_id("Variable type")
                        .tooltip(tip("Variable type"))
                        .w(px(24.))
                        .h(px(24.))
                        .on_press(move || picker.update(|v| *v = !*v))
                        .child(down()),
                )
                .child(spacer())
                .child(when(themes, move || {
                    outline()
                        .test_id("Variable theme actions")
                        .flex_shrink_0()
                        .h(px(30.))
                        .px(px(2.))
                        .gap(px(2.))
                        .child(theme_action(ed, "Light", "Apply Light"))
                        .child(view().w(px(1.)).h(px(14.)).bg(rgb(tone(LINE))))
                        .child(theme_action(ed, "Dark", "Apply Dark"))
                })),
        )
}
