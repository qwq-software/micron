use super::*;
pub(super) fn range_field(
    ed: Editor,
    i: usize,
    id: &'static str,
    read: fn(&Layer) -> i32,
    write: fn(&mut Layer, i32),
) -> View {
    let (min, max, symbol) = match id {
        "Opacity" => (0, 100, ""),
        "Stroke weight" => (1, 200, glyph!("weight")),
        _ => (0, 100, ""),
    };
    let value = move || {
        let pose = ed.motion.preview_pose(i, &ed.get(i));
        match id {
            "Opacity" => pose.opacity,
            "Stroke weight" => pose.weight,
            "Corner smoothing" => ed.get(i).style.corner_smoothing,
            _ => pose.radius,
        }
    };
    let filled = move || ((value() - min) as f32 / (max - min) as f32).clamp(0., 1.);
    let width = move || {
        if id == "Corner smoothing" {
            158.
        } else {
            ed.column() * 2. + 8. - 65.
        }
    };
    let span = move || width() - 24.;
    let drag = signal(None::<i32>);
    let progress = move || {
        drag.get()
            .map_or_else(filled, |x| (x - min) as f32 / (max - min) as f32)
    };
    let smooth = id == "Corner smoothing";
    let slider = view()
        .test_id(&format!("slider-{id}"))
        .tooltip(tip(id))
        .w(move || px(width()))
        .h(px(24.))
        .justify_center()
        .on_touch(move |e: &ui::TouchEvent| {
            use ui::TouchPhase;
            if e.phase == TouchPhase::Cancel {
                drag.set(None);
                return;
            }
            if let Some(point) = e.points.first() {
                let mut t = ((point.location.x.0 - 12.) / span()).clamp(0., 1.);
                if smooth && (t - 0.6).abs() < 0.025 && !e.modifiers.alt {
                    t = 0.6;
                }
                drag.set(Some(min + (t * (max - min) as f32).round() as i32));
            }
            if e.phase == TouchPhase::End
                && let Some(n) = drag.get()
            {
                drag.set(None);
                let bulk = id != "Stroke weight";
                if n == value() && (!bulk || ed.others.with(Vec::is_empty)) {
                    return;
                }
                if ed.motion.recording() && id != "Corner smoothing" {
                    ed.record_pose(if bulk { ed.ids() } else { vec![i] }, true, |l| write(l, n))
                } else if bulk && !ed.others.with(Vec::is_empty) {
                    ed.mutate(|l| write(l, n))
                } else {
                    ed.edit(i, |l| write(l, n))
                }
            }
        })
        .child(
            view()
                .mx(px(12.))
                .rounded(px(if smooth { 4. } else { 2. }))
                .h(px(if smooth { 8. } else { 4. }))
                .when(smooth, |v| v.border_1().border_color(rgb(tone(LINE))))
                .bg(rgb(tone(if smooth { GRAY } else { LINE })))
                .pointer_events(PointerEvents::None)
                .when(!smooth, |v| {
                    v.child(
                        view()
                            .w(move || px(span() * progress()))
                            .h(px(4.))
                            .rounded(px(2.))
                            .bg(rgb(tone(BLUE))),
                    )
                })
                .when(smooth, |v| {
                    v.child(
                        view()
                            .absolute()
                            .left(px(span() * 0.6 - 1.))
                            .top(px(2.))
                            .w(px(2.))
                            .h(px(2.))
                            .rounded(px(1.))
                            .bg(rgb(tone(MUTED))),
                    )
                }),
        )
        .child(
            view()
                .absolute()
                .top(px(if smooth { 4. } else { 6. }))
                .left(move || px((if smooth { 4. } else { 6. }) + span() * progress()))
                .w(px(if smooth { 16. } else { 12. }))
                .h(px(if smooth { 16. } else { 12. }))
                .rounded(px(8.))
                .when(smooth, |v| v.border_1().border_color(rgb(tone(LINE))))
                .bg(rgb(PAPER))
                .shadow_xs()
                .pointer_events(PointerEvents::None),
        );
    let input = number(ed, i, id, symbol, read, write);
    if smooth {
        return view()
            .h(px(36.))
            .child(row().gap(px(6.)).child(slider).child(input))
            .child(
                button()
                    .test_id("iOS smoothing")
                    .absolute()
                    .left(px(77.))
                    .top(px(23.))
                    .w(px(30.))
                    .h(px(14.))
                    .child(label("iOS").text_size(px(9.)).text_color(rgb(tone(MUTED))))
                    .on_press(move || ed.mutate(|l| write(l, 60))),
            );
    }
    row()
        .rounded(px(5.))
        .overflow_hidden()
        .h(px(24.))
        .bg(rgb(tone(GRAY)))
        .child(input)
        .child(view().w(px(1.)).h(px(24.)).bg(rgb(tone(PAPER))))
        .child(slider)
}
pub(super) fn appearance(ed: Editor, i: usize) -> View {
    let expanded = signal(untracked(|| ed.get(i).style.corners.is_some()));
    let shape = untracked(|| ed.get(i));
    let radial = shape.style.radial.is_some();
    let ellipse = shape.kind == 7;
    let body = if ed.motion.active()
        || (ed.motion.mode.get() == 1
            && ed
                .layers
                .with_untracked(|ls| matches!(ls[i].kind, 1 | 2 | 5 | 7 | 9 | 11..=14)))
    {
        let corners = ed
            .layers
            .with_untracked(|ls| matches!(ls[i].kind, 1 | 2 | 5));
        block()
            .child(
                title("Appearance")
                    .gap(px(4.))
                    .child(
                        button()
                            .test_id("Visibility")
                            .tooltip(tip("Toggle layer visibility"))
                            .w(px(24.))
                            .h(px(24.))
                            .on_press(move || ed.toggle_visibility())
                            .child(dynamic(move || {
                                icon(
                                    if ed.get(i).visible {
                                        glyph!("paint-visible")
                                    } else {
                                        glyph!("eye-off")
                                    },
                                    16.,
                                    INK,
                                )
                            })),
                    )
                    .child(
                        button()
                            .test_id("Blend mode")
                            .tooltip(tip("Blend mode"))
                            .w(px(24.))
                            .h(px(24.))
                            .on_press(move |e: &PressEvent| paint::open(ed, e, "Blend mode"))
                            .child(icon(glyph!("droplet"), 16., INK)),
                    ),
            )
            .child(
                row()
                    .pt(px(4.))
                    .gap(px(8.))
                    .child(view().gap(px(6.)).child(caption("Opacity")).child(number(
                        ed,
                        i,
                        "Opacity",
                        "",
                        |l| l.opacity,
                        |l, n| l.opacity = n.clamp(0, 100),
                    )))
                    .when(micron_vector::shapes::length(&shape).is_some(), |v| {
                        v.child(
                            view().gap(px(6.)).child(caption("Corner radius")).child(
                                field()
                                    .w(move || px(ed.column()))
                                    .pointer_events(PointerEvents::None)
                                    .child(icon(glyph!("border-corners"), 16., MUTED))
                                    .child(label("0").text_color(rgb(tone(MUTED)))),
                            ),
                        )
                    })
                    .when(corners || radial, |v| {
                        v.child(
                            view()
                                .gap(px(6.))
                                .child(caption("Corner radius"))
                                .child(number(
                                    ed,
                                    i,
                                    "Corner radius",
                                    glyph!("border-corners"),
                                    |l| l.radius,
                                    |l, n| {
                                        if let Some([count, ratio]) = l.style.radial {
                                            micron_vector::shapes::radial(l, count, ratio, n);
                                            return;
                                        }
                                        l.radius = n.clamp(0, 100000);
                                        l.style.corners = None
                                    },
                                )),
                        )
                        .when(corners, |v| {
                            v.child(
                                button()
                                    .test_id("Individual corners")
                                    .tooltip(tip("Individual corners"))
                                    .w(px(24.))
                                    .h(px(24.))
                                    .rounded(px(5.))
                                    .on_press(move || expanded.update(|b| *b = !*b))
                                    .child(dynamic(move || {
                                        icon(
                                            glyph!("border-corners"),
                                            16.,
                                            if expanded.get() { BLUE } else { INK },
                                        )
                                    }))
                                    .mt(px(18.))
                                    .bg(move || {
                                        rgb(tone(if expanded.get() { SELECT } else { PAPER }))
                                    }),
                            )
                        })
                    }),
            )
    } else {
        block()
            .child(title("Appearance").child(action(
                "Reset opacity",
                glyph!("droplet"),
                move || ed.edit(i, |l| l.opacity = 100),
            )))
            .child(
                view()
                    .gap(px(6.))
                    .child(caption("Opacity"))
                    .child(
                        row()
                            .gap(px(8.))
                            .child(range_field(
                                ed,
                                i,
                                "Opacity",
                                |l| l.opacity,
                                |l, n| l.opacity = n.clamp(0, 100),
                            ))
                            .child(
                                button()
                                    .w(px(24.))
                                    .h(px(24.))
                                    .test_id("Visibility")
                                    .tooltip(tip("Toggle layer visibility"))
                                    .on_press(move || ed.toggle_visibility())
                                    .child(dynamic(move || {
                                        icon(
                                            if ed.get(i).visible {
                                                glyph!("paint-visible")
                                            } else {
                                                glyph!("eye-off")
                                            },
                                            16.,
                                            INK,
                                        )
                                    })),
                            ),
                    )
                    .when(ed.motion.mode.get() == 0, |v| {
                        v.child(caption("Blend mode")).child(
                            outline()
                                .h(px(24.))
                                .w(move || px(ed.column() * 2. + 8.))
                                .px(px(7.))
                                .gap(px(5.))
                                .test_id("Blend mode")
                                .tooltip(tip("Blend mode"))
                                .on_press(move |e: &PressEvent| paint::open(ed, e, "Blend mode"))
                                .child(icon(glyph!("droplet"), 14., MUTED))
                                .child(
                                    text(move || tr(BLEND_NAMES[blend_index(&ed.get(i))]))
                                        .text_size(px(11.))
                                        .text_color(rgb(tone(INK)))
                                        .flex_1(),
                                )
                                .child(down()),
                        )
                    })
                    .when(
                        ed.motion.mode.get() != 0 || ed.layers.with_untracked(|ls| ls[i].kind != 4),
                        |v| {
                            v.child(caption("Corner radius").mt(px(2.))).child(
                                row()
                                    .gap(px(8.))
                                    .child(range_field(
                                        ed,
                                        i,
                                        "Corner radius",
                                        |l| l.radius,
                                        |l, n| {
                                            if let Some([count, ratio]) = l.style.radial {
                                                micron_vector::shapes::radial(l, count, ratio, n);
                                                return;
                                            }
                                            l.radius = n.clamp(0, 100000);
                                            l.style.corners = None
                                        },
                                    ))
                                    .child(
                                        button()
                                            .w(px(24.))
                                            .h(px(24.))
                                            .test_id("Individual corners")
                                            .tooltip(tip("Individual corners"))
                                            .on_press(move || expanded.update(|v| *v = !*v))
                                            .bg(move || {
                                                rgb(tone(if expanded.get() {
                                                    SELECT
                                                } else {
                                                    PAPER
                                                }))
                                            })
                                            .child(dynamic(move || {
                                                icon(
                                                    glyph!("border-corners"),
                                                    16.,
                                                    if expanded.get() { BLUE } else { INK },
                                                )
                                            })),
                                    ),
                            )
                        },
                    ),
            )
    };
    body.when(radial || ellipse, |v| {
        let param = move |k: usize, id: &'static str, unit: &'static str| {
            view().gap(px(6.)).child(caption(id)).child(
                field()
                    .w(move || px(ed.column()))
                    .child(
                        input()
                            .test_id(id)
                            .flex_1()
                            .h(px(22.))
                            .text_size(px(11.))
                            .text_color(rgb(tone(INK)))
                            .value(move || {
                                let l = ed.get(i);
                                if ellipse {
                                    return l.style.arc.unwrap_or([0, 100, 0])[k].to_string();
                                }
                                let [count, ratio] = l.style.radial.unwrap_or([3, 382]);
                                if k == 0 {
                                    count.to_string()
                                } else {
                                    (ratio as f32 / 10.).to_string()
                                }
                            })
                            .on_submit(move |raw: &str| {
                                let Ok(value) =
                                    raw.trim().trim_end_matches(['%', '°']).parse::<f32>()
                                else {
                                    return;
                                };
                                if !value.is_finite() {
                                    return;
                                }
                                ed.edit(i, |l| {
                                    if l.kind == 7 {
                                        let mut a = l.style.arc.unwrap_or([0, 100, 0]);
                                        a[k] = value.round() as i32;
                                        micron_vector::shapes::arc(l, a[0], a[1], a[2]);
                                    } else if let Some([n, r]) = l.style.radial {
                                        micron_vector::shapes::radial(
                                            l,
                                            if k == 0 { value.round() as i32 } else { n },
                                            if k == 1 {
                                                (value * 10.).round() as i32
                                            } else {
                                                r
                                            },
                                            l.radius,
                                        )
                                    }
                                })
                            }),
                    )
                    .child(label(unit).text_color(rgb(tone(MUTED)))),
            )
        };
        if ellipse {
            v.child(
                row()
                    .mt(px(8.))
                    .gap(px(8.))
                    .child(param(0, "Arc start", "°"))
                    .child(param(1, "Arc sweep", "%")),
            )
            .child(param(2, "Inner radius", "%").mt(px(8.)))
        } else {
            v.child(
                row()
                    .mt(px(8.))
                    .gap(px(8.))
                    .child(param(0, "Count", ""))
                    .when(shape.kind == 12, |v| v.child(param(1, "Ratio", "%"))),
            )
        }
    })
    .child(when(
        move || expanded.get(),
        move || {
            view()
                .pt(px(8.))
                .gap(px(8.))
                .children([0, 2].into_iter().map(move |start| {
                    row()
                        .gap(px(8.))
                        .children([start, start + 1].into_iter().map(move |k| {
                            number(
                                ed,
                                i,
                                ["Top left", "Top right", "Bottom left", "Bottom right"][k],
                                [
                                    glyph!("corner-tl"),
                                    glyph!("corner-tr"),
                                    glyph!("corner-bl"),
                                    glyph!("corner-br"),
                                ][k],
                                move |l| l.style.corners.unwrap_or([l.radius; 4])[k],
                                move |l, n| {
                                    l.style.corners.get_or_insert([l.radius; 4])[k] = n.max(0)
                                },
                            )
                        }))
                        .when(start == 2, |v| {
                            v.child(sections::settings_button(ed, "Corner smoothing", None))
                        })
                }))
        },
    ))
}
// Keep each check at 3 logical pixels in both the Draw and compact swatches.
pub(crate) fn checker(width: u8) -> Svg {
    let height = width * 2;
    // The native SVG renderer does not paint pattern fills.
    use std::fmt::Write;
    let mut checks = String::new();
    for y in (0..height).step_by(3) {
        for x in (y % 6..width).step_by(6) {
            let w = (width - x).min(3);
            let h = (height - y).min(3);
            write!(checks, "M{x} {y}h{w}v{h}H{x}z").unwrap();
        }
    }
    let source = format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="{width}" height="{height}">
        <rect width="{width}" height="{height}" fill="#ffffff"/>
        <path d="{checks}" fill="#d9d9d9"/>
    </svg>"##
    );
    svg(ImageSrc::svg_markup(&source)).w_full().h_full()
}

