use crate::*;

// Reuse the nearby drop targets across pointer samples. Keep original paint
// order and let drop_parent perform the exact path, clipping and slot tests.
pub(crate) struct DropWindow {
    key: (usize, u64),
    center: [f64; 2],
    radius: f64,
    ids: Vec<usize>,
    lanes: Option<(usize, Vec<Vec<usize>>)>,
}

impl DropWindow {
    fn candidates<'a>(
        slot: &'a mut Option<Self>,
        ed: Editor,
        ls: &[Layer],
        x: f64,
        y: f64,
    ) -> &'a [usize] {
        let key = (ed.page.get(), ed.changes.with(|m| m.serial));
        if slot.as_ref().is_none_or(|cache| {
            cache.key != key
                || (x - cache.center[0]).abs().max((y - cache.center[1]).abs()) > cache.radius
        }) {
            let radius = 128. / f64::from(ed.zoom_factor());
            let mut ids = slot.take().map_or_else(Vec::new, |cache| cache.ids);
            ids.clear();
            let order = ed.nearby([
                (x - radius) as f32,
                (y - radius) as f32,
                (x + radius) as f32,
                (y + radius) as f32,
            ]);
            ids.extend(order.into_iter().filter(|&id| {
                let l = &ls[id];
                if !matches!(l.kind, 1 | 5) && l.master_part.is_none() {
                    return false;
                }
                let [left, top, right, bottom] = layout::world_edges(l);
                left <= x + radius
                    && top <= y + radius
                    && right >= x - radius
                    && bottom >= y - radius
            }));
            *slot = Some(Self {
                key,
                center: [x, y],
                radius,
                ids,
                lanes: None,
            });
        }
        &slot.as_ref().unwrap().ids
    }
}

// Resolve each parent chain once, even when children precede their parents
// in stacking order. A provisional false also bounds malformed cycles.
pub(crate) fn subtree_mask(
    layers: &[Layer],
    roots: impl IntoIterator<Item = usize>,
) -> Vec<Option<bool>> {
    mask_by_parent(layers.len(), roots, |j| layers[j].parent)
}
fn mask_by_parent(
    len: usize,
    roots: impl IntoIterator<Item = usize>,
    parent: impl Fn(usize) -> Option<usize>,
) -> Vec<Option<bool>> {
    let mut mask = vec![None; len];
    for i in roots {
        if let Some(slot) = mask.get_mut(i) {
            *slot = Some(true);
        }
    }
    let mut path = Vec::new();
    for i in 0..len {
        if mask[i].is_some() {
            continue;
        }
        let mut next = Some(i);
        let mut included = false;
        while let Some(j) = next {
            let Some(slot) = mask.get_mut(j) else { break };
            if let Some(value) = *slot {
                included = value;
                break;
            }
            *slot = Some(false);
            path.push(j);
            next = parent(j);
        }
        for j in path.drain(..) {
            mask[j] = Some(included);
        }
    }
    mask
}

// Flow order determines stacking even before the first explicit choice. Absolute children
// retain their document slots, and each reordered subtree remains contiguous.
pub fn paint_ranks(ls: &[Layer]) -> std::collections::BTreeMap<usize, usize> {
    ls.iter()
        .enumerate()
        .filter_map(|(i, l)| {
            if l.style.absolute {
                return None;
            }
            let p = ls.get(l.parent?)?;
            if !p.style.container {
                return None;
            }
            let rank = l.style.rank;
            Some((
                i,
                if p.style.first_on_top.unwrap_or(false) {
                    rank
                } else {
                    usize::MAX - rank
                },
            ))
        })
        .collect()
}
#[cfg(test)]
fn paint_order(parents: &[(usize, Option<usize>)], order: &[usize], page: usize) -> Vec<usize> {
    ranked_order(parents, order, page, &Default::default())
}
// A frame and its descendants form a single stacking context. The document's
// flat order determines sibling order, not a child's rank against other frames.
#[cfg(test)]
pub fn ranked_order(
    parents: &[(usize, Option<usize>)],
    order: &[usize],
    page: usize,
    ranks: &std::collections::BTreeMap<usize, usize>,
) -> Vec<usize> {
    index_pages(parents, order, ranks)
        .pages
        .remove(&page)
        .unwrap_or_default()
}

