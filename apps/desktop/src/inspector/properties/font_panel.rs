use super::*;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Default, Serialize, Deserialize, Clone, PartialEq)]
pub(crate) struct Library {
    recent: Vec<String>,
    favorites: BTreeSet<String>,
}
impl Library {
    pub fn load() -> Self {
        settings::directory()
            .and_then(|p| std::fs::read(p.join("fonts.json")).ok())
            .and_then(|s| serde_json::from_slice(&s).ok())
            .unwrap_or_default()
    }
    fn save(&self) {
        if let Some(dir) = settings::directory()
            && let Ok(bytes) = serde_json::to_vec(self)
        {
            let _ = std::fs::create_dir_all(&dir)
                .and_then(|_| project::write_atomic(&dir.join("fonts.json"), &bytes));
        }
    }
    fn remember(&mut self, name: &str) {
        self.recent.retain(|s| s != name);
        self.recent.insert(0, name.into());
        self.recent.truncate(8);
        self.save();
    }
}

fn search(query: Signal<String>) -> View {
    search_row(field(), query)
}
fn search_row(container: View, query: Signal<String>) -> View {
    container.child(icon(glyph!("search"), 14., MUTED)).child(
        input()
            .test_id("Search fonts")
            .flex_1()
            .h(px(22.))
            .text_size(px(11.))
            .text_color(rgb(tone(INK)))
            .placeholder(tr("Search fonts"))
            .on_change(move |s: &str| query.set(s.into())),
    )
}

fn font_sample(name: &str, available: bool) -> View {
    center().w(px(20.)).h(px(20.)).flex_shrink_0().child(
        text(if available { "Aa" } else { "?" })
            .font_family(if available {
                name.to_owned()
            } else {
                "Inter".to_owned()
            })
            .text_size(px(12.))
            .text_color(rgb(if available { tone(MUTED) } else { 0xd56325 })),
    )
}

fn browser(ed: Editor, pick: impl Fn(&str) + Copy + 'static) -> View {
    let query = signal(String::new());
    let filter = signal(0);

    let mut tabs = segmented();
    for (k, label_id) in ["All", "Favorites", "Recent"].into_iter().enumerate() {
        tabs =
            tabs.child(
                segment(move || filter.get() == k)
                    .test_id(&format!("fonts-{k}"))
                    .on_press(move || filter.set(k))
                    .child(label(label_id).number_of_lines(1).text_color(move || {
                        rgb(tone(if filter.get() == k { INK } else { MUTED }))
                    })),
            )
    }
    view().gap(px(6.)).child(search(query)).child(tabs).child(
        scroll()
            .h(px(theme::CONTROL * 8.))
            .child(font_rows(ed, query, filter, None, pick)),
    )
}

