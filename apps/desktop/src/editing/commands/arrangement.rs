mod smart;
mod tidy;
use super::*;
pub(crate) use smart::SmartSpacing;
use std::collections::{HashMap, HashSet};

#[derive(Clone, Copy)]
enum Arrangement {
    Space,
    Pack,
    Edges(usize),
}

impl Editor {
    fn arrangement_roots(self) -> Vec<usize> {
        let selected: HashSet<_> = self.ids().into_iter().collect();
        selected
            .iter()
            .copied()
            .filter(|&i| !self.ancestors_match(i, |p, _| selected.contains(&p)))
            .collect()
    }

    pub(crate) fn alignment_enabled(self) -> bool {
        let ids = self.arrangement_roots();
        self.layers.with(|ls| {
            (ids.len() > 1 || ids.first().is_some_and(|&i| ls[i].parent.is_some()))
                && ids.iter().any(|&i| self.can_arrange(ls, i))
        })
    }

    pub(crate) fn spacing_enabled(self, minimum: usize) -> bool {
        if self.others.with(|ids| ids.len() + 1 < minimum) {
            return false;
        }
        let roots = self.arrangement_roots();
        roots.len() >= minimum
            && self
                .layers
                .with(|ls| roots.iter().any(|&i| self.can_arrange(ls, i)))
    }

    pub fn align(self, n: usize) {
        self.align_selection(n, false);
    }

    // 0..=2 horizontal, 3..=5 vertical, 6 centers both axes in one undo step.
    pub(crate) fn align_selection(self, n: usize, as_group: bool) -> bool {
        let ids = self.arrangement_roots();
        if ids.is_empty() || n > 6 {
            return false;
        }
        let mut shifts = HashMap::new();
        let valid = self.layers.with(|ls| {
            let target_parent = as_group || ids.len() == 1;
            // Validate every parent before moving any subtree.
            if target_parent
                && ids
                    .iter()
                    .any(|&i| ls[i].parent.is_none() || !self.can_arrange(ls, i))
            {
                return false;
            }
            if !target_parent && !ids.iter().any(|&i| self.can_arrange(ls, i)) {
                return false;
            }
            let mut bounds = HashMap::new();
            let items: Vec<_> = ids
                .iter()
                .map(|&id| {
                    let rect = layout::world_edges(&ls[id]);
                    let parent = if target_parent { ls[id].parent } else { None };
                    let group = bounds.entry(parent).or_insert(rect);
                    for a in 0..2 {
                        group[a] = group[a].min(rect[a]);
                        group[a + 2] = group[a + 2].max(rect[a + 2]);
                    }
                    (id, parent, rect)
                })
                .collect();
            for (id, parent, rect) in items {
                let group = bounds[&parent];
                let target = parent.map_or(group, |p| layout::world_edges(&ls[p]));
                let source = if as_group { group } else { rect };
                let mut shift = [0.; 2];
                for axis in 0..2 {
                    if n != 6 && n / 3 != axis {
                        continue;
                    }
                    let t = if n == 6 { 0.5 } else { (n % 3) as f64 / 2. };
                    let anchor = |r: [f64; 4]| r[axis] * (1. - t) + r[axis + 2] * t;
                    shift[axis] = numeric::thousandths(anchor(target) - anchor(source));
                }
                shifts.insert(id, shift);
            }
            true
        });
        if valid {
            self.apply_arrangement(shifts);
        }
        valid
    }

    pub fn distribute(self, horizontal: bool) {
        self.arrange_axis(usize::from(!horizontal), Arrangement::Space)
    }
    pub fn pack(self, axis: usize) {
        self.arrange_axis(axis, Arrangement::Pack)
    }
    pub fn distribute_edges(self, n: usize) {
        self.arrange_axis(n / 3, Arrangement::Edges(n % 3))
    }

