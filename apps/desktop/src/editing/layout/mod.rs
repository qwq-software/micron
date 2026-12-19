mod fit;
pub(crate) use fit::{view_bounds, world_edges};
use micron_document::resize::resize_exact;
pub(crate) use micron_document::resize::{set_dimension, set_limit};

#[derive(Clone, Copy, Default)]
pub(crate) struct CanvasVisibility {
    pub ignore_clips: bool,
    pub include_hidden: bool,
}

// World-space storage keeps rendering and export compatible. Only the layout
// pass and inspector cross the boundary between parent and world coordinates.
use crate::*;

use self::Size::*;
pub use crate::document::Size;

pub(crate) trait LayerLayout {
    fn set_padding_edges(&mut self, edges: [i32; 4]);
    fn auto_gap(&self) -> bool;
    fn set_auto_gap(&mut self, enabled: bool);
    fn leading(&self) -> i32;
    fn family(&self) -> &'static str;
    fn weight(&self) -> i32;
    fn set_weight(&mut self, n: i32);
    fn measurer(&self) -> impl Fn(&str) -> i32;
    fn paragraphs<'a>(&self, name: &'a str) -> Vec<Vec<&'a str>>;
    fn measure_label(&mut self);
}
impl LayerLayout for Layer {
    fn set_padding_edges(&mut self, edges: [i32; 4]) {
        let edges = edges.map(|v| v.clamp(0, 10000));
        self.style.padding = edges[0];
        self.style.insets = (edges != [edges[0]; 4]).then_some(edges);
    }
    fn auto_gap(&self) -> bool {
        matches!(self.flow, 1 | 2)
            && self.style.distribute
            && self.style.sizing[usize::from(self.flow == 1)] != Hug
    }
    fn set_auto_gap(&mut self, enabled: bool) {
        let axis = usize::from(self.flow == 1);
        self.style.distribute = enabled && matches!(self.flow, 1 | 2);
        if self.style.distribute && self.style.sizing[axis] == Hug {
            self.style.sizing[axis] = Fixed;
        }
    }
    fn leading(&self) -> i32 {
        if self.style.line_height > 0 {
            self.style.line_height
        } else {
            (self.font_size * 6 + 4) / 5
        }
    }
    fn family(&self) -> &'static str {
        FONTS[self.style.family]
    }
    fn weight(&self) -> i32 {
        if self.style.font_weight > 0 {
            self.style.font_weight
        } else if self.bold {
            700
        } else {
            400
        }
    }
    fn set_weight(&mut self, n: i32) {
        self.style.font_weight = n.clamp(1, 1000);
        self.bold = self.style.font_weight >= 600;
    }
    fn measurer(&self) -> impl Fn(&str) -> i32 {
        let font = format!("{} {}px {}", self.weight(), self.font_size, self.family());
        // Wrapping probes many overlapping prefixes. Resolve overlapping styles
        // once and keep UTF-8 byte boundaries for binary searches in this pass.
        let spans: Vec<_> = if self.style.runs.is_empty() {
            vec![]
        } else {
            let mut end = 0;
            advanced::segments(self, &self.content)
                .into_iter()
                .map(|(part, run)| {
                    end += part.len();
                    (
                        end,
                        run.map(|r| {
                            format!("{} {}px {}", r.weight, self.font_size, FONTS[r.family])
                        }),
                    )
                })
                .collect()
        };
        move |s: &str| {
            let tracking = if self.style.tracking == 0 {
                0.
            } else {
                s.graphemes(true).count().saturating_sub(1) as f32 * self.style.tracking as f32
            };
            let offset = (s.as_ptr() as usize).wrapping_sub(self.content.as_ptr() as usize);
            let width = if spans.is_empty() || offset.saturating_add(s.len()) > self.content.len() {
                measure_text(&font, s).0
            } else {
                let mut start = 0;
                let mut width = 0.;
                for (end, style) in &spans[spans.partition_point(|(end, _)| *end <= offset)..] {
                    let stop = (*end - offset).min(s.len());
                    width += measure_text(style.as_ref().unwrap_or(&font), &s[start..stop]).0;
                    if stop == s.len() {
                        break;
                    }
                    start = stop;
                }
                width
            };
            (width + tracking).ceil().max(1.) as i32
        }
    }
    fn paragraphs<'a>(&self, name: &'a str) -> Vec<Vec<&'a str>> {
        let mut remaining = if self.style.max_lines == 0 {
            usize::MAX
        } else {
            self.style.max_lines
        };
        let mut paragraphs = Vec::new();
        let measure = std::cell::LazyCell::new(|| self.measurer());
        for p in name.split('\n') {
            if remaining == 0 {
                break;
            }
            let lines = if self.kind != 4
                || (self.style.sizing[0] == Hug && self.style.maximum[0] == 0 && self.w < 100000)
            {
                vec![p]
            } else {
                wrap(p, self.w, remaining, &*measure)
            };
            remaining -= lines.len();
            paragraphs.push(lines);
        }
        paragraphs
    }
    fn measure_label(&mut self) {
        if self.style.sizing[0] == Hug {
            let width = self
                .content
                .split('\n')
                .map(self.measurer())
                .max()
                .unwrap_or(1);
            self.resize_axis(0, width);
        }
        if self.style.sizing[1] == Hug {
            let paragraphs = self.paragraphs(&self.content);
            let lines = paragraphs.iter().map(Vec::len).sum::<usize>() as i32;
            let extra = self
                .style
                .paragraph
                .saturating_mul(paragraphs.len() as i32 - 1);
            self.resize_axis(
                1,
                self.leading().saturating_mul(lines).saturating_add(extra),
            );
        }
    }
}

