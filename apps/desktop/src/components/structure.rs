use crate::*;
use std::collections::{HashMap, HashSet};

// The layer array is append-only during editing. Keep live instance IDs stable,
// including when siblings change order or move under another frame.
// Build ordered lists for the master and instance roots only. A local slot
// child breaks ownership but remains part of its enclosing master's design.
struct Branches {
    members: Vec<Vec<usize>>,
    active: Vec<bool>,
    nested: Vec<bool>,
}
impl Branches {
    fn build(ls: &[Layer], order: &[usize], roots: &[(usize, usize)]) -> Self {
        let mut members = vec![vec![]; ls.len()];
        let mut active = vec![false; ls.len()];
        let mut master = vec![false; ls.len()];
        let mut instance = vec![false; ls.len()];
        for &(i, s) in roots {
            instance[i] = true;
            master[s] = true;
        }
        let mut nested = vec![false; ls.len()];
        for &i in order {
            active[i] = true;
            let mut k = i;
            let mut owned = true;
            while let Some(p) = ls[k].parent {
                owned &= ls[k].master_part.is_some();
                if master[p] || (instance[p] && owned) {
                    members[p].push(i);
                }
                if (instance[i] || master[i]) && (master[p] || instance[p]) {
                    nested[i] = true;
                    nested[p] = true;
                }
                k = p;
            }
        }
        Self {
            members,
            active,
            nested,
        }
    }
}
// Independent instances can share one paint-order rewrite. Nested sources
// must observe each earlier structural change before their own reconciliation.
#[derive(Default)]
struct Reorder {
    displaced: HashSet<usize>,
    removed: HashMap<usize, usize>,
    sequences: HashMap<usize, Vec<usize>>,
}
impl Reorder {
    fn flush(&mut self, ls: &mut [Layer], order: &mut Vec<usize>) {
        if self.sequences.is_empty() {
            return;
        }
        if !self.removed.is_empty() {
            for l in ls {
                if l.target.is_some_and(|j| self.removed.contains_key(&j)) {
                    l.target = None;
                }
                if let Some(&root) = l.parent.and_then(|j| self.removed.get(&j)) {
                    l.parent = Some(root);
                }
            }
        }
        let mut next = Vec::with_capacity(order.len());
        for &j in order.iter() {
            if !self.displaced.contains(&j) {
                next.push(j);
                if let Some(parts) = self.sequences.remove(&j) {
                    next.extend(parts);
                }
            }
        }
        *order = next;
        self.displaced.clear();
        self.removed.clear();
    }
}
pub fn reconcile(ls: &mut Vec<Layer>, order: &mut Vec<usize>) {
    reconcile_scoped(ls, order, None)
}

// A reparent only changes the membership of the old and new parent chains.
// Follow reverse component links as well, since an instance can itself be
// inside another master. Never repair unrelated imported instances on drop.
fn affected_roots(
    ls: &[Layer],
    links: &[(usize, usize)],
    parents: [Option<usize>; 2],
) -> Vec<bool> {
    let mut affected = vec![false; ls.len()];
    let mut todo: Vec<_> = parents.into_iter().flatten().collect();
    let mut instances = HashMap::<usize, Vec<usize>>::new();
    for &(id, source) in links {
        instances.entry(source).or_default().push(id);
    }
    while let Some(id) = todo.pop() {
        if id >= ls.len() || std::mem::replace(&mut affected[id], true) {
            continue;
        }
        todo.extend(ls[id].parent);
        if let Some(children) = instances.remove(&id) {
            todo.extend(children);
        }
    }
    affected
}

