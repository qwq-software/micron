use super::*;
use std::collections::{HashMap, HashSet};

type Color = (u32, i32);
#[derive(Clone, Copy, PartialEq)]
enum Slot {
    Fill,
    Stroke,
    Paint(usize),
    End,
    Stop(usize),
}
pub(crate) fn swatches(l: &Layer, mut add: impl FnMut(u32, i32)) {
    colors(l, |_, (c, a)| add(c, a))
}
fn colors(l: &Layer, mut emit: impl FnMut(Slot, Color)) {
    let s = &l.style;
    if l.filled && s.bitmap.is_none() {
        emit(Slot::Fill, (l.fill, s.alpha));
        if s.gradient != 0 {
            emit(Slot::End, (s.end_color, s.alpha));
            for (n, &(_, c)) in s.stops.iter().enumerate() {
                emit(Slot::Stop(n), (c, s.alpha));
            }
        }
    }
    if l.stroke {
        emit(Slot::Stroke, (s.stroke_color, s.stroke_alpha));
    }
    for (n, p) in s.paints.iter().enumerate() {
        if p.kind < 2 && !p.hidden {
            emit(Slot::Paint(n), (p.color, p.alpha));
        }
    }
}

// Pin the original channels for the entire picker gesture. Passing through another
// swatch's value must not make its layers part of the edit.
pub(crate) fn targets(ed: Editor, from: Color) -> impl Fn(u32, i32) + Copy {
    let mut slots = HashMap::<usize, Vec<Slot>>::new();
    for i in ed.editable_branch() {
        if !ed.visible(i) || ed.ancestors_match(i, |_, p| p.locked) {
            continue;
        }
        ed.layers.with_untracked(|layers| {
            colors(&layers[i], |slot, c| {
                if c == from {
                    slots.entry(i).or_default().push(slot)
                }
            })
        });
    }
    let slots = signal(slots);
    move |c, a| {
        slots.with_untracked(|slots| {
            let ids = ed.layers.with_untracked(|ls| {
                slots
                    .keys()
                    .copied()
                    .filter(|&i| i < ls.len())
                    .collect::<Vec<_>>()
            });
            if ids.is_empty() {
                return;
            }
            ed.modify_indexed(ids, |i, l| {
                let l = &mut **l;
                let s = &mut l.style;
                for slot in &slots[&i] {
                    match *slot {
                        Slot::Fill => {
                            l.fill = c;
                            s.alpha = a
                        }
                        Slot::End => {
                            s.end_color = c;
                            s.alpha = a
                        }
                        Slot::Stop(n) => {
                            if let Some(stop) = s.stops.get_mut(n) {
                                stop.1 = c;
                                s.alpha = a
                            }
                        }
                        Slot::Stroke => {
                            s.stroke_color = c;
                            s.stroke_alpha = a
                        }
                        Slot::Paint(n) => {
                            if let Some(p) = s.paints.get_mut(n) {
                                p.color = c;
                                p.alpha = a
                            }
                        }
                    }
                }
            });
        })
    }
}

fn entry(ed: Editor, (c, a): Color) -> View {
    let suffix = if a == 100 {
        format!("{c:06X}")
    } else {
        format!("{c:06X}-{a}")
    };
    let commit = move |color, alpha| {
        if (color, alpha) != (c, a) {
            let write = targets(ed, (c, a));
            ed.checkpoint();
            write(color, alpha)
        }
    };
    let field_value = move |alpha: bool| {
        let draft = signal(None::<String>);
        let submit = move || {
            let Some(s) = draft.get() else { return };
            draft.set(None);
            if alpha {
                if let Ok(n @ 0..=100) = s.trim().trim_end_matches('%').parse() {
                    commit(c, n)
                }
            } else {
                let hex = s.trim().trim_start_matches('#');
                if hex.len() == 6
                    && let Ok(n) = u32::from_str_radix(hex, 16)
                {
                    commit(n, a)
                }
            }
        };
        input()
            .test_id(&format!(
                "{}-{suffix}",
                if alpha {
                    "selection-alpha"
                } else {
                    "selection"
                }
            ))
            .flex_1()
            .text_color(rgb(tone(INK)))
            .text_size(px(11.))
            .select_text_on_focus(true)
            .value(move || {
                draft.get().unwrap_or_else(|| {
                    if alpha {
                        a.to_string()
                    } else {
                        format!("{c:06X}")
                    }
                })
            })
            .on_change(move |s: &str| draft.set(Some(s.into())))
            .on_submit(move |_: &str| submit())
            .on_blur(submit)
    };
    field()
        .w(move || px(ed.column() * 2. - 16.))
        .gap(px(5.))
        .child(
            outline()
                .w(px(14.))
                .h(px(14.))
                .rounded(px(3.))
                .bg(rgb(c))
                .opacity(a as f32 / 100.)
                .test_id(&format!("selection-swatch-{c:06X}-{a}"))
                .on_press(move |e: &PressEvent| {
                    ed.selection_paint.set((c, a));
                    paint::open(ed, e, "Selection paint")
                }),
        )
        .child(field_value(false))
        .child(view().h(px(24.)).w(px(1.)).bg(rgb(tone(PAPER))))
        .child(
            row()
                .w(px(42.))
                .child(field_value(true))
                .child(label("%").text_color(rgb(tone(MUTED)))),
        )
}

pub(super) fn selection_colors(ed: Editor) -> View {
    let open = signal(false);
    let branch = computed(move || ed.branch());
    let palette = computed(move || {
        let mut seen = HashSet::new();
        let mut result = Vec::new();
        branch.with(|ids| {
            ed.layers.with(|ls| {
                for &i in ids {
                    if let Some(l) = ls.get(i)
                        && ed.visible(i)
                    {
                        colors(l, |_, c| {
                            if seen.insert(c) {
                                result.push(c)
                            }
                        });
                    }
                }
            })
        });
        result
    });
    view().child(when(
        move || branch.with(|ids| ids.len() > 1) && palette.with(|v| v.len() > 1),
        move || {
            block()
                .pb(move || px(if open.get() { 16. } else { 0. }))
                .child(
                    title("Selection colors")
                        .test_id("Selection colors")
                        .tooltip(tip("Selection colors"))
                        .on_press(move || open.update(|v| *v = !*v))
                        .child(dynamic(move || {
                            if open.get() {
                                return view().child(down());
                            }
                            let colors = palette.get();
                            row()
                                .gap(px(6.))
                                .pr(px(8.))
                                .children(colors.iter().take(3).map(|&(c, a)| {
                                    outline()
                                        .rounded(px(2.))
                                        .w(px(9.))
                                        .h(px(9.))
                                        .bg(rgb(c))
                                        .opacity(a as f32 / 100.)
                                }))
                                .when(colors.len() > 3, |v| {
                                    v.child(
                                        text(format!("+{}", colors.len().saturating_sub(3)))
                                            .text_size(px(11.))
                                            .text_color(rgb(tone(MUTED))),
                                    )
                                })
                        })),
                )
                .child(when(
                    move || open.get(),
                    move || {
                        view().gap(px(8.)).child(each(
                            move || palette.get(),
                            |c| *c,
                            move |color, _| entry(ed, color.get_untracked()),
                        ))
                    },
                ))
        },
    ))
}
