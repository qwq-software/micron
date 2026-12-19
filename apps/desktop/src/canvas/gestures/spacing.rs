#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) struct Measure {
    pub axis: usize,
    pub lo: i64,
    pub hi: i64,
    pub cross: i64,
}
pub(super) type Spacing = [Measure; 2];

pub(super) struct Gutter {
    side: usize,
    edge: i64,
    reference: Measure,
}

// Index consecutive tiles that share the edge facing the moving selection.
// Build once per drag, never compare all pairs on pointer moves.
pub(super) fn gutters(others: &[[i64; 4]], a: usize) -> Vec<Gutter> {
    let b = 1 - a;
    let mut tiles = others.to_vec();
    let mut result = vec![];
    for side in 0..2 {
        let face = a + 2 * (1 - side);
        tiles.sort_unstable_by_key(|r| (r[face], r[b], r[b + 2]));
        for pair in tiles.windows(2) {
            let (p, q) = (pair[0], pair[1]);
            let (lo, hi) = (p[b + 2], q[b]);
            let start = p[a].max(q[a]);
            let end = p[a + 2].min(q[a + 2]);
            if p[face] == q[face] && hi > lo && end > start {
                result.push(Gutter {
                    side,
                    edge: p[face],
                    reference: Measure {
                        axis: b,
                        lo,
                        hi,
                        cross: (start + end) / 2,
                    },
                });
            }
        }
    }
    result
}

// Sort once in nearest-first order on each side. Stable ties preserve the
// original stacking order when several layers have the same facing edge.
#[derive(Default)]
pub(super) struct Edges {
    left: Vec<usize>,
    right: Vec<usize>,
}

impl Edges {
    pub fn build(others: &[[i64; 4]], a: usize) -> Self {
        let mut left: Vec<_> = (0..others.len()).collect();
        let mut right = left.clone();
        left.sort_by_key(|&i| std::cmp::Reverse(others[i][a + 2]));
        right.sort_by_key(|&i| others[i][a]);
        Self { left, right }
    }

    pub fn spacing(
        &self,
        bounds: [i64; 4],
        others: &[[i64; 4]],
        gutters: &[Gutter],
        a: usize,
        tolerance: i64,
    ) -> Option<(i64, Spacing)> {
        let b = 1 - a;
        let (lo, hi) = (bounds[a], bounds[a + 2]);
        let overlaps = |r: &[i64; 4]| r[b] < bounds[b + 2] && r[b + 2] > bounds[b];
        let l = self
            .left
            .partition_point(|&i| others[i][a + 2] > lo + tolerance);
        let r = self
            .right
            .partition_point(|&i| others[i][a] < hi - tolerance);
        let pair = |r: &[i64; 4]| (r[a], r[a + 2]);
        let mut before = self.left[l..]
            .iter()
            .map(|&i| &others[i])
            .filter(|r| overlaps(r))
            .map(pair);
        let mut after = self.right[r..]
            .iter()
            .map(|&i| &others[i])
            .filter(|r| overlaps(r) && r[a + 2] > lo + tolerance)
            .map(pair);
        let left = [before.next(), before.next()];
        let right = [after.next(), after.next()];
        let mut best = None;
        let mut consider = |d: i64, segments: [(i64, i64); 2]| {
            if d.abs() <= tolerance
                && segments[0].1 > segments[0].0
                && best.is_none_or(|(old, _): (i64, Spacing)| d.abs() < old.abs())
            {
                best = Some((
                    d,
                    segments.map(|(lo, hi)| Measure {
                        axis: a,
                        lo,
                        hi,
                        cross: (bounds[b] + bounds[b + 2]) / 2,
                    }),
                ))
            }
        };
        if let (Some((_, l)), Some((r, _))) = (left[0], right[0]) {
            let diff = r - hi - (lo - l);
            if diff % 2 == 0 {
                let d = diff / 2;
                consider(d, [(l, lo + d), (hi + d, r)])
            }
        }
        if let [Some((x, y)), Some((_, end))] = left {
            let target = y + x - end;
            if right[0].is_none_or(|r| r.0 >= hi + target - lo) {
                consider(target - lo, [(end, x), (y, target)])
            }
        }
        if let [Some((x, y)), Some((start, _))] = right {
            let target = x - (start - y);
            if left[0].is_none_or(|l| l.1 <= lo + target - hi) {
                consider(target - hi, [(target, x), (y, start)])
            }
        }
        // Match a column gutter to a row gutter (or vice versa) only if
        // the moving tile spans both neighbours and the facing edge is nearest.
        // gutters() emits ascending (side, edge) keys.
        let matching = |side: usize, edge: Option<i64>| {
            let Some(edge) = edge else {
                return &gutters[..0];
            };
            let start = gutters.partition_point(|g| (g.side, g.edge) < (side, edge));
            let end = gutters.partition_point(|g| (g.side, g.edge) <= (side, edge));
            &gutters[start..end]
        };
        for Gutter {
            side,
            edge,
            reference,
        } in matching(0, left[0].map(|p| p.1))
            .iter()
            .chain(matching(1, right[0].map(|p| p.0)))
        {
            let gap = reference.hi - reference.lo;
            if bounds[b] >= reference.lo || bounds[b + 2] <= reference.hi {
                continue;
            }
            let (d, start) = if *side == 0 {
                (*edge + gap - lo, *edge)
            } else {
                (*edge - gap - hi, *edge - gap)
            };
            if d.abs() > tolerance
                || best.is_some_and(|(prev, _)| prev.abs() <= d.abs())
                || left[0].is_some_and(|p| p.1 > lo + d)
                || right[0].is_some_and(|p| p.0 < hi + d)
            {
                continue;
            }
            best = Some((
                d,
                [
                    *reference,
                    Measure {
                        axis: a,
                        lo: start,
                        hi: start + gap,
                        cross: (reference.lo + reference.hi) / 2,
                    },
                ],
            ));
        }
        best
    }
}

