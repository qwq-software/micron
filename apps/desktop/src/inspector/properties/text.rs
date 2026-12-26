use super::*;
pub(super) fn exposure_editor(ed: Editor, i: usize, is_text: bool) -> View {
    let open = signal(false);
    let spec = move || ed.get(i).style.exposure.clone().unwrap_or_default();
    let flag = move |name, field: fn(&mut document::Exposure) -> &mut bool| {
        toggle(
            name,
            move || *field(&mut spec()),
            move || {
                ed.edit(i, |l| {
                    let value = field(l.style.exposure.get_or_insert_with(Default::default));
                    *value = !*value;
                })
            },
        )
    };
    view()
        .child(
            button()
                .h(px(28.))
                .items_start()
                .test_id("Expose properties")
                .tooltip(tip("Expose properties"))
                .on_press(move || open.update(|x| *x = !*x))
                .child(bold("Expose properties")),
        )
        .child(when(
            move || open.get(),
            move || {
                view()
                    .child(
                        field().child(
                            input()
                                .flex_1()
                                .text_size(px(12.))
                                .text_color(rgb(tone(INK)))
                                .test_id("Property name")
                                .default_value(spec().name)
                                .placeholder(tr("Property name"))
                                .on_submit(move |s: &str| {
                                    ed.edit(i, |l| {
                                        l.style.exposure.get_or_insert_with(Default::default).name =
                                            s.trim().chars().take(100).collect()
                                    })
                                }),
                        ),
                    )
                    .when(ed.get(i).kind == 1 && !ed.get(i).instance, |v| {
                        v.child(flag("Content slot", |e| &mut e.slot)).child(when(
                            move || spec().slot,
                            move || {
                                let limit = spec().slot_limit;
                                row().gap(px(6.)).child(label("Slot limit")).child(
                                    field().flex_1().child(
                                        input()
                                            .flex_1()
                                            .text_size(px(11.))
                                            .text_color(rgb(tone(INK)))
                                            .select_text_on_focus(true)
                                            .test_id("Slot limit")
                                            .default_value(if limit == 0 {
                                                String::new()
                                            } else {
                                                limit.to_string()
                                            })
                                            .placeholder(tr("Unlimited"))
                                            .on_submit(move |raw: &str| {
                                                let n = if raw.trim().is_empty() {
                                                    Some(0)
                                                } else {
                                                    raw.trim().parse::<u16>().ok()
                                                };
                                                if let Some(n) = n.filter(|&n| n <= 10000) {
                                                    ed.edit(i, |l| {
                                                        l.style
                                                            .exposure
                                                            .get_or_insert_with(Default::default)
                                                            .slot_limit = n
                                                    })
                                                } else {
                                                    ed.notify("Invalid slot limit")
                                                }
                                            }),
                                    ),
                                )
                            },
                        ))
                    })
                    .child(flag("Visibility", |e| &mut e.visible))
                    .when(is_text, |v| v.child(flag("Text", |e| &mut e.text)))
                    .child(flag("Fill", |e| &mut e.fill))
                    .child(
                        button()
                            .h(px(26.))
                            .on_press(move || {
                                ed.edit(i, |l| l.style.exposure = None);
                                open.set(false)
                            })
                            .child(label("Reset exposure")),
                    )
            },
        ))
}
pub(super) fn typography(ed: Editor, i: usize) -> View {
    let control = |name, field: View| {
        view()
            .flex_1()
            .gap(px(5.))
            .child(label(name).text_size(px(10.)).text_color(rgb(tone(MUTED))))
            .child(field)
    };
    block().child(title("Typography")).child(
        view()
            .gap(px(10.))
            .child(dropdown(ed, i, "Font family", Layer::family))
            .child(font_panel::advanced(ed, i))
            .child(
                row()
                    .gap(px(8.))
                    .child(label("Font weight").text_color(rgb(tone(MUTED))))
                    .child(number(
                        ed,
                        i,
                        "Font weight",
                        glyph!("weight"),
                        Layer::weight,
                        Layer::set_weight,
                    ))
                    .child(
                        button()
                            .test_id("Bold")
                            .tooltip(tip("Bold"))
                            .w(px(24.))
                            .h(px(24.))
                            .bg(move || {
                                rgb(tone(if ed.selected_text_bold() {
                                    SELECT
                                } else {
                                    GRAY
                                }))
                            })
                            .on_press(move || ed.toggle_text_bold())
                            .child(label("B").font_weight(FontWeight::BOLD).text_color(
                                move || rgb(tone(if ed.selected_text_bold() { BLUE } else { INK })),
                            )),
                    ),
            )
            .child(
                row()
                    .gap(px(8.))
                    .child(control(
                        "Font size",
                        number(
                            ed,
                            i,
                            "Font size",
                            glyph!("letter-t"),
                            |l| l.font_size,
                            |l, n| l.font_size = n.clamp(1, 512),
                        ),
                    ))
                    .child(control(
                        "Line height",
                        number(
                            ed,
                            i,
                            "Line height",
                            glyph!("spacing-y"),
                            Layer::leading,
                            |l, n| l.style.line_height = n.clamp(0, 10000),
                        ),
                    )),
            )
            .child(
                row()
                    .gap(px(8.))
                    .child(control(
                        "Letter spacing",
                        number(
                            ed,
                            i,
                            "Letter spacing",
                            glyph!("spacing-x"),
                            |l| l.style.tracking,
                            |l, n| l.style.tracking = n.clamp(-100, 500),
                        ),
                    ))
                    .child(control(
                        "Paragraph gap",
                        number(
                            ed,
                            i,
                            "Paragraph spacing",
                            glyph!("paragraph"),
                            |l| l.style.paragraph,
                            |l, n| l.style.paragraph = n.clamp(0, 10000),
                        ),
                    )),
            ),
    )
}