pub use crate::document::FONTS;
use unicode_segmentation::UnicodeSegmentation;

// Prefer Unicode line breaks. An overlong token may break only between
// grapheme clusters, keeping combining marks and emoji sequences together.
fn wrap(s: &str, width: i32, limit: usize, measure: impl Fn(&str) -> i32) -> Vec<&str> {
    if s.is_empty() || measure(s) <= width {
        return vec![s];
    }
    let breaks: Vec<_> = unicode_linebreak::linebreaks(s).map(|(i, _)| i).collect();
    let mut ends: Vec<_> = s.grapheme_indices(true).map(|(i, _)| i).collect();
    ends.push(s.len());
    let mut rows = vec![];
    let mut start = 0;
    let last = ends.len() - 1;
    while start < last && rows.len() < limit {
        let fits = |n: usize| measure(s[ends[start]..ends[n]].trim_end()) <= width;
        let mut low = start + 1;
        let mut high = (low + 1).min(last);
        while high < last && fits(high) {
            low = high;
            high = (start + 2 * (high - start)).min(last);
        }
        while low < high {
            let mid = (low + high).div_ceil(2);
            if fits(mid) { low = mid } else { high = mid - 1 }
        }
        let k = breaks.partition_point(|&b| b <= ends[low]);
        if k > 0
            && breaks[k - 1] > ends[start]
            && let Ok(n) = ends.binary_search(&breaks[k - 1])
        {
            low = n
        }
        rows.push(s[ends[start]..ends[low]].trim_end());
        start = low;
    }
    rows
}

