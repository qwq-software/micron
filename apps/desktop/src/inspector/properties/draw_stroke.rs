use super::*;

fn set_weight(l: &mut Layer, n: i32) {
    l.style.set_stroke_width(n.clamp(1, 200) as f32);
    let l = &mut **l;
    for paint in l.style.paints.iter_mut().filter(|p| p.kind == 1) {
        paint.width = l.style.weight;
    }
}

pub(super) fn apply_weight(ed: Editor, raw: f64, apply: impl Fn(&mut Layer)) {
    if ed.motion.recording() {
        let accepts = paint::stroke_filter(ed);
        ed.record_pose(ed.ids(), true, |l| {
            if accepts(l) {
                apply(l);
            }
        });
    } else {
        // Match the stored subpixel width, not the rounded animation key.
        let width = if raw > 0. { raw.min(200.) as f32 } else { 1. };
        paint::edit_strokes(ed, |l| l.style.stroke_width() != width, apply);
    }
}

fn selection_matches(ed: Editor, i: usize, matches: impl Fn(&Layer) -> bool) -> bool {
    let accepts = paint::stroke_filter(ed);
    ed.layers.with(|layers| {
        let check = |j: usize| layers.get(j).is_some_and(|l| !accepts(l) || matches(l));
        check(i) && ed.others.with(|ids| ids.iter().copied().all(check))
    })
}

fn segments(
    ed: Editor,
    i: usize,
    group: &'static str,
    items: [(&'static str, usize, &'static str); 3],
    read: fn(&Layer) -> usize,
    write: fn(&mut Layer, usize),
    enabled: bool,
) -> View {
    let choices = items.into_iter().map(move |(name, n, svg)| {
        let selected = move || selection_matches(ed, i, |l| read(l) == n);
        button()
            .flex_1()
            .h(px(24.))
            .test_id(name)
            .tooltip(tip(name))
            .border_1()
            .bg(move || rgb(tone(if selected() { PAPER } else { GRAY })))
            .border_color(move || rgb(tone(if selected() { LINE } else { GRAY })))
            .child(dynamic(move || {
                icon(svg, 16., if selected() { INK } else { MUTED })
            }))
            .when(enabled, |v| {
                v.on_press(move || paint::edit_strokes(ed, |l| read(l) != n, |l| write(l, n)))
            })
    });
    view()
        .gap(px(6.))
        .w(move || px(ed.column()))
        .when(!group.is_empty(), |v| v.child(caption(group)))
        .child(
            row()
                .h(px(24.))
                .rounded(px(5.))
                .bg(rgb(tone(GRAY)))
                .when(!enabled, |v| {
                    v.opacity(0.45).pointer_events(PointerEvents::None)
                })
                .children(choices),
        )
}

fn join(ed: Editor, i: usize, compact: bool) -> View {
    segments(
        ed,
        i,
        if compact { "" } else { "Line join" },
        [
            ("Miter", 1, glyph!("join-miter")),
            ("Bevel", 2, glyph!("join-bevel")),
            ("Round", 0, glyph!("join-round")),
        ],
        |l| l.style.stroke_join,
        |l, n| l.style.stroke_join = n,
        true,
    )
}
pub(super) fn controls(ed: Editor, i: usize) -> View {
    let layer = ed.get(i);
    let rect = paint::stroke_side(&layer).is_some();
    let position = segments(
        ed,
        i,
        "Position",
        [
            ("Inside", 0, glyph!("stroke-inside")),
            ("Center", 1, glyph!("stroke-center")),
            ("Outside", 2, glyph!("stroke-outside")),
        ],
        |l| l.style.stroke_position,
        |l, n| l.style.stroke_position = n,
        layer.closed_outline() || matches!(layer.kind, 9 | 14),
    );
    let sides = sides(ed, rect);
    let slider = paint_fields::range_field(ed, i, "Stroke weight", |l| l.style.weight, set_weight);
    let vars = sections::settings_button(ed, "Stroke settings", None).mt(px(18.));
    view()
        .gap(px(8.))
        .child(
            view()
                .gap(px(4.))
                .child(caption("Line weight"))
                .child(row().gap(px(8.)).child(slider).child(sides)),
        )
        .child(
            row()
                .gap(px(8.))
                .child(position)
                .child(join(ed, i, false))
                .child(vars),
        )
        .child(dynamic(move || profile_row(ed, i)))
        .child(when(
            move || matches!(ed.get(i).kind, 9 | 14),
            move || endpoints(ed),
        ))
}
fn profile_row(ed: Editor, i: usize) -> View {
    let l = ed.get(i);
    let open = !l.closed_outline() && l.points.len() >= 2;
    let caps = segments(
        ed,
        i,
        "End points",
        [
            ("Butt cap", 0, glyph!("cap-butt")),
            ("Square cap", 2, glyph!("cap-square")),
            ("Round cap", 1, glyph!("cap-round")),
        ],
        |l| match l.style.endpoints {
            Some([a, b]) if a != b => usize::MAX,
            Some([a, _]) => a,
            None => l.style.cap,
        },
        |l, n| {
            l.style.cap = n;
            l.style.endpoints = None;
        },
        open && l.style.width_profile == 0,
    );
    row()
        .gap(px(8.))
        .child(caps)
        .child(profile_controls(ed, &l, false))
}

