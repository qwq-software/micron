use super::*;

fn remove(path: &Path) -> std::io::Result<()> {
    if path.extension().is_some_and(|e| e == "trash") {
        fs::remove_file(path)?;
        let _ = fs::remove_file(path.with_extension("star"));
        let _ = fs::remove_file(path.with_extension("previous"));
        Ok(())
    } else {
        let to = path.with_extension("trash");
        if to.exists() {
            return Err(std::io::ErrorKind::AlreadyExists.into());
        }
        fs::rename(path, to)
    }
}
pub(super) fn confirm_delete(ed: Editor, refresh: Signal<u32>) -> View {
    let Some(files) = ed.ui.deleting.get() else {
        return view();
    };
    let Some((file, name)) = files.first() else {
        return view();
    };
    let count = files.len();
    let name = name.clone();
    let permanent = file.extension().is_some_and(|e| e == "trash");
    let cancel = move || ed.ui.deleting.set(None);
    let failed = signal(false);
    let pending = signal(files.clone());
    let title = if count > 1 {
        if permanent {
            "Permanently delete files"
        } else {
            "Move files to trash?"
        }
    } else if permanent {
        "Permanently delete file"
    } else {
        "Move file to trash?"
    };
    let action = if permanent {
        "Permanently delete"
    } else {
        "Move to trash"
    };
    // Keep the irreversible-action warning visible even for very long titles.
    let name = if name.chars().count() > 48 {
        format!("{}…", name.chars().take(47).collect::<String>())
    } else {
        name
    };
    let message = if count > 1 {
        let warning = tr(if permanent {
            "You won't be able to restore it."
        } else {
            "You can restore it from Trash."
        });
        format!(
            "{} {warning}",
            locale::with_value("{} projects selected.", count)
        )
    } else {
        format!(
            "{} {}. {}",
            tr(if permanent {
                "You're about to permanently delete the file"
            } else {
                "You're about to move this file to trash:"
            }),
            name,
            tr(if permanent {
                "You won't be able to restore it."
            } else {
                "You can restore it from Trash."
            })
        )
    };
    center()
        .absolute()
        .w_full()
        .h_full()
        .bg(rgba(0x00000073))
        .test_id("Delete dialog")
        .child(view().absolute().w_full().h_full().on_press(cancel))
        .child(
            view()
                .w(px(320.))
                .rounded(px(16.))
                .shadow_xs()
                .bg(rgb(tone(PAPER)))
                .on_press(|| {})
                .child(
                    row()
                        .h(px(40.))
                        .pl(px(16.))
                        .pr(px(8.))
                        .child(bold(title))
                        .child(spacer())
                        .child(action_close(cancel)),
                )
                .child(divider())
                .child(
                    text(message)
                        .text_color(rgb(tone(INK)))
                        .text_size(px(11.))
                        .line_height(ui::LineHeight::Points(px(16.)))
                        .number_of_lines(5)
                        .px(px(16.))
                        .py(px(10.)),
                )
                .child(when(
                    move || failed.get(),
                    move || {
                        label("Could not delete file")
                            .text_color(rgb(0xd93025))
                            .px(px(16.))
                    },
                ))
                .child(divider())
                .child(
                    row()
                        .h(px(40.))
                        .px(px(8.))
                        .gap(px(8.))
                        .child(spacer())
                        .child(
                            button()
                                .test_id("Cancel delete")
                                .rounded(px(6.))
                                .h(px(24.))
                                .px(px(8.))
                                .border_1()
                                .border_color(rgb(tone(LINE)))
                                .on_press(cancel)
                                .child(label("Cancel")),
                        )
                        .child(
                            button()
                                .test_id("Confirm delete")
                                .rounded(px(6.))
                                .h(px(24.))
                                .px(px(8.))
                                .bg(rgb(0xf24822))
                                .hover(|s| s.bg(rgb(0xd93712)))
                                .on_press(move || {
                                    let mut errors = vec![];
                                    let mut active = false;
                                    for (path, title) in &pending.get() {
                                        if remove(path).is_err() {
                                            errors.push((path.clone(), title.clone()));
                                        } else if ed.workspace_path.get().as_ref() == Some(path) {
                                            active = true
                                        }
                                    }
                                    batch(|| {
                                        ed.ui.selected_projects.set(vec![]);
                                        if active {
                                            create(ed);
                                            ed.popup.set("Projects")
                                        }
                                        refresh.update(|v| *v += 1);
                                        if errors.is_empty() {
                                            cancel()
                                        } else {
                                            pending.set(errors);
                                            failed.set(true);
                                        }
                                    })
                                })
                                .child(label(action).text_color(rgb(PAPER))),
                        ),
                ),
        )
}
fn action_close(cancel: impl Fn() + 'static) -> View {
    button()
        .test_id("Close delete")
        .w(px(24.))
        .h(px(24.))
        .on_press(cancel)
        .child(icon(glyph!("x"), 16., INK))
}