// Only infer a grid when every cell can be reproduced without moving a layer.
// A partial last row, unequal spacing or a span is not a regular matrix.
pub(crate) fn regular_grid(ls: &[Layer], ids: &[usize]) -> Option<(usize, i32, i32)> {
    let mut cells: Vec<_> = ids
        .iter()
        .map(|&j| &ls[j])
        .filter(|l| l.visible && !l.style.absolute)
        .collect();
    if cells.len() < 4 {
        return None;
    }
    cells.sort_by_key(|l| (l.y, l.x));
    let first = cells[0];
    let cols = cells.iter().take_while(|l| l.y == first.y).count();
    if !(2..=128).contains(&cols) || cols == cells.len() || !cells.len().is_multiple_of(cols) {
        return None;
    }
    let dx = cells[1].x - first.x;
    let dy = cells[cols].y - first.y;
    let gx = dx - first.w;
    let gy = dy - first.h;
    if !(0..=10000).contains(&gx) || !(0..=10000).contains(&gy) {
        return None;
    }
    cells
        .iter()
        .enumerate()
        .all(|(k, l)| {
            l.style.span == [1, 1]
                && !l.style.sizing.contains(&Fill)
                && l.exact(2) == first.w as f64
                && l.exact(3) == first.h as f64
                && l.exact(0) == first.x as f64 + (k % cols) as f64 * dx as f64
                && l.exact(1) == first.y as f64 + (k / cols) as f64 * dy as f64
        })
        .then_some((cols, gx, gy))
}

pub(crate) struct GridPlan {
    tracks: [Vec<i32>; 2],
    pub gap: [i32; 2],
    spans: Vec<(usize, [usize; 2])>,
}
// Recover only tracks whose edges are witnessed by actual children. Simulate
// row-major placement so gaps or overlaps cannot silently reorder the design.
pub(crate) fn irregular_grid(ls: &[Layer], ids: &[usize]) -> Option<GridPlan> {
    let mut cells: Vec<_> = ids
        .iter()
        .copied()
        .filter(|&j| ls[j].visible && !ls[j].style.absolute)
        .collect();
    if cells.len() < 3
        || cells.iter().any(|&j| {
            ls[j].style.span != [1, 1]
                || ls[j].style.sizing.contains(&Fill)
                || (0..4).any(|a| ls[j].exact(a).fract() != 0.)
        })
    {
        return None;
    }
    cells.sort_by_key(|&j| (ls[j].y, ls[j].x));
    let mut tracks = [vec![], vec![]];
    let mut gap = [0; 2];
    let mut positions = vec![[0; 2]; cells.len()];
    let mut spans = vec![[1; 2]; cells.len()];
    for a in 0..2 {
        let start = |j: usize| ls[j].exact(a) as i32;
        let end = |j: usize| start(j) + ls[j].dim(a);
        let mut starts: Vec<_> = cells.iter().map(|&j| start(j)).collect();
        starts.sort_unstable();
        starts.dedup();
        if !(2..=128).contains(&starts.len()) {
            return None;
        }
        let last = cells.iter().map(|&j| end(j)).max()?;
        let mut gutter = None;
        for (n, &j) in cells.iter().enumerate() {
            let k = starts.binary_search(&start(j)).ok()?;
            let stop = starts.partition_point(|&p| p < end(j));
            if !(1..=64).contains(&(stop - k)) {
                return None;
            }
            if stop == starts.len() {
                if end(j) != last {
                    return None;
                }
            } else {
                let g = starts[stop] - end(j);
                if g > 10000 || gutter.replace(g).is_some_and(|old| old != g) {
                    return None;
                }
            }
            positions[n][a] = k;
            spans[n][a] = stop - k;
        }
        gap[a] = gutter?;
        for (k, &p) in starts.iter().enumerate() {
            let size = starts.get(k + 1).map_or(last, |next| next - gap[a]) - p;
            if !(1..=10000).contains(&size) {
                return None;
            }
            tracks[a].push(size);
        }
    }
    let cols = tracks[0].len();
    let mut occupied = vec![false; cols * tracks[1].len()];
    let mut cursor = 0;
    for ([x, y], [w, h]) in positions.into_iter().zip(spans.iter().copied()) {
        while occupied.get(cursor) == Some(&true) {
            cursor += 1
        }
        if cursor != y * cols + x {
            return None;
        }
        for row in y..y + h {
            for col in x..x + w {
                if std::mem::replace(&mut occupied[row * cols + col], true) {
                    return None;
                }
            }
        }
    }
    Some(GridPlan {
        tracks,
        gap,
        spans: cells.into_iter().zip(spans).collect(),
    })
}
#[test]
fn recover_span_and_unequal_columns_without_guessing_holes() {
    let mut ls = vec![Layer::new("cell", 0); 4];
    for (l, (x, y, w)) in ls
        .iter_mut()
        .zip([(0, 0, 108), (0, 28, 40), (48, 28, 60), (0, 56, 40)])
    {
        l.x = x;
        l.y = y;
        l.w = w;
        l.h = 20;
    }
    let plan = irregular_grid(&ls, &[2, 0, 1, 3]).unwrap();
    assert_eq!(plan.tracks, [vec![40, 60], vec![20; 3]]);
    assert_eq!(plan.spans[0], (0, [2, 1]));
    assert_eq!(plan.gap, [8, 8]);
    ls[3].x = 48;
    ls[3].w = 60;
    assert!(irregular_grid(&ls, &[0, 1, 2, 3]).is_none());
}
pub(crate) fn flow_key(l: &Layer, main: usize) -> (i32, i32) {
    if main == 0 { (l.x, l.y) } else { (l.y, l.x) }
}

