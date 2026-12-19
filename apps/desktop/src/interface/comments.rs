use crate::*;

pub use crate::document::Message;
pub(crate) fn now() -> u64 {
    (ui::time::unix_ms() / 1000.0) as u64
}
pub(crate) fn relative_time(time: u64) -> String {
    let age = now().saturating_sub(time) / 60;
    match age {
        0 => tr("now").into(),
        1..60 => locale::with_value("{}m ago", age),
        60..1440 => locale::with_value("{}h ago", age / 60),
        _ => locale::with_value("{}d ago", age / 1440),
    }
}
fn byline(m: &Message) -> Text {
    let ago = relative_time(m.time);
    text(format!("{} · {ago}", m.author))
        .number_of_lines(1)
        .font_family("Inter")
        .text_size(px(10.))
        .text_color(rgb(tone(MUTED)))
}
pub use crate::document::Thread;

fn open(ed: Editor, i: usize) {
    let Some(point) = ed.background().comments.get(i).map(|t| t.point) else {
        return;
    };
    ed.choose(6);
    ed.reply_to.set(Some(i));
    ed.camera.set((point.0 as f32, point.1 as f32));
    ed.cursor.set((
        (window().width.0 + ed.left_width() - ed.right_width()) / 2.,
        ed.canvas_height() / 2.,
    ));
    ed.popup.set("New comment")
}

pub fn pins(ed: Editor) -> AnyElement {
    dynamic(move || {
        let v = view()
            .absolute()
            .left(relative(0.5))
            .top(relative(0.5))
            .pointer_events(PointerEvents::BoxNone);
        if !ed.options.comments.get() || ed.preview.get() {
            return v;
        }
        let (x, y) = ed.camera.get();
        let z = ed.zoom_factor();
        v.children(
            ed.background()
                .comments
                .into_iter()
                .enumerate()
                .filter(|(_, t)| !t.resolved)
                .map(move |(i, t)| {
                    let drag = signal((0., 0.));
                    pin()
                        .on_touch(move |e: &ui::TouchEvent| {
                            if let Some(p) = e.points.first() {
                                let a = (p.page.x.0, p.page.y.0);
                                if e.phase == ui::TouchPhase::Start {
                                    drag.set(a)
                                }
                                if e.phase == ui::TouchPhase::End {
                                    let d = drag.get();
                                    let (dx, dy) = (a.0 - d.0, a.1 - d.1);
                                    if dx.abs().max(dy.abs()) > 3. {
                                        ed.set_background(|b| {
                                            let Some(pin) = b.comments.get_mut(i) else {
                                                return;
                                            };
                                            pin.point = (
                                                t.point.0.saturating_add((dx / z).round() as i32),
                                                t.point.1.saturating_add((dy / z).round() as i32),
                                            )
                                        });
                                    }
                                }
                            }
                        })
                        .absolute()
                        .test_id(&format!("comment-pin-{i}"))
                        .left(px((t.point.0 as f32 - x) * z))
                        .top(px((t.point.1 as f32 - y) * z - 32.))
                        .border_1()
                        .border_color(rgb(PAPER))
                        .on_press(move || open(ed, i))
                        .child(
                            text((i + 1).to_string())
                                .text_size(px(11.))
                                .text_color(rgb(PAPER)),
                        )
                }),
        )
    })
}

