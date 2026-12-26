use super::*;
impl Editor {
    pub fn copy_selection(self) {
        let ids = self.ids();
        if !ids.is_empty() {
            let marks = self.ui.smart_marks.get();
            let items = if marks.is_empty() {
                self.copy_branch()
            } else {
                self.branch_of(marks)
                    .into_iter()
                    .map(|id| (id, self.get(id)))
                    .collect()
            };
            self.clipboard_origins.set(placement::origins(self, &items));
            self.clipboard.set(items)
        }
    }
    pub fn paste(self, duplicate: bool) {
        if duplicate {
            self.duplicate(None)
        } else {
            let targets = self.ids();
            if !targets.is_empty()
                && targets.iter().all(|&i| self.get(i).kind == 1)
                && self
                    .clipboard
                    .with(|items| !items.iter().any(|(id, _)| self.contains(*id)))
            {
                self.paste_targets(&targets, false);
            } else {
                self.insert_copies(false, (16, 16), None, false, None)
            }
        }
    }
    // Apply the entire transform before validation, including fractional drag
    // offsets. Only the selected root rotates, never its descendants twice.
    pub fn duplicate(self, drag: Option<[f64; 2]>) {
        if drag.is_none() && self.edit_marked(true) {
            return;
        }
        let ids = self.ids();
        let Some(&first) = ids.first() else { return };
        let (origin, angle, default_shift) = self.layers.with(|ls| {
            let l = &ls[first];
            let origin = std::array::from_fn(|a| {
                ids.iter()
                    .map(|&id| ls[id].exact(a))
                    .fold(f64::INFINITY, f64::min)
            });
            let shift = if ids
                .iter()
                .all(|&id| ls[id].kind == 1 && !ls[id].is_group && ls[id].parent.is_none())
            {
                let right = ids
                    .iter()
                    .map(|&id| ls[id].exact(0) + ls[id].exact(2))
                    .fold(f64::NEG_INFINITY, f64::max);
                [right - origin[0] + 16., 0.]
            } else {
                [0.; 2]
            };
            (origin, l.angle, shift)
        });
        let (shift, rotation) = if let Some(delta) = drag {
            (delta, 0)
        } else if let Some((_, previous, prior_angle)) =
            self.ui.repeat.get().filter(|(old, _, _)| old == &ids)
        {
            (
                [origin[0] - previous[0], origin[1] - previous[1]],
                if ids.len() == 1 {
                    placement::rotation_step(prior_angle, angle)
                } else {
                    0
                },
            )
        } else {
            (default_shift, 0)
        };
        let mut layers = self.copy_branch();
        if layers.is_empty() {
            return;
        }
        for (id, l) in &mut layers {
            placement::translate(l, shift);
            if *id == first && rotation != 0 {
                l.angle = (l.angle % 360 + rotation) % 360;
                placement::rotate_keys(l, rotation, f64::from(rotation).to_radians().sin_cos());
            }
        }
        match self.commit_copies(layers, (0, 0), None, false, None, None) {
            Ok(()) => self.ui.repeat.set(Some((self.ids(), origin, angle))),
            Err(reason) => self.notify(reason),
        }
    }
    pub fn duplicate_at(self, offset: (i32, i32)) {
        self.insert_copies(true, offset, None, false, None)
    }
    pub fn paste_at(self, replace: bool) {
        let pos = if replace {
            let ids = self.ids();
            let Some(b) = self.bounds(&ids) else { return };
            if ids
                .iter()
                .any(|&i| self.get(i).locked || self.get(i).parent != self.get(ids[0]).parent)
            {
                return;
            }
            (b.x, b.y)
        } else {
            let (x, y) = self.cursor.get();
            self.world(x, y)
        };
        self.insert_copies(false, (0, 0), Some(pos), replace, None)
    }
    pub(crate) fn paste_into_slot(self, slot: usize) {
        let target = self.get(slot);
        if target.kind != 1
            || target.locked
            || self.ancestors_match(slot, |_, l| l.locked)
            || !target
                .master_part
                .is_some_and(|id| self.get(id).style.exposure.as_ref().is_some_and(|e| e.slot))
        {
            return;
        }
        if self.clipboard.with(Vec::is_empty) {
            self.notify("Copy layers first");
            return;
        }
        let incoming = self.clipboard.with(|items| {
            let ids: std::collections::HashSet<_> = items.iter().map(|(id, _)| *id).collect();
            items
                .iter()
                .filter(|(_, l)| l.parent.is_none_or(|p| !ids.contains(&p)))
                .count()
        });
        if !self.slot_room(slot, incoming) {
            self.notify("Slot limit reached");
            return;
        }
        self.insert_copies(false, (0, 0), Some((target.x, target.y)), false, Some(slot));
    }
    fn insert_copies(
        self,
        duplicate: bool,
        offset: (i32, i32),
        pos: Option<(i32, i32)>,
        replace: bool,
        slot: Option<usize>,
    ) {
        let layers = if duplicate {
            self.copy_branch()
        } else {
            self.clipboard.get()
        };
        if layers.is_empty() {
            return;
        }
        if let Err(reason) = self.commit_copies(layers, offset, pos, replace, slot, None) {
            self.notify(reason)
        }
    }
    pub(crate) fn commit_copies(
        self,
        layers: Vec<(usize, Layer)>,
        offset: (i32, i32),
        pos: Option<(i32, i32)>,
        replace: bool,
        slot: Option<usize>,
        variables: Option<Vec<document::Variable>>,
    ) -> Result<(), &'static str> {
        self.commit_batch(layers, (offset, pos), replace, slot, variables, None)
    }
    pub(super) fn commit_batch(
        self,
        layers: Vec<(usize, Layer)>,
        placement: ((i32, i32), Option<(i32, i32)>),
        replace: bool,
        slot: Option<usize>,
        variables: Option<Vec<document::Variable>>,
        reflow: Option<std::collections::HashMap<usize, [f64; 2]>>,
    ) -> Result<(), &'static str> {
        let (offset, pos) = placement;
        let before = self.snapshot();
        let removed = if replace {
            self.editable_branch()
        } else {
            vec![]
        };
        if replace
            && (removed.is_empty()
                || self.ids().iter().any(|&i| {
                    self.get(i).locked || self.ancestors_match(i, |_, p| p.locked || p.instance)
                }))
        {
            return Err("Selection is locked");
        }
        let gone: std::collections::HashSet<_> = removed.iter().copied().collect();
        let remaining: Vec<_> = before
            .order
            .iter()
            .copied()
            .filter(|i| !gone.contains(i))
            .collect();
        let start = before.layers.len();
        let ids =
            document::insertion_slots(start, &remaining, layers.len()).ok_or("Too many layers")?;
        let offsets: std::collections::HashMap<_, _> =
            ids.iter().enumerate().map(|(k, &id)| (id, k)).collect();

        let replacement = if replace {
            self.selected.get().map(|i| self.get(i))
        } else {
            None
        };
        let replace_at = replacement
            .as_ref()
            .and_then(|l| l.parent)
            .and_then(|p| self.children_of(p).iter().position(|i| gone.contains(i)));
        let mut roots_to_reveal = vec![];
        let external: std::collections::HashSet<_> = remaining
            .iter()
            .map(|&j| before.layers[j].archive_id)
            .collect();
        let page = self.page.get();
        let mut names = super::names::Names::collect(
            remaining
                .iter()
                .map(|&i| &before.layers[i])
                .filter(|l| l.page == page)
                .map(|l| l.name.as_str()),
        );
        self.layer_transaction(before, || {
            let parent = if replace {
                self.ids()
                    .into_iter()
                    .find(|&i| !self.ancestors_match(i, |p, _| self.contains(p)))
                    .and_then(|i| self.get(i).parent)
            } else {
                None
            };
            let place = if replace {
                let branch = self.branch();
                let pos = self
                    .order
                    .with(|o| o.iter().position(|i| branch.contains(i)));
                self.delete_branch(removed);
                pos
            } else {
                None
            };

            let mapping: std::collections::HashMap<_, _> = layers
                .iter()
                .enumerate()
                .map(|(k, (old, _))| (*old, ids[k]))
                .collect();
            let here = pos
                .filter(|_| !replace && slot.is_none())
                .and_then(|(x, y)| self.frame_at(x, y))
                .and_then(|frame| {
                    // Paste here overlays a flow instead of inserting a new track.
                    // Preserve the enclosing freeform coordinate space if nested.
                    self.layers.with(|ls| {
                        let mut id = frame;
                        while ls[id].style.container || ls[id].is_group {
                            id = ls[id].parent?;
                        }
                        Some(id)
                    })
                });
            let shift = if let Some((x, y)) = pos {
                let mut origin = [x as f64, y as f64];
                if let Some(target) = replacement.as_ref()
                    && self.ids().len() == 1
                {
                    origin = [target.exact(0), target.exact(1)];
                }
                for (axis, at) in origin.iter_mut().enumerate() {
                    *at -= layers
                        .iter()
                        .filter(|(_, l)| l.parent.is_none_or(|p| !mapping.contains_key(&p)))
                        .map(|(_, l)| l.exact(axis))
                        .reduce(f64::min)
                        .unwrap_or_default();
                }
                origin
            } else if layers[0].1.page != self.page.get() {
                let (x, y) = self.camera.get();
                [
                    x as f64 - layers[0].1.exact(0),
                    y as f64 - layers[0].1.exact(1),
                ]
            } else {
                [offset.0 as f64, offset.1 as f64]
            };
            // Only keep links belonging to a complete copied instance with a live external master.
            let mut linked_copies = std::collections::HashSet::new();
            if slot.is_some() {
                for (old, l) in &layers {
                    if l.instance
                        && l.master_part.is_none()
                        && l.source.is_some_and(|s| {
                            !mapping.contains_key(&s)
                                && self.order.with(|o| o.contains(&s))
                                && self.get(s).component
                        })
                    {
                        linked_copies.insert(*old);
                    }
                }
            }
            let mut layers: Vec<_> = layers.into_iter().map(|(_, l)| l).collect();
            let live_root = |mut k: usize| {
                loop {
                    if linked_copies.contains(&k) {
                        return true;
                    }
                    let Some(p) = mapping.get(&k).and_then(|idx| layers[offsets[idx]].parent)
                    else {
                        return false;
                    };
                    k = p;
                }
            };
            let mut live = vec![false; layers.len()];
            if !linked_copies.is_empty() {
                for (&k, &idx) in &mapping {
                    live[offsets[&idx]] = live_root(k);
                }
            }
            let mut identities = std::collections::HashMap::new();
            for l in &mut layers {
                let new = project::archive::fresh();
                if l.archive_id != 0 {
                    identities.insert(l.archive_id, new);
                }
                l.archive_id = new;
            }
            for (index, l) in layers.iter_mut().enumerate() {
                l.style.preferred_swaps.retain_mut(|id| {
                    if let Some(&new) = identities.get(id) {
                        *id = new;
                        true
                    } else {
                        external.contains(id)
                    }
                });
                // Preserve child paths so corresponding layers still match across copies.
                let copied_parent = l.parent.is_some_and(|p| mapping.contains_key(&p));
                l.parent = l.parent.and_then(|p| {
                    mapping.get(&p).copied().or_else(|| {
                        (pos.is_none()
                            && l.page == self.page.get()
                            && self.order.with(|o| o.contains(&p))
                            && self.get(p).page == self.page.get()
                            && !self.get(p).locked
                            && !self.get(p).instance
                            && matches!(self.get(p).kind, 1 | 5)
                            && !self.ancestors_match(p, |_, a| a.locked || a.instance))
                        .then_some(p)
                    })
                });
                placement::translate(l, shift);
                l.page = self.page.get();
                if slot.is_some() && !live[index] {
                    l.component = false;
                    l.instance = false;
                    l.master_part = None;
                    l.source = None;
                    l.library_link = None;
                    l.overrides.clear();
                    l.style.exposure = None;
                } else if slot.is_none() && !copied_parent {
                    l.name = names.next(&l.name);
                }
                l.locked = false;
                let linked = |j| {
                    mapping
                        .get(&j)
                        .copied()
                        .or_else(|| self.order.with(|o| o.contains(&j)).then_some(j))
                };
                l.master_part = l.master_part.and_then(linked);
                l.source = l.source.and_then(linked);
                if l.instance && l.source.is_none() && l.master_part.is_none() {
                    l.instance = false;
                    l.overrides.clear();
                }
                l.target = l.target.and_then(|j| {
                    mapping.get(&j).copied().or_else(|| {
                        (self.order.with(|o| o.contains(&j)) && self.get(j).page == l.page)
                            .then_some(j)
                    })
                });
            }

            let roots = ids
                .iter()
                .copied()
                .filter(|&i| {
                    layers[offsets[&i]]
                        .parent
                        .is_none_or(|p| !offsets.contains_key(&p))
                })
                .collect::<Vec<_>>();
            self.layers.with(|ls| {
                for &i in &roots {
                    let root = &mut layers[offsets[&i]];
                    if let Some(target) = replacement.as_ref() {
                        root.parent = parent;
                        root.style.constraints = target.style.constraints;
                        root.style.absolute = target.style.absolute;
                        root.style.span = target.style.span;
                    } else if pos.is_some() {
                        root.parent = slot.or(here);
                        root.style.absolute = false;
                    }
                    let in_flow = root.parent.is_some_and(|p| ls[p].style.container);
                    layout::normalize_child_sizing(root, in_flow);
                }
            });
            // The freeform tree displays frontmost siblings first. Put a copied
            // child immediately after its source in that list, with its subtree.
            let place = place.or_else(|| {
                if pos.is_some() || roots.len() != 1 {
                    return None;
                }
                let root = roots[0];
                let p = layers[offsets[&root]].parent?;
                if self.get(p).style.container {
                    return None;
                }
                let source = mapping
                    .iter()
                    .find_map(|(&j, &copy)| (copy == root).then_some(j))?;
                if source >= start || self.get(source).parent != Some(p) {
                    return None;
                }
                self.order.with(|o| o.iter().position(|&j| j == source))
            });
            // Group by destination once. Slot IDs can be reused below the old
            // array length, so always resolve a pasted ID through offsets.
            let mut incoming = std::collections::HashMap::<usize, Vec<usize>>::new();
            for &j in &roots {
                if let Some(p) = layers[offsets[&j]].parent
                    && self.layers.with(|ls| ls[p].style.container)
                {
                    incoming.entry(p).or_default().push(j);
                }
            }
            let mut ranks = Vec::new();
            if !incoming.is_empty() {
                let mut existing = std::collections::HashMap::<usize, Vec<usize>>::new();
                self.layers.with(|ls| {
                    for j in self.page_ids().into_iter().rev() {
                        if let Some(p) = ls[j].parent
                            && incoming.contains_key(&p)
                            && !gone.contains(&j)
                        {
                            existing.entry(p).or_default().push(j);
                        }
                    }
                    for (p, added) in incoming {
                        let mut siblings = existing.remove(&p).unwrap_or_default();
                        siblings.sort_by_key(|&j| ls[j].style.rank);
                        if let Some(at) = replace_at {
                            let at = at.min(siblings.len());
                            siblings.splice(at..at, added);
                            ranks.push(siblings);
                            continue;
                        }
                        let mut ordered = Vec::with_capacity(siblings.len() + added.len());
                        let mut pending: std::collections::HashSet<_> =
                            added.iter().copied().collect();
                        for sibling in siblings {
                            ordered.push(sibling);
                            if let Some(&copy) = mapping.get(&sibling)
                                && pending.remove(&copy)
                            {
                                ordered.push(copy)
                            }
                        }
                        ordered.extend(added.into_iter().filter(|j| pending.contains(j)));
                        ranks.push(ordered);
                    }
                });
            }
            self.layers.update(|ls| {
                for (&id, layer) in ids.iter().zip(layers) {
                    if id < start {
                        ls[id] = layer;
                    } else {
                        ls.push(layer);
                    }
                }
                for siblings in ranks {
                    for (rank, j) in siblings.into_iter().enumerate() {
                        ls[j].style.rank = rank
                    }
                }
            });
            self.order.update(|o| {
                let at = place.unwrap_or(o.len());
                o.splice(at.min(o.len())..at.min(o.len()), ids);
            });
            if let Some(v) = variables {
                self.layers.update(|ls| {
                    self.backgrounds
                        .with(|pages| variables::scoped_values(ls, &v, pages))
                });
                self.vars.set(v);
            }
            if let Some(shifts) = reflow {
                self.apply_smart_shifts(shifts);
                let mut selection = self.ids();
                selection.extend_from_slice(&roots);
                self.select(selection);
                self.ui.smart_marks.set(roots.clone());
            } else if slot.is_none() {
                self.select(roots.clone());
            }
            roots_to_reveal = roots;
        })?;
        for j in roots_to_reveal {
            self.reveal_layer(j)
        }
        Ok(())
    }
}

