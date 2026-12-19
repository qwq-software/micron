use super::*;
use document::DevUpdate;

pub(crate) fn eligible(l: &Layer) -> bool {
    l.component || l.instance || l.kind == 5 || (l.kind == 1 && !l.is_group)
}

fn writable(ed: Editor, i: usize) -> bool {
    ed.selected.get() == Some(i)
        && ed.others.with(Vec::is_empty)
        && ed
            .layers
            .with(|ls| ls.get(i).is_some_and(|l| eligible(l) && !l.locked))
        && !ed.ancestors_match(i, |_, p| p.locked)
}

pub(super) fn green() -> u32 {
    if theme::is_dark() { 0x66dba6 } else { 0x007a4e }
}

pub(crate) fn status(l: &Layer) -> &'static str {
    if l.dev_updates.last().is_some_and(|u| u.completed) {
        "Completed"
    } else {
        "Ready for dev"
    }
}

// Compare only when opening or confirming handoff, never while dragging.
// Keep the working buffer bounded by the largest individual layer.
fn fingerprint(ed: Editor, i: usize) -> [u8; 32] {
    let mut hash = [0; 32];
    let mut bytes = Vec::new();
    for id in ed.branch_of(vec![i]) {
        let mut layer = ed.get(id);
        layer.ready_for_dev = false;
        layer.dev_updates.clear();
        layer.locked = false;
        bytes.clear();
        bytes.extend_from_slice(&hash);
        if serde_json::to_writer(&mut bytes, &layer).is_ok() {
            hash = micron_project::digest(&bytes);
        }
    }
    hash
}

fn apply(ed: Editor, i: usize, completed: Option<bool>, note: String) {
    if !writable(ed, i) {
        return;
    }
    let update = completed.map(|completed| DevUpdate {
        completed,
        note: note.trim().to_owned(),
        time: comments::now(),
        revision: fingerprint(ed, i),
    });
    ed.checkpoint();
    ed.layers.update(|ls| {
        let layer = &mut ls[i];
        layer.ready_for_dev = update.is_some();
        if let Some(update) = update {
            layer.dev_updates.push(update)
        } else {
            layer.dev_updates.clear()
        }
    });
    if completed.is_none() && ed.ui.inspect.focus.get() == Some(i) {
        ed.ui.inspect.focus.set(None);
    }
    ed.dismiss_popup()
}

pub(crate) fn button_for(ed: Editor, i: usize) -> AnyElement {
    dynamic(move || {
        let Some((ready, title)) = ed.layers.with(|ls| {
            ls.get(i).filter(|l| eligible(l)).map(|l| {
                (
                    l.ready_for_dev,
                    if l.ready_for_dev {
                        status(l)
                    } else {
                        "Mark as ready for dev"
                    },
                )
            })
        }) else {
            return view();
        };
        if ed.motion.mode.get() == 3 {
            let badge = button()
                .test_id("Ready for dev")
                .tooltip(tip(title))
                .w(px(24.))
                .h(px(24.))
                .when(ready, |v| {
                    v.bg(rgb(if theme::is_dark() { 0x174632 } else { 0xd9efe3 }))
                })
                .child(icon(
                    glyph!("code"),
                    16.,
                    if ready { green() } else { MUTED },
                ));
            return if !ready && !writable(ed, i) {
                badge.opacity(0.6)
            } else {
                badge.on_press(move || ed.popup.set("Dev status"))
            };
        }
        let color = if ready { green() } else { INK };
        let control = button()
            .flex_row()
            .gap(px(6.))
            .px(px(8.))
            .h(px(28.))
            .test_id("Ready for dev")
            .child(icon(
                if ready {
                    glyph!("check")
                } else {
                    glyph!("code")
                },
                16.,
                color,
            ))
            .child(bold(title).text_color(rgb(tone(color))));
        if !ready && !writable(ed, i) {
            return control.opacity(0.6);
        }
        control
            .child(icon(glyph!("chevron-right"), 12., MUTED).rotate(deg(90.)))
            .on_press(move || ed.popup.set("Dev status"))
    })
}

