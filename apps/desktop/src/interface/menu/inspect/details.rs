use super::*;

fn focus(ed: Editor, id: usize) {
    batch(|| {
        ed.popup.set("");
        ed.switch(ed.get(id).page);
        ed.select(vec![id]);
        ed.reveal_layer(id);
        ed.fit(false);
    })
}

fn detail(name: &str, value: impl ToString) -> View {
    row()
        .gap(px(8.))
        .items_start()
        .child(
            text(name.to_owned())
                .w(px(84.))
                .text_color(rgb(tone(MUTED)))
                .text_size(px(11.)),
        )
        .child(
            text(value.to_string())
                .flex_1()
                .text_size(px(11.))
                .text_color(rgb(tone(INK))),
        )
}

pub(crate) fn preview(ed: Editor, i: usize, w: f32, h: f32) -> View {
    let ids = ed.branch_of(vec![i]);
    if ids.len() > 256 {
        return center()
            .w(px(w))
            .h(px(h))
            .child(icon(glyph!("components"), 18., PURPLE));
    }
    let visible = ids
        .into_iter()
        .filter(|&id| id == i || ed.visible(id))
        .collect::<Vec<_>>();
    library::thumbnail(&export::compact_selection(ed, &visible), w, h)
}

fn differences(main: &str, instance: &str) -> Vec<(String, String)> {
    let props = |css: &str| {
        css.lines()
            .filter_map(|line| line.trim_end_matches(';').split_once(": "))
            .filter(|(key, _)| !matches!(*key, "left" | "top" | "position"))
            .map(|(k, v)| (k.to_owned(), v.to_owned()))
            .collect::<std::collections::BTreeMap<_, _>>()
    };
    let (a, b) = (props(main), props(instance));
    a.keys()
        .chain(b.keys())
        .collect::<std::collections::BTreeSet<_>>()
        .into_iter()
        .filter(|k| a.get(*k) != b.get(*k))
        .map(|k| {
            (
                k.clone(),
                format!(
                    "{} → {}",
                    a.get(k).map_or("—", String::as_str),
                    b.get(k).map_or("—", String::as_str)
                ),
            )
        })
        .collect()
}