fn reconcile_scoped(
    ls: &mut Vec<Layer>,
    order: &mut Vec<usize>,
    parents: Option<[Option<usize>; 2]>,
) {
    let roots: Vec<_> = order
        .iter()
        .copied()
        .filter(|&i| ls[i].master_part.is_none())
        .filter_map(|i| {
            ls[i]
                .source
                .filter(|&s| s < ls.len() && s != i)
                .map(|s| (i, s))
        })
        .collect();
    if roots.is_empty() {
        return;
    }
    let affected = parents.map(|p| affected_roots(ls, &roots, p));
    if let Some(mask) = &affected
        && !roots.iter().any(|&(id, _)| mask[id])
    {
        return;
    }
    let mut branches = Branches::build(ls, order, &roots);
    let mut reorder = Reorder::default();
    for &(i, s) in &roots {
        if affected.as_ref().is_some_and(|mask| !mask[i])
            || !branches.active[s]
            || !branches.active[i]
        {
            continue;
        }
        let src = &branches.members[s];
        let old = &branches.members[i];
        if src.contains(&i) {
            continue;
        }
        // Ordinary edits don't change membership. Check parent and prototype
        // links too: a reparent can leave the flattened order unchanged.
        if src.len() == old.len()
            && src.iter().zip(old).all(|(&j, &k)| {
                let part = &ls[k];
                let origin = &ls[j];
                part.master_part == Some(j)
                    && part.style.rank == origin.style.rank
                    && part
                        .parent
                        .and_then(|p| if p == i { Some(s) } else { ls[p].master_part })
                        == origin.parent
                    && part.target.is_none()
                    && origin.target.is_none()
            })
        {
            continue;
        }
        let mut map = HashMap::with_capacity(src.len() + 1);
        map.insert(s, i);
        let mut used = HashSet::with_capacity(old.len());
        // A part's master ID survives renames and sibling reordering. Index once
        // rather than scanning every old child for each master child.

        let mut by_master = HashMap::with_capacity(old.len());
        for &k in old {
            by_master.entry(ls[k].master_part.unwrap()).or_insert(k);
        }
        for &j in src {
            if let Some(&k) = by_master.get(&j) {
                map.insert(j, k);
                used.insert(k);
            }
        }
        // Match only within corresponding parents, even when variants reorder subtrees.
        let candidates: HashMap<_, _> = if used.len() < old.len() && used.len() < src.len() {
            let local: Vec<_> = old.iter().chain(src).copied().collect();
            prototype::pairs(ls, &local, i, s)
                .into_iter()
                .filter(|(k, _)| *k != i)
                .map(|(k, j)| (j, k))
                .collect()
        } else {
            HashMap::new()
        };
        let (dx, dy) = (ls[i].x - ls[s].x, ls[i].y - ls[s].y);
        for &j in src {
            if map.contains_key(&j) {
                continue;
            }
            // During a variant swap, preserve overrides on corresponding named children.
            let k = if let Some(&k) = candidates.get(&j).filter(|k| !used.contains(*k)) {
                let prior = ls[k].master_part.unwrap();
                if let Ok([inherited, before, after]) = ls.get_disjoint_mut([k, prior, j]) {
                    inherited.inherit_changes(before, after);
                } else {
                    let mut inherited = ls[k].clone();
                    inherited.inherit_changes(&ls[prior], &ls[j]);
                    ls[k] = inherited;
                }
                ls[k].master_part = Some(j);
                ls[k].x = ls[j].x + dx;
                ls[k].y = ls[j].y + dy;
                ls[k].source = ls[j].source;
                k
            } else {
                let mut part = ls[j].clone();
                part.library_link = None;
                part.page = ls[i].page;
                part.x += dx;
                part.y += dy;

                part.clear_status();
                part.master_part = Some(j);
                part.overrides.clear();
                for key in &mut part.style.keys {
                    key.x += dx;
                    key.y += dy
                }
                part.archive_id = 0;
                ls.push(part);
                ls.len() - 1
            };
            map.insert(j, k);
            used.insert(k);
        }
        let mut sequence = Vec::with_capacity(src.len());
        for &j in src {
            let k = map[&j];
            sequence.push(k);
            ls[k].parent = ls[j].parent.and_then(|p| map.get(&p).copied());
            ls[k].target = ls[j].target.and_then(|p| map.get(&p).copied());
            ls[k].style.rank = ls[j].style.rank;
        }
        if *old != sequence {
            for &k in old {
                if !used.contains(&k) {
                    reorder.removed.insert(k, i);
                }
            }
            reorder.displaced.extend(old.iter().copied());
            reorder.sequences.insert(i, sequence);
            if branches.nested[i] {
                reorder.flush(ls, order);
                branches = Branches::build(ls, order, &roots);
            }
        }
    }
    reorder.flush(ls, order);
}
impl Editor {
    pub(crate) fn sync_tree(self, parents: Option<[Option<usize>; 2]>) {
        if !self.layers.with(|ls| ls.iter().any(|l| l.source.is_some())) {
            return;
        }
        let mut order = self.order.get();
        self.layers
            .update(|ls| reconcile_scoped(ls, &mut order, parents));
        if self.order.with(|o| o != &order) {
            let ids = self.ids();
            let lost = ids.iter().any(|j| !order.contains(j));
            self.order.set(order);
            if lost {
                self.select(vec![])
            }
        }
    }
}

