use super::*;
use micron_document::checks::fixes::{self, Suggestion};
use std::rc::Rc;

pub(super) type Draft = Signal<Option<Rc<Vec<Suggestion>>>>;
pub(super) fn writable(ed: Editor) -> bool {
    ed.motion.mode.get() == 1
        && !ed.preview.get()
        && ed.project_open.get()
        && ed.tool.get() == 0
        && ed.editing.get().is_none()
        && ed.vector.get().is_none()
}

pub(super) fn start(ed: Editor, report: &Report, draft: Draft) {
    if !writable(ed) {
        return;
    }
    let mut changes = Vec::new();
    ed.layers.with(|ls| {
        ed.page_index.with(|index| {
            ed.backgrounds.with(|bgs| {
                let mut groups = std::collections::BTreeMap::<usize, Vec<&Issue>>::new();
                for issue in report.iter() {
                    if let Some(l) = ls.get(issue.id) {
                        groups.entry(l.page).or_default().push(issue);
                    }
                }
                for (page, items) in groups {
                    if let (Some(order), Some(bg)) = (index.pages.get(&page), bgs.get(page)) {
                        changes.extend(fixes::plan(ls, order, bg, items.into_iter()));
                    }
                }
            })
        })
    });
    if changes.is_empty() {
        ed.notify("No eligible changes");
        return;
    }
    draft.set(Some(Rc::new(changes)));
}

fn commit(ed: Editor, changes: &[Suggestion]) -> Result<(), &'static str> {
    if changes.is_empty() {
        return Err("No changes");
    }
    let mut groups = std::collections::BTreeMap::<usize, Vec<Suggestion>>::new();
    let valid = writable(ed)
        && ed.layers.with(|ls| {
            ed.page_index.with(|index| {
                ed.backgrounds.with(|bgs| {
                    for change in changes {
                        let Some(layer) = ls.get(change.issue.id) else {
                            return false;
                        };
                        groups.entry(layer.page).or_default().push(change.clone());
                    }
                    groups.iter().all(|(page, edits)| {
                        let (Some(order), Some(bg)) = (index.pages.get(page), bgs.get(*page))
                        else {
                            return false;
                        };
                        fixes::still_valid(ls, order, bg, edits)
                    })
                })
            })
        });
    if !valid {
        return Err("Design changed. Review again.");
    }
    let other_pages = ed.page_index.with(|index| {
        groups
            .keys()
            .filter(|&&p| p != ed.page.get())
            .map(|page| index.pages[page].clone())
            .collect::<Vec<_>>()
    });
    let before = ed.snapshot();
    ed.motion.stop();
    ed.layer_transaction(before, || {
        ed.layers.update(|ls| {
            for change in changes {
                change.apply(&mut ls[change.issue.id]);
            }
            for order in &other_pages {
                layout::solve(ls, order, []);
            }
        })
    })
}

