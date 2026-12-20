use super::*;
use document::{
    DevUpdate, DevelopmentStatus as Status,
    statuses::{self, DONE, READY},
};
mod manager;
pub(super) use manager::manage;

fn can_edit(_ed: Editor) -> bool {
    true
}
fn author(_ed: Editor) -> Option<String> {
    Some("Local".into())
}
pub(crate) fn eligible(l: &Layer) -> bool {
    l.component || l.instance || l.kind == 5 || (l.kind == 1 && !l.is_group)
}
fn targets(ed: Editor) -> Vec<usize> {
    if !can_edit(ed) {
        return vec![];
    }
    ed.ids()
        .into_iter()
        .filter(|&i| {
            ed.layers
                .with(|ls| ls.get(i).is_some_and(|l| eligible(l) && !l.locked))
                && !ed.ancestors_match(i, |_, l| l.locked)
        })
        .collect()
}
pub(crate) fn status(ed: Editor, l: &Layer) -> Option<Status> {
    let id = l.status_id?;
    ed.statuses
        .with(|all| all.iter().find(|s| s.id == id).cloned())
}
fn name(s: &Status) -> String {
    if s.id <= 7 {
        tr(&s.name).to_owned()
    } else {
        s.name.clone()
    }
}
fn dot(color: u32) -> View {
    view().w(px(9.)).h(px(9.)).rounded(px(5.)).bg(rgb(color))
}
pub(crate) fn badge(s: &Status) -> View {
    row().gap(px(6.)).child(dot(s.color)).child(
        text(name(s))
            .number_of_lines(1)
            .text_size(px(11.))
            .text_color(rgb(tone(INK))),
    )
}
pub(crate) fn manage_button(ed: Editor) -> View {
    row().gap(px(theme::GAP)).children(
        [
            ("Browse statuses", glyph!("list")),
            ("Edit statuses", glyph!("adjustments")),
        ]
        .map(move |(name, glyph)| {
            feedback(outline())
                .flex_1()
                .h(px(theme::CONTROL))
                .justify_center()
                .gap(px(4.))
                .px(px(4.))
                .test_id(name)
                .tooltip(tip(name))
                .hover(|v| v.bg(rgb(tone(theme::HOVER))))
                .active(|v| v.bg(rgb(tone(theme::FIELD_HOVER))))
                .on_press(move || ed.popup.set(name))
                .child(icon(glyph, 14., MUTED).flex_shrink_0())
                .child(label(name).number_of_lines(1).flex_shrink(1.))
        }),
    )
}
pub(crate) fn selection(ed: Editor, i: usize) -> View {
    if ed.motion.mode.get() != 0
        || ed.vector.get().is_some()
        || ed.layers.with(|ls| ls.get(i).is_none_or(|l| l.kind == 5))
    {
        return view();
    }
    let Some(id) = ed.ids().into_iter().find(|&j| eligible(&ed.get(j))) else {
        return view();
    };
    row().h(px(38.)).px(px(8.)).child(button_for(ed, id))
}
// Compare only when opening or confirming handoff, never while dragging.
// Keep the working buffer bounded by the largest individual layer.
fn fingerprint(ed: Editor, i: usize) -> [u8; 32] {
    let mut hash = [0; 32];
    let mut bytes = Vec::new();
    for id in ed
        .page_index
        .with(|idx| idx.branch(ed.get(i).page, i).to_vec())
    {
        let mut layer = ed.get(id);
        layer.clear_status();
        layer.locked = false;
        bytes.clear();
        bytes.extend_from_slice(&hash);
        if serde_json::to_writer(&mut bytes, &layer).is_ok() {
            hash = micron_project::digest(&bytes);
        }
    }
    hash
}

