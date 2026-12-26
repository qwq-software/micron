use super::*;
mod reflow;
mod resize;

#[derive(Clone, PartialEq)]
pub(crate) struct SmartSpacing {
    pub value: f64,
    pub slots: Vec<(usize, [f64; 4])>,
    axis: usize,
    band_lengths: Vec<usize>,
    pub handles: Vec<[f64; 2]>,
    // Moving track n by n times the gap change keeps the first track fixed.
    tracks: Vec<(usize, usize, f64)>,
}

struct Band {
    start: f64,
    end: f64,
    common_end: f64,
    members: Vec<(usize, [f64; 4])>,
}

// Two independently translated edges can be off by one document unit
// (0.001 px) even when the requested visual gap is exactly zero.
const EDGE_EPSILON: f64 = 0.00100001;

// Column membership depends on visual overlap, independently of whether
// the gaps between columns qualify for a smart spacing handle.
fn group_bands(mut boxes: Vec<(usize, [f64; 4])>, axis: usize) -> Option<Vec<Band>> {
    let cross = 1 - axis;
    boxes.sort_by(|a, b| a.1[axis].total_cmp(&b.1[axis]).then(a.0.cmp(&b.0)));
    let mut bands: Vec<Band> = Vec::new();
    for (id, r) in boxes {
        if let Some(last) = bands.last_mut()
            && r[axis] < last.end - EDGE_EPSILON
        {
            // Center and trailing-edge resizes can leave different starts.
            // Require a shared interval so a chain of overlaps cannot join tracks.
            if r[axis] >= last.common_end {
                return None;
            }
            last.common_end = last.common_end.min(r[axis + 2]);
            last.end = last.end.max(r[axis + 2]);
            last.members.push((id, r));
        } else {
            bands.push(Band {
                start: r[axis],
                end: r[axis + 2],
                common_end: r[axis + 2],
                members: vec![(id, r)],
            });
        }
    }
    if bands.len() < 2 {
        return None;
    }
    for band in &mut bands {
        band.members
            .sort_by(|a, b| a.1[cross].total_cmp(&b.1[cross]));
        if band
            .members
            .windows(2)
            .any(|pair| pair[0].1[cross + 2] > pair[1].1[cross] + EDGE_EPSILON)
        {
            return None;
        }
    }
    Some(bands)
}

fn measure(boxes: Vec<(usize, [f64; 4])>, axis: usize, snap: bool) -> Option<SmartSpacing> {
    let bands = group_bands(boxes, axis)?;
    let cross = 1 - axis;
    let tolerance = if snap { 1.00001 } else { 0.00101 };
    let mut handles = Vec::new();
    let mut tracks = Vec::new();
    let mut total = 0.;
    let mut min = f64::INFINITY;
    let mut max = 0_f64;
    for (i, pair) in bands.windows(2).enumerate() {
        let (a, b) = (&pair[0], &pair[1]);
        let distance = b.start - a.end;
        min = min.min(distance);
        max = max.max(distance);
        if max - min > tolerance {
            return None;
        }
        total += distance;
        tracks.extend(b.members.iter().map(|(id, _)| (*id, i + 1, total)));
        let before = handles.len();
        let (mut j, mut k) = (0, 0);
        while j < a.members.len() && k < b.members.len() {
            let l = a.members[j].1;
            let r = b.members[k].1;
            let start = l[cross].max(r[cross]);
            let end = l[cross + 2].min(r[cross + 2]);
            if end > start + EDGE_EPSILON {
                let mut point = [0.; 2];
                point[axis] = (a.end + b.start) / 2.;
                point[cross] = (start + end) / 2.;
                handles.push(point);
            }
            if l[cross + 2] <= r[cross + 2] {
                j += 1
            } else {
                k += 1
            }
        }
        if handles.len() == before {
            return None;
        }
    }
    let value = numeric::thousandths(total / (bands.len() - 1) as f64).max(0.);
    let band_lengths = bands.iter().map(|b| b.members.len()).collect();
    let slots = bands.into_iter().flat_map(|b| b.members).collect();
    Some(SmartSpacing {
        slots,
        axis,
        band_lengths,
        value,
        handles,
        tracks,
    })
}

impl SmartSpacing {
    pub(crate) fn grid(&self) -> bool {
        self.band_lengths.iter().any(|&n| n > 1)
    }

