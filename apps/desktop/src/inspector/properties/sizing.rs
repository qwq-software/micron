use super::*;
fn limits(ed: Editor, i: usize) -> View {
    let expanded = signal(false);
    view()
        .gap(px(4.))
        .child(option(
            "Size limits",
            move || expanded.get(),
            move || expanded.update(|v| *v = !*v),
        ))
        .child(when(
            move || expanded.get(),
            move || {
                view()
                    .gap(px(5.))
                    .child(caption("Width / Height · 0 removes limit"))
                    .children([false, true].map(move |max| {
                        row().gap(px(8.)).children([0, 1].map(move |a| {
                            let id = if max {
                                ["Max width", "Max height"]
                            } else {
                                ["Min width", "Min height"]
                            };
                            number(
                                ed,
                                i,
                                id[a],
                                if max {
                                    ["Max W", "Max H"][a]
                                } else {
                                    ["Min W", "Min H"][a]
                                },
                                move |l| {
                                    if max {
                                        l.style.maximum[a]
                                    } else {
                                        l.style.minimum[a]
                                    }
                                },
                                move |l, n| layout::set_limit(l, a, max, n),
                            )
                        }))
                    }))
            },
        ))
}
pub(super) fn layout(ed: Editor, i: usize) -> View {
    let kind = ed.layers.with_untracked(|ls| ls[i].kind);
    let is_text = kind == 4;
    let compact = ed.others.with_untracked(Vec::is_empty)
        && (kind != 1 || ed.layers.with_untracked(|ls| ls[i].repeat.is_some()))
        && ed
            .layers
            .with_untracked(|ls| !ls[i].component && !ls[i].style.container && ls[i].flow == 0);
    let limits_allowed = !compact
        || (!ed.motion.active()
            && (is_text
                || untracked(|| {
                    ed.get(i)
                        .parent
                        .is_some_and(|id| ed.get(id).style.container)
                })));
    let linked = computed(move || position::shared(ed, i, |l| l.style.lock_ratio) == Some(true));
    block()
        .child(
            row()
                .h(px(40.))
                .child(
                    text(move || {
                        if ed.get(i).flow == 0 {
                            tr("Layout")
                        } else {
                            tr("Auto layout")
                        }
                    })
                    .text_size(px(11.))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(rgb(tone(INK))),
                )
                .child(spacer())
                .child(when(
                    move || {
                        ed.layers.with(|ls| {
                            ls.get(i)
                                .is_some_and(|l| l.kind == 1 && !l.is_group && !l.locked)
                        })
                    },
                    move || {
                        action("Resize to fit", glyph!("arrows-minimize"), move || {
                            ed.resize_to_fit()
                        })
                    },
                ))
                .when(!compact, |v| {
                    v.child(action(
                        "Auto layout",
                        glyph!("layout-grid-add"),
                        move || ed.layout(if ed.get(i).flow == 0 { 1 } else { 0 }, ed.get(i).gap),
                    ))
                }),
        )
        .child(
            view()
                .gap(px(6.))
                .pt(px(4.))
                .when(is_text, |v| {
                    v.child(caption("Resizing")).child(text_resizing(ed, i))
                })
                .when(!is_text && !compact, |v| {
                    v.child(caption("Flow")).child(
                        row()
                            .gap(px(8.))
                            .child(
                                row()
                                    .w(move || px(ed.column() * 2. + 8.))
                                    .h(px(24.))
                                    .rounded(px(5.))
                                    .bg(rgb(tone(GRAY)))
                                    .children(
                                        [
                                            glyph!("flow-free"),
                                            glyph!("flow-vertical"),
                                            glyph!("flow-horizontal"),
                                            glyph!("layout-grid"),
                                        ]
                                        .into_iter()
                                        .enumerate()
                                        .map(
                                            move |(n, path)| {
                                                button()
                                                    .flex_1()
                                                    .h(px(24.))
                                                    .test_id(
                                                        ["Free", "Vertical", "Horizontal", "Grid"]
                                                            [n],
                                                    )
                                                    .tooltip(tip([
                                                        "Free",
                                                        "Vertical",
                                                        "Horizontal",
                                                        "Grid",
                                                    ][n]))
                                                    .on_press(move || ed.layout(n, ed.get(i).gap))
                                                    .child(dynamic(move || {
                                                        let active = ed.get(i).flow == n;
                                                        center()
                                                            .w_full()
                                                            .h(px(24.))
                                                            .rounded(px(5.))
                                                            .when(active, |v| {
                                                                v.bg(rgb(tone(PAPER)))
                                                                    .border_1()
                                                                    .border_color(rgb(tone(LINE)))
                                                            })
                                                            .child(icon(
                                                                path,
                                                                16.,
                                                                if active { INK } else { MUTED },
                                                            ))
                                                    }))
                                            },
                                        ),
                                    ),
                            )
                            .child(when(
                                move || matches!(ed.get(i).flow, 1 | 2),
                                move || {
                                    button()
                                        .test_id("Wrap")
                                        .tooltip(tip("Wrap"))
                                        .w(px(24.))
                                        .h(px(24.))
                                        .rounded(px(5.))
                                        .bg(move || {
                                            rgb(tone(if ed.get(i).style.wrap {
                                                SELECT
                                            } else {
                                                PAPER
                                            }))
                                        })
                                        .on_press(move || {
                                            ed.edit(i, |l| {
                                                l.style.wrap = !l.style.wrap;
                                                if l.style.columns == 0 {
                                                    l.style.columns = 2
                                                }
                                            })
                                        })
                                        .child(dynamic(move || {
                                            icon(
                                                glyph!("flow-wrap"),
                                                16.,
                                                if ed.get(i).style.wrap { BLUE } else { INK },
                                            )
                                        }))
                                },
                            )),
                    )
                })
                .child(
                    when(
                        move || ed.get(i).flow != 0,
                        move || row().child(caption("Resizing")),
                    )
                    .otherwise(|| row().child(caption("Dimensions"))),
                )
                .child(
                    row()
                        .gap(px(8.))
                        .child(number_size(ed, i, true))
                        .child(number_size(ed, i, false))
                        .child(when(
                            move || {
                                micron_vector::shapes::length(&ed.get(i)).is_none()
                                    && !ed
                                        .ids()
                                        .iter()
                                        .any(|&id| ed.ancestors_match(id, |_, p| p.instance))
                            },
                            move || {
                                action("Lock ratio", glyph!("aspect-ratio"), move || {
                                    let on = !linked.get();
                                    ed.mutate(|l| l.style.lock_ratio = on);
                                })
                                .bg(move || rgb(tone(if linked.get() { SELECT } else { PAPER })))
                            },
                        )),
                )
                .child(when(
                    move || {
                        !ed.others.with(Vec::is_empty)
                            && (ed.smart_spacing(0).is_some() || ed.smart_spacing(1).is_some())
                    },
                    move || smart_fields(ed),
                ))
                .when(
                    limits_allowed && (!is_text || ed.motion.mode.get() != 0),
                    |v| v.child(limits(ed, i)),
                )
                .child(when(
                    move || ed.get(i).flow != 0,
                    move || flow_settings(ed, i),
                ))
                .when(!compact && (!is_text || ed.motion.mode.get() != 0), |v| {
                    v.child(
                        row()
                            .h(px(24.))
                            .gap(px(8.))
                            .on_press(move || ed.edit(i, |l| l.clip = !l.clip))
                            .child(
                                outline()
                                    .w(px(16.))
                                    .h(px(16.))
                                    .rounded(px(2.))
                                    .bg(rgb(tone(GRAY)))
                                    .border_color(rgb(0xcccccc))
                                    .child(when(
                                        move || ed.get(i).clip,
                                        || icon(glyph!("check"), 14., INK),
                                    )),
                            )
                            .child(label("Clip content")),
                    )
                }),
        )
}
fn number_size(ed: Editor, i: usize, width: bool) -> View {
    let (id, symbol) = if width {
        ("Width", "W")
    } else {
        ("Height", "H")
    };
    if untracked(|| micron_vector::shapes::length(&ed.get(i)).is_some()) {
        let body = field()
            .w(move || px(ed.column()))
            .child(label(symbol).text_color(rgb(tone(MUTED))));
        if !width {
            return body.child(label("0").test_id("Line height zero"));
        }
        return body.child(
            input()
                .test_id("Width")
                .h(px(22.))
                .flex_1()
                .text_size(px(11.))
                .value(move || {
                    format!(
                        "{}",
                        (micron_vector::shapes::length(&ed.display_layer(i)).unwrap_or_default()
                            * 100.)
                            .round()
                            / 100.
                    )
                })
                .on_submit(move |raw: &str| {
                    if let Ok(v) = raw.parse::<f64>()
                        && (1. ..=1000000.).contains(&v)
                    {
                        ed.edit(i, |l| micron_vector::shapes::resize_line(l, v))
                    }
                }),
        );
    }
    let axis = usize::from(!width);
    fields::decimal_field(
        ed,
        i,
        id,
        symbol,
        move |l| l.dim(axis),
        move |l, value| layout::set_dimension(l, axis, value, l.style.lock_ratio),
    )
}
// Preview locally so a drag creates only one undo entry or auto-key.