pub(super) fn color(
    ed: Editor,
    i: usize,
    accent: bool,
    id: &'static str,
    hovered: Signal<bool>,
) -> View {
    let get = move || {
        let l = ed.get(i);
        if id == "Stroke color" {
            ed.motion.preview_pose(i, &l).stroke_color
        } else if accent {
            l.accent
        } else {
            ed.motion.preview_pose(i, &l).fill
        }
    };
    let apply = move |s: &str| {
        let s = s.trim().trim_start_matches('#');
        if s.len() == 6
            && let Ok(value) = u32::from_str_radix(s, 16)
        {
            if ed.motion.recording() && !accent {
                ed.record_pose(ed.ids(), true, |l| {
                    if id == "Stroke color" {
                        l.style.stroke_color = value
                    } else {
                        l.fill = value
                    }
                });
                return;
            }
            ed.mutate(|l| {
                if id == "Stroke color" {
                    l.style.stroke_color = value
                } else if accent {
                    l.accent = value
                } else {
                    if l.fill != value {
                        l.bindings.remove("Fill");
                    }
                    if l.style.bitmap.take().is_some() {
                        l.style.image_mode = 0;
                        l.style.gradient = 0;
                        l.style.clear_stops();
                    }
                    l.fill = value;
                    l.filled = true
                }
            })
        }
    };
    let stroke = id == "Stroke color";
    let large = ed.motion.mode.get() == 0 && (id == "Fill color" || stroke);
    if large {
        let alpha = move || {
            ed.layers.with(|ls| {
                ls.get(i).map_or(0, |l| {
                    if stroke {
                        l.style.stroke_alpha
                    } else {
                        l.style.alpha
                    }
                })
            })
        };
        let preview = view().flex_1().h_full().child(checker(16)).child(
            view()
                .absolute()
                .w_full()
                .h_full()
                .bg(move || paint::ink(get(), alpha())),
        );
        return row()
            .w(move || px(ed.right_width() - 84.))
            .ml(px(-4.))
            .mr(px(8.))
            .px(px(4.))
            .h(px(40.))
            .rounded(px(5.))
            .test_id(if stroke {
                "Stroke preview"
            } else {
                "Fill preview"
            })
            .bg(move || rgb(tone(if hovered.get() { GRAY } else { PAPER })))
            .gap(px(8.))
            .child(
                outline()
                    .w(px(32.))
                    .h(px(32.))
                    .rounded(px(5.))
                    .overflow_hidden()
                    .test_id(&format!("swatch-{id}"))
                    .tooltip(tip(id))
                    .on_press(move |e: &PressEvent| {
                        paint::open(ed, e, if stroke { "Stroke paint" } else { "Fill paint" })
                    })
                    .child(dynamic(move || {
                        if !stroke {
                            let l = ed.get(i);
                            if let Some(bitmap) = &l.style.bitmap {
                                return view()
                                    .w_full()
                                    .h_full()
                                    .opacity(alpha() as f32 / 100.)
                                    .child(
                                        ui::element::image(ed.bitmap_source(bitmap))
                                            .w_full()
                                            .h_full(),
                                    );
                            }
                            if l.style.gradient != 0 {
                                let fill = view().w_full().h_full();
                                let fill = if l.style.gradient == 2 {
                                    fill.bg_radial()
                                } else {
                                    fill.bg_linear_to_r()
                                };
                                return fill
                                    .gradient_from(paint::ink(get(), alpha()))
                                    .gradient_to(paint::ink(l.style.end_color, alpha()));
                            }
                        }
                        row()
                            .w_full()
                            .h_full()
                            .child(view().flex_1().h_full().bg(move || rgb(get())))
                            .child(preview.clone())
                    })),
            )
            .child(
                view()
                    .flex_1()
                    .gap(px(2.))
                    .child(
                        input()
                            .test_id(id)
                            .h(px(16.))
                            .text_size(px(11.))
                            .text_color(rgb(tone(INK)))
                            .p(px(0.))
                            .select_text_on_focus(true)
                            .value(move || format!("{:06X}", get()))
                            .on_change(apply),
                    )
                    .child(
                        text(move || {
                            let l = ed.get(i);
                            let name = if stroke {
                                "Solid"
                            } else if l.style.bitmap.is_some() {
                                if l.style.bitmap.as_ref().is_some_and(|b| b.video.is_some()) {
                                    "Video"
                                } else if l.style.image_mode == 4 {
                                    "Pattern"
                                } else {
                                    "Image"
                                }
                            } else {
                                match l.style.gradient {
                                    1 => "Linear",
                                    2 => "Radial",
                                    _ => "Solid",
                                }
                            };
                            format!("{}% · {}", alpha(), tr(name))
                        })
                        .on_press(move |e: &PressEvent| {
                            paint::open(ed, e, if stroke { "Stroke paint" } else { "Fill paint" })
                        })
                        .text_size(px(9.5))
                        .text_color(rgb(tone(MUTED)))
                        .number_of_lines(1),
                    ),
            );
    }
    let keyed = ed.motion.active() && (stroke || id == "Fill color");
    let inset = if keyed { 110. } else { 85. };
    let alpha = move || {
        let l = ed.get(i);
        let pose = ed.motion.preview_pose(i, &l);
        if stroke {
            pose.stroke_alpha
        } else {
            pose.fill_alpha
        }
    };
    let color_field = field()
        .w(move || px(ed.right_width() - inset))
        .px(px(5.))
        .gap(px(5.))
        .child(
            row()
                .rounded(px(3.))
                .flex_shrink_0()
                .w(px(14.))
                .h(px(14.))
                .test_id(&format!("swatch-{id}"))
                .tooltip(tip(id))
                .on_press(move |e: &PressEvent| {
                    paint::open(
                        ed,
                        e,
                        if id == "Stroke color" {
                            "Stroke paint"
                        } else if accent {
                            "Accent paint"
                        } else {
                            "Fill paint"
                        },
                    )
                })
                .overflow_hidden()
                .child(view().flex_1().h_full().bg(move || rgb(get())))
                .child(
                    view().flex_1().h_full().child(checker(7)).child(
                        view()
                            .absolute()
                            .w_full()
                            .h_full()
                            .bg(move || paint::ink(get(), alpha())),
                    ),
                ),
        )
        .child(
            input()
                .text_color(rgb(tone(INK)))
                .flex_1()
                .test_id(id)
                .on_submit(move |_: &str| ed.popup.set(""))
                .text_size(px(11.))
                .font_family("Inter")
                .text_color(rgb(tone(INK)))
                .p(px(0.))
                .selection_color(rgb(0x008cff))
                .select_text_on_focus(true)
                .value(move || format!("{:06X}", get()))
                .on_change(apply),
        )
        .child(view().h(px(22.)).w(px(1.)).bg(rgb(tone(PAPER))))
        .child(
            input()
                .tooltip(tip(if id == "Stroke color" {
                    "Stroke alpha"
                } else {
                    "Fill alpha"
                }))
                .test_id(if id == "Stroke color" {
                    "Stroke alpha"
                } else if accent {
                    "Accent alpha"
                } else {
                    "Fill alpha"
                })
                .w(px(25.))
                .h(px(24.))
                .p(px(0.))
                .text_size(px(11.))
                .text_color(rgb(tone(INK)))
                .select_text_on_focus(true)
                .value(move || alpha().to_string())
                .on_submit(move |s: &str| {
                    if let Ok(value) = s.trim().trim_end_matches('%').trim().parse::<i32>() {
                        let set = |l: &mut Layer| {
                            let alpha = if id == "Stroke color" {
                                &mut l.style.stroke_alpha
                            } else {
                                &mut l.style.alpha
                            };
                            *alpha = value.clamp(0, 100)
                        };
                        if ed.motion.recording() && !accent {
                            ed.record_pose(ed.ids(), true, set)
                        } else {
                            ed.mutate(set)
                        }
                    }
                }),
        )
        .child(label("%").text_color(rgb(tone(MUTED))));
    if !keyed {
        return color_field.mr(px(4.));
    }
    let (track, key) = if stroke {
        (6, "Stroke color key")
    } else {
        (5, "Fill key")
    };
    row()
        .mr(px(4.))
        .rounded(px(5.))
        .overflow_hidden()
        .bg(rgb(tone(GRAY)))
        .child(color_field.rounded(px(0.)))
        .child(view().w(px(1.)).h(px(24.)).bg(rgb(tone(PAPER))))
        .child(motion::key(ed, i, track, key).rounded(px(0.)))
}

const BLEND_NAMES: [&str; 17] = [
    "Pass through",
    "Normal",
    "Darken",
    "Multiply",
    "Color burn",
    "Lighten",
    "Screen",
    "Color dodge",
    "Overlay",
    "Soft light",
    "Hard light",
    "Difference",
    "Exclusion",
    "Hue",
    "Saturation",
    "Color",
    "Luminosity",
];
fn blend_index(l: &Layer) -> usize {
    document::BLENDS
        .iter()
        .position(|&name| Some(name) == l.style.blend.as_deref())
        .map_or(0, |n| n + 1)
}
pub(crate) fn blend_menu(ed: Editor) -> View {
    let ids = ed.ids();
    let selected = ids
        .first()
        .map(|&i| blend_index(&ed.get(i)))
        .filter(|&n| ids.iter().all(|&i| blend_index(&ed.get(i)) == n));
    menu::choices(ed, &BLEND_NAMES, selected, move |n| {
        ed.mutate(|l| l.style.blend = n.checked_sub(1).map(|i| document::BLENDS[i].to_owned()))
    })
}
