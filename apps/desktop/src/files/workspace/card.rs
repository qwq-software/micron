use super::*;

pub(super) fn card(
    ed: Editor,
    c: &Card,
    list: bool,
    refresh: Signal<u32>,
    sel: Selection,
    index: usize,
) -> View {
    let (trash, active, recover, open, star, restore, path) = {
        let path = c.path.clone();
        let star = path.with_extension("star");
        let trash = path.extension().unwrap() == "trash";
        let active = ed.workspace_path.get().as_ref() == Some(&path);
        let file = path.clone();
        let backup = path.with_extension("previous");
        let recover = move || match project::read_copy(&backup) {
            Ok((mut doc, bytes)) => {
                doc.title = format!("{} · {}", doc.title, tr("Recovered"));
                let recovered = root(ed).and_then(|dir| {
                    let data = project::archive::history::carry(
                        project::archive::encode(&doc).ok()?,
                        Some(&bytes),
                        || Ok(vec![]),
                        None,
                    )
                    .ok()?;
                    save_import(&dir, &doc, Some(&data)).ok()
                });
                if let Some(path) = recovered {
                    load(ed, doc, Some(path))
                } else {
                    ed.popup.set("Could not save local draft")
                }
            }
            Err(reason) => ed.popup.set(reason),
        };
        let open = move |e: &PressEvent| {
            if sel.intercept(index, e) {
                return;
            }
            if trash {
                sel.toggle(index, false);
                return;
            }
            if active {
                ed.popup.set("");
                return;
            }
            match project::read_checked(&file) {
                Ok(doc) => load(ed, doc, Some(file.clone())),
                Err(reason) => ed.popup.set(reason),
            }
        };
        let restore = path.clone();
        (trash, active, recover, open, star, restore, path)
    };

    let preview = center()
        .bg(rgb(tone(GRAY)))
        .w(px(if list { 80. } else { 288. }))
        .h(px(if list { 52. } else { 162. }))
        .on_press(open.clone());

    let preview = if let Some(png) = &c.png {
        preview.child(
            ui::element::image(png.clone())
                .object_fit(ui::ResizeMode::Contain)
                .w(px(if list { 66. } else { 258. }))
                .h(px(if list { 42. } else { 142. })),
        )
    } else {
        preview.child(icon(glyph!("file"), 24., MUTED))
    };

    let title = c.title.clone();

    let columns = list && window().width.0 >= 1040.;
    let favorite = c.star;
    let starred = favorite.get();
    let update = move |ok: bool| {
        if ok {
            refresh.update(|n| *n += 1)
        } else {
            ed.popup.set("Could not update draft")
        }
    };
    view()
        .border_1()
        .border_color(move || {
            rgb(if sel.ids.with(|v| v.contains(&index)) {
                BLUE
            } else {
                tone(LINE)
            })
        })
        .rounded(px(12.))
        .overflow_hidden()
        .when(list, |v| {
            v.flex_row()
                .w_full()
                .rounded(px(4.))
                .hover(|s| s.bg(rgb(tone(GRAY))))
        })
        .when(!list, |v| v.w(px(290.)))
        .child(if columns {
            center()
                .w(px(32.))
                .child(icon(glyph!("file"), 16., BLUE))
                .on_press(open.clone())
        } else {
            preview
        })
        .child(
            row()
                .when(list, |v| v.flex_1())
                .h(px(56.))
                .px(px(12.))
                .gap(px(8.))
                .child(sel.check(index))
                .child(
                    view()
                        .flex_1()
                        .gap(px(3.))
                        .test_id(&format!("project-{}", c.title))
                        .on_press(open)
                        .child(
                            text(c.title.clone())
                                .text_color(rgb(tone(INK)))
                                .number_of_lines(1)
                                .text_size(px(12.))
                                .font_weight(FontWeight::MEDIUM),
                        )
                        .when(!columns || c.problem.is_some(), |v| {
                            v.child(
                                text(c.problem.map_or_else(
                                    || relative_time(c.modified),
                                    |msg| tr(msg).to_string(),
                                ))
                                .text_size(px(11.))
                                .text_color(rgb(tone(MUTED))),
                            )
                        }),
                )
                .when(columns, |v| {
                    v.child(
                        text(relative_time(c.modified))
                            .w(px(132.))
                            .text_size(px(11.))
                            .text_color(rgb(tone(INK))),
                    )
                    .child(
                        text(c.created.map_or_else(|| "—".to_owned(), relative_time))
                            .w(px(132.))
                            .text_size(px(11.))
                            .text_color(rgb(tone(INK))),
                    )
                    .child(view().w(px(76.)).when(active, |v| {
                        v.child(
                            center()
                                .w(px(24.))
                                .h(px(24.))
                                .rounded(px(12.))
                                .bg(rgb(0xffcd29))
                                .child(ed.settings.avatar()),
                        )
                    }))
                })
                .child(
                    row()
                        .gap(px(8.))
                        .when(columns, |v| v.w(px(108.)).justify_end())
                        .when(!trash && c.backup, |v| {
                            v.child(action(
                                "Recover previous save",
                                glyph!("rotate-clockwise"),
                                c.problem.is_some(),
                                recover,
                            ))
                        })
                        .when(!trash, |v| {
                            v.child(
                                button()
                                    .w(px(28.))
                                    .h(px(28.))
                                    .test_id("Star project")
                                    .on_press(move || {
                                        let ok = if starred {
                                            fs::remove_file(&star).is_ok()
                                        } else {
                                            fs::File::create_new(&star).is_ok()
                                        };
                                        if ok {
                                            sel.clear();
                                            favorite.set(!starred)
                                        } else {
                                            update(false)
                                        }
                                    })
                                    .child(icon(
                                        if starred {
                                            glyph!("star-filled")
                                        } else {
                                            glyph!("star")
                                        },
                                        16.,
                                        if starred { 0xffbf00 } else { INK },
                                    )),
                            )
                        })
                        .when(trash, |v| {
                            v.child(action(
                                "Restore project",
                                glyph!("rotate-clockwise"),
                                false,
                                move || {
                                    sel.clear();

                                    update(restore_file(&restore).is_ok())
                                },
                            ))
                        })
                        .child(action(
                            if trash {
                                "Delete permanently"
                            } else {
                                "Move to trash"
                            },
                            glyph!("trash"),
                            false,
                            move || {
                                ed.ui
                                    .deleting
                                    .set(Some(vec![(path.clone(), title.clone())]))
                            },
                        ))
                        .when(active && !columns, |v| {
                            v.child(
                                center()
                                    .w(px(24.))
                                    .h(px(24.))
                                    .rounded(px(12.))
                                    .bg(rgb(0xffcd29))
                                    .child(ed.settings.avatar()),
                            )
                        }),
                ),
        )
}
