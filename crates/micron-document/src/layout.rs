//! Grid tracks and constrained fill for native and imported editable layers.
use crate::{
    document::{
        Layer,
        Size::{Fill, Hug},
    },
    resize::resize_exact,
};

// Only recommend a stack when the children already form a single aligned
// row or column. Sort indices, leaving stacking order and artwork intact.
pub fn stack_axis(ls: &[Layer], ids: &mut [usize]) -> Option<usize> {
    if ids.len() < 2
        || ids.iter().any(|&i| {
            let l = &ls[i];
            !l.visible || l.opacity == 0 || l.angle != 0 || l.style.absolute || l.repeat.is_some()
        })
    {
        return None;
    }
    (0..2).find(|&axis| {
        let cross = 1 - axis;
        let first = &ls[ids[0]];
        let aligned = [0., 0.5, 1.].into_iter().any(|k| {
            let anchor = |l: &Layer| l.exact(cross) + k * l.exact(cross + 2);
            ids.iter()
                .all(|&i| (anchor(&ls[i]) - anchor(first)).abs() <= 0.5)
        });
        if !aligned {
            return false;
        }
        ids.sort_by(|&i, &j| ls[i].exact(axis).total_cmp(&ls[j].exact(axis)));
        ids.windows(2).all(|pair| {
            let prev = &ls[pair[0]];
            prev.exact(axis) + prev.exact(axis + 2) <= ls[pair[1]].exact(axis)
        })
    })
}

pub fn allocate(ls: &mut [Layer], ids: &[usize], a: usize, budget: i32) -> i64 {
    let budget = i64::from(budget);
    if ids.is_empty() {
        return 0;
    }
    // Equal shares are common. If every layer can accept its exact share,
    // skip the binary search and preserve the reverse-order pixel tie break.
    let count = ids.len() as i64;
    let shares = |rank: usize| (budget / count + i64::from((rank as i64) < budget % count)) as i32;
    if budget >= count
        && ids.iter().rev().enumerate().all(|(rank, &id)| {
            let share = shares(rank);
            ls[id].bounded(a, share) == share
        })
    {
        for (rank, &id) in ids.iter().rev().enumerate() {
            ls[id].resize_axis(a, shares(rank));
        }
        return budget;
    }
    let sum = |n| {
        ids.iter()
            .map(|&j| i64::from(ls[j].bounded(a, n)))
            .sum::<i64>()
    };
    let (mut low, mut high) = (0, 100000);
    while low < high {
        let mid = (low + high + 1) / 2;
        if sum(mid) <= budget {
            low = mid
        } else {
            high = mid - 1
        }
    }
    let mut used = sum(low);
    for &j in ids.iter().rev() {
        let l = &mut ls[j];
        let base = l.bounded(a, low);
        let n = l.bounded(a, low + i32::from(used < budget));
        used += i64::from(n - base);
        l.resize_axis(a, n);
    }
    used
}

pub struct Grid {
    pub slots: Vec<(usize, [i32; 2], [i32; 2])>,
    pub edges: [Vec<f64>; 2],
}