fn profile_controls(ed: Editor, l: &Layer, compact: bool) -> View {
    let enabled = l.supports_profile();
    let reverse = enabled
        && (matches!(l.style.width_profile, 1..=3)
            || (l.style.width_profile == 6
                && if l.style.width_points.is_empty() {
                    l.style.width_samples[0] != l.style.width_samples[4]
                        || l.style.width_samples[1] != l.style.width_samples[3]
                } else {
                    l.style.width_points.keys().any(|&k| {
                        l.style.width_at(k as f64 / 10000.)
                            != l.style.width_at((10000 - k) as f64 / 10000.)
                    })
                }));
    row()
        .gap(px(8.))
        .child(
            view()
                .gap(px(6.))
                .when(!compact, |v| v.child(caption("Width profile")))
                .child(
                    outline()
                        .test_id("Width profile")
                        .tooltip(tip("Width profile"))
                        .w(move || px(if compact { 96. } else { ed.column() }))
                        .h(px(24.))
                        .px(px(7.))
                        .child(paint::profile_preview(&l.style, 54., INK))
                        .child(spacer())
                        .child(down())
                        .when(enabled, |v| {
                            v.on_press(move |e: &PressEvent| paint::open(ed, e, "Width profile"))
                        })
                        .when(!enabled, |v| v.opacity(0.45)),
                ),
        )
        .child(
            button()
                .test_id("Reverse profile")
                .tooltip(tip("Reverse profile"))
                .w(px(24.))
                .h(px(24.))
                .mt(px(if compact { 0. } else { 18. }))
                .child(icon(glyph!("flip-horizontal"), 16., INK))
                .when(reverse, |v| {
                    v.on_press(move || {
                        paint::edit_strokes(
                            ed,
                            |l| l.supports_profile() && l.style.width_profile != 0,
                            |l| l.style.width_reversed = !l.style.width_reversed,
                        )
                    })
                })
                .when(!reverse, |v| {
                    v.opacity(0.3).pointer_events(PointerEvents::None)
                }),
        )
}