pub fn composer(ed: Editor, x: f32, y: f32) -> View {
    let reply = ed.reply_to.get();
    let editing = ed.popup.get() == "Edit comment";
    let original = reply.and_then(|i| ed.background().comments.get(i).cloned());
    let start = if editing {
        original
            .as_ref()
            .map(|t| t.message.body.clone())
            .unwrap_or_default()
    } else {
        String::new()
    };
    let draft = signal(start.clone());
    let page = ed.page.get();
    let point = ed.world(x, y);
    let initial = original.as_ref().map(|t| t.message.clone());
    let stale = computed(move || {
        page != ed.page.get()
            || reply.is_some_and(|i| {
                ed.backgrounds.with(|bg| {
                    bg.get(page)
                        .and_then(|b| b.comments.get(i))
                        .map(|t| &t.message)
                        != initial.as_ref()
                })
            })
    });
    let post = move || {
        let body = draft.get().trim().to_owned();
        if body.is_empty()
            || body.len() > 8192
            || stale.get()
            || !matches!(ed.popup.get(), "New comment" | "Edit comment")
        {
            return;
        }
        ed.popup.set("");
        let author = String::from("Local");
        let message = Message {
            body,
            author: if author.trim().is_empty() {
                "You".into()
            } else {
                author
            },
            time: now(),
        };
        ed.set_background(|b| {
            if let Some(i) = reply {
                if let Some(t) = b.comments.get_mut(i) {
                    if editing {
                        t.message.body = message.body;
                        return;
                    }
                    t.replies.push(message);
                    t.resolved = false
                }
            } else {
                b.comments.push(Thread {
                    point,
                    message,
                    replies: vec![],
                    resolved: false,
                })
            }
        });
    };
    let thread = original.is_some() && !editing;
    let width = 296_f32.min((window().width.0 - 16.).max(120.));
    let edge = window().width.0 - ed.right_width();
    let left = if x + 48. + width <= edge {
        x + 48.
    } else {
        x - width - 16.
    };
    let left = left.clamp(8., (edge - width - 8.).max(8.));
    let history_height = (window().height.0 - 96.).clamp(40., 224.);
    let height = if thread { history_height + 78. } else { 40. };
    let top = (y - 36.).clamp(8., (window().height.0 - height - 8.).max(8.));
    let form = row()
        .h(px(40.))
        .border_1()
        .border_color(rgb(tone(PAPER)))
        .rounded(px(12.))
        .when(!thread, |v| v.focus_within(|s| s.border_color(rgb(BLUE))))
        .pl(px(13.))
        .pr(px(6.))
        .gap(px(8.))
        .child(
            input()
                .text_color(rgb(tone(INK)))
                .flex_1()
                .h(px(26.))
                .p(px(0.))
                .auto_focus(true)
                .default_value(start)
                .test_id("Comment text")
                .placeholder(tr(if editing {
                    "Edit comment"
                } else if thread {
                    "Reply"
                } else {
                    "Add a comment"
                }))
                .font_family("Inter")
                .text_size(px(12.))
                .text_color(rgb(tone(INK)))
                .on_change(move |s: &str| draft.set(s.into()))
                .on_submit(move |_: &str| post()),
        )
        .child(dynamic(move || {
            let enabled =
                !stale.get() && draft.with(|s| !s.trim().is_empty() && s.trim().len() <= 8192);
            let send = center().w(px(24.)).h(px(24.)).rounded(px(12.));
            let send = if enabled {
                primary_surface(send).on_press(post)
            } else {
                send.bg(rgb(tone(LINE)))
            };
            send.test_id("Post comment")
                .tooltip(tip("Post comment"))
                .child(icon(
                    glyph!("send-up"),
                    15.,
                    if enabled { PAPER } else { tone(MUTED) },
                ))
        }));
    view()
        .absolute()
        .top(px(0.))
        .left(px(0.))
        .w_full()
        .h_full()
        .pointer_events(PointerEvents::BoxNone)
        .when(reply.is_none(), |v| {
            v.child(pin().absolute().left(px(x)).top(px(y - 32.)).child(icon(
                glyph!("message-circle"),
                18.,
                PAPER,
            )))
        })
        .child(
            view()
                .absolute()
                .left(px(left))
                .top(px(top))
                .w(px(width))
                .rounded(px(12.))
                .shadow_xs()
                .bg(rgb(tone(PAPER)))
                .when(thread, |v| {
                    let t = original.unwrap();
                    v.child(
                        row()
                            .h(px(36.))
                            .pl(px(14.))
                            .pr(px(8.))
                            .child(bold("Comment"))
                            .child(spacer())
                            .child(
                                button()
                                    .w(px(24.))
                                    .h(px(24.))
                                    .on_press(move || ed.popup.set(""))
                                    .child(icon(glyph!("x"), 16., INK)),
                            ),
                    )
                    .child(
                        scroll().max_h(px(history_height)).child(
                            view().px(px(14.)).pb(px(14.)).gap(px(12.)).children(
                                std::iter::once(t.message)
                                    .chain(t.replies)
                                    .map(message_view),
                            ),
                        ),
                    )
                    .child(divider())
                })
                .child(form)
                .child(dynamic(move || {
                    let error = if stale.get() {
                        Some("Thread changed. Reopen it to reply.")
                    } else if draft.with(|s| s.trim().len() > 8192) {
                        Some("Comment exceeds 8192 bytes")
                    } else {
                        None
                    };
                    match error {
                        Some(msg) => view().p(px(8.)).child(label(msg).text_color(rgb(0xd84736))),
                        None => view(),
                    }
                })),
        )
}