// Match by the originating layer, never by display name. A missing, locked or
// ambiguous descendant excludes just that property from the shared selection.
fn shared_parts(ls: &[Layer], order: &[usize], roots: &[usize]) -> Vec<Vec<usize>> {
    let Some(&first) = roots.first() else {
        return vec![];
    };
    let Some(source) = ls[first].source else {
        return vec![];
    };
    if roots
        .iter()
        .any(|&i| !ls[i].instance || ls[i].locked || ls[i].source != Some(source))
    {
        return vec![];
    }
    let selected: HashSet<_> = roots.iter().copied().collect();
    let mut groups: HashMap<usize, Vec<usize>> = HashMap::new();
    let mut unique = HashSet::new();
    let mut ambiguous = HashSet::new();
    let mut sequence = Vec::new();
    for &j in order {
        let Some(master) = ls[j].master_part else {
            continue;
        };
        let mut cursor = Some(j);
        while let Some(k) = cursor {
            if ls[k].locked {
                break;
            }
            if k != j && ls[k].instance && ls[k].master_part.is_none() && !selected.contains(&k) {
                break;
            }
            if selected.contains(&k) {
                if k != j {
                    if !unique.insert((master, k)) {
                        ambiguous.insert(master);
                    }
                    if k == first {
                        sequence.push(master);
                    }
                    groups.entry(master).or_default().push(j);
                }
                break;
            }
            cursor = ls[k].parent;
        }
    }
    sequence
        .into_iter()
        .filter(|key| !ambiguous.contains(key))
        .filter_map(|key| groups.remove(&key))
        .filter(|g| g.len() == roots.len())
        .collect()
}
fn edit_parts(ed: Editor, ids: &[usize], change: impl Fn(&mut Layer)) {
    if ids.len() == 1 {
        ed.edit(ids[0], change);
        return;
    }
    ed.checkpoint();
    ed.modify_layers(ids.to_vec(), change);
}
fn part_controls(ed: Editor, ids: Vec<usize>) -> View {
    let j = ids[0];
    let part = ed.get(j);
    let spec = ed.layers.with(|ls| {
        let mut source = part.master_part;
        for _ in 0..129 {
            let Some(m) = source else { break };
            if let Some(spec) = &ls[m].style.exposure {
                return spec.clone();
            }
            source = ls[m].master_part;
        }
        document::Exposure::default()
    });
    let name = if spec.name.is_empty() {
        part.name.clone()
    } else {
        spec.name
    };
    let (mixed_text, mixed_fill, mixed_visible) = ed.layers.with(|ls| {
        (
            ids.iter().any(|&k| ls[k].content != part.content),
            ids.iter()
                .any(|&k| (ls[k].fill, ls[k].filled) != (part.fill, part.filled)),
            ids.iter().any(|&k| ls[k].visible != part.visible),
        )
    });
    let visible = ids.clone();
    let mut body = view().gap(px(4.)).child(
        row()
            .h(px(theme::CONTROL))
            .child(
                text(name)
                    .flex_1()
                    .number_of_lines(1)
                    .text_size(px(11.))
                    .text_color(rgb(tone(INK))),
            )
            .when(spec.visible, |v| {
                v.child(
                    button()
                        .test_id(&format!("part-visible-{j}"))
                        .tooltip(tip("Visibility"))
                        .w(px(24.))
                        .h(px(24.))
                        .on_press(move || {
                            let show = mixed_visible || !ed.get(j).visible;
                            edit_parts(ed, &visible, |l| l.visible = show)
                        })
                        .child(icon(
                            if mixed_visible {
                                glyph!("minus")
                            } else if part.visible {
                                glyph!("eye")
                            } else {
                                glyph!("eye-off")
                            },
                            15.,
                            INK,
                        )),
                )
            }),
    );
    if spec.slot && part.kind == 1 && ids.len() == 1 {
        body = body.child(
            feedback(outline())
                .justify_center()
                .gap(px(6.))
                .test_id(&format!("paste-slot-{j}"))
                .h(px(theme::CONTROL))
                .hover(|v| v.bg(rgb(tone(theme::HOVER))))
                .child(icon(glyph!("plus"), 14., MUTED))
                .on_press(move || ed.paste_into_slot(j))
                .child(label("Paste into slot").number_of_lines(1)),
        );
        for k in ed
            .children_of(j)
            .into_iter()
            .filter(|&k| ed.get(k).master_part.is_none())
        {
            body = body.child(
                button()
                    .test_id(&format!("slot-item-{k}"))
                    .h(px(24.))
                    .items_start()
                    .on_press(move || ed.focus(k))
                    .child(
                        text(ed.get(k).name.clone())
                            .number_of_lines(1)
                            .text_size(px(11.)),
                    ),
            );
        }
    }
    if spec.fill {
        let fill = ids.clone();
        body = body.child(
            crate::properties::field()
                .when(!mixed_fill, |v| {
                    v.child(
                        view()
                            .w(px(14.))
                            .h(px(14.))
                            .rounded(px(3.))
                            .border_1()
                            .border_color(rgb(tone(LINE)))
                            .bg(move || rgb(ed.get(j).fill)),
                    )
                })
                .child(
                    input()
                        .flex_1()
                        .test_id(&format!("part-fill-{j}"))
                        .text_size(px(12.))
                        .text_color(rgb(tone(INK)))
                        .placeholder(tr("Mixed"))
                        .value(move || {
                            if mixed_fill {
                                String::new()
                            } else {
                                format!("#{:06X}", ed.get(j).fill)
                            }
                        })
                        .on_submit(move |s: &str| {
                            let hex = s.trim().trim_start_matches('#');
                            if hex.len() == 6
                                && let Ok(value) = u32::from_str_radix(hex, 16)
                            {
                                edit_parts(ed, &fill, |l| {
                                    l.filled = true;
                                    l.fill = value;
                                })
                            }
                        }),
                ),
        );
    }
    if spec.text && part.kind == 4 {
        let text_ids = ids.clone();
        body = body.child(
            crate::properties::field().child(
                input()
                    .flex_1()
                    .test_id(&format!("part-text-{j}"))
                    .placeholder(if mixed_text { tr("Mixed") } else { "" })
                    .value(move || {
                        if mixed_text {
                            String::new()
                        } else {
                            ed.get(j).content.clone()
                        }
                    })
                    .text_size(px(12.))
                    .text_color(rgb(tone(INK)))
                    .on_submit(move |s: &str| edit_parts(ed, &text_ids, |l| l.content = s.into())),
            ),
        );
    }
    body.child(override_controls(ed, ids))
}
fn child_controls(ed: Editor, roots: Vec<usize>) -> View {
    let expanded = signal(roots.len() > 1);
    view()
        .child(inspector_heading("Child properties", expanded).test_id("Child properties"))
        .child(when(
            move || expanded.get(),
            move || {
                let order = ed.page_ids();
                let groups = ed.layers.with(|ls| shared_parts(ls, &order, &roots));
                view().children(
                    groups
                        .into_iter()
                        .map(move |group| part_controls(ed, group)),
                )
            },
        ))
}
pub(crate) fn multiple(ed: Editor, roots: Vec<usize>) -> View {
    let source = ed.get(roots[0]).source;
    if source.is_none()
        || roots.iter().any(|&k| {
            let l = ed.get(k);
            l.source != source
                || l.locked
                || !l.instance
                || l.master_part.is_some()
                || ed.ancestors_match(k, |_, a| a.locked)
        })
    {
        return view();
    }
    view()
        .test_id("Shared instance properties")
        .px(px(16.))
        .py(px(8.))
        .gap(px(4.))
        .child(bold("Instance"))
        .child(swap_picker(ed, roots[0]))
        .child(override_controls(ed, roots.clone()))
        .child(child_controls(ed, roots))
        .child(divider())
}
pub fn properties(ed: Editor, i: usize) -> View {
    let l = untracked(|| ed.get(i));
    if !l.instance || l.source.is_none() {
        return view();
    }
    view()
        .gap(px(4.))
        .when(l.master_part.is_none(), |v| v.child(swap_picker(ed, i)))
        .child(override_controls(ed, vec![i]))
        .when(!ed.children_of(i).is_empty(), move |v| {
            v.child(child_controls(ed, vec![i]))
        })
}
fn component_empty(message: &'static str) -> View {
    center()
        .gap(px(5.))
        .py(px(12.))
        .px(px(8.))
        .rounded(px(6.))
        .bg(rgb(tone(GRAY)))
        .child(icon(glyph!("components"), 16., MUTED))
        .child(label(message).text_color(rgb(tone(MUTED))))
}

