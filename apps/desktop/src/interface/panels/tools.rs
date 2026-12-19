use super::*;

pub fn create_frame(ed: Editor) {
    ed.choose(1);
    let (x, y) = ed.camera.get();
    ed.draw(x - 160., y - 100., None)
}

pub fn tool(ed: Editor, n: usize) {
    if n >= micron_catalog::EXTERNAL {
        let Some(t) = ed.catalog.tool(n - micron_catalog::EXTERNAL) else {
            return;
        };
        if !ed.catalog.installed(&t) {
            ed.tab.set(3);
            ed.catalog.detail.set(Some(n - micron_catalog::EXTERNAL));
            return;
        }
        if ed.catalog.run_plugin(ed, &t).is_err() {
            ed.notify("Invalid plugin or empty selection");
            return;
        }
    }
    ed.catalog.recent.update(|v| {
        v.retain(|&i| i != n);
        v.insert(0, n);
        v.truncate(12)
    });
    match n {
        0 => ed.tab.set(2),
        1 => create_frame(ed),
        2 | 4 | 11 => ed.mutate(|l| effect_layer(l, n)),
        3 => ed.layout(3, 8),
        5 => ed.choose(3),
        6 => ed.auto_layout(),
        7 => toolbar::mode(ed, 3),
        8 => ed.tab.set(4),
        9 => ed.choose(10),
        10 => export::save(ed, 1, "SVG"),
        _ => (),
    }
}
fn effect_layer(l: &mut Layer, n: usize) {
    match n {
        2 => l.w = l.w.saturating_mul(2).min(100000),
        4 => l.stroke = !l.stroke,
        11 => {
            l.filled = true;
            l.fill = 0x6040e9;
            l.style.gradient = 1;
            l.style.end_color = 0x14ddbc
        }
        _ => (),
    }
}

pub(crate) fn tool_icon(t: &catalog::Tool, size: f32) -> View {
    let xml = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="white" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="{}"/></svg>"#,
        t.path
    );
    center()
        .w(px(size))
        .h(px(size))
        .rounded(px(size * 0.2))
        .bg(rgb(t.color))
        .child(
            svg(ImageSrc::svg_markup(&xml))
                .w(px(size * 0.68))
                .h(px(size * 0.68)),
        )
}

