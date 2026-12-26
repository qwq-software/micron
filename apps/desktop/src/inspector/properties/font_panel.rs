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
    let can_replace = move || {
        dest.with(|name| !name.is_empty() && source.with(|from| !fonts::same_family(from, name)))
    };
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
            ed.edit_matching(
                |l| l.kind == 4 && !fonts::same_family(l.font_name(), name),
                |l| l.set_font_name(name),
            )
        }))
}

// Each text layer contributes once per family regardless of overlapping spans.
fn inventory(ed: Editor) -> BTreeMap<String, usize> {
    let mut families = BTreeMap::new();
    ed.order.with(|order| {
        ed.layers.with(|ls| {
            for &i in order {
                let l = &ls[i];
                if l.kind != 4 {
                    continue;
                }
                let names = std::iter::once(l.font_name())
                    .chain(l.style.runs.iter().map(document::Run::font_name));
                for name in names {
                    let (_, count, last) = families
                        .entry(name.trim().to_ascii_lowercase())
                        .or_insert_with(|| (fonts::family_label(name), 0, None));
                    if *last != Some(i) {
                        *count += 1;
                        *last = Some(i);
                    }
                }
            }
        })
    });
    families
        .into_values()
        .map(|(name, count, _)| (name, count))
        .collect()
}