fn component_search(id: &'static str, query: Signal<String>) -> View {
    crate::properties::field()
        .child(icon(glyph!("search"), 14., MUTED))
        .child(
            input()
                .test_id(id)
                .flex_1()
                .text_size(px(11.))
                .text_color(rgb(tone(INK)))
                .placeholder(tr("Search"))
                .on_change(move |s: &str| query.set(s.trim().to_lowercase())),
        )
}

fn component_row(ed: Editor, j: usize) -> View {
    feedback(row())
        .gap(px(6.))
        .px(px(6.))
        .rounded(px(theme::RADIUS))
        .h(px(theme::CONTROL + 2.))
        .hover(|v| v.bg(rgb(tone(theme::HOVER))))
        .active(|v| v.bg(rgb(tone(theme::FIELD_HOVER))))
        .child(icon(glyph!("components"), 14., PURPLE))
        .child(
            text(ed.get(j).name.clone())
                .flex_1()
                .number_of_lines(1)
                .text_size(px(11.))
                .text_color(rgb(tone(INK))),
        )
}

pub(crate) fn preferred_editor(ed: Editor, i: usize) -> View {
    let open = signal(false);
    let (header, caret) = inspector_fold_parts(move || open.get());
    view()
        .child(
            header
                .gap(px(6.))
                .test_id("Preferred instances")
                .on_press(move || open.update(|b| *b = !*b))
                .child(bold("Preferred instances").number_of_lines(1).flex_1())
                .child(
                    text(move || ed.get(i).style.preferred_swaps.len().to_string())
                        .text_color(rgb(tone(MUTED)))
                        .text_size(px(11.)),
                )
                .child(caret.test_id("Preferred caret")),
        )
        .child(when(
            move || open.get(),
            move || {
                let candidates = ed
                    .order
                    .get()
                    .into_iter()
                    .filter(move |&j| {
                        let l = ed.get(j);
                        j != i
                            && l.component
                            && !l.instance
                            && l.master_part.is_none()
                            && !l.parent.is_some_and(|p| {
                                p == i || variants::default_member(ed, p).is_some()
                            })
                            && !ed.ancestors_match(i, |p, _| p == j)
                            && !ed.ancestors_match(j, |p, _| p == i)
                    })
                    .collect::<Vec<_>>();
                if candidates.is_empty() {
                    return component_empty("No other components available")
                        .test_id("Preferred empty");
                }
                let filter = candidates.len() > 6;
                let query = signal(String::new());
                view()
                    .gap(px(6.))
                    .when(filter, |v| {
                        v.child(component_search("Filter preferred", query))
                    })
                    .child(dynamic(move || {
                        let q = query.get();
                        let mut results = candidates
                            .iter()
                            .copied()
                            .filter(|&j| q.is_empty() || ed.get(j).name.to_lowercase().contains(&q))
                            .peekable();
                        if results.peek().is_none() {
                            return component_empty("No matching components");
                        }
                        view().child(scroll().max_h(px(156.)).children(results.map(move |j| {
                            let checked = move || {
                                let id = ed.get(j).archive_id;
                                id != 0 && ed.get(i).style.preferred_swaps.contains(&id)
                            };
                            component_row(ed, j)
                                .test_id(&format!("prefer-{j}"))
                                .bg(move || rgb(tone(if checked() { SELECT } else { PAPER })))
                                .child(when(checked, move || icon(glyph!("check"), 14., INK)))
                                .on_press(move || {
                                    if ed.get(i).locked
                                        || ed.ancestors_match(i, |_, p| p.locked)
                                        || (!checked()
                                            && ed.get(i).style.preferred_swaps.len() >= 128)
                                    {
                                        return;
                                    }
                                    ed.checkpoint();
                                    ed.layers.update(|ls| {
                                        if ls[j].archive_id == 0 {
                                            ls[j].archive_id = project::archive::fresh()
                                        }
                                        let id = ls[j].archive_id;
                                        let prefs = &mut ls[i].style.preferred_swaps;
                                        if prefs.contains(&id) {
                                            prefs.retain(|&k| k != id)
                                        } else {
                                            prefs.push(id)
                                        }
                                    });
                                })
                        })))
                    }))
            },
        ))
}
fn swap_picker(ed: Editor, i: usize) -> View {
    let choices = signal(false);
    view()
        .gap(px(4.))
        .child(
            crate::properties::field()
                .test_id("Swap instance")
                .on_press(move || choices.update(|v| *v = !*v))
                .child(icon(glyph!("diamond"), 14., PURPLE))
                .child(
                    text(move || {
                        ed.get(i)
                            .source
                            .map(|src| {
                                let master = ed.get(src);
                                master
                                    .parent
                                    .filter(|&p| variants::default_member(ed, p).is_some())
                                    .map_or(master.name.clone(), |p| ed.get(p).name.clone())
                            })
                            .unwrap_or_else(|| tr("Swap instance").into())
                    })
                    .text_size(px(11.))
                    .text_color(rgb(tone(INK)))
                    .number_of_lines(1)
                    .flex_1(),
                )
                .child(dynamic(move || {
                    down().rotate(deg(if choices.get() { 180. } else { 0. }))
                })),
        )
        .child(when(
            move || choices.get(),
            move || {
                let source = ed.get(i).source;
                let ids = ed.order.get().into_iter().filter(move |&j| {
                    ed.layers.with(|ls| {
                        let base = &ls[j];
                        base.component
                            && !base.instance
                            && base.master_part.is_none()
                            && !base
                                .parent
                                .is_some_and(|p| variants::default_member(ed, p).is_some())
                    }) && j != i
                        && !ed.ancestors_match(i, |p, _| p == j)
                        && !ed.ancestors_match(j, |p, _| p == i)
                });
                let manual = source
                    .map(|s| {
                        let l = ed.get(s);
                        if l.style.preferred_swaps.is_empty()
                            && let Some(p) = l
                                .parent
                                .filter(|&p| variants::default_member(ed, p).is_some())
                        {
                            ed.get(p).style.preferred_swaps.clone()
                        } else {
                            l.style.preferred_swaps.clone()
                        }
                    })
                    .unwrap_or_default();
                let (mut preferred, others): (Vec<_>, Vec<_>) = ids
                    .filter(|&j| Some(variants::default_member(ed, j).unwrap_or(j)) != source)
                    .partition(|&j| ed.layers.with(|ls| manual.contains(&ls[j].archive_id)));
                if !manual.is_empty() {
                    preferred
                        .sort_by_key(|&j| manual.iter().position(|&id| id == ed.get(j).archive_id));
                }
                let query = signal(String::new());
                let all = signal(preferred.is_empty());
                let mut list = view()
                    .gap(px(4.))
                    .p(px(6.))
                    .rounded(px(6.))
                    .border_1()
                    .border_color(rgb(tone(LINE)));
                if preferred.is_empty() && others.is_empty() {
                    return list.child(component_empty("No matching components"));
                }
                if !preferred.is_empty() {
                    list = list.child(
                        segmented().children(
                            [(false, "Preferred instances"), (true, "All components")]
                                .into_iter()
                                .map(move |(show_all, name)| {
                                    segment(move || all.get() == show_all)
                                        .test_id(name)
                                        .tooltip(tip(name))
                                        .on_press(move || all.set(show_all))
                                        .child(label(name).number_of_lines(1))
                                }),
                        ),
                    );
                } else {
                    list = list.child(label("All components").text_color(rgb(tone(MUTED))));
                }
                list.child(component_search("Search instances", query))
                    .child(dynamic(move || {
                        let q = query.get();
                        let mut results = preferred
                            .iter()
                            .chain(others.iter().filter(|_| all.get()))
                            .copied()
                            .filter(|&j| q.is_empty() || ed.get(j).name.to_lowercase().contains(&q))
                            .peekable();
                        if results.peek().is_none() {
                            return component_empty("No matching components");
                        }
                        view().child(scroll().max_h(px(208.)).children(results.map(move |j| {
                            component_row(ed, j)
                                .test_id(&format!("swap-instance-{j}"))
                                .on_press(move || {
                                    let next = variants::default_member(ed, j).unwrap_or(j);
                                    // Swapping can dispose the inspector that owns this menu.
                                    choices.set(false);
                                    if let Some(old) = ed.get(i).source {
                                        variants::swap(ed, i, old, next)
                                    }
                                })
                        })))
                    }))
            },
        ))
}
#[test]
fn local_slot_instance_keeps_its_own_parts_on_outer_sync() {
    let mut ls = vec![Layer::new("node", 0); 7];
    for (id, p) in [(1, 0), (3, 2), (4, 3), (5, 4), (6, 0)] {
        ls[id].parent = Some(p);
    }
    ls[2].source = Some(0);
    ls[3].master_part = Some(1);
    ls[4].source = Some(7);
    ls[5].master_part = Some(8);
    ls.push(Layer::new("inner", 0));
    ls.push(Layer::new("label", 0));
    ls[8].parent = Some(7);
    let mut order = (0..9).collect();
    reconcile(&mut ls, &mut order);
    reconcile(&mut ls, &mut order);
    assert_eq!(ls.len(), 10);
    assert!(order.contains(&5));
    assert_eq!(ls[5].parent, Some(4));
    assert_eq!(ls[5].master_part, Some(8));
    let before = ls[8].clone();
    ls[8].content = "updated".into();
    library::propagate(&mut ls, 8, &before);
    assert_eq!(ls[5].content, "updated");
}
#[test]
fn linked_tree_preserves_overrides_and_tracks_add_remove_reparent() {
    let mut master = Layer::new("Button", 0);
    master.kind = 1;
    master.component = true;
    let mut part = Layer::new("Label", 0);
    part.parent = Some(0);
    let mut instance = master.clone();
    instance.source = Some(0);
    instance.instance = true;
    let mut ls = vec![master, part, instance];
    let mut order = vec![0, 1, 2];
    reconcile(&mut ls, &mut order);
    assert_eq!(ls[3].parent, Some(2));
    ls[3].content = "Custom".into();
    let mut frame = Layer::new("Frame", 0);
    frame.parent = Some(0);
    frame.kind = 1;
    ls.push(frame);
    ls[1].parent = Some(4);
    order.insert(1, 4);
    reconcile(&mut ls, &mut order);
    assert_eq!(ls[3].parent, Some(5));
    assert_eq!(ls[3].content, "Custom");
    order.retain(|&j| j != 1);
    reconcile(&mut ls, &mut order);
    assert_eq!(order, vec![0, 4, 2, 5]);
}