// Choose the anchor that moves the existing edges least inside their bounds.
fn cross_alignment(ls: &[Layer], children: &[usize], cross: usize) -> usize {
    let edges = children
        .iter()
        .map(|&j| &ls[j])
        .filter(|l| l.visible && !l.style.absolute)
        .map(|l| (l.exact(cross), l.exact(cross) + l.exact(cross + 2)));
    let (low, high) = edges
        .clone()
        .fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), (a, b)| {
            (lo.min(a), hi.max(b))
        });
    let mut error = [0.; 3];
    for (a, b) in edges {
        error[0] += a - low;
        error[1] += ((a - low) - (high - b)).abs() / 2.;
        error[2] += high - b;
    }
    let anchor = (0..3)
        .min_by(|&a, &b| error[a].total_cmp(&error[b]))
        .unwrap_or(0);
    anchor * if cross == 1 { 3 } else { 1 }
}

// Probe only the immediate layout on pointer release. Reuse actual placement
// so gaps, excluded layers, track spans and sibling limits match the solver.
pub(crate) fn drag_sizing(
    ls: &[Layer],
    children: &[usize],
    i: usize,
    before: [i32; 2],
) -> [Size; 2] {
    let l = &ls[i];
    let mut modes = l.style.sizing;
    let Some(p) = l.parent else { return modes };
    let parent = &ls[p];
    if !parent.style.container || l.style.absolute || !l.visible || l.locked {
        return modes;
    }
    let eligible = |a: usize| {
        before[a] != l.dim(a) && parent.style.sizing[a] != Hug && l.bounded(a, l.dim(a)) == l.dim(a)
    };
    if !eligible(0) && !eligible(1) {
        return modes;
    }
    let mut probe = vec![parent.clone()];
    let mut target = None;
    for &j in children {
        if ls[j].visible && !ls[j].style.absolute {
            if j == i {
                target = Some(probe.len())
            }
            probe.push(ls[j].clone());
        }
    }
    let Some(target) = target else { return modes };
    let ids: Vec<_> = (1..probe.len()).collect();
    for a in 0..2 {
        if eligible(a) {
            probe[target].style.sizing[a] = Fill;
            // A max-clamped child does not necessarily fill its slot.
            probe[target].style.maximum[a] = 0;
            probe[target].style.minimum[a] = 0;
        }
    }
    flow(&mut probe, 0, &ids, true);
    for (a, m) in modes.iter_mut().enumerate() {
        if eligible(a)
            && probe[target].dim(a) == l.dim(a)
            && probe[target].exact(a + 2) <= l.bounded(a, 100000) as f64
            && probe[target].exact(a + 2) >= l.bounded(a, 1) as f64
        {
            *m = Fill;
        }
    }
    modes
}