// Paint order is depth-first. Store a half-open interval per active layer so
// subtree moves and single selections never walk unrelated ancestor chains.
#[derive(PartialEq)]
pub(crate) struct PageIndex {
    pub pages: std::collections::HashMap<usize, Vec<usize>>,
    spans: Vec<(usize, usize)>,
}
impl PageIndex {
    // Resolve the page once per batch instead of hashing it for every layer.
    pub(crate) fn paint_rank(&self, page: usize) -> impl Fn(usize) -> usize + '_ {
        let order = self.pages.get(&page).map(Vec::as_slice).unwrap_or_default();
        move |id| {
            if let Some(&(a, b)) = self.spans.get(id)
                && a < b
                && b <= order.len()
                && order[a] == id
            {
                a
            } else {
                usize::MAX
            }
        }
    }

    pub fn span(&self, page: usize, id: usize) -> Option<(usize, usize)> {
        (!self.branch(page, id).is_empty()).then(|| self.spans[id])
    }
    pub fn contains(&self, page: usize, root: usize, id: usize) -> bool {
        if self.branch(page, root).is_empty() || self.branch(page, id).is_empty() {
            return false;
        }
        let (a, b) = self.spans[root];
        (a..b).contains(&self.spans[id].0)
    }
    pub fn branch(&self, page: usize, id: usize) -> &[usize] {
        let Some(&(a, b)) = self.spans.get(id) else {
            return &[];
        };
        self.pages
            .get(&page)
            .and_then(|v| v.get(a..b))
            .filter(|v| v.first() == Some(&id))
            .unwrap_or_default()
    }
}
pub(crate) fn index_pages(
    parents: &[(usize, Option<usize>)],
    order: &[usize],
    ranks: &std::collections::BTreeMap<usize, usize>,
) -> PageIndex {
    // Flat sibling links replace a Vec allocation for every non-leaf. Walk
    // backwards when pushing onto the stack so absolute slots remain fixed.
    let mut links = vec![(usize::MAX, usize::MAX); parents.len()];
    let mut stack = Vec::new();
    for &i in order {
        let Some(&(p, parent)) = parents.get(i) else {
            continue;
        };
        let page = p;
        if let Some(j) = parent.filter(|&j| parents.get(j).is_some_and(|l| l.0 == page)) {
            links[i].1 = links[j].0;
            links[j].0 = i;
        } else {
            stack.push(i);
        }
    }
    stack.reverse();
    let mut roots = Vec::with_capacity(order.len());
    let mut flow = Vec::new();
    let mut slots = Vec::new();
    while let Some(i) = stack.pop() {
        roots.push(i);
        let mut j = links[i].0;
        // Consume each sibling list once, including malformed cyclic input.
        links[i].0 = usize::MAX;
        while j != usize::MAX {
            if let Some(&rank) = ranks.get(&j) {
                slots.push(stack.len());
                flow.push((rank, j));
            }
            stack.push(j);
            j = std::mem::replace(&mut links[j].1, usize::MAX);
        }
        if flow.len() > 1 {
            flow.sort_by_key(|&(rank, _)| rank);
            for (&slot, &(_, id)) in slots.iter().zip(&flow) {
                stack[slot] = id;
            }
        }
        flow.clear();
        slots.clear();
    }
    let mut pages = std::collections::HashMap::<usize, Vec<usize>>::new();
    let mut spans = vec![(0, 0); parents.len()];
    for group in roots.chunk_by(|&i, &j| parents[i].0 == parents[j].0) {
        let page = pages.entry(parents[group[0]].0).or_default();
        for (pos, &id) in (page.len()..).zip(group) {
            spans[id] = (pos, pos + 1);
        }
        page.extend_from_slice(group);
    }
    for ids in pages.values() {
        for &id in ids.iter().rev() {
            if let Some(p) = parents[id].1
                && let Some(&(start, end)) = spans.get(p)
                && ids.get(start) == Some(&p)
            {
                spans[p].1 = end.max(spans[id].1);
            }
        }
    }
    PageIndex { pages, spans }
}

#[test]
fn page_spans_do_not_include_neighbours_or_inactive_slots() {
    let parents = [
        (0, None),
        (1, None),
        (0, Some(0)),
        (0, Some(2)),
        (0, None),
        (0, Some(0)),
    ];
    let index = index_pages(&parents, &[3, 0, 1, 2, 4], &Default::default());
    assert_eq!(index.branch(0, 0), [0, 2, 3]);
    assert_eq!(index.branch(0, 2), [2, 3]);
    assert_eq!(index.branch(1, 1), [1]);
    assert!(index.branch(1, 0).is_empty());
    assert!(index.branch(0, 5).is_empty());
}
#[test]
fn stacking_switch_keeps_absolute_slots_subtrees_and_layout_ranks() {
    let mut ls = vec![Layer::new("item", 0); 6];
    ls[0].style.container = true;
    for l in &mut ls[1..4] {
        l.parent = Some(0);
    }
    ls[2].style.absolute = true;
    ls[3].style.rank = 1;
    ls[4].parent = Some(1);
    let parents = ls.iter().map(|l| (l.page, l.parent)).collect::<Vec<_>>();
    for (choice, expected) in [
        (Some(true), [0, 3, 2, 1, 4, 5]),
        (Some(false), [0, 1, 4, 2, 3, 5]),
        (None, [0, 1, 4, 2, 3, 5]),
    ] {
        ls[0].style.first_on_top = choice;
        assert_eq!(
            ranked_order(&parents, &[0, 3, 2, 1, 4, 5], 0, &paint_ranks(&ls)),
            expected
        );
    }
}
#[test]
fn nested_stacking_preserves_siblings_and_never_covers_a_higher_frame() {
    let parents = [
        (0, None),
        (0, None),
        (0, Some(0)),
        (0, Some(2)),
        (0, Some(0)),
        (1, None),
    ];
    assert_eq!(
        paint_order(&parents, &[0, 1, 3, 4, 2, 5], 0),
        [0, 4, 2, 3, 1]
    );
    assert_eq!(
        paint_order(&parents, &[1, 0, 2, 4, 3, 5], 0),
        [1, 0, 2, 3, 4]
    );
    assert_eq!(paint_order(&parents, &[1, 0, 2, 4, 3, 5], 1), [5]);
}