fn reset_property(ed: Editor, ids: &[usize], name: &str) {
    let mut doc = ed.snapshot();
    let mut changes = vec![];
    for &id in ids {
        let before = &doc.layers[id];
        if before.locked || !before.overrides.contains(name) {
            continue;
        }
        let Some(source) = before.master_part.or(before.source) else {
            return;
        };
        let mut next = before.clone();
        if !next.reset_field(&doc.layers[source], name) {
            return;
        }
        changes.push((id, before.clone()));
        doc.layers[id] = next;
    }
    if changes.is_empty() {
        return;
    }
    if document::validate(&doc).is_err() {
        ed.notify("Reset related overrides first");
        return;
    }
    ed.checkpoint();
    ed.layers.update(|ls| {
        for (id, _) in &changes {
            ls[*id] = doc.layers[*id].clone()
        }
        library::propagate_many(ls, changes.iter().map(|(i, l)| (*i, l)));
    });
    ed.relayout_many(
        changes
            .into_iter()
            .map(|(i, l)| (i, l.exact(2), l.exact(3))),
    )
}
fn override_controls(ed: Editor, ids: Vec<usize>) -> AnyElement {
    dynamic(move || {
        let id = ids[0];
        let fields = ed.layers.with(|ls| {
            ids.iter()
                .flat_map(|&j| ls[j].overrides.iter().cloned())
                .collect::<std::collections::BTreeSet<_>>()
        });
        view().children(fields.into_iter().map(|name| {
            let targets = ids.clone();
            let title = name
                .replace("style . ", "")
                .replace("style.", "")
                .replace('_', " ");
            button()
                .test_id(&format!("reset-{id}-{name}"))
                .h(px(theme::CONTROL))
                .flex_row()
                .gap(px(6.))
                .px(px(6.))
                .child(
                    text(title)
                        .flex_1()
                        .number_of_lines(1)
                        .text_size(px(11.))
                        .text_color(rgb(tone(MUTED))),
                )
                .child(label("Reset").text_color(rgb(tone(INK))))
                .on_press(move || reset_property(ed, &targets, &name))
        }))
    })
}