// The text presets change both axes in one edit, so a single undo restores
// mixed sizing (including Fill in a parent auto layout).
fn text_resizing(ed: Editor, i: usize) -> View {
    use crate::layout::Size::{Fixed, Hug};
    row()
        .w(move || px(ed.column() * 2. + 8.))
        .h(px(24.))
        .rounded(px(5.))
        .bg(rgb(tone(GRAY)))
        .children(
            [
                ("Auto width", [Hug, Hug], glyph!("text-auto-width")),
                ("Auto height", [Fixed, Hug], glyph!("text-auto-height")),
                ("Fixed size", [Fixed, Fixed], glyph!("text-fixed-size")),
            ]
            .map(move |(id, sizing, svg)| {
                let selected =
                    computed(move || position::shared(ed, i, |l| l.style.sizing) == Some(sizing));
                button()
                    .flex_1()
                    .h(px(24.))
                    .rounded(px(5.))
                    .test_id(id)
                    .tooltip(text::hint(id))
                    .style_when(
                        move || selected.get(),
                        |v| {
                            v.bg(rgb(tone(PAPER)))
                                .border_1()
                                .border_color(rgb(tone(LINE)))
                        },
                    )
                    .on_press(move || {
                        if !selected.get() {
                            ed.mutate(|l| {
                                if l.kind == 4 {
                                    l.style.sizing = sizing
                                }
                            })
                        }
                    })
                    .child(dynamic(move || {
                        icon(svg, 16., if selected.get() { INK } else { MUTED })
                    }))
            }),
        )
}

