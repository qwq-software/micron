use super::*;
use micron_document::checks::usage::{Attribute, Entry, inventory};
use std::rc::Rc;

fn attribute(a: Attribute) -> (&'static str, usize) {
    use Attribute::*;
    match a {
        Fill => ("Fill", 1),
        StrokeColor => ("Stroke color", 1),
        Attribute::FontWeight => ("Font weight", 2),
        FontSize => ("Font size", 2),
        LineHeight => ("Line height", 2),
        Gap => ("Gap", 3),
        Padding => ("Padding", 3),
        Radius => ("Corner radius", 3),
        StrokeWidth => ("Stroke weight", 3),
    }
}

fn toggle(key: &'static str, on: Signal<bool>) -> View {
    button()
        .h(px(26.))
        .px(px(6.))
        .rounded(px(5.))
        .test_id(key)
        .bg(move || rgb(tone(if on.get() { SELECT } else { GRAY })))
        .on_press(move || on.update(|v| *v = !*v))
        .child(label(key))
}

fn detail(
    ed: Editor,
    scoped: ui::element::Memo<bool>,
    draft: matching::Draft,
    entries: Rc<Vec<Entry>>,
    i: usize,
) -> View {
    let style = entries[i].style;
    let similar = entries[i].similar;
    let ids = &entries[i].usage.targets;
    let n = ids.len();
    let target = signal(0usize);
    let locate = entries.clone();
    let select = entries.clone();
    view()
        .gap(px(6.))
        .pb(px(10.))
        .when(similar.is_some(), |v| {
            let c = similar.unwrap_or_default();
            v.child(
                row()
                    .gap(px(6.))
                    .child(label("Similar colors"))
                    .child(spacer())
                    .child(
                        view()
                            .w(px(14.))
                            .h(px(14.))
                            .rounded(px(3.))
                            .bg(rgb(c))
                            .border_1()
                            .border_color(rgb(tone(LINE))),
                    )
                    .child(
                        text(format!("#{c:06X}"))
                            .text_size(px(11.))
                            .text_color(rgb(tone(INK))),
                    ),
            )
        })
        .child(
            row()
                .child(label("Layers"))
                .child(spacer())
                .child(matching::pager(target, n)),
        )
        .child(
            outline()
                .h(px(28.))
                .px(px(6.))
                .tooltip(tip("Locate layer"))
                .on_press(move || {
                    let id = locate[i].usage.targets[target.get()];
                    ed.reveal_layer(id);
                    ed.center_layer(id);
                })
                .child(
                    view().flex_1().child(
                        text(move || {
                            ed.layers.with(|ls| {
                                ls.get(entries[i].usage.targets[target.get()])
                                    .map(|l| l.name.clone())
                                    .unwrap_or_default()
                            })
                        })
                        .number_of_lines(1)
                        .text_size(px(11.))
                        .text_color(rgb(tone(INK))),
                    ),
                )
                .child(icon(glyph!("chevron-right"), 14., MUTED)),
        )
        .child(when(
            move || {
                style.attribute.field().is_some()
                    && review::writable(ed)
                    && ed.vars.with(|v| !v.is_empty())
            },
            move || {
                outline()
                    .h(px(28.))
                    .justify_center()
                    .test_id("Match this style")
                    .on_press(move || matching::start(ed, scoped.get(), draft, Some(style)))
                    .child(label("Match variables"))
            },
        ))
        .child(when(
            move || review::writable(ed),
            move || {
                let select = select.clone();
                outline()
                    .h(px(28.))
                    .justify_center()
                    .on_press(move || {
                        if review::writable(ed) {
                            let ids = &select[i].usage.targets;
                            ed.select(ids.clone());
                            ed.center_layer(ids[0]);
                        }
                    })
                    .child(label("Select matching layers"))
            },
        ))
}

fn item(
    ed: Editor,
    scoped: ui::element::Memo<bool>,
    draft: matching::Draft,
    entries: Rc<Vec<Entry>>,
    i: usize,
    expanded: Signal<Option<usize>>,
) -> View {
    let e = &entries[i];
    let s = e.style;
    let title = attribute(s.attribute).0;
    let value = match s.alpha {
        Some(100) => format!("#{:06X}", s.value),
        Some(a) => format!("#{:06X} · {a}%", s.value),
        None if s.attribute == Attribute::StrokeWidth => format!("{} px", s.value as f64 / 1000.),
        None if s.attribute == Attribute::FontWeight => s.value.to_string(),
        None => format!("{} px", s.value),
    };
    let value = if let Some(c) = e.similar {
        format!("{value} ≈ #{c:06X}")
    } else {
        value
    };
    let n = e.usage.targets.len();
    let bound = e.usage.bound;
    view()
        .child(divider())
        .child(
            button()
                .flex_row()
                .gap(px(7.))
                .h(px(46.))
                .px(px(4.))
                .rounded(px(5.))
                .test_id(&format!("Usage {:?} {value}", s.attribute))
                .hover(|s| s.bg(rgb(tone(GRAY))))
                .on_press(move || expanded.update(|v| *v = (*v != Some(i)).then_some(i)))
                .when(s.alpha.is_some(), |v| {
                    v.child(
                        view()
                            .w(px(16.))
                            .h(px(16.))
                            .rounded(px(4.))
                            .border_1()
                            .border_color(rgb(tone(LINE)))
                            .bg(rgb(s.value)),
                    )
                })
                .child(
                    view().flex_1().gap(px(2.)).child(bold(title)).child(
                        text(value)
                            .number_of_lines(1)
                            .text_size(px(11.))
                            .text_color(rgb(tone(MUTED))),
                    ),
                )
                .when(bound > 0, |v| {
                    v.child(
                        view().tooltip(tip("Bound layers")).child(
                            text(format!("{bound} / {n}"))
                                .text_size(px(10.))
                                .text_color(rgb(tone(MUTED))),
                        ),
                    )
                })
                .child(
                    text(format!("×{n}"))
                        .text_size(px(11.))
                        .text_color(rgb(tone(INK))),
                )
                .child(
                    icon(glyph!("chevron-right"), 12., MUTED)
                        .rotate(move || deg(if expanded.get() == Some(i) { 90. } else { 0. })),
                ),
        )
        .child(when(
            move || expanded.get() == Some(i),
            move || detail(ed, scoped, draft, entries.clone(), i),
        ))
}

