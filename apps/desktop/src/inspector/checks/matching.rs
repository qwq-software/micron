//! Review a fixed scope so centering a layer cannot change a pending batch.
use super::*;
use micron_document::checks::matching::{Field, Group, groups_for_style};
use micron_document::checks::usage::Style as UsageStyle;
use std::rc::Rc;
pub(super) type Draft = Signal<Option<(Option<UsageStyle>, Rc<Vec<Group>>, Option<Rc<Report>>)>>;

fn scan(ed: Editor, scope: bool, style: Option<UsageStyle>) -> Vec<Group> {
    let mask = if scope {
        let roots = ed.ids();
        if roots.is_empty() {
            return vec![];
        }
        Some(ed.branch_mask(roots))
    } else {
        None
    };
    ed.layers.with(|layers| {
        ed.stacking.with(|order| {
            ed.backgrounds.with(|pages| {
                ed.vars.with(|vars| {
                    groups_for_style(layers, order, pages, vars, mask.as_deref(), style)
                })
            })
        })
    })
}

pub(super) fn start(ed: Editor, scope: bool, draft: Draft, style: Option<UsageStyle>) {
    start_filtered(ed, scope, draft, style, None)
}

// Keep only the exact layer/property pairs shown in the report. Reuse the
// same scope when validating the preview against a newer document.
fn filtered(
    ed: Editor,
    scope: bool,
    style: Option<UsageStyle>,
    report: Option<&Report>,
) -> Vec<Group> {
    let mut groups = scan(ed, scope, style);
    if let Some(report) = report {
        let allowed = report
            .iter()
            .filter(|i| options::VARIABLE_RULES.contains(&i.rule))
            .filter_map(|i| Some((i.id, Field::ALL[i.part?])))
            .collect::<std::collections::HashSet<_>>();
        for group in &mut groups {
            group
                .targets
                .retain(|(id, _)| allowed.contains(&(*id, group.field)));
        }
        groups.retain(|g| !g.targets.is_empty());
        groups.sort_by_key(|g| std::cmp::Reverse(g.targets.len()));
    }
    groups
}

pub(super) fn start_filtered(
    ed: Editor,
    scope: bool,
    draft: Draft,
    style: Option<UsageStyle>,
    report: Option<Rc<Report>>,
) {
    if !review::writable(ed) {
        return;
    }
    let groups = filtered(ed, scope, style, report.as_deref());
    if groups.is_empty() {
        ed.notify("No matching variables");
        return;
    }
    draft.set(Some((style, Rc::new(groups), report)));
}

fn commit(
    ed: Editor,
    scope: bool,
    style: Option<UsageStyle>,
    groups: &[Group],
    picks: &[Option<u64>],
    report: Option<&Report>,
) -> Result<(), &'static str> {
    if picks.iter().all(Option::is_none) {
        return Err("No changes");
    }
    // Compare group membership, mode, candidate IDs and labels again, even
    // when a remote edit did not change the number of matches.
    if !review::writable(ed)
        || groups.len() != picks.len()
        || filtered(ed, scope, style, report) != groups
        || groups
            .iter()
            .zip(picks)
            .any(|(g, p)| p.is_some_and(|id| !g.candidates.iter().any(|v| v.id == id)))
    {
        return Err("Design changed. Review again.");
    }
    let before = ed.snapshot();
    ed.motion.stop();
    ed.layer_transaction(before, || {
        ed.layers.update(|layers| {
            for (group, pick) in groups.iter().zip(picks) {
                if let Some(id) = pick {
                    for &(index, _) in &group.targets {
                        layers[index].bindings.insert(group.field.key().into(), *id);
                    }
                }
            }
        })
    })
}

fn title_for(field: Field) -> &'static str {
    match field {
        Field::Radius => "Corner radius",
        Field::Gap => "Gap",
        Field::Stroke => "Stroke weight",
        Field::Fill => "Fill",
        Field::FontSize => "Font size",
        Field::LineHeight => "Line height",
    }
}

pub(super) fn pager(index: Signal<usize>, len: usize) -> View {
    row()
        .gap(px(4.))
        .child(
            button()
                .w(px(24.))
                .h(px(24.))
                .tooltip(tip("Previous result"))
                .on_press(move || index.update(|i| *i = (*i + len - 1) % len))
                .child(icon(glyph!("chevron-right"), 14., INK).rotate(deg(180.))),
        )
        .child(
            text(move || format!("{} / {len}", index.get() + 1))
                .text_size(px(11.))
                .text_color(rgb(tone(MUTED))),
        )
        .child(
            button()
                .w(px(24.))
                .h(px(24.))
                .tooltip(tip("Next result"))
                .on_press(move || index.update(|i| *i = (*i + 1) % len))
                .child(icon(glyph!("chevron-right"), 14., INK)),
        )
}

