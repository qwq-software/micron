use super::*;

pub(super) fn settings_button(ed: Editor, id: &'static str, index: Option<usize>) -> View {
    button()
        .w(px(24.))
        .h(px(24.))
        .test_id(if id == "Corner smoothing" {
            "Open corner smoothing"
        } else {
            id
        })
        .tooltip(tip(id))
        .rounded(px(5.))
        .bg(move || {
            rgb(tone(if ed.popup.get() == id {
                0xe5f4ff
            } else {
                PAPER
            }))
        })
        .hover(|v| v.bg(rgb(tone(GRAY))))
        .on_press(move |e: &PressEvent| {
            ed.ui.paint_index.set(index);
            paint::open(ed, e, id);
        })
        .child(dynamic(move || {
            icon(
                glyph!("adjustments"),
                16.,
                if ed.popup.get() == id { BLUE } else { INK },
            )
        }))
}

pub(super) fn visibility(
    id: &'static str,
    visible: impl Fn() -> bool + 'static,
    run: impl Fn() + Copy + 'static,
) -> AnyElement {
    dynamic(move || {
        action(
            id,
            if visible() {
                glyph!("eye")
            } else {
                glyph!("eye-closed")
            },
            run,
        )
    })
}

pub(super) fn guides(ed: Editor, i: usize) -> View {
    let expanded = signal(true);
    let add = move || {
        expanded.set(true);
        ed.edit(i, |l| {
            l.guide = true;
            l.style.guide_options.hidden = false
        })
    };
    view()
        .child(
            row()
                .h(px(41.))
                .pl(px(16.))
                .pr(px(8.))
                .border_b_1()
                .border_color(rgb(tone(LINE)))
                .child(
                    row()
                        .flex_1()
                        .h(px(40.))
                        .on_press(move || {
                            if ed.get(i).guide {
                                expanded.update(|x| *x = !*x)
                            } else {
                                add()
                            }
                        })
                        .child(bold("Layout guide").text_color(move || {
                            rgb(tone(if ed.get(i).guide { INK } else { MUTED }))
                        })),
                )
                .child(when(
                    move || !ed.get(i).guide,
                    move || add_button("Add guide", || false).on_press(add),
                )),
        )
        .child(when(
            move || ed.get(i).guide && expanded.get(),
            move || {
                block().pt(px(8.)).child(
                    row()
                        .gap(px(4.))
                        .child(dropdown(ed, i, "Guide type", |l| {
                            paint::GUIDES[l.style.guide]
                        }))
                        .child(settings_button(ed, "Guide settings", None))
                        .child(visibility(
                            "Guide visibility",
                            move || !ed.get(i).style.guide_options.hidden,
                            move || {
                                ed.edit(i, |l| {
                                    l.style.guide_options.hidden = !l.style.guide_options.hidden
                                })
                            },
                        ))
                        .child(action("Remove guide", glyph!("minus"), move || {
                            ed.edit(i, |l| {
                                l.guide = false;
                                l.style.guide = 0;
                                l.style.guide_options = Default::default()
                            })
                        })),
                )
            },
        ))
}

pub(super) fn guide_fields(ed: Editor, i: usize, grid: bool) -> View {
    let field = |name, control: View| {
        row()
            .h(px(24.))
            .child(label(name))
            .child(spacer())
            .child(control)
    };
    let body = view().gap(px(8.));
    if grid {
        return body.child(field(
            "Grid size",
            number(
                ed,
                i,
                "Grid size",
                "",
                |l| l.style.guide_options.size,
                |l, n| l.style.guide_options.size = n.clamp(1, 10000),
            ),
        ));
    }
    body.child(field(
        "Count",
        number(
            ed,
            i,
            "Guide count",
            "",
            |l| l.style.guide_options.count,
            |l, n| l.style.guide_options.count = n.clamp(1, 256),
        ),
    ))
    .child(field(
        "Margin",
        number(
            ed,
            i,
            "Guide margin",
            "",
            |l| l.style.guide_options.margin,
            |l, n| l.style.guide_options.margin = n.clamp(0, 10000),
        ),
    ))
    .child(field(
        "Gutter",
        number(
            ed,
            i,
            "Guide gutter",
            "",
            |l| l.style.guide_options.gutter,
            |l, n| l.style.guide_options.gutter = n.clamp(0, 10000),
        ),
    ))
}