fn font_rows(
    ed: Editor,
    query: Signal<String>,
    filter: Signal<usize>,
    dest: Option<Signal<String>>,
    pick: impl Fn(&str) + Copy + 'static,
) -> AnyElement {
    let more = signal(32usize);
    dynamic(move || {
        let q = query.get().trim().to_lowercase();
        let lib = ed.font_library.get();
        let names: Vec<&str> = match filter.get() {
            1 => lib.favorites.iter().map(String::as_str).collect(),
            2 => lib.recent.iter().map(String::as_str).collect(),
            _ => layout::FONTS
                .into_iter()
                .chain(
                    fonts::families()
                        .iter()
                        .map(String::as_str)
                        .filter(|n| !layout::FONTS.contains(n)),
                )
                .collect(),
        };
        let mut list = view();
        let mut count = 0;
        for name in names.into_iter().filter(|n| n.to_lowercase().contains(&q)) {
            if count == more.get() {
                list = list.child(list_more(false, None, move || more.update(|v| *v += 32)));
                break;
            }
            let id = layout::FONTS
                .iter()
                .position(|&f| f == name)
                .map(|n| format!("Font family-{n}"))
                .unwrap_or_else(|| format!("font-{name}"));
            let favorite = lib.favorites.contains(name);
            let key = name.to_owned();
            let select = key.clone();
            let active = dest.is_some_and(|d| d.with(|n| n == name));
            let available = fonts::installed(name);
            list = list.child(
                feedback(row())
                    .h(px(if dest.is_some() { 32. } else { theme::CONTROL }))
                    .when(active, |v| v.bg(rgb(tone(SELECT))))
                    .flex_shrink_0()
                    .rounded(px(theme::RADIUS))
                    .hover(move |v| v.bg(rgb(tone(if active { SELECT } else { theme::HOVER }))))
                    .child(
                        row()
                            .test_id(&id)
                            .flex_1()
                            .h_full()
                            .pl(px(6.))
                            .gap(px(6.))
                            .active(|v| v.bg(rgb(tone(theme::FIELD_HOVER))))
                            .child(font_sample(name, available))
                            .on_press(move || {
                                if available {
                                    pick(&select);
                                    ed.font_library.update(|lib| lib.remember(&select))
                                } else {
                                    ed.notify("Missing font")
                                }
                            })
                            .child(
                                text(name.to_owned())
                                    .flex_1()
                                    .number_of_lines(1)
                                    .text_size(px(11.))
                                    .text_color(rgb(tone(INK))),
                            ),
                    )
                    .child(
                        button()
                            .test_id(&format!("favorite-{name}"))
                            .w(px(theme::CONTROL))
                            .h(px(theme::CONTROL))
                            .tooltip(tip("Favorites"))
                            .on_press(move || {
                                ed.font_library.update(|lib| {
                                    if !lib.favorites.remove(&key) {
                                        lib.favorites.insert(key.clone());
                                    }
                                    lib.save()
                                })
                            })
                            .child(icon(
                                if favorite {
                                    glyph!("star-filled")
                                } else {
                                    glyph!("star")
                                },
                                14.,
                                if favorite { INK } else { MUTED },
                            )),
                    ),
            );
            count += 1;
        }
        if count == 0 {
            list = list.child(caption("No fonts found"))
        }
        list
    })
}

pub(crate) fn replacement(ed: Editor) -> View {
    let source = ed.replacement_source;
    let dest = signal(String::new());
    let can_replace =
        move || dest.with(|name| !name.is_empty() && source.with(|from| from != name));
    let query = signal(String::new());
    let filter = signal(0usize);
    let height = move || 426_f32.min((window().height.0 - 16.).max(1.));
    let mut tabs = row().h(px(40.)).flex_shrink_0().px(px(8.)).gap(px(2.));
    for (i, name) in ["All", "Favorites", "Recent"].into_iter().enumerate() {
        tabs = tabs.child(
            button()
                .test_id(&format!("fonts-{i}"))
                .h(px(theme::CONTROL))
                .px(px(6.))
                .bg(move || rgb(tone(if filter.get() == i { GRAY } else { PAPER })))
                .on_press(move || filter.set(i))
                .child(dynamic(move || {
                    if filter.get() == i {
                        bold(name).number_of_lines(1)
                    } else {
                        label(name).number_of_lines(1).text_color(rgb(tone(MUTED)))
                    }
                })),
        );
    }
    paint::library_popover(ed, height)
        .test_id("Project font popover")
        .child(
            tabs.child(spacer()).child(
                button()
                    .w(px(24.))
                    .h(px(24.))
                    .flex_shrink_0()
                    .test_id("Close font replacement")
                    .tooltip(tip("Close"))
                    .on_press(move || ed.dismiss_popup())
                    .child(icon(glyph!("x"), 16., INK)),
            ),
        )
        .child(divider())
        .child(search_row(
            row().h(px(40.)).flex_shrink_0().px(px(16.)).gap(px(8.)),
            query,
        ))
        .child(divider())
        .child(
            row()
                .px(px(16.))
                .h(px(36.))
                .flex_shrink_0()
                .gap(px(8.))
                .child(
                    text(source.get_untracked())
                        .number_of_lines(1)
                        .flex_1()
                        .text_size(px(11.))
                        .text_color(rgb(tone(INK))),
                )
                .child(text("→").text_size(px(11.)).text_color(rgb(tone(MUTED))))
                .child(
                    text(move || {
                        dest.with(|d| {
                            if d.is_empty() {
                                tr("Replace with").to_owned()
                            } else {
                                d.clone()
                            }
                        })
                    })
                    .flex_1()
                    .number_of_lines(1)
                    .text_size(px(11.))
                    .text_color(rgb(tone(MUTED))),
                ),
        )
        .child(divider())
        .child(scroll().flex_1().child(view().p(px(8.)).child(font_rows(
            ed,
            query,
            filter,
            Some(dest),
            move |name| dest.set(name.to_owned()),
        ))))
        .child(divider())
        .child(
            view()
                .flex_shrink_0()
                .p(px(12.))
                .gap(px(6.))
                .child(caption("Locked layers are skipped"))
                .child(
                    primary_button()
                        .h(px(theme::CONTROL))
                        .test_id("Replace across pages")
                        .opacity(move || if can_replace() { 1. } else { theme::DISABLED })
                        .on_press(move || {
                            if !can_replace() {
                                return;
                            }
                            match replace(ed, &source.get(), &dest.get()) {
                                Ok(0) => ed.notify("No editable text"),
                                Ok(_) => ed.dismiss_popup(),
                                Err(msg) => ed.notify(msg),
                            }
                        })
                        .child(label("Replace across pages").text_color(rgb(0xffffff))),
                ),
        )
}