#[test]
fn variant_swap_preserves_duplicate_labels_under_their_own_parents() {
    let mut layers = Vec::new();
    for (name, parent) in [
        ("A", None),
        ("Left", Some(0)),
        ("Label", Some(1)),
        ("Right", Some(0)),
        ("Label", Some(3)),
        ("B", None),
        ("Right", Some(5)),
        ("Label", Some(6)),
        ("Left", Some(5)),
        ("Label", Some(8)),
        ("Instance", None),
    ] {
        let mut layer = Layer::new(name, 0);
        layer.parent = parent;
        layer.component = parent.is_none();
        layers.push(layer)
    }
    layers[10].source = Some(0);
    layers[10].instance = true;
    let mut order = (0..layers.len()).collect();
    reconcile(&mut layers, &mut order);
    let label = layers
        .iter()
        .position(|l| l.master_part == Some(2))
        .unwrap();
    layers[label].content = "Left override".into();
    layers[10].source = Some(5);
    reconcile(&mut layers, &mut order);
    assert_eq!(layers[label].master_part, Some(9));
    assert_eq!(layers[label].content, "Left override");
}

#[test]
fn shared_properties_use_master_ids_and_skip_locked_or_ambiguous_matches() {
    let mut ls = vec![Layer::new("Duplicate", 0); 14];
    for root in [2, 6] {
        ls[root].instance = true;
        ls[root].source = Some(0);
        for offset in 1..=3 {
            let part = &mut ls[root + offset];
            part.parent = Some(if offset == 1 { root } else { root + 1 });
            part.master_part = Some(10 + offset);
        }
    }
    let order = [2, 3, 4, 5, 6, 7, 9, 8];
    ls[8].name = "Renamed".into();
    assert_eq!(
        shared_parts(&ls, &order, &[2, 6]),
        vec![vec![3, 7], vec![4, 8], vec![5, 9]]
    );
    ls[9].master_part = ls[8].master_part;
    assert_eq!(shared_parts(&ls, &order, &[2, 6]), vec![vec![3, 7]]);
    ls[7].locked = true;
    assert!(shared_parts(&ls, &order, &[2, 6]).is_empty());
    ls[7].locked = false;
    ls[6].source = Some(1);
    assert!(shared_parts(&ls, &order, &[2, 6]).is_empty());
}