fn candidates(groups: Rc<Vec<Group>>, i: usize, picks: Signal<Vec<Option<u64>>>) -> View {
    const LIMIT: usize = 6;
    let page = signal(0usize);
    let pages = groups[i].candidates.len().div_ceil(LIMIT);
    view()
        .gap(px(4.))
        .child(
            row()
                .child(bold("Variables"))
                .child(spacer())
                .when(pages > 1, |v| v.child(pager(page, pages))),
        )
        .child(dynamic(move || {
            view().gap(px(2.)).children(
                groups[i]
                    .candidates
                    .iter()
                    .skip(page.get() * LIMIT)
                    .take(LIMIT)
                    .map(|v| {
                        let id = v.id;
                        let active = move || picks.with(|p| p[i] == Some(id));
                        let name = if v.alias.is_some() {
                            format!("↗ {}", v.label)
                        } else {
                            v.label.clone()
                        };
                        button()
                            .flex_row()
                            .h(px(30.))
                            .px(px(6.))
                            .gap(px(4.))
                            .test_id(&format!("Match variable {id}"))
                            .tooltip(
                                view().rounded(px(5.)).p(px(6.)).bg(rgb(MENU_BG)).child(
                                    text(format!("{name} · {id}"))
                                        .text_color(rgb(PAPER))
                                        .text_size(px(11.)),
                                ),
                            )
                            .bg(move || rgb(tone(if active() { SELECT } else { PAPER })))
                            .hover(|s| s.bg(rgb(tone(GRAY))))
                            .on_press(move || {
                                picks.update(|p| {
                                    p[i] = if p[i] == Some(id) { None } else { Some(id) }
                                })
                            })
                            .child(
                                view().flex_1().child(
                                    text(name)
                                        .number_of_lines(1)
                                        .text_size(px(11.))
                                        .text_color(rgb(tone(INK))),
                                ),
                            )
                            .child(when(active, || icon(glyph!("check"), 14., INK)))
                    }),
            )
        }))
}

fn card(
    ed: Editor,
    style: Option<UsageStyle>,
    groups: Rc<Vec<Group>>,
    i: usize,
    picks: Signal<Vec<Option<u64>>>,
) -> View {
    let group = &groups[i];
    let target = signal(0usize);
    let n = group.targets.len();
    let field = group.field;
    let value = group.value;
    let names = groups.clone();
    let locations = groups.clone();
    let display = if field == Field::Fill {
        match style.and_then(|s| s.alpha) {
            Some(a) if a != 100 => format!("#{value:06X} · {a}%"),
            _ => format!("#{value:06X}"),
        }
    } else {
        format!("{value} px")
    };
    view()
        .gap(px(8.))
        .child(
            row()
                .gap(px(6.))
                .child(bold(title_for(field)))
                .child(spacer())
                .when(field == Field::Fill, |v| {
                    v.child(
                        view()
                            .w(px(14.))
                            .h(px(14.))
                            .rounded(px(3.))
                            .border_1()
                            .border_color(rgb(tone(LINE)))
                            .bg(rgb(value)),
                    )
                })
                .child(text(display).text_size(px(11.)).text_color(rgb(tone(INK)))),
        )
        .when(!group.mode.is_empty(), |v| {
            v.child(
                text(group.mode.clone())
                    .number_of_lines(1)
                    .text_size(px(11.))
                    .text_color(rgb(tone(MUTED))),
            )
        })
        .child(
            row()
                .child(label("Layers"))
                .child(spacer())
                .child(pager(target, n)),
        )
        .child(
            outline()
                .h(px(28.))
                .px(px(6.))
                .gap(px(4.))
                .tooltip(tip("Locate layer"))
                .test_id("Locate variable match")
                .on_press(move || ed.center_layer(locations[i].targets[target.get()].0))
                .child(
                    view().flex_1().child(
                        text(move || {
                            ed.layers.with(|ls| {
                                ls.get(names[i].targets[target.get()].0)
                                    .map(|l| l.name.clone())
                                    .unwrap_or_default()
                            })
                        })
                        .number_of_lines(1)
                        .text_size(px(11.))
                        .text_color(rgb(tone(INK))),
                    ),
                )
                .child(icon(glyph!("chevron-right"), 14., MUTED)),
        )
        .child(divider())
        .child(candidates(groups, i, picks))
}

