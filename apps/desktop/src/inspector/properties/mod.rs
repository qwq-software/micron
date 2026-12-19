mod draw_stroke;
mod styles;
pub(crate) use styles::styles as style_picker;
mod geometry;
mod nodes;
use super::add_button;
use crate::*;

use geometry::grid_tracks;
mod fields;
pub(crate) use fields::field;
pub(crate) use fields::number;
mod position;
pub use position::axis_menu;
use position::{axis_button, position};
mod sizing;
use sizing::layout;
mod paint_fields;
use paint_fields::{appearance, color};
pub(crate) use paint_fields::{blend_menu, checker};
mod text;
pub(crate) use text::font_menu;
use text::{exposure_editor, typography};
mod flow;
use flow::{dropdown, flow_settings};
pub(crate) mod selection;
use selection::selection_colors;
mod visual;
use visual::advanced_panel;

fn action(id: &'static str, src: &'static str, f: impl Fn() + 'static) -> View {
    button()
        .w(px(24.))
        .flex_shrink_0()
        .h(px(24.))
        .test_id(id)
        .tooltip(tip(match id {
            "Add component variant" => "Add variant",
            "Make component" => "Create component",
            _ => id,
        }))
        .rounded(px(5.))
        .hover(|v| v.bg(rgb(tone(GRAY))))
        .on_press(f)
        .child(icon(src, 16., INK))
}
fn title(name: &'static str) -> View {
    row().h(px(40.)).child(bold(name)).child(spacer())
}
fn caption(name: &'static str) -> Text {
    label(name)
        .h(px(12.))
        .text_size(px(10.))
        .text_color(rgb(if theme::is_dark() {
            tone(MUTED)
        } else {
            0x888888
        }))
}
fn block() -> View {
    view()
        .pl(px(16.))
        .pr(px(8.))
        .pb(px(16.))
        .border_b_1()
        .border_color(rgb(tone(LINE)))
}
fn option(
    name: &'static str,
    active: impl Fn() -> bool + Copy + 'static,
    run: impl Fn() + 'static,
) -> View {
    row()
        .test_id(name)
        .tooltip(tip(name))
        .h(px(24.))
        .gap(px(6.))
        .on_press(run)
        .child(dynamic(move || {
            icon(
                if active() {
                    glyph!("check")
                } else {
                    glyph!("paint-add")
                },
                14.,
                if active() { BLUE } else { MUTED },
            )
        }))
        .child(label(name))
}

fn toggle(
    name: &'static str,
    active: impl Fn() -> bool + Copy + 'static,
    run: impl Fn() + 'static,
) -> View {
    row()
        .h(px(41.))
        .pl(px(16.))
        .pr(px(12.))
        .border_b_1()
        .border_color(rgb(tone(LINE)))
        .on_press(run)
        .child(bold(name).text_color(move || rgb(tone(if active() { INK } else { MUTED }))))
        .child(spacer())
        .child(dynamic(move || {
            icon(
                if active() {
                    glyph!("paint-remove")
                } else {
                    glyph!("paint-add")
                },
                16.,
                if active() { INK } else { MUTED },
            )
        }))
}
// Extend the title hit target through the left gutter, keeping actions separate.
fn paint_title(id: &'static str) -> View {
    row()
        .test_id(id)
        .flex_1()
        .h(px(32.))
        .ml(px(-16.))
        .pl(px(16.))
}

pub(super) fn format_disclosure(ed: Editor) -> View {
    section_disclosure(ed, "Export format", "Add export format", move |e| {
        paint::open(ed, e, "Add export format")
    })
}

fn paint_disclosure(ed: Editor, menu: &'static str, open: Signal<bool>) -> View {
    section_disclosure(ed, menu, menu, move |e: &PressEvent| {
        if menu == "Effect type"
            && ed
                .selected
                .get()
                .is_some_and(|i| ed.get(i).style.extra_effects.len() >= 31)
        {
            ed.notify("Effect limit reached");
            return;
        }
        open.set(true);
        ed.ui.paint_index.set(None);
        paint::open(ed, e, menu)
    })
}
fn section_disclosure(
    ed: Editor,
    title: &'static str,
    menu: &'static str,
    press: impl Fn(&PressEvent) + 'static,
) -> View {
    button()
        .test_id(if menu == "Effect type" {
            "Effects menu"
        } else {
            menu
        })
        .tooltip(tip(title))
        .w(px(16.))
        .h(px(24.))
        .bg(move || {
            rgb(tone(if ed.popup.get() == menu {
                SELECT
            } else {
                PAPER
            }))
        })
        .rounded(px(5.))
        .hover(|v| v.bg(rgb(tone(GRAY))))
        .on_press(press)
        .child(dynamic(move || {
            icon(
                glyph!("chevron-down"),
                10.,
                if ed.popup.get() == menu { BLUE } else { INK },
            )
        }))
}

fn style_action(
    ed: Editor,
    id: &'static str,
    menu: &'static str,
    open: Signal<bool>,
    populated: impl Fn() -> bool + Copy + 'static,
    hover: Signal<bool>,
) -> View {
    let active = move || ed.popup.get() == menu;
    button()
        .w(px(24.))
        .h(px(24.))
        .mr(px(4.))
        .test_id(id)
        .tooltip(tip(id))
        .opacity(move || {
            if populated() || hover.get() || active() {
                1_f32
            } else {
                0_f32
            }
        })
        .bg(move || rgb(tone(if active() { SELECT } else { PAPER })))
        .rounded(px(5.))
        .hover(|v| v.bg(rgb(tone(GRAY))))
        .on_press(move |e: &PressEvent| {
            open.set(true);
            paint::open(ed, e, menu);
        })
        .child(dynamic(move || {
            icon(
                glyph!("paint-styles"),
                16.,
                if active() { BLUE } else { INK },
            )
        }))
}