impl Editor {
    pub fn ancestors_match(
        self,
        i: usize,
        mut predicate: impl FnMut(usize, &Layer) -> bool,
    ) -> bool {
        self.layers.with(|ls| {
            let mut next = ls.get(i).and_then(|l| l.parent);
            while let Some(p) = next {
                let Some(l) = ls.get(p) else { break };
                if predicate(p, l) {
                    return true;
                }
                next = l.parent;
            }
            false
        })
    }
    pub fn visible(self, i: usize) -> bool {
        self.layers.with(|ls| ls.get(i).is_some_and(|l| l.visible))
            && !self.ancestors_match(i, |_, l| !l.visible)
    }
    pub fn branch(self) -> Vec<usize> {
        self.branch_of(self.ids())
    }
    pub fn editable_branch(self) -> Vec<usize> {
        self.branch_of(self.movable_selection())
    }
    pub(crate) fn movable_selection(self) -> Vec<usize> {
        let mut ids = self.ids();
        self.layers.with(|ls| {
            ids.retain(|&i| {
                ls.get(i).is_some_and(|l| !l.locked) && !self.ancestors_match(i, |_, l| l.locked)
            })
        });
        ids
    }
    pub(crate) fn branch_mask(self, roots: Vec<usize>) -> Vec<Option<bool>> {
        self.hierarchy
            .with(|tree| mask_by_parent(tree.len(), roots, |j| tree[j].1))
    }
    pub(crate) fn branch_of(self, roots: Vec<usize>) -> Vec<usize> {
        if roots.is_empty() {
            return Vec::new();
        }
        if let [id] = roots.as_slice() {
            return self
                .page_index
                .with(|index| index.branch(self.page.get(), *id).to_vec());
        }
        self.page_index.with(|index| {
            let page = self.page.get();
            let Some(order) = index.pages.get(&page) else {
                return Vec::new();
            };
            let mut spans: Vec<_> = roots
                .into_iter()
                .filter(|&id| !index.branch(page, id).is_empty())
                .map(|id| index.spans[id])
                .collect();
            spans.sort_unstable();
            let mut out = Vec::new();
            let mut end = 0;
            for (a, b) in spans {
                if b > end {
                    out.extend_from_slice(&order[a.max(end)..b]);
                    end = b;
                }
            }
            out
        })
    }
    pub(crate) fn slot_room(self, j: usize, incoming: usize) -> bool {
        let Some(spec) = self
            .get(j)
            .master_part
            .and_then(|m| self.get(m).style.exposure.clone())
            .filter(|e| e.slot)
        else {
            return false;
        };
        spec.slot_limit == 0
            || incoming == 0
            || self
                .children_of(j)
                .into_iter()
                .filter(|&k| self.get(k).master_part.is_none())
                .count()
                + incoming
                <= usize::from(spec.slot_limit)
    }
    pub(crate) fn slot_target(self, j: usize, roots: &[usize]) -> bool {
        let l = self.get(j);
        l.kind == 1
            && !l.locked
            && !l.instance
            && l.visible
            && self.slot_room(
                j,
                roots
                    .iter()
                    .filter(|&&k| self.get(k).parent != Some(j))
                    .count(),
            )
            && !self.ancestors_match(j, |p, a| {
                a.locked
                    || !a.visible
                    || roots.contains(&p)
                    || a.source.is_some_and(|s| {
                        roots.contains(&s) || self.ancestors_match(s, |k, _| roots.contains(&k))
                    })
            })
    }
    fn accepts_child(self, i: usize, f: &Layer, x: f64, y: f64) -> bool {
        matches!(f.kind, 1 | 5)
            && !f.is_group
            && !f.locked
            && !f.instance
            && f.visible
            && gestures::drop_hit(f, x, y)
            && !self.ancestors_match(i, |_, p| {
                !p.visible || p.locked || p.instance || (p.clip && !gestures::drop_hit(p, x, y))
            })
    }
    pub(crate) fn frame_at(self, x: i32, y: i32) -> Option<usize> {
        self.layers.with(|ls| {
            self.page_ids()
                .into_iter()
                .rev()
                .find(|&i| self.accepts_child(i, &ls[i], x as f64, y as f64))
        })
    }
    // Sections adopt fully enclosed siblings, never a partial overlap or an ancestor.
    pub(crate) fn enclosed_siblings(self, l: &Layer, exclude: Option<usize>) -> Vec<usize> {
        self.layers.with(|layers| {
            self.page_ids()
                .into_iter()
                .filter(|&j| {
                    let child = &layers[j];
                    Some(j) != exclude
                        && child.parent == l.parent
                        && child.visible
                        && !child.locked
                        && (child.kind != 5 || l.kind == 5)
                        && (0..2).all(|a| {
                            child.exact(a) >= l.exact(a)
                                && child.exact(a) + child.exact(a + 2)
                                    <= l.exact(a) + l.exact(a + 2)
                        })
                })
                .collect()
        })
    }
    pub(crate) fn adopt_section(self, i: usize) {
        let l = self.get(i);
        if l.kind != 5 || l.locked {
            return;
        }
        let ids = self.enclosed_siblings(&l, Some(i));
        if !ids.is_empty() {
            self.layers.update(|ls| {
                for j in ids {
                    ls[j].parent = Some(i)
                }
            })
        }
    }
    pub fn parent_for(self, l: &Layer) -> Option<usize> {
        let (x, y) = (l.exact(0) + l.exact(2) / 2., l.exact(1) + l.exact(3) / 2.);
        self.layers.with(|ls| {
            self.page_ids().into_iter().rev().find(|&i| {
                let f = &ls[i];
                (l.kind != 5 || f.kind == 5)
                    && f.x <= l.x
                    && f.y <= l.y
                    && f.x + f.w >= l.x + l.w
                    && f.y + f.h >= l.y + l.h
                    && self.accepts_child(i, f, x, y)
            })
        })
    }
    pub fn shift_children(self, i: usize, dx: i32, dy: i32) {
        self.shift_precise(i, dx as f64, dy as f64)
    }
    pub fn shift_precise(self, i: usize, dx: f64, dy: f64) {
        if dx == 0. && dy == 0. {
            return;
        }
        let ids = self.page_index.with(|index| {
            let branch = index.branch(self.page.get(), i);
            branch.get(1..).unwrap_or_default().to_vec()
        });
        if !ids.is_empty() {
            self.layers.update(|ls| {
                for j in ids {
                    ls[j].translate_precise(dx, dy)
                }
            });
        }
    }
    pub fn children_of(self, i: usize) -> Vec<usize> {
        self.page_index.with(|index| {
            self.layers.with(|ls| {
                let page = self.page.get();
                let mut children = Vec::new();
                // Skip each child's descendants during pointer-driven reordering.
                if let Some((a, b)) = index.span(page, i) {
                    let mut pos = a + 1;
                    while pos < b {
                        let child = index.pages[&page][pos];
                        children.push(child);
                        pos = index.spans[child].1.max(pos + 1);
                    }
                    children.reverse();
                }
                if ls.get(i).is_some_and(|l| l.style.container) {
                    children.sort_by_key(|&j| ls[j].style.rank)
                }
                children
            })
        })
    }
    // Keep original IDs until paste, when we know the destination page and live parents.
    pub fn copy_branch(self) -> Vec<(usize, Layer)> {
        self.branch()
            .into_iter()
            .map(|i| (i, self.get(i)))
            .collect()
    }