fn pin() -> View {
    center()
        .w(px(32.))
        .h(px(32.))
        .rounded(px(16.))
        .rounded_bl(px(2.))
        .bg(rgb(BLUE))
        .shadow_xs()
}

fn message_view(message: Message) -> View {
    let initial = message
        .author
        .chars()
        .next()
        .unwrap_or('Y')
        .to_uppercase()
        .to_string();
    row()
        .items_start()
        .gap(px(8.))
        .child(
            center()
                .w(px(24.))
                .h(px(24.))
                .flex_shrink_0()
                .bg(rgb(0xffcd29))
                .rounded(px(12.))
                .child(
                    text(initial)
                        .font_family("Inter")
                        .text_size(px(11.))
                        .text_color(rgb(tone(INK))),
                ),
        )
        .child(
            view().flex_1().gap(px(4.)).child(byline(&message)).child(
                text(message.body)
                    .font_family("Inter")
                    .text_size(px(11.))
                    .line_height(ui::LineHeight::Points(px(16.)))
                    .text_color(rgb(tone(INK))),
            ),
        )
}

pub fn panel(ed: Editor) -> View {
    let query = signal(String::new());
    let filter = signal(0usize);
    let menu = signal(false);
    let settings = signal(false);
    let search = row()
        .flex_1()
        .rounded(px(5.))
        .bg(rgb(tone(GRAY)))
        .h(px(24.))
        .px(px(6.))
        .gap(px(4.))
        .child(icon(glyph!("search"), 14., MUTED))
        .child(
            input()
                .text_color(rgb(tone(INK)))
                .test_id("Search comments")
                .h(px(22.))
                .p(px(0.))
                .font_family("Inter")
                .text_color(rgb(tone(INK)))
                .flex_1()
                .placeholder(tr("Search"))
                .text_size(px(11.))
                .on_change(move |s: &str| query.set(s.to_lowercase())),
        );
    let bar = row()
        .h(px(40.))
        .px(px(8.))
        .gap(px(8.))
        .child(search)
        .child(
            button()
                .test_id("Filter comments")
                .tooltip(tip("Filter comments"))
                .w(px(24.))
                .h(px(24.))
                .bg(move || {
                    rgb(tone(if menu.get() || filter.get() != 0 {
                        SELECT
                    } else {
                        PAPER
                    }))
                })
                .on_press(move || {
                    settings.set(false);
                    menu.set(!menu.get())
                })
                .child(icon(glyph!("comment-filter"), 18., INK)),
        )
        .child(
            button()
                .w(px(24.))
                .h(px(24.))
                .test_id("Comment settings")
                .tooltip(tip("Comment settings"))
                .bg(move || rgb(tone(if settings.get() { GRAY } else { PAPER })))
                .on_press(move || {
                    menu.set(false);
                    settings.set(!settings.get())
                })
                .child(icon(glyph!("dots"), 18., INK)),
        );
    let filters = when(
        move || menu.get(),
        move || {
            row().px(px(8.)).pb(px(8.)).children(
                ["Open", "Resolved", "All"]
                    .into_iter()
                    .enumerate()
                    .map(move |(k, s)| {
                        button()
                            .p(px(6.))
                            .bg(move || rgb(tone(if filter.get() == k { SELECT } else { PAPER })))
                            .on_press(move || {
                                filter.set(k);
                                menu.set(false)
                            })
                            .child(label(s))
                    }),
            )
        },
    );
    view()
        .flex_1()
        .child(bar)
        .child(when(
            move || settings.get(),
            move || {
                row()
                    .test_id("Toggle comment pins")
                    .tooltip(tip("Toggle comment pins"))
                    .h(px(32.))
                    .px(px(12.))
                    .gap(px(8.))
                    .on_press(move || {
                        ed.options.comments.update(|x| *x = !*x);
                        settings.set(false)
                    })
                    .child(dynamic(move || {
                        icon(
                            if ed.options.comments.get() {
                                glyph!("eye")
                            } else {
                                glyph!("eye-off")
                            },
                            16.,
                            INK,
                        )
                    }))
                    .child(label("Show comment pins"))
            },
        ))
        .child(filters)
        .child(divider())
        .child(
            scroll()
                .flex_1()
                .child(dynamic(move || results(ed, query.get(), filter.get()))),
        )
}