fn assign(ed: Editor, ids: &[usize], next: Option<&Status>, note: &str) {
    let time = comments::now();
    let by = author(ed);
    let updates = ids
        .iter()
        .map(|&i| {
            (
                i,
                next.map(|s| DevUpdate {
                    status_id: s.id,
                    status_name: s.name.clone(),
                    updated_by: by.clone(),
                    note: note.trim().to_owned(),
                    time,
                    revision: fingerprint(ed, i),
                }),
            )
        })
        .collect::<Vec<_>>();
    ed.layers.update(|ls| {
        for (i, update) in updates {
            if let Some(u) = update {
                ls[i].status_id = Some(u.status_id);
                ls[i].dev_updates.push(u)
            } else {
                ls[i].clear_status()
            }
        }
    });
    if ed.ui.inspect.focus.get().is_some_and(|i| ids.contains(&i))
        && next.is_none_or(|s| !matches!(s.id, READY | DONE))
    {
        ed.ui.inspect.focus.set(None)
    }
}
fn apply(ed: Editor, id: Option<u64>, note: String) {
    let mut ids = targets(ed);
    let next = id.and_then(|id| {
        ed.statuses
            .with(|all| all.iter().find(|s| s.id == id).cloned())
    });
    if id.is_some() && next.is_none() {
        return;
    }
    if next.is_none() {
        ids.retain(|&i| ed.get(i).status_id.is_some())
    }
    if ids.is_empty() || note.len() > 8192 {
        return;
    }
    ed.checkpoint();
    assign(ed, &ids, next.as_ref(), &note);
    ed.dismiss_popup()
}
pub(crate) fn button_for(ed: Editor, i: usize) -> AnyElement {
    dynamic(move || {
        let l = ed.get(i);
        if !eligible(&l) {
            return view();
        }
        let current = status(ed, &l);
        let mixed = ed.ids().into_iter().any(|j| {
            let item = ed.get(j);
            eligible(&item) && item.status_id != l.status_id
        });
        let mut btn = button()
            .test_id("Ready for dev")
            .on_press(move || ed.popup.set("Dev status"));
        if ed.motion.mode.get() == 3 {
            let color = current.as_ref().map_or(MUTED, |s| s.color);
            return btn
                .tooltip(tip("Dev status"))
                .w(px(24.))
                .h(px(24.))
                .when(current.is_some(), |v| v.bg(rgba((color << 8) | 32)))
                .child(icon(glyph!("code"), 16., color));
        }
        btn = btn.flex_row().gap(px(6.)).px(px(8.)).h(px(28.));
        if mixed {
            btn = btn.child(label("Mixed"))
        } else if let Some(s) = current {
            btn = btn.child(badge(&s))
        } else {
            btn = btn
                .child(icon(glyph!("code"), 16., MUTED))
                .child(label("Dev status"))
        }
        btn.child(down())
    })
}