// The solver and the canvas must use the same track boundaries, even
// when a child is smaller than its cell or spans multiple tracks.
pub fn grid(ls: &[Layer], i: usize, children: &[usize]) -> Grid {
    let f = &ls[i];
    let cols = f.style.columns.clamp(1, 128) as usize;
    let [top, right, bottom, left] = f.style.padding_edges();
    let pad = [left + right, top + bottom];
    let gap = [f.gap, f.style.gap_y];
    let mode = f.style.sizing;
    let mut occupied: Vec<u128> = vec![];
    let mut slots = vec![];

    let mut cursor = 0;
    for &j in children {
        let child = &ls[j];
        if !child.visible || child.style.absolute {
            continue;
        }
        let [w, h] = child.style.span;
        let w = w.clamp(1, cols);
        let h = h.clamp(1, 64);
        loop {
            let (r, c) = (cursor / cols, cursor % cols);
            if c + w > cols {
                cursor = (r + 1) * cols;
                continue;
            }
            let mask = (u128::MAX >> (128 - w)) << c;
            if occupied.iter().skip(r).take(h).any(|row| row & mask != 0) {
                cursor += 1;
                continue;
            }
            occupied.resize(occupied.len().max(r + h), 0);
            for row in &mut occupied[r..r + h] {
                *row |= mask
            }
            slots.push((j, [c as i32, r as i32], [w as i32, h as i32]));
            cursor += w;
            break;
        }
    }
    let tracks = f.style.tracks.as_ref();
    let counts = [
        cols,
        occupied.len().max(tracks.map_or(0, |t| t[1].len())).max(1),
    ];
    let mut edges = [vec![0.], vec![0.]];
    for a in 0..2 {
        let n = counts[a];
        let gap = gap[a] as f64;
        // Prefix sums let each spanning child contribute only the space
        // left after fixed tracks and internal gutters have been paid for.
        let mut fixed = vec![0.];
        let mut weights = vec![0.];
        for k in 0..n {
            let t = tracks.and_then(|t| t[a].get(k)).copied().unwrap_or(-1) as f64;
            fixed.push(fixed[k] + t.max(0.));
            weights.push(weights[k] + if t > 0. { 0. } else { (-t).max(1.) });
        }
        let mut unit = 1_f64;
        if mode[a] == Hug {
            for &(j, pos, span) in &slots {
                let k = pos[a] as usize;
                let end = k + span[a] as usize;
                let weight = weights[end] - weights[k];
                if weight > 0. {
                    let required =
                        ls[j].exact(a + 2) - gap * (span[a] - 1) as f64 - (fixed[end] - fixed[k]);
                    unit = unit.max(required / weight);
                }
            }
        } else if weights[n] > 0. {
            let free = ls[i].exact(a + 2) - pad[a] as f64 - gap * (n - 1) as f64 - fixed[n];
            unit = unit.max(free / weights[n]);
        }
        for k in 1..=n {
            edges[a].push(crate::thousandths(
                fixed[k] + weights[k] * unit + gap * k as f64,
            ));
        }
    }
    Grid { slots, edges }
}

pub fn spanning_grid(ls: &mut [Layer], i: usize, children: &[usize], place: bool) {
    let Grid { slots, edges } = grid(ls, i, children);
    let f = &ls[i];
    let [top, right, bottom, left] = f.style.padding_edges();
    let origin = [f.exact(0) + left as f64, f.exact(1) + top as f64];
    let pad = [left + right, top + bottom];
    let gap = [f.gap, f.style.gap_y];
    let mode = f.style.sizing;
    let align = f.style.alignment_xy().map(|v| v as i32);
    if !place {
        for a in 0..2 {
            if mode[a] == Hug {
                resize_exact(
                    &mut ls[i],
                    a,
                    edges[a][edges[a].len() - 1] + (pad[a] - gap[a]) as f64,
                );
            }
        }
        return;
    }
    for (j, pos, span) in slots {
        for a in 0..2 {
            let k = pos[a] as usize;
            let start = edges[a][k];
            let area = (edges[a][k + span[a] as usize] - start - gap[a] as f64).max(1.);
            let l = &mut ls[j];
            if l.style.sizing[a] == Fill {
                resize_exact(l, a, area)
            }
            let at = crate::thousandths(
                origin[a] + start.min(1_000_000.) + (area - l.exact(a + 2)) * align[a] as f64 / 2.,
            );
            if a == 0 {
                l.x = at.round() as i32
            } else {
                l.y = at.round() as i32
            }
            l.set_fraction(a, at);
        }
    }
}

#[test]
fn constrained_fill_respects_bounds_and_distributes_remainder_from_end() {
    let mut layers = vec![Layer::new("Item", 0); 3];
    assert_eq!(allocate(&mut layers, &[0, 1, 2], 0, 20), 20);
    assert_eq!(layers.iter().map(|l| l.w).collect::<Vec<_>>(), [6, 7, 7]);
    layers[0].style.maximum[0] = 5;
    let used = allocate(&mut layers, &[0, 1, 2], 0, 20);
    assert_eq!(used, 20);
    assert_eq!(layers.iter().map(|l| l.w).collect::<Vec<_>>(), [5, 7, 8]);
    layers[2].style.minimum[0] = 12;
    assert_eq!(allocate(&mut layers, &[0, 1, 2], 0, 0), 14);
}
