use super::*;
use std::collections::{HashMap, HashSet};

// Rows are in Layers-panel order (front to back). Moving a run by one
// exchanges it with just one neighbour, independent of selection order.
fn shift(rows: &mut [usize], selected: &HashSet<usize>, toward_start: bool, edge: bool) {
    if edge {
        rows.sort_by_key(|i| selected.contains(i) != toward_start);
    } else if toward_start {
        for i in 1..rows.len() {
            if selected.contains(&rows[i]) && !selected.contains(&rows[i - 1]) {
                rows.swap(i - 1, i);
            }
        }
    } else {
        for i in (1..rows.len()).rev() {
            if selected.contains(&rows[i - 1]) && !selected.contains(&rows[i]) {
                rows.swap(i - 1, i);
            }
        }
    }
}

#[derive(Clone, Copy)]
enum Move {
    Stack { front: bool, edge: bool },
    Flow { dx: f64, dy: f64 },
}

impl Editor {
    pub fn arrange(self, front: bool, edge: bool) {
        let selected = self.movable_selection();
        if !selected.is_empty() {
            self.reorder(selected, Move::Stack { front, edge });
        }
    }

    pub(crate) fn nudge_layout(self, dx: f64, dy: f64) -> bool {
        let moving = self.movable_selection();
        let managed = self.layers.with(|ls| {
            moving.iter().any(|&i| {
                !ls[i].style.absolute && ls[i].parent.is_some_and(|p| ls[p].style.container)
            })
        });
        if managed {
            self.reorder(moving, Move::Flow { dx, dy });
        }
        managed
    }

    fn reorder(self, ids: Vec<usize>, movement: Move) {
        let ids: HashSet<_> = ids.into_iter().collect();
        let selected: HashSet<_> = ids
            .iter()
            .copied()
            .filter(|&i| !self.ancestors_match(i, |j, l| ids.contains(&j) || l.instance))
            .collect();
        if selected.is_empty() {
            return;
        }
        // A mixed selection can contain both flow children and freely placed
        // objects. Translate only the latter, in the same undo transaction.
        let free = if matches!(movement, Move::Flow { .. }) {
            let roots = self.layers.with(|ls| {
                selected
                    .iter()
                    .copied()
                    .filter(|&i| {
                        ls[i].style.absolute || !ls[i].parent.is_some_and(|p| ls[p].style.container)
                    })
                    .collect()
            });
            self.branch_of(roots)
        } else {
            vec![]
        };
        let page = self.page.get();
        let mut order = self.order.get();
        let mut ranks = Vec::new();
        let mut changed = false;
        self.layers.with(|ls| {
            let mut groups: HashMap<_, Vec<usize>> =
                selected.iter().map(|&i| (ls[i].parent, vec![])).collect();
            for (slot, &i) in order.iter().enumerate().rev() {
                if ls[i].page == page
                    && let Some(slots) = groups.get_mut(&ls[i].parent)
                {
                    slots.push(slot);
                }
            }
            for (parent, slots) in groups {
                let auto = parent.filter(|&p| ls[p].style.container);
                let mut rows: Vec<_> = slots.iter().map(|&s| order[s]).collect();
                if auto.is_some() {
                    rows.sort_by_key(|&i| ls[i].style.rank)
                }
                let before = rows.clone();
                match movement {
                    Move::Stack { front, edge } => shift(&mut rows, &selected, front, edge),
                    Move::Flow { dx, dy } => {
                        let axis = usize::from(dy != 0.);
                        let backward = dx < 0. || dy < 0.;
                        let Some(p) = auto else { continue };
                        let lanes = layout::reorder_lanes(ls, p, &rows, axis);
                        let indices: HashMap<_, _> =
                            rows.iter().enumerate().map(|(k, &j)| (j, k)).collect();
                        for mut lane in lanes {
                            let positions: Vec<_> = lane.iter().map(|j| indices[j]).collect();
                            shift(&mut lane, &selected, backward, false);
                            for (k, j) in positions.into_iter().zip(lane) {
                                rows[k] = j
                            }
                        }
                    }
                }
                if rows == before {
                    continue;
                }
                changed = true;
                for (rank, (&slot, j)) in slots.iter().zip(rows).enumerate() {
                    order[slot] = j;
                    if auto.is_some() {
                        ranks.push((j, rank))
                    }
                }
            }
        });
        if !changed && free.is_empty() {
            return;
        }
        if let Err(reason) = self.layer_transaction(self.snapshot(), || {
            self.order.set(order);
            if !ranks.is_empty() || !free.is_empty() {
                self.layers.update(|ls| {
                    if let Move::Flow { dx, dy } = movement {
                        for i in free {
                            placement::translate(&mut ls[i], [dx, dy]);
                        }
                    }
                    for (j, rank) in ranks {
                        ls[j].style.rank = rank
                    }
                })
            }
        }) {
            self.notify(reason)
        }
    }
}

#[test]
fn stack_moves_preserve_runs_and_stop_at_edges() {
    let mut row = [0, 1, 2, 3, 4, 5, 6];
    let ids = HashSet::from([0, 2, 3, 5]);
    shift(&mut row, &ids, true, false);
    assert_eq!(row, [0, 2, 3, 1, 5, 4, 6]);
    shift(&mut row, &ids, false, false);
    assert_eq!(row, [1, 0, 2, 3, 4, 5, 6]);
    shift(&mut row, &ids, false, true);
    assert_eq!(row, [1, 4, 6, 0, 2, 3, 5]);
    shift(&mut row, &ids, false, false);
    assert_eq!(row, [1, 4, 6, 0, 2, 3, 5]);
    shift(&mut row, &ids, true, true);
    assert_eq!(row, [0, 2, 3, 5, 1, 4, 6]);
}