#[cfg(test)]
fn spacing(
    bounds: [i64; 4],
    others: &[[i64; 4]],
    gutters: &[Gutter],
    a: usize,
    tolerance: i64,
) -> Option<(i64, Spacing)> {
    Edges::build(others, a).spacing(bounds, others, gutters, a, tolerance)
}

#[test]
fn balanced_and_repeated_spacing() {
    let spacing = |bounds, others: &[[i64; 4]], axis, tolerance| {
        self::spacing(bounds, others, &[], axis, tolerance)
    };
    let others = [[0, 0, 40, 40], [60, 0, 100, 40], [120, 90, 160, 110]];
    assert_eq!(spacing([116, 0, 156, 40], &others, 0, 4).unwrap().0, 4);
    assert_eq!(spacing([-58, 0, -18, 40], &others, 0, 4).unwrap().0, -2);
    assert_eq!(
        spacing([62, 0, 102, 40], &[others[0], [120, 0, 160, 40]], 0, 4)
            .unwrap()
            .0,
        -2
    );
    assert!(spacing([116, 0, 156, 40], &others, 0, 0).is_none());
    assert!(spacing([116, 42, 156, 82], &others, 0, 4).is_none());
    assert_eq!(
        spacing([0, 116, 40, 156], &[[0, 0, 40, 40], [0, 60, 40, 100]], 1, 4)
            .unwrap()
            .0,
        4
    );
}

#[test]
fn cross_axis_gutters_match_on_all_sides() {
    for a in 0..2 {
        let orient = |[x, y, r, b]: [i64; 4]| if a == 0 { [x, y, r, b] } else { [y, x, b, r] };
        let tiles = [[0, 65, 100, 110], [0, 0, 100, 45]].map(orient);
        let refs = gutters(&tiles, a);
        for (rect, step, start) in [([123, 0, 230, 110], -3, 100), ([-130, 0, -23, 110], 3, -20)] {
            let (delta, [reference, matched]) = spacing(orient(rect), &tiles, &refs, a, 4).unwrap();
            assert_eq!(delta, step);
            assert_eq!(
                reference,
                Measure {
                    axis: 1 - a,
                    lo: 45,
                    hi: 65,
                    cross: 50
                }
            );
            assert_eq!(
                matched,
                Measure {
                    axis: a,
                    lo: start,
                    hi: start + 20,
                    cross: 55
                }
            );
            assert!(spacing(orient(rect), &tiles, &refs, a, 2).is_none());
        }
        assert!(spacing(orient([123, 0, 230, 45]), &tiles, &refs, a, 4).is_none());
        let blocked = [tiles[0], tiles[1], orient([101, 0, 115, 110])];
        assert!(
            spacing(
                orient([123, 0, 230, 110]),
                &blocked,
                &gutters(&blocked, a),
                a,
                4
            )
            .is_none()
        );
    }
}
