use super::*;

fn search_pattern(query: &str, case: bool, whole: bool) -> Option<regex::Regex> {
    if query.is_empty() || query.len() > 1024 {
        return None;
    }
    let mut pattern = regex::escape(query);
    if whole {
        pattern = format!(r"\b{pattern}\b");
    }
    regex::RegexBuilder::new(&pattern)
        .case_insensitive(!case)
        .build()
        .ok()
}
fn category(l: &Layer) -> usize {
    if l.instance {
        4
    } else if l.component {
        3
    } else if l.style.bitmap.is_some() {
        5
    } else if l.kind == 4 {
        1
    } else if l.is_group || matches!(l.kind, 1 | 5) {
        2
    } else if matches!(l.kind, 2 | 3 | 7 | 9..=15) {
        6
    } else {
        7
    }
}
#[test]
fn find_literals_preserve_case_and_words() {
    let re = search_pattern("A.b", false, true).unwrap();
    assert!(re.is_match("a.B!"));
    assert!(!re.is_match("aa.b"));
    assert!(!re.is_match("axb"));
    assert!(
        !search_pattern("Hello", true, false)
            .unwrap()
            .is_match("hello")
    );
}
pub(super) fn file(ed: Editor) -> View {
    let expanded = ed.open_layers;
    let delivery_open = signal(true);
    let marked = computed(move || {
        if ed.motion.mode.get() == 3 && !ed.layer_search.get() {
            menu::delivery::marked(ed)
        } else {
            vec![]
        }
    });
    let marked_pages = computed(move || {
        marked.with(|ids| {
            ed.layers.with(|ls| {
                ids.iter()
                    .filter_map(|&i| ls.get(i).map(|l| l.page))
                    .collect::<std::collections::BTreeSet<_>>()
            })
        })
    });
    let search = ed.layer_search;
    let filters = signal(false);
    let replace = ed.layer_replace;
    let replacement = signal(String::new());
    let case = signal(false);
    let whole = signal(false);
    let kind = signal(0usize);
    let query = signal(String::new());
    let filtering = move || !query.with(String::is_empty) || kind.get() != 0;
    #[derive(Clone)]
    struct Pattern(Option<regex::Regex>, bool);
    impl PartialEq for Pattern {
        fn eq(&self, other: &Self) -> bool {
            self.1 == other.1
                && self.0.as_ref().map(regex::Regex::as_str)
                    == other.0.as_ref().map(regex::Regex::as_str)
        }
    }
    let pattern = computed(move || {
        Pattern(
            search_pattern(&query.get(), case.get(), whole.get()),
            case.get(),
        )
    });
    // Geometry and paint are not structural inputs. Do not rebuild or sort
    // sibling lists when scrubbing a property on an unrelated layer.
    let ranks = computed(move || {
        ed.layers.with(|ls| {
            ls.iter()
                .map(|l| (l.style.container, l.style.rank))
                .collect::<Vec<_>>()
        })
    });
    let index: ChildIndex = computed(move || {
        let mut map = std::collections::HashMap::<usize, Vec<usize>>::new();
        if filtering() {
            return map;
        }
        let page = ed.page.get();
        ed.hierarchy.with(|tree| {
            ed.order.with(|order| {
                for &i in order.iter().rev() {
                    if let Some(&(p, Some(parent))) = tree.get(i)
                        && p == page
                    {
                        map.entry(parent).or_default().push(i)
                    }
                }
            })
        });
        ranks.with(|r| {
            for (&parent, children) in &mut map {
                if r[parent].0 {
                    children.sort_by_key(|&j| r[j].1)
                }
            }
        });
        map
    });
    let roots = computed(move || {
        let page = ed.page.get();
        let empty = query.with(String::is_empty);
        let filter = kind.get();
        ed.order.with(|order| {
            if !filtering() {
                ed.hierarchy.with(|tree| {
                    order
                        .iter()
                        .rev()
                        .copied()
                        .filter(|&i| tree.get(i) == Some(&(page, None)))
                        .collect::<Vec<_>>()
                })
            } else {
                let re = pattern.get().0;
                ed.layers.with(|ls| {
                    order
                        .iter()
                        .rev()
                        .copied()
                        .filter(|&i| {
                            ls.get(i).is_some_and(|l| {
                                l.page == page
                                    && (filter == 0 || category(l) == filter)
                                    && (empty
                                        || re.as_ref().is_some_and(|re| {
                                            re.is_match(&l.name)
                                                || (l.kind == 4 && re.is_match(&l.content))
                                        }))
                            })
                        })
                        .collect()
                })
            }
        })
    });
    let rows = computed(move || {
        roots.with(|roots| index.with(|map| expanded.with(|open| visible_rows(roots, map, open))))
    });

    view()
        .flex_1()
        .overflow_hidden()
        .child(dynamic(move || {
            if ed.motion.mode.get() != 3 || search.get() {
                return view();
            }
            view()
                .child(
                    button()
                        .test_id("Handoff list")
                        .flex_row()
                        .mx(px(4.))
                        .my(px(4.))
                        .pl(px(8.))
                        .pr(px(12.))
                        .gap(px(8.))
                        .h(px(32.))
                        .on_press(move || ed.popup.set("Handoff list"))
                        .child(
                            center()
                                .w(px(16.))
                                .h(px(16.))
                                .rounded(px(4.))
                                .bg(rgb(0x14ae5c))
                                .child(icon(glyph!("code"), 13., PAPER)),
                        )
                        .child(label("Ready for dev"))
                        .child(spacer())
                        .child(
                            text(move || marked.with(Vec::len).to_string())
                                .text_size(px(11.))
                                .text_color(rgb(tone(MUTED))),
                        ),
                )
                .child(divider())
        }))
        .child(
            row()
                .h(px(40.))
                .pl(px(12.))
                .pr(px(8.))
                .gap(px(4.))
                .child(
                    when(
                        move || !search.get(),
                        move || {
                            let hovering = signal(false);
                            row()
                                .on_mouse_enter(move |_: &MouseEvent| hovering.set(true))
                                .on_mouse_leave(move |_: &MouseEvent| hovering.set(false))
                                .test_id("Pages")
                                .h(px(40.))
                                .ml(px(-8.))
                                .gap(px(2.))
                                .on_press(move || ed.expanded.update(|v| *v = !*v))
                                .child(center().w(px(10.)).h(px(16.)).child(when(
                                    move || hovering.get(),
                                    move || {
                                        icon(
                                            if ed.expanded.get() {
                                                glyph!("chevron-down")
                                            } else {
                                                glyph!("chevron-right")
                                            },
                                            10.,
                                            MUTED,
                                        )
                                        .test_id("Pages disclosure")
                                    },
                                )))
                                .child(
                                    text(move || {
                                        if ed.expanded.get() {
                                            tr("Pages").into()
                                        } else {
                                            ed.pages.with(|p| {
                                                p.get(ed.page.get()).cloned().unwrap_or_default()
                                            })
                                        }
                                    })
                                    .test_id("Pages heading")
                                    .number_of_lines(1)
                                    .text_size(px(11.))
                                    .font_family("Inter")
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(rgb(tone(INK)))
                                    .w(move || px((ed.left_width() - 161.).max(136.))),
                                )
                        },
                    )
                    .otherwise(move || {
                        input()
                            .text_color(rgb(tone(INK)))
                            .flex_1()
                            .auto_focus(true)
                            .test_id("query")
                            .placeholder(tr("Search layers"))
                            .h(px(24.))
                            .px(px(8.))
                            .rounded(px(5.))
                            .bg(rgb(tone(GRAY)))
                            .text_size(px(11.))
                            .on_change(move |s: &str| query.set(s.into()))
                    }),
                )
                .child(when(move || !search.get(), spacer))
                .child(when(
                    move || search.get(),
                    move || {
                        button()
                            .w(px(24.))
                            .h(px(24.))
                            .test_id("Search filters")
                            .tooltip(tip("Search filters"))
                            .bg(move || rgb(tone(if filters.get() { SELECT } else { PAPER })))
                            .on_press(move || filters.update(|v| *v = !*v))
                            .child(icon(glyph!("adjustments"), 16., INK))
                    },
                ))
                .child(
                    button()
                        .test_id("search")
                        .tooltip(tip("Search layers"))
                        .w(px(24.))
                        .h(px(24.))
                        .on_press(move || {
                            search.update(|v| *v = !*v);
                            filters.set(false);
                            kind.set(0);
                            replace.set(false);
                            replacement.set(String::new());
                            query.set(String::new())
                        })
                        .child(dynamic(move || {
                            icon(
                                if search.get() {
                                    glyph!("x")
                                } else {
                                    glyph!("search")
                                },
                                16.,
                                INK,
                            )
                        })),
                )
                .child(when(
                    move || !search.get(),
                    move || {
                        button()
                            .test_id("add-page")
                            .tooltip(tip("Add page"))
                            .w(px(24.))
                            .h(px(24.))
                            .on_press(move || {
                                ed.checkpoint();
                                let n = ed.pages.with(Vec::len);
                                ed.backgrounds
                                    .update(|v| v.push(v[ed.page.get()].for_new_page()));
                                ed.pages.update(|v| v.push(format!("Page {}", n + 1)));
                                ed.expanded.set(true);
                                ed.switch(n)
                            })
                            .child(icon(glyph!("plus"), 16., INK))
                    },
                )),
        )
        .child(when(
            move || replace.get(),
            move || {
                row()
                    .px(px(12.))
                    .pb(px(8.))
                    .gap(px(6.))
                    .child(
                        input()
                            .test_id("Replacement")
                            .value(move || replacement.get())
                            .flex_1()
                            .h(px(24.))
                            .rounded(px(5.))
                            .bg(rgb(tone(GRAY)))
                            .text_color(rgb(tone(INK)))
                            .text_size(px(11.))
                            .px(px(8.))
                            .placeholder(tr("Replace"))
                            .on_change(move |s: &str| replacement.set(s.into())),
                    )
                    .child(
                        button()
                            .test_id("Replace match")
                            .tooltip(tip("Replace match"))
                            .h(px(24.))
                            .px(px(6.))
                            .child(label("Replace"))
                            .on_press(move || {
                                let Some(re) = pattern.get().0 else {
                                    return;
                                };
                                let Some(id) = roots.with(|ids| {
                                    ed.selected
                                        .get()
                                        .filter(|i| ids.contains(i))
                                        .or_else(|| ids.first().copied())
                                }) else {
                                    return;
                                };
                                let l = ed.get(id);
                                if l.locked || ed.ancestors_match(id, |_, p| p.locked) {
                                    return;
                                }
                                let content = l.kind == 4 && re.is_match(&l.content);
                                let old = if content { &l.content } else { &l.name };
                                let value = re
                                    .replace(old, regex::NoExpand(&replacement.get()))
                                    .into_owned();
                                if value == *old
                                    || value.len() > if content { 65536 } else { 512 }
                                    || (!content && value.trim().is_empty())
                                {
                                    return;
                                }
                                ed.edit(id, |l| {
                                    if content {
                                        advanced::adjust_runs(
                                            &mut l.style.runs,
                                            &l.content,
                                            &value,
                                        );
                                        l.content = value
                                    } else {
                                        l.name = value
                                    }
                                });
                                ed.focus(id);
                            }),
                    )
            },
        ))
        .child(dynamic(move || {
            if !ed.expanded.get() || search.get() {
                return view().h(px(0.));
            }
            let n = ed.pages.with(Vec::len);
            let pages = view()
                .pt(px(0.))
                .px(px(8.))
                .pb(px(8.))
                .children((0..n).map(move |i| {
                    let name = ed.pages.with(|v| v[i].clone());
                    if ed.page_rename.get() == Some(i) {
                        return view()
                            .h(px(32.))
                            .justify_center()
                            .child(rename(ed, i, true, name));
                    }
                    view().h(px(32.)).justify_center().child(
                        row()
                            .h(px(24.))
                            .pl(px(8.))
                            .rounded(px(5.))
                            .bg(move || {
                                rgb(tone(
                                    if ed.popup.get() == "Page options" && ed.page_target.get() == i
                                    {
                                        SELECT
                                    } else if ed.page.get() == i {
                                        GRAY
                                    } else {
                                        PAPER
                                    },
                                ))
                            })
                            .hover(|s| s.bg(rgb(tone(GRAY))))
                            .test_id(&format!("page-{i}"))
                            .on_context_menu(move |e: &ContextMenuEvent| {
                                ed.page_target.set(i);
                                ed.cursor.set((e.page_position.x.0, e.page_position.y.0));
                                ed.popup.set("Page options")
                            })
                            .on_press(move |e: &PressEvent| {
                                ed.switch(i);
                                if e.clicks == 2 {
                                    ed.page_rename.set(Some(i))
                                }
                            })
                            .child(dynamic(move || {
                                text(name.clone())
                                    .number_of_lines(1)
                                    .flex_1()
                                    .font_family("Inter")
                                    .text_size(px(11.))
                                    .font_weight(if ed.page.get() == i {
                                        FontWeight::MEDIUM
                                    } else {
                                        FontWeight::NORMAL
                                    })
                                    .text_color(rgb(tone(INK)))
                            }))
                            .child(when(
                                move || marked_pages.with(|pages| pages.contains(&i)),
                                move || icon(glyph!("code"), 14., 0x14ae5c).mr(px(8.)),
                            )),
                    )
                }));
            view()
                .h(move || px(ed.pages_height()))
                .flex_shrink_0()
                .child(scroll().flex_1().child(pages))
        }))
        .child(divider())
        .child(dynamic(move || {
            if ed.motion.mode.get() != 3 || search.get() {
                return view();
            }
            let page = ed.page.get();
            let ids = marked.with(|ids| {
                ed.layers.with(|ls| {
                    ids.iter()
                        .copied()
                        .filter(|&i| ls.get(i).is_some_and(|l| l.page == page))
                        .collect::<Vec<_>>()
                })
            });
            if ids.is_empty() {
                return view();
            }
            let mut section = view().border_b_1().border_color(rgb(tone(LINE))).child(
                button()
                    .test_id("Delivery disclosure")
                    .h(px(40.))
                    .flex_row()
                    .justify_start()
                    .gap(px(4.))
                    .px(px(3.))
                    .on_press(move || delivery_open.update(|v| *v = !*v))
                    .child(icon(
                        if delivery_open.get() {
                            glyph!("chevron-down")
                        } else {
                            glyph!("chevron-right")
                        },
                        10.,
                        MUTED,
                    ))
                    .child(bold("Ready for development")),
            );
            if delivery_open.get() {
                use ui::element::ListLayout;
                let n = ids.len();
                let keys = ids.clone();
                section = section.child(
                    ui::element::list(
                        move || n,
                        move |at| {
                            let Some(&i) = ids.get(at.index()) else {
                                return view();
                            };
                            let l = ed.get(i);
                            let date = l
                                .dev_updates
                                .last()
                                .map(|u| comments::relative_time(u.time))
                                .unwrap_or_else(|| tr(menu::delivery::status(&l)).to_owned());
                            button()
                                .test_id(&format!("ready-layer-{i}"))
                                .h(px(80.))
                                .flex_row()
                                .px(px(16.))
                                .gap(px(8.))
                                .rounded(px(0.))
                                .bg(move || {
                                    rgb(tone(if ed.selected.get() == Some(i) {
                                        GRAY
                                    } else {
                                        PAPER
                                    }))
                                })
                                .on_press(move || {
                                    ed.ui.inspect.focus.set(None);
                                    ed.reveal_layer(i);
                                    ed.focus(i);
                                    ed.ui.inspect.plugins.set(false);
                                })
                                .child(
                                    center()
                                        .test_id(&format!("ready-thumb-{i}"))
                                        .w(px(64.))
                                        .h(px(64.))
                                        .rounded(px(5.))
                                        .overflow_hidden()
                                        .bg(move || {
                                            rgb(if ed.selected.get() == Some(i) {
                                                0x14ae5c
                                            } else {
                                                tone(LINE)
                                            })
                                        })
                                        .child(
                                            center()
                                                .w(px(60.))
                                                .h(px(60.))
                                                .rounded(px(3.))
                                                .bg(rgb(tone(GRAY)))
                                                .child(menu::handoff_preview(ed, i, 48., 48.)),
                                        ),
                                )
                                .child(
                                    view()
                                        .flex_1()
                                        .gap(px(5.))
                                        .child(
                                            text(l.name)
                                                .number_of_lines(1)
                                                .text_size(px(11.))
                                                .text_color(rgb(tone(INK))),
                                        )
                                        .child(
                                            row()
                                                .gap(px(4.))
                                                .child(icon(glyph!("clock"), 12., MUTED))
                                                .child(
                                                    text(date)
                                                        .text_size(px(11.))
                                                        .text_color(rgb(tone(MUTED)))
                                                        .number_of_lines(1),
                                                ),
                                        ),
                                )
                        },
                    )
                    .estimated_item_size(px(80.))
                    .key_at(move |pos| keys.get(pos).copied())
                    .h(px(n.min(3) as f32 * 80.)),
                )
            }
            section
        }))
        .child(
            row()
                .h(px(40.))
                .pl(px(16.))
                .pr(px(8.))
                .child(bold("Layers"))
                .child(when(
                    move || search.get(),
                    move || {
                        text(move || format!("{}", rows.with(Vec::len)))
                            .text_size(px(11.))
                            .ml(px(6.))
                            .text_color(rgb(tone(MUTED)))
                    },
                ))
                .child(spacer())
                .child(
                    button()
                        .test_id("Collapse layers")
                        .tooltip(
                            view()
                                .rounded(px(5.))
                                .bg(rgb(MENU_BG))
                                .px(px(8.))
                                .py(px(6.))
                                .child(label("Collapse layers     ⌥L").text_color(rgb(PAPER))),
                        )
                        .w(px(24.))
                        .h(px(24.))
                        .on_press(move || ed.collapse_layers())
                        .child(icon(glyph!("collapse-layers"), 16., INK)),
                ),
        )
        .child(divider())
        .child(
            when(
                move || rows.with(Vec::len) > 128,
                move || {
                    // Keep hit testing and shift-selection on the whole tree. Recycled
                    // cells must release old rename, hover, and drag handlers by ID.
                    use ui::element::ListLayout;
                    ui::element::list(
                        move || rows.with(Vec::len),
                        move |at| {
                            let identity = computed(move || {
                                let id = rows.with(|ids| ids.get(at.index()).copied())?;
                                let depth = ed.hierarchy.with(|tree| {
                                    let mut depth = 0;
                                    let mut current = id;
                                    if !filtering() {
                                        while let Some(parent) =
                                            tree.get(current).and_then(|node| node.1)
                                        {
                                            depth += 1;
                                            if depth == 5 {
                                                break;
                                            }
                                            current = parent;
                                        }
                                    }
                                    depth
                                });
                                Some((id, depth))
                            });
                            dynamic(move || {
                                identity.get().map_or_else(view, |(id, depth)| {
                                    layer(ed, id, expanded, depth, false, index, rows)
                                })
                            })
                        },
                    )
                    .test_id("Layer viewport")
                    .flex_1()
                    .estimated_item_size(px(interaction::ROW_HEIGHT))
                    .content_padding_x(px(8.))
                    .key_at(move |pos| rows.with(|list| list.get(pos).copied()))
                },
            )
            .otherwise(move || {
                scroll()
                    .flex_1()
                    .child(view().px(px(8.)).pt(px(4.)).child(each(
                        move || roots.get(),
                        |i| *i,
                        move |i, _| layer(ed, i.get_untracked(), expanded, 0, true, index, rows),
                    )))
            }),
        )
        .child(when(
            move || ed.expanded.get() && !search.get(),
            move || split::handle(ed, split::Edge::Pages),
        ))
        .child(when(
            move || filters.get(),
            move || {
                chrome::dark(164.)
                    .absolute()
                    .right(px(8.))
                    .top(px(38.))
                    .children(
                        [
                            "Find",
                            "Replace",
                            "All",
                            "Text",
                            "Frame / Group",
                            "Component",
                            "Instance",
                            "Image",
                            "Shape",
                            "Other",
                            "Match case",
                            "Whole words",
                        ]
                        .into_iter()
                        .enumerate()
                        .map(move |(n, title)| {
                            view()
                                .when(n == 2 || n == 10, |v| {
                                    v.child(view().h(px(1.)).my(px(6.)).bg(rgb(0x414141)))
                                })
                                .child(
                                    row()
                                        .test_id(&format!("Filter {title}"))
                                        .h(px(24.))
                                        .px(px(6.))
                                        .gap(px(8.))
                                        .rounded(px(5.))
                                        .hover(|v| v.bg(rgb(MENU_ACTIVE)))
                                        .on_press(move || {
                                            match n {
                                                0 | 1 => replace.set(n == 1),
                                                10 => case.update(|v| *v = !*v),
                                                11 => whole.update(|v| *v = !*v),
                                                _ => kind.set(n - 2),
                                            }
                                            filters.set(false);
                                        })
                                        .child(icon(glyph!("check"), 14., PAPER).opacity(
                                            move || {
                                                if match n {
                                                    0 => !replace.get(),
                                                    1 => replace.get(),
                                                    10 => case.get(),
                                                    11 => whole.get(),
                                                    _ => kind.get() == n - 2,
                                                } {
                                                    1_f32
                                                } else {
                                                    0_f32
                                                }
                                            },
                                        ))
                                        .child(label(title).text_color(rgb(PAPER))),
                                )
                        }),
                    )
            },
        ))
}
