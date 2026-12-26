use super::*;
pub(super) fn dropdown(
    ed: Editor,
    i: usize,
    menu: &'static str,
    get: fn(&Layer) -> &'static str,
) -> View {
    feedback(outline())
        .hover(|v| v.bg(rgb(tone(theme::HOVER))))
        .focus_within(|v| v.border_color(rgb(theme::focus())))
        .when(menu == "Font family" && ed.motion.mode.get() != 0, |v| {
            v.bg(rgb(tone(GRAY)))
                .border_color(rgb(tone(GRAY)))
                .hover(|s| s.border_color(rgb(tone(LINE))))
        })
        .h(px(24.))
        .w(move || {
            px(if menu == "Font family" && ed.motion.mode.get() == 0 {
                ed.column() * 2. + 8.
            } else if menu == "Font family" {
                ed.right_width() - 32.
            } else if menu == "Stroke position" {
                ed.column() - 12.
            } else if matches!(menu, "Effect type" | "Guide type") {
                (ed.right_width() - 116.).max(90.)
            } else {
                160.
            })
        })
        .px(px(7.))
        .test_id(menu)
        .tooltip(tip(menu))
        .on_press(move |e: &PressEvent| paint::open(ed, e, menu))
        .child(
            text(move || match menu {
                "Font family" => ed.get(i).font_name().to_owned(),
                "Stroke position" => {
                    tr(paint::common_position(ed).map_or("Mixed", |n| paint::POS[n])).to_owned()
                }
                _ => tr(get(&ed.get(i))).to_owned(),
            })
            .flex_1()
            .number_of_lines(1)
            .text_size(px(11.))
            .text_color(rgb(tone(INK))),
        )
        .child(down())
}

fn alignment_keys(ed: Editor, i: usize) -> View {
    for key in ["left", "right", "up", "down", "w", "a", "s", "d", "b", "x"] {
        on_key_with(
            key,
            KeyOptions {
                for_focus: true,
                repeat: matches!(key, "left" | "right" | "up" | "down"),
                ..Default::default()
            },
            move |_| {
                if !ed.popup.get().is_empty() || ed.selected.get() != Some(i) || ed.preview.get() {
                    return;
                }
                let l = ed.get(i);
                let n = l.style.alignment;
                let (x, y) = (n % 3, n / 3);
                let next = match key {
                    "left" => n - usize::from(x > 0),
                    "right" => n + usize::from(x < 2),
                    "up" => n - 3 * usize::from(y > 0),
                    "down" => n + 3 * usize::from(y < 2),
                    "a" => 3 * y,
                    "d" => 3 * y + 2,
                    "w" => x,
                    "s" => 6 + x,
                    "b" if l.flow == 2 => {
                        return ed.edit(i, |l| l.style.text_baseline = !l.style.text_baseline);
                    }
                    "x" if matches!(l.flow, 1 | 2) => {
                        return ed.edit(i, |l| l.set_auto_gap(!l.auto_gap()));
                    }
                    _ => return,
                };
                if next != n {
                    ed.edit(i, |l| l.style.alignment = next);
                }
            },
        );
    }
    view().absolute().pointer_events(PointerEvents::None)
}