pub(super) fn mixed<T: PartialEq>(ed: Editor, i: usize, read: impl Fn(&Layer) -> T) -> bool {
    ed.layers.with(|ls| {
        let current = read(&ls[i]);
        ed.others.with(|ids| {
            ids.iter()
                .filter_map(|&j| ls.get(j))
                .any(|l| l.kind == 4 && read(l) != current)
        })
    })
}

pub(super) fn edit_metric(ed: Editor, metric: document::TextMetric, value: f32) {
    ed.edit_matching(
        |l| l.kind == 4 && l.text_px_would_change(metric, value),
        |l| l.set_text_px(metric, value),
    );
}

pub(super) fn edit_weight(ed: Editor, value: i32) {
    let value = value.clamp(1, 1000);
    ed.edit_matching(
        |l| l.kind == 4 && l.weight() != value,
        |l| l.set_weight(value),
    );
}

pub(crate) fn font_menu(ed: Editor) -> View {
    const SIZES: [&str; 15] = [
        "8", "9", "10", "11", "12", "14", "16", "18", "20", "24", "32", "36", "48", "64", "96",
    ];
    let weight = ed.popup.get() == "Weight presets";
    let entries: &'static [&str] = if weight { &WEIGHTS } else { &SIZES };
    let value = move |n: usize| {
        if weight {
            (n as i32 + 1) * 100
        } else {
            SIZES[n].parse().unwrap()
        }
    };
    let ids: Vec<_> = ed
        .ids()
        .into_iter()
        .filter(|&i| ed.get(i).kind == 4)
        .collect();
    let selected = (0..entries.len()).find(|&n| {
        !ids.is_empty()
            && ids.iter().all(|&i| {
                let l = ed.get(i);
                if weight {
                    value(n) == l.weight()
                } else {
                    value(n) as f32 == l.font_px()
                }
            })
    });
    menu::choices(ed, entries, selected, move |n| {
        if weight {
            edit_weight(ed, value(n))
        } else {
            edit_metric(ed, document::TextMetric::Size, value(n) as f32)
        }
    })
}

const WEIGHTS: [&str; 9] = [
    "Thin",
    "Extra Light",
    "Light",
    "Regular",
    "Medium",
    "Semi Bold",
    "Bold",
    "Extra Bold",
    "Black",
];

pub(super) fn hint(id: &'static str) -> View {
    tip(id)
}

#[derive(Clone, Copy)]
pub(super) enum TextLayout {
    Align(usize),
    Decoration,
    MaxLines,
}

impl TextLayout {
    fn read(self, l: &Layer) -> usize {
        match self {
            Self::Align(axis) => l.style.text_align[axis],
            Self::Decoration => l.style.decoration,
            Self::MaxLines => l.style.max_lines,
        }
    }

    pub(super) fn common(self, ed: Editor, i: usize) -> Option<usize> {
        (!mixed(ed, i, |l| self.read(l))).then(|| self.read(&ed.get(i)))
    }

    pub(super) fn apply(self, ed: Editor, value: usize) {
        ed.edit_matching(
            |l| l.kind == 4 && self.read(l) != value,
            |l| match self {
                Self::Align(axis) => l.style.text_align[axis] = value,
                Self::Decoration => l.style.decoration = value,
                Self::MaxLines => l.style.max_lines = value,
            },
        );
    }
}

