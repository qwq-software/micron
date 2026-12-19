use super::*;

pub(super) fn name(id: u64) -> String {
    format!("{} {id}", tr("Version"))
}
fn date(time: u64) -> String {
    let Some(t) = i64::try_from(time)
        .ok()
        .and_then(|s| chrono::DateTime::from_timestamp(s, 0))
    else {
        return String::new();
    };

    {
        t.with_timezone(&chrono::Local)
            .format("%Y-%m-%d  %H:%M")
            .to_string()
    }
}
fn record(ed: Editor, id: u64, entry: Entry) -> View {
    let original = entry.clone();
    let time = date(entry.time);
    let title = if !entry.title.is_empty() {
        entry.title
    } else if entry.automatic {
        time.clone()
    } else {
        name(id)
    };
    let who = if entry.author.is_empty() {
        tr("Local user").to_string()
    } else {
        entry.author
    };
    let detail = if entry.automatic && original.title.is_empty() {
        who
    } else {
        format!("{who} · {time}")
    };
    row()
        .child(
            button()
                .test_id(&format!("version-{id}"))
                .flex_1()
                .h(px(if entry.description.is_empty() {
                    52.
                } else {
                    70.
                }))
                .pl(px(36.))
                .pr(px(6.))
                .on_press(move || request(ed, Some(id), false))
                .child(
                    view()
                        .w_full()
                        .gap(px(4.))
                        .child(
                            text(title)
                                .text_size(px(12.))
                                .font_family("Inter")
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(rgb(tone(INK)))
                                .number_of_lines(1),
                        )
                        .when(!entry.description.is_empty(), |v| {
                            v.child(
                                text(entry.description)
                                    .text_size(px(11.))
                                    .text_color(rgb(tone(MUTED)))
                                    .number_of_lines(1),
                            )
                        })
                        .when(entry.time > 0, |v| {
                            v.child(
                                row()
                                    .gap(px(5.))
                                    .child(
                                        center()
                                            .w(px(14.))
                                            .h(px(14.))
                                            .rounded(px(7.))
                                            .bg(rgb(0x687897))
                                            .child(icon(glyph!("history-user"), 12., PAPER)),
                                    )
                                    .child(
                                        text(detail)
                                            .flex_1()
                                            .text_size(px(10.))
                                            .number_of_lines(1)
                                            .text_color(rgb(tone(MUTED))),
                                    ),
                            )
                        }),
                ),
        )
        .child(
            button()
                .test_id(&format!("edit-version-{id}"))
                .w(px(24.))
                .h(px(28.))
                .on_press(move || {
                    let state = ed.ui.versions;
                    if !state.busy.get() {
                        batch(|| {
                            state.title.set(original.title.clone());
                            state.description.set(original.description.clone());
                            state.editing.set(Some((id, original.clone())));
                            ed.popup.set("Version form");
                        })
                    }
                })
                .child(icon(glyph!("ink-pencil"), 14., MUTED)),
        )
}
fn timeline(ed: Editor, list: Vec<(u64, Entry)>) -> View {
    let mut body = view()
        .child(
            view()
                .absolute()
                .left(px(13.))
                .top(px(12.))
                .bottom(px(0.))
                .w(px(1.))
                .bg(rgb(tone(LINE))),
        )
        .child(
            row()
                .h(px(32.))
                .gap(px(10.))
                .child(
                    center()
                        .w(px(26.))
                        .h(px(26.))
                        .rounded(px(13.))
                        .bg(rgb(BLUE))
                        .child(icon(glyph!("circle"), 16., PAPER)),
                )
                .child(bold("Latest").text_color(rgb(BLUE))),
        );
    if list.is_empty() {
        return body.child(
            center()
                .h(px(64.))
                .child(label("No saved versions").text_color(rgb(tone(MUTED)))),
        );
    }
    let mut rows = list.into_iter().peekable();
    while let Some((id, entry)) = rows.next() {
        if !entry.automatic || !entry.title.is_empty() {
            body = body.child(record(ed, id, entry));
            continue;
        }
        let mut group = vec![(id, entry)];
        while let Some(r) = rows.next_if(|(_, e)| e.automatic && e.title.is_empty()) {
            group.push(r);
        }
        let open = signal(false);
        body = body
            .child(
                row()
                    .h(px(36.))
                    .gap(px(10.))
                    .test_id(&format!("autosaves-{id}"))
                    .on_press(move || open.update(|v| *v = !*v))
                    .child(
                        center()
                            .w(px(26.))
                            .h(px(26.))
                            .rounded(px(13.))
                            .bg(rgb(tone(GRAY)))
                            .child(dynamic(move || {
                                icon(
                                    if open.get() {
                                        glyph!("chevron-down")
                                    } else {
                                        glyph!("chevron-right")
                                    },
                                    13.,
                                    INK,
                                )
                            })),
                    )
                    .child(
                        text(format!(
                            "{} {}",
                            group.len(),
                            tr(if group.len() == 1 {
                                "autosave version"
                            } else {
                                "autosave versions"
                            })
                        ))
                        .text_size(px(11.))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(rgb(tone(INK))),
                    ),
            )
            .child(when(
                move || open.get(),
                move || view().children(group.iter().map(|(id, e)| record(ed, *id, e.clone()))),
            ));
    }
    body
}
pub(crate) fn panel(ed: Editor) -> View {
    let state = ed.ui.versions;
    let manual = state.manual;
    let limit = signal(30usize);
    let records = computed(move || {
        state.refresh.get();
        Store::current(ed)
            .map(|s| s.timeline())
            .transpose()
            .map(Option::unwrap_or_default)
            .map_err(|_| ())
    });
    view()
        .flex_1()
        .child(
            row()
                .h(px(44.))
                .px(px(12.))
                .gap(px(4.))
                .child(bold("Version history"))
                .child(spacer())
                .child(
                    button()
                        .test_id("Version filters")
                        .w(px(26.))
                        .h(px(26.))
                        .bg(move || {
                            rgb(tone(if manual.get() || state.mine.get() {
                                SELECT
                            } else {
                                PAPER
                            }))
                        })
                        .on_press(move || ed.popup.set("Version filters"))
                        .child(icon(glyph!("comment-filter"), 16., INK)),
                )
                .child(
                    button()
                        .test_id("Add version")
                        .w(px(26.))
                        .h(px(26.))
                        .opacity(move || if state.busy.get() { 0.4_f32 } else { 1. })
                        .on_press(move || save(ed))
                        .child(icon(glyph!("plus"), 16., INK)),
                )
                .child(
                    button()
                        .test_id("Close history")
                        .w(px(26.))
                        .h(px(26.))
                        .on_press(move || state.hide())
                        .child(icon(glyph!("x"), 16., INK)),
                ),
        )
        .child(divider())
        .child(when(
            move || state.failed.get(),
            || view().p(px(12.)).child(label("Could not save version")),
        ))
        .child(scroll().flex_1().child(dynamic(move || {
            let Ok(mut list) = records.get() else {
                return view().p(px(12.)).child(label("Version unavailable"));
            };
            if manual.get() {
                list.retain(|(_, e)| !e.automatic || !e.title.is_empty());
            }
            if state.mine.get() {
                let author = "Local";
                list.retain(|(_, e)| !e.author.is_empty() && e.author == author);
            }
            let more = list.len() > limit.get();
            list.truncate(limit.get());
            timeline(ed, list).mx(px(12.)).when(more, |v| {
                v.child(
                    button()
                        .h(px(28.))
                        .on_press(move || limit.update(|n| *n += 30))
                        .child(label("Show older").text_color(rgb(BLUE))),
                )
            })
        })))
}