fn tool_description(n: usize) -> &'static str {
    let key = match n {
        0 => "Browse components in this file and your enabled libraries.",
        1 => "Insert a 320 × 200 frame at the center of the canvas.",
        2 => "Double the width of each selected layer while keeping its height.",
        3 => "Arrange the selection in a grid with 8 px spacing.",
        4 => "Toggle the stroke on each selected layer using its current stroke settings.",
        5 => "Switch to the pen tool. Click on the canvas to add points to a path.",
        6 => "Apply auto layout based on the positions of the selected layers.",
        7 => "Inspect dimensions and copy CSS for the selected layer.",
        8 => "Open the variables editor to manage reusable values.",
        9 => "Switch to the pencil. Drag on the canvas to draw a freehand path.",
        10 => "Save the selection as SVG, or export the page if nothing is selected.",
        _ => "Fill the selected layers with a violet to turquoise gradient.",
    };
    tr(key)
}
fn available(ed: Editor, n: usize) -> bool {
    match n {
        2 | 4 | 11 => ed.ids().iter().any(|&i| !ed.get(i).locked),
        3 | 6 => ed.selected.get().is_some() && ed.ids().iter().all(|&i| !ed.get(i).locked),
        7 => ed.selected.get().is_some(),
        10 => ed.selected.get().is_some() || !ed.page_ids().is_empty(),
        _ => true,
    }
}
pub fn tool_detail(ed: Editor) -> AnyElement {
    dynamic(move || {
        let detail = ed.catalog.detail;
        if ed.tab.get() != 3 || ed.minimized.get() || ed.preview.get() {
            return view().absolute();
        }
        let Some(t) = detail.get().and_then(|i| ed.catalog.tool(i)) else {
            return view().absolute();
        };
        let n = t.action;
        let close = move || detail.set(None);
        let count = ed.ids().len();
        let external = t.plugin.is_some();
        let installed = ed.catalog.installed(&t);
        let enabled = available(ed, n);
        let description = t
            .plugin
            .as_ref()
            .map(|p| format!("{} · v{}", p.description, p.version))
            .unwrap_or_else(|| tool_description(n).into());
        let status = if count == 1 {
            tr("1 layer selected").into()
        } else {
            locale::with_value("{} layers selected", count)
        };
        let top = (window().height.0 - 354.).clamp(6., 232.);
        let mut preview = center().h(px(121.)).rounded(px(6.)).bg(rgb(tone(GRAY)));
        if matches!(n, 2 | 4 | 11) && count > 0 && enabled {
            let live: Vec<_> = ed.branch().into_iter().filter(|&i| ed.visible(i)).collect();
            let mut layers = export::compact_selection(ed, &live);
            let mut previous = Vec::new();
            for (index, (l, i)) in layers.iter_mut().zip(live).enumerate() {
                if ed.contains(i) && !l.locked {
                    previous.push((index, l.exact(2), l.exact(3)));
                    effect_layer(l, n)
                }
            }
            if n == 2 {
                let ids: Vec<_> = (0..layers.len()).collect();
                layout::solve(&mut layers, &ids, previous);
            }
            preview = preview.child(library::thumbnail(&layers, 196., 101.))
        } else {
            preview = preview.child(tool_icon(&t, 64.))
        }
        let meta = |mark: &str, value: String| {
            row().gap(px(6.)).child(icon(mark, 14., MUTED)).child(
                text(value)
                    .text_color(rgb(tone(MUTED)))
                    .text_size(px(11.))
                    .number_of_lines(1),
            )
        };
        view()
            .absolute()
            .w_full()
            .h_full()
            .pointer_events(PointerEvents::BoxNone)
            .child(
                view()
                    .absolute()
                    .left(px(ed.left_width()))
                    .right(px(0.))
                    .h_full()
                    .on_press(close),
            )
            .child(
                view()
                    .absolute()
                    .left(px(
                        (ed.left_width() + 1.).min((window().width.0 - 248.).max(0.))
                    ))
                    .top(px(top))
                    .w(px(240.))
                    .rounded(px(12.))
                    .shadow_lg()
                    .bg(rgb(tone(PAPER)))
                    .border_1()
                    .border_color(rgb(tone(LINE)))
                    .child(
                        row()
                            .h(px(40.))
                            .pl(px(16.))
                            .pr(px(8.))
                            .child(
                                text(t.name.clone())
                                    .flex_1()
                                    .text_color(rgb(tone(INK)))
                                    .text_size(px(11.))
                                    .font_weight(FontWeight::MEDIUM)
                                    .number_of_lines(1),
                            )
                            .child(
                                button()
                                    .test_id("close-tool")
                                    .tooltip(tip("Close"))
                                    .w(px(24.))
                                    .h(px(24.))
                                    .on_press(close)
                                    .child(icon(glyph!("x"), 16., INK)),
                            ),
                    )
                    .child(divider())
                    .child(
                        scroll()
                            .max_h(px((window().height.0 - top - 92.).max(50.)))
                            .child(
                                view()
                                    .p(px(12.))
                                    .gap(px(10.))
                                    .child(preview)
                                    .child(
                                        text(description)
                                            .text_size(px(11.))
                                            .text_color(rgb(tone(INK))),
                                    )
                                    .child(
                                        view()
                                            .gap(px(5.))
                                            .when(!t.author.is_empty(), |v| {
                                                v.child(meta(glyph!("nav-tools"), t.author))
                                            })
                                            .child(meta(
                                                glyph!("list"),
                                                [t.kind, t.category, t.price]
                                                    .iter()
                                                    .filter(|s| !s.is_empty())
                                                    .map(|s| locale::translate(s))
                                                    .collect::<Vec<_>>()
                                                    .join(" · "),
                                            )),
                                    ),
                            ),
                    )
                    .child(divider())
                    .when(external, |v| {
                        v.child(
                            row()
                                .h(px(48.))
                                .px(px(12.))
                                .gap(px(8.))
                                .when(installed, |r| {
                                    r.child(
                                        outline()
                                            .test_id("uninstall-plugin")
                                            .tooltip(tip("Uninstall plugin"))
                                            .h(px(24.))
                                            .px(px(8.))
                                            .child(label("Uninstall"))
                                            .on_press(move || {
                                                if let Some(t) =
                                                    ed.catalog.tool(n - micron_catalog::EXTERNAL)
                                                    && ed.catalog.set_plugin(&t, false).is_err()
                                                {
                                                    ed.popup.set("Cannot save installation")
                                                }
                                            }),
                                    )
                                })
                                .child(
                                    primary_button()
                                        .test_id(if installed {
                                            "run-plugin"
                                        } else {
                                            "install-plugin"
                                        })
                                        .flex_1()
                                        .h(px(24.))
                                        .child(
                                            label(if installed { "Run" } else { "Install" })
                                                .text_color(rgb(PAPER)),
                                        )
                                        .on_press(move || {
                                            if installed {
                                                close();
                                                tool(ed, n)
                                            } else if let Some(t) =
                                                ed.catalog.tool(n - micron_catalog::EXTERNAL)
                                                && ed.catalog.set_plugin(&t, true).is_err()
                                            {
                                                ed.popup.set("Cannot save installation")
                                            }
                                        }),
                                ),
                        )
                    })
                    .when(!external, |v| {
                        v.child(
                            row()
                                .h(px(40.))
                                .pl(px(16.))
                                .pr(px(8.))
                                .child(text(status).text_size(px(11.)).text_color(rgb(tone(MUTED))))
                                .child(spacer())
                                .child(
                                    (if enabled {
                                        primary_button()
                                    } else {
                                        center().bg(rgb(tone(LINE)))
                                    })
                                    .test_id("apply-tool")
                                    .tooltip(tip("Run tool"))
                                    .rounded(px(5.))
                                    .h(px(24.))
                                    .px(px(9.))
                                    .when(enabled, |v| {
                                        v.on_press(move || {
                                            close();
                                            tool(ed, n)
                                        })
                                    })
                                    .child(
                                        label("Apply").text_color(rgb(if enabled {
                                            PAPER
                                        } else {
                                            tone(MUTED)
                                        })),
                                    ),
                                ),
                        )
                    }),
            )
    })
}
pub fn tools(ed: Editor) -> View {
    let q = signal(String::new());
    let c = ed.catalog;
    let hovered = signal(None);
    let filter = move |title: &'static str, value: Signal<String>, glyph: &'static str| {
        outline()
            .test_id(title)
            .gap(px(5.))
            .px(px(6.))
            .h(px(24.))
            .on_press(move || {
                c.detail.set(None);
                ed.popup.set(title)
            })
            .child(icon(glyph, 14., INK))
            .child(
                text(move || {
                    let current = value.get();
                    if current.is_empty() {
                        tr(title).to_owned()
                    } else {
                        locale::translate(&current).to_owned()
                    }
                })
                .text_size(px(11.))
                .text_color(rgb(tone(INK)))
                .max_w(move || px((ed.left_width() - 96.) / 2. - 52.))
                .number_of_lines(1),
            )
            .child(down())
    };
    view()
        .flex_1()
        .px(px(16.))
        .child(
            row().h(px(48.)).child(bold("Tools")).child(spacer()).child(
                button()
                    .test_id("Tool libraries")
                    .tooltip(tip("Tool libraries"))
                    .w(px(24.))
                    .h(px(24.))
                    .on_press(move || {
                        c.detail.set(None);
                        ed.popup.set("Libraries")
                    })
                    .child(icon(glyph!("book"), 16., INK)),
            ),
        )
        .child(
            row()
                .gap(px(8.))
                .child(
                    outline()
                        .flex_1()
                        .h(px(24.))
                        .gap(px(5.))
                        .px(px(6.))
                        .bg(rgb(tone(GRAY)))
                        .border_color(rgb(tone(GRAY)))
                        .focus_within(|s| s.border_color(rgb(BLUE)))
                        .child(icon(glyph!("search"), 14., MUTED))
                        .child(
                            input()
                                .auto_focus(true)
                                .test_id("tool-search")
                                .value(move || q.get())
                                .placeholder(tr("Search all tools"))
                                .text_size(px(11.))
                                .text_color(rgb(tone(INK)))
                                .flex_1()
                                .on_change(move |s: &str| {
                                    c.detail.set(None);
                                    q.set(s.to_owned())
                                }),
                        ),
                )
                .child(
                    button()
                        .test_id("Tool filters")
                        .tooltip(tip("Tool filters"))
                        .w(px(24.))
                        .h(px(24.))
                        .bg(move || {
                            rgb(tone(
                                if ed.popup.get() == "Tool filters"
                                    || !c.kind.get().is_empty()
                                    || !c.price.get().is_empty()
                                {
                                    SELECT
                                } else {
                                    PAPER
                                },
                            ))
                        })
                        .on_press(move || {
                            c.detail.set(None);
                            ed.popup.set("Tool filters")
                        })
                        .child(icon(glyph!("comment-filter"), 16., BLUE)),
                ),
        )
        .child(
            row()
                .gap(px(6.))
                .my(px(14.))
                .child(filter("Source", c.source, glyph!("components")))
                .child(filter("Category", c.category, glyph!("list"))),
        )
        .child(
            row()
                .h(px(24.))
                .child(
                    text(move || {
                        tr(if !q.get().trim().is_empty() {
                            "Search results"
                        } else if c.data.with(|data| data.tools.is_empty()) {
                            ""
                        } else {
                            "Suggested"
                        })
                    })
                    .text_size(px(11.))
                    .text_color(rgb(tone(MUTED))),
                )
                .child(spacer())
                .child(when(
                    move || {
                        !q.get().is_empty()
                            || [c.source, c.category, c.kind, c.price]
                                .iter()
                                .any(|s| !s.get().is_empty())
                    },
                    move || {
                        button()
                            .test_id("reset-filter")
                            .tooltip(tip("Reset filters"))
                            .on_press(move || {
                                c.reset();
                                q.set(String::new());
                                c.detail.set(None)
                            })
                            .child(label("Clear").text_color(rgb(tone(BLUE))))
                    },
                )),
        )
        .child(c.notice())
        .child(scroll().flex_1().child(dynamic(move || {
            let mut list = view();
            let mut found = false;
            let data = c.data.get();
            let source = c.source.get();
            let recent = c.recent.get();
            let category = c.category.get();
            let kind = c.kind.get();
            let price = c.price.get();
            let query = q.get().trim().to_lowercase();
            let detail = c.detail.get();
            for (i, t) in data.tools.iter().enumerate() {
                if (!source.is_empty()
                    && source != t.author
                    && !(source == "Installed" && t.plugin.is_some() && c.installed(t))
                    && !(source == "Recent" && recent.contains(&t.action)))
                    || (!category.is_empty() && category != t.category)
                    || (!kind.is_empty() && kind != t.kind)
                    || (!price.is_empty() && price != t.price)
                    || (!query.is_empty()
                        && !format!("{} {} {} {}", t.name, t.category, t.author, t.kind)
                            .to_lowercase()
                            .contains(&query))
                {
                    continue;
                }
                found = true;
                let selected = detail == Some(i);
                let by = if t.plugin.is_some() && c.installed(t) {
                    format!("{} · {}", tr("Installed"), t.author)
                } else if t.author.is_empty() {
                    locale::translate(&t.kind).to_owned()
                } else {
                    locale::with_value("By {}", &t.author)
                };
                list = list.child(
                    row()
                        .test_id(&format!("catalog-tool-{}", t.action))
                        .h(px(56.))
                        .px(px(6.))
                        .gap(px(8.))
                        .rounded(px(6.))
                        .when(selected, |v| v.bg(rgb(tone(SELECT))))
                        .when(!selected, |v| v.hover(|s| s.bg(rgb(tone(GRAY)))))
                        .on_mouse_enter(move |_: &ui::MouseEvent| hovered.set(Some(i)))
                        .on_mouse_leave(move |_: &ui::MouseEvent| hovered.set(None))
                        .on_press(move || c.detail.set(if selected { None } else { Some(i) }))
                        .child(tool_icon(t, 40.))
                        .child(
                            view()
                                .flex_1()
                                .gap(px(5.))
                                .child(
                                    text(t.name.clone())
                                        .text_size(px(11.))
                                        .text_color(rgb(tone(INK)))
                                        .number_of_lines(1),
                                )
                                .child(
                                    row()
                                        .gap(px(5.))
                                        .child(icon(
                                            if t.kind.starts_with("Shader") {
                                                glyph!("chat-wand")
                                            } else {
                                                glyph!("components")
                                            },
                                            12.,
                                            MUTED,
                                        ))
                                        .child(view().h(px(11.)).w(px(1.)).bg(rgb(tone(LINE))))
                                        .child(
                                            text(by)
                                                .text_size(px(11.))
                                                .text_color(rgb(tone(MUTED)))
                                                .number_of_lines(1),
                                        ),
                                ),
                        )
                        .child(when(
                            move || hovered.get() == Some(i),
                            move || icon(glyph!("dots"), 16., INK),
                        )),
                )
            }
            list.when(!found && c.status.get().is_empty(), |v| {
                v.child(
                    center()
                        .pt(px(22.))
                        .gap(px(10.))
                        .child(icon(glyph!("nav-tools"), 24., MUTED))
                        .child(
                            label(if data.tools.is_empty() && query.is_empty() {
                                "No tools available"
                            } else {
                                "No matching tools"
                            })
                            .text_color(rgb(tone(MUTED))),
                        )
                        .when(data.tools.is_empty() && c.configured, |v| {
                            v.child(
                                button()
                                    .p(px(6.))
                                    .on_press(move || ed.popup.set("Libraries"))
                                    .child(label("Manage libraries").text_color(rgb(tone(BLUE)))),
                            )
                        }),
                )
            })
        })))
}
