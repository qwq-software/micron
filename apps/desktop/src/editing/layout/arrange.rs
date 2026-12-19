use super::*;

fn allocate(ls: &mut [Layer], ids: &[usize], a: usize, budget: i32) -> i32 {
    let sum = |n| ids.iter().map(|&j| ls[j].bounded(a, n)).sum::<i32>();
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
        used += n - base;
        l.resize_axis(a, n);
    }
    used
}

struct Grid {
    slots: Vec<(usize, [i32; 2], [i32; 2])>,
    edges: [Vec<f64>; 2],
}

// The solver and the canvas must use the same track boundaries, even
// when a child is smaller than its cell or spans multiple tracks.
fn grid(ls: &[Layer], i: usize, children: &[usize]) -> Grid {
    let f = &ls[i];
    let cols = f.style.columns.clamp(1, 128) as usize;
    let [top, right, bottom, left] = f.style.insets.unwrap_or([f.style.padding; 4]);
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
            edges[a].push(numeric::thousandths(
                fixed[k] + weights[k] * unit + gap * k as f64,
            ));
        }
    }
    Grid { slots, edges }
}

fn spanning_grid(ls: &mut [Layer], i: usize, children: &[usize], place: bool) {
    let Grid { slots, edges } = grid(ls, i, children);
    let f = &ls[i];
    let [top, right, bottom, left] = f.style.insets.unwrap_or([f.style.padding; 4]);
    let origin = [f.exact(0) + left as f64, f.exact(1) + top as f64];
    let pad = [left + right, top + bottom];
    let gap = [f.gap, f.style.gap_y];
    let mode = f.style.sizing;
    let align = [
        (f.style.alignment % 3) as i32,
        (f.style.alignment / 3) as i32,
    ];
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
            let at = numeric::thousandths(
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

// Match the first SVG text row, including vertical text alignment and paragraph gaps.
pub(super) fn first_baseline(l: &Layer) -> f64 {
    let leading = l.leading() as f64;
    let mut y = leading / 2. + l.font_size as f64 / 3.;
    if l.style.text_align[1] != 0 {
        let paragraphs = l.paragraphs(&l.content);
        let height = paragraphs.iter().map(Vec::len).sum::<usize>() as f64 * leading
            + paragraphs.len().saturating_sub(1) as f64 * l.style.paragraph as f64;
        y += (l.exact(3) - height) * l.style.text_align[1] as f64 / 2.;
    }
    y
}
fn stroke_outset(include: bool, l: &Layer) -> f64 {
    if include && l.stroke {
        l.style.weight as f64 * l.style.stroke_position as f64 / 2.
    } else {
        0.
    }
}

fn flow_lines(ls: &[Layer], f: &Layer, children: &[usize]) -> Vec<Vec<usize>> {
    let main = usize::from(f.flow == 1);
    let [top, right, bottom, left] = f.style.insets.unwrap_or([f.style.padding; 4]);
    let pad = [left + right, top + bottom];
    let gap = if f.auto_gap() { 0 } else { f.gap };
    let mode = f.style.sizing;
    let exact_space = (f.exact(main + 2) - pad[main] as f64).max(1.);
    let mut lines: Vec<Vec<usize>> = vec![];
    let mut used = 0.;
    for &j in children
        .iter()
        .filter(|&&j| ls[j].visible && !ls[j].style.absolute)
    {
        let width = if ls[j].style.sizing[main] == Fill {
            ls[j].bounded(main, 1) as f64
        } else {
            ls[j].exact(main + 2)
        } + 2. * stroke_outset(f.style.include_strokes, &ls[j]);
        let limit = if mode[main] == Hug {
            (f.style.maximum[main] - pad[main]) as f64
        } else {
            exact_space
        };
        if lines.is_empty()
            || (f.style.wrap
                && (mode[main] != Hug || f.style.maximum[main] > 0)
                && numeric::thousandths(used + gap as f64 + width) > limit)
        {
            lines.push(vec![]);
            used = 0.;
        }
        let line = lines.last_mut().unwrap();
        if !line.is_empty() {
            used += gap as f64
        }
        line.push(j);
        used += width;
    }
    lines
}

// Partition children into keyboard traversal lanes. Each child belongs to
// exactly one lane, including spans, so a multi-selection moves only once.
pub(crate) fn reorder_lanes(
    ls: &[Layer],
    p: usize,
    children: &[usize],
    axis: usize,
) -> Vec<Vec<usize>> {
    let f = &ls[p];
    if f.flow == 3 {
        let mut lanes = std::collections::BTreeMap::<i32, Vec<usize>>::new();
        for (j, pos, _) in grid(ls, p, children).slots {
            lanes.entry(pos[1 - axis]).or_default().push(j);
        }
        return lanes.into_values().collect();
    }
    let lines = flow_lines(ls, f, children);
    if axis == usize::from(f.flow == 1) {
        return lines;
    }
    if lines.len() < 2 {
        return vec![];
    }
    let mut lanes = vec![vec![]; lines.iter().map(Vec::len).max().unwrap_or_default()];
    for line in lines {
        for (lane, j) in lanes.iter_mut().zip(line) {
            lane.push(j)
        }
    }
    lanes
}

struct Bands {
    heights: Vec<(f64, f64, bool)>,
    total: f64,
    offset: f64,
}

fn measure_bands(
    ls: &[Layer],
    f: &Layer,
    lines: &[Vec<usize>],
    cross: usize,
    exact_breadth: f64,
) -> Bands {
    let mode = f.style.sizing;
    let baseline = f.flow == 2 && f.style.text_baseline;
    let outset = |l: &Layer| stroke_outset(f.style.include_strokes, l);
    let between = f.style.gap_y;
    let alignment = if cross == 0 {
        f.style.alignment % 3
    } else {
        f.style.alignment / 3
    };
    // A stretched child carries its previous line's height (or column
    // width). Measuring that as intrinsic makes a wrap depend on drag history.
    let stretch = lines.len() > 1 && mode[cross] != Hug;
    let mut heights: Vec<_> = lines
        .iter()
        .map(|line| {
            let (mut height, mut up, mut down) = (0_f64, 0_f64, 0_f64);
            let mut flexible = stretch;
            for &j in line {
                let l = &ls[j];
                let edge = outset(l);
                let h = if stretch && l.style.sizing[cross] == Fill {
                    l.bounded(cross, 1) as f64
                } else {
                    flexible = false;
                    l.exact(cross + 2)
                };
                height = height.max(h + 2. * edge);
                if baseline && l.kind == 4 && l.style.sizing[1] != Fill {
                    let y = first_baseline(l);
                    up = up.max(y + edge);
                    down = down.max(h - y + edge);
                }
            }
            (height.max(up + down), up, flexible)
        })
        .collect();
    let mut total = heights.iter().map(|v| v.0).sum::<f64>()
        + between as f64 * lines.len().saturating_sub(1) as f64;
    // Lines containing only Fill children share the remaining cross space.
    let flexible = heights.iter().filter(|v| v.2).count();
    if flexible > 0 && total < exact_breadth {
        let extra = (exact_breadth - total) / flexible as f64;
        for (height, _, fill) in &mut heights {
            if *fill {
                *height += extra;
            }
        }
        total = exact_breadth;
    }
    let offset = if lines.len() > 1 {
        (exact_breadth - total) * alignment as f64 / 2.
    } else {
        0.
    };
    Bands {
        heights,
        total,
        offset,
    }
}

// Local centers of the first editable gutter along each physical axis.
pub(crate) fn gap_centers(ls: &[Layer], i: usize, children: &[usize]) -> [Option<[f64; 2]>; 2] {
    let f = &ls[i];
    let mut centers = [None; 2];
    if !f.style.container {
        return centers;
    }
    if f.flow == 3 {
        let Grid { slots, edges } = grid(ls, i, children);
        let [top, _, _, left] = f.style.insets.unwrap_or([f.style.padding; 4]);
        let origin = [left as f64, top as f64];
        let gaps = [f.gap as f64, f.style.gap_y as f64];
        for a in 0..2 {
            let b = 1 - a;
            for &(_, pos, span) in &slots {
                let end = (pos[a] + span[a]) as usize;
                if end + 1 >= edges[a].len() {
                    continue;
                }
                let mut point = origin;
                point[a] += edges[a][end] - gaps[a] / 2.;
                point[b] += (edges[b][pos[b] as usize] + edges[b][(pos[b] + span[b]) as usize]
                    - gaps[b])
                    / 2.;
                centers[a] = Some(point);
                break;
            }
        }
        return centers;
    }
    let main = usize::from(f.flow == 1);
    let cross = 1 - main;
    let lines = flow_lines(ls, f, children);
    if !f.auto_gap()
        && let Some(line) = lines.iter().find(|line| line.len() > 1)
    {
        let child = &ls[line[0]];
        let mut p = [0.; 2];
        p[main] = child.exact(main) - f.exact(main)
            + child.exact(main + 2)
            + stroke_outset(f.style.include_strokes, child)
            + f.gap as f64 / 2.;
        p[cross] = child.exact(cross) - f.exact(cross) + child.exact(cross + 2) / 2.;
        centers[main] = Some(p);
    }
    if lines.len() > 1 {
        let mut p = [0.; 2];
        let [top, right, bottom, left] = f.style.insets.unwrap_or([f.style.padding; 4]);
        let start = [left, top][cross] as f64;
        let breadth = (f.exact(cross + 2) - start - [right, bottom][cross] as f64).max(1.);
        let bands = measure_bands(ls, f, &lines, cross, breadth);
        p[cross] = start + bands.offset + bands.heights[0].0 + f.style.gap_y as f64 / 2.;
        p[main] = f.exact(main + 2) / 2.;
        centers[cross] = Some(p);
    }
    centers
}

pub(super) fn flow(ls: &mut [Layer], i: usize, children: &[usize], place: bool) {
    if ls[i].flow == 3 {
        return spanning_grid(ls, i, children, place);
    }
    let f = &ls[i];
    let main = usize::from(f.flow == 1);
    let cross = 1 - main;
    let baseline = f.flow == 2 && f.style.text_baseline;
    let include = f.style.include_strokes;
    let outset = |l: &Layer| stroke_outset(include, l);
    let [top, right, bottom, left] = f.style.insets.unwrap_or([f.style.padding; 4]);
    let pad = [left + right, top + bottom];
    let distribute = f.auto_gap();
    let gap = if distribute { 0 } else { f.gap };
    let between = f.style.gap_y;

    let mode = f.style.sizing;
    let align = [
        (f.style.alignment % 3) as i32,
        (f.style.alignment / 3) as i32,
    ];
    let origin = [f.exact(0) + left as f64, f.exact(1) + top as f64];
    let exact_space = (f.exact(main + 2) - pad[main] as f64).max(1.);
    let exact_breadth = (f.exact(cross + 2) - pad[cross] as f64).max(1.);
    let lines = flow_lines(ls, f, children);
    let Bands {
        heights,
        total,
        mut offset,
    } = measure_bands(ls, f, &lines, cross, exact_breadth);
    let mut extent = 0_f64;
    for (line, &(height, ascent, _)) in lines.iter().zip(&heights) {
        let gaps = (line.len() - 1) as f64;
        let mut fixed = gap as f64 * gaps;
        let mut fills = vec![];
        for &j in line {
            fixed += 2. * outset(&ls[j]);
            if place && mode[main] != Hug && ls[j].style.sizing[main] == Fill {
                fills.push(j)
            } else {
                fixed += ls[j].exact(main + 2)
            }
        }
        extent = extent.max(fixed);
        if !place {
            continue;
        }
        if !fills.is_empty() {
            // Keep whole pixel distribution deterministic. Give the subpixel
            // remainder to the last sibling with capacity under its limits.
            let budget = numeric::thousandths(exact_space - fixed);
            let mut used = allocate(ls, &fills, main, budget.floor() as i32) as f64;
            for &j in fills.iter().rev() {
                let base = ls[j].dim(main) as f64;
                resize_exact(
                    &mut ls[j],
                    main,
                    base + (budget - used).clamp(0., budget.fract().max(0.)),
                );
                used += ls[j].exact(main + 2) - base;
            }
            fixed += used;
        }
        let free = exact_space - fixed;
        let mut cursor = if distribute {
            0.
        } else {
            free * align[main] as f64 / 2.
        };
        let spacing = if distribute && gaps > 0. {
            free.max(0.) / gaps
        } else {
            gap as f64
        };
        let band = if lines.len() == 1 {
            exact_breadth
        } else {
            height
        };
        for &j in line {
            let l = &mut ls[j];
            let edge = outset(l);
            if l.style.sizing[cross] == Fill && mode[cross] != Hug {
                resize_exact(l, cross, (band - 2. * edge).max(1.))
            }
            let slot = l.exact(main + 2);
            for (axis, start, size) in [(main, cursor, slot), (cross, offset, band)] {
                let shift = if axis == main {
                    edge + (size - l.exact(axis + 2)) * align[axis] as f64 / 2.
                } else if baseline && l.kind == 4 && l.style.sizing[1] != Fill {
                    (band - height) * align[cross] as f64 / 2. + ascent - first_baseline(l)
                } else {
                    edge + (size - 2. * edge - l.exact(axis + 2)) * align[axis] as f64 / 2.
                };
                let pos = numeric::thousandths(origin[axis] + start + shift);
                let anchor = pos.round() as i32;
                if axis == 0 {
                    l.x = anchor
                } else {
                    l.y = anchor
                }
                l.set_fraction(axis, pos);
            }
            cursor += slot + 2. * edge + spacing;
        }
        offset += height + between as f64;
    }
    if !place {
        if mode[main] == Hug {
            resize_exact(&mut ls[i], main, extent + pad[main] as f64)
        }
        if mode[cross] == Hug {
            resize_exact(&mut ls[i], cross, total + pad[cross] as f64)
        }
    }
}
