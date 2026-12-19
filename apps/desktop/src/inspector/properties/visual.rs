use super::*;
pub(super) fn advanced_panel(ed: Editor, i: usize) -> View {
    let mut panel = view();
    if ed.get(i).kind == 4 {
        let mut controls = block().gap(px(5.)).child(title("Text layout"));
        for (a, items) in [
            ["Left", "Center", "Right"],
            ["Top", "Middle", "Bottom"],
            ["Normal", "Underline", "Strike"],
        ]
        .into_iter()
        .enumerate()
        .skip(if ed.motion.mode.get() != 1 { 2 } else { 0 })
        {
            controls = controls.child(row().gap(px(3.)).children(
                items.into_iter().enumerate().map(move |(n, name)| {
                    button()
                        .flex_1()
                        .h(px(24.))
                        .bg(move || {
                            let s = ed.get(i).style;
                            rgb(tone(
                                if [s.text_align[0], s.text_align[1], s.decoration][a] == n {
                                    SELECT
                                } else {
                                    GRAY
                                },
                            ))
                        })
                        .on_press(move || {
                            ed.edit(i, |l| {
                                if a == 2 {
                                    l.style.decoration = n
                                } else {
                                    l.style.text_align[a] = n
                                }
                            })
                        })
                        .child(label(name))
                }),
            ))
        }
        panel = panel.child(
            controls
                .child(range_controls(ed, i))
                .child(caption("Maximum lines · 0 for all"))
                .child(number(
                    ed,
                    i,
                    "Maximum lines",
                    "",
                    |l| l.style.max_lines as i32,
                    |l, v| l.style.max_lines = v.clamp(0, 10000) as usize,
                )),
        )
    }
    panel = panel.child(when(
        move || ed.get(i).flow == 3,
        move || grid_tracks(ed, i),
    ));
    if ed.get(i).parent.is_some_and(|j| ed.get(j).flow == 3) {
        panel = panel.child(
            block().child(title("Grid span")).child(
                row()
                    .gap(px(8.))
                    .child(number(
                        ed,
                        i,
                        "Column span",
                        "C",
                        |l| l.style.span[0] as i32,
                        |l, n| l.style.span[0] = n.clamp(1, 64) as usize,
                    ))
                    .child(number(
                        ed,
                        i,
                        "Row span",
                        "R",
                        |l| l.style.span[1] as i32,
                        |l, n| l.style.span[1] = n.clamp(1, 64) as usize,
                    )),
            ),
        )
    }
    panel
}
pub(super) fn add_paint(ed: Editor, i: usize, kind: usize) {
    if ed.get(i).style.paints.len() >= 32 {
        ed.notify("Paint limit reached");
        return;
    }
    ed.edit(i, |l| {
        l.style.paints.push(advanced::Paint {
            kind,
            color: 0,
            alpha: [40, 20, 25][kind],
            width: if kind == 1 { l.style.weight } else { 2 },
            x: 0,
            y: 4,
            blur: 8,
            hidden: false,
        })
    });
}
// Split the widest interval without changing the ramp. Use the actual
// integer stop position for interpolation when a span has odd length.
fn insert_gradient_stop(l: &mut Layer) {
    if l.style.stops.len() >= 32 {
        return;
    }
    let ramp = l.style.gradient_stops(l.fill);
    let Some(&[(a, left, la), (b, right, ra)]) =
        ramp.windows(2).rev().max_by_key(|p| p[1].0 - p[0].0)
    else {
        return;
    };
    let width = u32::from(b - a);
    if width < 2 {
        return;
    }
    let pos = (a + b) / 2;
    let t = u32::from(pos - a);
    let mut color = 0;
    for shift in [0, 8, 16] {
        let x = (left >> shift) & 255u32;
        let y = (right >> shift) & 255u32;
        color |= ((x * (width - t) + y * t + width / 2) / width) << shift;
    }
    if !l.style.stop_alpha.is_empty() {
        let alpha = (u32::from(la) * (width - t) + u32::from(ra) * t + width / 2) / width;
        l.style
            .stop_alpha
            .insert(l.style.stops.len() + 1, alpha as u8);
    }
    l.style.stops.push((pos, color));
    l.style.sort_stops();
}