mod sections;
// Keep the bottom paint in the native fields used by the renderer.
fn remove_base(l: &mut Layer, kind: usize) {
    let next = l
        .style
        .paints
        .iter()
        .position(|p| p.kind == kind)
        .map(|n| l.style.paints.remove(n));
    if kind == 0 {
        l.filled = next.as_ref().is_some_and(|p| !p.hidden);
        l.bindings.remove("Fill");
        l.style.gradient = 0;
        l.style.bitmap = None;
        l.style.stops.clear();
        if let Some(p) = &next {
            l.fill = p.color;
            l.style.alpha = p.alpha;
        }
    } else {
        l.stroke = next.as_ref().is_some_and(|p| !p.hidden);
        if let Some(p) = &next {
            l.style.stroke_color = p.color;
            l.style.stroke_alpha = p.alpha;
        }
    }
}

fn layer_properties(ed: Editor, i: usize, l: &Layer, draw: bool) -> View {
    let frame = !draw
        && l.kind == 1
        && !l.is_group
        && !l.component
        && !l.instance
        && !l.locked
        && l.style.contours.is_none()
        && ed.others.with_untracked(Vec::is_empty);
    let category = if l.is_group {
        "Group"
    } else {
        editor::TOOLS.get(l.kind).copied().unwrap_or("Vector")
    };
    let named = l.component || l.instance || l.source.is_some() || l.style.bitmap.is_some();
    let shape_actions = !draw
        && (matches!(l.kind, 2 | 7) || !l.points.is_empty())
        && !l.instance
        && !l.component
        && l.style.bitmap.is_none()
        && l.style.contours.is_none();
    view()
        .child(
            view()
                .pl(px(16.))
                .pr(px(8.))
                .pt(px(4.))
                .pb(px(if l.component || l.source.is_some() || l.kind == 4 {
                    8.
                } else {
                    4.
                }))
                .border_b_1()
                .border_color(rgb(tone(LINE)))
                .child(
                    row()
                        .h(px(40.))
                        .gap(px(4.))
                        .child(
                            text(move || {
                                if named {
                                    ed.get(i).name
                                } else {
                                    tr(category).to_owned()
                                }
                            })
                            .test_id("Inspector layer title")
                            .text_size(px(if draw { 13. } else { 11. }))
                            .font_family("Inter")
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(rgb(tone(INK)))
                            .number_of_lines(1)
                            .flex_shrink(1.),
                        )
                        .when(!frame, |v| v.child(spacer()))
                        .when(frame, |v| {
                            v.child(
                                button()
                                    .test_id("Frame presets")
                                    .tooltip(tip("Frame presets"))
                                    .w(px(16.))
                                    .h(px(24.))
                                    .on_press(move || ed.popup.set("Frame presets"))
                                    .child(down()),
                            )
                            .child(spacer())
                            .child(action("Build with code", glyph!("code"), move || {
                                chrome::ask_agent(ed, tr("Build with code"))
                            }))
                            .child(action("Make component", glyph!("components"), move || {
                                context::run(ed, "Create component")
                            }))
                            .child(action(
                                "More",
                                glyph!("dots"),
                                move || ed.popup.set("Layer"),
                            ))
                        })
                        .when(shape_actions, |v| {
                            v.child(action("Make component", glyph!("components"), move || {
                                context::run(ed, "Create component")
                            }))
                            .child(
                                button()
                                    .w(px(24.))
                                    .h(px(24.))
                                    .test_id("Mask selection")
                                    .tooltip(tip("Use as mask"))
                                    .on_press(move || boolean::apply(ed, "Use as mask"))
                                    .child(icon(glyph!("boolean-mask"), 16., INK)),
                            )
                            .child(
                                row()
                                    .gap(px(1.))
                                    .child(
                                        button()
                                            .w(px(24.))
                                            .h(px(24.))
                                            .test_id("Union selection")
                                            .tooltip(tip("Union"))
                                            .on_press(move || boolean::apply(ed, "Union"))
                                            .child(icon(glyph!("boolean-union"), 16., INK)),
                                    )
                                    .child(
                                        button()
                                            .test_id("More")
                                            .tooltip(tip("Boolean operations"))
                                            .w(px(16.))
                                            .h(px(24.))
                                            .on_press(move || ed.popup.set("Boolean operations"))
                                            .child(down()),
                                    ),
                            )
                            .child(action(
                                "Edit layer",
                                glyph!("edit-vector"),
                                move || gestures::vector::edit_object(ed),
                            ))
                        })
                        .when(!shape_actions && !frame, |v| {
                            v.child(
                                if l.component
                                    && !l.instance
                                    && l.master_part.is_none()
                                    && l.library_link.is_none()
                                    && !l.locked
                                {
                                    action("Add component variant", glyph!("diamond"), move || {
                                        variants::add_from_master(ed, i)
                                    })
                                } else {
                                    action("Duplicate", glyph!("square-plus"), move || {
                                        ed.paste(true)
                                    })
                                },
                            )
                            .child(action(
                                "Component configuration",
                                glyph!("adjustments"),
                                move || ed.popup.set("Component configuration"),
                            ))
                            .child(action(
                                "More",
                                glyph!("dots"),
                                move || ed.popup.set("Layer"),
                            ))
                        }),
                )
                .when(
                    l.master_part.is_none()
                        && untracked(|| ed.ancestors_match(i, |_, p| p.component && !p.instance)),
                    |v| v.child(exposure_editor(ed, i, l.kind == 4)),
                )
                .when(l.component || l.source.is_some(), |v| {
                    v.child(dynamic(move || variants::panel(ed, i)))
                })
                .when(l.kind == 4, |v| {
                    v.child(
                        field().child(
                            input()
                                .text_color(rgb(tone(INK)))
                                .flex_1()
                                .test_id("Text content")
                                .on_selection_change(move |s: &ui::element::Selection| {
                                    advanced::selection(ed, i, s)
                                })
                                .value(move || ed.get(i).content)
                                .text_size(px(11.))
                                .text_color(rgb(tone(INK)))
                                .on_change(move |s: &str| ed.edit(i, |l| l.content = s.into())),
                        ),
                    )
                }),
        )
        .when(ed.motion.active(), |v| v.child(motion::animations(ed, i)))
        .when(l.kind == 4 && !draw && !ed.motion.active(), |v| {
            v.child(typography(ed, i))
        })
        .child(when(
            move || ed.spacing_enabled(3),
            move || {
                block().child(title("Distribute")).child(
                    row()
                        .gap(px(8.))
                        .child(
                            button()
                                .h(px(24.))
                                .flex_1()
                                .test_id("Distribute horizontally")
                                .tooltip(tip("Distribute horizontally"))
                                .on_press(move || ed.distribute(true))
                                .child(icon(glyph!("spacing-x"), 16., INK)),
                        )
                        .child(
                            button()
                                .h(px(24.))
                                .flex_1()
                                .test_id("Distribute vertically")
                                .tooltip(tip("Distribute vertically"))
                                .on_press(move || ed.distribute(false))
                                .child(icon(glyph!("spacing-y"), 16., INK)),
                        )
                        .child(when(
                            move || ed.can_tidy(),
                            move || {
                                outline()
                                    .h(px(24.))
                                    .px(px(6.))
                                    .gap(px(4.))
                                    .test_id("Tidy up")
                                    .tooltip(tip("Tidy up"))
                                    .on_press(move || ed.tidy())
                                    .child(icon(glyph!("layout-grid"), 14., INK))
                                    .child(label("Tidy up"))
                            },
                        )),
                )
            },
        ))
        .child(when(
            move || variants::eligible(ed),
            move || {
                block().child(
                    button()
                        .test_id("Combine as variants")
                        .tooltip(tip("Combine as variants"))
                        .h(px(28.))
                        .on_press(move || variants::combine(ed))
                        .child(
                            row()
                                .gap(px(6.))
                                .child(icon(glyph!("components"), 14., PURPLE))
                                .child(label("Combine as variants").text_color(rgb(PURPLE))),
                        ),
                )
            },
        ))
        .child(dynamic(move || library::dependency(ed, i)))
        .child(dynamic(move || library::instance_controls(ed, i)))
        .child(if ed.motion.active() {
            motion::transform(ed, i)
        } else {
            position(ed, i)
        })
        .child(layout(ed, i))
        .child(when(
            move || ed.get(i).style.bitmap.is_some(),
            move || {
                let movie = ed.get(i).style.bitmap.is_some_and(|b| b.video.is_some());
                block()
                    .child(title(if movie { "Video" } else { "Image" }))
                    .when(movie, |v| {
                        v.child(option(
                            "Autoplay",
                            move || ed.get(i).style.playback.autoplay,
                            move || ed.edit(i, |l| l.style.playback.autoplay ^= true),
                        ))
                        .child(option(
                            "Loop",
                            move || ed.get(i).style.playback.looping,
                            move || ed.edit(i, |l| l.style.playback.looping ^= true),
                        ))
                        .child(option(
                            "Sound",
                            move || ed.get(i).style.playback.sound,
                            move || ed.edit(i, |l| l.style.playback.sound ^= true),
                        ))
                    })
                    .child(
                        view()
                            .child(
                                button()
                                    .on_press(move || {
                                        media::choose_fill(ed, Some(i), None, Some(movie))
                                    })
                                    .child(label(if movie {
                                        "Replace video"
                                    } else {
                                        "Replace image"
                                    })),
                            )
                            .child(
                                row().gap(px(3.)).children(
                                    ["Fill", "Fit", "Crop", "Stretch", "Tile"]
                                        .into_iter()
                                        .take(if movie { 4 } else { 5 })
                                        .enumerate()
                                        .map(move |(n, name)| {
                                            button()
                                                .test_id(&format!("image-{name}"))
                                                .h(px(24.))
                                                .flex_1()
                                                .bg(move || {
                                                    rgb(tone(if ed.get(i).style.image_mode == n {
                                                        SELECT
                                                    } else {
                                                        GRAY
                                                    }))
                                                })
                                                .on_press(move || {
                                                    ed.edit(i, |l| l.style.image_mode = n)
                                                })
                                                .child(label(name))
                                        }),
                                ),
                            ),
                    )
                    .child(when(
                        move || ed.get(i).style.image_mode == 2,
                        move || {
                            view()
                                .pt(px(8.))
                                .gap(px(6.))
                                .child(caption("Zoom % · Position X / Y %"))
                                .child(number(
                                    ed,
                                    i,
                                    "Crop zoom",
                                    "Zoom",
                                    |l| l.style.crop_zoom,
                                    |l, n| l.style.crop_zoom = n.clamp(100, 800),
                                ))
                                .child(row().gap(px(8.)).children([0, 1].map(move |a| {
                                    number(
                                        ed,
                                        i,
                                        ["Crop X", "Crop Y"][a],
                                        ["X", "Y"][a],
                                        move |l| l.style.crop_position[a],
                                        move |l, n| l.style.crop_position[a] = n.clamp(0, 100),
                                    )
                                })))
                        },
                    ))
            },
        ))
        .when(l.kind != 5, |v| v.child(appearance(ed, i)))
}