#[cfg(test)]
fn catalog_scene(count: usize) -> (Vec<Layer>, Vec<usize>) {
    let mut ls = Vec::new();
    for k in 0..count + 2 {
        let base = ls.len();
        let mut card = Layer::new("Catalog card", 0);
        card.component = true;
        card.kind = 1;
        card.w = 240;
        card.h = 180;
        card.x = (k % 40) as i32 * 260;
        card.y = (k / 40) as i32 * 200;
        card.flow = 1;
        card.style.container = true;
        if k >= 2 {
            card.instance = true;
            card.source = Some(0);
        }
        ls.push(card);
        for n in 1..=5 {
            let mut child = Layer::new(["", "Photo", "Details", "Name", "Price", "Buy"][n], 0);
            child.parent = Some(base + if n == 3 || n == 4 { 2 } else { 0 });
            child.style.rank = n;
            if n == 2 {
                child.kind = 1;
                child.flow = 2;
                child.style.container = true;
            }
            if n == 3 || n == 4 {
                child.kind = 4;
                child.content = format!("Product {k}");
                child.overrides.insert("content".into());
            }
            if k >= 2 {
                child.master_part = Some(n)
            }
            ls.push(child);
        }
    }
    let ids = (0..ls.len()).collect();
    (ls, ids)
}
#[test]
#[ignore = "manual timing of near-limit catalog edits"]
fn catalog_edit_timing() {
    use std::time::Instant;
    let (mut ls, mut order) = catalog_scene(1650);
    for round in 0..6 {
        let swap = round % 2 == 1;
        if swap {
            for i in (12..ls.len()).step_by(6) {
                ls[i].source = Some(if ls[i].source == Some(0) { 6 } else { 0 });
            }
        }
        let t = Instant::now();
        reconcile(&mut ls, &mut order);
        let sync = t.elapsed();
        let t = Instant::now();
        layout::solve(&mut ls, &order, []);
        eprintln!(
            "round={round} swap={swap} sync={sync:?} layout={:?}",
            t.elapsed()
        );
        assert_eq!(order.len(), 9912);
        assert_eq!(ls[15].content, "Product 2");
    }
}