// Fill needs a flow parent. Preserve the resolved dimensions and leave Hug
// alone when a layer is pasted, unwrapped or taken out of flow.
pub(crate) fn normalize_child_sizing(l: &mut Layer, parent_is_flow: bool) {
    l.style.absolute &= parent_is_flow;
    if !parent_is_flow || l.style.absolute {
        for mode in &mut l.style.sizing {
            if *mode == Fill {
                *mode = Fixed;
            }
        }
    }
}

pub(crate) fn supports_sizing(ls: &[Layer], l: &Layer, mode: Size) -> bool {
    match mode {
        Fixed => true,
        Hug => l.style.container || l.kind == 4,
        Fill => !l.style.absolute && l.parent.is_some_and(|p| ls[p].style.container),
    }
}

impl Editor {
    pub fn set_sizing(self, ids: &[usize], a: usize, m: Size) {
        use std::collections::HashSet;
        let mut changed = HashSet::new();
        let mut fixed = HashSet::new();
        self.layers.with(|ls| {
            for &i in ids {
                let Some(l) = ls.get(i) else { continue };
                if l.locked || l.style.sizing[a] == m || !supports_sizing(ls, l, m) {
                    continue;
                }
                changed.insert(i);
                // Break circular sizing dependencies in favor of the new choice.
                if m == Fill
                    && let Some(parent) = l.parent
                    && ls[parent].style.sizing[a] == Hug
                {
                    fixed.insert(parent);
                }
            }
            if m == Hug && !changed.is_empty() {
                for (j, child) in ls.iter().enumerate() {
                    if !child.style.absolute
                        && child.style.sizing[a] == Fill
                        && child.parent.is_some_and(|p| changed.contains(&p))
                    {
                        fixed.insert(j);
                    }
                }
            }
        });
        if changed.is_empty() {
            return;
        }
        let mut affected: Vec<_> = changed.union(&fixed).copied().collect();
        affected.sort_unstable();
        self.checkpoint();
        self.motion.stop();
        self.modify_indexed(affected, |i, l| {
            let mode = if changed.contains(&i) { m } else { Fixed };
            if mode == Hug && a == usize::from(l.flow == 1) {
                l.style.distribute = false;
            }
            l.style.sizing[a] = mode;
        });
    }
    pub fn origin(self, i: usize) -> (i32, i32) {
        self.layers.with(|ls| {
            ls.get(i)
                .and_then(|l| l.parent)
                .and_then(|j| ls.get(j))
                .map_or((0, 0), |l| (l.x, l.y))
        })
    }
    pub fn frame_layout(self, i: usize, flow: usize, gap: i32) {
        self.checkpoint();
        self.apply_layout(i, flow, gap, None)
    }
    pub fn apply_layout(self, i: usize, flow: usize, gap: i32, padding: Option<[i32; 4]>) {
        let f = self.get(i);
        let mut children = self.children_of(i);
        if !f.style.container {
            self.layers
                .with(|ls| children.sort_by_key(|&j| flow_key(&ls[j], usize::from(flow != 2))));
        }
        let grid = if flow == 3 && !f.style.container && f.style.tracks.is_none() {
            self.layers.with(|ls| regular_grid(ls, &children))
        } else {
            None
        };
        let plan = (flow == 3 && grid.is_none() && !f.style.container && f.style.tracks.is_none())
            .then(|| self.layers.with(|ls| irregular_grid(ls, &children)))
            .flatten();
        let alignment = (!f.style.container && matches!(flow, 1 | 2)).then(|| {
            self.layers
                .with(|ls| cross_alignment(ls, &children, usize::from(flow == 2)))
        });
        self.layers.update(|ls| {
            for (rank, &j) in children.iter().enumerate() {
                let l = &mut ls[j];
                l.style.rank = rank;
                if flow == 0 {
                    l.style.absolute = false;
                    for mode in &mut l.style.sizing {
                        if *mode == Fill {
                            *mode = Fixed
                        }
                    }
                }
            }
            if let Some(plan) = &plan {
                for &(j, span) in &plan.spans {
                    ls[j].style.span = span;
                }
            }
            let l = &mut ls[i];
            if flow != 0 {
                l.is_group = false
            }
            if let Some(edges) = padding {
                l.set_padding_edges(edges);
            }
            if let Some(value) = alignment {
                l.style.alignment = value;
            }
            l.flow = flow;
            l.set_auto_gap(l.style.distribute);
            l.gap = if flow == 3 { gap.max(0) } else { gap };
            l.style.container = flow != 0;
            if flow == 0 {
                for mode in &mut l.style.sizing {
                    if *mode == Hug {
                        *mode = Fixed
                    }
                }
            }
            if let Some((cols, x, y)) = grid {
                l.style.columns = cols as i32;
                l.gap = x;
                l.style.gap_y = y;
                l.style.alignment = 0;
            }
            if let Some(plan) = plan {
                l.style.columns = plan.tracks[0].len() as i32;
                l.gap = plan.gap[0];
                l.style.gap_y = plan.gap[1];
                l.style.alignment = 0;
                l.style.tracks = Some(plan.tracks);
            }
            if flow == 3 && l.style.columns == 0 {
                l.style.columns = (children.len() as f32).sqrt().ceil().max(1.) as i32;
            }
        });
        self.sync_component(i, &f);
        self.relayout(None)
    }
    pub fn relayout(self, previous: Option<(usize, i32, i32)>) {
        self.relayout_many(previous.map(|(i, w, h)| (i, w as f64, h as f64)))
    }
    pub fn relayout_many(self, previous: impl IntoIterator<Item = (usize, f64, f64)>) {
        self.sync_tree();
        let ids = self.page_ids();
        // Imported and pasted keyframes can extend a shorter page.
        let last = self.layers.with(|ls| {
            ids.iter()
                .filter_map(|&j| ls[j].style.keys.last().map(|k| k.ms))
                .max()
                .unwrap_or_default()
        });
        if last > motion::duration(self) {
            self.backgrounds
                .update(|b| b[self.page.get()].duration_ms = (last + 999) / 1000 * 1000)
        }
        self.vars.with(|vars| {
            self.layers.update(|ls| {
                self.backgrounds
                    .with(|pages| variables::scoped_values(ls, vars, pages));
                solve(ls, &ids, previous)
            })
        })
    }
}