#[test]
fn gradient_stop_preserves_ramp_and_skips_occupied_positions() {
    let mut l = Layer::new("Ramp", 0);
    l.fill = 0xff0000;
    l.style.end_color = 0x0000ff;
    insert_gradient_stop(&mut l);
    assert_eq!(l.style.stops, [(50, 0x800080)]);
    insert_gradient_stop(&mut l);
    insert_gradient_stop(&mut l);
    assert_eq!(
        l.style.stops,
        [(25, 0xc00040), (50, 0x800080), (75, 0x4000c0)]
    );
}

pub(super) fn paints(ed: Editor, i: usize, kind: usize) -> View {
    // Do not rebuild paint inputs when unrelated fields like position change.
    let data = computed(move || {
        ed.layers.with(|ls| {
            ls.get(i).map(|l| {
                (
                    l.style.paints.clone(),
                    kind == 0 && l.filled && l.style.gradient != 0,
                    if kind == 0 {
                        l.style.stops.clone()
                    } else {
                        vec![]
                    },
                )
            })
        })
    });
    view().child(dynamic(move || {
        let Some((paints, gradient, stops)) = data.get() else {
            return view();
        };
        if !gradient && !paints.iter().any(|p| p.kind == kind) {
            return view();
        }
        let draw = ed.motion.mode.get() == 0;
        let mut list = view().gap(px(if draw { 0. } else { 6. }));
        let mut prior = None;
        // Paints render back to front. The inspector lists the top paint first.
        for (n, p) in paints
            .into_iter()
            .enumerate()
            .rev()
            .filter(|(_, p)| p.kind == kind)
        {
            if draw && kind < 2 {
                let hover = signal(false);
                let open = move |e: &PressEvent| {
                    ed.ui.paint_index.set(Some(n));
                    paint::open(ed, e, "Stack paint");
                };
                list = list.child(
                    row()
                        .gap(px(4.))
                        .on_mouse_enter(move |_: &MouseEvent| hover.set(true))
                        .on_mouse_leave(move |_: &MouseEvent| hover.set(false))
                        .child(
                            row()
                                .flex_1()
                                .ml(px(-4.))
                                .mr(px(8.))
                                .px(px(4.))
                                .h(px(40.))
                                .rounded(px(5.))
                                .gap(px(8.))
                                .bg(move || rgb(tone(if hover.get() { GRAY } else { PAPER })))
                                .test_id(&format!("Stack paint {n}"))
                                .on_press(open)
                                .child(
                                    row()
                                        .w(px(32.))
                                        .h(px(32.))
                                        .rounded(px(5.))
                                        .overflow_hidden()
                                        .child(view().w(px(16.)).h_full().bg(rgb(p.color)))
                                        .child(
                                            view()
                                                .w(px(16.))
                                                .h_full()
                                                .child(paint_fields::checker(16))
                                                .child(
                                                    view()
                                                        .absolute()
                                                        .w_full()
                                                        .h_full()
                                                        .bg(paint::ink(p.color, p.alpha)),
                                                ),
                                        ),
                                )
                                .child(
                                    view()
                                        .flex_1()
                                        .gap(px(2.))
                                        .child(
                                            text(format!("{:06X}", p.color))
                                                .text_size(px(11.))
                                                .text_color(rgb(tone(INK))),
                                        )
                                        .child(
                                            text(format!("{}% · {}", p.alpha, tr("Solid")))
                                                .text_size(px(9.5))
                                                .text_color(rgb(tone(MUTED))),
                                        ),
                                ),
                        )
                        .child(
                            action(
                                "Toggle paint",
                                if p.hidden {
                                    glyph!("eye-closed")
                                } else {
                                    glyph!("paint-visible")
                                },
                                move || {
                                    ed.edit(i, |l| {
                                        if let Some(p) = l.style.paints.get_mut(n) {
                                            p.hidden = !p.hidden;
                                        }
                                    })
                                },
                            )
                            .opacity(move || {
                                if hover.get() || p.hidden {
                                    1_f32
                                } else {
                                    0_f32
                                }
                            }),
                        )
                        .child(action("Remove paint", glyph!("paint-remove"), move || {
                            ed.popup.set("");
                            ed.edit(i, |l| {
                                l.style.paints.remove(n);
                            })
                        })),
                );
                continue;
            }
            let mut line = row()
                .gap(px(4.))
                .child(label(["Fill", "Stroke", "Drop shadow"][p.kind]))
                .child(spacer());
            if let Some(previous) = prior.replace(n) {
                line = line.child(
                    button()
                        .child(label("Up"))
                        .on_press(move || ed.edit(i, |l| l.style.paints.swap(n, previous))),
                )
            }
            if kind == 2 {
                list = list.child(
                    line.child(sections::settings_button(ed, "Shadow settings", Some(n)))
                        .child(sections::visibility(
                            "Toggle paint",
                            move || ed.get(i).style.paints.get(n).is_some_and(|p| !p.hidden),
                            move || {
                                ed.edit(i, |l| {
                                    let p = &mut l.style.paints[n];
                                    p.hidden = !p.hidden
                                })
                            },
                        ))
                        .child(action("Remove paint", glyph!("minus"), move || {
                            ed.edit(i, |l| {
                                l.style.paints.remove(n);
                            })
                        })),
                );
                continue;
            }
            list = list
                .child(
                    line.child(
                        action("Toggle paint", glyph!("eye"), move || {
                            ed.edit(i, |l| {
                                let p = &mut l.style.paints[n];
                                p.hidden = !p.hidden
                            })
                        })
                        .opacity(if p.hidden { 0.3 } else { 1. }),
                    )
                    .child(action(
                        "Remove paint",
                        glyph!("minus"),
                        move || {
                            ed.edit(i, |l| {
                                l.style.paints.remove(n);
                            })
                        },
                    )),
                )
                .child(
                    row()
                        .gap(px(4.))
                        .child(hex_entry(p.color, move |c| {
                            ed.edit(i, |l| l.style.paints[n].color = c)
                        }))
                        .child(number(
                            ed,
                            i,
                            "Layer alpha",
                            "%",
                            move |l| l.style.paints.get(n).map_or(0, |p| p.alpha),
                            move |l, v| l.style.paints[n].alpha = v.clamp(0, 100),
                        )),
                );
        }
        if gradient {
            list = list
                .child(title("Gradient stops").child(action(
                    "Add stop",
                    glyph!("plus"),
                    move || {
                        if ed.get(i).style.stops.len() < 32 {
                            ed.edit(i, insert_gradient_stop)
                        } else {
                            ed.notify("Paint limit reached")
                        }
                    },
                )))
                .child(number(
                    ed,
                    i,
                    "Gradient angle",
                    "°",
                    |l| l.style.gradient_angle,
                    |l, n| l.style.gradient_angle = n % 360,
                ));
            for (n, (_, c)) in stops.into_iter().enumerate() {
                list = list.child(
                    row()
                        .gap(px(4.))
                        .child(hex_entry(c, move |v| {
                            ed.edit(i, |l| l.style.stops[n].1 = v)
                        }))
                        .child(number(
                            ed,
                            i,
                            "Stop position",
                            "%",
                            move |l| l.style.stops.get(n).map_or(0, |p| p.0 as i32),
                            move |l, v| {
                                if let Some(stop) = l.style.stops.get_mut(n) {
                                    stop.0 = v.clamp(0, 100) as u8;
                                    l.style.sort_stops();
                                }
                            },
                        ))
                        .child(action("Remove stop", glyph!("minus"), move || {
                            ed.edit(i, |l| {
                                l.style.stops.remove(n);
                                if !l.style.stop_alpha.is_empty() {
                                    l.style.stop_alpha.remove(n + 1);
                                }
                            })
                        })),
                )
            }
        }

        // In Draw the parent already supplies section padding and the divider.
        if draw && kind < 2 {
            list
        } else {
            block().pt(px(8.)).child(list)
        }
    }))
}
fn hex_entry(color: u32, write: impl Fn(u32) + 'static) -> View {
    field()
        .flex_1()
        .child(view().w(px(12.)).h(px(12.)).bg(rgb(color)))
        .child(
            input()
                .text_color(rgb(tone(INK)))
                .flex_1()
                .text_size(px(11.))
                .default_value(format!("{color:06X}"))
                .select_text_on_focus(true)
                .on_submit(move |s: &str| {
                    if let Ok(n) = u32::from_str_radix(s.trim().trim_start_matches('#'), 16)
                        && n <= 0xffffff
                    {
                        write(n)
                    }
                }),
        )
}
fn range_controls(ed: Editor, i: usize) -> View {
    let apply = move |color: Option<u32>, bold: bool, font: bool| {
        let Some((_, start, end)) = ed.ui.range.get().filter(|r| r.0 == i) else {
            return;
        };
        ed.editing.set(None);
        ed.edit(i, |l| {
            if !l.content.is_char_boundary(start) || !l.content.is_char_boundary(end) {
                return;
            }
            let mut run = l
                .style
                .runs
                .iter()
                .rev()
                .find(|r| r.start <= start && r.end >= end)
                .cloned()
                .unwrap_or(advanced::Run {
                    start,
                    end,
                    color: INK,
                    family: l.style.family,
                    weight: l.weight(),
                });
            run.start = start;
            run.end = end;
            if let Some(c) = color {
                run.color = c
            }
            if bold {
                run.weight = if run.weight >= 600 { 400 } else { 700 }
            }
            if font {
                run.family = (run.family + 1) % layout::FONTS.len()
            }
            l.style.runs.retain(|r| r.start < start || r.end > end);
            if l.style.runs.len() < 256 {
                l.style.runs.push(run)
            }
        })
    };
    view()
        .gap(px(4.))
        .child(caption("Selected text"))
        .child(
            row()
                .gap(px(4.))
                .child(hex_entry(INK, move |c| apply(Some(c), false, false)))
                .child(
                    button()
                        .child(bold("B"))
                        .on_press(move || apply(None, true, false)),
                )
                .child(
                    button()
                        .child(label("Next font"))
                        .on_press(move || apply(None, false, true)),
                ),
        )
        .child(
            button()
                .child(label("Clear inline formatting"))
                .on_press(move || ed.edit(i, |l| l.style.runs.clear())),
        )
}