pub fn properties(ed: Editor, i: usize) -> View {
    let draw = ed.motion.mode.get() == 0;
    let fill_open = signal(true);
    let fill_header = signal(false);
    let stroke_header = signal(false);
    let effect_header = signal(false);
    let hover_fill = signal(false);
    let hover_stroke = signal(false);
    let stroke = signal(false);
    let stroke_open = signal(true);
    let has_strokes = move || {
        let layer = ed.get(i);
        stroke.get() || layer.stroke || layer.style.paints.iter().any(|p| p.kind == 1)
    };
    let has_effects = move || {
        let layer = ed.get(i);
        layer.shadow || layer.style.paints.iter().any(|p| p.kind == 2)
    };
    let effects_open = signal(true);
    let fill = signal(false);
    let has_fills = move || {
        fill.get()
            || ed.layers.with(|ls| {
                ls.get(i)
                    .is_some_and(|l| l.filled || l.style.paints.iter().any(|p| p.kind == 0))
            })
    };
    let l = ed.layers.with_untracked(|ls| ls[i].clone());
    if let Some(sheet) = &l.style.sheet
        && ed.others.with_untracked(Vec::is_empty)
    {
        let header = crate::inspector::section_row(
            bold(if sheet.code() { "Code" } else { "Spec" }).test_id("Sheet title"),
        )
        .test_id("Sheet properties")
        .border_b_1()
        .border_color(rgb(tone(LINE)))
        .when(sheet.code(), |v| {
            v.child(dynamic(move || {
                ed.layers
                    .with(|ls| match ls.get(i).and_then(|l| l.style.sheet.as_ref()) {
                        Some(document::CanvasSheet::Wgsl(_)) => caption("Shader").mr(px(8.)),
                        Some(document::CanvasSheet::Code(s)) if !s.is_empty() => {
                            caption("HTML + CSS").mr(px(8.))
                        }
                        _ => caption(""),
                    })
            }))
            .child(action("Edit layer", glyph!("sheet-expand"), move || {
                ed.edit_leaf(i);
            }))
        });
        return view()
            .child(header)
            .child(position(ed, i))
            .when(sheet.code(), |v| {
                v.child(layout(ed, i)).child(appearance(ed, i))
            })
            .when(!sheet.code(), |v| {
                v.child(crate::inspector::export(false, ed))
            });
    }
    if l.kind == document::SLICE_KIND {
        return view()
            .child(
                block().child(
                    row()
                        .h(px(40.))
                        .child(bold("Slice").test_id("Inspector layer title")),
                ),
            )
            .child(position(ed, i))
            .child(layout(ed, i))
            .child(crate::inspector::export(true, ed));
    }
    if l.repeat.is_some() {
        let size = ed.branch_of(vec![i]).len().saturating_sub(1).max(1);
        let limit = commands::repeat::count_limit(size).max(1);
        return view()
            .child(
                block().child(
                    row()
                        .h(px(40.))
                        .child(text(move || ed.get(i).name).text_size(px(13.))),
                ),
            )
            .child(position(ed, i))
            .child(layout(ed, i))
            .child(
                block()
                    .gap(px(8.))
                    .child(title("Transform"))
                    .children([("Linear repeat", false), ("Radial repeat", true)].map(
                        move |(name, radial)| {
                            option(
                                name,
                                move || ed.get(i).repeat.is_some_and(|r| r.radial == radial),
                                move || {
                                    ed.edit(i, |l| {
                                        if let Some(r) = &mut l.repeat {
                                            r.radial = radial
                                        }
                                    })
                                },
                            )
                        },
                    ))
                    .child(caption("Repetitions"))
                    .child(number(
                        ed,
                        i,
                        "Repetitions",
                        "#",
                        |l| l.repeat.map_or(1, |r| r.count),
                        move |l, v| {
                            if let Some(r) = &mut l.repeat {
                                r.count = v.clamp(1, limit)
                            }
                        },
                    ))
                    .child(dynamic(move || {
                        caption(if ed.get(i).repeat.is_some_and(|r| r.radial) {
                            "Center"
                        } else {
                            "Spacing"
                        })
                    }))
                    .child(
                        row()
                            .gap(px(8.))
                            .child(number(
                                ed,
                                i,
                                "Offset X",
                                "X",
                                |l| l.repeat.map_or(0, |r| r.dx),
                                |l, v| {
                                    if let Some(r) = &mut l.repeat {
                                        r.dx = v.clamp(-100000, 100000)
                                    }
                                },
                            ))
                            .child(number(
                                ed,
                                i,
                                "Offset Y",
                                "Y",
                                |l| l.repeat.map_or(0, |r| r.dy),
                                |l, v| {
                                    if let Some(r) = &mut l.repeat {
                                        r.dy = v.clamp(-100000, 100000)
                                    }
                                },
                            )),
                    )
                    .child(when(
                        move || ed.get(i).repeat.is_some_and(|r| r.radial),
                        move || {
                            number(
                                ed,
                                i,
                                "Angle",
                                "°",
                                |l| l.repeat.map_or(0, |r| r.angle),
                                |l, v| {
                                    if let Some(r) = &mut l.repeat {
                                        r.angle = v.clamp(-360, 360)
                                    }
                                },
                            )
                        },
                    ))
                    .child(
                        outline()
                            .test_id("Apply transforms to selection")
                            .h(px(28.))
                            .justify_center()
                            .on_press(move || {
                                if let Err(msg) = ed.apply_repeat(i) {
                                    ed.notify(msg)
                                }
                            })
                            .child(label("Apply transforms to selection")),
                    ),
            )
            .child(crate::inspector::export(false, ed));
    }
    let editing = ed.vector.get() == Some(i);
    let panel = if editing {
        view().child(nodes::inspector(ed, i))
    } else {
        layer_properties(ed, i, &l, draw).when(
            draw && !l.locked && ed.others.with_untracked(Vec::is_empty),
            |v| {
                v.child(
                    block().pb(px(0.)).child(
                        title("Transform").child(
                            button()
                                .test_id("Wrap with transform")
                                .tooltip(tip("Wrap with transform"))
                                .w(px(24.))
                                .h(px(24.))
                                .rounded(px(5.))
                                .hover(|s| s.bg(rgb(tone(GRAY))))
                                .on_press(move |e: &PressEvent| {
                                    paint::open(ed, e, "Wrap with transform")
                                })
                                .child(icon(glyph!("paint-add"), 16., INK)),
                        ),
                    ),
                )
            },
        )
    };
    let panel = panel
        .when((draw || ed.motion.active()) && l.kind == 4, |v| {
            v.child(text::draw_typography(ed, i))
        })
        .child(
            block()
                .pb(move || {
                    px(if !fill_open.get() || !has_fills() {
                        0.
                    } else if draw {
                        12.
                    } else {
                        16.
                    })
                })
                .child(
                    row()
                        .h(px(40.))
                        .on_mouse_enter(move |_: &MouseEvent| fill_header.set(true))
                        .on_mouse_leave(move |_: &MouseEvent| fill_header.set(false))
                        .child(
                            paint_title("Expand Fill")
                                .on_press(move || {
                                    if has_fills() {
                                        fill_open.update(|v| *v = !*v)
                                    } else {
                                        fill_open.set(true);
                                        ed.mutate(|l| l.filled = true);
                                    }
                                })
                                .child(bold("Fill").text_color(move || {
                                    rgb(tone(if has_fills() { INK } else { MUTED }))
                                })),
                        )
                        .child(style_action(
                            ed,
                            "Fill styles",
                            "Fill library",
                            fill_open,
                            has_fills,
                            fill_header,
                        ))
                        .child(add_button("Add fill", has_fills).on_press(move || {
                            fill_open.set(true);
                            if ed.get(i).filled {
                                visual::add_paint(ed, i, 0)
                            } else {
                                ed.edit(i, |l| l.filled = true)
                            }
                        }))
                        .when(draw, |v| {
                            v.child(paint_disclosure(ed, "Fill type", fill_open))
                        }),
                )
                .child(when(
                    move || draw && fill_open.get(),
                    move || visual::paints(ed, i, 0),
                ))
                .child(when(
                    move || fill_open.get() && has_fills(),
                    move || {
                        row()
                            .pt(px(if draw { 0. } else { 4. }))
                            .gap(px(4.))
                            .when(draw, |v| {
                                v.on_mouse_enter(move |_: &MouseEvent| hover_fill.set(true))
                                    .on_mouse_leave(move |_: &MouseEvent| hover_fill.set(false))
                            })
                            .child(color(ed, i, false, "Fill color", hover_fill))
                            .child(
                                button()
                                    .w(px(24.))
                                    .h(px(24.))
                                    .test_id("Toggle fill")
                                    .when(draw, |v| {
                                        v.opacity(move || {
                                            if hover_fill.get() || !ed.get(i).filled {
                                                1_f32
                                            } else {
                                                0_f32
                                            }
                                        })
                                    })
                                    .tooltip(tip("Toggle fill visibility"))
                                    .on_press(move || {
                                        fill.set(true);
                                        ed.edit(i, |l| l.filled = !l.filled)
                                    })
                                    .child(dynamic(move || {
                                        icon(
                                            if ed.get(i).filled {
                                                glyph!("paint-visible")
                                            } else {
                                                glyph!("eye-closed")
                                            },
                                            16.,
                                            INK,
                                        )
                                    })),
                            )
                            .child(action("Remove fill", glyph!("paint-remove"), move || {
                                ed.popup.set("");
                                fill.set(ed.get(i).style.paints.iter().any(|p| p.kind == 0));
                                ed.edit(i, |l| remove_base(l, 0))
                            }))
                    },
                )),
        )
        .child(when(
            move || !draw && fill_open.get(),
            move || visual::paints(ed, i, 0),
        ));
    let panel = panel
        .child(
            row()
                .h(px(41.))
                .on_mouse_enter(move |_: &MouseEvent| stroke_header.set(true))
                .on_mouse_leave(move |_: &MouseEvent| stroke_header.set(false))
                .pl(px(16.))
                .pr(px(8.))
                .border_b_1()
                .border_color(move || {
                    rgb(tone(if stroke_open.get() && has_strokes() {
                        PAPER
                    } else {
                        LINE
                    }))
                })
                .child(
                    paint_title("Expand Stroke")
                        .on_press(move || {
                            if !has_strokes() {
                                stroke_open.set(true);
                                ed.mutate(|l| l.stroke = true)
                            } else {
                                stroke_open.update(|b| *b = !*b)
                            }
                        })
                        .child(bold("Stroke").text_color(move || {
                            rgb(tone(if has_strokes() { INK } else { MUTED }))
                        })),
                )
                .child(style_action(
                    ed,
                    "Stroke styles",
                    "Stroke library",
                    stroke_open,
                    has_strokes,
                    stroke_header,
                ))
                .child(add_button("Add stroke", has_strokes).on_press(move || {
                    stroke_open.set(true);
                    if ed.get(i).stroke {
                        visual::add_paint(ed, i, 1)
                    } else {
                        stroke.set(false);
                        ed.mutate(|l| l.stroke = true)
                    }
                }))
                .when(draw, |v| {
                    v.child(paint_disclosure(ed, "Stroke type", stroke_open))
                }),
        )
        .child(when(
            move || stroke_open.get(),
            move || {
                view()
                    .child(when(has_strokes, move || {
                        block()
                            .gap(px(if draw { 0. } else { 8. }))
                            .pt(px(if draw { 0. } else { 3. }))
                            .when(draw, |v| v.child(visual::paints(ed, i, 1)))
                            .child(
                                row()
                                    .gap(px(4.))
                                    .when(draw, |v| {
                                        v.on_mouse_enter(move |_: &MouseEvent| {
                                            hover_stroke.set(true)
                                        })
                                        .on_mouse_leave(
                                            move |_: &MouseEvent| hover_stroke.set(false),
                                        )
                                    })
                                    .child(color(ed, i, false, "Stroke color", hover_stroke))
                                    .child(
                                        button()
                                            .test_id("Toggle stroke")
                                            .when(draw, |v| {
                                                v.opacity(move || {
                                                    if hover_stroke.get() || !ed.get(i).stroke {
                                                        1_f32
                                                    } else {
                                                        0_f32
                                                    }
                                                })
                                            })
                                            .tooltip(tip("Toggle stroke visibility"))
                                            .w(px(24.))
                                            .h(px(24.))
                                            .on_press(move || {
                                                stroke.set(true);
                                                let next = !ed.get(i).stroke;
                                                ed.mutate(|l| l.stroke = next)
                                            })
                                            .child(dynamic(move || {
                                                icon(
                                                    if ed.get(i).stroke {
                                                        glyph!("paint-visible")
                                                    } else {
                                                        glyph!("eye-closed")
                                                    },
                                                    16.,
                                                    INK,
                                                )
                                            })),
                                    )
                                    .child(action(
                                        "Remove stroke",
                                        glyph!("paint-remove"),
                                        move || {
                                            ed.popup.set("");
                                            stroke.set(
                                                ed.get(i).style.paints.iter().any(|p| p.kind == 1),
                                            );
                                            ed.mutate(|l| remove_base(l, 1))
                                        },
                                    )),
                            )
                            .when(draw, |v| v.child(draw_stroke::controls(ed, i).mt(px(4.))))
                            .when(!draw, |v| v.child(draw_stroke::compact_controls(ed, i)))
                            .when(!draw && !ed.motion.active(), |v| {
                                v.child(when(
                                    move || {
                                        !ed.get(i).points.is_empty() && !ed.get(i).closed_outline()
                                    },
                                    move || draw_stroke::endpoints(ed, i),
                                ))
                            })
                    }))
                    .when(!draw, |v| v.child(visual::paints(ed, i, 1)))
            },
        ));
    if l.kind == 5 {
        return panel
            .child(
                row()
                    .h(px(44.))
                    .px(px(8.))
                    .border_b_1()
                    .border_color(rgb(tone(LINE)))
                    .child(menu::delivery::button_for(ed, i)),
            )
            .child(crate::inspector::export(false, ed));
    }
    if editing {
        return panel;
    }
    panel
        .child(
            row()
                .h(px(41.))
                .on_mouse_enter(move |_: &MouseEvent| effect_header.set(true))
                .on_mouse_leave(move |_: &MouseEvent| effect_header.set(false))
                .pl(px(16.))
                .pr(px(8.))
                .border_b_1()
                .border_color(move || {
                    rgb(tone(if effects_open.get() && has_effects() {
                        PAPER
                    } else {
                        LINE
                    }))
                })
                .child(
                    paint_title("Expand Effects")
                        .on_press(move |e: &PressEvent| {
                            if has_effects() {
                                effects_open.update(|v| *v = !*v)
                            } else {
                                effects_open.set(true);
                                ed.ui.paint_index.set(None);
                                paint::open(ed, e, "Effect type")
                            }
                        })
                        .child(bold("Effects").text_color(move || {
                            rgb(tone(if has_effects() { INK } else { MUTED }))
                        })),
                )
                .child(style_action(
                    ed,
                    "Effect styles",
                    "Effect styles",
                    effects_open,
                    has_effects,
                    effect_header,
                ))
                .child(
                    add_button("Add effect", has_effects).on_press(move |e: &PressEvent| {
                        effects_open.set(true);
                        if ed.get(i).style.extra_effects.len() >= 31 {
                            ed.notify("Effect limit reached");
                            return;
                        }
                        ed.ui.paint_index.set(None);
                        if draw {
                            ed.popup.set("");
                            ed.mutate(|l| l.add_effect(1));
                        } else {
                            paint::open(ed, e, "Effect type");
                        }
                    }),
                )
                .when(draw, |v| {
                    v.child(paint_disclosure(ed, "Effect type", effects_open))
                }),
        )
        .child(when(
            move || effects_open.get(),
            move || {
                view()
                    .child(when(
                        move || ed.get(i).shadow,
                        move || dynamic(move || sections::effect_list(ed, i)),
                    ))
                    .child(visual::paints(ed, i, 2))
            },
        ))
        .child(untracked(|| advanced_panel(ed, i)))
        .child(selection_colors(ed))
        .when(l.kind == 1 || l.component || l.guide, |v| {
            v.child(sections::guides(ed, i))
        })
        .child(crate::inspector::export(false, ed))
}

