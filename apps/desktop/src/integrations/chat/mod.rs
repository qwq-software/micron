//! In-memory conversations. Only completed turns travel to the same provider;
//! never store credentials, snapshots or executable plans in chat history.
use crate::*;
pub mod files;
mod reply;
use serde_json::{Value, json};

#[derive(Clone, PartialEq)]
pub struct Turn {
    prompt: String,
    scope: String,
    answer: String,
    state: &'static str,
    edit: Option<reply::Edit>,
}
#[derive(Clone, PartialEq)]
struct Session {
    saved_at: u64,
    turns: Vec<Turn>,
    draft: String,
    model: String,
    effort: usize,
    detached: bool,
    ask_only: bool,
}
#[derive(Clone, Copy)]
pub struct Chat {
    pub model: Signal<String>,
    pub effort: Signal<usize>,
    pub last: Signal<Option<Task>>,
    pub files: Signal<Vec<files::Attachment>>,
    pub queue: Signal<Vec<Task>>,
    pub paused: Signal<bool>,
    pub detached: Signal<bool>,
    pub floating: Signal<bool>,
    pub history_open: Signal<bool>,
    pub turns: Signal<Vec<Turn>>,
    saved: Signal<Vec<Session>>,
    pub ask_only: Signal<bool>,
}
const WAIT: &str = "Thinking…";
const REVIEW: &str = "Review changes";
const UNDONE: &str = "Edit undone";
const APPLIED: &str = "Applied · Undo with Ctrl/Cmd + Z";
impl Chat {
    pub fn new() -> Self {
        Self {
            model: signal(String::new()),
            effort: signal(0),
            last: signal(None),
            files: signal(vec![]),
            queue: signal(vec![]),
            paused: signal(false),
            detached: signal(false),
            floating: signal(false),
            history_open: signal(false),
            turns: signal(vec![]),
            saved: signal(vec![]),
            ask_only: signal(false),
        }
    }
    fn reset_tasks(self) {
        self.last.set(None);
        self.model.set(String::new());
        self.effort.set(0);
        self.files.set(vec![]);
        self.queue.set(vec![]);
        self.paused.set(false);
        self.floating.set(false);
        self.history_open.set(false);
        self.detached.set(false);
    }
    pub fn clear(self) {
        self.reset_tasks();
        self.turns.set(vec![]);
        self.saved.set(vec![]);
        self.ask_only.set(false)
    }
    fn switch(self, s: settings::Settings, index: Option<usize>) {
        s.cancel();
        let model = self.model.get();
        let effort = self.effort.get();
        let detached = self.detached.get();
        self.reset_tasks();
        let draft = s.prompt.get();
        let mut saved = self.saved.get();
        let next = index.filter(|&i| i < saved.len()).map(|i| saved.remove(i));
        let current = self.turns.get();
        if !current.is_empty() || !draft.trim().is_empty() {
            saved.insert(
                0,
                Session {
                    saved_at: comments::now(),
                    turns: current,
                    model,
                    effort,
                    detached,
                    draft,
                    ask_only: self.ask_only.get(),
                },
            );
            saved.truncate(10)
        }
        self.saved.set(saved);
        if let Some(chat) = next {
            self.model.set(chat.model);
            self.effort.set(chat.effort);
            self.detached.set(chat.detached);
            self.turns.set(chat.turns);
            self.ask_only.set(chat.ask_only);
            s.prompt.set(chat.draft);
        } else {
            self.turns.set(vec![]);
            s.prompt.set(String::new());
        }
    }
    pub fn begin(self, ed: Editor, task: Task, data: &mut Value) {
        let mut history = Vec::new();
        let mut budget = 24000;
        self.turns.with(|turns| {
            for t in turns
                .iter()
                .rev()
                .filter(|t| matches!(t.state, "" | APPLIED))
                .take(12)
            {
                let item = json!({"user":t.prompt,"assistant":t.answer,"applied":t.state==APPLIED});
                let size = item.to_string().len();
                if size > budget {
                    break;
                }
                budget -= size;
                history.push(item);
            }
        });
        history.reverse();
        data["history"] = json!(history);
        data["ask_only"] = json!(task.ask);
        if task.effort != 0 {
            data["reasoning_effort"] = json!(EFFORT[task.effort]);
        }
        let prompt = task.prompt;
        let mut scope = if task.detached {
            tr("No layers").into()
        } else {
            scope(ed)
        };
        for f in &task.files {
            scope.push_str(" · ");
            scope.push_str(&f.name)
        }
        data["references"] = json!(
            task.files
                .iter()
                .filter(|f| !f.image)
                .map(|f| json!({"name":f.name,"text":f.data.as_ref()}))
                .collect::<Vec<_>>()
        );
        data["images"] = json!(
            task.files
                .iter()
                .filter(|f| f.image)
                .map(|f| f.data.as_ref())
                .collect::<Vec<_>>()
        );
        self.turns.update(|items| {
            if items.len() >= 32 {
                items.remove(0);
            }
            items.push(Turn {
                prompt,
                scope,
                answer: String::new(),
                state: WAIT,
                edit: None,
            });
        });
    }
    pub fn finish(self, state: &'static str, answer: String) {
        self.turns.update(|items| {
            if let Some(t) = items.last_mut()
                && matches!(t.state, WAIT | REVIEW)
            {
                t.state = state;
                if !answer.is_empty() {
                    t.answer = answer
                }
            }
        });
    }
    pub fn interrupt(self) {
        if self
            .turns
            .with_untracked(|ts| ts.last().is_some_and(|t| matches!(t.state, WAIT | REVIEW)))
        {
            self.finish("Not applied", String::new())
        }
    }
}
pub fn open_prototype(ed: Editor) {
    let s = ed.settings;
    s.chat.floating.set(false);
    s.chat.history_open.set(false);
    s.chat.detached.set(false);
    // Reopening a suggestion must never append to an edited draft or send it.
    if s.prompt.with(|draft| draft.trim().is_empty()) {
        s.prompt
            .set(tr("Make this screen a wired prototype").into());
    }
    ed.minimized.set(false);
    ed.tab.set(1);
}