    // Reorder geometry only. In a line the widths travel with their layers;
    // a grid also reflows each band to accommodate differently sized layers.
    fn moves(
        &self,
        from: &[usize],
        to: usize,
        swap: bool,
    ) -> Result<HashMap<usize, [f64; 2]>, &'static str> {
        let index = |id| {
            self.slots
                .iter()
                .position(|s| s.0 == id)
                .ok_or("Layer outside smart selection")
        };
        let b = index(to)?;
        let sources: HashSet<_> = from.iter().copied().collect();
        if sources.is_empty()
            || sources.len() != from.len()
            || self.slots.iter().filter(|s| sources.contains(&s.0)).count() != sources.len()
        {
            return Err("Expected unique selected sources");
        }
        if sources.contains(&to) {
            return Ok(HashMap::new());
        }
        if from.len() > 1 && (swap || self.grid()) {
            return Err("Only one layer can be swapped or moved in a grid");
        }
        let mut order = self.slots.clone();
        if swap {
            order.swap(index(from[0])?, b);
        } else {
            // Move the marked set as one block in canvas order, independent of click order.
            let moving: Vec<_> = order
                .iter()
                .copied()
                .filter(|s| sources.contains(&s.0))
                .collect();
            let after = index(moving[0].0)? < b;
            order.retain(|s| !sources.contains(&s.0));
            let at = order.iter().position(|s| s.0 == to).unwrap() + usize::from(after);
            order.splice(at..at, moving);
        }
        let mut shifts = HashMap::new();
        let axis = self.axis;
        let cross = 1 - axis;
        let grid = self.grid();
        let mut offset = 0;
        let mut shift = 0.;
        for &count in &self.band_lengths {
            let old = &self.slots[offset..offset + count];
            let new = &order[offset..offset + count];
            let mut old_end = f64::NEG_INFINITY;
            let mut new_end = f64::NEG_INFINITY;
            let mut cross_shift = 0.;
            for ((_, target), (id, r)) in old.iter().zip(new) {
                let mut d = [0.; 2];
                let start = target[axis] + shift;
                d[axis] = start - r[axis];
                old_end = old_end.max(target[axis + 2]);
                new_end = new_end.max(start + r[axis + 2] - r[axis]);
                if grid {
                    d[cross] = target[cross] + cross_shift - r[cross];
                    cross_shift += (r[cross + 2] - r[cross]) - (target[cross + 2] - target[cross]);
                }
                let d = d.map(numeric::thousandths);
                if d != [0., 0.] {
                    shifts.insert(*id, d);
                }
            }
            shift = new_end - old_end;
            offset += count;
        }
        Ok(shifts)
    }
}

impl Editor {
    pub(crate) fn mark_smart(self, id: usize, shift: bool) {
        self.ui.smart_marks.update(|marks| {
            if shift {
                if marks.contains(&id) {
                    marks.retain(|&i| i != id);
                } else {
                    marks.push(id);
                }
            } else if !marks.contains(&id) {
                *marks = vec![id];
            }
        });
    }