pub(super) fn dialog(ed: Editor, list: bool) -> View {
    if list {
        modal(
            ed,
            "Ready for dev",
            540.,
            "Close handoff",
            browser(ed, true),
        )
    } else {
        modal(ed, "Dev status", 396., "Close handoff", status_form(ed))
    }
}
fn status_form(ed: Editor) -> View {
    let Some(i) = ed.selected.get() else {
        return view();
    };
    let layer = ed.get(i);
    let ids = targets(ed);
    let note = signal(String::new());
    let chosen = signal(if ed.others.with(Vec::is_empty) {
        layer.status_id.unwrap_or(READY)
    } else {
        READY
    });
    let mut form = view().p(px(14.)).gap(px(8.));
    if ed.ids().len() > 1 {
        form = form.child(
            text(format!(
                "{} / {}  ·  {}",
                ids.len(),
                ed.ids().len(),
                tr("Editable layers")
            ))
            .text_size(px(12.))
            .text_color(rgb(tone(INK))),
        );
    } else {
        form = form.child(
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
                )
            }
            form = form.child(
                scroll()
                    .h(px((layer.dev_updates.len() * 48).min(98) as f32))
                    .child(view().gap(px(6.)).children(
                        layer.dev_updates.iter().rev().take(100).map(|u| {
                            let mut s = ed
                                .statuses
                                .with(|all| all.iter().find(|s| s.id == u.status_id).cloned())
                                .unwrap_or(Status {
                                    id: u.status_id,
                                    name: String::new(),
                                    color: MUTED,
                                    updated_at: 0,
                                    updated_by: None,
                                });
                            if !u.status_name.is_empty() {
                                s.name = u.status_name.clone()
                            }
                            view()
                                .gap(px(2.))
                                .child(
                                    row().child(badge(&s)).child(spacer()).child(
                                        text(format!(
                                            "{}  {}",
                                            u.updated_by.as_deref().unwrap_or(""),
                                            comments::relative_time(u.time)
                                        ))
                                        .text_size(px(11.))
                                        .text_color(rgb(tone(MUTED))),
                                    ),
                                )
                                .child(
                                    text(u.note.clone())
                                        .text_size(px(11.))
                                        .text_color(rgb(tone(INK))),
                                )
                        }),
                    )),
            )
        }
        if layer.handoff() && ed.motion.mode.get() == 3 {
            form =
                form.child(item("Show in focus view", move || focus(ed, i)).test_id("Focus design"))
        }
    }
    if ids.is_empty() {
        return form;
    }
    let all = ed.statuses.get();
    let mut choices = view().gap(px(2.));
    for pair in all.chunks(2) {
        let mut line = row().gap(px(4.));
        for s in pair {
            let id = s.id;
            line = line.child(
                button()
                    .test_id(&format!("choose-status-{id}"))
                    .flex_1()
                    .flex_row()
                    .px(px(8.))
                    .rounded(px(5.))
                    .h(px(28.))
                    .bg(move || rgb(tone(if chosen.get() == id { SELECT } else { GRAY })))
                    .on_press(move || chosen.set(id))
                    .child(badge(s)),
            )
        }
        choices = choices.child(line)
    }
    let marked = ids.iter().any(|&j| ed.get(j).status_id.is_some());
    form.child(
        scroll()
            .h(px((all.len().div_ceil(2) as f32 * 30.).min(152.)))
            .child(choices),
    )
    .child(manage_button(ed))
    .child(
        input()
            .test_id("Dev note")
            .multiline(true)
            .h(px(54.))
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
            .when(marked, |v| {
                v.child(
                    button()
                        .test_id("Remove dev status")
                        .tooltip(tip("Remove dev status"))
                        .w(px(28.))
                        .h(px(28.))
                        .child(icon(glyph!("trash"), 16., INK))
                        .on_press(move || apply(ed, None, String::new())),
                )
            })
            .child(spacer())
            .when(layer.handoff(), |v| {
                v.child(
                    button()
                        .test_id("Complete design")
                        .px(px(8.))
                        .h(px(28.))
                        .child(label("Mark as completed"))
                        .on_press(move || apply(ed, Some(DONE), note.get())),
                )
            })
            .child(
                primary_button()
                    .test_id("Confirm ready")
                    .px(px(10.))
                    .h(px(28.))
                    .child(bold("Apply").text_color(rgb(PAPER)))
                    .on_press(move || apply(ed, Some(chosen.get()), note.get())),
            ),
    )
}
fn focus(ed: Editor, i: usize) {
    ed.dismiss_popup();
    ed.switch(ed.get(i).page);
    ed.reveal_layer(i);
    ed.focus(i);
    ed.fit(false);
    ed.ui
        .inspect
        .tab
        .set(crate::interface::menu::InspectTab::Properties);
    ed.ui.inspect.focus.set(Some(i));
}