pub(in crate::interface::menu) fn header(ed: Editor, i: usize, spec: &Handoff) -> View {
    let l = ed.get(i);
    let state = ed.ui.inspect;
    let source = l
        .source
        .filter(|&id| l.instance && ed.layers.with(|ls| ls.get(id).is_some_and(|m| m.component)));
    let mut head = view().px(px(16.)).gap(px(8.)).child(
        row()
            .gap(px(4.))
            .child(
                text(spec.name.clone())
                    .flex_1()
                    .number_of_lines(1)
                    .font_weight(FontWeight::MEDIUM)
                    .text_size(px(13.))
                    .text_color(rgb(tone(INK))),
            )
            .when(
                delivery::eligible(&l) && ed.others.with(Vec::is_empty),
                |v| v.child(delivery::button_for(ed, i)),
            )
            .when(source.is_some(), |v| {
                v.child(
                    button()
                        .w(px(24.))
                        .h(px(24.))
                        .test_id("Inspect main component")
                        .tooltip(tip("Main component"))
                        .child(icon(glyph!("components"), 16., PURPLE))
                        .on_press(move || {
                            if let Some(id) = source {
                                focus(ed, id)
                            }
                        }),
                )
            })
            .child(
                button()
                    .w(px(24.))
                    .h(px(24.))
                    .test_id("Inspect SVG")
                    .tooltip(tip("Copy as SVG"))
                    .child(icon(glyph!("copy"), 16., INK))
                    .on_press(move || export::copy(ed)),
            ),
    );
    if !l.instance && !l.component {
        return head;
    }
    let master = source.map(|id| ed.get(id)).unwrap_or_else(|| l.clone());
    head = head.child(
        row()
            .gap(px(8.))
            .child(icon(
                if l.instance {
                    glyph!("diamond")
                } else {
                    glyph!("components")
                },
                14.,
                PURPLE,
            ))
            .child(
                label(if l.instance {
                    "Component instance"
                } else {
                    "Main component"
                })
                .text_color(rgb(tone(PURPLE))),
            ),
    );
    if let Some(id) = source {
        let diff = differences(&handoff(ed, id).css, &spec.css);
        if !diff.is_empty() {
            head = head.child(
                row()
                    .rounded(px(6.))
                    .bg(rgb(tone(GRAY)))
                    .p(px(10.))
                    .gap(px(6.))
                    .test_id("Inspect changes")
                    .child(bold("CSS changes"))
                    .child(spacer())
                    .child(
                        text(diff.len().to_string())
                            .text_size(px(11.))
                            .text_color(rgb(tone(MUTED))),
                    ),
            );
        }
        head = head.child(
            outline()
                .h(px(26.))
                .justify_center()
                .test_id("Compare component")
                .hover(|v| v.bg(rgb(tone(GRAY))))
                .on_press(move || state.compare.update(|on| *on = !*on))
                .child(label("Compare with main component")),
        );
        if state.compare.get() {
            head = head.child(detail(tr("Main component"), &master.name));
            if diff.is_empty() {
                head = head.child(label("No CSS changes").text_color(rgb(tone(MUTED))))
            }
            for (key, change) in diff {
                head = head.child(detail(&key, change))
            }
        }
    }
    head = head
        .child(divider())
        .child(disclosure("Component information", state.info));
    if !state.info.get() {
        return head;
    }
    if !master.style.description.is_empty() {
        head = head.child(
            text(master.style.description.clone())
                .text_size(px(11.))
                .text_color(rgb(tone(INK))),
        )
    }
    if !master.style.link.is_empty() {
        let link = master.style.link.clone();
        head = head.child(
            row()
                .gap(px(5.))
                .test_id("Inspect link")
                .tooltip(tip("Copy link"))
                .on_press({
                    let url = link.clone();
                    move || copy_text(ed, url.clone(), "Copied")
                })
                .child(icon(glyph!("copy"), 14., MUTED))
                .child(
                    text(link)
                        .flex_1()
                        .number_of_lines(1)
                        .text_color(rgb(BLUE))
                        .text_size(px(11.)),
                ),
        );
    }
    head = head.child(
        center()
            .rounded(px(5.))
            .bg(rgb(tone(GRAY)))
            .py(px(10.))
            .child(preview(ed, i, 192., 104.)),
    );
    if let Some(axes) = variants::fields(&master.name) {
        for (name, value) in axes {
            head = head.child(detail(name, value))
        }
    }
    for id in ed.children_of(i) {
        let child = ed.get(id);
        let exposed = child
            .master_part
            .map(|id| ed.get(id).style.exposure.clone())
            .unwrap_or(child.style.exposure.clone());
        let Some(prop) = exposed else { continue };
        let name = if prop.name.is_empty() {
            &child.name
        } else {
            &prop.name
        };
        if prop.visible {
            head = head.child(detail(name, child.visible));
        }
        if prop.text {
            head = head.child(detail(name, child.content.clone()));
        }
        if prop.fill {
            head = head.child(detail(name, css_color(child.fill, child.style.alpha)));
        }
    }
    if !l.overrides.is_empty() {
        head = head.child(detail(
            tr("Overrides"),
            l.overrides
                .clone()
                .into_iter()
                .collect::<Vec<_>>()
                .join(", "),
        ))
    }
    head.child(
        outline()
            .h(px(26.))
            .justify_center()
            .test_id("Explore component behavior")
            .on_press(move || ed.present_from(Some(i)))
            .child(label("Explore component behavior")),
    )
}

pub(super) fn nested_assets(ed: Editor, ids: &[usize], i: usize) -> (View, bool) {
    let mut list = view().gap(px(6.));
    let mut found = false;
    let mut previews = 0;
    for &id in ids {
        if id == i || !ed.layers.with(|ls| ls[id].instance || ls[id].component) {
            continue;
        }
        let l = ed.get(id);
        found = true;
        previews += 1;
        list = list.child(
            row()
                .gap(px(10.))
                .rounded(px(5.))
                .hover(|s| s.bg(rgb(tone(GRAY))))
                .test_id(&format!("inspect-asset-{id}"))
                .on_press(move || focus(ed, id))
                .child(
                    center()
                        .w(px(56.))
                        .h(px(56.))
                        .border_1()
                        .border_color(rgb(tone(LINE)))
                        .rounded(px(4.))
                        .bg(rgb(tone(GRAY)))
                        .child(if previews <= 12 {
                            preview(ed, id, 48., 48.)
                        } else {
                            center().child(icon(glyph!("diamond"), 18., PURPLE))
                        }),
                )
                .child(
                    view()
                        .flex_1()
                        .gap(px(4.))
                        .child(
                            text(l.name.clone())
                                .number_of_lines(1)
                                .text_color(rgb(tone(INK)))
                                .text_size(px(11.)),
                        )
                        .child(
                            label(if l.instance {
                                "Component instance"
                            } else {
                                "Main component"
                            })
                            .text_color(rgb(tone(PURPLE))),
                        ),
                ),
        );
    }
    (list, found)
}