    pub(crate) fn reorder_smart(
        self,
        from: &[usize],
        to: usize,
        swap: bool,
    ) -> Result<(), &'static str> {
        let plan = self
            .smart_spacing(0)
            .or_else(|| self.smart_spacing(1))
            .ok_or("Select evenly spaced sibling layers")?;
        self.shift_subtrees(plan.moves(from, to, swap)?, false)
    }

    pub(crate) fn smart_spacing(self, axis: usize) -> Option<SmartSpacing> {
        if axis > 1 || self.others.with(Vec::is_empty) {
            return None;
        }
        self.spacing_for(axis, self.arrangement_roots())
    }

    pub(crate) fn spacing_for(self, axis: usize, ids: Vec<usize>) -> Option<SmartSpacing> {
        if ids.len() < 2 || axis > 1 {
            return None;
        }
        let boxes = self.layers.with(|ls| {
            let parent = ls.get(ids[0])?.parent;
            ids.into_iter()
                .map(|i| {
                    (ls.get(i)?.parent == parent && self.can_arrange(ls, i) && self.visible(i))
                        .then(|| (i, layout::world_edges(&ls[i])))
                })
                .collect::<Option<Vec<_>>>()
        })?;
        measure(boxes, axis, self.options.pixel_snap.get())
    }

    pub(crate) fn set_smart_spacing(
        self,
        axis: usize,
        value: f64,
        preview: bool,
    ) -> Result<(), &'static str> {
        if !(0.0..=100000.0).contains(&value) {
            return Err("Spacing must be between 0 and 100000");
        }
        let plan = self
            .smart_spacing(axis)
            .ok_or("Select evenly spaced sibling layers")?;
        let mut shifts = HashMap::new();
        for (id, index, previous) in plan.tracks {
            let mut d = [0.; 2];
            d[axis] = numeric::thousandths(value * index as f64 - previous);
            if d[axis] != 0. {
                shifts.insert(id, d);
            }
        }
        self.shift_subtrees(shifts, preview)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn grid() -> Vec<(usize, [f64; 4])> {
        vec![
            (0, [0., 0., 20., 10.]),
            (1, [25., 0., 45., 10.]),
            (2, [0., 18., 20., 28.]),
            (3, [25., 18., 45., 28.]),
        ]
    }
    #[test]
    fn spacing_handles_follow_rows_and_columns() {
        let h = measure(grid(), 0, false).unwrap();
        assert_eq!(h.value, 5.);
        assert_eq!(h.handles, [[22.5, 5.], [22.5, 23.]]);
        let v = measure(grid(), 1, false).unwrap();
        assert_eq!(v.value, 8.);
        assert_eq!(v.handles, [[10., 14.], [35., 14.]]);
        let mut diagonal = grid();
        diagonal.remove(2);
        diagonal.remove(1);
        assert!(measure(diagonal, 0, true).is_none());
    }
    #[test]
    fn reorder_preserves_gaps_and_distinguishes_exchange() {
        let line = measure(
            vec![
                (0, [0., 0., 10., 20.]),
                (1, [15., 2., 35., 20.]),
                (2, [40., 1., 70., 20.]),
            ],
            0,
            false,
        )
        .unwrap();
        let shifts = line.moves(&[0], 2, false).unwrap();
        assert_eq!(shifts[&0], [60., 0.]);
        assert_eq!(shifts[&1], [-15., 0.]);
        assert_eq!(line.moves(&[0], 2, true).unwrap()[&1], [20., 0.]);
        assert!(line.moves(&[0], 0, false).unwrap().is_empty());
        assert!(line.moves(&[0], 7, false).is_err());
        let g = measure(grid(), 0, false).unwrap();
        let swap = g.moves(&[0], 3, true).unwrap();
        assert_eq!(swap.len(), 2);
        assert_eq!(swap[&3], [-25., -18.]);
        assert_eq!(g.moves(&[0], 3, false).unwrap()[&2], [0., -18.]);
    }
    #[test]
    fn grid_swap_reflows_both_axes_for_larger_items() {
        let mut boxes = grid();
        boxes[3].1 = [25., 18., 65., 38.];
        let plan = measure(boxes, 0, false).unwrap();
        let moves = plan.moves(&[0], 3, true).unwrap();
        assert_eq!(moves[&3], [-25., -18.]);
        assert_eq!(moves[&2], [0., 10.]);
        assert_eq!(moves[&1], [20., 0.]);
        assert_eq!(moves[&0], [45., 18.]);
    }
    #[test]
    fn zero_gap_grid_tolerates_roundoff_but_rejects_real_overlap() {
        let cells = |offset: f64| {
            vec![
                (0, [0., 0., 10., 10.]),
                (1, [offset, 0., 20., 10.]),
                (2, [0., offset, 10., 20.]),
                (3, [offset, offset, 20., 20.]),
            ]
        };
        for axis in 0..2 {
            let plan = measure(cells(9.9992), axis, false).unwrap();
            assert_eq!(plan.value, 0.);
            assert_eq!(plan.handles.len(), 2);
            assert!(measure(cells(9.998), axis, true).is_none());
        }
    }
    #[test]
    fn rounding_tolerance_depends_on_pixel_snap() {
        let mut row = grid();
        row.truncate(2);
        row.push((2, [51., 0., 71., 10.]));
        assert!(measure(row.clone(), 0, false).is_none());
        assert_eq!(measure(row.clone(), 0, true).unwrap().value, 5.5);
        row[2].1[0] = 52.;
        assert!(measure(row, 0, true).is_none());
    }
}