    fn arrange_axis(self, axis: usize, arrangement: Arrangement) {
        let roots = self.arrangement_roots();
        if roots.len()
            < if matches!(arrangement, Arrangement::Pack) {
                2
            } else {
                3
            }
        {
            return;
        }
        struct Item {
            id: usize,
            start: f64,
            size: f64,
            movable: bool,
        }
        let mut items = self.layers.with(|ls| {
            roots
                .into_iter()
                .map(|id| {
                    let rect = layout::world_edges(&ls[id]);
                    Item {
                        id,
                        start: rect[axis],
                        size: rect[axis + 2] - rect[axis],
                        movable: self.can_arrange(ls, id),
                    }
                })
                .collect::<Vec<_>>()
        });
        items.sort_by(|a, b| a.start.total_cmp(&b.start).then(a.id.cmp(&b.id)));
        let anchor = |item: &Item| match arrangement {
            Arrangement::Edges(side) => item.start + item.size * side as f64 / 2.,
            _ => item.start,
        };
        match arrangement {
            Arrangement::Edges(_) => items.sort_by(|a, b| anchor(a).total_cmp(&anchor(b))),
            Arrangement::Space => {
                // Overlapping layers can put the far edge before the last origin.
                let end = |item: &Item| item.start + item.size;
                let outer = (0..items.len())
                    .max_by(|&a, &b| end(&items[a]).total_cmp(&end(&items[b])))
                    .unwrap();
                if outer == 0 {
                    return;
                }
                items[outer..].rotate_left(1);
            }
            Arrangement::Pack => {}
        }
        let snap = matches!(arrangement, Arrangement::Space) && self.options.pixel_snap.get();
        let mut shifts = HashMap::new();
        // Immovable layers (including auto-layout children) end one interval
        // and start the next. Apply every interval in a single undo step.
        let mut first = 0;
        for last in 1..items.len() {
            if items[last].movable && last + 1 < items.len() {
                continue;
            }
            let span = &items[first..last];
            let start = anchor(&items[first]);
            let distance = anchor(&items[last]) - start;
            let free = match arrangement {
                Arrangement::Pack => 0.,
                Arrangement::Space => distance - span.iter().map(|item| item.size).sum::<f64>(),
                Arrangement::Edges(_) => distance,
            };
            let include_last = matches!(arrangement, Arrangement::Pack) && items[last].movable;
            let end = last + usize::from(include_last);
            let mut occupied = 0.;
            for (k, item) in items[first + 1..end].iter().enumerate() {
                if !matches!(arrangement, Arrangement::Edges(_)) {
                    occupied += span[k].size;
                }
                // Accumulating a repeating gap can put a half pixel just
                // below the snap threshold. Interpolate from the fixed end.
                let cursor = start + occupied + free * (k + 1) as f64 / span.len() as f64;
                let target = if snap { cursor.round() } else { cursor };
                let mut shift = [0.; 2];
                shift[axis] = numeric::thousandths(target - anchor(item));
                shifts.insert(item.id, shift);
            }
            first = last;
        }
        self.apply_arrangement(shifts);
    }

    fn can_arrange(self, ls: &[Layer], i: usize) -> bool {
        !ls[i].locked
            && !self.ancestors_match(i, |_, l| l.locked)
            && (ls[i].style.absolute || !ls[i].parent.is_some_and(|p| ls[p].style.container))
    }

    // Apply each delta to its subtree once, even for nested selections.
    fn apply_arrangement(self, mut shifts: HashMap<usize, [f64; 2]>) {
        self.layers
            .with(|ls| shifts.retain(|&i, d| *d != [0., 0.] && self.can_arrange(ls, i)));
        if self.shift_subtrees(shifts, false).is_err() {
            self.notify("Position outside document limits");
        }
    }

