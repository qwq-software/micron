//! Viewport broad phase. Bits always refer to paint positions, not layer IDs.
use super::SceneBox;
use std::rc::Rc;

pub(super) const RUN: usize = u64::BITS as usize;
const BINS: usize = 16;
type Rect = [f32; 4];

#[derive(PartialEq, Default)]
struct Axis {
    start: [u64; BINS],
    end: [u64; BINS],
    origin: f32,
    scale: f32,
}
impl Axis {
    fn bin(&self, value: f32) -> usize {
        (((value - self.origin) * self.scale) as usize).min(BINS - 1)
    }
    fn new(boxes: &[Rect], bounds: Rect, axis: usize) -> Self {
        let mut index = Self {
            origin: bounds[axis],
            scale: BINS as f32 / (bounds[axis + 2] - bounds[axis]).max(1.),
            ..Self::default()
        };
        for (i, b) in boxes.iter().enumerate() {
            let lo = index.bin(b[axis]);
            let hi = index.bin(b[axis + 2]);
            index.start[lo] |= 1u64 << i;
            index.end[hi] |= 1u64 << i;
        }
        for i in 1..BINS {
            index.start[i] |= index.start[i - 1];
            index.end[BINS - 1 - i] |= index.end[BINS - i];
        }
        index
    }
    fn candidates(&self, min: f32, max: f32) -> u64 {
        self.start[self.bin(max)] & self.end[self.bin(min)]
    }
}

pub(super) struct PaintRun {
    // Cache only geometry. Pins and animation are composited on every query.
    tiles: std::cell::RefCell<std::collections::VecDeque<(Rect, u64)>>,

    bounds: Rect,
    coverage: Box<[Rect]>,
    x: Axis,
    y: Axis,
    visible: u64,
    animated: u64,
}
impl PaintRun {
    fn new(chunk: &[SceneBox]) -> Self {
        let mut bounds = chunk[0].coverage;
        let (mut visible, mut animated) = (0, 0);
        for (i, v) in chunk.iter().enumerate() {
            let b = v.coverage;
            bounds = [
                bounds[0].min(b[0]),
                bounds[1].min(b[1]),
                bounds[2].max(b[2]),
                bounds[3].max(b[3]),
            ];
            visible |= u64::from(v.visible) << i;
            animated |= u64::from(v.animated) << i;
        }
        let coverage: Box<[Rect]> = chunk.iter().map(|v| v.coverage).collect();
        Self {
            tiles: Default::default(),
            bounds,
            x: Axis::new(&coverage, bounds, 0),
            y: Axis::new(&coverage, bounds, 1),
            coverage,
            visible,
            animated,
        }
    }
    fn matches(&self, chunk: &[SceneBox]) -> bool {
        self.coverage.len() == chunk.len()
            && chunk.iter().enumerate().all(|(i, v)| {
                v.coverage == self.coverage[i]
                    && v.visible == (self.visible & (1u64 << i) != 0)
                    && v.animated == (self.animated & (1u64 << i) != 0)
            })
    }
    fn inside(&self, v: Rect, hidden: bool) -> u64 {
        let b = self.bounds;
        let overlaps = |r: Rect| r[0] < v[2] && r[2] > v[0] && r[1] < v[3] && r[3] > v[1];
        if !overlaps(b) {
            return 0;
        }
        let allowed = if hidden {
            u64::MAX >> (RUN - self.coverage.len())
        } else {
            self.visible
        };
        if v[0] <= b[0] && v[1] <= b[1] && v[2] >= b[2] && v[3] >= b[3] {
            return allowed;
        }
        let mut tiles = self.tiles.borrow_mut();
        if let Some((_, mask)) = tiles.iter().find(|(r, _)| *r == v) {
            return *mask & allowed;
        }
        let mut candidates = self.x.candidates(v[0], v[2]) & self.y.candidates(v[1], v[3]);
        let mut hits = 0;
        while candidates != 0 {
            let bit = candidates.trailing_zeros() as usize;
            if overlaps(self.coverage[bit]) {
                hits |= 1u64 << bit;
            }
            candidates &= candidates - 1;
        }
        if tiles.len() == 4 {
            tiles.pop_front();
        }
        tiles.push_back((v, hits));
        hits & allowed
    }
}

// Only the previous generation is retained. Layer identity is read from the
// current scene, so swapping two equal-sized layers never returns stale IDs.
pub(super) fn refresh(scene: &[SceneBox], previous: &[Rc<PaintRun>]) -> Vec<Rc<PaintRun>> {
    scene
        .chunks(RUN)
        .enumerate()
        .map(|(i, chunk)| {
            previous
                .get(i)
                .filter(|old| old.matches(chunk))
                .cloned()
                .unwrap_or_else(|| Rc::new(PaintRun::new(chunk)))
        })
        .collect()
}

// Consecutive runs tend to belong to the same frame. Reject entire blocks
// before touching the individual run allocations on camera tile changes.
const BLOCK: usize = 16;
pub(super) struct Index {
    runs: Vec<Rc<PaintRun>>,
    bounds: Vec<Rect>,
}
impl Index {
    // Masks use paint-order bits, so unioning the translated source with
    // the camera preserves stacking and never mounts a second copy.
    pub(super) fn pin_intersections(
        &self,
        pins: &mut [u64],
        selection: &[u64],
        viewport: Rect,
        hidden: bool,
    ) {
        for ((pin, &mask), run) in pins.iter_mut().zip(selection).zip(&self.runs) {
            if mask & !*pin != 0 {
                *pin |= mask & run.inside(viewport, hidden);
            }
        }
    }