fn alignment(ed: Editor, i: usize, axis: usize) -> View {
    let property = TextLayout::Align(axis);
    let selected = computed(move || property.common(ed, i));
    let symbols = [
        [
            glyph!("text-align-left"),
            glyph!("text-align-center"),
            glyph!("text-align-right"),
        ],
        [
            glyph!("text-align-top"),
            glyph!("text-align-middle"),
            glyph!("text-align-bottom"),
        ],
    ];
    row()
        .w(move || px(ed.column()))
        .h(px(24.))
        .rounded(px(5.))
        .bg(rgb(tone(GRAY)))
        .children(symbols[axis].into_iter().enumerate().map(move |(n, svg)| {
            let id = [["Left", "Center", "Right"], ["Top", "Middle", "Bottom"]][axis][n];
            let active = move || selected.get() == Some(n);
            button()
                .flex_1()
                .h(px(24.))
                .rounded(px(5.))
                .test_id(&format!("Text align {id}"))
                .tooltip(hint(id))
                .style_when(active, |v| {
                    v.bg(rgb(tone(PAPER)))
                        .border_1()
                        .border_color(rgb(tone(LINE)))
                })
                .on_press(move || property.apply(ed, n))
                .child(dynamic(move || {
                    icon(svg, 16., if active() { INK } else { MUTED })
                }))
        }))
}

pub(super) fn draw_typography(ed: Editor, i: usize) -> View {
    let more = signal(false);
    let pair = || row().gap(px(8.));
    let col = move || view().w(move || px(ed.column())).gap(px(5.));
    block().child(title("Typography")).child(
        view()
            .gap(px(8.))
            .child(dropdown(ed, i, "Font family", Layer::family))
            .child(font_panel::advanced(ed, i))
            .child(
                pair()
                    .child(
                        outline()
                            .w(move || px(ed.column()))
                            .h(px(24.))
                            .px(px(7.))
                            .test_id("Weight presets")
                            .tooltip(tip("Weight presets"))
                            .on_press(move |e: &PressEvent| paint::open(ed, e, "Weight presets"))
                            .child(
                                text(move || {
                                    if mixed(ed, i, Layer::weight) {
                                        return tr("Mixed").to_owned();
                                    }
                                    let w = ed.get(i).weight();
                                    if w % 100 != 0 || !(100..=900).contains(&w) {
                                        return w.to_string();
                                    }
                                    if w == 300 {
                                        return tr("Light weight").into();
                                    }
                                    tr(WEIGHTS[(w / 100 - 1) as usize]).to_owned()
                                })
                                .number_of_lines(1)
                                .flex_1()
                                .text_size(px(11.))
                                .text_color(rgb(tone(INK))),
                            )
                            .child(down()),
                    )
                    .child(col().child(number(
                        ed,
                        i,
                        "Font size",
                        glyph!("letter-t"),
                        |l| l.font_size,
                        |l, n| l.font_size = n.clamp(1, 512),
                    ))),
            )
            .child(
                pair()
                    .child(col().child(caption("Line height")).child(number(
                        ed,
                        i,
                        "Line height",
                        glyph!("spacing-y"),
                        Layer::leading,
                        |l, n| l.style.line_height = n.clamp(0, 10000),
                    )))
                    .child(col().child(caption("Letter spacing")).child(number(
                        ed,
                        i,
                        "Letter spacing",
                        glyph!("spacing-x"),
                        |l| l.style.tracking,
                        |l, n| l.style.tracking = n.clamp(-100, 500),
                    ))),
            )
            .child(caption("Alignment"))
            .child(
                pair()
                    .child(alignment(ed, i, 0))
                    .child(alignment(ed, i, 1))
                    .child(
                        action("Text settings", glyph!("adjustments"), move || {
                            more.update(|v| *v = !*v)
                        })
                        .tooltip(hint("Text layout"))
                        .bg(move || rgb(tone(if more.get() { SELECT } else { PAPER }))),
                    ),
            )
            .child(when(
                move || more.get(),
                move || {
                    pair()
                        .child(col().child(caption("Font weight")).child(number(
                            ed,
                            i,
                            "Font weight",
                            glyph!("weight"),
                            Layer::weight,
                            Layer::set_weight,
                        )))
                        .child(col().child(caption("Paragraph gap")).child(number(
                            ed,
                            i,
                            "Paragraph spacing",
                            glyph!("paragraph"),
                            |l| l.style.paragraph,
                            |l, n| l.style.paragraph = n.clamp(0, 10000),
                        )))
                },
            )),
    )
}
