use super::*;
use std::collections::{HashMap, HashSet};

// Keep the source origin at copy time. A move or a cut must not change the
// relative coordinates used by a later paste into another frame.
pub(crate) type Origins = HashMap<usize, (usize, [f64; 2])>;

pub(super) fn origins(ed: Editor, items: &[(usize, Layer)]) -> Origins {
    let copied: HashSet<_> = items.iter().map(|v| v.0).collect();
    ed.layers.with(|ls| {
        items
            .iter()
            .filter_map(|(id, l)| {
                let p = l.parent.filter(|p| !copied.contains(p))?;
                Some((*id, (p, [ls[p].exact(0), ls[p].exact(1)])))
            })
            .collect()
    })
}

struct Group {
    items: Vec<usize>,
    min: [f64; 2],
    max: [f64; 2],
    origin: Option<[f64; 2]>,
}

impl Group {
    fn offset(&self, frame: &Layer, over: bool) -> [f64; 2] {
        let size = [frame.exact(2), frame.exact(3)];
        let extent = [self.max[0] - self.min[0], self.max[1] - self.min[1]];
        let local = if over {
            [0.; 2]
        } else if let Some(origin) = self.origin
            && (0..2).all(|a| {
                let start = self.min[a] - origin[a];
                start >= 0. && start + extent[a] <= size[a] + 0.0005
            })
        {
            [self.min[0] - origin[0], self.min[1] - origin[1]]
        } else {
            [(size[0] - extent[0]) / 2., (size[1] - extent[1]) / 2.]
        };
        [
            frame.exact(0) + local[0] - self.min[0],
            frame.exact(1) + local[1] - self.min[1],
        ]
    }
}

pub(super) fn translate(l: &mut Layer, delta: [f64; 2]) {
    l.translate_precise(delta[0], delta[1]);
    for key in &mut l.style.keys {
        key.x = key.x.saturating_add(delta[0].round() as i32);
        key.y = key.y.saturating_add(delta[1].round() as i32);
    }
}

fn groups(items: &[(usize, Layer)], origins: &Origins) -> Vec<Group> {
    // copy_branch visits parents before descendants.
    let mut owner = HashMap::new();
    let mut sources = HashMap::new();
    let mut groups = Vec::<Group>::new();
    for (k, (id, l)) in items.iter().enumerate() {
        let g = if let Some(&index) = l.parent.and_then(|p| owner.get(&p)) {
            index
        } else {
            let source = origins.get(id);
            let index = *sources.entry(source.map(|v| v.0)).or_insert_with(|| {
                groups.push(Group {
                    items: vec![],
                    min: [f64::INFINITY; 2],
                    max: [f64::NEG_INFINITY; 2],
                    origin: source.map(|v| v.1),
                });
                groups.len() - 1
            });
            let group = &mut groups[index];
            for a in 0..2 {
                group.min[a] = group.min[a].min(l.exact(a));
                group.max[a] = group.max[a].max(l.exact(a) + l.exact(a + 2));
            }
            index
        };
        owner.insert(*id, g);
        groups[g].items.push(k);
    }
    groups
}

// Allocate temporary keys outside the document's index range. Each destination
// has a separate reference map, but the whole paste is validated and undone once.
fn prepare(
    items: &[(usize, Layer)],
    origins: &Origins,
    targets: &[(usize, Layer)],
    over: bool,
    capacity: usize,
) -> Result<Vec<(usize, Layer)>, &'static str> {
    let mut groups = groups(items, origins);
    // Pasting over a selection aligns the entire copied bounding box once.
    if over && groups.len() > 1 {
        let mut combined = groups.remove(0);
        for g in groups {
            for a in 0..2 {
                combined.min[a] = combined.min[a].min(g.min[a]);
                combined.max[a] = combined.max[a].max(g.max[a]);
            }
            combined.items.extend(g.items);
        }
        combined.items.sort_unstable();
        groups = vec![combined];
    }
    if groups.is_empty() || targets.is_empty() {
        return Ok(vec![]);
    }
    let mut output = vec![];
    for (index, (target, frame)) in targets.iter().enumerate() {
        let first = index % groups.len();
        let end = if index + 1 == targets.len() && targets.len() < groups.len() {
            groups.len()
        } else {
            first + 1
        };
        let batch = &groups[first..end];
        let count = batch.iter().map(|g| g.items.len()).sum::<usize>();
        if count > capacity - output.len() {
            return Err("Too many layers");
        }
        let ids: HashMap<_, _> = batch
            .iter()
            .flat_map(|g| &g.items)
            .enumerate()
            .map(|(n, &k)| (items[k].0, document::MAX_LAYERS + output.len() + n))
            .collect();
        for group in batch {
            let delta = group.offset(frame, over);
            for &k in &group.items {
                let (id, original) = &items[k];
                let mut l = original.clone();
                if let Some(p) = l.parent.and_then(|p| ids.get(&p)) {
                    l.parent = Some(*p);
                } else {
                    l.parent = if over { frame.parent } else { Some(*target) };
                    l.style.absolute = over && frame.parent.is_some();
                }
                let data = &mut *l;
                for field in [&mut data.source, &mut data.master_part, &mut data.target] {
                    if let Some(next) = field.and_then(|j| ids.get(&j)) {
                        *field = Some(*next)
                    }
                }
                l.page = frame.page;
                translate(&mut l, delta);
                output.push((ids[id], l));
            }
        }
    }
    Ok(output)
}