pub fn scope(ed: Editor) -> String {
    let ids = ed.ids();
    match ids.as_slice() {
        [] => tr("Current page").into(),
        [id] => ed.layers.with(|ls| {
            ls.get(*id)
                .map(|l| {
                    if l.name.chars().count() > 18 {
                        format!("{}…", l.name.chars().take(17).collect::<String>())
                    } else {
                        l.name.clone()
                    }
                })
                .unwrap_or_else(|| tr("Selection").into())
        }),
        _ => format!("{} · {}", tr("Selection"), ids.len()),
    }
}
pub fn header(ed: Editor, history: Signal<bool>) -> View {
    let s = ed.settings;
    let c = s.chat;
    row()
        .h(px(48.))
        .gap(px(4.))
        .child(when(
            move || !history.get(),
            move || {
                button()
                    .test_id("Chat history")
                    .w(px(20.))
                    .h(px(28.))
                    .on_press(move || history.set(true))
                    .child(icon(glyph!("chevron-right"), 14., INK).rotate(deg(180.)))
            },
        ))
        .child(
            text(move || {
                if history.get() {
                    tr("Chats").to_owned()
                } else {
                    c.turns.with(|ts| {
                        ts.first()
                            .map(|t| t.prompt.clone())
                            .unwrap_or_else(|| tr("New chat").into())
                    })
                }
            })
            .flex_1()
            .number_of_lines(1)
            .text_size(px(11.))
            .font_weight(FontWeight::MEDIUM)
            .text_color(rgb(tone(INK))),
        )
        .child(
            when(
                move || history.get() || !c.turns.with(Vec::is_empty),
                move || {
                    button()
                        .test_id("New chat")
                        .tooltip(tip("New chat"))
                        .w(px(24.))
                        .h(px(24.))
                        .on_press(move || {
                            c.switch(s, None);
                            history.set(false)
                        })
                        .child(icon(glyph!("plus"), 16., INK))
                },
            )
            .otherwise(move || {
                outline()
                    .h(px(16.))
                    .px(px(4.))
                    .child(label("Local").text_color(rgb(tone(MUTED))))
            }),
        )
        .child(
            button()
                .test_id("Agent settings")
                .tooltip(tip("Settings"))
                .w(px(24.))
                .h(px(24.))
                .on_press(move || s.show(ed))
                .child(icon(glyph!("dots"), 16., INK)),
        )
}
fn chat_row(title: String, status: &'static str, age: String) -> View {
    row()
        .h(px(48.))
        .px(px(8.))
        .gap(px(10.))
        .rounded(px(6.))
        .hover(|v| v.bg(rgb(tone(GRAY))))
        .child(
            center()
                .flex_shrink_0()
                .w(px(32.))
                .h(px(32.))
                .rounded(px(6.))
                .bg(rgb(tone(SELECT)))
                .child(icon(glyph!("nav-agents"), 16., BLUE)),
        )
        .child(
            view()
                .flex_1()
                .gap(px(2.))
                .child(
                    row()
                        .gap(px(6.))
                        .child(
                            text(title)
                                .flex_1()
                                .number_of_lines(1)
                                .font_weight(FontWeight::MEDIUM)
                                .text_size(px(11.))
                                .text_color(rgb(tone(INK))),
                        )
                        .child(text(age).text_size(px(11.)).text_color(rgb(tone(MUTED)))),
                )
                .child(
                    label(status)
                        .number_of_lines(1)
                        .text_color(rgb(tone(MUTED))),
                ),
        )
}
pub fn transcript(ed: Editor, history: Signal<bool>) -> View {
    let s = ed.settings;
    let c = s.chat;
    if history.get() {
        let query = signal(String::new());
        return view()
            .gap(px(8.))
            .child(
                row()
                    .px(px(8.))
                    .h(px(28.))
                    .gap(px(6.))
                    .rounded(px(6.))
                    .bg(rgb(tone(GRAY)))
                    .child(icon(glyph!("search"), 14., MUTED))
                    .child(
                        input()
                            .test_id("Search chats")
                            .flex_1()
                            .text_size(px(11.))
                            .text_color(rgb(tone(INK)))
                            .placeholder(tr("Search chats"))
                            .on_change(move |v: &str| query.set(v.into())),
                    ),
            )
            .child(dynamic(move || {
                let q = query.get().trim().to_lowercase();
                let mut list = view()
                    .gap(px(4.))
                    .child(label("Recents").text_color(rgb(tone(MUTED))).py(px(6.)));
                let draft = s.prompt.get();
                let summary = |turns: &[Turn], draft: &str| {
                    let title = turns.first().map(|t| t.prompt.as_str()).unwrap_or(
                        if draft.trim().is_empty() {
                            tr("New chat")
                        } else {
                            draft
                        },
                    );
                    let status = if !draft.trim().is_empty() {
                        "Draft"
                    } else {
                        turns.last().map_or("Not started", |t| t.state)
                    };
                    (title.chars().take(100).collect::<String>(), status)
                };
                let (title, status) = c.turns.with(|ts| summary(ts, &draft));
                if title.to_lowercase().contains(&q) {
                    list = list.child(
                        chat_row(title, status, String::new())
                            .test_id("Back to chat")
                            .on_press(move || history.set(false)),
                    );
                }
                c.saved.with(|sessions| {
                    for (i, chat) in sessions.iter().enumerate() {
                        let (title, status) = summary(&chat.turns, &chat.draft);
                        if title.to_lowercase().contains(&q) {
                            list = list.child(
                                chat_row(title, status, comments::relative_time(chat.saved_at))
                                    .test_id(&format!("Resume chat {i}"))
                                    .on_press(move || {
                                        c.switch(s, Some(i));
                                        history.set(false)
                                    }),
                            );
                        }
                    }
                    list
                })
            }));
    }
    let turns = c.turns.get();
    let len = turns.len();
    view()
        .gap(px(16.))
        .py(px(12.))
        .children(turns.into_iter().enumerate().map(move |(i, t)| {
            let repeatable = i + 1 == len && c.last.with(Option::is_some);
            let retry = repeatable && !matches!(t.state, "" | APPLIED | WAIT | REVIEW);
            let answer = t.answer.clone();
            let prompt = t.prompt.clone();
            view()
                .gap(px(8.))
                .child(
                    view()
                        .ml(px(28.))
                        .p(px(12.))
                        .rounded(px(14.))
                        .bg(rgb(tone(GRAY)))
                        .child(
                            text(t.scope)
                                .text_size(px(11.))
                                .text_color(rgb(tone(MUTED)))
                                .number_of_lines(1),
                        )
                        .child(text(t.prompt).text_size(px(13.)).text_color(rgb(tone(INK)))),
                )
                .child(
                    row()
                        .gap(px(6.))
                        .child(icon(glyph!("nav-agents"), 16., INK))
                        .child(bold("Micron AI"))
                        .child(spacer())
                        .child(
                            button()
                                .test_id("Edit prompt")
                                .px(px(5.))
                                .h(px(24.))
                                .on_press({
                                    let p = prompt.clone();
                                    move || s.prompt.set(p.clone())
                                })
                                .child(label("Edit")),
                        )
                        .when(
                            repeatable && !retry && !matches!(t.state, WAIT | REVIEW),
                            |v| {
                                v.child(
                                    button()
                                        .test_id("Regenerate")
                                        .on_press(move || c.repeat(ed))
                                        .child(label("Regenerate")),
                                )
                            },
                        )
                        .when(!answer.is_empty(), |v| {
                            v.child(
                                button()
                                    .test_id("Copy answer")
                                    .w(px(24.))
                                    .h(px(24.))
                                    .on_press(move || menu::copy_text(ed, answer.clone(), "Copied"))
                                    .child(icon(glyph!("copy"), 14., MUTED)),
                            )
                        }),
                )
                .when(!t.answer.is_empty(), |v| {
                    v.child(answer_blocks(ed, &t.answer))
                })
                .when(!t.state.is_empty(), |v| {
                    v.child(label(t.state).text_color(rgb(tone(MUTED))))
                })
                .when(t.edit.is_some(), |v| {
                    v.child(t.edit.unwrap().actions(ed, t.state == UNDONE, i))
                })
                .when(retry, |v| {
                    v.child(
                        button()
                            .test_id("Retry AI")
                            .h(px(26.))
                            .on_press(move || c.repeat(ed))
                            .child(bold(if t.state == UNDONE {
                                "Regenerate"
                            } else {
                                "Retry"
                            })),
                    )
                })
        }))
}