pub(super) fn panel(ed: Editor, scoped: ui::element::Memo<bool>, draft: Draft) -> View {
    let Some((style, groups, report)) = draft.get() else {
        return view();
    };
    let n = groups.len();
    let index = signal(0usize);
    let picks = signal(vec![None::<u64>; n]);
    let select = groups.clone();
    let apply = groups.clone();
    let counts = groups.clone();
    let total = computed(move || {
        picks.with(|p| {
            p.iter()
                .zip(counts.iter())
                .filter(|(choice, _)| choice.is_some())
                .map(|(_, g)| g.targets.len())
                .sum::<usize>()
        })
    });
    view()
        .px(px(12.))
        .py(px(10.))
        .gap(px(10.))
        .child(
            row().child(bold("Match variables")).child(spacer()).child(
                button()
                    .h(px(24.))
                    .px(px(5.))
                    .test_id("Close variable matches")
                    .on_press(move || draft.set(None))
                    .child(label("Back")),
            ),
        )
        .child(
            label("Each choice binds all matching layers in this group.")
                .text_color(rgb(tone(MUTED))),
        )
        .child(
            row()
                .child(
                    button()
                        .h(px(24.))
                        .px(px(5.))
                        .test_id("Select unique matches")
                        .on_press(move || {
                            picks.update(|p| {
                                for (choice, g) in p.iter_mut().zip(select.iter()) {
                                    if let [candidate] = g.candidates.as_slice() {
                                        *choice = Some(candidate.id);
                                    }
                                }
                            })
                        })
                        .child(label("Select unique matches")),
                )
                .child(spacer())
                .child(
                    button()
                        .h(px(24.))
                        .px(px(5.))
                        .on_press(move || picks.set(vec![None; n]))
                        .child(label("Clear selection")),
                ),
        )
        .child(divider())
        .child(
            row()
                .child(label(if scoped.get() {
                    "Selection"
                } else {
                    "Current page"
                }))
                .child(spacer())
                .child(pager(index, n)),
        )
        .child(dynamic(move || {
            card(ed, style, groups.clone(), index.get(), picks)
        }))
        .child(divider())
        .child(
            primary_button()
                .h(px(28.))
                .test_id("Bind variables")
                .opacity(move || if total.get() == 0 { 0.45_f32 } else { 1. })
                .on_press(move || {
                    if total.get() == 0 {
                        return;
                    }
                    let result = commit(
                        ed,
                        scoped.get(),
                        style,
                        &apply,
                        &picks.get(),
                        report.as_deref(),
                    );
                    draft.set(None);
                    ed.notify(result.err().unwrap_or("Variables bound"));
                })
                .child(
                    text(move || format!("{} ({})", tr("Bind variables"), total.get()))
                        .text_size(px(11.))
                        .text_color(rgb(PAPER)),
                ),
        )
}

#[test]
fn matching_is_atomic_and_rejects_stale_or_wrong_candidates() {
    let runtime = ui::element::Runtime::default();
    let _guard = runtime.enter();
    let (owner, ()) = ui::element::create_root(|| {
        let ed = Editor::new(None);
        ed.project_open.set(true);
        let mut a = Layer::new("Card", 0);
        a.radius = 4;
        ed.layers.set(vec![a.clone(), a.clone()]);
        ed.order.set(vec![0, 1]);
        ed.select(vec![0]);
        ed.vars.set(variables::defaults());
        let report = Report::new([Issue {
            id: 1,
            rule: Rule::UnboundLayout,
            part: Field::ALL.iter().position(|f| *f == Field::Radius),
            actual: 4.,
            minimum: 0.,
        }]);
        let preview = filtered(ed, false, None, Some(&report));
        assert_eq!(preview[0].targets.len(), 1);
        commit(ed, false, None, &preview, &[Some(0)], Some(&report)).unwrap();
        assert!(ed.get(0).bindings.is_empty());
        assert_eq!(ed.get(1).bindings["Radius"], 0);
        ed.history(false);
        let group = scan(ed, false, None);
        assert_eq!(group.len(), 1);
        assert_eq!(group[0].targets.len(), 2);
        assert_eq!(scan(ed, true, None)[0].targets.len(), 1);
        assert!(commit(ed, false, None, &group, &[Some(99)], None).is_err());
        ed.layers.update(|ls| ls[1].radius = 2);
        assert!(commit(ed, false, None, &group, &[Some(0)], None).is_err());
        assert!(ed.get(0).bindings.is_empty());
        ed.layers.update(|ls| ls[1].radius = 4);
        commit(ed, false, None, &group, &[Some(0)], None).unwrap();
        for id in 0..2 {
            assert_eq!(ed.get(id).bindings["Radius"], 0);
            assert_eq!(ed.get(id).radius, 4);
        }
        assert!(scan(ed, false, None).is_empty());
        ed.history(false);
        assert!(ed.get(0).bindings.is_empty() && ed.get(1).bindings.is_empty());
    });
    owner.dispose();
}