pub(super) fn placement(y: f32, height: f32, timeline: f32, desired: f32) -> (f32, f32) {
    let bottom = (height - timeline - 8.).max(56.);
    let height = desired.min(bottom - 8.);
    ((y - 20.).clamp(8., bottom - height), height)
}
#[test]
fn popover_follows_anchor_and_avoids_timeline() {
    assert_eq!(placement(100., 800., 200., 104.), (80., 104.));
    assert_eq!(placement(590., 800., 200., 104.), (488., 104.));
    assert_eq!(placement(120., 360., 200., 252.), (8., 144.));
}

fn effect_id(name: &str, k: usize) -> String {
    if k == 0 {
        name.to_owned()
    } else {
        format!("{name}-{k}")
    }
}
pub(super) fn effect_list(ed: Editor, i: usize) -> View {
    let layer = ed.get(i);
    let mut regular = Vec::new();
    let mut transforms = Vec::new();
    for k in 0..=layer.style.extra_effects.len() {
        if layer.style.effect_at(k).is_some_and(|fx| fx.effect >= 8) {
            transforms.push(k);
        } else {
            regular.push(k);
        }
    }
    let item = move |k: usize| {
        let hovered = signal(false);
        let visible = move || ed.get(i).style.effect_at(k).is_some_and(|fx| !fx.muted);
        row()
            .on_mouse_enter(move |_: &MouseEvent| hovered.set(true))
            .on_mouse_leave(move |_: &MouseEvent| hovered.set(false))
            .gap(px(4.))
            .child(effect_row(ed, i, k, hovered))
            .child(dynamic(move || {
                button()
                    .w(px(24.))
                    .h(px(24.))
                    .opacity(move || {
                        if hovered.get()
                            || !visible()
                            || ed.ui.paint_index.get() == Some(k)
                                && ed.popup.get() == "Effect settings"
                        {
                            1_f32
                        } else {
                            0_f32
                        }
                    })
                    .test_id(&effect_id("Toggle effect", k))
                    .tooltip(tip("Toggle effect"))
                    .on_press(move || {
                        ed.mutate(|l| l.style.edit_effect(k, |fx| fx.muted = !fx.muted))
                    })
                    .child(icon(
                        if visible() {
                            glyph!("paint-visible")
                        } else {
                            glyph!("eye-closed")
                        },
                        16.,
                        INK,
                    ))
            }))
            .child(
                button()
                    .w(px(24.))
                    .h(px(24.))
                    .test_id(&effect_id("Remove effect", k))
                    .tooltip(tip("Remove effect"))
                    .on_press(move || ed.mutate(|l| l.remove_effect(k)))
                    .child(icon(glyph!("paint-remove"), 16., INK)),
            )
    };
    let draw = ed.motion.mode.get() == 0;
    block()
        .pt(px(if draw { 0. } else { 3. }))
        .pb(px(if draw { 12. } else { 16. }))
        .gap(px(if draw { 0. } else { 8. }))
        .children(regular.into_iter().map(item))
        .when(!transforms.is_empty(), |v| {
            v.child(
                row()
                    .test_id("Transform effects")
                    .h(px(32.))
                    .gap(px(8.))
                    .child(label("Transform effects").text_color(rgb(tone(MUTED))))
                    .child(divider().flex_1()),
            )
        })
        .children(transforms.into_iter().map(item))
}
fn effect_row(ed: Editor, i: usize, k: usize, hovered: Signal<bool>) -> View {
    let kind = move || ed.get(i).style.effect_at(k).map_or(0, |fx| fx.effect);
    let draw = ed.motion.mode.get() == 0;
    let active = move || ed.ui.paint_index.get() == Some(k) && ed.popup.get() == "Effect settings";
    row()
        .flex_1()
        .h(px(if draw { 40. } else { 24. }))
        .when(draw, |v| v.ml(px(-4.)).mr(px(8.)).pl(px(4.)))
        .rounded(px(5.))
        .when(!draw, |v| {
            v.border_1()
                .border_color(move || rgb(tone(if active() { BLUE } else { LINE })))
        })
        .bg(move || {
            rgb(tone(if active() {
                SELECT
            } else if hovered.get() {
                GRAY
            } else {
                PAPER
            }))
        })
        .child(
            center()
                .rounded(px(5.))
                .flex_row()
                .flex_1()
                .h(px(if draw { 32. } else { 22. }))
                .px(px(if draw { 0. } else { 5. }))
                .gap(px(if draw { 8. } else { 5. }))
                .test_id(&effect_id("Effect settings", k))
                .tooltip(tip("Effect settings"))
                .on_press(move |e: &PressEvent| {
                    ed.ui.paint_index.set(Some(k));
                    paint::open(ed, e, "Effect settings")
                })
                .child(dynamic(move || {
                    let glyph = icon(
                        paint::effect_icon(kind()),
                        if draw { 16. } else { 14. },
                        if active() {
                            BLUE
                        } else if draw {
                            INK
                        } else {
                            MUTED
                        },
                    );
                    if draw {
                        outline()
                            .w(px(32.))
                            .h(px(32.))
                            .justify_center()
                            .child(glyph)
                    } else {
                        center().child(glyph)
                    }
                }))
                .child(
                    view()
                        .flex_1()
                        .child(
                            text(move || tr(paint::EFFECTS[kind()]))
                                .number_of_lines(1)
                                .text_size(px(11.))
                                .text_color(move || rgb(tone(if active() { BLUE } else { INK }))),
                        )
                        .when(draw, |v| {
                            v.child(
                                text(move || {
                                    ed.get(i)
                                        .style
                                        .effect_at(k)
                                        .map_or_else(String::new, effect_summary)
                                })
                                .number_of_lines(1)
                                .text_size(px(9.5))
                                .text_color(rgb(tone(MUTED))),
                            )
                        }),
                ),
        )
        .child(
            button()
                .test_id(&effect_id("Effect type", k))
                .tooltip(tip("Effect type"))
                .w(px(20.))
                .h(px(22.))
                .on_press(move |e: &PressEvent| {
                    ed.ui.paint_index.set(Some(k));
                    paint::open(ed, e, "Effect type")
                })
                .child(down().opacity(move || {
                    if active() || hovered.get() {
                        1_f32
                    } else {
                        0_f32
                    }
                })),
        )
}

