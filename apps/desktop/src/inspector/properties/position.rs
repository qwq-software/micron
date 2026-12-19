use super::*;

const RULES: [[&str; 5]; 2] = [
    ["Left", "Right", "Center", "Left and right", "Scale"],
    ["Top", "Bottom", "Center", "Top and bottom", "Scale"],
];
// A menu may only mark a value shared by the whole selection.
pub(super) fn shared<T: Copy + Eq>(ed: Editor, i: usize, read: impl Fn(&Layer) -> T) -> Option<T> {
    ed.layers.with(|ls| {
        let value = read(ls.get(i)?);
        ed.others
            .with(|ids| {
                ids.iter()
                    .all(|&j| ls.get(j).is_some_and(|l| read(l) == value))
            })
            .then_some(value)
    })
}
fn all_selected(ed: Editor, accept: impl Fn(&Layer, &[Layer]) -> bool) -> bool {
    ed.layers.with(|ls| {
        let accepts = |id: usize| ls.get(id).is_some_and(|l| accept(l, ls));
        ed.selected.get().is_some_and(&accepts)
            && ed.others.with(|ids| ids.iter().copied().all(accepts))
    })
}

pub(super) fn common_sizing(ed: Editor, mode: layout::Size) -> bool {
    all_selected(ed, |l, ls| layout::supports_sizing(ls, l, mode))
}

