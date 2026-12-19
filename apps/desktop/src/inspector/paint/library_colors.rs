use super::*;
use crate::components::variables;

#[derive(Clone, PartialEq)]
struct Swatch {
    alpha: Option<i32>,
    id: Option<u64>,
    name: String,
    color: u32,
}

fn sources(ed: Editor) -> Vec<(String, Vec<(String, Swatch)>)> {
    let mut local = vec![];
    for v in ed.vars.get() {
        if let Some(color) = v.swatch() {
            local.push((
                format!("{} / {}", v.collection, v.group),
                Swatch {
                    alpha: None,
                    id: Some(v.id),
                    name: v.name,
                    color,
                },
            ));
        }
    }
    let mut result = vec![(tr("This file").to_owned(), local)];
    let catalog = ed.catalog.data.get();
    for kit in &catalog.kits {
        if !ed.catalog.enabled(&kit.name) {
            continue;
        }
        let mut entries = vec![];
        for item in &kit.items {
            entries.push((
                item.category.clone(),
                Swatch {
                    alpha: None,
                    id: None,
                    name: item.name.clone(),
                    color: item.fill,
                },
            ));
            if !item.label.is_empty() {
                entries.push((
                    item.category.clone(),
                    Swatch {
                        alpha: None,
                        id: None,
                        name: format!("{} / {}", item.name, tr("Text")),
                        color: item.ink,
                    },
                ));
            }
        }
        result.push((kit.name.clone(), entries));
    }
    // Bundled colors are picker resources. They never create document
    // variables or take precedence over a connected kit of the same name.
    for (name, data) in BUNDLED {
        if !catalog.kits.iter().any(|k| k.name == name) {
            result.push((name.to_owned(), parse(data)));
        }
    }
    result
}

const BUNDLED: [(&str, &str); 3] = [
    ("iOS and iPadOS 27", include_str!("palettes/ios.tsv")),
    (
        "Material 3 Design Kit",
        include_str!("palettes/material.tsv"),
    ),
    ("Simple Design System", include_str!("palettes/simple.tsv")),
];
fn parse(data: &str) -> Vec<(String, Swatch)> {
    data.lines()
        .map(|line| {
            let (group, rest) = line.split_once('\t').unwrap();
            let (name, hex) = rest.split_once('\t').unwrap();
            let color = u32::from_str_radix(&hex[..6], 16).unwrap();
            let alpha = if hex.len() == 8 {
                (i32::from_str_radix(&hex[6..], 16).unwrap() * 100 + 127) / 255
            } else {
                100
            };
            (
                group.into(),
                Swatch {
                    id: None,
                    name: name.into(),
                    color,
                    alpha: Some(alpha),
                },
            )
        })
        .collect()
}

type Palette = (String, Vec<(u32, Option<i32>)>);
pub(super) fn palettes(ed: Editor) -> Vec<Palette> {
    sources(ed)
        .into_iter()
        .skip(1)
        .filter_map(|(title, items)| {
            let mut seen = std::collections::HashSet::new();
            let colors: Vec<_> = items
                .into_iter()
                .map(|(_, s)| (s.color, s.alpha))
                .filter(|c| seen.insert(*c))
                .collect();
            (!colors.is_empty()).then_some((title, colors))
        })
        .collect()
}
enum LibraryRow {
    Title(String, bool),
    Group(String),
    Colors(Vec<Swatch>),
}

#[test]
fn bundled_swatches_have_names_and_valid_alpha() {
    for (_, data) in BUNDLED {
        let entries = parse(data);
        assert!(entries.len() > 60);
        for (group, s) in entries {
            assert!(!group.is_empty() && !s.name.is_empty());
            assert!(matches!(s.alpha, Some(0..=100)));
        }
    }
}