fn modal(ed: Editor, title: &'static str, width: f32) -> View {
    center()
        .absolute()
        .size_full()
        .bg(rgb(0x000000).opacity(0.14))
        .child(
            view()
                .w(px(width.min(window().width.0 - 24.)))
                .rounded(px(12.))
                .bg(rgb(tone(PAPER)))
                .shadow_md()
                .child(
                    row()
                        .h(px(44.))
                        .pl(px(16.))
                        .pr(px(8.))
                        .child(bold(title))
                        .child(spacer())
                        .child(
                            button()
                                .test_id("Close handoff")
                                .w(px(28.))
                                .h(px(28.))
                                .on_press(move || ed.dismiss_popup())
                                .child(icon(glyph!("x"), 16., INK)),
                        ),
                )
                .child(divider())
                .child(if title == "Dev status" {
                    status_form(ed)
                } else {
                    browser(ed)
                }),
        )
}

pub(super) fn dialog(ed: Editor, list: bool) -> View {
    if list {
        modal(ed, "Ready for dev", 540.)
    } else {
        modal(ed, "Dev status", 360.)
    }
}

fn status_form(ed: Editor) -> View {
    let Some(i) = ed.selected.get() else {
        return view();
    };
    let layer = ed.get(i);
    let ready = layer.ready_for_dev;
    let completed = ready && status(&layer) == "Completed";
    let note = signal(String::new());
    let mut form = view().p(px(16.)).gap(px(10.)).child(
        text(layer.name.clone())
            .number_of_lines(1)
            .text_size(px(13.))
            .text_color(rgb(tone(INK))),
    );
    if let Some(last) = layer.dev_updates.last() {
        if last.revision != fingerprint(ed, i) {
            form = form.child(
                bold("Changed")
                    .test_id("Changed design")
                    .text_color(rgb(tone(BLUE))),
            );
        }
        form = form.child(
            scroll()
                .h(px((layer.dev_updates.len() * 48).min(144) as f32))
                .child(
                    view()
                        .gap(px(8.))
                        .children(layer.dev_updates.iter().rev().map(|u| {
                            view()
                                .gap(px(3.))
                                .child(
                                    row()
                                        .child(
                                            bold(if u.completed {
                                                "Completed"
                                            } else {
                                                "Ready for dev"
                                            })
                                            .text_color(rgb(green())),
                                        )
                                        .child(spacer())
                                        .child(
                                            text(comments::relative_time(u.time))
                                                .text_size(px(11.))
                                                .text_color(rgb(tone(MUTED))),
                                        ),
                                )
                                .child(
                                    text(u.note.clone())
                                        .text_size(px(11.))
                                        .text_color(rgb(tone(INK))),
                                )
                        })),
                ),
        );
    }
    if ready && ed.motion.mode.get() == 3 {
        form = form.child(item("Show in focus view", move || focus(ed, i)).test_id("Focus design"));
    }
    if !writable(ed, i) {
        return form;
    }
    let title = if !ready || completed {
        "Mark as ready for dev"
    } else {
        "Update"
    };
    form.child(
        input()
            .test_id("Dev note")
            .multiline(true)
            .h(px(64.))
            .p(px(8.))
            .rounded(px(6.))
            .bg(rgb(tone(GRAY)))
            .text_color(rgb(tone(INK)))
            .text_size(px(12.))
            .placeholder(tr("Add a note"))
            .on_change(move |s: &str| note.set(s.to_owned())),
    )
    .child(
        row()
            .gap(px(6.))
            .when(ready, |v| {
                v.child(
                    button()
                        .test_id("Remove dev status")
                        .tooltip(tip("Remove dev status"))
                        .w(px(28.))
                        .h(px(28.))
                        .child(icon(glyph!("trash"), 16., INK))
                        .on_press(move || apply(ed, i, None, String::new())),
                )
            })
            .child(spacer())
            .when(ready, |v| {
                v.child(
                    button()
                        .test_id("Complete design")
                        .px(px(8.))
                        .h(px(28.))
                        .child(label(if completed {
                            "Update"
                        } else {
                            "Mark as completed"
                        }))
                        .on_press(move || apply(ed, i, Some(true), note.get())),
                )
            })
            .child(
                primary_button()
                    .test_id("Confirm ready")
                    .px(px(10.))
                    .h(px(28.))
                    .child(bold(title).text_color(rgb(PAPER)))
                    .on_press(move || apply(ed, i, Some(false), note.get())),
            ),
    )
}