fn constraint_icon(axis: usize, rule: Option<usize>) -> &'static str {
    match (axis, rule) {
        (0, Some(0)) => glyph!("layout-align-left"),
        (0, Some(1)) => glyph!("layout-align-right"),
        (0, Some(2)) => glyph!("layout-align-center"),
        (1, Some(0)) => glyph!("layout-align-top"),
        (1, Some(1)) => glyph!("layout-align-bottom"),
        (1, Some(2)) => glyph!("layout-align-middle"),
        (0, Some(3)) => {
            glyph!("distribute-x")
        }
        (1, Some(3)) => {
            glyph!("distribute-y")
        }
        (_, Some(4)) => glyph!("scale-object"),
        _ => glyph!("minus"),
    }
}
pub(super) fn axis_button(ed: Editor, i: usize, a: usize, rule: bool) -> View {
    let id = if rule {
        ["Horizontal constraint", "Vertical constraint"][a]
    } else {
        ["Width sizing", "Height sizing"][a]
    };
    button()
        .test_id(id)
        .tooltip(tip(id))
        .h(px(24.))
        .rounded(px(5.))
        .bg(rgb(tone(GRAY)))
        .when(rule, |v| {
            v.w(move || px(ed.column()))
                .bg(rgb(tone(PAPER)))
                .border_1()
                .border_color(rgb(tone(LINE)))
        })
        .on_press(move |e: &PressEvent| {
            ed.cursor.set((0., e.page_position.y.0));
            ed.popup.set(id)
        })
        .child(dynamic(move || {
            let constraint = if rule {
                shared(ed, i, |l| l.style.constraints[a])
            } else {
                None
            };
            let s = if rule {
                constraint.map_or("Mixed", |n| RULES[a][n])
            } else {
                match shared(ed, i, |l| l.style.sizing[a]) {
                    Some(layout::Size::Fixed) => "",
                    Some(layout::Size::Hug) => "Hug",
                    Some(layout::Size::Fill) => "Fill",
                    None => "Mixed",
                }
            };
            if rule {
                row()
                    .w_full()
                    .px(px(6.))
                    .gap(px(4.))
                    .child(icon(constraint_icon(a, constraint), 14., MUTED))
                    .child(label(s).number_of_lines(1).flex_1())
                    .child(down())
            } else if s.is_empty() {
                row().child(icon(glyph!("chevron-down"), 14., INK))
            } else {
                row().px(px(3.)).child(label(s))
            }
        }))
}
pub fn axis_menu(ed: Editor, id: &'static str, y: f32) -> View {
    use layout::Size::*;
    let Some(i) = ed.selected.get() else {
        return view();
    };
    let a = usize::from(matches!(id, "Height sizing" | "Vertical constraint"));
    let menu = chrome::dark(160.)
        .absolute()
        .right(move || {
            px(if id.ends_with("constraint") {
                ed.right_width() - 176.
            } else if a == 0 {
                ed.column() + 22.
            } else {
                20.
            })
        })
        .top(px(y.min(window().height.0 - 144.).max(8.)));
    let entry = move |name, active| {
        chrome::entry(name).when(active, |v| {
            v.bg(rgb(0x0d8ce9)).child(icon(glyph!("check"), 14., PAPER))
        })
    };
    if id.ends_with("constraint") {
        let current = shared(ed, i, |l| l.style.constraints[a]);
        menu.children(RULES[a].into_iter().enumerate().map(move |(n, name)| {
            entry(name, current == Some(n))
                .test_id(&format!("constraint-{a}-{n}"))
                .on_press(move || {
                    ed.popup.set("");
                    if current != Some(n) {
                        ed.mutate(|l| l.style.constraints[a] = n)
                    }
                })
        }))
    } else {
        let current = shared(ed, i, |l| l.style.sizing[a]);
        menu.children(
            [
                (Fixed, ["Fixed width", "Fixed height"][a]),
                (Hug, "Hug contents"),
                (Fill, "Fill container"),
            ]
            .into_iter()
            .filter(|(m, _)| common_sizing(ed, *m))
            .map(|(m, name)| {
                entry(name, current == Some(m)).on_press(move || {
                    ed.popup.set("");
                    ed.set_sizing(&ed.ids(), a, m);
                })
            }),
        )
    }
}
pub(super) fn group<const N: usize>(
    ed: Editor,
    options: [(&'static str, &'static str); N],
    run: impl Fn(usize, bool) + Copy + 'static,
) -> View {
    row()
        .w(move || px(ed.column()))
        .h(px(24.))
        .bg(rgb(tone(GRAY)))
        .rounded(px(5.))
        .children(options.into_iter().enumerate().map(move |(n, (id, path))| {
            button()
                .h(px(24.))
                .test_id(id)
                .tooltip(tip(id))
                .on_press(move |e: &PressEvent| run(n, e.modifiers.shift))
                .child(icon(path, 16., INK))
                .flex_1()
                .when(n < 2, |v| v.border_r_1().border_color(rgb(PAPER)))
        }))
}
fn constraint_map(ed: Editor, i: usize) -> View {
    let mut pad = center()
        .w(move || px(ed.column()))
        .h(px(56.))
        .rounded(px(5.))
        .bg(rgb(tone(GRAY)));
    let pin = move |axis: usize, edge: usize| {
        button()
            .test_id(&format!("constraint-pin-{axis}-{edge}"))
            .w(px(18.))
            .h(px(18.))
            .on_press(move || {
                let next = match shared(ed, i, |l| l.style.constraints[axis]) {
                    Some(3) => 1 - edge,
                    Some(n) if n == edge => 2,
                    Some(0 | 1) => 3,
                    _ => edge,
                };
                ed.mutate(|l| l.style.constraints[axis] = next)
            })
            .child(
                view()
                    .rounded(px(2.))
                    .w(px(if axis == 0 { 10. } else { 3. }))
                    .h(px(if axis == 0 { 3. } else { 10. }))
                    .bg(move || {
                        let c = shared(ed, i, |l| l.style.constraints[axis]);
                        rgb(tone(if c == Some(3) || c == Some(edge) {
                            BLUE
                        } else {
                            MUTED
                        }))
                    }),
            )
    };
    pad = pad
        .child(pin(1, 0))
        .child(
            row()
                .child(pin(0, 0))
                .child(
                    outline()
                        .w(move || px(ed.column() - 40.))
                        .h(px(20.))
                        .justify_center()
                        .test_id("constraint-center")
                        .tooltip(tip("Center"))
                        .on_press(move || ed.mutate(|l| l.style.constraints = [2, 2]))
                        .child(dynamic(move || {
                            icon(
                                glyph!("plus"),
                                14.,
                                if shared(ed, i, |l| l.style.constraints) == Some([2, 2]) {
                                    BLUE
                                } else {
                                    MUTED
                                },
                            )
                        })),
                )
                .child(pin(0, 1)),
        )
        .child(pin(1, 1));
    pad
}
pub(super) fn position(ed: Editor, i: usize) -> View {
    let enabled = move || ed.alignment_enabled();
    let align = move |n, shift| {
        if enabled() && !ed.align_selection(n, shift) && shift {
            ed.notify("Select movable layers inside frames")
        }
    };
    block().child(title("Position")).pb(px(16.)).child(
        view()
            .gap(px(6.))
            .pt(px(4.))
            .child(caption("Alignment"))
            .child(
                row()
                    .opacity(move || if enabled() { 1. } else { 0.4_f32 })
                    .gap(px(8.))
                    .child(group(
                        ed,
                        [
                            ("Left", glyph!("layout-align-left")),
                            ("Center", glyph!("layout-align-center")),
                            ("Right", glyph!("layout-align-right")),
                        ],
                        align,
                    ))
                    .child(group(
                        ed,
                        [
                            ("Top", glyph!("layout-align-top")),
                            ("Middle", glyph!("layout-align-middle")),
                            ("Bottom", glyph!("layout-align-bottom")),
                        ],
                        move |n, shift| align(n + 3, shift),
                    ))
                    .child(when(enabled, move || {
                        button()
                            .w(px(24.))
                            .h(px(24.))
                            .test_id("Center both")
                            .tooltip(tip("Center both"))
                            .on_press(move |e: &PressEvent| align(6, e.modifiers.shift))
                            .child(icon(glyph!("layout-distribute-vertical"), 16., INK))
                    })),
            )
            .child(caption("Position"))
            .child(
                row()
                    .gap(px(8.))
                    .child(number(ed, i, "X", "X", |l| l.x, |l, n| l.x = n))
                    .child(number(ed, i, "Y", "Y", |l| l.y, |l, n| l.y = n))
                    .child(when(
                        move || {
                            all_selected(ed, |l, ls| {
                                l.parent.is_some_and(|p| ls[p].style.container)
                            })
                        },
                        move || {
                            button()
                                .w(px(24.))
                                .h(px(24.))
                                .test_id("Absolute position")
                                .tooltip(tip("Absolute position"))
                                .bg(move || {
                                    rgb(tone(
                                        if shared(ed, i, |l| l.style.absolute) == Some(true) {
                                            SELECT
                                        } else {
                                            PAPER
                                        },
                                    ))
                                })
                                .child(dynamic(move || {
                                    icon(
                                        glyph!("frame"),
                                        16.,
                                        if shared(ed, i, |l| l.style.absolute) == Some(true) {
                                            BLUE
                                        } else {
                                            INK
                                        },
                                    )
                                }))
                                .on_press(move || {
                                    let absolute =
                                        shared(ed, i, |l| l.style.absolute) != Some(true);
                                    ed.mutate(|l| {
                                        l.style.absolute = absolute;
                                        layout::normalize_child_sizing(l, true);
                                    })
                                })
                        },
                    )),
            )
            .child(when(
                move || {
                    all_selected(ed, |l, ls| {
                        l.parent
                            .is_some_and(|p| !ls[p].style.container || l.style.absolute)
                    })
                },
                move || {
                    view().gap(px(6.)).child(caption("Constraints")).child(
                        row()
                            .gap(px(8.))
                            .child(
                                view()
                                    .gap(px(8.))
                                    .child(axis_button(ed, i, 0, true))
                                    .child(axis_button(ed, i, 1, true)),
                            )
                            .child(constraint_map(ed, i)),
                    )
                },
            ))
            .when(
                !ed.layers
                    .with_untracked(|ls| ls[i].style.sheet.as_ref().is_some_and(|s| !s.code())),
                |v| {
                    v.child(caption("Rotation")).child(
                        row()
                            .gap(px(8.))
                            .child(
                                if untracked(|| micron_vector::shapes::length(&ed.get(i)).is_some())
                                    && !ed.motion.active()
                                {
                                    use micron_vector::shapes::{bearing, rotate_line};
                                    field()
                                        .w(move || px(ed.column()))
                                        .child(icon(glyph!("rotate-quarter"), 16., MUTED))
                                        .child(
                                            input()
                                                .test_id("Rotation")
                                                .flex_1()
                                                .h(px(22.))
                                                .text_size(px(11.))
                                                .text_color(rgb(tone(INK)))
                                                .value(move || {
                                                    format!(
                                                        "{}°",
                                                        (bearing(&ed.get(i)) * 100.).round() / 100.
                                                    )
                                                })
                                                .on_submit(move |raw: &str| {
                                                    if let Ok(v) = raw
                                                        .trim()
                                                        .trim_end_matches('°')
                                                        .parse::<f64>()
                                                        && v.is_finite()
                                                    {
                                                        ed.edit(i, |l| rotate_line(l, v))
                                                    }
                                                }),
                                        )
                                } else {
                                    number(
                                        ed,
                                        i,
                                        "Rotation",
                                        "",
                                        |l| l.angle,
                                        |l, n| l.angle = n % 360,
                                    )
                                },
                            )
                            .child(group(
                                ed,
                                [
                                    ("Rotate 90", glyph!("rotate-quarter")),
                                    ("Flip horizontal", glyph!("flip-horizontal")),
                                    ("Flip vertical", glyph!("flip-vertical")),
                                ],
                                move |n, _| {
                                    ed.edit(i, |l| match n {
                                        0 => l.angle = (l.angle + 90) % 360,
                                        1 => l.flip_x = !l.flip_x,
                                        _ => l.flip_y = !l.flip_y,
                                    })
                                },
                            )),
                    )
                },
            ),
    )
}