pub(super) fn panel(ed: Editor, scoped: ui::element::Memo<bool>, open: Signal<bool>) -> View {
    let filter = signal(0usize);
    let unbound = signal(false);
    let rare = signal(false);
    let similar = signal(false);
    let entries = computed(move || {
        let mask = if scoped.get() {
            Some(ed.branch_mask(ed.ids()))
        } else {
            None
        };
        Rc::new(ed.stacking.with(|order| {
            ed.layers
                .with(|ls| inventory(ls, order, mask.as_deref(), unbound.get()))
        }))
    });
    let indices = computed(move || {
        let category = filter.get();
        let near = category == 1 && similar.get();
        let mut list = entries.with(|v| {
            v.iter()
                .enumerate()
                .filter_map(|(i, e)| {
                    ((category == 0 || attribute(e.style.attribute).1 == category)
                        && (!near || e.similar.is_some()))
                    .then_some(i)
                })
                .collect::<Vec<_>>()
        });
        if rare.get() {
            list.reverse()
        }
        Rc::new(list)
    });
    let draft: matching::Draft = signal(None);
    view().child(dynamic(move || {
        if draft.with(Option::is_some) {
            return matching::panel(ed, scoped, draft);
        }
        view()
            .px(px(12.))
            .gap(px(8.))
            .py(px(10.))
            .child(
                row().child(bold("Style usage")).child(spacer()).child(
                    button()
                        .h(px(24.))
                        .px(px(5.))
                        .on_press(move || open.set(false))
                        .child(label("Back")),
                ),
            )
            .child(
                row()
                    .child(label(if scoped.get() {
                        "Selection"
                    } else {
                        "Current page"
                    }))
                    .child(spacer())
                    .child(
                        button()
                            .h(px(24.))
                            .px(px(5.))
                            .test_id("Copy style usage")
                            .tooltip(tip("Copy JSON"))
                            .on_press(move || {
                                let data = indices.with(|list| {
                                    entries.with(|v| {
                                        list.iter().map(|&i| v[i].summary()).collect::<Vec<_>>()
                                    })
                                });
                                if let Ok(body) = serde_json::to_string_pretty(&data) {
                                    menu::copy_text(ed, body, "Copied")
                                }
                            })
                            .child(icon(glyph!("copy"), 14., INK)),
                    ),
            )
            .child(
                row().gap(px(2.)).children(
                    ["All", "Colors", "Typography", "Layout"]
                        .into_iter()
                        .enumerate()
                        .map(move |(i, key)| {
                            button()
                                .flex_1()
                                .h(px(25.))
                                .rounded(px(5.))
                                .tooltip(tip(key))
                                .bg(move || {
                                    rgb(tone(if filter.get() == i { SELECT } else { PAPER }))
                                })
                                .on_press(move || filter.set(i))
                                .child(label(key).number_of_lines(1))
                        }),
                ),
            )
            .child(
                row()
                    .gap(px(4.))
                    .child(toggle("Unbound only", unbound))
                    .child(toggle("Rare first", rare)),
            )
            .child(when(
                move || filter.get() == 1,
                move || toggle("Similar colors", similar),
            ))
            .child(dynamic(move || {
                let rows = entries.get();
                let list = indices.get();
                if list.is_empty() {
                    return view().child(label("No results"));
                }
                let page = signal(0usize);
                let pages = list.len().div_ceil(8);
                view()
                    .child(
                        row()
                            .h(px(28.))
                            .child(label("Styles"))
                            .child(
                                text(format!(" · {}", list.len()))
                                    .text_size(px(11.))
                                    .text_color(rgb(tone(MUTED))),
                            )
                            .child(spacer())
                            .when(pages > 1, |v| v.child(matching::pager(page, pages))),
                    )
                    .child(dynamic(move || {
                        let expanded = signal(None);
                        view().children(
                            list.iter()
                                .skip(page.get() * 8)
                                .take(8)
                                .map(|&i| item(ed, scoped, draft, rows.clone(), i, expanded)),
                        )
                    }))
            }))
    }))
}