pub(in crate::interface::menu) fn interactions(ed: Editor, i: usize) -> View {
    let mut l = ed.get(i);
    let behavior = l.style.behavior.clone();
    if l.target.is_none()
        && l.interaction
            .as_ref()
            .is_none_or(|r| r.actions.is_empty() && r.else_actions.is_empty())
        && let Some(id) = l.master_part.or(l.source)
    {
        l = ed.get(id);
    }
    if l.interaction.is_none() && l.target.is_none() && behavior.is_none() {
        return view();
    }
    let rule = l.interaction.clone().unwrap_or_default();
    let state = ed.ui.inspect;
    let mut panel = view()
        .px(px(16.))
        .gap(px(8.))
        .child(divider())
        .child(disclosure("Interactions", state.events));
    if !state.events.get() {
        return panel;
    }
    if let Some(b) = behavior {
        panel = panel.child(detail("Behaviour", tr(b.kind.label())));
        if l.interaction.is_none() && l.target.is_none() {
            return panel;
        }
    }
    let events = rule
        .events
        .into_iter()
        .map(|e| {
            tr(match e {
                document::Trigger::Click => "Click",
                document::Trigger::Hover => "Hover",
                document::Trigger::Press => "Press",
                document::Trigger::Drag => "Drag",
            })
        })
        .collect::<Vec<_>>()
        .join(", ");
    panel = panel.child(detail(tr("Trigger"), events));
    let vars = ed.vars.get();
    let name = |id: u64| {
        vars.iter()
            .find(|v| v.id == id)
            .map_or_else(|| format!("#{id}"), |v| v.name.clone())
    };
    if let Some((id, test)) = rule.condition {
        panel = panel.child(detail(tr("Condition"), format!("{} {test}", name(id))));
        for (or, id, test) in rule.clauses {
            panel = panel.child(detail(
                if or { "OR" } else { "AND" },
                format!("{} {test}", name(id)),
            ))
        }
    }
    for (key, actions) in [("Set variable", rule.actions), ("Else", rule.else_actions)] {
        for (id, value) in actions {
            panel = panel.child(detail(
                tr(key),
                format!("{} = {}", name(id), prototype::display_expr(&value, &vars)),
            ))
        }
    }
    if let Some(dest) = l.target {
        panel = panel.child(
            detail(
                tr(if rule.overlay {
                    "Open overlay"
                } else {
                    "Navigate to"
                }),
                ed.get(dest).name.clone(),
            )
            .test_id("inspect-destination")
            .on_press(move || focus(ed, dest)),
        );
        if let Some(ms) = rule.smart_ms {
            panel = panel.child(detail(tr("Smart animate"), format!("{ms} ms")))
        }
    }
    panel
}

#[test]
fn compare_ignores_position_but_includes_removed_and_added_properties() {
    let changes = differences(
        "left: 20px;\nwidth: 80px;\nborder: 1px solid red;",
        "left: 50px;\nwidth: 120px;\nopacity: 0.2;",
    );
    assert_eq!(changes.len(), 3);
    assert_eq!(changes[2].1, "80px → 120px");
}
// Local JSX uses the inspected CSS. It never invents a package or a component import.
pub(in crate::interface::menu) fn recommended(ed: Editor, i: usize, css: &str) -> View {
    let open = ed.ui.inspect.recommended;
    let target = ed.ui.inspect.code_target;
    let mut panel = view()
        .px(px(16.))
        .gap(px(6.))
        .child(divider())
        .child(disclosure("Recommended code", open));
    if open.get() {
        let format = target.get();
        let code = menu::codegen::component(ed, i, css, format);
        let copy = menu::codegen::COPY[format];
        panel = panel
            .child(inspector_choices(
                target,
                menu::codegen::FORMATS,
                "Code target ",
            ))
            .child(
                row()
                    .child(label(["TSX", "Vue SFC", "HTML attributes"][format]))
                    .child(spacer())
                    .child(
                        button()
                            .h(px(24.))
                            .w(px(24.))
                            .test_id(copy)
                            .tooltip(tip(copy))
                            .on_press({
                                let code = code.clone();
                                move || copy_text(ed, code.clone(), "Copied")
                            })
                            .child(icon(glyph!("copy"), 14., INK)),
                    ),
            )
            .child(
                label(
                    [
                        "React 18+ · Supply child content and assets",
                        "Vue 3.5+ · Supply slot content and assets",
                        "Tailwind 4 · Other styles stay inline",
                    ][format],
                )
                .text_size(px(10.))
                .text_color(rgb(tone(MUTED))),
            )
            .child(
                scroll()
                    .max_h(px(158.))
                    .border_1()
                    .border_color(rgb(tone(LINE)))
                    .rounded(px(5.))
                    .child(
                        view().p(px(7.)).child(
                            text(code)
                                .font_family("JetBrains Mono")
                                .text_size(px(11.))
                                .text_color(rgb(tone(INK))),
                        ),
                    ),
            );
    }
    panel
}