impl Editor {
    pub(crate) fn paste_over(self) {
        if let Some(i) = self.selected.get() {
            self.paste_targets(&[i], true)
        }
    }
    pub(super) fn paste_targets(self, targets: &[usize], over: bool) {
        if let Err(reason) = self.try_paste_targets(targets, over) {
            self.notify(reason)
        }
    }
    fn try_paste_targets(self, targets: &[usize], over: bool) -> Result<(), &'static str> {
        if targets.iter().any(|&i| {
            self.ancestors_match(i, |_, p| p.locked || p.instance)
                || (!over && (self.get(i).locked || self.get(i).instance))
        }) {
            return Err("Selection is locked");
        }
        let targets: Vec<_> = targets.iter().map(|&i| (i, self.get(i))).collect();
        let incoming = self.clipboard.with(|items| {
            self.clipboard_origins.with(|origins| {
                prepare(
                    items,
                    origins,
                    &targets,
                    over,
                    document::MAX_LAYERS - self.order.with(Vec::len),
                )
            })
        });
        let items = incoming?;
        if items.is_empty() {
            return Err("Copy layers first");
        }
        self.commit_copies(items, (0, 0), None, false, None, None)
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
            let mut frame = Layer::new("Frame", 0);
            frame.kind = 1;
            frame.x = 100;
            frame.y = 50;
            frame.w = 320;
            frame.h = 200;
            let mut item = Layer::new("Item", 0);
            item.kind = 2;
            item.parent = Some(0);
            item.x = 140;
            item.y = 80;
            item.w = 80;
            item.h = 40;
            item.set_fraction(0, 140.25);
            let mut wide = frame.clone();
            wide.x = 600;
            let mut small = frame.clone();
            small.x = 1000;
            small.w = 100;
            small.h = 60;
            ed.layers.set(vec![frame, item, wide, small]);
            ed.order.set(vec![0, 1, 2, 3]);
            ed.select(vec![1]);
            ed.copy_selection();
            test(ed);
        });
        owner.dispose();
    }
    #[test]
    fn repeat_duplicate_keeps_fractional_drag_rotation_and_undo() {
        scene(|ed| {
            ed.duplicate(Some([17.375, -2.125]));
            assert_eq!(ed.get(4).exact(0), 157.625);
            ed.edit(4, |l| l.angle = 30);
            ed.paste(true);
            assert_eq!([ed.get(5).exact(0), ed.get(5).exact(1)], [175., 75.75]);
            assert_eq!(ed.get(5).angle, 60);
            ed.paste(true);
            assert_eq!(ed.get(6).angle, 90);
            assert_eq!(ed.get(6).exact(0), 192.375);
            ed.history(false);
            assert_eq!(ed.ids(), [5]);
            ed.history(true);
            assert_eq!(ed.get(6).exact(0), 192.375);
            ed.select(vec![1]);
            ed.select(vec![6]);
            ed.paste(true);
            assert_eq!(ed.get(7).exact(0), 192.375);
            assert_eq!(ed.get(7).angle, 90);
        })
    }
    #[test]
    fn duplicate_top_frame_translates_whole_tree_to_right() {
        scene(|ed| {
            ed.select(vec![0]);
            ed.paste(true);
            let id = ed.ids()[0];
            let child = ed.children_of(id)[0];
            assert_eq!(ed.get(id).x, 436);
            assert_eq!(ed.get(id).y, 50);
            assert_eq!(ed.get(child).exact(0), 476.25);
        })
    }
    #[test]
    fn paste_here_skips_auto_layout_and_keeps_outer_frame() {
        scene(|ed| {
            ed.layers.update(|ls| {
                ls[0].style.container = true;
                ls[0].flow = 2;
                ls[0].parent = Some(2);
                ls[2].x = 50;
                ls[2].w = 480;
            });
            ed.relayout(None);
            let before = ed.get(1);
            ed.commit_copies(
                ed.clipboard.get(),
                (0, 0),
                Some((165, 105)),
                false,
                None,
                None,
            )
            .unwrap();
            let pasted = ed.get(ed.ids()[0]);
            assert_eq!(pasted.parent, Some(2));
            assert_eq!([pasted.exact(0), pasted.exact(1)], [165., 105.]);
            assert_eq!(ed.children_of(0), [1]);
            assert_eq!(before.x, ed.get(1).x);
        })
    }
    #[test]
    fn multi_paste_resolves_fill_against_each_destination() {
        use layout::Size::{Fill, Fixed};
        scene(|ed| {
            ed.layers.update(|ls| {
                for i in [0, 2] {
                    ls[i].style.container = true;
                    ls[i].flow = 2;
                }
                ls[1].style.sizing = [Fill, Fixed];
            });
            ed.relayout(None);
            let width = ed.get(1).exact(2);
            ed.copy_selection();
            ed.select(vec![2, 3]);
            ed.paste(false);
            assert_eq!(ed.get(4).style.sizing, [Fill, Fixed]);
            assert_eq!(ed.get(5).style.sizing, [Fixed, Fixed]);
            assert_eq!(ed.get(5).exact(2), width);
            ed.history(false);
            ed.select(vec![1]);
            ed.paste_over();
            let overlay = ed.get(ed.ids()[0]);
            assert!(overlay.style.absolute);
            assert_eq!(overlay.style.sizing, [Fixed, Fixed]);
            assert_eq!(overlay.exact(2), width);
            assert_eq!(ed.get(1).exact(2), width);
        })
    }
    #[test]
    fn paste_uses_copied_origin_centers_overflow_and_undoes_once() {
        scene(|ed| {
            ed.layers.update(|ls| ls[0].x += 100);
            ed.select(vec![2, 3]);
            ed.paste(false);
            assert_eq!(ed.ids(), [4, 5]);
            assert_eq!(ed.get(4).parent, Some(2));
            assert_eq!(ed.get(4).exact(0), 640.25);
            assert_eq!(ed.get(4).y, 80);
            assert_eq!(ed.get(5).parent, Some(3));
            assert_eq!(ed.get(5).exact(0), 1010.);
            assert_eq!(ed.get(5).y, 60);
            ed.history(false);
            assert_eq!(ed.ids(), [2, 3]);
            assert_eq!(ed.order.get(), [0, 1, 2, 3]);
            ed.history(true);
            assert_eq!(ed.ids(), [4, 5]);
        })
    }
    #[test]
    fn pasted_subtrees_get_independent_references_and_capacity_is_checked() {
        scene(|ed| {
            ed.select(vec![0]);
            ed.copy_selection();
            let input = ed.clipboard.get();
            let targets = [(2, ed.get(2)), (3, ed.get(3))];
            assert_eq!(
                prepare(&input, &Origins::new(), &targets, false, 3).unwrap_err(),
                "Too many layers"
            );
            ed.select(vec![2, 3]);
            ed.paste(false);
            assert_eq!(ed.ids(), [4, 6]);
            assert_eq!(ed.get(5).parent, Some(4));
            assert_eq!(ed.get(7).parent, Some(6));
            assert_ne!(ed.get(4).archive_id, ed.get(6).archive_id);
            assert!(document::validate(&ed.snapshot()).is_ok());
        })
    }
    #[test]
    fn replace_retains_constraints_and_auto_layout_slot() {
        scene(|ed| {
            let mut second = ed.get(1);
            second.parent = Some(2);
            second.style.rank = 1;
            let mut first = second.clone();
            first.style.rank = 0;
            first.style.constraints = [1, 2];
            ed.layers.update(|ls| {
                ls[2].style.container = true;
                ls[2].flow = 2;
                ls.extend([first, second]);
            });
            ed.order.update(|o| o.extend([4, 5]));
            ed.relayout(None);
            ed.select(vec![4]);
            ed.paste_at(true);
            assert_eq!(ed.children_of(2), [6, 5]);
            assert_eq!(ed.get(6).style.constraints, [1, 2]);
            ed.history(false);
            assert_eq!(ed.children_of(2), [4, 5]);
        })
    }
    #[test]
    fn locked_destination_refuses_entire_batch() {
        scene(|ed| {
            ed.layers.update(|ls| ls[3].locked = true);
            ed.select(vec![2, 3]);
            let before = ed.snapshot();
            assert_eq!(
                ed.try_paste_targets(&[2, 3], false),
                Err("Selection is locked")
            );
            assert!(ed.snapshot() == before);
            assert!(ed.past.with(Vec::is_empty));
        })
    }

    #[test]
    fn multi_paste_cycles_sources_and_groups_extras_at_last_destination() {
        scene(|ed| {
            let mut b = ed.get(1);
            b.parent = Some(2);
            b.x = 650;
            b.name = "Other".into();
            let items = vec![(1, ed.get(1)), (4, b)];
            let origins = origins(ed, &items);
            let targets = [(0, ed.get(0)), (2, ed.get(2)), (3, ed.get(3))];
            let result = prepare(&items, &origins, &targets, false, 3).unwrap();
            assert_eq!(
                result
                    .iter()
                    .map(|(_, l)| l.name.as_str())
                    .collect::<Vec<_>>(),
                ["Item", "Other", "Item"]
            );
            let result = prepare(&items, &origins, &targets[..1], false, 2).unwrap();
            assert_eq!(result.len(), 2);
            assert!(result.iter().all(|(_, l)| l.parent == Some(0)));
            let result = prepare(&items, &origins, &targets[..1], true, 2).unwrap();
            assert_eq!(result[0].1.exact(0), 100.);
            assert_eq!(result[1].1.exact(0), 610.);
        });
    }
}