fn sides(ed: Editor, rect: bool) -> View {
    button()
        .test_id("Stroke sides")
        .tooltip(tip("Stroke sides"))
        .w(px(24.))
        .h(px(24.))
        .when(rect, |v| {
            v.on_press(move |e: &PressEvent| paint::open(ed, e, "Stroke sides"))
        })
        .when(!rect, |v| {
            v.opacity(0.35).pointer_events(PointerEvents::None)
        })
        .child(dynamic(move || {
            let svg = [
                glyph!("stroke-all"),
                glyph!("stroke-top"),
                glyph!("stroke-right"),
                glyph!("stroke-bottom"),
                glyph!("stroke-left"),
            ];
            match paint::common_side(ed) {
                Some(side) => center().child(icon(svg[side], 16., INK)),
                None if rect => {
                    center()
                        .test_id("Stroke sides mixed")
                        .child(icon(glyph!("minus"), 16., MUTED))
                }
                None => center().child(icon(svg[0], 16., INK)),
            }
        }))
}
pub(super) fn compact_controls(ed: Editor, i: usize) -> View {
    let l = ed.get(i);
    let rect = paint::stroke_side(&l).is_some();
    let position = view()
        .gap(px(6.))
        .child(caption("Position"))
        .child(dropdown(ed, i, "Stroke position", |l| {
            paint::POS[l.style.stroke_position]
        }));
    let weight = view()
        .gap(px(6.))
        .child(caption("Line weight"))
        .child(number(
            ed,
            i,
            "Stroke weight",
            glyph!("weight"),
            |l| l.style.weight,
            set_weight,
        ));
    let options = row()
        .gap(px(4.))
        .child(sections::settings_button(ed, "Stroke settings", None).mt(px(18.)))
        .when(rect, |v| v.child(sides(ed, true).mt(px(18.))));
    view()
        .gap(px(8.))
        .child(
            row()
                .gap(px(8.))
                .child(position)
                .child(weight)
                .child(options),
        )
        .child(when(
            move || ed.motion.active() && ed.get(i).supports_trim(),
            move || trim_fields(ed, i),
        ))
}

fn trim_fields(ed: Editor, i: usize) -> View {
    const START: &str = glyph!("trim-start");
    const END: &str = glyph!("trim-end");
    let start = number(
        ed,
        i,
        "Trim start",
        START,
        |l| l.style.trim_start,
        |l, n| l.style.trim_start = n.clamp(0, 100),
    );
    let end = number(
        ed,
        i,
        "Trim end",
        END,
        |l| l.style.trim_end,
        |l, n| l.style.trim_end = n.clamp(0, 100),
    );
    view()
        .gap(px(6.))
        .child(caption("Path trim"))
        .child(row().gap(px(8.)).child(start).child(end))
}

pub(super) fn endpoints(ed: Editor) -> View {
    tips(ed, false)
}
// Extend the shaft to use the available field width. The menu keeps its
// compact glyphs, and the cap itself stays the same size in either view.
fn tip_preview(side: usize, kind: usize, compact: bool) -> View {
    let shaft = || {
        let bar = view().flex_1().bg(rgb(tone(INK))).h(px(1.));
        if kind >= 3 {
            return bar;
        }
        view()
            .flex_1()
            .h(px(11.))
            .border_t_1()
            .border_b_1()
            .border_color(rgb(tone(INK)))
            .justify_center()
            .child(
                view()
                    .border_t_1()
                    .border_dashed()
                    .border_color(rgb(tone(MUTED))),
            )
    };
    row()
        .flex_1()
        .when(!compact && side == 1, |v| v.child(shaft().mr(px(-1.))))
        .child(icon(paint::tip_icon(side, kind), 16., INK))
        .when(!compact && side == 0, |v| v.child(shaft().ml(px(-1.))))
}

fn tips(ed: Editor, compact: bool) -> View {
    let can_swap = |l: &Layer| !l.locked && paint::line_tips(l).is_some_and(|[a, b]| a != b);
    row()
        .gap(px(8.))
        .children(
            ["Start point", "End point"]
                .into_iter()
                .enumerate()
                .map(move |(side, id)| {
                    view()
                        .gap(px(6.))
                        .when(!compact, |v| v.child(caption(id)))
                        .child(
                            outline()
                                .test_id(id)
                                .w(move || px(if compact { 60. } else { ed.column() - 12. }))
                                .h(px(24.))
                                .px(px(6.))
                                .on_press(move |e: &PressEvent| paint::open(ed, e, id))
                                .child(dynamic(move || {
                                    if let Some(kind) = paint::common_tip(ed, side) {
                                        tip_preview(side, kind, compact)
                                    } else {
                                        view().flex_1().test_id(&format!("{id} mixed")).child(
                                            label(if compact { "—" } else { "Mixed" })
                                                .number_of_lines(1)
                                                .text_color(rgb(tone(MUTED))),
                                        )
                                    }
                                }))
                                .child(view().w(px(4.)))
                                .child(down()),
                        )
                }),
        )
        .child(when(
            move || {
                let accepts = paint::stroke_filter(ed);
                !compact
                    && ed.layers.with(|layers| {
                        ed.ids()
                            .into_iter()
                            .any(|j| layers.get(j).is_some_and(|l| accepts(l) && can_swap(l)))
                    })
            },
            move || {
                action(
                    "Swap start and end points",
                    glyph!("swap-tips"),
                    move || {
                        paint::edit_strokes(ed, can_swap, |l| {
                            if let Some(ends) = &mut l.style.endpoints {
                                ends.swap(0, 1)
                            }
                        })
                    },
                )
                .mt(px(18.))
            },
        ))
}