// Group and frame creation use the same transformed edges as canvas snapping.
pub(crate) fn fit_wrapper(frame: &mut Layer, ls: &[Layer], ids: &[usize]) -> bool {
    let Some(rect) = fit::extent(ids.iter().map(|&i| &ls[i])) else {
        return false;
    };
    set_wrapper_rect(frame, rect)
}

fn set_wrapper_rect(frame: &mut Layer, rect: [f64; 4]) -> bool {
    let [x, y, w, h] = rect.map(numeric::thousandths);
    if x.round().abs() >= 10_000_000.
        || y.round().abs() >= 10_000_000.
        || w > 100000.
        || h > 100000.
    {
        return false;
    }
    frame.x = x.round() as i32;
    frame.y = y.round() as i32;
    frame.w = (w.round() as i32).max(1);
    frame.h = (h.round() as i32).max(1);
    for (axis, value) in [x, y, w, h].into_iter().enumerate() {
        frame.set_fraction(axis, value);
    }
    true
}

pub(crate) fn solve(
    ls: &mut [Layer],
    ids: &[usize],
    previous: impl IntoIterator<Item = (usize, f64, f64)>,
) {
    let mut kids = vec![vec![]; ls.len()];
    let mut order = vec![];
    // Keep local offsets and extents fractional through every nesting level.
    let rect = |l: &Layer| std::array::from_fn::<_, 4, _>(|a| l.exact(a));
    let mut old = vec![[0.; 4]; ls.len()];
    for &i in ids {
        let l = &ls[i];
        old[i] = rect(l);
        if let Some(p) = l.parent {
            kids[p].push(i)
        } else {
            order.push(i)
        }
    }
    for (i, w, h) in previous {
        old[i][2] = w;
        old[i][3] = h;
    }
    let mut k = 0;
    let mut level_end = order.len();
    let mut depth = 0;
    while k < order.len() {
        let i = order[k];
        k += 1;
        kids[i].sort_by_key(|&j| ls[j].style.rank);
        order.extend_from_slice(&kids[i]);
        if k == level_end {
            depth += 1;
            level_end = order.len();
        }
    }
    // Intrinsic sizes travel up. Allocations travel down. Repeat when
    // a new width changes wrapping or the height of a nested Hug frame.
    // Allow deep alternating wrap/fill dependencies to settle while bounding
    // work for malformed or oscillating input.
    for _ in 0..(depth + 1).clamp(4, 32) {
        for &i in order.iter().rev() {
            // Group bounds follow child edits. Reset the baseline so recomputing
            // the group origin does not move its children a second time.
            if ls[i].is_group
                && !kids[i].is_empty()
                && (ls[i].exact(2), ls[i].exact(3)) == (old[i][2], old[i][3])
            {
                let bounds = fit::extent(kids[i].iter().map(|&j| &ls[j]));
                let group = &mut ls[i];
                if let Some(rect) = bounds {
                    set_wrapper_rect(group, rect);
                }
                old[i] = rect(group);
            }
            for axis in 0..2 {
                let l = &mut ls[i];
                let exact = l.exact(axis + 2);
                let min = l.bounded(axis, 1);
                let max = l.bounded(axis, 100000);
                if exact < min as f64 || exact > max as f64 {
                    let bound = if exact < min as f64 { min } else { max };
                    l.resize_axis(axis, bound);
                    l.style.subpixels[axis + 2] = (bound, 0);
                }
            }
            if ls[i].kind == 4 && ls[i].style.sizing.contains(&Hug) {
                ls[i].measure_label()
            }
            if ls[i].style.container {
                flow(ls, i, &kids[i], false)
            }
        }
        let mut changed = false;
        for &i in &order {
            if ls[i].style.container {
                flow(ls, i, &kids[i], true)
            }
            let before = old[i];
            let after = rect(&ls[i]);
            changed |= before[2..] != after[2..];
            old[i] = after;
            if before == after {
                continue;
            }
            for &j in &kids[i] {
                if ls[i].style.container && ls[j].visible && !ls[j].style.absolute {
                    continue;
                }
                let rules = if ls[i].is_group {
                    [4; 2]
                } else if ls[i].style.container && !ls[j].style.absolute {
                    [0; 2]
                } else {
                    ls[j].style.constraints
                };
                let child = &mut ls[j];
                let mut shift = [0.; 2];
                for a in 0..2 {
                    shift[a] = after[a] - before[a];
                    let delta = after[a + 2] - before[a + 2];
                    if delta == 0. {
                        continue;
                    }
                    let size = child.exact(a + 2);
                    match rules[a] {
                        1 => shift[a] += delta,
                        2 => shift[a] += delta / 2.,
                        3 => resize_exact(child, a, size + delta),
                        4 => {
                            let scale = after[a + 2] / before[a + 2].max(1.);
                            let local = child.exact(a) - before[a];
                            shift[a] += (local * scale).clamp(-9999999., 9999999.) - local;
                            resize_exact(child, a, size * scale);
                        }
                        _ => (),
                    }
                }
                child.translate_precise(shift[0], shift[1]);
            }
        }
        if !changed {
            break;
        }
    }
}

// Find the largest common Fill size within the budget after applying
// each sibling's limits, then distribute fractional pixels from the end.
mod arrange;
use arrange::flow;
pub(crate) use arrange::{gap_centers, reorder_lanes};
#[cfg(test)]
mod tests;
