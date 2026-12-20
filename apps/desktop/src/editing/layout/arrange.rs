use super::*;
use micron_document::layout::{Grid, allocate, grid, spanning_grid};

// Match the first SVG text row, including vertical text alignment and paragraph gaps.
pub(super) fn first_baseline(l: &Layer) -> f64 {
    let leading = f64::from(l.leading_px());
    let mut y = leading / 2. + l.baseline_offset();
    if l.style.text_align[1] != 0 {
        let paragraphs = l.paragraphs(&l.content);
        let height = paragraphs.iter().map(Vec::len).sum::<usize>() as f64 * leading
            + paragraphs.len().saturating_sub(1) as f64
                * f64::from(l.text_px(document::TextMetric::Paragraph));
        y += (l.exact(3) - height) * l.style.text_align[1] as f64 / 2.;
    }
    y
}
fn stroke_outset(include: bool, l: &Layer) -> f64 {
    if include && l.stroke {
        l.stroke_outset()
    } else {
        0.
    }
}

fn flow_lines(ls: &[Layer], f: &Layer, children: &[usize]) -> Vec<Vec<usize>> {
    let main = f.flow_axes([0, 1])[0];
    let [top, right, bottom, left] = f.style.padding_edges();
    let pad = [left + right, top + bottom];
    let gap = f.gaps_xy()[main];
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
    if axis == f.flow_axes([0, 1])[0] {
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
    let alignment = f.style.alignment_xy()[cross];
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

// Frame-local units. A negative gap still has a drag handle but no empty area.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) struct Gap {
    pub center: [f64; 2],
    pub size: [f64; 2],
}
pub(crate) fn gap_marks(ls: &[Layer], i: usize, children: &[usize]) -> [Vec<Gap>; 2] {
    let f = &ls[i];
    let mut marks = [Vec::new(), Vec::new()];
    if !f.style.container {
        return marks;
    }
    let [top, right, bottom, left] = f.style.padding_edges();
    let origin = [left as f64, top as f64];
    let space = [
        (f.exact(2) - origin[0] - right as f64).max(1.),
        (f.exact(3) - origin[1] - bottom as f64).max(1.),
    ];
    let mut push = |a: usize, start: f64, width: f64, lo: f64, len: f64| {
        let mut center = [0.; 2];
        let mut size = [0.; 2];
        center[a] = start + width / 2.;
        center[1 - a] = lo + len / 2.;
        size[a] = width.max(0.);
        size[1 - a] = len;
        marks[a].push(Gap { center, size });
    };
    if f.flow == 3 {
        let Grid { slots, edges } = grid(ls, i, children);
        let gaps = [f.gap as f64, f.style.gap_y as f64];
        for a in 0..2 {
            let b = 1 - a;
            for &(_, pos, span) in &slots {
                let end = (pos[a] + span[a]) as usize;
                if end + 1 >= edges[a].len() {
                    continue;
                }
                let from = edges[b][pos[b] as usize];
                let to = edges[b][(pos[b] + span[b]) as usize] - gaps[b];
                push(
                    a,
                    origin[a] + edges[a][end] - gaps[a],
                    gaps[a],
                    origin[b] + from,
                    to - from,
                );
            }
        }
        return marks;
    }
    let [main, cross] = f.flow_axes([0, 1]);
    let lines = flow_lines(ls, f, children);
    let bands = measure_bands(ls, f, &lines, cross, space[cross]);
    let mut offset = origin[cross] + bands.offset;
    for (k, line) in lines.iter().enumerate() {
        let breadth = if lines.len() == 1 {
            space[cross]
        } else {
            bands.heights[k].0
        };
        if !f.auto_gap() {
            for pair in line.windows(2) {
                let child = &ls[pair[0]];
                let end = child.exact(main) - f.exact(main)
                    + child.exact(main + 2)
                    + stroke_outset(f.style.include_strokes, child);
                push(main, end, f.gap as f64, offset, breadth);
            }
        }
        offset += breadth;
        if k + 1 < lines.len() {
            push(
                cross,
                offset,
                f.style.gap_y as f64,
                origin[main],
                space[main],
            );
            offset += f.style.gap_y as f64;
        }
    }
    marks
}
#[cfg(test)]
pub(crate) fn gap_centers(ls: &[Layer], i: usize, children: &[usize]) -> [Option<[f64; 2]>; 2] {
    gap_marks(ls, i, children).map(|ms| ms.first().map(|m| m.center))
}

pub(super) fn flow(ls: &mut [Layer], i: usize, children: &[usize], place: bool) {
    if ls[i].flow == 3 {
        return spanning_grid(ls, i, children, place);
    }
    let f = &ls[i];
    let [main, cross] = f.flow_axes([0, 1]);
    let baseline = f.flow == 2 && f.style.text_baseline;
    let include = f.style.include_strokes;
    let outset = |l: &Layer| stroke_outset(include, l);
    let [top, right, bottom, left] = f.style.padding_edges();
    let pad = [left + right, top + bottom];
    let distribute = f.auto_gap();
    let [gap, between] = f.flow_axes(f.gaps_xy());

    let mode = f.style.sizing;
    let align = f.style.alignment_xy().map(|v| v as i32);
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