#[derive(Clone, PartialEq)]
pub struct Task {
    pub prompt: String,
    pub model: String,
    effort: usize,
    archive: u64,
    pub files: Vec<files::Attachment>,
    pub ask: bool,
    pub detached: bool,
    page: usize,
    selection: Vec<(usize, u64)>,
    epoch: u64,
}
impl Task {
    pub fn new(ed: Editor, prompt: String) -> Self {
        let c = ed.settings.chat;
        Self {
            prompt,
            files: c.files.get(),
            ask: c.ask_only.get(),
            detached: c.detached.get(),
            page: ed.page.get(),
            selection: Self::selection(ed),
            archive: ed.archive_id.get(),
            model: c.model.get().trim().into(),
            effort: c.effort.get(),
            epoch: ed.epoch.get(),
        }
    }
    fn selection(ed: Editor) -> Vec<(usize, u64)> {
        let ids = ed.ids();
        ed.layers.with(|ls| {
            ids.into_iter()
                .filter_map(|i| ls.get(i).map(|l| (i, l.archive_id)))
                .collect()
        })
    }
    pub fn matches(&self, ed: Editor) -> bool {
        self.page == ed.page.get()
            && self.archive == ed.archive_id.get()
            && self.selection == Self::selection(ed)
            && self.epoch == ed.epoch.get()
    }
}
impl Chat {
    fn repeat(self, ed: Editor) {
        let s = ed.settings;
        if s.busy.get() || !ed.popup.get().is_empty() {
            return;
        }
        if let Some(task) = self.last.get() {
            if task.matches(ed) {
                s.start_task(ed, task);
            } else {
                s.status.set("Selection changed. Review queued tasks.");
            }
        }
    }
    pub fn advance(self, ed: Editor) {
        let s = ed.settings;
        if self.queue.with_untracked(Vec::is_empty)
            || s.busy.get()
            || s.open.get()
            || !ed.popup.get().is_empty()
            || ed.preview.get()
            || !ed.project_open.get()
            || self.paused.get()
        {
            return;
        }
        let task = self.queue.with_untracked(|q| q[0].clone());
        if !task.matches(ed) {
            self.paused.set(true);
            s.status.set("Selection changed. Review queued tasks.");
            return;
        }
        if s.start_task(ed, task) {
            self.queue.update(|q| {
                q.remove(0);
            })
        } else {
            self.paused.set(true)
        }
    }
}
pub fn queue(ed: Editor) -> View {
    let c = ed.settings.chat;
    view().child(dynamic(move || {
        let tasks = c.queue.get();
        if tasks.is_empty() {
            return view();
        }
        view()
            .gap(px(4.))
            .child(
                row().child(bold("Queued tasks")).child(spacer()).child(
                    button()
                        .on_press(move || c.paused.update(|b| *b = !*b))
                        .child(
                            text(move || tr(if c.paused.get() { "Resume" } else { "Pause" }))
                                .text_size(px(11.))
                                .text_color(rgb(tone(INK))),
                        ),
                ),
            )
            .child(
                scroll()
                    .h(px((tasks.len().min(3) * 28) as f32))
                    .child(
                        view().children(tasks.into_iter().enumerate().map(move |(i, t)| {
                            row()
                                .h(px(28.))
                                .gap(px(4.))
                                .child(
                                    view().flex_1().child(
                                        text(format!("{}. {}", i + 1, t.prompt))
                                            .number_of_lines(1)
                                            .text_size(px(11.))
                                            .text_color(rgb(tone(INK))),
                                    ),
                                )
                                .when(i > 0, |v| {
                                    v.child(
                                        button()
                                            .test_id(&format!("Earlier {i}"))
                                            .w(px(24.))
                                            .on_press(move || {
                                                c.queue.update(|q| {
                                                    if i < q.len() {
                                                        q.swap(i, i - 1)
                                                    }
                                                })
                                            })
                                            .child(label("↑")),
                                    )
                                })
                                .child(
                                    button()
                                        .test_id(&format!("Remove task {i}"))
                                        .w(px(24.))
                                        .on_press(move || {
                                            c.queue.update(|q| {
                                                if i < q.len() {
                                                    q.remove(i);
                                                }
                                            })
                                        })
                                        .child(label("×")),
                                )
                        })),
                    ),
            )
    }))
}
pub fn floating(ed: Editor, viewport: Signal<(f32, f32)>) -> View {
    let s = ed.settings;
    let c = s.chat;
    let submit = move || {
        let draft = s.prompt.get();
        if draft.trim().is_empty() {
            return;
        }
        c.floating.set(false);
        ed.minimized.set(false);
        ed.tab.set(1);
        s.ask(ed, draft)
    };
    let height = move || 112. + 22. * c.files.with(Vec::len) as f32;
    let pos = move || {
        let (w, h) = viewport.get();
        let z = ed.zoom_factor();
        let camera = ed.camera.get();
        let Some(b) = ed.bounds(&ed.ids()) else {
            return ((w - 320.).max(0.) / 2., (h - height() - 8.).max(0.) / 2.);
        };
        let x = w / 2. + (b.x as f32 - camera.0 + b.w as f32 / 2.) * z - 160.;
        let top = h / 2. + (b.y as f32 - camera.1) * z;
        let bottom = top + b.h as f32 * z + 16.;
        (
            x.clamp(8., (w - 328.).max(8.)),
            (if bottom + height() + 8. > h {
                top - height() - 14.
            } else {
                bottom
            })
            .clamp(8., (h - height() - 8.).max(8.)),
        )
    };
    view()
        .absolute()
        .left(move || px(pos().0))
        .top(move || px(pos().1))
        .test_id("Floating agent")
        .h(move || px(height()))
        .w(move || px((viewport.get().0 - 16.).clamp(1., 320.)))
        .rounded(px(14.))
        .border_1()
        .border_color(rgb(tone(LINE)))
        .bg(rgb(tone(PAPER)))
        .p(px(12.))
        .gap(px(6.))
        .child(
            row()
                .gap(px(6.))
                .child(icon(glyph!("nav-agents"), 16., BLUE))
                .child(
                    text(move || {
                        if c.detached.get() {
                            tr("No layers").into()
                        } else {
                            scope(ed)
                        }
                    })
                    .text_size(px(11.))
                    .text_color(rgb(tone(BLUE)))
                    .number_of_lines(1)
                    .flex_1(),
                )
                .child(
                    button()
                        .test_id("Close quick prompt")
                        .w(px(24.))
                        .h(px(24.))
                        .on_press(move || c.floating.set(false))
                        .child(label("×")),
                ),
        )
        .child(
            row()
                .child(
                    input()
                        .test_id("Quick prompt")
                        .flex_1()
                        .mr(px(6.))
                        .multiline(true)
                        .submit_behavior(ui::SubmitBehavior::Submit)
                        .h(px(50.))
                        .auto_focus(true)
                        .text_color(rgb(tone(INK)))
                        .text_size(px(13.))
                        .placeholder(tr("Ask about your design or describe a change"))
                        .paste_max_size(4194304u64)
                        .on_paste(move |p: &ui::PasteEvent| files::pasted(ed, p))
                        .value(move || s.prompt.get())
                        .on_change(move |v: &str| s.prompt.set(v.into()))
                        .on_submit(move |_: &str| submit()),
                )
                .child(
                    button()
                        .test_id("Send quick prompt")
                        .w(px(28.))
                        .h(px(28.))
                        .rounded(px(14.))
                        .bg(rgb(BLUE))
                        .on_press(submit)
                        .child(icon(glyph!("arrow-down"), 16., PAPER).rotate(deg(180.))),
                ),
        )
        .child(files::attachments(ed))
}
const EFFORT: [&str; 4] = ["Default", "low", "medium", "high"];
pub fn options(ed: Editor) -> View {
    let s = ed.settings;
    let c = s.chat;
    view()
        .gap(px(6.))
        .child(
            input()
                .test_id("Session model")
                .placeholder(s.model.get())
                .h(px(28.))
                .text_size(px(12.))
                .text_color(rgb(tone(INK)))
                .value(move || c.model.get())
                .on_change(move |v: &str| {
                    if v.len() <= 128 {
                        c.model.set(v.into())
                    }
                }),
        )
        .child(
            row().child(label("Reasoning")).child(spacer()).child(
                button()
                    .test_id("Reasoning effort")
                    .h(px(24.))
                    .on_press(move || c.effort.update(|i| *i = (*i + 1) % EFFORT.len()))
                    .child(
                        text(move || EFFORT[c.effort.get()])
                            .text_size(px(12.))
                            .text_color(rgb(tone(BLUE))),
                    ),
            ),
        )
}