fn setting(title: &'static str, control: View) -> View {
    row()
        .h(px(24.))
        .child(caption(title).w(px(80.)))
        .child(control)
}

pub(super) fn settings(ed: Editor, i: usize) -> View {
    let show_styles = signal(false);
    let dash_kind = |l: &Layer| match l.style.stroke_dash.as_deref() {
        None => 0,
        Some([_, _]) => 1,
        Some(_) => 2,
    };
    let dash = move || {
        let kind = dash_kind(&ed.get(i));
        selection_matches(ed, i, |l| dash_kind(l) == kind).then_some(kind)
    };
    let tabs = row().rounded(px(5.)).bg(rgb(tone(GRAY))).children(
        ["Basic", "Dynamic", "Brush"]
            .into_iter()
            .enumerate()
            .map(move |(n, title)| {
                let selected = move || selection_matches(ed, i, |l| paint::stroke_type(l) == n);
                button()
                    .flex_1()
                    .h(px(24.))
                    .rounded(px(5.))
                    .test_id(&format!("Stroke tab-{n}"))
                    .bg(move || rgb(tone(if selected() { PAPER } else { GRAY })))
                    .border_1()
                    .border_color(rgb(tone(GRAY)))
                    .child(
                        label(title)
                            .text_color(move || rgb(tone(if selected() { INK } else { MUTED }))),
                    )
                    .when(n == 0 || ed.get(i).supports_profile(), |v| {
                        v.on_press(move || {
                            paint::set_stroke_type(ed, n);
                        })
                    })
            }),
    );
    let line_style = move || {
        outline()
            .w(px(128.))
            .h(px(24.))
            .px(px(7.))
            .test_id("Line style")
            .child(
                text(move || {
                    tr(match dash() {
                        Some(0) => "Solid stroke",
                        Some(1) => "Dashed",
                        Some(_) => "Custom",
                        None => "Mixed",
                    })
                    .to_owned()
                })
                .text_size(px(11.))
                .text_color(rgb(tone(INK))),
            )
            .child(spacer())
            .child(down())
            .on_press(move || show_styles.update(|b| *b = !*b))
    };
    let mut body = view()
        .px(px(16.))
        .py(px(12.))
        .gap(px(8.))
        .child(tabs)
        .child(when(
            move || selection_matches(ed, i, |l| l.style.width_profile == 0),
            move || {
                view()
                    .gap(px(8.))
                    .child(setting("Style", line_style()))
                    .child(when(
                        move || show_styles.get(),
                        move || {
                            chrome::dark(128.).ml(px(80.)).children(
                                ["Solid stroke", "Dashed", "Custom"]
                                    .into_iter()
                                    .enumerate()
                                    .map(move |(n, name)| {
                                        chrome::entry(name).test_id(name).on_press(move || {
                                            show_styles.set(false);
                                            paint::edit_strokes(
                                                ed,
                                                |l| dash_kind(l) != n,
                                                |l| {
                                                    let w = l.style.weight.max(1);
                                                    match n {
                                                        0 => l.style.stroke_dash = None,
                                                        1 => l
                                                            .style
                                                            .stroke_dash
                                                            .get_or_insert_with(|| {
                                                                vec![w * 3, w * 2]
                                                            })
                                                            .truncate(2),
                                                        _ => {
                                                            let pattern = l
                                                                .style
                                                                .stroke_dash
                                                                .get_or_insert_with(|| {
                                                                    vec![w * 3, w * 2]
                                                                });
                                                            if pattern.len() == 2 {
                                                                pattern.extend([w, w * 2])
                                                            }
                                                        }
                                                    }
                                                },
                                            )
                                        })
                                    }),
                            )
                        },
                    ))
                    .child(when(
                        move || dash() == Some(1),
                        move || {
                            row().gap(px(8.)).children(
                                ["Dash length", "Dash gap"].into_iter().enumerate().map(
                                    move |(a, id)| {
                                        view().gap(px(4.)).child(caption(id)).child(
                                            number(
                                                ed,
                                                i,
                                                id,
                                                glyph!("weight"),
                                                move |l| {
                                                    l.style
                                                        .stroke_dash
                                                        .as_ref()
                                                        .and_then(|v| v.get(a))
                                                        .copied()
                                                        .unwrap_or_default()
                                                },
                                                move |l, v| {
                                                    if let Some(value) = l
                                                        .style
                                                        .stroke_dash
                                                        .as_mut()
                                                        .and_then(|pair| pair.get_mut(a))
                                                    {
                                                        *value = v.clamp(1, 10000)
                                                    }
                                                },
                                            )
                                            .w(px(100.)),
                                        )
                                    },
                                ),
                            )
                        },
                    ))
                    .child(when(
                        move || dash() == Some(2),
                        move || custom_pattern(ed, i),
                    ))
            },
        ))
        .child(dynamic(move || {
            setting("Width profile", profile_controls(ed, &ed.get(i), true))
        }));
    if !ed.get(i).points.is_empty() && !ed.get(i).closed_outline() {
        body = body
            .child(divider())
            .child(setting("End points", tips(ed, true)));
    }
    body.child(divider())
        .child(setting("Line join", join(ed, i, true).w(px(128.))))
        .child(when(
            move || ed.layers.with(|ls| ls[i].style.stroke_join == 1),
            move || {
                setting(
                    "Miter angle",
                    fields::decimal_field(
                        ed,
                        i,
                        "Miter angle",
                        glyph!("angle"),
                        |l| i32::from(l.style.miter_angle.unwrap_or(2896)),
                        |l, v| {
                            l.style.miter_angle = Some((v.clamp(1., 180.) * 100.).round() as u16)
                        },
                    )
                    .w(px(128.)),
                )
            },
        ))
        .child(divider())
        .child(
            button()
                .h(px(24.))
                .test_id("Stroke variables")
                .hover(|v| v.bg(rgb(tone(GRAY))))
                .child(label("Stroke variables"))
                .on_press(move || ed.popup.set("Stroke variables")),
        )
}

