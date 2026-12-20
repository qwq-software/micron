use super::*;
use commands::Document;

// Keep only compact metadata here. The normal undo stack owns the snapshots.
#[derive(Clone, PartialEq)]
pub(super) struct Edit {
    before: String,
    after: String,
    report: String,
    target: Option<(usize, u64)>,
}

fn stamp(doc: &Document) -> Option<String> {
    let mut copy = doc.clone();
    copy.selection.clear();
    copy.page = 0;
    bridge::revision(&copy).ok()
}

impl Edit {
    fn matches(&self, current: &Document, next: &Document, redo: bool) -> bool {
        let (a, b) = if redo {
            (current, next)
        } else {
            (next, current)
        };
        stamp(a).as_ref() == Some(&self.before) && stamp(b).as_ref() == Some(&self.after)
    }
    fn available(&self, ed: Editor, redo: bool) -> bool {
        let stack = if redo { ed.future } else { ed.past };
        stack.with_untracked(|s| {
            s.last()
                .is_some_and(|next| self.matches(&ed.snapshot(), next, redo))
        })
    }
    pub(super) fn actions(self, ed: Editor, redo: bool, index: usize) -> View {
        let show = signal(false);
        let report = self.report.clone();
        let mut line = row().gap(px(4.)).child(
            outline()
                .px(px(6.))
                .h(px(26.))
                .test_id(&format!("AI diff {index}"))
                .on_press(move || show.set(!show.get()))
                .child(label("Changes")),
        );
        if let Some((id, key)) = self.target
            && key != 0
        {
            line = line.child(
                button()
                    .w(px(24.))
                    .h(px(26.))
                    .test_id(&format!("AI locate {index}"))
                    .tooltip(tip("Go to layer"))
                    .on_press(move || {
                        if ed.order.with(|o| o.contains(&id))
                            && ed.get(id).archive_id == key
                            && key != 0
                        {
                            ed.switch(ed.get(id).page);
                            ed.select(vec![id]);
                            ed.reveal_layer(id);
                            ed.fit(false);
                        } else {
                            ed.notify("Document changed. Ask again.");
                        }
                    })
                    .child(icon(glyph!("search"), 14., MUTED)),
            );
        }
        line = line.child(
            outline()
                .px(px(6.))
                .h(px(26.))
                .test_id(&format!("AI history {index}"))
                .on_press(move || {
                    if !ai_design::writable(ed)
                        || ed.settings.busy.get()
                        || !ed.popup.get().is_empty()
                        || ed.editing.get().is_some()
                        || !self.available(ed, redo)
                    {
                        ed.notify("Resolve later edits first");
                        return;
                    }
                    ed.history(redo)
                })
                .child(label(if redo { "Redo" } else { "Undo" })),
        );
        view().gap(px(4.)).child(line).child(when(
            move || show.get(),
            move || {
                scroll().max_h(px(150.)).child(
                    text(report.clone())
                        .text_size(px(11.))
                        .text_color(rgb(tone(MUTED))),
                )
            },
        ))
    }
}

impl Chat {
    pub(crate) fn applied(self, ed: Editor, before: Document) {
        let after = ed.snapshot();
        let edit = stamp(&before)
            .zip(stamp(&after))
            .filter(|(a, b)| a != b)
            .map(|(a, b)| {
                let target = after
                    .order
                    .iter()
                    .find(|&&id| before.layers.get(id) != after.layers.get(id))
                    .map(|&id| (id, after.layers[id].archive_id));
                Edit {
                    before: a,
                    after: b,
                    report: crate::files::history::differences(&before, &after),
                    target,
                }
            });
        self.turns.update(|turns| {
            if let Some(t) = turns.last_mut()
                && t.state == REVIEW
            {
                t.state = APPLIED;
                t.edit = edit;
            }
        });
    }
    pub(crate) fn sync_history(self, current: &Document, next: &Document, redo: bool) {
        let from = if redo { UNDONE } else { APPLIED };
        let found = self.turns.with_untracked(|ts| {
            // Ordinary undo on unrelated layers must not serialize the whole file.
            if !ts.iter().any(|t| {
                t.state == from
                    && t.edit.as_ref().is_some_and(|e| {
                        e.target
                            .is_none_or(|(id, _)| current.layers.get(id) != next.layers.get(id))
                    })
            }) {
                return None;
            }
            let (a, b) = if redo {
                (current, next)
            } else {
                (next, current)
            };
            let (before, after) = (stamp(a)?, stamp(b)?);
            let matches = |t: &Turn| {
                t.state == from
                    && t.edit
                        .as_ref()
                        .is_some_and(|e| e.before == before && e.after == after)
            };
            if redo {
                ts.iter().position(matches)
            } else {
                ts.iter().rposition(matches)
            }
        });
        if let Some(i) = found {
            self.turns
                .update(|ts| ts[i].state = if redo { APPLIED } else { UNDONE });
        }
    }
}

#[test]
fn reply_history_respects_manual_changes() {
    let runtime = ui::element::Runtime::default();
    let _guard = runtime.enter();
    let (owner, ()) = ui::element::create_root(|| {
        let ed = Editor::new(None);
        ed.project_open.set(true);
        let chat = ed.settings.chat;
        chat.turns.set(vec![Turn {
            prompt: "test".into(),
            scope: String::new(),
            state: REVIEW,
            answer: String::new(),
            edit: None,
        }]);
        let before = ed.snapshot();
        ed.checkpoint();
        ed.title.set("Design change".into());
        chat.applied(ed, before);
        let edit = chat.turns.get()[0].edit.clone().unwrap();
        assert!(edit.available(ed, false));
        ed.checkpoint();
        ed.title.set("Manual".into());
        assert!(!edit.available(ed, false));
        ed.history(false);
        assert_eq!(chat.turns.get()[0].state, APPLIED);
        assert!(edit.available(ed, false));
        ed.history(false);
        assert_eq!(chat.turns.get()[0].state, UNDONE);
        assert!(edit.available(ed, true));
        ed.history(true);
        assert_eq!(chat.turns.get()[0].state, APPLIED);
        assert_eq!(ed.title.get(), "Design change");
    });
    owner.dispose();
}