fn focus(ed: Editor, i: usize) {
    ed.dismiss_popup();
    ed.switch(ed.get(i).page);
    ed.reveal_layer(i);
    ed.focus(i);
    ed.fit(false);
    ed.ui.inspect.plugins.set(false);
    ed.ui.inspect.focus.set(Some(i));
}

fn browser(ed: Editor) -> View {
    let filter = signal(0usize);
    let order = signal(0usize);
    let mut tabs = row().gap(px(4.));
    for (k, name) in ["All", "Ready for dev", "Completed"]
        .into_iter()
        .enumerate()
    {
        tabs = tabs.child(
            button()
                .h(px(26.))
                .px(px(8.))
                .test_id(&format!("status-filter-{k}"))
                .bg(move || rgb(tone(if filter.get() == k { GRAY } else { PAPER })))
                .on_press(move || filter.set(k))
                .child(label(name)),
        );
    }
    view()
        .p(px(12.))
        .gap(px(8.))
        .child(
            tabs.child(spacer()).child(
                button()
                    .test_id("Sort handoff")
                    .flex_row()
                    .h(px(26.))
                    .px(px(6.))
                    .on_press(move || order.update(|v| *v = (*v + 1) % 3))
                    .child(dynamic(move || {
                        label(["Recent activity", "Pages", "Name"][order.get()])
                    }))
                    .child(icon(glyph!("chevron-right"), 12., MUTED).rotate(deg(90.))),
            ),
        )
        .child(
            scroll()
                .h(px((window().height.0 - 180.).clamp(80., 360.)))
                .child(dynamic(move || {
                    let mut ids = marked(ed);
                    let k = filter.get();
                    let sort = order.get();
                    ed.layers.with(|ls| {
                        ids.retain(|&i| k == 0 || (status(&ls[i]) == "Completed") == (k == 2));
                        match sort {
                            1 => ids.sort_by_key(|&i| ls[i].page),
                            2 => ids.sort_by_cached_key(|&i| ls[i].name.to_lowercase()),
                            _ => ids.sort_by_key(|&i| {
                                std::cmp::Reverse(ls[i].dev_updates.last().map(|u| u.time))
                            }),
                        }
                    });
                    if ids.is_empty() {
                        return center().h(px(64.)).child(label("No results"));
                    }
                    view().children(ids.into_iter().map(move |i| {
                        let l = ed.get(i);
                        let page = ed
                            .pages
                            .with(|p| p.get(l.page).cloned().unwrap_or_default());
                        button()
                            .h(px(54.))
                            .px(px(8.))
                            .flex_row()
                            .gap(px(10.))
                            .test_id(&format!("focus-layer-{i}"))
                            .on_press(move || focus(ed, i))
                            .child(icon(glyph!("code"), 16., green()))
                            .child(
                                view()
                                    .flex_1()
                                    .gap(px(3.))
                                    .child(
                                        text(l.name.clone())
                                            .number_of_lines(1)
                                            .text_size(px(12.))
                                            .text_color(rgb(tone(INK))),
                                    )
                                    .child(
                                        text(page)
                                            .number_of_lines(1)
                                            .text_size(px(11.))
                                            .text_color(rgb(tone(MUTED))),
                                    ),
                            )
                            .child(bold(status(&l)).text_color(rgb(green())))
                    }))
                })),
        )
}

pub(crate) fn marked(ed: Editor) -> Vec<usize> {
    ed.layers.with(|ls| {
        ed.order.with(|ids| {
            ids.iter()
                .copied()
                .filter(|&i| ls.get(i).is_some_and(|l| l.ready_for_dev && eligible(l)))
                .collect()
        })
    })
}