pub(crate) fn picker(ed: Editor) -> View {
    let (x, y) = ed.cursor.get();
    view()
        .absolute()
        .w(px(246.))
        .p(px(8.))
        .rounded(px(10.))
        .bg(rgb(tone(PAPER)))
        .shadow_md()
        .left(px((x - 36.).clamp(4., (window().width.0 - 252.).max(4.))))
        .top(px((y - 18.).clamp(4., (window().height.0 - 304.).max(4.))))
        .child(browser(ed, move |name| {
            ed.popup.set("");
            ed.mutate(|l| {
                if l.kind == 4 {
                    l.set_font_name(name)
                }
            })
        }))
}

// Each text layer contributes once per family regardless of overlapping spans.
fn inventory(ed: Editor) -> BTreeMap<String, usize> {
    let mut result = BTreeMap::new();
    ed.order.with(|order| {
        ed.layers.with(|ls| {
            for &i in order {
                let l = &ls[i];
                if l.kind != 4 {
                    continue;
                }
                let mut names = BTreeSet::from([l.font_name()]);
                names.extend(l.style.runs.iter().map(document::Run::font_name));
                for name in names {
                    *result.entry(name.to_owned()).or_default() += 1
                }
            }
        })
    });
    result
}

fn replace(ed: Editor, from: &str, to: &str) -> Result<usize, &'static str> {
    if from == to || !fonts::installed(to) {
        return Ok(0);
    }
    let (family, custom) = document::font_index(to);
    let mut pages = BTreeSet::new();
    let ids = ed.order.with_untracked(|order| {
        ed.layers.with_untracked(|ls| {
            order
                .iter()
                .copied()
                .filter(|&i| {
                    let l = &ls[i];
                    l.kind == 4
                        && !l.locked
                        && (l.font_name() == from
                            || l.style.runs.iter().any(|r| r.font_name() == from))
                        && !ed.ancestors_match(i, |_, p| p.locked)
                })
                .collect::<Vec<_>>()
        })
    });
    if ids.is_empty() {
        return Ok(0);
    }
    let before = ed.snapshot();
    ed.layer_transaction(before, || {
        ed.layers.update(|ls| {
            for &i in &ids {
                let l = &mut ls[i];
                pages.insert(l.page);
                if l.font_name() == from {
                    l.set_font_name(to)
                }
                for r in &mut l.style.runs {
                    if r.font_name() == from {
                        r.family = family;
                        r.custom_family = custom.clone()
                    }
                }
            }
        });
        // layer_transaction solves the active page and records one undo.
        let active = ed.page.get_untracked();
        ed.page_index.with_untracked(|index| {
            ed.layers.update(|ls| {
                for p in pages {
                    if p != active
                        && let Some(ids) = index.pages.get(&p)
                    {
                        layout::solve(ls, ids, [])
                    }
                }
            })
        })
    })?;
    Ok(ids.len())
}

