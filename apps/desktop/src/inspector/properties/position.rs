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

// Dimension lines show the constrained axis. Rotation also maps left/right to top/bottom.
fn constraint_symbol(axis: usize, rule: Option<usize>) -> Svg {
    let color = if theme::is_dark() { MUTED } else { 0x888888 };
    let path = match rule {
        Some(0) => "M3 5v6 M3 8h10 M13 6v4",
        Some(1) => "M3 6v4 M3 8h10 M13 5v6",
        Some(2) => "M3 8h10 M8 3v10",
        Some(3) => "M2 4v8 M14 4v8 M2 8h12",
        Some(4) => return icon(glyph!("scale-object"), 14., MUTED),
        _ => return icon(glyph!("minus"), 14., MUTED),
    };
    let svg = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16" fill="none" stroke="currentColor"><path d="{path}"/></svg>"#
    );
    icon(&svg, 16., color).rotate(deg(if axis == 0 { 0. } else { 90. }))
}

fn menu_trigger(ed: Editor, id: &'static str) -> View {
    button()
        .test_id(id)
        .h(px(theme::CONTROL))
        .on_press(move |e: &PressEvent| {
            ed.cursor.set((0., e.page_position.y.0));
            ed.popup.set(id)
        })
}

pub(super) fn sizing_button(ed: Editor, i: usize, a: usize) -> View {
    let id = ["Width sizing", "Height sizing"][a];
    let mode = computed(move || shared(ed, i, |l| l.style.sizing[a]));
    menu_trigger(ed, id)
        .w(px(20.))
        .h(px(20.))
        .flex_shrink_0()
        .rounded(px(4.))
        .bg(move || {
            rgb(tone(if ed.popup.get() == id {
                SELECT
            } else {
                theme::FIELD
            }))
        })
        .hover(|v| v.bg(rgb(tone(theme::FIELD_HOVER))))
        .child(dynamic(move || {
            let (path, hint) = match mode.get() {
                Some(layout::Size::Fixed) => {
                    (glyph!("chevron-down"), ["Fixed width", "Fixed height"][a])
                }
                Some(layout::Size::Hug) => (glyph!("size-hug"), "Hug contents"),
                Some(layout::Size::Fill) => (glyph!("size-fill"), "Fill container"),
                None => (glyph!("minus"), "Mixed"),
            };
            let vertical =
                a == 1 && matches!(mode.get(), Some(layout::Size::Hug | layout::Size::Fill));
            center()
                .size_full()
                .tooltip(tip(hint))
                .child(icon(path, 14., INK).rotate(deg(if vertical { 90. } else { 0. })))
        }))
}

type Constraints = ui::element::Memo<[Option<usize>; 2]>;

