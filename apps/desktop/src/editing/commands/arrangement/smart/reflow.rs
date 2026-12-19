use super::*;
impl Editor {
    // Calculate shifts before mutating the document. Children inherit the
    // same displacement, including the position of their animation keys.
    pub(in crate::editing::commands) fn apply_smart_shifts(self, shifts: HashMap<usize, [f64; 2]>) {
        self.layers.update(|ls| {
            for (id, d) in shifts {
                placement::translate(&mut ls[id], d);
            }
        });
    }

    pub(in crate::editing::commands) fn edit_marked(self, duplicate: bool) -> bool {
        let marks = self.ui.smart_marks.get();
        if marks.is_empty() {
            return false;
        }
        let result = self.edit_smart_layers(&marks, duplicate);
        if let Err(reason) = result {
            self.notify(reason);
        }
        true
    }

    pub(crate) fn edit_smart_layers(
        self,
        marks: &[usize],
        duplicate: bool,
    ) -> Result<(), &'static str> {
        let h = self.smart_spacing(0);
        let v = self.smart_spacing(1);
        let plan = h
            .as_ref()
            .or(v.as_ref())
            .ok_or("Select evenly spaced sibling layers")?;
        let marked: HashSet<_> = marks.iter().copied().collect();
        if marked.is_empty()
            || marked.len() != marks.len()
            || plan.slots.iter().filter(|s| marked.contains(&s.0)).count() != marked.len()
        {
            return Err("Expected marked layers in smart selection");
        }
        // Rows close to the left. Columns and grids close upwards per column.
        let axis = if plan.grid() { 1 } else { plan.axis };
        let mut shifts = HashMap::new();
        let mut copies = HashMap::new();
        let mut lines = Vec::new();
        if !plan.grid() {
            lines.push(plan.slots.clone());
        } else {
            let mut start = 0;
            for &len in &plan.band_lengths {
                let band = &plan.slots[start..start + len];
                if plan.axis == 0 {
                    lines.push(band.to_vec());
                } else {
                    // Only the vertical projection is regular. Transpose rows into columns.
                    for (column, &item) in band.iter().enumerate() {
                        if column == lines.len() {
                            lines.push(Vec::new());
                        }
                        lines[column].push(item);
                    }
                }
                start += len;
            }
        }
        let fallback = if axis == 0 {
            plan.value
        } else {
            v.as_ref().map_or(0., |s| s.value)
        };
        for line in lines {
            let mut offset = 0.;
            for (k, &(id, r)) in line.iter().enumerate() {
                let delta = |n| if axis == 0 { [n, 0.] } else { [0., n] };
                if duplicate || !marked.contains(&id) {
                    shifts.insert(id, delta(offset));
                }
                if marked.contains(&id) {
                    let gap = if let Some((_, next)) = line.get(k + 1) {
                        next[axis] - r[axis + 2]
                    } else if k > 0 {
                        r[axis] - line[k - 1].1[axis + 2]
                    } else {
                        fallback
                    };
                    let step = r[axis + 2] - r[axis] + gap;
                    if duplicate {
                        offset += step;
                        copies.insert(id, delta(offset));
                    } else {
                        offset -= step;
                    }
                }
            }
        }
        let mut layers = Vec::new();
        self.layers.with(|ls| {
            self.stacking.with(|order| {
                for &id in order {
                    if let Some(parent) = ls[id].parent {
                        for map in [&mut shifts, &mut copies] {
                            if let Some(&d) = map.get(&parent) {
                                map.entry(id).or_insert(d);
                            }
                        }
                    }
                    if let Some(&d) = copies.get(&id) {
                        let mut layer = ls[id].clone();
                        placement::translate(&mut layer, d);
                        layers.push((id, layer));
                    }
                }
            })
        });
        shifts.retain(|_, d| *d != [0., 0.]);
        if duplicate {
            self.commit_batch(layers, ((0, 0), None), false, None, None, Some(shifts))
        } else {
            self.layer_transaction(self.snapshot(), || {
                self.apply_smart_shifts(shifts);
                self.delete_branch(self.branch_of(marks.to_vec()));
                let live: HashSet<_> = self.order.get().into_iter().collect();
                self.select(
                    self.ids()
                        .into_iter()
                        .filter(|id| live.contains(id))
                        .collect(),
                );
            })
        }
    }
}
