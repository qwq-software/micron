//! Selection properties, paint controls and export panel.
use crate::*;
mod page;
mod plugins;
pub(crate) use page::mode_menu;
use page::page;
mod delivery;
pub(crate) use delivery::{export, export_options};

pub(crate) mod paint;
pub(crate) mod properties;

fn header(prototype: Signal<bool>, ed: Editor) -> View {
    view()
        .p(px(8.))
        .gap(px(8.))
        .child(
            row()
                .h(px(32.))
                .gap(px(4.))
                .child(
                    button()
                        .test_id("Back to files")
                        .tooltip(tip("Back to files"))
                        .h(px(32.))
                        .px(px(4.))
                        .on_press(move || workspace::show(ed))
                        .child(
                            row()
                                .gap(px(3.))
                                .child(
                                    center()
                                        .w(px(24.))
                                        .h(px(24.))
                                        .rounded(px(12.))
                                        .bg(rgb(0xffcd29))
                                        .child(ed.settings.avatar()),
                                )
                                .child(down()),
                        ),
                )
                .child(spacer())
                .child(when(
                    move || !ed.ui.versions.visible(ed),
                    move || {
                        row()
                            .gap(px(4.))
                            .child(
                                button()
                                    .test_id("Play")
                                    .tooltip(tip("Present"))
                                    .w(px(32.))
                                    .h(px(32.))
                                    .on_press(move || options::play(ed, ed.options.inline.get()))
                                    .child(icon(glyph!("player-play"), 21., INK)),
                            )
                            .child(
                                button()
                                    .test_id("Prototype view")
                                    .tooltip(tip("Prototype view"))
                                    .w(px(16.))
                                    .ml(px(-3.))
                                    .h(px(32.))
                                    .on_press(move || {
                                        ed.options.play_focus.set(None);
                                        ed.popup.set("Prototype view")
                                    })
                                    .child(down()),
                            )
                    },
                ))
                .child(
                    primary_button()
                        .bg(move || {
                            rgb(if ed.motion.mode.get() == 3 {
                                0x14ae5c
                            } else {
                                BLUE
                            })
                        })
                        .w(px(55.))
                        .h(px(32.))
                        .on_press(move || ed.popup.set("Share"))
                        .child(label("Share").text_color(rgb(PAPER))),
                ),
        )
        .child(when(
            move || !ed.ui.versions.visible(ed),
            move || {
                row()
                    .gap(px(4.))
                    .child(
                        when(
                            move || ed.tool.get() == 6 || ed.motion.mode.get() != 1,
                            move || {
                                if ed.motion.mode.get() == 3 && ed.tool.get() != 6 {
                                    let plugins = ed.ui.inspect.plugins;
                                    return row().gap(px(4.)).children(
                                        [(false, "Inspect"), (true, "Plugins")].into_iter().map(
                                            move |(on, name)| {
                                                let active = move || plugins.get() == on;
                                                button()
                                                    .test_id(if on {
                                                        "Inspect plugins"
                                                    } else {
                                                        "Inspect properties"
                                                    })
                                                    .tooltip(tip(name))
                                                    .h(px(24.))
                                                    .px(px(8.))
                                                    .rounded(px(5.))
                                                    .bg(move || {
                                                        rgb(tone(if active() {
                                                            GRAY
                                                        } else {
                                                            PAPER
                                                        }))
                                                    })
                                                    .on_press(move || plugins.set(on))
                                                    .child(dynamic(move || {
                                                        if active() {
                                                            bold(name)
                                                        } else {
                                                            label(name).text_color(rgb(tone(MUTED)))
                                                        }
                                                    }))
                                            },
                                        ),
                                    );
                                }
                                row().px(px(8.)).h(px(24.)).child(dynamic(move || {
                                    if ed.tool.get() == 6 {
                                        return bold("Comments");
                                    }
                                    bold(match ed.motion.mode.get() {
                                        0 => "Draw",
                                        2 => "Motion",
                                        _ => "Inspect",
                                    })
                                }))
                            },
                        )
                        .otherwise(move || {
                            row().gap(px(4.)).children(
                                ["Design", "Prototype"].into_iter().enumerate().map(
                                    move |(index, title)| {
                                        let active = move || prototype.get() == (index == 1);
                                        button()
                                            .test_id(title)
                                            .rounded(px(5.))
                                            .h(px(24.))
                                            .px(px(8.))
                                            .bg(move || {
                                                rgb(tone(if active() { GRAY } else { PAPER }))
                                            })
                                            .on_press(move || prototype.set(index == 1))
                                            .child(dynamic(move || {
                                                if active() {
                                                    bold(title)
                                                } else {
                                                    label(title).text_color(rgb(tone(MUTED)))
                                                }
                                            }))
                                    },
                                ),
                            )
                        }),
                    )
                    .child(spacer())
                    .child(
                        row()
                            .test_id("View zoom")
                            .tooltip(tip("Zoom"))
                            .bg(move || {
                                rgb(tone(if ed.popup.get() == "Zoom" {
                                    SELECT
                                } else {
                                    PAPER
                                }))
                            })
                            .h(px(24.))
                            .px(px(4.))
                            .rounded(px(5.))
                            .hover(|s| s.bg(rgb(tone(GRAY))))
                            .gap(px(4.))
                            .on_press(move || ed.popup.set("Zoom"))
                            .child(
                                text(move || format!("{}%", ed.zoom.get()))
                                    .text_size(px(11.))
                                    .text_color(rgb(tone(INK))),
                            )
                            .child(down()),
                    )
            },
        ))
}
fn add_button(id: &'static str, populated: impl Fn() -> bool + 'static) -> View {
    button()
        .w(px(24.))
        .h(px(24.))
        .flex_shrink_0()
        .test_id(id)
        .tooltip(tip(id))
        .hover(|v| v.bg(rgb(tone(GRAY))))
        .child(dynamic(move || {
            icon(
                glyph!("paint-add"),
                16.,
                if populated() { INK } else { MUTED },
            )
        }))
}

