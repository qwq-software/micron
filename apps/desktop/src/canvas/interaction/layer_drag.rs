use super::*;

pub const ROW_HEIGHT: f32 = 32.;
// Preserve the first level's frame gutter, then compress deeper branches.
fn step(depth: usize) -> f32 {
    if depth <= 1 { 24. } else { 16. }
}
pub fn indent(depth: usize) -> f32 {
    (1..=depth.min(5)).map(step).sum()
}

#[derive(Clone, Copy, PartialEq)]
pub struct DropTarget {
    anchor: usize,
    pub side: i32,
    pub marker: usize,
    pub indent: f32,
}

fn roots(ed: Editor, i: usize) -> Vec<usize> {
    if !ed.contains(i) || ed.others.with(Vec::is_empty) {
        return vec![i];
    }
    let mut ids = ed.ids();
    ids.retain(|&k| !ed.ancestors_match(k, |p, _| ed.contains(p)));
    ids
}

fn allowed(ed: Editor, ids: &[usize], j: usize, side: i32) -> bool {
    if ed.motion.mode.get() == 3
        || ids.is_empty()
        || ids.contains(&j)
        || ed.ancestors_match(j, |p, _| ids.contains(&p))
    {
        return false;
    }
    let page = ed.page.get();
    if !ed.layers.with(|ls| {
        ls.get(j).is_some_and(|l| l.page == page)
            && ids.iter().all(|&i| {
                ls.get(i)
                    .is_some_and(|l| l.page == page && !l.locked && l.master_part.is_none())
                    && !ed.ancestors_match(i, |_, l| l.locked || l.instance)
            })
    }) {
        return false;
    }
    let parent = if side == 0 { Some(j) } else { ed.get(j).parent };
    let Some(p) = parent else { return true };
    let l = ed.get(p);
    if l.kind != 5 && ids.iter().any(|&i| ed.get(i).kind == 5) {
        return false;
    }
    if !matches!(l.kind, 1 | 5) || l.locked || l.instance || ids.contains(&p) {
        return false;
    }
    if l.master_part.is_some() {
        return ed.slot_target(p, ids);
    }
    !ed.ancestors_match(p, |_, l| l.locked || l.instance)
}

fn commit(ed: Editor, i: usize, target: DropTarget) {
    let j = target.anchor;
    let side = target.side;
    let mut ids = roots(ed, i);
    if !allowed(ed, &ids, j, side) {
        return;
    }
    let parent = if side == 0 { Some(j) } else { ed.get(j).parent };
    let mut order = ed.order.get();
    let moved_mask = ed.branch_mask(ids.clone());
    let mut moved = Vec::new();
    order.retain(|&k| {
        if moved_mask[k] == Some(true) {
            moved.push(k);
            false
        } else {
            true
        }
    });

    let Some(mut at) = order.iter().position(|&k| k == j) else {
        return;
    };
    if side <= 0 {
        let branch = ed.branch_mask(vec![j]);
        at = order
            .iter()
            .rposition(|&k| branch[k] == Some(true))
            .unwrap()
            + 1;
    }
    order.splice(at..at, moved);
    let previous = parent.map(|p| ed.children_of(p)).unwrap_or_default();
    let auto = parent.is_some_and(|p| ed.get(p).style.container);
    let selected: std::collections::HashSet<_> = ids.iter().copied().collect();
    let mut siblings: Vec<_> = previous
        .iter()
        .copied()
        .filter(|k| !selected.contains(k))
        .collect();
    let slot = siblings
        .iter()
        .position(|&k| k == j)
        .map_or(0, |n| n + usize::from(side > 0));
    // Preserve visible order even when the selection was made in reverse.
    let same_parent = ed
        .hierarchy
        .with(|tree| ids.iter().all(|&k| tree[k].1 == parent));
    ids.clear();
    if auto && same_parent {
        ids.extend(previous.iter().copied().filter(|k| selected.contains(k)));
    } else {
        ids.extend(order.iter().rev().copied().filter(|k| selected.contains(k)));
    }
    if ids.len() != selected.len() {
        return;
    }
    siblings.splice(slot..slot, ids.iter().copied());
    if same_parent
        && (if auto {
            previous == siblings
        } else {
            ed.order.with(|o| *o == order)
        })
    {
        return;
    }
    // Reject a component containing a copy of itself before propagating instances.
    if let Some(p) = parent
        && ed.layers.with(|ls| {
            order.iter().any(|&k| {
                moved_mask[k] == Some(true)
                    && ls[k]
                        .source
                        .is_some_and(|s| s == p || ed.ancestors_match(p, |a, _| a == s))
            })
        })
    {
        return;
    }
    let result = ed.layer_transaction(ed.snapshot(), || {
        ed.order.set(order);
        ed.layers.update(|ls| {
            for &k in &ids {
                ls[k].parent = parent;
                if parent.is_some_and(|p| ls[p].master_part.is_some()) {
                    ls[k].style.absolute = false
                }
                if !auto {
                    for axis in &mut ls[k].style.sizing {
                        if *axis == layout::Size::Fill {
                            *axis = layout::Size::Fixed
                        }
                    }
                }
            }
            if parent.is_some() {
                for (rank, k) in siblings.into_iter().enumerate() {
                    ls[k].style.rank = rank
                }
            }
        });
        ed.select(ids);
    });
    match result {
        Ok(()) => ed.reveal_layer(i),
        Err(reason) => ed.notify(reason),
    }
}