fn constraint_button(ed: Editor, a: usize, rules: Constraints) -> View {
    let id = ["Horizontal constraint", "Vertical constraint"][a];
    menu_trigger(ed, id)
        .tooltip(tip(id))
        .w(move || px(ed.column()))
        .bg(rgb(tone(PAPER)))
        .border_1()
        .border_color(move || {
            rgb(if ed.popup.get() == id {
                BLUE
            } else {
                tone(LINE)
            })
        })
        .hover(|v| v.bg(rgb(tone(theme::FIELD))))
        .child(dynamic(move || {
            let rule = rules.get()[a];
            let title = rule.map_or("Mixed", |n| RULES[a][n]);
            row()
                .w_full()
                .px(px(6.))
                .gap(px(4.))
                .child(constraint_symbol(a, rule))
                .child(label(title).number_of_lines(1).flex_1())
                .child(down())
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
fn group<const N: usize>(
    ed: Editor,
    options: [(&'static str, &'static str); N],
    run: impl Fn(usize, bool) + Copy + 'static,
) -> View {
    row()
        .w(move || px(ed.column()))
        .h(px(theme::CONTROL))
        .gap(px(1.))
        .overflow_hidden()
        .bg(rgb(tone(PAPER)))
        .rounded(px(5.))
        .children(options.into_iter().enumerate().map(move |(n, (id, path))| {
            button()
                .h(px(theme::CONTROL))
                .rounded(px(0.))
                .bg(rgb(tone(theme::FIELD)))
                .test_id(id)
                .tooltip(tip(id))
                .on_press(move |e: &PressEvent| run(n, e.modifiers.shift))
                .child(icon(path, 16., INK))
                .flex_1()
        }))
}
pub(super) fn alignment(ed: Editor, align: impl Fn(usize, bool) + Copy + 'static) -> View {
    row()
        .gap(px(theme::GAP))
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
}

fn next_pin(rule: Option<usize>, edge: usize) -> usize {
    match rule {
        Some(3) => 1 - edge,
        Some(n) if n == edge => 2,
        Some(0 | 1) => 3,
        _ => edge,
    }
}

fn pin_mark(rule: Option<usize>, edge: usize) -> (f32, u32) {
    match rule {
        Some(n) if n == edge || n == 3 => (3., BLUE),
        Some(4) => (3., MUTED),
        None => (1., LINE),
        _ => (1., if theme::is_dark() { MUTED } else { 0x888888 }),
    }
}

fn constraint_map(ed: Editor, rules: Constraints) -> View {
    let pin = move |axis: usize, edge: usize| {
        button()
            .test_id(&format!("constraint-pin-{axis}-{edge}"))
            .tooltip(tip(RULES[axis][edge]))
            .w(px(16.))
            .h(px(16.))
            .on_press(move || {
                let next = next_pin(rules.get()[axis], edge);
                ed.mutate(|l| l.style.constraints[axis] = next)
            })
            .child(dynamic(move || {
                let (weight, color) = pin_mark(rules.get()[axis], edge);
                view()
                    .rounded(px(2.))
                    .w(px(if axis == 0 { 10. } else { weight }))
                    .h(px(if axis == 0 { weight } else { 10. }))
                    .bg(rgb(tone(color)))
            }))
    };
    let cross = move |axis: usize| {
        view()
            .absolute()
            .w(px(if axis == 0 { 1. } else { 14. }))
            .h(px(if axis == 0 { 14. } else { 1. }))
            .bg(move || {
                rgb(tone(if rules.get()[axis] == Some(2) {
                    BLUE
                } else {
                    MUTED
                }))
            })
    };
    center()
        .test_id("constraint-map")
        .w(move || px(ed.column()))
        .h(px(56.))
        .rounded(px(5.))
        .bg(rgb(tone(theme::FIELD)))
        .child(pin(1, 0))
        .child(
            row()
                .child(pin(0, 0))
                .child(
                    outline()
                        .w(move || px(ed.column() - 32.))
                        .h(px(theme::CONTROL))
                        .justify_center()
                        .test_id("constraint-center")
                        .tooltip(tip("Center"))
                        .hover(|s| s.bg(rgb(tone(PAPER))))
                        .on_press(move || {
                            if rules.get() != [Some(2); 2] {
                                ed.mutate(|l| l.style.constraints = [2, 2])
                            }
                        })
                        .child(cross(0))
                        .child(cross(1)),
                )
                .child(pin(0, 1)),
        )
        .child(pin(1, 1))
}

fn constraints(ed: Editor, i: usize) -> View {
    let rules = computed(move || {
        ed.layers.with(|ls| {
            let Some(first) = ls.get(i) else {
                return [None; 2];
            };
            let mut axes = first.style.constraints.map(Some);
            ed.others.with(|ids| {
                for &j in ids {
                    let Some(l) = ls.get(j) else { return [None; 2] };
                    for (v, n) in axes.iter_mut().zip(l.style.constraints) {
                        if *v != Some(n) {
                            *v = None
                        }
                    }
                    if axes == [None; 2] {
                        break;
                    }
                }
                axes
            })
        })
    });
    view().gap(px(6.)).child(caption("Constraints")).child(
        row()
            .gap(px(theme::GAP))
            .child(
                view()
                    .gap(px(theme::GAP))
                    .children([0, 1].map(|a| constraint_button(ed, a, rules))),
            )
            .child(constraint_map(ed, rules)),
    )
}
pub(super) fn position(ed: Editor, i: usize) -> View {
    let enabled = move || ed.alignment_enabled();
    let align = move |n, shift| {
        if enabled() && !ed.align_selection(n, shift) && shift {
            ed.notify("Select movable layers inside frames")
        }
    };
    block()
        .test_id("position-section")
        .child(title("Position"))
        .child(
            view()
                .gap(px(theme::GAP))
                .child(
                    alignment(ed, align)
                        .opacity(move || if enabled() { 1. } else { theme::DISABLED })
                        .child(when(enabled, move || {
                            button()
                                .w(px(24.))
                                .h(px(theme::CONTROL))
                                .test_id("Center both")
                                .tooltip(tip("Center both"))
                                .on_press(move |e: &PressEvent| align(6, e.modifiers.shift))
                                .child(icon(glyph!("layout-distribute-vertical"), 16., INK))
                        })),
                )
                .child(
                    row()
                        .gap(px(theme::GAP))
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
                                    .h(px(theme::CONTROL))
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
                                            glyph!("position-absolute"),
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
                    move || constraints(ed, i),
                ))
                .when(
                    !ed.layers
                        .with_untracked(|ls| ls[i].style.sheet.as_ref().is_some_and(|s| !s.code())),
                    |v| {
                        v.child(
                            row()
                                .gap(px(theme::GAP))
                                .child(
                                    if untracked(|| {
                                        micron_vector::shapes::length(&ed.get(i)).is_some()
                                    }) && !ed.motion.active()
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
                                                            (bearing(&ed.get(i)) * 100.).round()
                                                                / 100.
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
                                            move |l, n| ed.write_rotation(l, n),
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
                                        if n == 0 {
                                            ed.rotate_quarter(i)
                                        } else {
                                            ed.flip_axis(i, n == 1)
                                        }
                                    },
                                )),
                        )
                    },
                ),
        )
}

impl Editor {
    pub(crate) fn write_rotation(self, layer: &mut Layer, angle: i32) {
        if self.motion.recording() {
            // A keyframe stores the complete turn count for interpolation.
            layer.angle = angle;
        } else {
            crate::editing::commands::placement::set_rotation(layer, angle);
        }
    }

    fn transform_selection(self, i: usize, apply: impl Fn(&mut Layer)) {
        if self.others.with(Vec::is_empty) {
            self.edit(i, apply);
        } else {
            self.mutate(apply);
        }
    }

    pub(crate) fn flip_axis(self, i: usize, horizontal: bool) {
        self.transform_selection(i, |l| {
            if horizontal {
                l.flip_x = !l.flip_x;
            } else {
                l.flip_y = !l.flip_y;
            }
        });
    }

    pub(crate) fn rotate_quarter(self, i: usize) {
        if self.motion.recording() {
            self.record_pose(self.ids(), true, |l| l.angle = l.angle.saturating_add(90));
        } else {
            self.transform_selection(i, |l| self.write_rotation(l, l.angle % 360 + 90));
        }
    }
}