pub fn popover(ed: Editor, menu: &'static str) -> View {
    let target = if menu == "Edit width profile" {
        ed.vector.get().or(ed.selected.get())
    } else {
        ed.selected.get()
    };
    let Some(i) = target else {
        return view();
    };
    let config = menu == "Component configuration";
    let l = untracked(|| ed.get(i));
    let k = ed.ui.paint_index.get_untracked().unwrap_or(0);
    let fx = l
        .style
        .effect_at(k)
        .unwrap_or_else(|| document::Effect::new(1));
    let profile = menu == "Edit width profile";
    let stroke = menu == "Stroke settings";
    let smooth = menu == "Corner smoothing";
    let guide = menu == "Guide settings";
    let extra = menu == "Shadow settings";
    let header = if guide {
        paint::GUIDES[l.style.guide]
    } else if extra {
        "Drop shadow"
    } else if config || smooth || profile || stroke {
        menu
    } else {
        paint::EFFECTS[fx.effect]
    };
    let panel = view()
        .absolute()
        .right(move || px(ed.right_width() + 1.))
        .w(px(if config { 320. } else { 240. }))
        .rounded(px(12.))
        .shadow_md()
        .bg(rgb(tone(PAPER)))
        .child(
            row()
                .pl(px(16.))
                .pr(px(8.))
                .h(px(40.))
                .when(
                    !config && !guide && !extra && !smooth && !profile && !stroke,
                    |v| {
                        v.child(icon(paint::effect_icon(fx.effect), 16., INK))
                            .child(view().w(px(6.)))
                    },
                )
                .child(bold(header))
                .child(spacer())
                .child(action("Close settings", glyph!("x"), move || {
                    ed.popup.set("")
                })),
        )
        .child(divider());
    let body = view()
        .p(px(if config { 16. } else { 14. }))
        .gap(px(if config { 16. } else { 8. }));
    if config {
        return panel.top(px(80.)).child(
            body.children([false, true].into_iter().map(move |link| {
                let id = if link { "Link" } else { "Description" };
                let draft = signal(if link {
                    untracked(|| ed.get(i).style.link)
                } else {
                    untracked(|| ed.get(i).style.description)
                });
                let save = move || {
                    let val = draft.get();
                    let style = ed.get(i).style;
                    if val != if link { style.link } else { style.description } {
                        ed.edit(i, |l| {
                            if link {
                                l.style.link = val
                            } else {
                                l.style.description = val
                            }
                        });
                    }
                };
                let selection = signal((0usize, 0usize));
                view().gap(px(8.)).child(bold(id)).child(
                    view()
                        .rounded(px(5.))
                        .border_1()
                        .border_color(rgb(tone(if link { GRAY } else { LINE })))
                        .overflow_hidden()
                        .child(
                            input()
                                .multiline(!link)
                                .on_selection_change(move |s: &ui::element::Selection| {
                                    selection.set((s.start as usize, s.end as usize))
                                })
                                .text_color(rgb(tone(INK)))
                                .test_id(id)
                                .text_size(px(11.))
                                .bg(rgb(tone(GRAY)))
                                .rounded(px(5.))
                                .p(px(8.))
                                .h(px(if link { 24. } else { 112. }))
                                .auto_focus(!link)
                                .placeholder(tr(if link {
                                    "Link to documentation"
                                } else {
                                    "How to use this component"
                                }))
                                .value(move || draft.get())
                                .on_change(move |s: &str| draft.set(s.to_owned()))
                                .on_submit(move |_: &str| save())
                                .on_blur(save),
                        )
                        .when(!link, |v| {
                            v.child(divider()).child(
                                row().h(px(40.)).px(px(4.)).gap(px(2.)).children(
                                    [
                                        ("B", "**", "**"),
                                        ("I", "*", "*"),
                                        ("S", "~~", "~~"),
                                        ("H₁", "# ", ""),
                                        ("•", "- ", ""),
                                        ("1.", "1. ", ""),
                                        ("↗", "[", "](https://)"),
                                        ("<>", "`", "`"),
                                        ("{ }", "```\n", "\n```"),
                                    ]
                                    .into_iter()
                                    .map(
                                        move |(name, prefix, suffix)| {
                                            button()
                                                .test_id(&format!("Description {name}"))
                                                .w(px(28.))
                                                .h(px(28.))
                                                .on_press(move || {
                                                    let old = draft.get();
                                                    let (a, b) = selection.get();
                                                    let offset = |n: usize| {
                                                        let mut unit = 0;
                                                        for (idx, ch) in old.char_indices() {
                                                            if unit >= n {
                                                                return idx;
                                                            }
                                                            unit += ch.len_utf16();
                                                        }
                                                        old.len()
                                                    };
                                                    let (a, b) =
                                                        (offset(a.min(b)), offset(a.max(b)));
                                                    let val = format!(
                                                        "{}{prefix}{}{suffix}{}",
                                                        &old[..a],
                                                        &old[a..b],
                                                        &old[b..]
                                                    );
                                                    if val.len() <= 4096 {
                                                        draft.set(val);
                                                        save();
                                                    }
                                                })
                                                .child(bold(name).text_size(px(13.)))
                                        },
                                    ),
                                ),
                            )
                        }),
                )
            }))
            .when(l.component && !l.instance, |v| {
                v.child(structure::preferred_editor(ed, i))
            }),
        );
    }
    let strip = if ed.motion.active() {
        ed.motion.strip.height()
    } else {
        0.
    };
    let desired = if stroke {
        344.
    } else if profile {
        248.
    } else if smooth {
        93.
    } else if guide {
        if l.style.guide == 0 { 93. } else { 157. }
    } else if extra || fx.effect < 2 {
        244.
    } else if matches!(fx.effect, 4 | 5 | 8) {
        228.
    } else if matches!(fx.effect, 6 | 7 | 9) {
        142.
    } else {
        93.
    };
    let (top, available) =
        sections::placement(ed.cursor.get().1, window().height.0, strip, desired);
    let panel = panel.test_id("Property settings").top(px(top));
    let present = move |content: View| {
        panel.child(scroll().max_h(px((available - 41.).max(1.))).child(content))
    };
    if stroke {
        return present(draw_stroke::settings(ed, i));
    }
    if profile {
        return present(
            body.child(dynamic(move || {
                center()
                    .h(px(20.))
                    .child(paint::profile_preview(&ed.get(i).style, 192., INK))
            }))
            .children(
                ["0%", "25%", "50%", "75%", "100%"]
                    .into_iter()
                    .enumerate()
                    .map(move |(k, name)| {
                        row().child(caption(name)).child(spacer()).child(number(
                            ed,
                            i,
                            name,
                            "%",
                            move |l| (l.style.width_at(k as f64 / 4.) * 100.).round() as i32,
                            move |l, n| {
                                let s = &mut l.style;
                                if s.width_profile == 6 && !s.width_points.is_empty() {
                                    let t = if s.width_reversed { 4 - k } else { k } as u16 * 2500;
                                    if s.width_points.len() < document::Style::MAX_WIDTH_POINTS
                                        || s.width_points.contains_key(&t)
                                    {
                                        s.width_points.insert(t, n.clamp(0, 400) as u16);
                                    }
                                    return;
                                }
                                s.width_samples = std::array::from_fn(|j| {
                                    (s.width_at(j as f64 / 4.) * 100.).round() as i32
                                });
                                s.width_points.clear();
                                s.width_samples[k] = n.clamp(0, 100);
                                s.width_reversed = false;
                                s.width_profile = 6;
                            },
                        ))
                    }),
            ),
        );
    }
    if smooth {
        return present(
            view()
                .px(px(16.))
                .py(px(8.))
                .child(paint_fields::range_field(
                    ed,
                    i,
                    "Corner smoothing",
                    |l| l.style.corner_smoothing,
                    |l, n| l.style.corner_smoothing = n.clamp(0, 100),
                )),
        );
    }
    if guide {
        return present(body.child(sections::guide_fields(ed, i, l.style.guide == 0)));
    }
    if extra {
        let Some(n) = ed
            .ui
            .paint_index
            .get()
            .filter(|&n| l.style.paints.get(n).is_some_and(|p| p.kind == 2))
        else {
            return view().absolute();
        };
        return present(body.child(visual::shadow_fields(ed, i, n)));
    }
    let color = signal(format!("{:06X}", fx.tint));
    let save = move || {
        if let Ok(n) = u32::from_str_radix(color.get().trim().trim_start_matches('#'), 16)
            && n <= 0xffffff
            && ed.get(i).style.effect_at(k).map_or(0, |fx| fx.tint) != n
        {
            ed.edit(i, |l| l.style.edit_effect(k, |fx| fx.tint = n))
        }
    };
    let options = sections::effect_fields(ed, i, fx.effect);
    present(
        body.child(options)
            .when(matches!(fx.effect, 0 | 1 | 4 | 5), |v| {
                v.child(caption("Color")).child(
                    row()
                        .gap(px(8.))
                        .child(
                            field()
                                .w(px(108.))
                                .child(view().w(px(12.)).h(px(12.)).bg(move || {
                                    rgb(ed.get(i).style.effect_at(k).map_or(0, |fx| fx.tint))
                                }))
                                .child(
                                    input()
                                        .text_color(rgb(tone(INK)))
                                        .test_id("Shadow color")
                                        .tooltip(tip("Shadow color"))
                                        .text_size(px(11.))
                                        .flex_1()
                                        .value(move || color.get())
                                        .on_change(move |s: &str| color.set(s.into()))
                                        .on_submit(move |_: &str| save())
                                        .on_blur(save),
                                ),
                        )
                        .child(number(
                            ed,
                            i,
                            "Shadow opacity",
                            "%",
                            move |l| l.style.effect_at(k).map_or(0, |fx| fx.strength),
                            move |l, n| l.style.edit_effect(k, |fx| fx.strength = n.clamp(0, 100)),
                        )),
                )
            }),
    )
}