fn section(title: &'static str) -> View {
    section_row(bold(title))
}

fn section_row(title: Text) -> View {
    row()
        .h(px(40.))
        .pl(px(16.))
        .pr(px(8.))
        .child(title)
        .child(spacer())
}
pub(crate) fn panel(ed: Editor) -> View {
    // Rebuild the inspector only when the available sections change. Paint and
    // geometry edits must preserve input focus and open disclosure state.
    let structure = computed(move || {
        ed.selected.get().and_then(|i| {
            ed.layers.with(|ls| {
                let l = ls.get(i)?;
                Some((
                    (l.kind, l.repeat.is_some()),
                    l.component,
                    l.instance,
                    l.source,
                    l.master_part,
                    l.locked,
                    l.library_link.is_some(),
                    l.style.container,
                    ed.others.with(|ids| !ids.is_empty()),
                    l.flow != 0,
                    l.parent
                        .and_then(|j| ls.get(j))
                        .is_some_and(|p| p.style.container),
                ))
            })
        })
    });
    let prototype = ed.ui.prototype;
    view()
        // The timeline overlays the canvas. Keep the inspector scrollport above it.
        .mb(move || {
            px(if ed.motion.active() {
                ed.motion.strip.height()
            } else {
                0.
            })
        })
        .w(move || px(ed.right_width()))
        .flex_shrink_0()
        .border_l_1()
        .border_color(rgb(tone(LINE)))
        .child(header(prototype, ed))
        .child(divider())
        .child(
            when(move || ed.tool.get() == 6, move || comments::panel(ed)).otherwise(move || {
                when(
                    move || ed.ui.versions.visible(ed),
                    move || workspace::versions::panel(ed),
                )
                .otherwise(move || {
                    scroll().test_id("Inspector scroll").flex_1().child(
                        when(
                            move || !prototype.get() || ed.motion.mode.get() != 1,
                            move || {
                                dynamic(move || {
                                    if ed.motion.mode.get() == 3 {
                                        if ed.ui.inspect.plugins.get() {
                                            return plugins::panel(ed);
                                        }
                                        return view()
                                            .child(dynamic(move || menu::inspect(ed)))
                                            .child(divider())
                                            .child(export(true, ed))
                                            .pb(px(64.));
                                    }
                                    if ed.tool.get() == toolbar::SPEC {
                                        return view().child(section("Spec"));
                                    }
                                    if matches!(ed.tool.get(), 1 | toolbar::CODE) {
                                        return frame_presets(ed, None);
                                    }
                                    if let Some(i) = ed.vector.get().or(ed.selected.get()) {
                                        let _ = structure.get();
                                        properties::properties(ed, i).pb(px(64.))
                                    } else {
                                        view()
                                            .child(page(ed))
                                            .child(divider())
                                            .child(
                                                section("Styles").child(
                                                    add_button(
                                                        "Save page color as variable",
                                                        || false,
                                                    )
                                                    .on_press(move || {
                                                        variables::save_page_color(ed)
                                                    }),
                                                ),
                                            )
                                            .child(divider())
                                            .child(export(false, ed))
                                            .child(divider())
                                            .child(
                                                row()
                                                    .h(px(40.))
                                                    .pl(px(16.))
                                                    .pr(px(8.))
                                                    .gap(px(5.))
                                                    .on_press(move || ed.popup.set("MCP"))
                                                    .child(bold("MCP"))
                                                    .child(
                                                        outline().px(px(4.)).child(
                                                            text(move || {
                                                                tr(ed.control_status.get())
                                                            })
                                                            .text_color(rgb(tone(MUTED)))
                                                            .text_size(px(11.)),
                                                        ),
                                                    )
                                                    .child(spacer())
                                                    .child(
                                                        center()
                                                            .w(px(24.))
                                                            .h(px(24.))
                                                            .test_id("MCP settings")
                                                            .tooltip(tip("MCP settings"))
                                                            .child(icon(
                                                                glyph!("adjustments"),
                                                                16.,
                                                                INK,
                                                            )),
                                                    ),
                                            )
                                            .child(divider())
                                    }
                                })
                            },
                        )
                        .otherwise(move || prototype_panel(ed)),
                    )
                })
            }),
        )
}