fn effect_summary(fx: document::Effect) -> String {
    let o = fx.effect_options;
    match fx.effect {
        0 | 1 => format!(
            "X {} · Y {} · B {} · S {}",
            fx.offset_x, fx.offset_y, fx.blur, fx.spread
        ),
        2 | 3 => format!("{} · {}", tr("Uniform"), fx.blur),
        4 => format!("{} · S {} · D {}%", tr("Mono"), o.grain, o.density),
        5 => format!("S {} · D {}%", o.grain, o.density),
        6 => format!("{} {} · {} {}", tr("Frost"), o.frost, tr("Depth"), o.depth),
        7 => format!("{} · {}°", tr("Hue"), o.hue),
        8 => format!("X {}° · Y {}° · Z {}°", o.tilt_x, o.tilt_y, o.tilt_z),
        _ => format!("{} · {}°", o.distance, o.yaw),
    }
}
pub(super) fn effect_fields(ed: Editor, i: usize, kind: usize) -> View {
    let k = ed.ui.paint_index.get_untracked().unwrap_or(0);
    let number = move |ed: Editor,
                       i: usize,
                       id: &'static str,
                       symbol: &'static str,
                       read: fn(&document::Effect) -> i32,
                       write: fn(&mut document::Effect, i32)| {
        super::number(
            ed,
            i,
            id,
            symbol,
            move |l| l.style.effect_at(k).as_ref().map_or(0, read),
            move |l, n| l.style.edit_effect(k, |fx| write(fx, n)),
        )
    };
    let line = |name: &'static str, field: View| {
        row()
            .gap(px(6.))
            .child(label(name).text_color(rgb(tone(MUTED))).w(px(75.)))
            .child(field.flex_1())
    };
    let panel = view().gap(px(8.));
    match kind {
        0..=3 => panel
            .when(kind < 2, |v| {
                v.child(line(
                    "Position",
                    number(
                        ed,
                        i,
                        "Shadow X",
                        "X",
                        |l| l.offset_x,
                        |l, n| l.offset_x = n.clamp(-99999, 99999),
                    ),
                ))
                .child(line(
                    "",
                    number(
                        ed,
                        i,
                        "Shadow Y",
                        "Y",
                        |l| l.offset_y,
                        |l, n| l.offset_y = n.clamp(-99999, 99999),
                    ),
                ))
            })
            .child(line(
                "Blur",
                number(
                    ed,
                    i,
                    "Blur",
                    glyph!("fx-blur"),
                    |l| l.blur,
                    |l, n| l.blur = n.clamp(0, 256),
                ),
            ))
            .when(kind < 2, |v| {
                v.child(line(
                    "Spread",
                    number(
                        ed,
                        i,
                        "Spread",
                        "",
                        |l| l.spread,
                        |l, n| l.spread = n.clamp(-256, 256),
                    ),
                ))
            }),
        4 | 5 => panel
            .child(line(
                "Noise size",
                number(
                    ed,
                    i,
                    "Noise size",
                    "",
                    |l| l.effect_options.grain,
                    |l, n| l.effect_options.grain = n.clamp(1, 64),
                ),
            ))
            .when(kind == 4, |v| {
                v.child(line(
                    "Density",
                    number(
                        ed,
                        i,
                        "Density",
                        "%",
                        |l| l.effect_options.density,
                        |l, n| l.effect_options.density = n.clamp(0, 100),
                    ),
                ))
            }),
        6 => panel
            .child(line(
                "Frost",
                number(
                    ed,
                    i,
                    "Frost",
                    "",
                    |l| l.effect_options.frost,
                    |l, n| l.effect_options.frost = n.clamp(0, 256),
                ),
            ))
            .child(line(
                "Glass light",
                number(
                    ed,
                    i,
                    "Glass light",
                    "%",
                    |l| l.strength,
                    |l, n| l.strength = n.clamp(0, 100),
                ),
            )),
        8 => panel
            .child(line(
                "Rotation",
                number(
                    ed,
                    i,
                    "Tilt X",
                    "X",
                    |l| l.effect_options.tilt_x,
                    |l, n| l.effect_options.tilt_x = n.clamp(-360, 360),
                ),
            ))
            .child(line(
                "",
                number(
                    ed,
                    i,
                    "Tilt Y",
                    "Y",
                    |l| l.effect_options.tilt_y,
                    |l, n| l.effect_options.tilt_y = n.clamp(-360, 360),
                ),
            ))
            .child(line(
                "",
                number(
                    ed,
                    i,
                    "Tilt Z",
                    "Z",
                    |l| l.effect_options.tilt_z,
                    |l, n| l.effect_options.tilt_z = n.clamp(-360, 360),
                ),
            ))
            .child(line(
                "Depth",
                number(
                    ed,
                    i,
                    "Depth",
                    "",
                    |l| l.effect_options.depth,
                    |l, n| l.effect_options.depth = n.clamp(0, 2000),
                ),
            )),
        7 => panel
            .child(line(
                "Hue",
                number(
                    ed,
                    i,
                    "Hue",
                    "°",
                    |e| e.effect_options.hue,
                    |e, n| e.effect_options.hue = n.clamp(-360, 360),
                ),
            ))
            .child(line(
                "Saturation",
                number(
                    ed,
                    i,
                    "Saturation",
                    "%",
                    |e| e.effect_options.saturation,
                    |e, n| e.effect_options.saturation = n.clamp(0, 400),
                ),
            )),
        9 => panel
            .child(line(
                "Distance",
                number(
                    ed,
                    i,
                    "Distance",
                    "px",
                    |e| e.effect_options.distance,
                    |e, n| e.effect_options.distance = n.clamp(10, 10000),
                ),
            ))
            .child(line(
                "Rotation",
                number(
                    ed,
                    i,
                    "Yaw",
                    "Y",
                    |e| e.effect_options.yaw,
                    |e, n| e.effect_options.yaw = n.clamp(-89, 89),
                ),
            )),
        _ => panel,
    }
}