pub(crate) fn manager(ed: Editor) -> View {
    let open = signal(false);

    block()
        .pr(px(16.))
        .pb(px(0.))
        .child(inspector_heading("Project fonts", open).test_id("Project fonts"))
        .child(when(
            move || open.get(),
            move || {
                let fonts_used = computed(move || inventory(ed));
                let summary = computed(move || {
                    let mut n = 0;
                    let skipped = ed.layers.with(|ls| {
                        ed.order.with(|ids| {
                            ed.embedded_fonts
                                .with(|data| fonts::visit(ls, ids, data, |_| n += 1))
                        })
                    });
                    let mut info = format!("{} {n}", tr("Auto-embed"));
                    if skipped > 0 {
                        info.push_str(&format!("  ·  {} {skipped}", tr("Skipped")));
                    }
                    info
                });
                view()
                    .gap(px(6.))
                    .pb(px(12.))
                    .child(
                        text(move || summary.get())
                            .text_size(px(11.))
                            .text_color(rgb(tone(MUTED))),
                    )
                    .child(dynamic(move || {
                        let mut list = view().gap(px(2.));
                        let mut entries = fonts_used
                            .get()
                            .into_iter()
                            .map(|(name, n)| (!fonts::installed(&name), name, n))
                            .collect::<Vec<_>>();
                        entries.sort_by_key(|e| !e.0);
                        if entries.is_empty() {
                            return list.child(caption("No fonts found"));
                        }
                        for (missing, name, n) in entries {
                            let key = name.clone();
                            let selected = ed.popup.get() == "Replace project font"
                                && ed.replacement_source.get() == name;
                            list = list.child(
                                feedback(row())
                                    .test_id(&format!("dependency-{name}"))
                                    .h(px(theme::CONTROL))
                                    .flex_shrink_0()
                                    .px(px(6.))
                                    .gap(px(6.))
                                    .hover(move |v| {
                                        v.bg(rgb(tone(if selected {
                                            SELECT
                                        } else {
                                            theme::HOVER
                                        })))
                                    })
                                    .active(|v| v.bg(rgb(tone(theme::FIELD_HOVER))))
                                    .rounded(px(theme::RADIUS))
                                    .bg(rgb(tone(if selected { SELECT } else { PAPER })))
                                    .on_press(move |e: &PressEvent| {
                                        ed.replacement_source.set(key.clone());
                                        paint::open(ed, e, "Replace project font");
                                    })
                                    .child(font_sample(&name, !missing))
                                    .child(
                                        text(name)
                                            .number_of_lines(1)
                                            .flex_1()
                                            .text_size(px(11.))
                                            .text_color(rgb(tone(INK))),
                                    )
                                    .when(missing, |v| {
                                        v.child(
                                            label("Missing font")
                                                .text_size(px(10.))
                                                .text_color(rgb(0xd56325))
                                                .number_of_lines(1),
                                        )
                                    })
                                    .child(
                                        text(n.to_string())
                                            .text_size(px(10.))
                                            .text_color(rgb(tone(MUTED))),
                                    )
                                    .child(icon(glyph!("chevron-right"), 10., MUTED)),
                            );
                        }
                        view().child(
                            scroll()
                                .h(px(fonts_used.with(|v| v.len().min(5)) as f32
                                    * (theme::CONTROL + 2.)
                                    - 2.))
                                .child(list),
                        )
                    }))
            },
        ))
}