    pub fn canvas_target(self, i: usize, deep: bool, drill: bool) -> usize {
        if deep {
            return i;
        }
        if drill && self.contains(i) {
            return i;
        }
        let mut path = vec![i];
        self.ancestors_match(i, |p, _| {
            path.push(p);
            false
        });
        path.reverse();
        for (k, &p) in path.iter().enumerate() {
            if self.contains(p) {
                return if drill {
                    path.get(k + 1).copied().unwrap_or(p)
                } else {
                    p
                };
            }
            if self
                .layers
                .with(|ls| ls[p].is_group || ls[p].instance || ls[p].component)
                && !self
                    .ids()
                    .iter()
                    .any(|&j| self.ancestors_match(j, |a, _| a == p))
            {
                return p;
            }
        }
        i
    }

    pub fn navigate(self, key: &str) {
        let current = self.selected.get();
        let parent = current.and_then(|i| self.layers.with(|ls| ls.get(i).and_then(|l| l.parent)));
        let reveal = self.reveal_hidden();
        let blocked = |_: usize, p: &Layer| p.locked || (!reveal && !p.visible);
        let available = |&i: &usize| self.layers.with(|ls| !blocked(i, &ls[i]));
        let next = match key {
            "shift+enter" => parent.filter(|&i| available(&i) && !self.ancestors_match(i, blocked)),
            "enter" => current
                .filter(|&i| available(&i) && !self.ancestors_match(i, blocked))
                .and_then(|i| self.children_of(i).into_iter().find(available)),
            "tab" | "shift+tab" => {
                if current.is_some_and(|i| self.ancestors_match(i, blocked)) {
                    return;
                }
                let mut siblings = parent.map(|p| self.children_of(p)).unwrap_or_else(|| {
                    let mut ids = self.page_ids();
                    self.layers
                        .with(|ls| ids.retain(|&i| ls[i].parent.is_none()));
                    ids.reverse();
                    ids
                });
                if key == "shift+tab" {
                    siblings.reverse()
                }
                // Keep a hidden or locked current row as the starting point, not a destination.
                let start = current
                    .and_then(|i| siblings.iter().position(|&j| j == i))
                    .map_or(0, |k| k + 1);
                siblings.rotate_left(start);
                siblings.into_iter().find(available)
            }
            _ => None,
        };
        if let Some(j) = next {
            self.select_in_view(j);
        }
    }
    pub fn select_in_view(self, j: usize) {
        batch(|| {
            self.reveal_layer(j);
            self.select(vec![j]);
            if let Some([x, y, w, h]) = self
                .layers
                .with(|ls| layout::view_bounds(ls, &[j], false, self.canvas_visibility()))
            {
                let (cx, cy) = self.camera.get();
                let z = self.zoom_factor();
                let pan = |c: f32, size: f32, origin: f64, length: f64| {
                    // Selecting a partially visible layer must not move the canvas under the pointer.
                    let half = (size / z) as f64 / 2.;
                    if origin < c as f64 + half && origin + length > c as f64 - half {
                        return c;
                    }
                    let middle = (origin + length / 2.) as f32;
                    let room = ((size - 64.) / z - length as f32).max(0.) / 2.;
                    c.clamp(middle - room, middle + room)
                };
                let camera = (
                    pan(cx, self.canvas_width(), x, w),
                    pan(cy, self.canvas_height(), y, h),
                );
                if camera != (cx, cy) {
                    self.camera.set(camera)
                }
            }
        });
    }
    // Layer flags can be changed even when geometry edits are locked.
    pub fn set_layer_flags(self, ids: &[usize], visible: Option<bool>, locked: Option<bool>) {
        let changed = self.layers.with(|ls| {
            ids.iter().any(|&i| {
                let l = &ls[i];
                visible.is_some_and(|v| v != l.visible) || locked.is_some_and(|v| v != l.locked)
            })
        });
        if !changed {
            return;
        }
        self.checkpoint();
        self.layers.update(|ls| {
            for &i in ids {
                if let Some(v) = visible {
                    ls[i].visible = v;
                }
                if let Some(v) = locked {
                    ls[i].locked = v;
                }
            }
        });
        if visible.is_some() {
            self.relayout(None)
        }
    }
    pub fn toggle_visibility(self) {
        let ids = self.ids();
        if let Some(&id) = ids.last() {
            self.set_layer_flags(&ids, Some(!self.get(id).visible), None)
        }
    }
    pub fn lock(self) {
        let ids = self.ids();
        if let Some(&id) = ids.last() {
            self.set_layer_flags(&ids, None, Some(!self.get(id).locked))
        }
    }
    pub fn reveal_layer(self, i: usize) {
        if let Some(id) = self.layers.with(|ls| ls.get(i).and_then(|l| l.parent)) {
            self.set_expanded(&[id], true);
        }
    }
    // Opening a nested branch reveals its ancestors. Closing preserves child state.
    pub fn set_expanded(self, ids: &[usize], expand: bool) {
        let mut changed = std::collections::BTreeSet::new();
        self.layers.with(|ls| {
            for &id in ids {
                let mut next = Some(id);
                while let Some(i) = next {
                    if !changed.insert(i) || !expand {
                        break;
                    }
                    next = ls[i].parent;
                }
            }
        });
        let mut open = self.open_layers.get();
        let len = open.len();
        if expand {
            for id in &open {
                changed.remove(id);
            }
            open.extend(changed);
        } else {
            open.retain(|id| !changed.contains(id));
        }
        if open.len() != len {
            self.open_layers.set(open)
        }
    }
}

