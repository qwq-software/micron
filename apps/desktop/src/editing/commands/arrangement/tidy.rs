use super::*;

#[derive(Clone, Copy)]
struct Item {
    id: usize,
    edges: [f64; 4],
}

impl Item {
    fn size(self, axis: usize) -> f64 {
        self.edges[axis + 2] - self.edges[axis]
    }
}

fn overlaps(items: &[Item], axis: usize) -> bool {
    let start = items
        .iter()
        .map(|v| v.edges[axis])
        .fold(f64::NEG_INFINITY, f64::max);
    let end = items
        .iter()
        .map(|v| v.edges[axis + 2])
        .fold(f64::INFINITY, f64::min);
    start < end
}

// Prefer a repeated gap. If there is no mode, preserve the overall span.
// Work in thousandths so tiny floating point differences don't split a mode.
fn gap(values: impl Iterator<Item = f64>) -> f64 {
    let mut counts = HashMap::new();
    let mut sum = 0.;
    let mut n = 0;
    for d in values {
        sum += d;
        n += 1;
        *counts.entry((d * 1000.).round() as i64).or_insert(0usize) += 1;
    }
    let average = sum / f64::from(n.max(1));
    let Some((&key, &count)) = counts.iter().max_by_key(|(_, count)| **count) else {
        return 0.;
    };
    if count > 1 && counts.values().filter(|&&v| v == count).count() == 1 {
        key as f64 / 1000.
    } else {
        average
    }
}

fn tidy_positions(mut items: Vec<Item>, snap: bool) -> HashMap<usize, [f64; 2]> {
    let mut shifts = HashMap::new();
    let horizontal = overlaps(&items, 1);
    let vertical = overlaps(&items, 0);
    // In a single row or column preserve intentional offsets on the other axis.
    let axis = if horizontal && vertical {
        let spread = |a: usize| {
            let centers = items.iter().map(|v| v.edges[a] + v.edges[a + 2]);
            centers.clone().fold(f64::NEG_INFINITY, f64::max)
                - centers.fold(f64::INFINITY, f64::min)
        };
        usize::from(spread(1) > spread(0))
    } else {
        usize::from(vertical)
    };
    let sort = |row: &mut [Item], a: usize| {
        row.sort_by(|l, r| l.edges[a].total_cmp(&r.edges[a]).then(l.id.cmp(&r.id)))
    };
    let target = |x: f64| if snap { x.round() } else { x };
    if horizontal || vertical {
        sort(&mut items, axis);
        let spacing = gap(items
            .windows(2)
            .map(|p| p[1].edges[axis] - p[0].edges[axis + 2]));
        let mut x = items[0].edges[axis];
        for (k, item) in items.into_iter().enumerate() {
            if k > 0 {
                let mut delta = [0.; 2];
                delta[axis] = numeric::thousandths(target(x) - item.edges[axis]);
                shifts.insert(item.id, delta);
            }
            x += item.size(axis) + spacing;
        }
        return shifts;
    }

    // Group by common vertical intersection, not pairwise overlap: a tall
    // item spanning two rows must not merge them. Keep incomplete rows.
    sort(&mut items, 1);
    let left = items
        .iter()
        .map(|v| v.edges[0])
        .fold(f64::INFINITY, f64::min);
    let mut rows: Vec<Vec<Item>> = Vec::new();
    let mut bottom = f64::NEG_INFINITY;
    for item in items {
        if item.edges[1] >= bottom {
            rows.push(Vec::new());
            bottom = item.edges[3];
        }
        bottom = bottom.min(item.edges[3]);
        rows.last_mut().unwrap().push(item);
    }
    let mut widths = vec![0_f64; rows.iter().map(Vec::len).max().unwrap()];
    let mut tracks = vec![];
    for row in &mut rows {
        let top = row[0].edges[1];
        sort(row, 0);
        let mut height = 0_f64;
        for (j, item) in row.iter().enumerate() {
            widths[j] = widths[j].max(item.size(0));
            height = height.max(item.size(1));
        }
        tracks.push((top, height));
    }
    // Measure from the same column widths used for placement. Otherwise
    // narrower cells contribute phantom spacing on every subsequent tidy.
    let dx = gap(rows.iter().flat_map(|row| {
        row.windows(2)
            .zip(&widths)
            .map(|(pair, width)| pair[1].edges[0] - pair[0].edges[0] - width)
    }))
    .max(0.);
    let dy = gap(tracks.windows(2).map(|p| p[1].0 - p[0].0 - p[0].1)).max(0.);
    let mut y = tracks[0].0;
    for (i, row) in rows.iter().enumerate() {
        let mut x = left;
        for (j, item) in row.iter().enumerate() {
            let tx = if j == 0 { left } else { target(x) };
            let ty = if i == 0 { y } else { target(y) };
            shifts.insert(
                item.id,
                [
                    numeric::thousandths(tx - item.edges[0]),
                    numeric::thousandths(ty - item.edges[1]),
                ],
            );
            x += widths[j] + dx;
        }
        y += tracks[i].1 + dy;
    }
    shifts
}

impl Editor {
    fn tidy_roots(self) -> Option<Vec<usize>> {
        let ids = self.arrangement_roots();
        if ids.len() < 3 {
            return None;
        }
        self.layers.with(|ls| {
            let parent = ls[ids[0]].parent;
            ids.iter()
                .all(|&i| ls[i].parent == parent && self.can_arrange(ls, i))
                .then_some(ids)
        })
    }
    pub(crate) fn can_tidy(self) -> bool {
        self.tidy_roots().is_some()
    }
    pub(crate) fn tidy(self) {
        let Some(ids) = self.tidy_roots() else {
            self.notify("Select at least three movable sibling layers");
            return;
        };
        let items = self.layers.with(|ls| {
            ids.into_iter()
                .map(|id| Item {
                    id,
                    edges: layout::world_edges(&ls[id]),
                })
                .collect()
        });
        self.apply_arrangement(tidy_positions(items, self.options.pixel_snap.get()));
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn items(points: &[(f64, f64)]) -> Vec<Item> {
        points
            .iter()
            .enumerate()
            .map(|(id, &(x, y))| Item {
                id,
                edges: [x, y, x + 10., y + 10.],
            })
            .collect()
    }
    #[test]
    fn row_and_column_use_repeated_gap_preserving_cross_axis() {
        let row = tidy_positions(items(&[(0., 1.), (12., 0.), (30., 2.), (42., 1.)]), true);
        assert_eq!(row[&2], [-6., 0.]);
        assert_eq!(row[&3], [-6., 0.]);
        let col = tidy_positions(items(&[(1., 0.), (2., 15.), (0., 31.)]), false);
        assert_eq!(col[&1], [0., 0.5]);
    }
    #[test]
    fn ragged_grid_uses_top_left_anchor_in_any_selection_order() {
        let mut grid = items(&[(4., 3.), (26., 2.), (2., 20.), (24., 22.), (3., 40.)]);
        let result = tidy_positions(grid.clone(), false);
        assert_eq!(result[&0], [-2., -1.]);
        assert_eq!(result[&1], [-2., 0.]);
        assert_eq!(result[&2], [0., 1.]);
        assert_eq!(result[&3], [0., -1.]);
        assert_eq!(result[&4], [-1., 0.]);
        grid.reverse();
        assert_eq!(result, tidy_positions(grid, false));
    }
}