pub(super) fn panel(
    ed: Editor,
    mode: &'static str,
    apply: impl Fn(u32, Option<i32>) + Copy + 'static,
    value: Signal<(f32, f32, f32)>,
    creating: Signal<bool>,
) -> View {
    let libraries = computed(move || sources(ed));
    let query = signal(String::new());
    let grid = signal(false);
    let choosing = signal(false);
    let source = signal(None::<String>);
    let name = signal(String::new());
    let invalid = signal(false);
    let save = move || {
        if !variables::save_swatch(ed, &name.get(), hex(value.get())) {
            invalid.set(true);
            return;
        }
        invalid.set(false);
        creating.set(false);
        name.set(String::new());
        source.set(Some(tr("This file").into()));
        query.set(String::new());
        choosing.set(false);
    };
    let choose = move |id: Option<u64>, c: u32, alpha: Option<i32>| {
        if let Some(id) = id
            && mode == "Fill paint"
            && !ed.motion.recording()
        {
            variables::apply_suggestion(ed, id, "Fill");
        } else {
            apply(c, alpha);
            ed.popup.set("");
        }
    };
    view()
        .flex_1()
        .child(
            row()
                .h(px(40.))
                .px(px(16.))
                .gap(px(8.))
                .child(icon(glyph!("search"), 16., INK))
                .child(
                    input()
                        .flex_1()
                        .auto_focus(!creating.get_untracked())
                        .test_id("Color search")
                        .text_size(px(11.))
                        .text_color(rgb(tone(INK)))
                        .placeholder(tr("Search"))
                        .value(move || query.get())
                        .on_change(move |s: &str| {
                            query.set(s.into());
                            choosing.set(false)
                        }),
                ),
        )
        .child(divider())
        .child(
            row()
                .h(px(40.))
                .px(px(8.))
                .child(
                    outline()
                        .h(px(24.))
                        .px(px(8.))
                        .gap(px(8.))
                        .test_id("Color source")
                        .hover(|v| v.bg(rgb(tone(GRAY))))
                        .on_press(move || choosing.update(|v| *v = !*v))
                        .child(
                            text(move || {
                                source.get().unwrap_or_else(|| tr("All libraries").into())
                            })
                            .max_w(px(146.))
                            .number_of_lines(1)
                            .text_size(px(11.))
                            .text_color(rgb(tone(INK))),
                        )
                        .child(down()),
                )
                .child(spacer())
                .child(
                    button()
                        .w(px(28.))
                        .h(px(24.))
                        .test_id("Color view")
                        .on_press(move || grid.update(|v| *v = !*v))
                        .child(dynamic(move || {
                            icon(
                                if grid.get() {
                                    glyph!("list")
                                } else {
                                    glyph!("layout-grid")
                                },
                                16.,
                                INK,
                            )
                        })),
                ),
        )
        .child(divider())
        .child(when(
            move || creating.get(),
            move || {
                view()
                    .child(
                        row()
                            .px(px(12.))
                            .h(px(36.))
                            .gap(px(6.))
                            .child(
                                view()
                                    .w(px(16.))
                                    .h(px(16.))
                                    .rounded(px(3.))
                                    .bg(move || rgb(hex(value.get()))),
                            )
                            .child(
                                input()
                                    .test_id("Library color name")
                                    .flex_1()
                                    .placeholder(tr("Variable name"))
                                    .text_size(px(11.))
                                    .text_color(rgb(tone(INK)))
                                    .value(move || name.get())
                                    .on_change(move |s: &str| {
                                        invalid.set(false);
                                        name.set(s.into())
                                    })
                                    .on_submit(move |_: &str| save()),
                            )
                            .child(
                                button()
                                    .test_id("Save library color")
                                    .w(px(24.))
                                    .h(px(24.))
                                    .on_press(save)
                                    .child(icon(glyph!("check"), 16., BLUE)),
                            ),
                    )
                    .child(when(
                        move || invalid.get(),
                        || view().px(px(12.)).child(label("Enter a unique name")),
                    ))
                    .child(divider())
            },
        ))
        .child(dynamic(move || {
            let all = libraries.get();
            let mut list = view().py(px(8.));
            let selected = source.get();
            if choosing.get() {
                list = list.px(px(8.));
                for key in std::iter::once(None).chain(all.into_iter().map(|(s, _)| Some(s))) {
                    let title = key.as_deref().unwrap_or(tr("All libraries")).to_owned();
                    list = list.child(
                        button()
                            .flex_row()
                            .h(px(28.))
                            .px(px(8.))
                            .test_id(&format!("Color source {title}"))
                            .when(selected == key, |v| v.bg(rgb(tone(SELECT))))
                            .on_press(move || {
                                source.set(key.clone());
                                choosing.set(false)
                            })
                            .child(
                                text(title)
                                    .number_of_lines(1)
                                    .text_size(px(11.))
                                    .text_color(rgb(tone(INK))),
                            )
                            .child(spacer()),
                    );
                }
                return view().flex_1().child(scroll().flex_1().child(list));
            }
            let q = query.get().trim().to_lowercase();
            let compact = grid.get();
            let mut rows = vec![];
            for (title, entries) in all {
                if selected.as_ref().is_some_and(|s| s != &title) {
                    continue;
                }
                let scheme = title == "iOS and iPadOS 27";
                let collection = if scheme { "Color Scheme" } else { "" };
                let mut groups = std::collections::BTreeMap::<String, Vec<Swatch>>::new();
                for (group, s) in entries {
                    if q.is_empty()
                        || format!("{title} {collection} {group} {} #{:06X}", s.name, s.color)
                            .to_lowercase()
                            .contains(&q)
                    {
                        groups.entry(group).or_default().push(s);
                    }
                }
                if groups.is_empty() {
                    continue;
                }
                rows.push(LibraryRow::Title(title, scheme));
                for (group, items) in groups {
                    if !group.is_empty() {
                        rows.push(LibraryRow::Group(group))
                    }
                    for chunk in items.chunks(if compact { 7 } else { 1 }) {
                        rows.push(LibraryRow::Colors(chunk.to_vec()));
                    }
                }
            }
            if rows.is_empty() {
                return center()
                    .h(px(48.))
                    .child(label("No colors found").text_color(rgb(tone(MUTED))));
            }
            // Only mount visible swatches and keep search independent of scrolling.
            view().flex_1().child(
                ui::element::list(rows.len(), move |at| match &rows[at.index()] {
                    LibraryRow::Title(title, scheme) => row()
                        .px(px(16.))
                        .h(px(32.))
                        .gap(px(3.))
                        .child(
                            text(title.clone())
                                .number_of_lines(1)
                                .text_size(px(11.))
                                .text_color(rgb(tone(MUTED))),
                        )
                        .when(*scheme, |v| {
                            v.child(label("/").text_color(rgb(tone(MUTED))))
                                .child(label("Color Scheme"))
                        }),
                    LibraryRow::Group(group) => row().px(px(16.)).h(px(32.)).child(
                        text(group.clone())
                            .number_of_lines(1)
                            .text_size(px(11.))
                            .text_color(rgb(tone(INK))),
                    ),
                    LibraryRow::Colors(chunk) => {
                        row()
                            .when(compact, |v| v.px(px(8.)))
                            .children(chunk.iter().map(|s| {
                                let c = s.color;
                                let id = s.id;
                                let alpha = s.alpha;
                                button()
                                    .flex_row()
                                    .h(px(32.))
                                    .gap(px(12.))
                                    .px(px(if compact { 8. } else { 20. }))
                                    .rounded(px(if compact { 5. } else { 0. }))
                                    .hover(|v| v.bg(rgb(tone(GRAY))))
                                    .test_id(&id.map_or_else(
                                        || format!("Kit color {}", s.name),
                                        |n| format!("Variable color {n}"),
                                    ))
                                    .on_press(move || choose(id, c, alpha))
                                    .child(
                                        view()
                                            .border_1()
                                            .w(px(16.))
                                            .h(px(16.))
                                            .rounded(px(3.))
                                            .bg(ink(c, alpha.unwrap_or(100)))
                                            .border_color(rgba(0x00000014)),
                                    )
                                    .when(!compact, |v| {
                                        v.flex_1().child(
                                            text(s.name.clone())
                                                .flex_1()
                                                .number_of_lines(1)
                                                .text_size(px(11.))
                                                .text_color(rgb(tone(INK))),
                                        )
                                    })
                                    .when(compact, |v| {
                                        v.tooltip(
                                            view()
                                                .bg(rgb(MENU_BG))
                                                .rounded(px(5.))
                                                .p(px(6.))
                                                .child(
                                                    text(s.name.clone())
                                                        .text_size(px(11.))
                                                        .text_color(rgb(PAPER)),
                                                ),
                                        )
                                    })
                            }))
                    }
                })
                .estimated_item_size(px(32.))
                .flex_1(),
            )
        }))
}