pub(super) fn advanced(ed: Editor, i: usize) -> View {
    let open = signal(false);
    view()
        .child(
            inspector_heading("Type details", open)
                .h(px(theme::CONTROL))
                .test_id("Type details"),
        )
        .child(when(
            move || open.get(),
            move || {
                let mut body = view()
                    .gap(px(5.))
                    .child(
                        row()
                            .child(caption("First line indent").flex_1())
                            .child(number(
                                ed,
                                i,
                                "First line indent",
                                "",
                                |l| l.style.typography.indent,
                                |l, n| l.style.typography.indent = n.clamp(0, 10000),
                            )),
                    )
                    .child(option(
                        "Small caps",
                        move || ed.get(i).style.typography.small_caps,
                        move || ed.edit(i, |l| l.style.typography.small_caps ^= true),
                    ))
                    .child(option(
                        "Kerning",
                        move || !ed.get(i).style.typography.no_kerning,
                        move || ed.edit(i, |l| l.style.typography.no_kerning ^= true),
                    ));
                let mut lists = row().gap(px(4.));
                for (numbered, name) in [(false, "Bullets"), (true, "Numbered list")] {
                    lists = lists.child(
                        button()
                            .flex_1()
                            .test_id(name)
                            .on_press(move || ed.edit(i, |l| l.toggle_list(numbered)))
                            .child(label(name)),
                    );
                }
                body = body.child(lists);
                let face = computed(move || {
                    let l = ed.get(i);
                    (l.font_name().to_owned(), l.weight())
                });
                body.child(dynamic(move || {
                    let (name, _) = face.get();
                    if !fonts::installed(&name) {
                        return view().child(caption("Missing font"));
                    }
                    let axes = fonts::axes(&ed.layers.with_untracked(|ls| ls[i].clone()));
                    if axes.is_empty() {
                        return view();
                    }
                    let mut rows = view().gap(px(4.)).child(caption("Variable axes"));
                    for (tag, min, default, max) in axes {
                        let key = tag.clone();
                        let write = tag.clone();
                        rows = rows.child(
                            row()
                                .gap(px(6.))
                                .child(
                                    text(tag.clone())
                                        .text_size(px(11.))
                                        .text_color(rgb(tone(INK))),
                                )
                                .child(
                                    text(format!("{min}–{max}"))
                                        .flex_1()
                                        .text_size(px(10.))
                                        .text_color(rgb(tone(MUTED))),
                                )
                                .child(
                                    field().w(px(70.)).child(
                                        input()
                                            .test_id(&format!("axis-{tag}"))
                                            .flex_1()
                                            .h(px(22.))
                                            .text_size(px(11.))
                                            .text_color(rgb(tone(INK)))
                                            .select_text_on_focus(true)
                                            .value(move || {
                                                let l = ed.get(i);
                                                if key == "wght" {
                                                    return l.weight().to_string();
                                                }
                                                let auto = if key == "opsz" {
                                                    (l.font_size as f32).clamp(min, max)
                                                } else {
                                                    default
                                                };
                                                l.style
                                                    .typography
                                                    .axes
                                                    .get(&key)
                                                    .map_or(auto, |n| *n as f32 / 1000.)
                                                    .to_string()
                                            })
                                            .on_submit(move |s: &str| {
                                                if let Ok(v) = s.parse::<f32>()
                                                    && v.is_finite()
                                                {
                                                    ed.edit(i, |l| {
                                                        let v = v.clamp(min, max);
                                                        if write == "wght" {
                                                            l.set_weight(v.round() as i32)
                                                        } else {
                                                            l.style.typography.set_axis(&write, v)
                                                        }
                                                    })
                                                }
                                            }),
                                    ),
                                ),
                        );
                    }
                    rows.child(
                        button()
                            .on_press(move || {
                                ed.edit(i, |l| {
                                    l.style.typography.axes.clear();
                                    l.style.font_weight = 0;
                                    l.bold = false
                                })
                            })
                            .child(label("Reset axes")),
                    )
                }))
            },
        ))
}

#[test]
fn font_inventory_replaces_all_pages_in_one_undo() {
    let runtime = ui::element::Runtime::default();
    let _guard = runtime.enter();
    let (owner, ()) = ui::element::create_root(|| {
        let ed = Editor::new(None);
        let mut a = Layer::new("Title", 0);
        a.kind = 4;
        a.content = "AV 文".into();
        a.set_font_name("Missing Micron X");
        a.style.typography.set_axis("wdth", 88.);
        let mut b = Layer::new("Body", 1);
        b.kind = 4;
        b.content = "Hi".into();
        b.style.runs.push(document::Run {
            start: 0,
            end: 2,
            color: 0,
            family: 0,
            weight: 400,
            custom_family: Some("Missing Micron X".into()),
        });
        let mut c = a.clone();
        c.locked = true;
        ed.pages.set(vec!["One".into(), "Two".into()]);
        ed.backgrounds.set(vec![Default::default(); 2]);
        ed.layers.set(vec![a, b, c]);
        ed.order.set(vec![0, 1, 2]);
        ed.select(vec![0]);
        assert_eq!(inventory(ed)["Missing Micron X"], 3);
        assert_eq!(replace(ed, "Missing Micron X", "Lato"), Ok(2));
        assert_eq!(ed.get(1).style.runs[0].font_name(), "Lato");
        assert!(ed.get(0).style.typography.axes.is_empty());
        assert_eq!(ed.get(2).font_name(), "Missing Micron X");
        ed.history(false);
        assert_eq!(inventory(ed)["Missing Micron X"], 3);
    });
    owner.dispose()
}