impl Editor {
    // Called after committing a pointer drag, within the same undo step.
    // Keyboard nudges can enter and leave sections without changing ownership
    // of children inside a frame, group, or component.
    pub(crate) fn nudge_sections(self) {
        let roots = self.roots();
        // A keyboard step only needs sections at the moved centre. For
        // multi-selection amortize the subtree mask over all candidates.
        let moving = (roots.len() > 1).then(|| self.branch_mask(roots.clone()));
        let page = self.page.get();
        let changes = self.layers.with(|ls| {
            roots
                .iter()
                .filter_map(|&id| {
                    let l = &ls[id];
                    if l.locked
                        || l.parent.is_some_and(|p| ls[p].kind != 5)
                        || self.ancestors_match(id, |_, p| p.locked)
                    {
                        return None;
                    }
                    let x = l.exact(0) + l.exact(2) / 2.;
                    let y = l.exact(1) + l.exact(3) / 2.;
                    let parent = self.page_index.with(|index| {
                        let candidates;
                        let order = if roots.len() == 1 {
                            let (cx, cy) = (x as f32, y as f32);
                            candidates = self.nearby([cx - 1., cy - 1., cx + 1., cy + 1.]);
                            candidates.as_slice()
                        } else {
                            index
                                .pages
                                .get(&page)
                                .map(Vec::as_slice)
                                .unwrap_or_default()
                        };
                        order.iter().rev().copied().find(|&p| {
                            ls[p].kind == 5
                                && self.accepts_child(p, &ls[p], x, y)
                                && !moving.as_ref().map_or_else(
                                    || index.contains(page, id, p),
                                    |mask| mask[p] == Some(true),
                                )
                        })
                    });
                    (parent != l.parent).then_some((id, parent))
                })
                .collect::<Vec<_>>()
        });
        if !changes.is_empty() {
            self.layers.update(|ls| {
                for (j, parent) in changes {
                    ls[j].parent = parent
                }
            })
        }
        for i in roots {
            if self.get(i).kind == 5 {
                self.adopt_section(i)
            }
        }
    }
    fn drop_parent(self, i: usize, l: &Layer, x: f64, y: f64, order: &[usize]) -> Option<usize> {
        self.layers.with(|ls| {
            self.page_index.with(|index| {
                let page = self.page.get();

                order.iter().rev().copied().find(|&j| {
                    (l.kind != 5 || ls[j].kind == 5)
                        && !index.contains(page, i, j)
                        && (self.accepts_child(j, &ls[j], x, y)
                            || (ls[j].master_part.is_some()
                                && gestures::drop_hit(&ls[j], x, y)
                                && self.slot_target(j, &[i])
                                && !self.ancestors_match(j, |_, a| {
                                    a.clip && !gestures::drop_hit(a, x, y)
                                })))
                })
            })
        })
    }

