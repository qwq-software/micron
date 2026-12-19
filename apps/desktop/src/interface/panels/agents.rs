use super::suggestions::{START, current};
use super::*;

pub fn agents(ed: Editor) -> View {
    chat(ed, None)
}
pub(crate) fn sheet_agents(ed: Editor, format: editor::sheets::Format) -> View {
    chat(ed, Some(format))
}
fn chat(ed: Editor, workspace: Option<editor::sheets::Format>) -> View {
    let options = signal(false);
    let adding = signal(false);
    let context = computed(move || current(ed, workspace));
    let s = ed.settings;
    let draft = s.prompt;
    let history = s.chat.history_open;
    let execute = move || {
        history.set(false);
        s.ask(ed, draft.get())
    };
    let feed = ui::element::element_ref();
    let field = ui::element::element_ref();
    view()
        .flex_1()
        .px(px(16.))
        .child(chat::header(ed, history))
        .child(scroll().element_ref(&feed).flex_1().child(dynamic(move || {
            if history.get() || !s.chat.turns.with(Vec::is_empty) {
                let thread = chat::transcript(ed, history);
                return thread.when(!history.get(), |v| {
                    v.on_layout(move |_: &ui::geometry::Bounds<ui::geometry::Points>| {
                        feed.scroll_to_end(false)
                    })
                });
            }
            let guide = context.get();
            let active = signal((guide != START).then_some(0usize));
            let welcome = view().gap(px(8.)).pt(px(32.)).child(
                center()
                    .test_id("Chat welcome")
                    .gap(px(12.))
                    .mb(px(20.))
                    .child(
                        center()
                            .w(px(40.))
                            .h(px(40.))
                            .rounded(px(20.))
                            .bg(rgb(tone(SELECT)))
                            .child(icon(glyph!("chat-shapes"), 20., BLUE)),
                    )
                    .child(bold(guide.title).text_size(px(15.))),
            );
            if guide.cards.is_empty() {
                return welcome.children(
                    [
                        (
                            "Repair Smart Animate compatibility issues",
                            glyph!("chat-animate"),
                        ),
                        ("Find and add missing interactions", glyph!("chat-interact")),
                        ("Build with code", glyph!("code")),
                    ]
                    .into_iter()
                    .map(move |(title, glyph)| {
                        outline()
                            .test_id(title)
                            .h(px(42.))
                            .px(px(12.))
                            .gap(px(12.))
                            .rounded(px(12.))
                            .hover(|v| v.bg(rgb(tone(GRAY))))
                            .on_press(move || {
                                draft.set(tr(title).into());
                                field.focus();
                            })
                            .child(icon(glyph, 16., MUTED))
                            .child(label(title).text_size(px(13.)).flex_1())
                    }),
                );
            }
            welcome.children(
                guide.cards
                    .iter()
                    .enumerate()
                    .map(move |(i, &(title, svg, cmds))| {
                        view()
                            .rounded(px(12.))
                            .bg(move || {
                                rgb(tone(if active.get() == Some(i) {
                                    SELECT
                                } else {
                                    PAPER
                                }))
                            })
                            .child(
                                outline().test_id(title)
                                    .h(px(42.))
                                    .px(px(12.))
                                    .gap(px(8.))
                                    .rounded(px(12.))
                                    .hover(|v| v.bg(rgb(tone(GRAY))))
                                    .on_press(move || {
                                        active.update(|n| {
                                            *n = if *n == Some(i) { None } else { Some(i) }
                                        })
                                    })
                                    .child(icon(svg, 16., MUTED).mr(px(4.)))
                                    .child(label(title).text_size(px(13.)).text_color(move || {
                                        rgb(tone(if active.get() == Some(i) { BLUE } else { INK }))
                                    }))
                                    .child(spacer())
                                    .child(icon(glyph!("chevron-down"), 12., 0xbbbbbb).rotate(
                                        move || {
                                            deg(if active.get() == Some(i) { 180. } else { 0. })
                                        },
                                    )),
                            )
                            .child(when(
                                move || active.get() == Some(i),
                                move || {
                                    view().p(px(8.)).gap(px(4.)).children(cmds.iter().map(
                                        move |&s| {
                                            button().test_id(s)
                                                .border_1()
                                                .border_color(rgb(tone(LINE)))
                                                .h(px(24.))
                                                .items_start()
                                                .px(px(12.))
                                                .on_press(move || {
                                                    draft.set(tr(s).into());
                                                    field.focus()
                                                })
                                                .child(label(s).number_of_lines(1))
                                        },
                                    ))
                                },
                            ))
                    }),
            )
        })))
        .child(when(
            move || !history.get(),
            move || {
                view()
                    .child(chat::queue(ed))
                    .child(chat::files::attachments(ed))
                    .child(when(
                        move || {
                            s.configured()
                                && (!ed.ui.prototype.get()
                                    || options.get()
                                    || s.chat.ask_only.get())
                        },
                        move || {
                            view()
                    .gap(px(6.))
                    .pb(px(8.))
                    .child(
                        label("Send layer names, text and styles to your model for review")
                            .text_color(rgb(tone(MUTED))),
                    )
                    .child(when(move || options.get(), move || chat::options(ed)))
                    .child(
                        row().gap(px(4.)).children(
                            [(false, "Edit design"), (true, "Ask only")]
                                .into_iter()
                                .map(move |(ask, title)| {
                                    button()
                                        .test_id(if ask { "Agent mode" } else { "Design mode" })
                                        .h(px(24.))
                                        .px(px(8.))
                                        .rounded(px(6.))
                                        .bg(move || {
                                            rgb(tone(if s.chat.ask_only.get() == ask {
                                                SELECT
                                            } else {
                                                PAPER
                                            }))
                                        })
                                        .on_press(move || {
                                            if !s.busy.get() {
                                                s.chat.ask_only.set(ask);
                                                field.focus()
                                            }
                                        })
                                        .child(label(title).text_color(move || {
                                            rgb(tone(if s.chat.ask_only.get() == ask {
                                                INK
                                            } else {
                                                MUTED
                                            }))
                                        }))
                                }),
                        ),
                    )
                        },
                    ))
                    .child(when(
                        move || !s.status.get().is_empty(),
                        move || {
                            text(move || tr(s.status.get()))
                                .text_size(px(12.))
                                .text_color(rgb(tone(INK)))
                                .mb(px(8.))
                        },
                    ))
                    .child(
                        view()
                            .test_id("Agent composer")
                            .rounded(px(13.))
                            .border_1()
                            .border_color(rgb(tone(LINE)))
                            .pt(px(16.))
                            .px(px(12.))
                            .pb(px(16.))
                            .gap(px(12.))
                            .mb(px(16.))
                            .child(when(
                                move || ed.selected.get().is_some() && !s.chat.detached.get(),
                                move || {
                                    row().px(px(4.)).child(
                                        row()
                                            .test_id("Prompt selection")
                                            .h(px(20.))
                                            .rounded(px(5.))
                                            .bg(rgb(tone(SELECT)))
                                            .child(
                                                row()
                                                    .pl(px(4.))
                                                    .gap(px(4.))
                                                    .h(px(20.))
                                                    .on_press(move || ed.fit_selection())
                                                    .child(dynamic(move || {
                                                        ed.selected
                                                            .get()
                                                            .and_then(|i| {
                                                                ed.layers.with(|ls| {
                                                                    ls.get(i)
                                                                        .map(sidebar::prompt_icon)
                                                                })
                                                            })
                                                            .unwrap_or_else(view)
                                                    }))
                                                    .child(
                                                        text(move || chat::scope(ed))
                                                            .number_of_lines(1)
                                                            .text_size(px(12.))
                                                            .text_color(rgb(tone(BLUE))),
                                                    ),
                                            )
                                            .child(
                                                button()
                                                    .test_id("Remove prompt context")
                                                    .w(px(20.))
                                                    .h(px(20.))
                                                    .on_press(move || s.chat.detached.set(true))
                                                    .child(icon(glyph!("x"), 12., BLUE)),
                                            ),
                                    )
                                },
                            ))
                            .child(
                                input()
                                    .element_ref(&field)
                                    .multiline(true)
                                    .submit_behavior(ui::SubmitBehavior::Submit)
                                    .paste_max_size(4194304u64)
                                    .on_paste(move |p: &ui::PasteEvent| chat::files::pasted(ed, p))
                                    .h(px(60.))
                                    .auto_focus(ed.ui.prototype.get_untracked())
                                    .mx(px(4.))
                                    .text_color(rgb(tone(INK)))
                                    .placeholder(tr("Add an image or file for context"))
                                    .test_id("chat")
                                    .text_size(px(13.))
                                    .value(move || draft.get())
                                    .on_change(move |s: &str| draft.set(s.into()))
                                    .on_submit(move |_: &str| execute()),
                            )
                            .child(
                                row()
                                    .child(chat::files::tools(ed, adding))
                                    .child(when(
                                        move || s.chat.detached.get() && !adding.get(),
                                        move || {
                                            button()
                                                .test_id("Attach selection")
                                                .h(px(24.))
                                                .on_press(move || s.chat.detached.set(false))
                                                .child(
                                                    label("Attach selection")
                                                        .text_color(rgb(tone(BLUE))),
                                                )
                                        },
                                    ))
                                    .child(spacer())
                                    .child(when(
                                        move || !adding.get(),
                                        move || {
                                            row()
                                                .test_id("Chat model")
                                                .h(px(24.))
                                                .px(px(8.))
                                                .mr(px(8.))
                                                .gap(px(6.))
                                                .on_press(move || {
                                                    if s.configured() {
                                                        options.update(|v| *v = !*v)
                                                    } else {
                                                        s.show(ed)
                                                    }
                                                })
                                                .child(
                                                    text(move || {
                                                        let model = s.chat.model.get();
                                                        if model.trim().is_empty() {
                                                            tr("Auto").to_owned()
                                                        } else {
                                                            model
                                                                .chars()
                                                                .take(12)
                                                                .collect::<String>()
                                                        }
                                                    })
                                                    .text_color(rgb(tone(INK)))
                                                    .text_size(px(11.)),
                                                )
                                                .child(icon(glyph!("chevron-down"), 10., INK))
                                        },
                                    ))
                                    .child(dynamic(move || {
                                        if s.busy.get() {
                                            if draft.with(|d| !d.trim().is_empty()) {
                                                return button()
                                                    .test_id("Queue task")
                                                    .on_press(execute)
                                                    .child(label("Queue"));
                                            }
                                            return center()
                                                .test_id("Stop AI")
                                                .w(px(26.))
                                                .h(px(26.))
                                                .rounded(px(13.))
                                                .bg(rgb(tone(INK)))
                                                .on_press(move || s.cancel())
                                                .child(
                                                    view()
                                                        .rounded(px(2.))
                                                        .w(px(10.))
                                                        .h(px(10.))
                                                        .bg(rgb(tone(PAPER))),
                                                );
                                        }
                                        let enabled = draft.with(|s| !s.trim().is_empty());
                                        let send = center()
                                            .test_id("Send AI")
                                            .tooltip(tip("Send layer names, text and styles to your model for review"))
                                            .w(px(24.))
                                            .h(px(24.))
                                            .rounded(px(12.));
                                        let send = if enabled {
                                            primary_surface(send).on_press(execute)
                                        } else {
                                            send.bg(rgb(tone(0xd9d9d9)))
                                        };
                                        send.child(
                                            icon(glyph!("arrow-down"), 16., PAPER)
                                                .rotate(deg(180.)),
                                        )
                                    })),
                            ),
                    )
            },
        ))
}