pub(super) fn shadow_fields(ed: Editor, i: usize, n: usize) -> View {
    let p = ed.get(i).style.paints[n].clone();
    view()
        .gap(px(8.))
        .child(
            row()
                .gap(px(4.))
                .child(number(
                    ed,
                    i,
                    "Layer offset x",
                    "X",
                    move |l| l.style.paints.get(n).map_or(0, |p| p.x),
                    move |l, v| l.style.paints[n].x = v.clamp(-9999, 9999),
                ))
                .child(number(
                    ed,
                    i,
                    "Layer offset y",
                    "Y",
                    move |l| l.style.paints.get(n).map_or(0, |p| p.y),
                    move |l, v| l.style.paints[n].y = v.clamp(-9999, 9999),
                )),
        )
        .child(number(
            ed,
            i,
            "Layer blur",
            "Blur",
            move |l| l.style.paints.get(n).map_or(0, |p| p.blur),
            move |l, v| l.style.paints[n].blur = v.clamp(0, 500),
        ))
        .child(caption("Color"))
        .child(
            row()
                .gap(px(8.))
                .child(hex_entry(p.color, move |c| {
                    ed.edit(i, |l| l.style.paints[n].color = c)
                }))
                .child(number(
                    ed,
                    i,
                    "Layer alpha",
                    "%",
                    move |l| l.style.paints.get(n).map_or(0, |p| p.alpha),
                    move |l, v| l.style.paints[n].alpha = v.clamp(0, 100),
                )),
        )
}