    // Use the same target and insertion rules for the drag marker and commit.
    pub(crate) fn insertion(
        self,
        p: usize,
        i: usize,
        x: f64,
        y: f64,
    ) -> (Vec<usize>, usize, [f32; 4]) {
        let children = self.children_of(p);
        self.layers
            .with(|ls| insertion(ls, p, i, &children, [x, y]))
    }

    pub(crate) fn insertion_hint(
        self,
        i: usize,
        delta: [f64; 2],
        frames: &mut Option<DropWindow>,
    ) -> Option<[f32; 4]> {
        self.layers.with(|ls| {
            let l = ls.get(i)?;
            if l.style.absolute
                || l.locked
                || l.master_part.is_some()
                || l.parent.is_some_and(|p| ls[p].is_group)
            {
                return None;
            }
            let x = l.exact(0) + l.exact(2) * 0.5 + delta[0];
            let y = l.exact(1) + l.exact(3) * 0.5 + delta[1];
            let nearby = DropWindow::candidates(frames, self, ls, x, y);
            let p = self.drop_parent(i, l, x, y, nearby)?;
            if !ls[p].style.container {
                return None;
            }
            let cache = &mut frames.as_mut()?.lanes;
            if cache.as_ref().is_none_or(|(id, _)| *id != p) {
                let axis = ls[p].flow_axes([0, 1])[0];
                *cache = Some((p, layout::reorder_lanes(ls, p, &self.children_of(p), axis)));
            }
            Some(insertion_marker(ls, p, i, &cache.as_ref()?.1, [x, y]).1)
        })
    }
    // Free frames use document coordinates. Only the moved subtree can
    // inherit a new mode. Flow, wrapping groups and component slots may
    // resize other branches and must still run the dependency solver.
    fn free_reparent(self, branch: &[usize], parents: [Option<usize>; 2]) -> bool {
        self.layers.with(|ls| {
            let page = self.page.get();
            let independent = |l: &Layer| {
                l.page == page
                    && !l.component
                    && !l.instance
                    && l.master_part.is_none()
                    && l.source.is_none()
                    && !l.is_group
            };
            if branch.is_empty()
                || !branch.iter().all(|&id| {
                    let l = &ls[id];
                    independent(l) && l.kind != 5 && l.bindings.is_empty()
                })
            {
                return false;
            }
            for mut next in parents {
                for _ in 0..ls.len() {
                    let Some(id) = next else { break };
                    let Some(p) = ls.get(id) else { return false };
                    if !independent(p) || p.style.container {
                        return false;
                    }
                    next = p.parent;
                }
                if next.is_some() {
                    return false;
                }
            }
            true
        })
    }

    pub fn drop_selection(self) {
        let ids = self.ids();
        let [i] = ids.as_slice() else {
            self.relayout(None);
            return;
        };
        let i = *i;
        let l = self.get(i);
        if l.locked || l.master_part.is_some() || l.parent.is_some_and(|p| self.get(p).is_group) {
            self.relayout(None);
            return;
        }
        let (x, y) = (l.exact(0) + l.exact(2) / 2., l.exact(1) + l.exact(3) / 2.);
        let nearby = self.nearby([x as f32 - 1., y as f32 - 1., x as f32 + 1., y as f32 + 1.]);
        let parent = self.drop_parent(i, &l, x, y, &nearby);
        // Moving a root in free space already translated its entire subtree.
        // No parent layout, slot ownership or inherited mode changed.
        if parent.is_none() && l.parent.is_none() {
            if l.kind == 5 {
                self.adopt_section(i)
            }
            return;
        }
        // A translation within a free frame changes neither sizing nor
        // sibling order. Keep sections, components and groups on the full path.
        if parent == l.parent
            && l.kind != 5
            && !l.component
            && !l.instance
            && !self.ancestors_match(i, |_, p| {
                p.is_group || p.style.container || p.component || p.instance || p.kind == 5
            })
        {
            return;
        }
        if parent != l.parent {
            let branch = self.branch_of(vec![i]);
            let free = self.free_reparent(&branch, [l.parent, parent]);
            self.layers.update(|ls| {
                ls[i].parent = parent;
                if parent.is_some_and(|j| ls[j].master_part.is_some()) {
                    ls[i].style.absolute = false;
                }
                for s in &mut ls[i].style.sizing {
                    if *s == layout::Size::Fill {
                        *s = layout::Size::Fixed
                    }
                }
            });
            // DFS follows layout rank. Preserve original stacking order
            // inside the branch when bringing it to the front.
            if self
                .order
                .with(|o| branch.len() != 1 || o.last() != Some(&i))
            {
                self.order.update(|o| {
                    if branch.len() == 1 {
                        o.retain(|&id| id != i);
                        o.push(i);
                        return;
                    }
                    let mut member = vec![false; self.layers.with(Vec::len)];
                    for id in branch {
                        member[id] = true;
                    }
                    let mut moved = Vec::new();
                    o.retain(|&id| {
                        if member[id] {
                            moved.push(id);
                        }
                        !member[id]
                    });
                    o.extend(moved);
                });
            }
            if let Some(p) = parent {
                self.open_layers.update(|v| {
                    if !v.contains(&p) {
                        v.push(p)
                    }
                });
            }
            if free {
                return;
            }
        }
        if l.kind == 5 {
            self.adopt_section(i)
        }
        if let Some(p) = parent
            && !l.style.absolute
            && self.get(p).style.container
        {
            let (mut siblings, at, _) = self.insertion(p, i, x, y);
            siblings.insert(at, i);
            self.layers.update(|ls| {
                for (rank, j) in siblings.into_iter().enumerate() {
                    if ls[j].style.rank != rank {
                        ls[j].style.rank = rank;
                    }
                }
            });
            if l.parent == Some(p) && l.kind != 5 {
                return self.relayout_local(i, None);
            }
        }
        if l.kind == 5 || parent == l.parent {
            // Sections may also adopt siblings outside the two parent chains.
            self.relayout(None);
        } else {
            self.sync_tree(Some([l.parent, parent]));
            self.layout_page(None);
        }
    }
}