pub(crate) fn annotation(ed: Editor, i: usize) -> View {
    let draft = signal(ed.get(i).style.annotation);
    let save = move || {
        let value = draft.get().trim().to_owned();
        if ed.selected.get() == Some(i) && !ed.get(i).locked && value != ed.get(i).style.annotation
        {
            ed.edit(i, |l| l.style.annotation = value);
        }
    };
    view()
        .test_id("Annotation panel")
        .child(section("Annotation"))
        .child(
            view()
                .px(px(16.))
                .gap(px(8.))
                .child(
                    text(ed.get(i).name)
                        .number_of_lines(1)
                        .text_size(px(11.))
                        .text_color(rgb(tone(MUTED))),
                )
                .child(
                    input()
                        .test_id("Annotation note")
                        .multiline(true)
                        .value(move || draft.get())
                        .on_change(move |s: &str| draft.set(s.to_owned()))
                        .p(px(8.))
                        .h(px(88.))
                        .rounded(px(5.))
                        .text_size(px(11.))
                        .text_color(rgb(tone(INK)))
                        .bg(rgb(tone(GRAY))),
                )
                .child(
                    row()
                        .gap(px(8.))
                        .child(
                            button()
                                .h(px(24.))
                                .flex_1()
                                .on_press(move || draft.set(ed.get(i).style.annotation))
                                .child(label("Cancel")),
                        )
                        .child(
                            primary_button()
                                .test_id("Save annotation")
                                .h(px(24.))
                                .flex_1()
                                .on_press(save)
                                .child(bold("Save").text_color(rgb(PAPER))),
                        ),
                ),
        )
}

mod frame_sizes;