pub(super) fn all_statuses(ed: Editor) -> View {
    modal(
        ed,
        "Browse statuses",
        540.,
        "Close handoff",
        browser(ed, false),
    )
}
fn browser(ed: Editor, handoff: bool) -> View {
    let filter = signal(None::<u64>);
    let order = signal(0usize);
    let mut choices = vec![(None, tr("All").to_string())];
    choices.extend(
        ed.statuses
            .get()
            .iter()
            .filter(|s| !handoff || matches!(s.id, READY | DONE))
            .map(|s| (Some(s.id), name(s))),
    );
    let mut tabs = view().gap(px(2.));
    for (k, (id, title)) in choices.into_iter().enumerate() {
        tabs = tabs.child(
            button()
                .h(px(26.))
                .px(px(8.))
                .test_id(&format!("status-filter-{k}"))
                .bg(move || rgb(tone(if filter.get() == id { GRAY } else { PAPER })))
                .on_press(move || filter.set(id))
                .child(
                    text(title)
                        .number_of_lines(1)
                        .text_size(px(11.))
                        .text_color(rgb(tone(INK))),
                ),
        );
    }
    let height = (window().height.0 - 180.).clamp(80., 360.);
    row()
        .p(px(12.))
        .gap(px(8.))
        .child(scroll().w(px(144.)).h(px(height)).child(tabs))
        .child(
            view()
                .flex_1()
                .child(
                    row().child(spacer()).child(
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
                .child(scroll().h(px(height - 28.)).child(dynamic(move || {
                    let mut ids = matching(ed, handoff, filter.get());
                    let sort = order.get();
                    ed.layers.with(|ls| match sort {
                        1 => ids.sort_by_key(|&i| ls[i].page),
                        2 => ids.sort_by_cached_key(|&i| ls[i].name.to_lowercase()),
                        _ => ids.sort_by_key(|&i| {
                            std::cmp::Reverse(ls[i].dev_updates.last().map(|u| u.time))
                        }),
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
                            .child(icon(
                                glyph!("code"),
                                16.,
                                status(ed, &l).map_or(MUTED, |s| s.color),
                            ))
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
                            .child(badge(&status(ed, &l).unwrap()))
                    }))
                }))),
        )
}

pub(crate) fn marked(ed: Editor) -> Vec<usize> {
    matching(ed, true, None)
}
fn matching(ed: Editor, handoff: bool, filter: Option<u64>) -> Vec<usize> {
    ed.layers.with(|ls| {
        ed.order.with(|ids| {
            ids.iter()
                .copied()
                .filter(|&i| {
                    ls.get(i).is_some_and(|l| {
                        eligible(l)
                            && (!handoff || l.handoff())
                            && l.status_id.is_some_and(|id| filter.is_none_or(|k| k == id))
                    })
                })
                .collect()
        })
    })
}

#[test]
fn status_migrations_preserve_handoff_identity_and_undo() {
    let runtime = ui::element::Runtime::default();
    let _guard = runtime.enter();
    let (owner, ()) = ui::element::create_root(|| {
        let ed = Editor::new(None);
        ed.project_open.set(true);
        let mut frame = Layer::new("design", 0);
        frame.kind = 1;
        let mut locked = frame.clone();
        locked.locked = true;
        ed.layers.set(vec![frame.clone(), frame, locked]);
        ed.order.set(vec![0, 1, 2]);
        ed.select(vec![0, 1, 2]);
        let mut items = ed.statuses.get();
        items.push(Status {
            id: 88,
            name: "QA".into(),
            color: 0x123456,
            updated_at: 0,
            updated_by: None,
        });
        assert!(manager::commit(ed, items.clone(), &Default::default()));
        ed.pages.update(|v| v.push("Mobile".into()));
        ed.backgrounds.update(|v| v.push(Default::default()));
        let mut remote = Layer::new("Mobile", 1);
        remote.kind = 1;
        remote.status_id = Some(88);
        ed.layers.update(|v| v.push(remote));
        ed.order.update(|v| v.push(3));
        apply(ed, Some(88), "review".into());
        assert_eq!(ed.get(0).status_id, Some(88));
        assert_eq!(ed.get(1).status_id, Some(88));
        assert!(ed.get(2).status_id.is_none());
        assert!(marked(ed).is_empty());
        assert_eq!(matching(ed, false, Some(88)), [0, 1, 3]);
        let revision = fingerprint(ed, 0);
        items.pop();
        items[3].name = "Ship it".into();
        assert!(!manager::commit(ed, items.clone(), &Default::default()));
        assert!(manager::commit(ed, items, &[(88, Some(READY))].into()));
        assert_eq!(marked(ed), [0, 1, 3]);
        assert_eq!(status(ed, &ed.get(0)).unwrap().name, "Ship it");
        assert_eq!(ed.get(1).dev_updates[0].note, "review");
        assert_eq!(fingerprint(ed, 0), revision);
        assert_ne!(ed.get(3).dev_updates.last().unwrap().revision, [0; 32]);
        ed.history(false);
        assert_eq!(ed.get(3).status_id, Some(88));
        assert_eq!(ed.get(1).status_id, Some(88));
        assert_eq!(ed.statuses.get().len(), 8);
        ed.history(true);
        assert_eq!(marked(ed), [0, 1, 3]);
    });
    owner.dispose()
}