#[test]
fn invalid_replacement_leaves_clipboard_selection_and_redo_intact() {
    let runtime = ui::element::Runtime::default();
    let _guard = runtime.enter();
    let (owner, ()) = ui::element::create_root(|| {
        let ed = Editor::new(None);
        let mut l = Layer::new("Original", 0);
        l.kind = 2;
        ed.layers.set(vec![l.clone()]);
        ed.order.set(vec![0]);
        ed.select(vec![0]);
        ed.copy_selection();
        ed.future.set(vec![Document::blank()]);
        let before = ed.snapshot();
        l.opacity = 101;
        assert!(
            ed.commit_copies(vec![(0, l)], (0, 0), Some((0, 0)), true, None, None)
                .is_err()
        );
        assert!(ed.snapshot() == before);
        assert_eq!(ed.future.with(Vec::len), 1);
        assert!(ed.past.with(Vec::is_empty));
        assert_eq!(ed.clipboard.with(Vec::len), 1);
    });
    owner.dispose();
}

#[test]
fn full_document_refuses_paste_then_reuses_a_vacancy() {
    let runtime = ui::element::Runtime::default();
    let _guard = runtime.enter();
    let (owner, ()) = ui::element::create_root(|| {
        let ed = Editor::new(None);
        let mut l = Layer::new("Original", 0);
        l.kind = 2;
        ed.layers.set(vec![l; document::MAX_LAYERS]);
        ed.order.set((0..document::MAX_LAYERS).collect());
        ed.select(vec![0]);
        ed.copy_selection();
        ed.future.set(vec![Document::blank()]);
        assert_eq!(
            ed.try_wrap_layers(false, false, None, true),
            Err("Too many layers")
        );
        assert_eq!(ed.ids(), vec![0]);
        assert_eq!(ed.layers.with(Vec::len), document::MAX_LAYERS);
        assert_eq!(ed.future.with(Vec::len), 1);
        assert_eq!(
            ed.commit_copies(ed.clipboard.get(), (16, 16), None, false, None, None),
            Err("Too many layers")
        );
        assert_eq!(ed.ids(), vec![0]);
        assert_eq!(ed.order.with(Vec::len), document::MAX_LAYERS);
        assert_eq!(ed.future.with(Vec::len), 1);
        ed.order.set(vec![0]);
        ed.try_wrap_layers(false, false, None, true).unwrap();
        assert_eq!(ed.get(0).parent, Some(1));
        assert_eq!(ed.layers.with(Vec::len), document::MAX_LAYERS);
        ed.history(false);
        ed.paste(false);
        assert_eq!(ed.ids(), vec![1]);
        ed.history(false);
        ed.layers.update(|ls| {
            ls[0].kind = 1;
            ls[0].style.container = true;
            ls[0].flow = 2;
        });
        // Reuse a tombstone for a child in an automatic layout. Its ID is
        // lower than layers.len(), even though it is the first new child.
        ed.commit_copies(
            ed.clipboard.get(),
            (0, 0),
            Some((0, 0)),
            false,
            Some(0),
            None,
        )
        .unwrap();
        assert_eq!(ed.children_of(0), vec![1]);
        assert_eq!(ed.layers.with(Vec::len), document::MAX_LAYERS);
        assert!(document::validate(&ed.snapshot()).is_ok());
    });
    owner.dispose();
}