pub(super) fn flow_settings(ed: Editor, i: usize) -> View {
    let expanded = signal(None::<bool>);
    let separate = move || {
        expanded
            .get()
            .unwrap_or_else(|| ed.get(i).style.insets.is_some())
    };
    let alignment = ui::element::element_ref();
    let focused = signal(false);
    view()
        .gap(px(8.))
        .pr(px(8.))
        .child(
            row()
                .items_start()
                .gap(px(8.))
                .child(
                    view()
                        .w(move || px(ed.column()))
                        .gap(px(5.))
                        .child(caption("Alignment"))
                        .child(
                            view()
                                .bg(rgb(tone(theme::FIELD)))
                                .rounded(px(theme::RADIUS))
                                .element_ref(&alignment)
                                .focus(|s| s.border_1().border_color(rgb(BLUE)))
                                .focusable(true)
                                .on_focus(move || focused.set(true))
                                .on_blur(move || focused.set(false))
                                .child(when(move || focused.get(), move || alignment_keys(ed, i)))
                                .children((0..3).map(move |r| {
                                    row().h(px(19.)).children((0..3).map(move |c| {
                                        let n = r * 3 + c;
                                        button()
                                            .flex_1()
                                            .h(px(19.))
                                            .test_id(&format!("alignment-{n}"))
                                            .tooltip(tip([
                                                "Top left",
                                                "Top center",
                                                "Top right",
                                                "Center left",
                                                "Center",
                                                "Center right",
                                                "Bottom left",
                                                "Bottom center",
                                                "Bottom right",
                                            ][n]))
                                            .on_press(move || {
                                                if ed.get(i).style.alignment != n {
                                                    ed.edit(i, |l| l.style.alignment = n)
                                                }
                                                alignment.focus();
                                            })
                                            .child(dynamic(move || {
                                                let active = ed.get(i).style.alignment == n;
                                                if !active {
                                                    return view()
                                                        .rounded(px(1.))
                                                        .w(px(2.))
                                                        .h(px(2.))
                                                        .bg(rgb(tone(MUTED)))
                                                        .opacity(0.55);
                                                }
                                                let vertical = ed.get(i).flow == 1;
                                                view()
                                                    .when(!vertical, |v| v.flex_row())
                                                    .gap(px(1.))
                                                    .children([6., 10., 7.].map(|length| {
                                                        view()
                                                            .rounded(px(1.))
                                                            .w(px(if vertical {
                                                                length
                                                            } else {
                                                                2.
                                                            }))
                                                            .h(px(if vertical {
                                                                2.
                                                            } else {
                                                                length
                                                            }))
                                                            .bg(rgb(BLUE))
                                                    }))
                                            }))
                                    }))
                                })),
                        ),
                )
                .child(
                    view()
                        .gap(px(5.))
                        .child(caption("Gap"))
                        .child(number(
                            ed,
                            i,
                            "Gap",
                            glyph!("spacing-x"),
                            |l| l.gap,
                            |l, n| {
                                l.set_auto_gap(false);
                                l.gap = n.clamp(if l.flow == 3 { 0 } else { -10000 }, 10000)
                            },
                        ))
                        .child(when(
                            move || ed.get(i).style.wrap || ed.get(i).flow == 3,
                            move || {
                                number(
                                    ed,
                                    i,
                                    "Cross gap",
                                    glyph!("spacing-y"),
                                    |l| l.style.gap_y,
                                    |l, n| l.style.gap_y = n.clamp(0, 10000),
                                )
                            },
                        )),
                ),
        )
        .child(when(
            move || ed.get(i).flow == 3 || (ed.get(i).style.wrap && !ed.get(i).style.container),
            move || {
                view().gap(px(5.)).child(caption("Columns")).child(number(
                    ed,
                    i,
                    "Columns",
                    glyph!("grid-columns"),
                    |l| l.style.columns,
                    |l, n| l.style.columns = n.clamp(1, 128),
                ))
            },
        ))
        .child(when(
            move || ed.get(i).flow == 3,
            move || grid_tracks(ed, i),
        ))
        .child(when(
            move || ed.get(i).style.container,
            move || {
                view()
                    .gap(px(4.))
                    .child(
                        inspector_fold(
                            "Individual padding",
                            separate,
                            heading_text(text(move || {
                                tr(if separate() {
                                    "Individual padding"
                                } else {
                                    "Padding"
                                })
                            })),
                        )
                        .tooltip(tip("Individual padding"))
                        .test_id("Individual padding")
                        .h(px(theme::CONTROL))
                        .on_press(move || expanded.set(Some(!separate()))),
                    )
                    .child(when(separate, move || {
                        view()
                            .gap(px(5.))
                            .children([[0, 1], [2, 3]].map(move |pair| {
                                row().gap(px(8.)).children(pair.map(move |a| {
                                    view().flex_1().child(number(
                                        ed,
                                        i,
                                        [
                                            "Padding top",
                                            "Padding right",
                                            "Padding bottom",
                                            "Padding left",
                                        ][a],
                                        ["Top", "Right", "Bottom", "Left"][a],
                                        move |l| l.style.padding_edges()[a],
                                        move |l, n| {
                                            let mut edges = l.style.padding_edges();
                                            edges[a] = n;
                                            l.set_padding_edges(edges);
                                        },
                                    ))
                                }))
                            }))
                    }))
                    .child(when(
                        move || !separate(),
                        move || {
                            number(
                                ed,
                                i,
                                "Padding",
                                glyph!("padding-all"),
                                |l| l.style.padding,
                                |l, n| l.set_padding_edges([n; 4]),
                            )
                        },
                    ))
                    .child(
                        view()
                            .gap(px(5.))
                            .my(px(4.))
                            .child(caption("Canvas stacking"))
                            .child(stacking(ed, i)),
                    )
                    .child(divider())
                    .child(when(
                        move || matches!(ed.get(i).flow, 1 | 2),
                        move || {
                            layout_option(
                                "Space between",
                                glyph!("distribute-x"),
                                move || ed.get(i).auto_gap(),
                                move || ed.edit(i, |l| l.set_auto_gap(!l.auto_gap())),
                            )
                        },
                    ))
                    .child(when(
                        move || matches!(ed.get(i).flow, 1 | 2),
                        move || {
                            layout_option(
                                "Include strokes",
                                glyph!("stroke-center"),
                                move || ed.get(i).style.include_strokes,
                                move || {
                                    ed.edit(i, |l| {
                                        l.style.include_strokes = !l.style.include_strokes
                                    })
                                },
                            )
                        },
                    ))
                    .child(when(
                        move || ed.get(i).flow == 2,
                        move || {
                            layout_option(
                                "Align text baseline",
                                glyph!("baseline"),
                                move || ed.get(i).style.text_baseline,
                                move || {
                                    ed.edit(i, |l| l.style.text_baseline = !l.style.text_baseline)
                                },
                            )
                        },
                    ))
            },
        ))
}