fn replace(ed: Editor, from: &str, to: &str) -> Result<usize, &'static str> {
    if fonts::same_family(from, to) || !fonts::installed(to) {
        return Ok(0);
    }
    let to = fonts::family_label(to);
    let to = to.as_str();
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
                        && (fonts::same_family(l.font_name(), from)
                            || l.style
                                .runs
                                .iter()
                                .any(|r| fonts::same_family(r.font_name(), from)))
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
                if fonts::same_family(l.font_name(), from) {
                    l.set_font_name(to)
                }
                for r in &mut l.style.runs {
                    if fonts::same_family(r.font_name(), from) {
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

// Decide the direction once, so a mixed selection converges on one state.
fn all_enabled(ed: Editor, read: impl Fn(&Layer) -> Option<bool>) -> bool {
    ed.layers.with(|layers| {
        let mut values = ed
            .ids()
            .into_iter()
            .filter_map(|i| layers.get(i))
            .filter(|l| l.kind == 4 && !l.locked)
            .filter_map(read);
        values.next() == Some(true) && values.all(|on| on)
    })
}

fn type_option(
    ed: Editor,
    name: &'static str,
    read: fn(&Layer) -> bool,
    write: fn(&mut Layer, bool),
) -> View {
    let active = computed(move || all_enabled(ed, |l| Some(read(l))));
    option(
        name,
        move || active.get(),
        move || {
            let next = !active.get();
            ed.edit_matching(|l| l.kind == 4 && read(l) != next, |l| write(l, next));
        },
    )
}

fn toggle_lists(ed: Editor, numbered: bool) {
    let remove = all_enabled(ed, |l| l.list_state(numbered));
    ed.edit_matching(
        |l| l.list_state(numbered) == Some(remove),
        |l| l.toggle_list(numbered),
    );
}

fn axis_value(l: &Layer, tag: &str, min: f32, default: f32, max: f32) -> f32 {
    if tag == "wght" {
        return l.weight() as f32;
    }
    let auto = if tag == "opsz" { l.font_px() } else { default };
    l.style
        .typography
        .axes
        .get(tag)
        .map_or(auto, |n| *n as f32 / 1000.)
        .clamp(min, max)
}

#[test]
fn optical_size_tracks_fractional_font_size_until_overridden() {
    let mut l = Layer::new("Text", 0);
    l.set_font_px(17.375);
    let optical = |l: &Layer| axis_value(l, "opsz", 8., 12., 72.);
    assert_eq!(optical(&l), 17.375);
    l.style.typography.set_axis("opsz", 23.25);
    l.set_font_px(80.);
    assert_eq!(optical(&l), 23.25);
    l.style.typography.axes.clear();
    assert_eq!(optical(&l), 72.);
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
                    .child(type_option(
                        ed,
                        "Small caps",
                        |l| l.style.typography.small_caps,
                        |l, on| l.style.typography.small_caps = on,
                    ))
                    .child(type_option(
                        ed,
                        "Kerning",
                        |l| !l.style.typography.no_kerning,
                        |l, on| l.style.typography.no_kerning = !on,
                    ));
                let mut lists = row().gap(px(4.));
                for (numbered, name) in [(false, "Bullets"), (true, "Numbered list")] {
                    lists = lists.child(
                        button()
                            .flex_1()
                            .test_id(name)
                            .on_press(move || toggle_lists(ed, numbered))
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
                    let source = ed.layers.with_untracked(|ls| ls[i].clone());
                    let axes = fonts::axes(&source);
                    let accepts = fonts::axis_targets(&source);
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
                                                let read = |l: &Layer| {
                                                    axis_value(l, &key, min, default, max)
                                                };
                                                let value = read(&ed.get(i));
                                                if ed.layers.with(|ls| {
                                                    ed.others.with(|ids| {
                                                        ids.iter()
                                                            .filter_map(|&j| ls.get(j))
                                                            .any(|l| accepts(l) && read(l) != value)
                                                    })
                                                }) {
                                                    tr("Mixed").to_owned()
                                                } else {
                                                    value.to_string()
                                                }
                                            })
                                            .on_submit(move |s: &str| {
                                                let Ok(v) = s.trim().parse::<f32>() else {
                                                    return;
                                                };
                                                if !v.is_finite() {
                                                    return;
                                                }
                                                let v = v.clamp(min, max);
                                                if write == "wght" {
                                                    let weight = (v.round() as i32).clamp(1, 1000);
                                                    ed.edit_matching(
                                                        |l| accepts(l) && l.weight() != weight,
                                                        |l| l.set_weight(weight),
                                                    );
                                                } else {
                                                    let milli = (v * 1000.).round() as i32;
                                                    ed.edit_matching(
                                                        |l| {
                                                            let axes = &l.style.typography.axes;
                                                            accepts(l)
                                                                && axes
                                                                    .get(&write)
                                                                    .map_or(axes.len() < 32, |&n| {
                                                                        n != milli
                                                                    })
                                                        },
                                                        |l| l.style.typography.set_axis(&write, v),
                                                    );
                                                }
                                            }),
                                    ),
                                ),
                        );
                    }
                    rows.child(
                        button()
                            .on_press(move || {
                                ed.edit_matching(
                                    |l| {
                                        accepts(l)
                                            && (!l.style.typography.axes.is_empty()
                                                || l.style.font_weight != 0
                                                || l.bold)
                                    },
                                    |l| {
                                        l.style.typography.axes.clear();
                                        l.style.font_weight = 0;
                                        l.bold = false
                                    },
                                )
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

#[cfg(test)]
fn with_font_variants(test: impl FnOnce(Editor)) {
    let runtime = ui::element::Runtime::default();
    let _guard = runtime.enter();
    let (owner, ()) = ui::element::create_root(|| {
        let ed = Editor::new(None);
        let mut a = Layer::new("Label", 0);
        a.kind = 4;
        a.content = "AB".into();
        a.set_font_name("Lato");
        a.style.runs.push(document::Run {
            start: 0,
            end: 1,
            color: 0x123456,
            family: 0,
            weight: 700,
            custom_family: Some(" lato ".into()),
        });
        let mut b = a.clone();
        b.page = 1;
        b.set_font_name("Inter");
        b.style.runs[0].custom_family = Some("LATO".into());
        let mut parent = Layer::new("Locked", 0);
        parent.kind = 1;
        parent.locked = true;
        let mut child = a.clone();
        child.parent = Some(2);
        ed.pages.set(vec!["One".into(), "Two".into()]);
        ed.backgrounds.set(vec![Default::default(); 2]);
        ed.layers.set(vec![a, b, parent, child]);
        ed.order.set(vec![0, 1, 2, 3]);
        ed.select(vec![0]);
        test(ed);
    });
    owner.dispose()
}

#[test]
fn project_font_inventory_groups_aliases_once_per_layer() {
    with_font_variants(|ed| {
        assert_eq!(
            inventory(ed),
            BTreeMap::from([("Lato".into(), 3), ("Inter".into(), 1)])
        );
    });
}

#[test]
fn project_font_replace_aliases_across_pages_and_undo() {
    with_font_variants(|ed| {
        let before = ed.get(1).style.runs[0].clone();
        assert_eq!(replace(ed, "Lato", "Montserrat"), Ok(2));
        assert_eq!(ed.get(0).font_name(), "Montserrat");
        assert_eq!(ed.get(0).style.runs[0].font_name(), "Montserrat");
        assert_eq!(ed.get(1).font_name(), "Inter");
        let mut expected = before.clone();
        expected.family = document::font_index("Montserrat").0;
        expected.custom_family = None;
        assert_eq!(ed.get(1).style.runs[0], expected);
        assert_eq!(ed.get(3).font_name(), "Lato");
        assert_eq!(ed.get(3).style.runs[0].font_name(), " lato ");
        ed.history(false);
        assert_eq!(ed.get(1).style.runs[0], before);
        assert_eq!(ed.get(0).font_name(), "Lato");
        assert_eq!(replace(ed, "LATO", "Lato"), Ok(0));
        ed.history(true);
        assert_eq!(ed.get(1).style.runs[0], expected);
    });
}

#[test]
fn project_font_equivalent_replacement_is_noop() {
    with_font_variants(|ed| {
        assert_eq!(replace(ed, "LATO", "Lato"), Ok(0));
        assert_eq!(ed.get(1).style.runs[0].font_name(), "LATO");
    });
}

#[test]
fn project_font_resolves_imported_family_spelling() {
    assert!(fonts::installed(" lato "));
}