pub(super) fn panel(ed: Editor, draft: Draft) -> View {
    const LIMIT: usize = 8;
    let Some(snapshot) = draft.get() else {
        return view();
    };
    let n = snapshot.len();
    let chosen = signal(vec![false; n]);
    let count = signal(0usize);
    let page = signal(0usize);
    let pages = n.div_ceil(LIMIT);
    let apply = snapshot.clone();
    view()
        .px(px(12.))
        .py(px(10.))
        .gap(px(8.))
        .child(
            row().child(bold("Review changes")).child(spacer()).child(
                text(move || format!("{} / {n}", count.get()))
                    .text_size(px(11.))
                    .text_color(rgb(tone(MUTED))),
            ),
        )
        .child(
            label("Choose edits. Locked layers, components and bound values are excluded.")
                .text_color(rgb(tone(MUTED))),
        )
        .child(
            row()
                .child(
                    button()
                        .h(px(24.))
                        .px(px(6.))
                        .test_id("Toggle all fixes")
                        .on_press(move || {
                            let on = count.get() != n;
                            batch(|| {
                                chosen.set(vec![on; n]);
                                count.set(if on { n } else { 0 });
                            });
                        })
                        .child(dynamic(move || {
                            label(if count.get() == n {
                                "Clear selection"
                            } else {
                                "Select all"
                            })
                        })),
                )
                .child(spacer())
                .child(result_pager(page, pages)),
        )
        .child(divider())
        .child(dynamic(move || {
            let start = page.get() * LIMIT;
            view().children((start..n.min(start + LIMIT)).map(|i| {
                let change = &snapshot[i];
                let id = change.issue.id;
                let checked = move || chosen.with(|v| v[i]);
                row()
                    .gap(px(6.))
                    .h(px(42.))
                    .child(
                        button()
                            .h(px(32.))
                            .w(px(24.))
                            .test_id(&format!("Toggle fix {i}"))
                            .on_press(move || {
                                let next = !checked();
                                batch(|| {
                                    chosen.update(|v| v[i] = next);
                                    count.update(|v| if next { *v += 1 } else { *v -= 1 });
                                });
                            })
                            .child(
                                outline()
                                    .w(px(16.))
                                    .h(px(16.))
                                    .justify_center()
                                    .bg(move || rgb(if checked() { BLUE } else { tone(PAPER) }))
                                    .child(when(checked, || icon(glyph!("check"), 12., PAPER))),
                            ),
                    )
                    .child(
                        button()
                            .flex_1()
                            .items_start()
                            .h(px(40.))
                            .px(px(5.))
                            .gap(px(2.))
                            .test_id(&format!("Preview fix {i}"))
                            .on_press(move || {
                                if let Some(p) = ed.layers.with(|ls| ls.get(id).map(|l| l.page)) {
                                    ed.switch(p);
                                    ed.center_layer(id);
                                }
                            })
                            .child(
                                text(ed.pages.with(|pages| {
                                    format!(
                                        "{} / {}",
                                        ed.layers
                                            .with(|ls| ls.get(id).and_then(|l| pages.get(l.page)))
                                            .map_or("", String::as_str),
                                        change.name
                                    )
                                }))
                                .number_of_lines(1)
                                .text_size(px(11.))
                                .text_color(rgb(tone(INK))),
                            )
                            .child(if let Some((before, after)) = change.colors {
                                let chip = |color: u32| {
                                    row()
                                        .gap(px(4.))
                                        .child(
                                            view()
                                                .w(px(12.))
                                                .h(px(12.))
                                                .rounded(px(3.))
                                                .bg(rgb(color))
                                                .border_1()
                                                .border_color(rgb(tone(LINE))),
                                        )
                                        .child(
                                            text(format!("#{color:06X}"))
                                                .text_size(px(11.))
                                                .text_color(rgb(tone(INK))),
                                        )
                                };
                                row()
                                    .gap(px(5.))
                                    .child(chip(before))
                                    .child(text("→").text_size(px(11.)))
                                    .child(chip(after))
                            } else {
                                row().child(
                                    text(detail(change.issue))
                                        .text_size(px(11.))
                                        .text_color(rgb(tone(MUTED))),
                                )
                            }),
                    )
            }))
        }))
        .child(divider())
        .child(
            row()
                .gap(px(6.))
                .child(
                    button()
                        .flex_1()
                        .h(px(28.))
                        .test_id("Cancel fixes")
                        .on_press(move || draft.set(None))
                        .child(label("Cancel")),
                )
                .child(
                    primary_button()
                        .flex_1()
                        .h(px(28.))
                        .test_id("Apply fixes")
                        .opacity(move || if count.get() == 0 { 0.45_f32 } else { 1. })
                        .on_press(move || {
                            if count.get() == 0 {
                                return;
                            }
                            let edits = chosen.with(|flags| {
                                apply
                                    .iter()
                                    .zip(flags)
                                    .filter(|(_, on)| **on)
                                    .map(|(edit, _)| edit.clone())
                                    .collect::<Vec<_>>()
                            });
                            let result = commit(ed, &edits);
                            draft.set(None);
                            ed.notify(result.err().unwrap_or("Changes applied"));
                        })
                        .child(label("Apply changes").text_color(rgb(PAPER))),
                ),
        )
}

#[test]
fn layout_review_is_atomic_undoable_and_design_only() {
    let runtime = ui::element::Runtime::default();
    let _guard = runtime.enter();
    let (owner, ()) = ui::element::create_root(|| {
        let ed = Editor::new(None);
        ed.project_open.set(true);
        ed.pages.set(vec!["One".into(), "Two".into()]);
        ed.backgrounds.set(vec![document::Background::default(); 2]);
        let mut layers = [Layer::new("One", 0), Layer::new("Two", 1)];
        layers[0].radius = 3;
        layers[1].radius = 7;
        let bg = document::Background::default();
        let mut edits = Vec::new();
        for id in 0..2 {
            let issues = checks::scan(&layers, &[id], &bg);
            edits.extend(fixes::plan(&layers, &[id], &bg, issues.iter()));
        }
        assert_eq!(edits.len(), 2);
        ed.layers.set(layers.to_vec());
        ed.order.set(vec![0, 1]);
        ed.select(vec![0]);
        ed.motion.mode.set(3);
        assert!(commit(ed, &edits).is_err());
        ed.motion.mode.set(1);
        ed.layers.update(|ls| ls[1].name = "Changed".into());
        assert!(commit(ed, &edits).is_err());
        assert_eq!(ed.get(0).radius, 3);
        ed.layers.set(layers.to_vec());
        commit(ed, &edits).unwrap();
        assert_eq!((ed.get(0).radius, ed.get(1).radius), (4, 8));
        ed.history(false);
        assert_eq!((ed.get(0).radius, ed.get(1).radius), (3, 7));
        ed.history(true);
        assert_eq!((ed.get(0).radius, ed.get(1).radius), (4, 8));
    });
    owner.dispose();
}
