use super::*;
use std::collections::BTreeMap;

type Transfers = BTreeMap<u64, Option<u64>>;
pub(super) fn commit(ed: Editor, mut next: Vec<Status>, moves: &Transfers) -> bool {
    if !can_edit(ed) || !statuses::valid(&next) {
        return false;
    }
    let old = ed.statuses.get();
    if next == old {
        return true;
    }
    let mut groups = BTreeMap::<u64, Vec<usize>>::new();
    let mut stale = Vec::new();
    if old.iter().any(|s| !next.iter().any(|n| n.id == s.id)) {
        let live = ed.order.with(|ids| {
            ids.iter()
                .copied()
                .collect::<std::collections::HashSet<_>>()
        });
        ed.layers.with(|ls| {
            for (i, l) in ls.iter().enumerate() {
                if let Some(id) = l.status_id
                    && !next.iter().any(|s| s.id == id)
                {
                    if !live.contains(&i) {
                        stale.push(i);
                        continue;
                    }
                    groups.entry(id).or_default().push(i)
                }
            }
        });
    }
    for id in groups.keys() {
        let Some(target) = moves.get(id) else {
            return false;
        };
        if target.is_some_and(|id| !next.iter().any(|s| s.id == id)) {
            return false;
        }
    }
    let now = comments::now();
    for s in &mut next {
        if !old.contains(s) {
            s.updated_at = now;
            s.updated_by = author(ed)
        }
    }
    ed.checkpoint();
    batch(|| {
        if !stale.is_empty() {
            ed.layers.update(|ls| {
                for i in stale {
                    ls[i].clear_status()
                }
            });
        }
        for (id, ids) in groups {
            let target = moves[&id].and_then(|to| next.iter().find(|s| s.id == to));
            assign(ed, &ids, target, "")
        }
        ed.statuses.set(next);
    });
    true
}
fn action(id: &str, title: &str, click: impl Fn() + 'static) -> View {
    button()
        .test_id(id)
        .h(px(26.))
        .px(px(7.))
        .rounded(px(5.))
        .hover(|v| v.bg(rgb(tone(GRAY))))
        .on_press(click)
        .child(
            text(title.to_owned())
                .number_of_lines(1)
                .text_size(px(12.))
                .text_color(rgb(tone(INK))),
        )
}
pub(in crate::interface::menu) fn manage(ed: Editor) -> View {
    if !can_edit(ed) {
        return modal(
            ed,
            "Edit statuses",
            420.,
            "Close statuses",
            view().p(px(16.)).child(label("Read-only preview")),
        );
    }
    let draft = signal(ed.statuses.get());
    let moves = signal(Transfers::new());
    let error = signal(false);
    let ids = computed(move || draft.with(|v| v.iter().map(|s| s.id).collect::<Vec<_>>()));
    let mut counts = BTreeMap::<u64, usize>::new();
    ed.order.with(|order| {
        ed.layers.with(|ls| {
            for &i in order {
                if let Some(id) = ls[i].status_id {
                    *counts.entry(id).or_default() += 1
                }
            }
        })
    });
    let list = dynamic(move || {
        let keys = ids.get();
        let mut body = view().gap(px(5.));
        for (pos, &id) in keys.iter().enumerate() {
            let s = draft.with_untracked(|v| v[pos].clone());
            let shift = move |up: bool| {
                draft.update(|v| {
                    if let Some(at) = v.iter().position(|s| s.id == id) {
                        let to = if up {
                            at.saturating_sub(1)
                        } else {
                            (at + 1).min(v.len() - 1)
                        };
                        v.swap(at, to)
                    }
                })
            };
            let count = counts.get(&id).copied().unwrap_or_default();
            let line = row()
                .gap(px(5.))
                .h(px(32.))
                .child(dynamic(move || {
                    dot(draft.with(|v| {
                        v.iter()
                            .find(|s| s.id == id)
                            .map_or(MUTED, |s| s.color.min(0xffffff))
                    }))
                }))
                .child(
                    input()
                        .test_id(&format!("status-name-{id}"))
                        .default_value(name(&s))
                        .flex_1()
                        .px(px(6.))
                        .h(px(28.))
                        .rounded(px(5.))
                        .bg(rgb(tone(GRAY)))
                        .text_size(px(12.))
                        .text_color(rgb(tone(INK)))
                        .on_change(move |name: &str| {
                            draft.update(|v| {
                                if let Some(s) = v.iter_mut().find(|s| s.id == id) {
                                    s.name = name.to_owned()
                                }
                            })
                        }),
                )
                .child(
                    input()
                        .test_id(&format!("status-color-{id}"))
                        .default_value(format!("#{:06X}", s.color))
                        .px(px(5.))
                        .w(px(82.))
                        .h(px(28.))
                        .rounded(px(5.))
                        .bg(rgb(tone(GRAY)))
                        .text_size(px(12.))
                        .text_color(rgb(tone(INK)))
                        .on_change(move |value: &str| {
                            draft.update(|v| {
                                if let Some(s) = v.iter_mut().find(|s| s.id == id) {
                                    let hex = value.trim().trim_start_matches('#');
                                    s.color = if hex.len() == 6 {
                                        u32::from_str_radix(hex, 16).unwrap_or(u32::MAX)
                                    } else {
                                        u32::MAX
                                    }
                                }
                            })
                        }),
                )
                .child(
                    text(count.to_string())
                        .w(px(30.))
                        .text_size(px(11.))
                        .text_color(rgb(tone(MUTED))),
                )
                .child(action(&format!("status-up-{id}"), "↑", move || {
                    shift(true)
                }))
                .child(action(&format!("status-down-{id}"), "↓", move || {
                    shift(false)
                }))
                .child(if matches!(id, READY | DONE) {
                    center().w(px(24.)).child(icon(glyph!("code"), 14., MUTED))
                } else {
                    action(&format!("status-delete-{id}"), "−", move || {
                        draft.update(|v| v.retain(|s| s.id != id));
                        moves.update(|m| {
                            m.retain(|_, to| *to != Some(id));
                        });
                    })
                });
            body = body.child(line)
        }
        for s in ed.statuses.get() {
            let id = s.id;
            let count = counts.get(&id).copied().unwrap_or(0);
            if count == 0 || keys.contains(&id) {
                continue;
            }
            body = body
                .child(divider())
                .child(
                    text(format!("{} · {} →", name(&s), count))
                        .text_size(px(12.))
                        .text_color(rgb(tone(INK))),
                )
                .child(dynamic(move || {
                    let to = moves.with(|m| m.get(&id).copied());
                    let labels = draft.get();
                    let title = match to {
                        None => tr("Move to").to_owned(),
                        Some(None) => tr("None").to_owned(),
                        Some(Some(j)) => labels
                            .iter()
                            .find(|s| s.id == j)
                            .map(name)
                            .unwrap_or_default(),
                    };
                    let mut destinations = vec![None];
                    destinations.extend(labels.iter().map(|s| Some(s.id)));
                    let next = to
                        .and_then(|id| destinations.iter().position(|x| *x == id))
                        .map_or(0, |i| (i + 1) % destinations.len());
                    action(
                        &format!("status-target-{id}"),
                        &format!("{}  ›", title),
                        move || {
                            moves.update(|m| {
                                m.insert(id, destinations[next]);
                            })
                        },
                    )
                }))
        }
        body
    });
    let body = view()
        .p(px(14.))
        .gap(px(10.))
        .child(
            scroll()
                .h(px((window().height.0 - 240.).clamp(110., 350.)))
                .child(list),
        )
        .child(when(
            move || error.get(),
            move || label("Check status names, colors and destinations").text_color(rgb(0xd64040)),
        ))
        .child(
            row()
                .child(action("Add status", tr("Add status"), move || {
                    draft.update(|v| {
                        if v.len() >= statuses::LIMIT {
                            error.set(true);
                            return;
                        }
                        let mut id = project::archive::fresh();
                        while id < 8 || v.iter().any(|s| s.id == id) {
                            id = project::archive::fresh()
                        }
                        v.push(Status {
                            id,
                            name: String::new(),
                            color: 0x1683ea,
                            updated_at: 0,
                            updated_by: None,
                        })
                    })
                }))
                .child(spacer())
                .child(
                    primary_button()
                        .test_id("Apply statuses")
                        .h(px(28.))
                        .px(px(12.))
                        .on_press(move || {
                            if commit(ed, draft.get(), &moves.get()) {
                                ed.dismiss_popup()
                            } else {
                                error.set(true)
                            }
                        })
                        .child(bold("Apply").text_color(rgb(PAPER))),
                ),
        );
    modal(ed, "Edit statuses", 490., "Close statuses", body)
}
