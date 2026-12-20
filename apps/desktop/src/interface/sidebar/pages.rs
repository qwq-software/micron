use super::*;
use editor::find::{self, Scope};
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
    let find::Search {
        case,
        whole,
        kind,
        scope,
        query,
        pattern,
        ..
    } = ed.find;
    let filtering = move || search.get() && ed.find.active();
    // Geometry and paint are not structural inputs. Do not rebuild or sort
    // sibling lists when scrubbing a property on an unrelated layer.
    // Layer IDs are document-wide. Build sidebar order once across pages.
    // Its ordering differs from paint order for absolute and flow children.
    let ranks = computed(move || ed.changes.with(|m| m.revisions[1]));
    let index: ChildIndex = computed(move || {
        ranks.get();
        let mut map = std::collections::HashMap::<usize, Vec<usize>>::new();
        ed.hierarchy.with(|tree| {
            ed.order.with(|order| {
                for &i in order.iter().rev() {
                    if let Some(&(page, Some(parent))) = tree.get(i)
                        && tree.get(parent).is_some_and(|p| p.0 == page)
                    {
                        map.entry(parent).or_default().push(i)
                    }
                }
            })
        });
        ed.layers.with_untracked(|ls| {
            for (&parent, children) in &mut map {
                if ls[parent].style.container {
                    children.sort_by_key(|&j| ls[j].style.rank)
                }
            }
        });
        map
    });
    let by_page = computed(move || {
        let mut roots = std::collections::HashMap::<usize, Vec<usize>>::new();
        ed.hierarchy.with(|tree| {
            ed.order.with(|order| {
                for &i in order.iter().rev() {
                    if let Some(&(page, None)) = tree.get(i) {
                        roots.entry(page).or_default().push(i);
                    }
                }
            })
        });
        roots
    });
    let roots = computed(move || {
        if filtering() {
            return Vec::new();
        }
        by_page.with(|pages| pages.get(&ed.page.get()).cloned().unwrap_or_default())
    });
    let positions = computed(move || ed.find.ids.with(|ids| find::Positions::new(ids)));
    let results = ed.find.results;
    let cursor = signal(None::<usize>);
    let querying = move || search.get() && !query.with(String::is_empty);
    let current = computed(move || {
        if !filtering() {
            return None;
        }
        let selected = ed.selected.get()?;
        results.with(|r| {
            if querying()
                && let Some(pos) = cursor.get()
                && r.id(pos) == Some(selected)
            {
                return Some(pos);
            }
            let i = positions.with(|p| p.position(&r.ids, Some(selected)))?;
            r.first_row(i)
        })
    });
    let open_row = move |pos: usize| {
        if let Some(id) = results.with(|r| r.id(pos)) {
            batch(|| {
                cursor.set(Some(pos));
                ed.focus(id);
            });
        }
    };
    let navigate = move |forward: bool| {
        if querying() {
            let n = results.with(|r| r.len);
            if n > 0 {
                let pos = match (current.get(), forward) {
                    (Some(i), true) => (i + 1) % n,
                    (Some(i), false) => (i + n - 1) % n,
                    (None, true) => 0,
                    (None, false) => n - 1,
                };
                open_row(pos);
            }
        } else if filtering()
            && let Some(id) = ed
                .find
                .ids
                .with(|ids| positions.with(|p| p.step(ids, ed.selected.get(), forward)))
        {
            ed.focus(id);
        }
    };
    let apply = move |all: bool| {
        let Some(re) = pattern.get().0 else {
            return;
        };
        let pos = current.get().unwrap_or(0);
        let chosen = if all {
            None
        } else {
            let Some(hit) = results.with(|r| ed.layers.with(|ls| r.hit(pos, ls, &re))) else {
                ed.notify("No results");
                return;
            };
            Some(hit)
        };
        let value = replacement.get();
        let ids = if all { ed.find.ids.get() } else { Vec::new() };
        if let Err(reason) = find::replace(ed, &ids, scope.get(), &re, &value, chosen) {
            ed.notify(reason);
            return;
        }
        if let Some(old) = chosen {
            // Skip matches inside the newly inserted value, including a replacement
            // that contains the original query. Wrap only at the end of the list.
            let next = results.with(|r| {
                ed.layers
                    .with(|ls| r.resume(pos, old, value.len(), ls, &re))
            });
            open_row(next);
        } else {
            cursor.set(None);
        }
    };
    let rows = computed(move || {
        if filtering() {
            return ed.find.ids.get();
        }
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
                        .mx(px(8.))
                        .my(px(8.))
                        .px(px(8.))
                        .gap(px(8.))
                        .h(px(24.))
                        .rounded(px(5.))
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
                            .value(move || query.get())
                            .on_submit(move |_: &str| navigate(true))
                            .placeholder(tr("Search layers"))
                            .h(px(24.))
                            .px(px(8.))
                            .rounded(px(5.))
                            .bg(rgb(tone(GRAY)))
                            .text_size(px(11.))
                            .on_change(move |s: &str| {
                                cursor.set(None);
                                query.set(s.into());
                            })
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
                            scope.set(Scope::Both);
                            replace.set(false);
                            replacement.set(String::new());
                            cursor.set(None);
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
            move || search.get(),
            move || {
                row().px(px(12.)).pb(px(8.)).gap(px(2.)).children(
                    [
                        (Scope::Both, "All"),
                        (Scope::Names, "Name"),
                        (Scope::Text, "Text content"),
                    ]
                    .into_iter()
                    .map(move |(target, title)| {
                        button()
                            .test_id(&format!("Find in {title}"))
                            .h(px(24.))
                            .flex_1()
                            .rounded(px(5.))
                            .bg(move || rgb(tone(if scope.get() == target { GRAY } else { PAPER })))
                            .on_press(move || {
                                cursor.set(None);
                                scope.set(target);
                            })
                            .child(label(title).text_color(move || {
                                rgb(tone(if scope.get() == target { INK } else { MUTED }))
                            }))
                    }),
                )
            },
        ))
        .child(when(
            move || search.get() && replace.get() && find::writable(ed),
            move || {
                view()
                    .px(px(12.))
                    .pb(px(8.))
                    .gap(px(6.))
                    .child(
                        input()
                            .test_id("Replacement")
                            .on_submit(move |_: &str| apply(false))
                            .value(move || replacement.get())
                            .w_full()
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
                        row()
                            .gap(px(6.))
                            .child(
                                button()
                                    .flex_1()
                                    .test_id("Replace match")
                                    .tooltip(tip("Replace match"))
                                    .h(px(24.))
                                    .px(px(6.))
                                    .child(label("Replace"))
                                    .on_press(move || apply(false)),
                            )
                            .child(
                                button()
                                    .flex_1()
                                    .test_id("Replace all")
                                    .tooltip(tip("Replace all"))
                                    .h(px(24.))
                                    .px(px(6.))
                                    .rounded(px(5.))
                                    .bg(rgb(tone(GRAY)))
                                    .child(label("Replace all"))
                                    .on_press(move || apply(true)),
                            ),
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
                                .unwrap_or_else(|| {
                                    menu::delivery::status(ed, &l)
                                        .map(|s| tr(&s.name).to_owned())
                                        .unwrap_or_default()
                                });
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
                                    ed.ui
                                        .inspect
                                        .tab
                                        .set(crate::interface::menu::InspectTab::Properties);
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
                                            text(l.name.clone())
                                                .number_of_lines(1)
                                                .text_size(px(11.))
                                                .text_color(rgb(tone(INK))),
                                        )
                                        .child(
                                            row()
                                                .gap(px(4.))
                                                .child(icon(
                                                    glyph!("clock"),
                                                    12.,
                                                    menu::delivery::status(ed, &l)
                                                        .map_or(MUTED, |s| s.color),
                                                ))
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
                        text(move || {
                            if !filtering() {
                                return rows.with(Vec::len).to_string();
                            }
                            results.with(|r| {
                                if r.len == 0 {
                                    return tr("No results").to_owned();
                                }
                                if let Some(i) = current.get() {
                                    return format!("{} / {}", i + 1, r.len);
                                }
                                r.len.to_string()
                            })
                        })
                        .text_size(px(11.))
                        .ml(px(6.))
                        .text_color(rgb(tone(MUTED)))
                    },
                ))
                .child(spacer())
                .child(when(
                    move || search.get() && filtering(),
                    move || {
                        row()
                            .child(
                                button()
                                    .test_id("Select search results")
                                    .tooltip(tip("Select matching layers"))
                                    .h(px(24.))
                                    .w(px(24.))
                                    .child(icon(glyph!("squares-selected"), 16., INK))
                                    .on_press(move || {
                                        let ids = ed.find.ids.get();
                                        if !ids.is_empty() {
                                            cursor.set(None);
                                            ed.select(ids);
                                        }
                                    }),
                            )
                            .children(
                                [(false, "Previous result"), (true, "Next result")]
                                    .into_iter()
                                    .map(move |(forward, title)| {
                                        button()
                                            .test_id(title)
                                            .tooltip(tip(title))
                                            .h(px(24.))
                                            .w(px(24.))
                                            .on_press(move || navigate(forward))
                                            .child(
                                                icon(glyph!("chevron-down"), 14., INK)
                                                    .rotate(deg(if forward { 0. } else { 180. })),
                                            )
                                    }),
                            )
                    },
                ))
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
                move || filtering() || rows.with(Vec::len) > 48,
                move || {
                    // Keep hit testing and shift-selection on the whole tree. Recycled
                    // cells must release old rename, hover, and drag handlers by ID.
                    use ui::element::ListLayout;
                    let viewport = ui::element::element_ref();
                    ui::element::effect(move || {
                        if let Some(pos) = current.get() {
                            viewport.scroll_to_index(
                                pos as u32,
                                ui::geometry::Percentage(0.5),
                                px(0.),
                                false,
                            );
                        } else if filtering() {
                            // Reset stale offsets when a different query has no selected hit.
                            ed.find.ids.with(|_| ());
                            viewport.scroll_to_offset(px(0.), false);
                        }
                    });
                    ui::element::list(
                        move || {
                            if querying() {
                                results.with(|r| r.len)
                            } else {
                                rows.with(Vec::len)
                            }
                        },
                        move |at| {
                            let identity = computed(move || {
                                if querying() {
                                    return None;
                                }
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
                                if querying() {
                                    let pos = at.index();
                                    let preview = results.with(|r| {
                                        pattern.with(|p| {
                                            ed.layers.with(|ls| {
                                                let hit = r.hit(pos, ls, p.0.as_ref()?)?;
                                                Some((hit.text, hit.excerpt(ls.get(hit.id)?)?))
                                            })
                                        })
                                    });
                                    let Some((is_text, (before, matched, after))) = preview else {
                                        return view();
                                    };
                                    return match_row(
                                        pos, is_text, before, matched, after, current, open_row,
                                    );
                                }
                                identity.get().map_or_else(view, |(id, depth)| {
                                    layer(ed, id, expanded, depth, false, index, rows)
                                })
                            })
                        },
                    )
                    .element_ref(&viewport)
                    .test_id("Layer viewport")
                    .flex_1()
                    .estimated_item_size(px(interaction::ROW_HEIGHT))
                    .content_padding_x(px(8.))
                    .key_at(move |pos| {
                        if querying() {
                            (true, Some(pos))
                        } else {
                            (false, rows.with(|list| list.get(pos).copied()))
                        }
                    })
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
                                            // Find and Replace share the same occurrence list.
                                            // Keep the selected range within a repeated layer name.
                                            if n >= 2 {
                                                cursor.set(None);
                                            }
                                            match n {
                                                1 if !find::writable(ed) => {
                                                    ed.notify("Read-only preview")
                                                }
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

fn match_row(
    pos: usize,
    is_text: bool,
    before: String,
    matched: String,
    after: String,
    current: ui::element::Memo<Option<usize>>,
    open: impl Fn(usize) + 'static,
) -> View {
    let active = move || current.get() == Some(pos);
    row()
        .test_id(&format!("Find result {pos}"))
        .h(px(interaction::ROW_HEIGHT))
        .px(px(6.))
        .gap(px(6.))
        .rounded(px(5.))
        .overflow_hidden()
        .bg(move || rgb(tone(if active() { SELECT } else { PAPER })))
        .hover(|s| s.bg(rgb(tone(GRAY))))
        .on_press(move || open(pos))
        .child(
            label(if is_text { "Text content" } else { "Name" })
                .text_size(px(10.))
                .text_color(rgb(tone(MUTED))),
        )
        .child(
            row()
                .flex_1()
                .overflow_hidden()
                .child(
                    text(before)
                        .text_size(px(11.))
                        .number_of_lines(1)
                        .text_color(rgb(tone(INK))),
                )
                .child(
                    view()
                        .rounded(px(3.))
                        .px(px(1.))
                        .bg(move || rgb(if active() { BLUE } else { 0xffdf89 }))
                        .child(
                            text(matched)
                                .number_of_lines(1)
                                .text_size(px(11.))
                                .text_color(move || rgb(if active() { PAPER } else { 0x362500 })),
                        ),
                )
                .child(
                    text(after)
                        .number_of_lines(1)
                        .text_size(px(11.))
                        .text_color(rgb(tone(INK))),
                ),
        )
}
