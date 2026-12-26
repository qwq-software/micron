use super::*;

/// Capture the original tracks once. During a drag the live selection may
/// temporarily lose its regular grid (for example when one tile shrinks).
pub(crate) struct SmartResize {
    plans: [Option<SmartSpacing>; 2],
    marks: Vec<usize>,
    branch: Vec<usize>,
}

#[derive(Clone, Copy)]
enum Change {
    Delta([f64; 2]),
    Dimension(usize, f64),
    Drag([f64; 2], bool, bool),
}

impl Editor {
    pub(crate) fn set_marked_dimension(self, axis: usize, value: f64) -> Result<(), &'static str> {
        let plan = self.smart_resize_plan(&self.ui.smart_marks.get())?;
        self.layer_transaction(self.snapshot(), || {
            plan.apply(self, None, Change::Dimension(axis, value), [0.; 2])
        })
    }

    pub(crate) fn smart_resize_plan(self, marks: &[usize]) -> Result<SmartResize, &'static str> {
        let plans = [self.smart_spacing(0), self.smart_spacing(1)];
        let plan = plans
            .iter()
            .flatten()
            .next()
            .ok_or("Select evenly spaced sibling layers")?;
        let ids: HashSet<_> = marks.iter().copied().collect();
        if ids.is_empty()
            || ids.len() != marks.len()
            || plan.slots.iter().filter(|s| ids.contains(&s.0)).count() != ids.len()
        {
            return Err("Expected marked layers in smart selection");
        }
        if ids.len() > 1 && plans.iter().flatten().any(SmartSpacing::grid) {
            return Err("Resize one grid layer at a time");
        }
        let branch = self.branch_of(plan.slots.iter().map(|s| s.0).collect());
        Ok(SmartResize {
            plans,
            marks: marks.to_vec(),
            branch,
        })
    }

    pub(crate) fn resize_smart(
        self,
        marks: &[usize],
        delta: [f64; 2],
        anchor: [f64; 2],
    ) -> Result<(), &'static str> {
        let plan = self.smart_resize_plan(marks)?;
        let before = self.snapshot();
        self.layer_transaction(before, || {
            plan.apply(self, None, Change::Delta(delta), anchor)
        })
    }
}

// Anchors are local to each marked layer. Rotate the change in the
// centre-to-anchor vector, then convert the centre back to a layer origin.
fn anchor_shift(layer: &Layer, before: [f64; 2], anchor: [f64; 2]) -> [f64; 2] {
    let [dw, dh] = [before[0] - layer.exact(2), before[1] - layer.exact(3)];
    let [ax, ay] = anchor;
    if layer.angle % 360 == 0 || anchor == [0.5; 2] {
        return [ax * dw, ay * dh];
    }
    let (s, c) = f64::from(layer.angle.rem_euclid(360))
        .to_radians()
        .sin_cos();
    let (x, y) = ((ax - 0.5) * dw, (ay - 0.5) * dh);
    [dw * 0.5 + c * x - s * y, dh * 0.5 + s * x + c * y]
}

impl SmartResize {
    pub(crate) fn preview(
        &self,
        ed: Editor,
        delta: [f64; 2],
        anchor: [f64; 2],
        shift: bool,
        ctrl: bool,
    ) {
        ed.ui.resizing.with_untracked(|original| {
            if let Some(doc) = original {
                self.apply(ed, Some(doc), Change::Drag(delta, shift, ctrl), anchor);
            }
        });
    }

    fn apply(&self, ed: Editor, original: Option<&Document>, change: Change, anchor: [f64; 2]) {
        let mut previous = Vec::new();
        ed.layers.update(|ls| {
            if let Some(doc) = original {
                for &id in &self.branch {
                    ls[id].clone_from(&doc.layers[id]);
                }
            }
            let mut shifts: HashMap<usize, [f64; 2]> = HashMap::new();
            for &id in &self.marks {
                let layer = &mut ls[id];
                let size = [layer.exact(2), layer.exact(3)];
                previous.push((id, size[0], size[1]));
                match change {
                    Change::Dimension(axis, value) => {
                        layout::set_dimension(layer, axis, value, layer.style.lock_ratio)
                    }
                    Change::Drag(delta, ..) | Change::Delta(delta) => {
                        let linked = match change {
                            Change::Drag(_, shift, ctrl) => {
                                if layer.style.lock_ratio {
                                    !ctrl
                                } else {
                                    shift
                                }
                            }
                            _ => layer.style.lock_ratio,
                        };
                        if linked {
                            let axis = usize::from(delta[0] == 0.);
                            if delta[axis] != 0. {
                                layout::set_dimension(layer, axis, size[axis] + delta[axis], true);
                            }
                        } else {
                            for a in 0..2 {
                                if delta[a] != 0. {
                                    layout::set_dimension(layer, a, size[a] + delta[a], false);
                                }
                            }
                        }
                    }
                }
                shifts.insert(id, anchor_shift(layer, size, anchor));
            }
            for plan in self.plans.iter().flatten() {
                plan.resize_offsets(ls, &mut shifts);
            }
            // The stacking traversal visits parents before their children.
            for &id in &self.branch {
                if let Some(d) = ls[id].parent.and_then(|p| shifts.get(&p).copied()) {
                    shifts.entry(id).or_insert(d);
                }
                if let Some(&d) = shifts.get(&id) {
                    placement::translate(&mut ls[id], d.map(numeric::thousandths));
                }
            }
        });
        ed.relayout_many(previous);
    }
}

impl SmartSpacing {
    // A growing leading edge pushes earlier tracks, and a growing trailing
    // edge pushes later tracks. Compute both against the old visual bounds.
    fn resize_offsets(&self, ls: &[Layer], shifts: &mut HashMap<usize, [f64; 2]>) {
        let a = self.axis;
        let mut offset = 0;
        let mut changes = Vec::with_capacity(self.band_lengths.len());
        let mut leading = 0.;
        for &count in &self.band_lengths {
            let band = &self.slots[offset..offset + count];
            let mut left = f64::INFINITY;
            let mut right = f64::NEG_INFINITY;
            let mut old_left = f64::INFINITY;
            let mut old_right = f64::NEG_INFINITY;
            for &(id, old) in band {
                let r = layout::world_edges(&ls[id]);
                let dx = shifts.get(&id).map_or(0., |d| d[a]);
                left = left.min(r[a] + dx);
                right = right.max(r[a + 2] + dx);
                old_left = old_left.min(old[a]);
                old_right = old_right.max(old[a + 2]);
            }
            let start = left - old_left;
            leading += start;
            changes.push((band, start, right - old_right));
            offset += count;
        }
        let mut trailing = 0.;
        for (band, start, end) in changes {
            leading -= start;
            for &(id, _) in band {
                shifts.entry(id).or_default()[a] += leading + trailing;
            }
            trailing += end;
        }
    }
}