fn smart_fields(ed: Editor) -> View {
    let mut fields = row().gap(px(8.));
    for (a, (id, glyph)) in [
        ("Horizontal spacing", glyph!("spacing-x")),
        ("Vertical spacing", glyph!("spacing-y")),
    ]
    .into_iter()
    .enumerate()
    {
        let value = computed(move || ed.smart_spacing(a).map(|s| s.value));
        fields = fields.child(when(
            move || value.get().is_some(),
            move || {
                let draft = signal(None::<String>);
                let commit = move |s: &str| {
                    draft.set(None);
                    if let Some(n) = numeric::decimal(s).filter(|n| *n >= 0.) {
                        if let Err(reason) = ed.set_smart_spacing(a, n, false) {
                            ed.notify(reason);
                        }
                    } else {
                        ed.notify("Invalid");
                    }
                };
                field()
                    .flex_1()
                    .h(px(24.))
                    .tooltip(tip(id))
                    .child(
                        center()
                            .w(px(16.))
                            .h(px(22.))
                            .test_id(&format!("scrub-{id}"))
                            .cursor(Cursor::EwResize)
                            .on_touch(interaction::spacing_drag(ed, a, signal(None), true))
                            .child(icon(glyph, 14., MUTED)),
                    )
                    .child(
                        input()
                            .flex_1()
                            .test_id(id)
                            .text_size(px(11.))
                            .text_color(rgb(tone(INK)))
                            .select_text_on_focus(true)
                            .value(move || {
                                draft
                                    .get()
                                    .unwrap_or_else(|| value.get().unwrap_or_default().to_string())
                            })
                            .on_change(move |s: &str| draft.set(Some(s.into())))
                            .on_submit(commit)
                            .on_blur(move || {
                                if let Some(s) = draft.get() {
                                    commit(&s)
                                }
                            }),
                    )
            },
        ));
    }
    fields
}