fn results(ed: Editor, q: String, filter: usize) -> View {
    let threads = ed.background().comments;
    let empty = threads.is_empty() && q.is_empty() && filter == 0;
    let hits = threads
        .into_iter()
        .enumerate()
        .filter(|(_, t)| {
            (filter == 2 || t.resolved == (filter == 1))
                && (t.message.author.to_lowercase().contains(&q)
                    || t.message.body.to_lowercase().contains(&q)
                    || t.replies.iter().any(|r| {
                        r.body.to_lowercase().contains(&q) || r.author.to_lowercase().contains(&q)
                    }))
        })
        .collect::<Vec<_>>();
    if hits.is_empty() {
        let hint = if empty {
            "Give feedback, ask a question, or just leave a note of appreciation. Click anywhere in the file to leave a comment."
        } else {
            "No matching comments"
        };
        return row()
            .items_start()
            .gap(px(8.))
            .p(px(16.))
            .child(icon(glyph!("message-circle"), 20., INK))
            .child(
                label(hint)
                    .flex_1()
                    .line_height(ui::LineHeight::Points(px(16.))),
            );
    }
    view().children(
        hits.into_iter()
            .rev()
            .map(move |(i, t)| thread_row(ed, i, t)),
    )
}

fn thread_row(ed: Editor, i: usize, t: Thread) -> View {
    let point = t.point;
    let heading =
        message_view(t.message).on_press(move || ed.camera.set((point.0 as f32, point.1 as f32)));
    let actions = row()
        .h(px(24.))
        .pl(px(32.))
        .gap(px(10.))
        .child(
            button()
                .on_press(move || open(ed, i))
                .child(label("Reply").text_color(rgb(0x007be5))),
        )
        .child(
            button()
                .test_id("Edit comment")
                .tooltip(tip("Edit comment"))
                .on_press(move || {
                    open(ed, i);
                    ed.popup.set("Edit comment")
                })
                .child(label("Edit")),
        )
        .child(
            button()
                .on_press(move || {
                    ed.set_background(|b| {
                        if let Some(t) = b.comments.get_mut(i) {
                            t.resolved = !t.resolved;
                        }
                    })
                })
                .child(label(if t.resolved { "Reopen" } else { "Resolve" })),
        )
        .child(spacer())
        .child(
            button()
                .on_press(move || {
                    ed.set_background(|b| {
                        if i < b.comments.len() {
                            b.comments.remove(i);
                        }
                    })
                })
                .child(label("Delete").text_color(rgb(tone(MUTED)))),
        );
    view()
        .px(px(12.))
        .pt(px(14.))
        .pb(px(8.))
        .gap(px(8.))
        .border_b_1()
        .border_color(rgb(tone(LINE)))
        .child(heading)
        .children(t.replies.into_iter().map(|r| message_view(r).ml(px(12.))))
        .child(actions)
}