fn hit(ed: Editor, rows: &[usize], i: usize, dx: f32, dy: f32, offset: f32) -> Option<DropTarget> {
    if dx.abs().max(dy.abs()) < 4. {
        return None;
    }
    let source = rows.iter().position(|&k| k == i)?;
    let y = source as f32 * ROW_HEIGHT + ROW_HEIGHT / 2. + dy + offset;
    if y < 0. || y >= (rows.len() + 1) as f32 * ROW_HEIGHT {
        return None;
    }
    let pos = (y / ROW_HEIGHT) as usize;
    let mut j = *rows.get(pos.min(rows.len() - 1))?;
    let local = y - pos as f32 * ROW_HEIGHT - ROW_HEIGHT / 2.;
    let mut side = if pos == rows.len() {
        1
    } else if local.abs() <= 9.
        && ed.layers.with(|ls| {
            ls.get(j)
                .is_some_and(|l| matches!(l.kind, 1 | 5) && !l.instance)
        })
    {
        0
    } else if local > 0. || local == 0. && dy > 0. {
        1
    } else {
        -1
    };
    // Moving left across indentation guides promotes the branch after its ancestor.
    let parent_of = |k: usize| {
        ed.hierarchy
            .with(|tree| tree.get(k).and_then(|node| node.1))
    };
    let mut depth = 0;
    let mut cursor = parent_of(j);
    while let Some(k) = cursor {
        depth += 1;
        cursor = parent_of(k);
    }
    let mut travel = if pos == rows.len() {
        f32::INFINITY
    } else if side == 0 && j != i {
        0.
    } else {
        -dx + 4.
    };
    while depth > 0 && travel >= step(depth) {
        travel -= step(depth);
        j = parent_of(j)?;
        side = 1;
        depth -= 1;
    }
    let ids = roots(ed, i);
    if !allowed(ed, &ids, j, side) {
        return None;
    }
    // The line below an expanded frame belongs below its last visible descendant.
    let mut marker = j;
    if side > 0 {
        let at = rows.iter().position(|&k| k == j)?;
        for &k in &rows[at + 1..] {
            if !ed.ancestors_match(k, |p, _| p == j) {
                break;
            }
            marker = k;
        }
    }
    Some(DropTarget {
        anchor: j,
        marker,
        side,
        indent: indent(depth),
    })
}

pub fn tree_drag(
    ed: Editor,
    i: usize,
    rows: ui::element::Memo<Vec<usize>>,
) -> impl Fn(&TouchEvent) {
    let start = signal(None::<(f32, f32, f32)>);
    move |e| {
        if ed.motion.mode.get() == 3
            || e.phase == TouchPhase::Cancel
            || ed.ui.cancelled.get() && e.phase != TouchPhase::Start
        {
            ed.ui.drop.set(None);
            start.set(None);
            return;
        }
        if let Some(p) = e.points.first() {
            let (x, y) = (p.page.x.0, p.page.y.0);
            if e.phase == TouchPhase::Start {
                ed.ui.drop.set(None);
                start.set(Some((x, y, p.location.y.0 - 12.)));
                ed.ui.cancelled.set(false);
                return;
            }
            if let Some((x0, y0, offset)) = start.get() {
                let target = if x >= 0. && x <= ed.left_width() {
                    rows.with(|list| hit(ed, list, i, x - x0, y - y0, offset))
                } else {
                    None
                };
                if target != ed.ui.drop.get() {
                    ed.ui.drop.set(target)
                }
            }
        }
        if e.phase == TouchPhase::End && start.get().is_some() {
            start.set(None);
            if let Some(target) = ed.ui.drop.get() {
                ed.ui.drop.set(None);
                batch(|| commit(ed, i, target))
            }
        }
    }
}