#[test]
fn subtree_preserves_nested_selection_in_reverse_order() {
    let mut layers = vec![Layer::new("", 0); 2048];
    for (i, l) in layers.iter_mut().enumerate().take(2047) {
        l.parent = Some(i + 1);
    }
    let mask = subtree_mask(&layers, [1024, 17]);
    assert!(mask[..1025].iter().all(|v| *v == Some(true)));
    assert!(mask[1025..].iter().all(|v| *v == Some(false)));
    layers[2047].parent = Some(2046);
    assert!(subtree_mask(&layers, []).iter().all(|v| *v == Some(false)));
}

// Pick the closest wrap line or grid row before comparing main-axis centers.
// Rank remains in logical order, independent of paint order or absolute slots.
fn insertion(
    ls: &[Layer],
    p: usize,
    i: usize,
    children: &[usize],
    point: [f64; 2],
) -> (Vec<usize>, usize, [f32; 4]) {
    let f = &ls[p];
    let [a, _] = f.flow_axes([0, 1]);
    let lanes = layout::reorder_lanes(ls, p, children, a);
    let mut siblings = children.to_vec();
    siblings.retain(|&j| j != i);
    let (target, marker) = insertion_marker(ls, p, i, &lanes, point);
    let at = target.map_or(siblings.len(), |(id, after)| {
        siblings.iter().position(|&j| j == id).unwrap() + usize::from(after)
    });
    (siblings, at, marker)
}

fn insertion_marker(
    ls: &[Layer],
    p: usize,
    i: usize,
    lanes: &[Vec<usize>],
    point: [f64; 2],
) -> (Option<(usize, bool)>, [f32; 4]) {
    let f = &ls[p];
    let [a, b] = f.flow_axes([0, 1]);
    let mut best = None;
    for line in lanes {
        let mut low = f64::INFINITY;
        let mut high = f64::NEG_INFINITY;
        let mut left = None;
        let mut right = None;
        for &j in line {
            let l = &ls[j];
            if j == i || l.style.absolute || !l.visible {
                continue;
            }
            low = low.min(l.exact(b));
            high = high.max(l.exact(b) + l.exact(2 + b));
            if point[a] < l.exact(a) + l.exact(2 + a) * 0.5 {
                right.get_or_insert(j);
            } else {
                left = Some(j);
            }
        }
        let Some(id) = right.or(left) else { continue };
        let dist = (low - point[b]).max(point[b] - high).max(0.);
        let edge = match (left, right) {
            (Some(l), Some(r)) => (ls[l].exact(a) + ls[l].exact(a + 2) + ls[r].exact(a)) * 0.5,
            (_, Some(r)) => ls[r].exact(a),
            _ => ls[id].exact(a) + ls[id].exact(a + 2),
        };
        if best.is_none_or(|(d, ..): (f64, usize, bool, f64, f64, f64)| dist < d) {
            best = Some((dist, id, right.is_none(), edge, low, high));
        }
    }
    let [t, r, bottom, l] = f.style.padding_edges();
    let (at, edge, lo, hi) = if let Some((_, id, after, edge, lo, hi)) = best {
        (Some((id, after)), edge, lo, hi)
    } else {
        let [x, y] = [f.exact(0) + l as f64, f.exact(1) + t as f64];
        let [edge, lo] = f.flow_axes([x, y]);
        (
            None,
            edge,
            lo,
            lo + (f.exact(b + 2) - [l + r, t + bottom][b] as f64).max(1.),
        )
    };
    let [x, y] = f.flow_axes([edge, lo]);
    let [w, h] = f.flow_axes([0., (hi - lo).max(1.)]);
    (at, [x as f32, y as f32, w as f32, h as f32])
}