pub(super) fn layout_option(
    name: &'static str,
    glyph: &'static str,
    active: impl Fn() -> bool + Copy + 'static,
    run: impl Fn() + 'static,
) -> View {
    feedback(row())
        .test_id(name)
        .tooltip(tip(name))
        .h(px(theme::CONTROL))
        .gap(px(8.))
        .rounded(px(theme::RADIUS))
        .hover(|v| v.bg(rgb(tone(theme::HOVER))))
        .active(|v| v.bg(rgb(tone(theme::FIELD_HOVER))))
        .on_press(run)
        .child(icon(glyph, 16., MUTED))
        .child(label(name).number_of_lines(1).flex_1())
        .child(center().w(px(16.)).child(check_indicator(active)))
}

fn stacking(ed: Editor, i: usize) -> View {
    let first = computed(move || ed.get(i).style.first_on_top.unwrap_or(false));
    segmented().test_id("Canvas stacking").children(
        ["First on top", "Last on top"]
            .into_iter()
            .enumerate()
            .map(move |(n, name)| {
                let active = move || first.get() == (n == 0);
                segment(active)
                    .test_id(&format!("Canvas stacking-{n}"))
                    .tooltip(tip(name))
                    .gap(px(4.))
                    .px(px(4.))
                    .on_press(move || {
                        if !active() {
                            ed.edit(i, |l| l.style.first_on_top = Some(n == 0));
                        }
                    })
                    .child(dynamic(move || {
                        icon(
                            glyph!("stack-order"),
                            16.,
                            if active() { INK } else { MUTED },
                        )
                        .rotate(deg(if n == 0 { 0. } else { 180. }))
                    }))
                    .child(
                        label(name)
                            .number_of_lines(1)
                            .flex_shrink(1.)
                            .text_color(move || rgb(tone(if active() { INK } else { MUTED }))),
                    )
            }),
    )
}