fn custom_pattern(ed: Editor, i: usize) -> View {
    let draft = signal(None::<String>);
    let save = move || {
        let Some(raw) = draft.get() else { return };
        draft.set(None);
        let values = raw
            .split(|c: char| c == ',' || c.is_whitespace())
            .filter(|s| !s.is_empty())
            .take(65)
            .map(str::parse::<i32>)
            .collect::<Result<Vec<_>, _>>();
        if let Ok(pattern) = values
            && Layer::valid_dash(&pattern)
        {
            paint::edit_strokes(
                ed,
                |l| l.style.stroke_dash.as_ref() != Some(&pattern),
                |l| l.style.stroke_dash = Some(pattern.clone()),
            )
        } else {
            ed.notify("Invalid");
        }
    };
    field().child(
        input()
            .flex_1()
            .text_size(px(11.))
            .text_color(rgb(tone(INK)))
            .test_id("Dash pattern")
            .value(move || {
                draft.get().unwrap_or_else(|| {
                    let layer = ed.get(i);
                    if selection_matches(ed, i, |l| l.style.stroke_dash == layer.style.stroke_dash)
                    {
                        layer.dash_pattern().unwrap_or_default()
                    } else {
                        tr("Mixed").to_owned()
                    }
                })
            })
            .on_change(move |s: &str| draft.set(Some(s.to_owned())))
            .on_submit(move |_: &str| save())
            .on_blur(save),
    )
}