    pub(super) fn refreshed(scene: &[SceneBox], old: Option<&Self>) -> Self {
        Self::new(refresh(scene, old.map_or(&[], |i| i.runs.as_slice())))
    }
    fn block(chunk: &[Rc<PaintRun>]) -> Rect {
        chunk.iter().skip(1).fold(chunk[0].bounds, |a, r| {
            let b = r.bounds;
            [
                a[0].min(b[0]),
                a[1].min(b[1]),
                a[2].max(b[2]),
                a[3].max(b[3]),
            ]
        })
    }
    pub fn new(runs: Vec<Rc<PaintRun>>) -> Self {
        let bounds = runs.chunks(BLOCK).map(Self::block).collect();
        Self { runs, bounds }
    }
    // Sorted, unique run indices. Refit each affected block once.
    pub(super) fn patch(&mut self, scene: &[SceneBox], dirty: &[usize]) {
        for &i in dirty {
            self.runs[i] = Rc::new(PaintRun::new(
                &scene[i * RUN..scene.len().min((i + 1) * RUN)],
            ));
        }
        for group in dirty.chunk_by(|a, b| a / BLOCK == b / BLOCK) {
            let k = group[0] / BLOCK;
            self.bounds[k] =
                Self::block(&self.runs[k * BLOCK..self.runs.len().min((k + 1) * BLOCK)]);
        }
    }
    #[cfg(test)]
    pub(super) fn run(&self, i: usize) -> Rc<PaintRun> {
        self.runs[i].clone()
    }
}
pub(super) fn in_view(
    scene: &[SceneBox],
    index: &Index,
    viewport: Rect,
    pins: &[u64],
    sampling: bool,
    hidden: bool,
) -> Vec<usize> {
    let mut ids = Vec::new();
    for (block, b) in index.bounds.iter().enumerate() {
        let first = block * BLOCK;
        let last = (first + BLOCK).min(index.runs.len());
        if !sampling
            && (b[0] >= viewport[2]
                || b[1] >= viewport[3]
                || b[2] <= viewport[0]
                || b[3] <= viewport[1])
            && pins
                .get(first..)
                .is_none_or(|bits| bits.iter().take(BLOCK).all(|v| *v == 0))
        {
            continue;
        }
        for (j, run) in index.runs[first..last].iter().enumerate() {
            let i = first + j;
            let mut keep = pins.get(i).copied().unwrap_or_default() | run.inside(viewport, hidden);
            if sampling {
                keep |= run.animated;
            }
            if keep == u64::MAX {
                ids.extend(
                    scene[i * RUN..(i * RUN + RUN).min(scene.len())]
                        .iter()
                        .map(|v| v.id),
                );
                continue;
            }
            while keep != 0 {
                let bit = keep.trailing_zeros() as usize;
                if let Some(v) = scene.get(i * RUN + bit) {
                    ids.push(v.id);
                }
                keep &= keep - 1;
            }
        }
    }
    ids
}

#[cfg(test)]
mod tests {
    use super::super::{Layer, scene_boxes};
    use super::*;
    #[test]
    fn cached_runs_invalidate_only_affected_coverage() {
        let mut layers = vec![Layer::new("tile", 0); RUN * 2 + 1];
        for (i, l) in layers.iter_mut().enumerate() {
            l.x = (i as i32 % 11 - 5) * 551;
            l.y = (i as i32 % 7 - 3) * 385;
        }
        let order: Vec<_> = (0..layers.len()).rev().collect();
        let mut scene = scene_boxes(&layers, &order);
        let initial = refresh(&scene, &[]);
        scene[RUN].visible = false;
        scene[RUN + 1].animated = true;
        scene[RUN + 2].coverage = [-10000., -30., 10000., 30.];
        let index = refresh(&scene, &initial);
        assert!(Rc::ptr_eq(&index[0], &initial[0]));
        assert!(!Rc::ptr_eq(&index[1], &initial[1]));
        assert!(Rc::ptr_eq(&index[2], &initial[2]));
        let index = Index::new(index);
        for x in (-4000..4000).step_by(49) {
            let x = x as f32;
            for hidden in [true, false] {
                let v = [x, -450., x + 500., 760.];
                let exact: Vec<_> = scene
                    .iter()
                    .enumerate()
                    .filter(|(i, s)| {
                        let b = s.coverage;
                        *i == 63
                            || s.animated
                            || ((hidden || s.visible)
                                && b[0] < v[2]
                                && b[2] > v[0]
                                && b[1] < v[3]
                                && b[3] > v[1])
                    })
                    .map(|(_, s)| s.id)
                    .collect();
                assert_eq!(in_view(&scene, &index, v, &[1 << 63], true, hidden), exact);
            }
        }
    }
}

#[test]
fn offscreen_blocks_preserve_pins_and_animation() {
    use super::{Layer, scene_boxes};
    let n = BLOCK * RUN;
    let mut ls = vec![Layer::new("Item", 0); n + 1];
    for l in &mut ls[..n] {
        l.x = 10000;
    }
    let mut scene = scene_boxes(&ls, &(0..=n).collect::<Vec<_>>());
    scene[11].animated = true;
    let index = Index::new(refresh(&scene, &[]));
    let view = [0., 0., 300., 300.];
    assert_eq!(in_view(&scene, &index, view, &[], false, false), [n]);
    assert_eq!(in_view(&scene, &index, view, &[4], false, false), [2, n]);
    assert_eq!(in_view(&scene, &index, view, &[4], true, false), [2, 11, n]);
}