pub(crate) fn frame_presets(ed: Editor, target: Option<usize>) -> View {
    view()
        .child(if target.is_none() && ed.tool.get() == toolbar::CODE {
            view()
                .test_id("Code layer panel")
                .pb(px(16.))
                .border_b_1()
                .border_color(rgb(tone(LINE)))
                .child(section("Code layer"))
                .child(
                    view()
                        .px(px(16.))
                        .gap(px(8.))
                        .child(
                            outline()
                                .h(px(24.))
                                .justify_center()
                                .test_id("Open HTML")
                                .on_press(move || {
                                    editor::sheets::open_code(ed, editor::sheets::Format::Html)
                                })
                                .gap(px(8.))
                                .child(icon(glyph!("braces"), 14., INK))
                                .child(label("Open HTML…")),
                        )
                        .child(
                            outline()
                                .h(px(24.))
                                .justify_center()
                                .test_id("Open WGSL")
                                .on_press(move || {
                                    editor::sheets::open_code(ed, editor::sheets::Format::Wgsl)
                                })
                                .gap(px(8.))
                                .child(icon(glyph!("braces"), 14., INK))
                                .child(label("Open WGSL…")),
                        )
                        .child({
                            #[cfg(not(target_arch = "wasm32"))]
                            {
                                outline()
                                    .h(px(24.))
                                    .justify_center()
                                    .test_id("Import HTML as layers")
                                    .on_press(move || project::insert_html(ed))
                                    .gap(px(8.))
                                    .child(icon(glyph!("file"), 14., INK))
                                    .child(label("Import HTML as layers…"))
                            }
                            #[cfg(target_arch = "wasm32")]
                            {
                                view()
                            }
                        })
                        .child(
                            outline()
                                .h(px(24.))
                                .justify_center()
                                .test_id("Build selection")
                                .opacity(move || {
                                    if ed.selected.get().is_some() {
                                        1_f32
                                    } else {
                                        0.4_f32
                                    }
                                })
                                .on_press(move || {
                                    if ed.selected.get().is_some() {
                                        ed.choose(0);
                                        chrome::ask_agent(ed, tr("Build with code"));
                                    }
                                })
                                .gap(px(8.))
                                .child(icon(glyph!("pointer"), 14., INK))
                                .child(label("Build selection")),
                        ),
                )
        } else {
            section("Frame")
        })
        .children(
            frame_sizes::CATEGORIES
                .iter()
                .map(move |&(category, sizes)| {
                    let open = signal(category == "Phone");
                    view()
                        .border_b_1()
                        .border_color(rgb(tone(LINE)))
                        .child(
                            row()
                                .h(px(32.))
                                .pl(px(5.))
                                .gap(px(3.))
                                .hover(|v| v.bg(rgb(tone(GRAY))))
                                .test_id(&format!("presets-{category}"))
                                .on_press(move || open.update(|v| *v = !*v))
                                .child(dynamic(move || {
                                    if open.get() {
                                        icon(glyph!("preset-down"), 16., INK)
                                    } else {
                                        icon(glyph!("preset-right"), 16., 0xb3b3b3)
                                    }
                                }))
                                .child(label(category).number_of_lines(1)),
                        )
                        .child(when(
                            move || open.get(),
                            move || {
                                view().children(sizes.iter().map(move |&(name, w, h)| {
                                    row()
                                        .h(px(32.))
                                        .pl(px(24.))
                                        .pr(px(8.))
                                        .gap(px(4.))
                                        .hover(|v| v.bg(rgb(tone(GRAY))))
                                        .test_id(name)
                                        .on_press(move || {
                                            if let Some(i) = target {
                                                ed.dismiss_popup();
                                                ed.frame_preset(i, w, h);
                                                return;
                                            }
                                            let (cx, cy) = ed.camera.get();
                                            let x = cx.round() as i32 - w / 2;
                                            let y = cy.round() as i32 - h / 2;
                                            ed.draw(
                                                x as f32,
                                                y as f32,
                                                Some(commands::Bounds { x, y, w, h }),
                                            );
                                        })
                                        .child(
                                            label(name)
                                                .flex_1()
                                                .number_of_lines(1)
                                                .test_id(&format!("preset-name-{name}")),
                                        )
                                        .child(
                                            text(format!("{w} × {h}"))
                                                .test_id(&format!("preset-size-{name}"))
                                                .font_family("Inter")
                                                .number_of_lines(1)
                                                .text_size(px(11.))
                                                .text_color(rgb(tone(0xb3b3b3))),
                                        )
                                }))
                            },
                        ))
                }),
        )
}
fn prototype_panel(ed: Editor) -> View {
    // Saving assigns archive IDs. Keep in-progress form input mounted when
    // only storage metadata or unrelated layer properties change.
    let selection = computed(move || {
        let i = ed.selected.get()?;
        ed.layers.with(|layers| {
            let l = layers.get(i)?;
            Some((
                i,
                l.name.clone(),
                l.style.prototype_fixed,
                l.style.prototype_sticky,
                l.interaction.clone(),
                l.target,
                l.target.and_then(|j| layers.get(j)).map(|t| t.name.clone()),
            ))
        })
    });
    let editing = signal(None::<usize>);
    let frames_selected = computed(move || {
        let ids = ed.ids();
        !ids.is_empty()
            && ed.layers.with(|layers| {
                ids.iter().all(|&i| {
                    layers.get(i).is_some_and(|l| {
                        l.kind == 1
                            && !l.is_group
                            && !l.component
                            && !l.instance
                            && l.visible
                            && !l.locked
                    })
                })
            })
    });
    view()
        .child(when(
            move || frames_selected.get(),
            move || {
                view()
                    .child(
                        view().p(px(16.)).child(
                            outline()
                                .test_id("Prototype with Agent")
                                .h(px(24.))
                                .justify_center()
                                .hover(|v| v.bg(rgb(tone(GRAY))))
                                .on_press(move || chat::open_prototype(ed))
                                .child(label("Prototype with Agent")),
                        ),
                    )
                    .child(divider())
            },
        ))
        .child(dynamic(move || {
            let Some((i, _, _, _, _, _, destination)) = selection.get() else {
                return view().p(px(16.)).child(
                    label("Select a layer to add an interaction.").text_color(rgb(tone(MUTED))),
                );
            };
            let layer = untracked(move || ed.get(i));
            let choosing = signal(false);

            let has = layer.target.is_some() || layer.interaction.is_some();
            view()
                .child(
                    row().h(px(48.)).px(px(16.)).child(
                        text(layer.name.clone())
                            .text_size(px(13.))
                            .font_family("Inter")
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(rgb(tone(INK)))
                            .number_of_lines(1)
                            .flex_1(),
                    ),
                )
                .child(divider())
                .child(
                    view()
                        .px(px(16.))
                        .py(px(16.))
                        .gap(px(16.))
                        .child(bold("Preferences").text_size(px(12.)))
                        .child(
                            row()
                                .child(label("Position").text_color(rgb(tone(MUTED))))
                                .child(spacer())
                                .child(
                                    outline()
                                        .w(move || px((ed.right_width() - 96.).clamp(138., 200.)))
                                        .h(px(24.))
                                        .px(px(8.))
                                        .test_id("Prototype position")
                                        .on_press(move |e: &PressEvent| {
                                            paint::open(ed, e, "Prototype position")
                                        })
                                        .child(
                                            label(if layer.style.prototype_sticky {
                                                "Sticky"
                                            } else if layer.style.prototype_fixed {
                                                "Fixed"
                                            } else {
                                                "Scroll with parent"
                                            })
                                            .number_of_lines(1)
                                            .flex_1(),
                                        )
                                        .child(down()),
                                ),
                        ),
                )
                .child(divider())
                .child(
                    section("Interactions").child(
                        button()
                            .test_id("Add interaction")
                            .tooltip(tip("Add interaction"))
                            .w(px(24.))
                            .h(px(24.))
                            .on_press(move || {
                                if has {
                                    choosing.update(|v| *v = !*v)
                                } else {
                                    editing
                                        .update(|v| *v = if *v == Some(i) { None } else { Some(i) })
                                }
                            })
                            .child(icon(glyph!("plus"), 16., INK)),
                    ),
                )
                .child(when(
                    move || has || editing.get() == Some(i),
                    move || {
                        view()
                            .px(px(16.))
                            .pb(px(16.))
                            .gap(px(10.))
                            .child(prototype::settings(ed, i, &layer))
                            .child(
                                outline()
                                    .test_id("Prototype destination")
                                    .tooltip(tip("Prototype destination"))
                                    .h(px(24.))
                                    .px(px(8.))
                                    .on_press(move || choosing.update(|x| *x = !*x))
                                    .child(
                                        text(
                                            destination
                                                .clone()
                                                .unwrap_or_else(|| tr("Choose destination").into()),
                                        )
                                        .number_of_lines(1)
                                        .flex_1()
                                        .text_size(px(11.))
                                        .text_color(rgb(tone(INK))),
                                    )
                                    .child(down()),
                            )
                            .child(when(
                                move || choosing.get(),
                                move || {
                                    let page = ed.page.get();
                                    view().children(
                                        ed.order
                                            .get()
                                            .into_iter()
                                            .filter(move |&j| j != i && ed.get(j).page == page)
                                            .map(move |j| {
                                                button()
                                                    .items_start()
                                                    .h(px(28.))
                                                    .test_id(&format!("destination-{j}"))
                                                    .on_press(move || {
                                                        choosing.set(false);
                                                        ed.edit(i, |l| l.target = Some(j))
                                                    })
                                                    .child(
                                                        text(ed.get(j).name)
                                                            .text_size(px(11.))
                                                            .text_color(rgb(tone(INK)))
                                                            .number_of_lines(1),
                                                    )
                                            }),
                                    )
                                },
                            ))
                            .when(layer.target.is_some() || layer.interaction.is_some(), |v| {
                                v.child(
                                    button()
                                        .on_press(move || {
                                            ed.edit(i, |l| {
                                                editing.set(None);
                                                l.target = None;
                                                l.interaction = None
                                            })
                                        })
                                        .child(label("Remove interaction")),
                                )
                            })
                    },
                ))
        }))
}