#[test]
fn insert_uses_wrapped_row_and_skips_absolute_items() {
    let mut ls = vec![Layer::new("item", 0); 6];
    ls[0].flow = 2;
    ls[0].style.container = true;
    ls[0].style.wrap = true;
    ls[0].w = 110;
    ls[0].gap = 10;
    for (j, l) in ls.iter_mut().enumerate().take(6).skip(1) {
        l.w = 50;
        l.h = 30;
        l.x = ((j - 1) % 2) as i32 * 60;
        l.y = ((j - 1) / 2) as i32 * 40;
    }
    ls[5].style.absolute = true;
    let (_, at, line) = insertion(&ls, 0, 99, &[1, 2, 3, 4, 5], [51., 52.]);
    assert_eq!((at, line), (3, [55., 40., 0., 30.]));
    ls[0].flow = 1;
    ls[0].style.wrap = false;
    let (_, at, line) = insertion(&ls, 0, 99, &[1, 3, 5], [10., 38.]);
    assert_eq!((at, line), (1, [0., 35., 50., 0.]));
}

#[test]
fn free_drop_keeps_stacking_and_rejects_layout_dependencies() {
    let runtime = ui::element::Runtime::default();
    let _guard = runtime.enter();
    let (owner, ()) = ui::element::create_root(|| {
        let ed = Editor::new(None);
        let mut ls = vec![Layer::new("node", 0); 4];
        ls[0].kind = 1;
        ls[1].kind = 1;
        ls[2].parent = Some(1);
        ls[0].x = 0;
        ls[0].y = 0;
        ls[0].w = 500;
        ls[0].h = 500;
        ls[1].x = 20;
        ls[1].y = 20;
        ed.layers.set(ls);
        ed.order.set(vec![0, 1, 2, 3]);
        ed.page.set(0);
        ed.select(vec![1]);
        let free = || ed.free_reparent(&[1, 2], [None, Some(0)]);
        assert!(free());
        ed.drop_selection();
        assert_eq!(ed.get(1).parent, Some(0));
        assert_eq!(ed.order.get(), vec![0, 3, 1, 2]);
        ed.layers.update(|ls| ls[0].style.container = true);
        assert!(!free());
        ed.layers.update(|ls| {
            ls[0].style.container = false;
            ls[0].component = true;
        });
        assert!(!free());
        ed.layers.update(|ls| {
            ls[0].component = false;
            ls[2].source = Some(3);
        });
        assert!(!free());
    });
    owner.dispose();
}

#[test]
fn cached_drop_targets_match_full_search_across_moves_and_edits() {
    let runtime = ui::element::Runtime::default();
    let _guard = runtime.enter();
    let (owner, ()) = ui::element::create_root(|| {
        let ed = Editor::new(None);
        let mut ls = vec![Layer::new("frame", 0); 401];
        for (i, l) in ls.iter_mut().enumerate() {
            l.kind = 1;
            l.x = i as i32 * 70;
            l.y = 0;
            l.w = 100;
            l.h = 100;
            l.angle = (i % 3) as i32 * 15;
        }
        ed.layers.set(ls);
        ed.order.set((0..401).collect());
        ed.page.set(0);
        let mut slot = None;
        let mut check = |x| {
            ed.layers.with(|ls| {
                let nearby = DropWindow::candidates(&mut slot, ed, ls, x, 50.);
                assert!(nearby.len() < 20);
                let hit = |order: &[usize]| ed.drop_parent(0, &ls[0], x, 50., order);
                assert_eq!(hit(nearby), ed.stacking.with(|ids| hit(ids)));
            })
        };
        ed.set_zoom(100);
        for x in (0..14000).step_by(39) {
            check(x as f64);
        }
        check(120.);
        ed.layers.update(|ls| ls[200].x = 100);
        check(120.);
    });
    owner.dispose();
}

#[test]
fn dense_nudge_uses_topmost_eligible_section_and_can_leave_it() {
    let runtime = ui::element::Runtime::default();
    let _guard = runtime.enter();
    let (owner, ()) = ui::element::create_root(|| {
        let ed = Editor::new(None);
        let mut layers = vec![Layer::new("distant", 0); 320];
        for (i, layer) in layers.iter_mut().enumerate() {
            layer.x = 10000 + i as i32 * 100;
            layer.y = 0;
            layer.w = 20;
            layer.h = 20;
        }
        layers[0].x = 0;
        for section in &mut layers[1..=3] {
            section.kind = 5;
            section.x = 100;
            section.w = 200;
            section.h = 100;
        }
        layers[3].locked = true;
        ed.layers.set(layers);
        ed.order.set((0..320).collect());
        ed.page.set(0);
        ed.select(vec![0]);
        ed.nudge(110., 0.);
        assert_eq!(ed.get(0).parent, Some(2));
        ed.nudge(-110., 0.);
        assert_eq!(ed.get(0).parent, None);
    });
    owner.dispose();
}