// Render only passive text; never interpret HTML, links or executable snippets.
fn answer_blocks(ed: Editor, answer: &str) -> View {
    let mut result = view().test_id("Agent answer").gap(px(5.));
    let mut lines = answer.lines().peekable();
    for _ in 0..64 {
        let Some(line) = lines.next() else {
            return result;
        };
        if let Some(lang) = line.strip_prefix("```") {
            let code = lines
                .by_ref()
                .take_while(|l| l.trim() != "```")
                .collect::<Vec<_>>()
                .join("\n");
            result = result.child(
                view()
                    .rounded(px(6.))
                    .p(px(8.))
                    .bg(rgb(tone(GRAY)))
                    .child(
                        row()
                            .child(
                                text(lang.chars().take(18).collect::<String>())
                                    .text_size(px(11.))
                                    .text_color(rgb(tone(MUTED))),
                            )
                            .child(spacer())
                            .child(
                                button()
                                    .test_id("Copy code")
                                    .w(px(24.))
                                    .h(px(24.))
                                    .on_press({
                                        let value = code.clone();
                                        move || menu::copy_text(ed, value.clone(), "Copied")
                                    })
                                    .child(icon(glyph!("copy"), 14., INK)),
                            ),
                    )
                    .child(text(code).text_size(px(12.)).text_color(rgb(tone(INK)))),
            );
        } else if let Some(title) = ["# ", "## ", "### "]
            .iter()
            .find_map(|prefix| line.strip_prefix(prefix))
        {
            result = result.child(
                text(title.to_owned())
                    .font_weight(FontWeight::MEDIUM)
                    .text_size(px(15.))
                    .text_color(rgb(tone(INK))),
            );
        } else if !line.is_empty() {
            let value = line
                .strip_prefix("- ")
                .map_or_else(|| line.to_owned(), |item| format!("• {item}"));
            result = result.child(text(value).text_size(px(13.)).text_color(rgb(tone(INK))));
        }
    }
    if lines.peek().is_some() {
        result = result.child(
            text(lines.collect::<Vec<_>>().join("\n"))
                .text_size(px(13.))
                .text_color(rgb(tone(INK))),
        )
    }
    result
}