    // Stacking visits parents first. Resolve inherited moves before checkpointing
    // so even a descendant outside the document range rejects the whole move.
    fn shift_subtrees(
        self,
        mut shifts: HashMap<usize, [f64; 2]>,
        preview: bool,
    ) -> Result<(), &'static str> {
        if shifts.is_empty() {
            return Ok(());
        }
        let roots: Vec<_> = shifts.keys().copied().collect();
        let top_level = self
            .layers
            .with(|ls| roots.iter().all(|&i| ls[i].parent.is_none()));
        let ids = self.branch_of(roots);
        let valid = self.layers.with(|ls| {
            ids.iter().all(|&i| {
                let layer = &ls[i];
                if let Some(delta) = layer.parent.and_then(|p| shifts.get(&p).copied()) {
                    shifts.entry(i).or_insert(delta);
                }
                shifts
                    .get(&i)
                    .is_none_or(|&d| placement::can_translate(layer, d))
            })
        });
        if !valid {
            return Err("Position outside document limits");
        }
        if !preview {
            self.checkpoint();
        }
        self.layers.update(|ls| {
            for (i, delta) in shifts {
                placement::translate(&mut ls[i], delta);
            }
        });
        // Top-level translation leaves all internal constraints intact.
        if !top_level {
            self.relayout(None);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scene(test: impl FnOnce(Editor)) {
        let runtime = ui::element::Runtime::default();
        let _guard = runtime.enter();
        let (owner, ()) = ui::element::create_root(|| {
            let ed = Editor::new(None);
            let mut parent = Layer::new("Frame", 0);
            parent.kind = 1;
            (parent.x, parent.y, parent.w, parent.h) = (0, 0, 300, 200);
            let mut a = parent.clone();
            a.parent = Some(0);
            (a.x, a.y, a.w, a.h) = (20, 10, 60, 40);
            let mut b = a.clone();
            b.kind = 2;
            (b.x, b.y) = (120, 70);
            let mut child = b.clone();
            (child.x, child.y, child.w, child.h) = (25, 15, 10, 10);
            child.parent = Some(1);
            ed.layers.set(vec![parent, a, b, child]);
            ed.order.set(vec![0, 1, 2, 3]);
            ed.select(vec![1, 2]);
            test(ed);
        });
        owner.dispose()
    }

    #[test]
    fn mcp_align_parent_moves_nested_selection_once() {
        scene(|ed| {
            ed.select(vec![1, 2, 3]);
            ed.layers.update(|ls| {
                ls[0].w = 301;
                ls[0].set_fraction(2, 300.5)
            });
            let request =
                serde_json::json!({"op":"editor_action","action":"align_parent","name":"both"});
            crate::bridge::execute(ed, &request).unwrap();
            assert_eq!((ed.get(1).exact(0), ed.get(1).y), (70.25, 50));
            assert_eq!((ed.get(2).exact(0), ed.get(2).y), (170.25, 110));
            assert_eq!((ed.get(3).exact(0), ed.get(3).y), (75.25, 55));
            ed.history(false);
            assert_eq!((ed.get(3).x, ed.get(3).y), (25, 15));
        })
    }

    #[test]
    fn parent_alignment_respects_layout_and_locks() {
        scene(|ed| {
            ed.layers.update(|ls| ls[0].style.container = true);
            assert!(!ed.alignment_enabled());
            assert!(!ed.align_selection(2, true));
            ed.layers.update(|ls| {
                ls[1].style.absolute = true;
                ls[2].style.absolute = true;
                ls[2].locked = true;
            });
            assert!(!ed.align_selection(2, true));
            assert_eq!(ed.get(1).x, 20);
            ed.layers.update(|ls| ls[2].locked = false);
            assert!(ed.align_selection(2, true));
            assert_eq!((ed.get(1).x, ed.get(2).x), (140, 240));
            ed.select(vec![2, 3]);
            assert!(ed.align_selection(1, true));
            assert_eq!((ed.get(2).x, ed.get(3).x), (120, 165));
        })
    }

    #[test]
    fn cross_frame_alignment_groups_siblings_and_undoes_once() {
        scene(|ed| {
            ed.layers.update(|ls| {
                let mut other = ls[0].clone();
                other.x = 401;
                other.set_fraction(0, 400.5);
                ls.push(other);
                let mut item = ls[2].clone();
                item.parent = Some(4);
                item.x = 440;
                ls.push(item);
            });
            ed.order.set((0..6).collect());
            ed.select(vec![1, 2, 3, 5]);
            let cmd =
                serde_json::json!({"op":"editor_action","action":"align_parent","name":"right"});
            ed.layers.update(|ls| ls[4].locked = true);
            assert!(crate::bridge::execute(ed, &cmd).is_err());
            assert_eq!(ed.get(1).x, 20);
            ed.layers.update(|ls| ls[4].locked = false);
            crate::bridge::execute(ed, &cmd).unwrap();
            assert_eq!((ed.get(1).x, ed.get(2).x, ed.get(3).x), (140, 240, 145));
            assert_eq!(ed.get(5).exact(0), 640.5);
            ed.history(false);
            assert_eq!((ed.get(1).x, ed.get(3).x, ed.get(5).x), (20, 25, 440));
            ed.history(true);
            assert_eq!(ed.get(5).exact(0), 640.5);
        })
    }

    fn locked_row(ed: Editor) {
        ed.layers.set(
            [0, 20, 60, 80, 200]
                .into_iter()
                .map(|x| {
                    let mut l = Layer::new("Tile", 0);
                    (l.x, l.y, l.w, l.h) = (x, x, 10, 10);
                    l.locked = x == 60;
                    l
                })
                .collect(),
        );
        ed.order.set((0..5).collect());
        ed.select(vec![4, 2, 0, 3, 1]);
    }

    #[test]
    fn locked_middle_splits_spacing_and_undoes_once() {
        scene(|ed| {
            locked_row(ed);
            let before = ed.snapshot();
            ed.distribute(true);
            assert_eq!(std::array::from_fn(|i| ed.get(i).x), [0, 30, 60, 130, 200]);
            let depth = ed.past.with(Vec::len);
            ed.distribute(true);
            assert_eq!(ed.past.with(Vec::len), depth);
            ed.history(false);
            assert!(ed.snapshot() == before);
        })
    }

    #[test]
    fn locked_middle_splits_vertical_center_distribution() {
        scene(|ed| {
            locked_row(ed);
            ed.layers.update(|ls| {
                ls[2].w = 30;
                ls[2].angle = 90;
            });
            ed.distribute_edges(4);
            assert_eq!(std::array::from_fn(|i| ed.get(i).y), [0, 30, 60, 130, 200]);
        })
    }

    #[test]
    fn locked_middle_restarts_pack_at_rotated_edge() {
        scene(|ed| {
            locked_row(ed);
            ed.layers.update(|ls| {
                ls[2].h = 30;
                ls[2].angle = 90;
            });
            ed.pack(0);
            assert_eq!(std::array::from_fn(|i| ed.get(i).x), [0, 10, 60, 80, 90]);
        })
    }

    #[test]
    fn pixel_snap_preserves_exact_halfway_with_repeating_gaps() {
        scene(|ed| {
            ed.layers.set(
                [0, 4, 8, 12, 16, 20, 25]
                    .into_iter()
                    .map(|x| {
                        let mut l = Layer::new("Tick", 0);
                        (l.x, l.w) = (x, 1);
                        l
                    })
                    .collect(),
            );
            ed.order.set((0..7).collect());
            ed.select((0..7).collect());
            ed.options.pixel_snap.set(true);
            ed.distribute(true);
            assert_eq!(
                std::array::from_fn(|i| ed.get(i).x),
                [0, 4, 8, 13, 17, 21, 25]
            );
            ed.options.pixel_snap.set(false);
            ed.distribute(true);
            assert_eq!(ed.get(3).exact(0), 12.5);
        })
    }

    #[test]
    fn pixel_snap_distributes_without_drifting_endpoints() {
        scene(|ed| {
            ed.layers.update(|ls| {
                ls[3].parent = Some(0);
                ls[3].x = 171;
                ls[3].w = 60;
            });
            ed.select(vec![1, 2, 3]);
            ed.options.pixel_snap.set(true);
            ed.distribute(true);
            assert_eq!(
                (ed.get(1).x, ed.get(2).exact(0), ed.get(3).x),
                (20, 96., 171)
            );
            ed.options.pixel_snap.set(false);
            ed.distribute(true);
            assert_eq!(ed.get(2).exact(0), 95.5);
        })
    }
    #[test]
    fn smart_gap_moves_descendants_and_rejects_out_of_range_before_commit() {
        scene(|ed| {
            ed.layers.update(|ls| {
                ls[2].y = 10;
                ls[3].parent = Some(2);
                ls[3].x = 125;
            });
            let request = serde_json::json!({"op":"editor_action","action":"set_spacing","name":"horizontal","gap":12.5});
            crate::bridge::execute(ed, &request).unwrap();
            assert_eq!(
                (ed.get(1).x, ed.get(2).exact(0), ed.get(3).exact(0)),
                (20, 92.5, 97.5)
            );
            ed.history(false);
            assert_eq!((ed.get(2).x, ed.get(3).x), (120, 125));
            ed.layers.update(|ls| ls[3].x = 9_999_990);
            let before = ed.snapshot();
            let redo = ed.future.with(Vec::len);
            assert!(ed.set_smart_spacing(0, 60., false).is_err());
            assert!(before == ed.snapshot());
            assert_eq!(redo, ed.future.with(Vec::len));
            ed.layers.update(|ls| ls[1].locked = true);
            assert!(ed.smart_spacing(0).is_none());
        })
    }

    fn animated_row(ed: Editor) {
        ed.layers.update(|ls| {
            ls[2].y = 10;
            for (id, track) in [(1, 0), (2, 1), (3, 1)] {
                let layer = &mut ls[id];
                let mut key = crate::document::Key::from_layer(layer, 0);
                key.track = track;
                layer.style.keys.push(key);
                key.ms = 1000;
                key.x += 20;
                layer.style.keys.push(key);
            }
        });
    }

    fn sampled_x(ed: Editor, id: usize, ms: i32) -> f64 {
        ed.layers.with(|ls| {
            let mut frame = ls.to_vec();
            crate::motion::sample_into(ls, ms, &mut frame);
            frame[id].exact(0)
        })
    }

    #[test]
    fn animated_reorder_translates_nested_motion_and_undoes_once() {
        scene(|ed| {
            animated_row(ed);
            let before = ed.snapshot();
            let middle = sampled_x(ed, 3, 500);
            ed.reorder_smart(&[1], 2, false).unwrap();
            assert_eq!(sampled_x(ed, 1, 0), 120.);
            assert_eq!(sampled_x(ed, 3, 500), middle + 100.);
            assert_eq!(sampled_x(ed, 2, 1000), 40.);
            ed.history(false);
            assert!(ed.snapshot() == before);
            ed.history(true);
            assert_eq!(sampled_x(ed, 3, 500), middle + 100.);
        })
    }

    #[test]
    fn animated_spacing_preserves_fractional_motion_path() {
        scene(|ed| {
            animated_row(ed);
            ed.set_smart_spacing(0, 12.5, false).unwrap();
            assert_eq!(sampled_x(ed, 2, 0), 92.5);
            assert_eq!(sampled_x(ed, 2, 1000), 112.5);
            ed.set_smart_spacing(0, 40., false).unwrap();
            assert_eq!(sampled_x(ed, 2, 0), 120.);
        })
    }

    #[test]
    fn animated_reorder_rejects_descendant_key_overflow_atomically() {
        scene(|ed| {
            animated_row(ed);
            ed.layers.update(|ls| ls[3].style.keys[1].x = 9_999_900);
            let before = ed.snapshot();
            let depth = ed.past.with(Vec::len);
            assert!(ed.reorder_smart(&[1], 2, false).is_err());
            assert!(ed.snapshot() == before);
            assert_eq!(ed.past.with(Vec::len), depth);
        })
    }

    #[test]
    fn animated_alignment_preserves_key_offsets() {
        scene(|ed| {
            animated_row(ed);
            ed.align(2);
            assert_eq!(sampled_x(ed, 1, 1000), 140.);
            assert_eq!(sampled_x(ed, 3, 0), 125.);
        })
    }

    #[test]
    fn animated_nudge_moves_nested_keys_and_merges_undo() {
        scene(|ed| {
            animated_row(ed);
            let before = ed.snapshot();
            ed.nudge(0.4, 0.);
            ed.nudge(0.4, 0.);
            assert_eq!(sampled_x(ed, 1, 0), 20.8);
            assert_eq!(sampled_x(ed, 2, 1000), 140.8);
            assert_eq!(sampled_x(ed, 3, 0), 25.8);
            ed.history(false);
            assert!(ed.snapshot() == before);
            ed.history(true);
            assert_eq!(sampled_x(ed, 3, 0), 25.8);
        })
    }

    #[test]
    fn animated_nudge_rejects_overflow_without_merging_next_edit() {
        scene(|ed| {
            animated_row(ed);
            ed.layers.update(|ls| ls[3].style.keys[1].x = 9_999_999);
            let before = ed.snapshot();
            let depth = ed.past.with(Vec::len);
            assert_eq!(
                ed.translate_precise(1., 0., true),
                Err("Position outside document limits")
            );
            assert!(before == ed.snapshot());
            assert_eq!(ed.past.with(Vec::len), depth);
            ed.nudge(-1., 0.);
            assert_eq!(ed.get(1).x, 19);
            ed.history(false);
            assert!(before == ed.snapshot());
        })
    }

    #[test]
    fn animated_copy_preserves_offset_across_fractional_boundaries() {
        let mut l = Layer::new("Animated", 0);
        l.x = 10;
        l.y = -10;
        l.set_fraction(0, 10.4);
        l.set_fraction(1, -10.4);
        let key = crate::document::Key::from_layer(&l, 0);
        l.style.keys.push(key);
        placement::translate(&mut l, [0.2, -0.2]);
        assert_eq!((l.style.keys[0].x, l.style.keys[0].y), (11, -11));
        placement::translate(&mut l, [-0.2, 0.2]);
        assert_eq!((l.style.keys[0].x, l.style.keys[0].y), (10, -10));
    }

    #[test]
    fn smart_reorder_moves_subtrees_without_restacking() {
        scene(|ed| {
            ed.layers.update(|ls| ls[2].y = 10);
            let before = ed.snapshot();
            ed.reorder_smart(&[1], 2, false).unwrap();
            assert_eq!((ed.get(1).x, ed.get(2).x, ed.get(3).x), (120, 20, 125));
            assert_eq!(ed.order.get(), before.order);
            assert_eq!(ed.get(3).parent, Some(1));
            ed.history(false);
            assert!(ed.snapshot() == before);
        })
    }
    #[test]
    fn smart_marks_duplicate_and_delete_whole_subtrees_atomically() {
        scene(|ed| {
            ed.layers.update(|ls| ls[2].y = 10);
            let before = ed.snapshot();
            ed.mark_smart(1, false);
            ed.copy_selection();
            assert_eq!(
                ed.clipboard.get().iter().map(|x| x.0).collect::<Vec<_>>(),
                vec![1, 3]
            );
            ed.duplicate(None);
            let marks = ed.ui.smart_marks.get();
            assert_eq!(marks.len(), 1);
            let copy = marks[0];
            assert_ne!(copy, 1);
            assert_eq!(ed.get(copy).parent, Some(0));
            assert_eq!((ed.get(copy).x, ed.get(2).x), (120, 220));
            let child = ed.children_of(copy)[0];
            assert_eq!(ed.get(child).x, 125);
            ed.remove();
            assert_eq!(ed.get(2).x, 120);
            assert_eq!(ed.order.get(), before.order);
            ed.history(false);
            assert_eq!(ed.get(2).x, 220);
            ed.history(false);
            assert!(before == ed.snapshot());
        })
    }

    // The second row skips the first column. Uneven horizontal gaps
    // leave only the vertical smart-spacing projection available.
    fn sparse_grid(ed: Editor) {
        ed.layers.update(|ls| {
            ls.clear();
            for (x, y) in [(0, 0), (80, 0), (200, 0), (80, 50), (200, 50)] {
                let mut l = Layer::new("Cell", 0);
                (l.kind, l.x, l.y, l.w, l.h) = (2, x, y, 60, 40);
                ls.push(l);
            }
            ls[3].kind = 1;
            let mut child = Layer::new("Child", 0);
            (child.parent, child.x, child.y, child.w, child.h) = (Some(3), 85, 55, 10, 10);
            ls.push(child);
        });
        ed.order.set((0..6).collect());
        ed.select(vec![4, 2, 1, 3, 0]);
        assert!(ed.smart_spacing(0).is_none());
        assert_eq!(ed.smart_spacing(1).unwrap().value, 10.);
    }

    #[test]
    fn sparse_grid_delete_preserves_other_columns_and_children() {
        scene(|ed| {
            sparse_grid(ed);
            let before = ed.snapshot();
            ed.edit_smart_layers(&[1], false).unwrap();
            assert_eq!((ed.get(3).y, ed.get(4).y, ed.get(5).y), (0, 50, 5));
            ed.history(false);
            assert!(ed.snapshot() == before);
            ed.history(true);
            assert_eq!((ed.get(3).y, ed.get(4).y, ed.get(5).y), (0, 50, 5));
        })
    }

    #[test]
    fn sparse_grid_duplicate_handles_isolated_and_rotated_cells() {
        scene(|ed| {
            sparse_grid(ed);
            ed.layers.update(|ls| {
                (ls[2].x, ls[2].y, ls[2].w, ls[2].h, ls[2].angle) = (210, -10, 40, 60, 90);
            });
            let before = ed.snapshot();
            ed.edit_smart_layers(&[2, 0], true).unwrap();
            assert_eq!((ed.get(3).y, ed.get(4).y, ed.get(5).y), (50, 100, 55));
            let mut copies = ed
                .ui
                .smart_marks
                .get()
                .into_iter()
                .map(|i| layout::world_edges(&ed.get(i)))
                .collect::<Vec<_>>();
            copies.sort_by(|a, b| a[0].total_cmp(&b[0]));
            assert_eq!(copies, [[0., 50., 60., 90.], [200., 50., 260., 90.]]);
            ed.history(false);
            assert!(ed.snapshot() == before);
        })
    }

    #[test]
    fn sparse_grid_ambiguous_columns_leave_selection_and_history_intact() {
        scene(|ed| {
            sparse_grid(ed);
            ed.layers.update(|ls| ls[3].x = 40);
            assert!(ed.smart_spacing(1).is_some());
            let before = ed.snapshot();
            let depth = ed.past.with(Vec::len);
            for duplicate in [false, true] {
                assert!(ed.edit_smart_layers(&[1], duplicate).is_err());
                assert!(ed.snapshot() == before);
                assert_eq!(ed.past.with(Vec::len), depth);
            }
        })
    }

    #[test]
    fn smart_grid_reflows_only_the_affected_column() {
        scene(|ed| {
            ed.layers.update(|ls| {
                for (id, l) in ls.iter_mut().enumerate() {
                    l.parent = None;
                    l.kind = 2;
                    (l.x, l.y, l.w, l.h) = ((id as i32 % 2) * 80, (id as i32 / 2) * 50, 60, 40);
                }
            });
            ed.select(vec![0, 1, 2, 3]);
            assert!(ed.reorder_smart(&[0, 1], 3, false).is_err());
            ed.edit_smart_layers(&[0], true).unwrap();
            assert_eq!((ed.get(2).y, ed.get(3).y), (100, 50));
            ed.history(false);
            ed.edit_smart_layers(&[1], false).unwrap();
            assert_eq!((ed.get(2).y, ed.get(3).y), (50, 0));
        })
    }
    #[test]
    fn smart_rotated_edge_resize_keeps_opposite_handle_and_spacing() {
        scene(|ed| {
            ed.layers.update(|ls| {
                ls[2].y = 10;
                ls[2].angle = 90;
                ls[2].style.maximum[0] = 67;
            });
            let before = ed.snapshot();
            let gap = ed.smart_spacing(0).unwrap().value;
            let edges = layout::world_edges(&ed.get(2));
            ed.resize_smart(&[2], [10., 0.], [0., 0.5]).unwrap();
            let after = ed.snapshot();
            assert_eq!(
                layout::world_edges(&ed.get(2)),
                [edges[0], edges[1], edges[2], edges[3] + 7.]
            );
            assert_eq!(ed.smart_spacing(0).unwrap().value, gap);
            assert_eq!((ed.get(1).x, ed.get(3).x), (20, 25));
            ed.history(false);
            assert!(ed.snapshot() == before);
            ed.history(true);
            assert!(ed.snapshot() == after);
        })
    }

    #[test]
    fn smart_rotated_locked_ratio_respects_local_end_anchor() {
        scene(|ed| {
            ed.layers.update(|ls| {
                ls[2].y = 10;
                ls[2].angle = -180;
                ls[2].style.lock_ratio = true;
            });
            let gap = ed.smart_spacing(0).unwrap().value;
            ed.resize_smart(&[2], [9., 0.], [1., 1.]).unwrap();
            let l = ed.get(2);
            assert_eq!((l.x, l.y, l.w, l.h), (120, 10, 69, 46));
            assert_eq!(ed.smart_spacing(0).unwrap().value, gap);
            assert_eq!((ed.get(1).x, ed.get(3).x), (20, 25));
        })
    }

    #[test]
    fn smart_rotated_mixed_row_reflows_by_visual_width() {
        scene(|ed| {
            ed.layers.update(|ls| {
                ls[2].y = 10;
                ls[2].angle = -90;
            });
            let gap = ed.smart_spacing(0).unwrap().value;
            let before = ed.snapshot();
            ed.resize_smart(&[2, 1], [10.5, 0.], [0., 0.5]).unwrap();
            assert_eq!(ed.get(1).exact(2), 70.5);
            assert_eq!(layout::world_edges(&ed.get(2)), [140.5, -10.5, 180.5, 60.]);
            assert_eq!(ed.smart_spacing(0).unwrap().value, gap);
            ed.history(false);
            assert!(ed.snapshot() == before);
        })
    }

    #[test]
    fn smart_resize_obeys_limits_and_preserves_nested_positions() {
        scene(|ed| {
            ed.layers.update(|ls| {
                ls[2].y = 10;
                ls[1].style.maximum[0] = 66;
            });
            let before = ed.snapshot();
            ed.resize_smart(&[1, 2], [11., 0.], [0., 0.]).unwrap();
            assert_eq!((ed.get(1).w, ed.get(2).w, ed.get(2).x), (66, 71, 126));
            assert_eq!(ed.get(3).x, 25);
            assert_eq!(ed.smart_spacing(0).unwrap().value, 40.);
            ed.history(false);
            assert!(ed.snapshot() == before);
            ed.resize_smart(&[2], [7., 0.], [0.5, 0.5]).unwrap();
            assert_eq!(
                (ed.get(1).exact(0), ed.get(2).exact(0), ed.get(3).exact(0)),
                (16.5, 116.5, 21.5)
            );
            assert_eq!(ed.smart_spacing(0).unwrap().value, 40.);
        })
    }

    #[test]
    fn smart_resize_grid_moves_tracks_without_stretching_neighbors() {
        scene(|ed| {
            ed.layers.update(|ls| {
                for (id, l) in ls.iter_mut().enumerate() {
                    l.parent = None;
                    l.kind = 2;
                    (l.x, l.y, l.w, l.h) = ((id as i32 % 2) * 80, (id as i32 / 2) * 50, 60, 40);
                }
            });
            ed.select(vec![0, 1, 2, 3]);
            let before = ed.snapshot();
            assert!(ed.resize_smart(&[0, 1], [20., 10.], [0., 0.]).is_err());
            assert!(ed.snapshot() == before);
            ed.resize_smart(&[0], [20., 10.], [0., 0.]).unwrap();
            assert_eq!(
                (ed.get(1).x, ed.get(2).y, ed.get(3).x, ed.get(3).y),
                (100, 60, 100, 60)
            );
            assert_eq!((ed.get(3).w, ed.get(3).h), (60, 40));
            assert_eq!(ed.smart_spacing(0).unwrap().value, 20.);
            assert_eq!(ed.smart_spacing(1).unwrap().value, 10.);
            ed.history(false);
            assert!(ed.snapshot() == before);
            // A centered resize of the last cell shifts both track starts.
            ed.resize_smart(&[3], [16., 12.], [0.5, 0.5]).unwrap();
            assert_eq!((ed.get(0).x, ed.get(0).y), (-8, -6));
            assert_eq!(ed.smart_spacing(0).unwrap().value, 20.);
            assert_eq!(ed.smart_spacing(1).unwrap().value, 10.);
            ed.resize_smart(&[3], [4., 4.], [0., 0.]).unwrap();
            assert_eq!((ed.get(0).x, ed.get(0).y), (-8, -6));
        })
    }

    #[test]
    fn zero_gap_keeps_rotated_smart_handles() {
        scene(|ed| {
            ed.options.pixel_snap.set(false);
            ed.layers.update(|ls| {
                for l in &mut ls[1..=2] {
                    (l.w, l.h, l.y, l.angle) = (10, 10, 10, 45);
                }
            });
            let before = ed.snapshot();
            ed.set_smart_spacing(0, 0., false).unwrap();
            assert_eq!(ed.smart_spacing(0).map(|p| p.value), Some(0.));
            ed.set_smart_spacing(0, 5., false).unwrap();
            assert_eq!(ed.smart_spacing(0).unwrap().value, 5.);
            ed.history(false);
            assert_eq!(ed.smart_spacing(0).unwrap().value, 0.);
            ed.history(false);
            assert!(ed.snapshot() == before);
        })
    }

    #[test]
    fn tidy_preserves_grid_with_unequal_cell_widths() {
        scene(|ed| {
            ed.layers.update(|ls| {
                for (i, l) in ls.iter_mut().enumerate() {
                    l.parent = None;
                    (l.x, l.y, l.w, l.h) = ((i as i32 % 2) * 30, (i as i32 / 2) * 20, 10, 10);
                }
                ls[0].w = 20;
            });
            ed.select(vec![0, 1, 2, 3]);
            let before = ed.snapshot();
            assert_eq!(ed.smart_spacing(0).unwrap().value, 10.);
            ed.tidy();
            assert_eq!((ed.get(1).x, ed.get(3).x), (30, 30));
            ed.tidy();
            assert!(ed.snapshot() == before);
        })
    }

    #[test]
    fn alignment_uses_rotated_edges() {
        scene(|ed| {
            ed.layers.update(|ls| ls[2].angle = 90);
            ed.align(0);
            assert_eq!(ed.get(2).x, 10);
            assert_eq!(layout::world_edges(&ed.get(2))[0], 20.);
        })
    }

    #[test]
    fn distribution_keeps_outer_edges_and_nested_selections_count_once() {
        scene(|ed| {
            ed.select(vec![1, 2, 3]);
            assert!(!ed.spacing_enabled(3));
            ed.layers.update(|ls| {
                ls[2].w = 130;
                ls[3].parent = Some(0);
                ls[3].x = 160;
            });
            assert!(ed.spacing_enabled(3));
            ed.distribute(true);
            assert_eq!((ed.get(1).x, ed.get(2).x, ed.get(3).x), (20, 120, 95));
        })
    }
}