#[test]
fn batch_rebuild_preserves_stack_targets_overrides_and_removed_links() {
    let (mut ls, mut order) = catalog_scene(3);
    ls[1].target = Some(4);
    ls[4].parent = Some(0);
    ls[4].style.rank = 7;
    ls[6].target = Some(17);
    order.retain(|&i| i != 5);
    order.swap(1, 2);
    reconcile(&mut ls, &mut order);
    assert_eq!(ls[6].target, None);
    for root in [12, 18, 24] {
        let at = order.iter().position(|&i| i == root).unwrap();
        assert_eq!(
            &order[at..at + 5],
            &[root, root + 2, root + 1, root + 3, root + 4]
        );
        assert_eq!(ls[root + 1].target, Some(root + 4));
        assert_eq!(ls[root + 4].parent, Some(root));
        assert_eq!(ls[root + 4].style.rank, 7);
        assert!(ls[root + 3].overrides.contains("content"));
    }
    let stable = order.clone();
    reconcile(&mut ls, &mut order);
    assert_eq!(stable, order);
    order.insert(5, 5);
    reconcile(&mut ls, &mut order);
    assert_eq!(order.len(), 30);
    assert_eq!(ls.len(), 33);
}

#[test]
fn drop_sync_follows_nested_sources_and_preserves_unrelated_instances() {
    let mut ls = vec![Layer::new("node", 0); 9];
    ls[1].parent = Some(0);
    ls[2].parent = Some(1);
    ls[3].source = Some(0);
    ls[3].parent = Some(4);
    ls[5].source = Some(4);
    ls[6].source = Some(7);
    ls[8].parent = Some(7);
    let mut order: Vec<_> = (0..ls.len()).collect();
    let mut expected = ls.clone();
    let mut all = order.clone();
    reconcile(&mut expected, &mut all);
    reconcile_scoped(&mut ls, &mut order, Some([None, Some(1)]));
    assert_eq!(ls.len() + 1, expected.len());
    assert!(ls.iter().zip(&expected).all(|(a, b)| a == b));
    assert!(!ls.iter().any(|l| l.parent == Some(6)));
    assert!(ls.iter().any(|l| l.parent == Some(5)));
    // Removing the child affects the original parent chain as well.
    ls[2].parent = None;
    reconcile_scoped(&mut ls, &mut order, Some([Some(1), None]));
    assert!(!order.iter().any(|&i| ls[i].master_part == Some(2)));
}
