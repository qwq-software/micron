use crate::*;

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
pub fn ranked_order(
    parents: &[(usize, Option<usize>)],
    order: &[usize],
    page: usize,
    ranks: &std::collections::BTreeMap<usize, usize>,
) -> Vec<usize> {
    let mut children = vec![Vec::new(); parents.len()];
    let mut stack = Vec::new();
    for &i in order.iter().rev() {
        let Some(&(p, parent)) = parents.get(i) else {
            continue;
        };
        if p != page {
            continue;
        }
        if let Some(j) = parent.filter(|&j| parents.get(j).is_some_and(|l| l.0 == page)) {
            children[j].push(i);
        } else {
            stack.push(i);
        }
    }
    let mut out = Vec::with_capacity(order.len());
    while let Some(i) = stack.pop() {
        out.push(i);
        if !ranks.is_empty() && children[i].len() > 1 {
            let mut flow: Vec<_> = children[i]
                .iter()
                .filter_map(|&j| Some((*ranks.get(&j)?, j)))
                .collect();
            flow.sort_by_key(|&(rank, _)| rank);
            let slots = children[i].iter_mut().filter(|j| ranks.contains_key(*j));
            for (slot, (_, j)) in slots.zip(flow) {
                *slot = j;
            }
        }
        stack.append(&mut children[i]);
    }
    out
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
        let mask = self.branch_mask(roots);
        self.stacking.with(|ids| {
            ids.iter()
                .copied()
                .filter(|&i| mask[i] == Some(true))
                .collect()
        })
    }
    pub(crate) fn slot_room(self, j: usize, incoming: usize) -> bool {
        let Some(spec) = self
            .get(j)
            .master_part
            .and_then(|m| self.get(m).style.exposure)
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
        let ids: Vec<_> = self
            .page_ids()
            .into_iter()
            .filter(|&j| self.ancestors_match(j, |p, _| p == i))
            .collect();
        self.layers.update(|ls| {
            for j in ids {
                ls[j].translate_precise(dx, dy)
            }
        });
    }
    pub fn children_of(self, i: usize) -> Vec<usize> {
        self.layers.with(|ls| {
            let mut children: Vec<_> = self
                .page_ids()
                .into_iter()
                .rev()
                .filter(|&j| ls[j].parent == Some(i))
                .collect();
            if ls.get(i).is_some_and(|l| l.style.container) {
                children.sort_by_key(|&j| ls[j].style.rank)
            }
            children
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
        let moving = self.branch_mask(roots.clone());
        let page = self.page_ids();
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
                    let parent = page.iter().rev().copied().find(|&p| {
                        ls[p].kind == 5
                            && moving[p] != Some(true)
                            && self.accepts_child(p, &ls[p], x, y)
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
        let branch = self.branch_mask(vec![i]);
        let (x, y) = (l.exact(0) + l.exact(2) / 2., l.exact(1) + l.exact(3) / 2.);
        let parent = self.layers.with(|ls| {
            self.stacking.with(|order| {
                order.iter().rev().copied().find(|&j| {
                    (l.kind != 5 || ls[j].kind == 5)
                        && branch[j] != Some(true)
                        && (self.accepts_child(j, &ls[j], x, y)
                            || (ls[j].master_part.is_some()
                                && gestures::drop_hit(&ls[j], x, y)
                                && self.slot_target(j, &ids)
                                && !self.ancestors_match(j, |_, a| {
                                    a.clip && !gestures::drop_hit(a, x, y)
                                })))
                })
            })
        });
        // Moving a root in free space already translated its entire subtree.
        // No parent layout, slot ownership or inherited mode changed.
        if parent.is_none() && l.parent.is_none() {
            if l.kind == 5 {
                self.adopt_section(i)
            }
            return;
        }
        if parent != l.parent {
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
            // A detached frame must also land above existing canvas roots.
            self.order.update(|o| {
                let moved: Vec<_> = o
                    .iter()
                    .copied()
                    .filter(|&j| branch[j] == Some(true))
                    .collect();
                o.retain(|&j| branch[j] != Some(true));
                o.extend(moved);
            });
            if let Some(p) = parent {
                self.open_layers.update(|v| {
                    if !v.contains(&p) {
                        v.push(p)
                    }
                });
            }
        }
        if l.kind == 5 {
            self.adopt_section(i)
        }
        if let Some(p) = parent
            && !l.style.absolute
            && self.get(p).style.container
        {
            let vertical = self.get(p).flow == 1;
            let mut siblings = self.children_of(p);
            siblings.retain(|&j| j != i);
            let at = siblings
                .iter()
                .position(|&j| {
                    let child = self.get(j);
                    if vertical {
                        y < child.exact(1) + child.exact(3) / 2.
                    } else {
                        x < child.exact(0) + child.exact(2) / 2.
                    }
                })
                .unwrap_or(siblings.len());
            siblings.insert(at, i);
            self.layers.update(|ls| {
                for (rank, j) in siblings.into_iter().enumerate() {
                    ls[j].style.rank = rank
                }
            });
        }
        self.relayout(None);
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
