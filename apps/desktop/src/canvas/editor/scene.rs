use super::*;

// Paint order guarantees parents precede their children. Propagate visibility and
// animation once, rather than walking the same ancestor chains for every bar/tile.
#[derive(PartialEq)]
struct SceneBox {
    id: usize,
    bounds: commands::Bounds,
    coverage: [f32; 4],
    visible: bool,
    animated: bool,
    keyed: bool,
}
// Keep the logical bounds for fit/scrollbars. Only culling needs the
// extra reach of strokes, stacked blurs and outer shadows.
fn paint_coverage(l: &Layer) -> [f32; 4] {
    let half_w = l.w as f32 * 0.5;
    let half_h = l.h as f32 * 0.5;
    let x = l.x as f32 + half_w;
    let y = l.y as f32 + half_h;
    let stroke = if l.stroke {
        l.style.stroke_width()
            * if l.closed_outline() {
                l.style.stroke_position as f32
            } else {
                1.
            }
            * 0.5
    } else {
        0.
    };
    let mut bleed = stroke;
    if l.shadow {
        let primary = l.style.effect_at(0);
        let mut shadow = 0_f32;
        for fx in primary
            .iter()
            .chain(&l.style.extra_effects)
            .filter(|f| !f.muted)
        {
            match fx.effect {
                1 if fx.strength > 0 => {
                    // A shadow can be rotated or reflected with its layer.
                    let offset = (fx.offset_x as f32).hypot(fx.offset_y as f32);
                    shadow = shadow.max(offset + fx.spread.max(0) as f32 + 3. * fx.blur as f32);
                }
                2 => bleed += 3. * fx.blur as f32,
                // Perspective can project far beyond a 2D bounding box.
                8 | 9 => return [f32::MIN, f32::MIN, f32::MAX, f32::MAX],
                _ => {}
            }
        }
        bleed += shadow;
    }
    let (sin, cos) = match l.angle.rem_euclid(180) {
        0 => (0., 1.),
        90 => (1., 0.),
        angle => {
            let (s, c) = (angle as f32).to_radians().sin_cos();
            (s.abs(), c.abs())
        }
    };
    let pad = 64. + bleed * (sin + cos);
    let dx = cos * half_w + sin * half_h + pad;
    let dy = sin * half_w + cos * half_h + pad;
    [x - dx, y - dy, x + dx, y + dy]
}

fn scene_box(id: usize, l: &Layer, (visible, keyed): (bool, bool)) -> SceneBox {
    let keyed = keyed || !l.style.keys.is_empty();
    SceneBox {
        id,
        coverage: paint_coverage(l),
        bounds: commands::Bounds {
            x: l.x,
            y: l.y,
            w: l.w,
            h: l.h,
        },
        visible: visible && l.visible,
        keyed,
        animated: keyed || l.repeat.is_some(),
    }
}
fn scene_boxes(layers: &[Layer], order: &[usize]) -> Vec<SceneBox> {
    let mut inherited = vec![(true, false); layers.len()];
    order
        .iter()
        .filter_map(|&id| {
            let l = layers.get(id)?;
            let state = l
                .parent
                .and_then(|p| inherited.get(p))
                .copied()
                .unwrap_or((true, false));
            let b = scene_box(id, l, state);
            inherited[id] = (b.visible, b.keyed);
            Some(b)
        })
        .collect()
}
fn scene_extent(scene: &[SceneBox], include_hidden: bool) -> Option<commands::Bounds> {
    scene
        .iter()
        .filter(|v| include_hidden || v.visible)
        .map(|v| v.bounds)
        .reduce(union)
}
fn union(a: commands::Bounds, b: commands::Bounds) -> commands::Bounds {
    let x = a.x.min(b.x);
    let y = a.y.min(b.y);
    commands::Bounds {
        x,
        y,
        w: (a.x + a.w).max(b.x + b.w) - x,
        h: (a.y + a.h).max(b.y + b.h) - y,
    }
}
#[test]
fn scene_ignores_paint_but_inherits_animation_and_visibility() {
    let mut ls = vec![
        Layer::new("child", 0),
        Layer::new("frame", 0),
        Layer::new("sibling", 0),
    ];
    ls[0].parent = Some(1);
    ls[0].x = 2000;
    ls[1].visible = false;
    let order = [1, 0, 2];
    let scene = scene_boxes(&ls, &order);
    assert_eq!(scene_extent(&scene, false).unwrap().w, 120);
    assert_eq!(scene_extent(&scene, true).unwrap().w, 2120);
    ls[0].opacity = 30;
    ls[1].name.clear();
    ls[2].fill = 42;
    assert!(scene == scene_boxes(&ls, &order));
    ls[1].visible = true;
    let k = <motion::Key as motion::Keyframe>::capture(&ls[1], 0);
    ls[1].style.keys.push(k);
    let scene = scene_boxes(&ls, &order);
    assert_eq!(scene_extent(&scene, false).unwrap().w, 2120);
    assert!(scene[1].animated && !scene[2].animated);
}

mod spatial;
use spatial::{RUN, in_view};
#[cfg(test)]
fn runs(scene: &[SceneBox]) -> spatial::Index {
    spatial::Index::new(spatial::refresh(scene, &[]))
}

// Convert contiguous subtree intervals into paint-order bits, independent
// of camera motion. Overlapping parent/child selections simply set bits twice.
fn pin_bits(len: usize, spans: impl Iterator<Item = (usize, usize)>) -> Vec<u64> {
    let mut words = vec![0u64; len.div_ceil(RUN)];
    for (mut lo, end) in spans {
        while lo < end {
            let bit = lo % RUN;
            let n = (end - lo).min(RUN - bit);
            words[lo / RUN] |= (u64::MAX >> (RUN - n)) << bit;
            lo += n;
        }
    }
    words
}
#[test]
fn translated_selection_only_pins_intersections_in_paint_order() {
    let mut ls = vec![Layer::new("tile", 0); RUN * 3];
    for (i, l) in ls.iter_mut().enumerate() {
        l.x = i as i32 * 1024;
        l.y = 0;
        l.w = 64;
        l.h = 64;
    }
    ls[65].visible = false;
    let scene = scene_boxes(&ls, &(0..ls.len()).collect::<Vec<_>>());
    let index = runs(&scene);
    let selected = pin_bits(ls.len(), std::iter::once((1, 66)));
    for hidden in [false, true] {
        let mut pins = pin_bits(ls.len(), std::iter::once((1, 2)));
        index.pin_intersections(&mut pins, &selected, [64512., 0., 68000., 100.], hidden);
        let result = in_view(&scene, &index, [0., 0., 100., 100.], &pins, false, hidden);
        let mut expected = vec![0, 1, 63, 64];
        if hidden {
            expected.push(65);
        }
        assert_eq!(result, expected);
    }
}

#[test]
fn pin_ranges_cross_word_boundaries() {
    assert_eq!(
        pin_bits(130, [(63, 129), (64, 65)].into_iter()),
        [1 << 63, u64::MAX, 1]
    );
}

#[test]
fn visual_overflow_does_not_change_scroll_bounds() {
    let mut l = Layer::new("card", 0);
    l.x = 420;
    l.y = 20;
    l.w = 40;
    l.h = 40;
    let visible = |l: &Layer| {
        let scene = scene_boxes(std::slice::from_ref(l), &[0]);
        assert_eq!(scene_extent(&scene, false).unwrap().w, 40);
        !in_view(
            &scene,
            &runs(&scene),
            [0., 0., 300., 300.],
            &[],
            false,
            false,
        )
        .is_empty()
    };
    assert!(!visible(&l));
    l.stroke = true;
    l.style.stroke_position = 2;
    l.style.weight = 140;
    assert!(visible(&l));
    l.stroke = false;
    l.shadow = true;
    l.style.effect = 0;
    let mut fx = document::Effect::new(1);
    fx.offset_x = -160;
    l.style.extra_effects.push(fx);
    assert!(visible(&l));
    l.style.extra_effects[0].muted = true;
    assert!(!visible(&l));
}

#[test]
fn distant_runs_keep_only_pins_and_playing_tracks_in_paint_order() {
    let mut ls = vec![Layer::new("item", 0); RUN + 3];
    for l in &mut ls {
        l.x = 5000;
    }
    let k = <motion::Key as motion::Keyframe>::capture(&ls[1], 0);
    ls[1].style.keys.push(k);
    let order: Vec<_> = (0..ls.len()).rev().collect();
    let scene = scene_boxes(&ls, &order);
    let pins = pin_bits(
        order.len(),
        order
            .iter()
            .enumerate()
            .filter(|(_, id)| matches!(**id, 0 | 3))
            .map(|(k, _)| (k, k + 1)),
    );
    let vp = [0., 0., 300., 300.];
    assert_eq!(
        in_view(&scene, &runs(&scene), vp, &pins, false, false),
        [3, 0]
    );
    assert_eq!(
        in_view(&scene, &runs(&scene), vp, &pins, true, false),
        [3, 1, 0]
    );
}

#[test]
fn culling_preserves_paint_order_hidden_mode_and_edit_pins() {
    let mut layers = vec![Layer::new("shape", 0); RUN + 2];
    for l in &mut layers[..RUN] {
        l.x = 5000;
    }
    layers[RUN].visible = false;
    let scene = scene_boxes(&layers, &(0..layers.len()).collect::<Vec<_>>());
    let index = runs(&scene);
    let vp = [0., 0., 300., 300.];
    assert_eq!(in_view(&scene, &index, vp, &[], false, false), [RUN + 1]);
    assert_eq!(
        in_view(&scene, &index, vp, &[1], false, true),
        [0, RUN, RUN + 1]
    );
}

use micron_document::document::{DirtyFlags, MutationImpact};
use std::{cell::RefCell, rc::Rc};
type Extents = [Option<commands::Bounds>; 2];
fn extents(boxes: &[SceneBox]) -> Extents {
    [scene_extent(boxes, false), scene_extent(boxes, true)]
}

struct PageScene {
    boxes: Vec<SceneBox>,
    index: spatial::Index,
    chunks: Vec<Extents>,
    extents: Extents,
}
impl PageScene {
    fn new(ls: &[Layer], ids: &[usize]) -> Self {
        let boxes = scene_boxes(ls, ids);
        let index = spatial::Index::refreshed(&boxes, None);
        let chunks = boxes.chunks(RUN).map(extents).collect::<Vec<_>>();
        let extents = Self::reduce(&chunks);
        Self {
            boxes,
            index,
            chunks,
            extents,
        }
    }
    fn reduce(chunks: &[Extents]) -> Extents {
        std::array::from_fn(|i| chunks.iter().filter_map(|c| c[i]).reduce(union))
    }
    fn patch(
        &mut self,
        page: usize,
        ls: &[Layer],
        idx: &tree::PageIndex,
        m: &MutationImpact,
        structural: bool,
    ) -> bool {
        let mut ranges = Vec::new();
        let ids = idx.pages.get(&page).map_or(&[][..], Vec::as_slice);
        let resized = ids.len() != self.boxes.len();
        if structural || resized {
            // Preserve unchanged paint positions across reorder, insertion and
            // deletion. A changed parent with the same position is handled below.
            let mut start = None;
            for (i, &id) in ids.iter().enumerate() {
                if self.boxes.get(i).is_none_or(|b| b.id != id) {
                    start.get_or_insert(i);
                } else if let Some(a) = start.take() {
                    ranges.push((a, i));
                }
            }
            if let Some(a) = start {
                ranges.push((a, ids.len()));
            }
            self.boxes.truncate(ids.len());
        }
        for n in &m.nodes {
            if !n
                .flags
                .intersects(DirtyFlags::COVERAGE | DirtyFlags::INHERITED)
            {
                continue;
            }
            if let Some((start, end)) = idx.span(page, n.id) {
                ranges.push((
                    start,
                    if n.flags.contains(DirtyFlags::INHERITED) {
                        end
                    } else {
                        start + 1
                    },
                ));
            }
        }
        ranges.sort_unstable();
        let mut dirty = Vec::new();
        let mut done = 0;
        for (a, b) in ranges {
            // DFS order repairs parents before children, including overlapping edits.
            for pos in done.max(a)..b {
                let id = ids[pos];
                let l = &ls[id];
                let parent = l
                    .parent
                    .and_then(|p| idx.span(page, p))
                    .filter(|&(i, _)| i < pos)
                    .map(|(i, _)| (self.boxes[i].visible, self.boxes[i].keyed))
                    .unwrap_or((true, false));
                let next = scene_box(id, l, parent);
                if pos == self.boxes.len() {
                    self.boxes.push(next);
                } else if self.boxes[pos] != next {
                    self.boxes[pos] = next;
                    let run = pos / RUN;
                    if dirty.last() != Some(&run) {
                        dirty.push(run);
                    }
                }
            }
            done = done.max(b);
        }
        if resized {
            // A shifted tail can change the number of runs. Reuse compatible
            // masks even when the IDs occupying those positions have changed.
            self.index = spatial::Index::refreshed(&self.boxes, Some(&self.index));
            self.chunks = self.boxes.chunks(RUN).map(extents).collect();
            self.extents = Self::reduce(&self.chunks);
            return true;
        }
        if dirty.is_empty() {
            return false;
        }
        self.index.patch(&self.boxes, &dirty);
        for &i in &dirty {
            self.chunks[i] = extents(&self.boxes[i * RUN..self.boxes.len().min((i + 1) * RUN)]);
        }
        self.extents = Self::reduce(&self.chunks);
        true
    }
}

// A live view, not a snapshot. The revision notifies subscribers even when
// the page keeps its allocation. History stores only document data.
#[derive(Clone)]
pub(super) struct SceneView {
    data: Rc<RefCell<PageScene>>,
    revision: u64,
}
impl PartialEq for SceneView {
    fn eq(&self, b: &Self) -> bool {
        self.revision == b.revision && Rc::ptr_eq(&self.data, &b.data)
    }
}
#[derive(Default)]
struct Pages {
    last: Option<(u64, [u64; 3])>,
    recent: Vec<(usize, SceneView)>,
}
impl Pages {
    fn view(
        &mut self,
        page: usize,
        ls: &[Layer],
        idx: &tree::PageIndex,
        m: &MutationImpact,
    ) -> SceneView {
        if let Some((serial, revs)) = self.last
            && serial != m.serial
        {
            if serial.wrapping_add(1) != m.serial {
                // A suspended consumer may have missed deltas.
                self.recent.clear();
            } else {
                let structural = m.order_changed || revs[..2] != m.revisions[..2];
                for (p, view) in &mut self.recent {
                    if view.data.borrow_mut().patch(*p, ls, idx, m, structural) {
                        view.revision = m.serial;
                    }
                }
            }
        }
        self.last = Some((m.serial, m.revisions));
        let view = if let Some(i) = self.recent.iter().position(|v| v.0 == page) {
            self.recent.remove(i).1
        } else {
            if self.recent.len() >= 4 {
                self.recent.remove(0);
            }
            let ids = idx.pages.get(&page).map_or(&[][..], Vec::as_slice);
            SceneView {
                data: Rc::new(RefCell::new(PageScene::new(ls, ids))),
                revision: m.serial,
            }
        };
        self.recent.push((page, view.clone()));
        view
    }
}
pub(super) fn page_scene(
    page: Signal<usize>,
    changes: ui::element::Memo<MutationImpact>,
    index: ui::element::Memo<tree::PageIndex>,
    layers: Signal<Vec<Layer>>,
) -> ui::element::Memo<SceneView> {
    let pages = ui::element::stored(Pages::default());
    computed(move || {
        let page = page.get();
        changes.with(|m| {
            index.with(|idx| {
                layers.with_untracked(|ls| pages.with(|cache| cache.view(page, ls, idx, m)))
            })
        })
    })
}

// Fitting a large library can put thousands of native view trees on screen
// at once. Only adjust the initial view, never a saved tab or an explicit Fit.
fn opening_pose(
    boxes: &[SceneBox],
    center: (f32, f32),
    zoom: f32,
    size: [f32; 2],
    hidden: bool,
    selection: Option<usize>,
) -> Option<((f32, f32), f32)> {
    const DENSE: usize = 2048;
    if boxes.len() <= DENSE {
        return None;
    }
    let count = |(x, y): (f32, f32), z: f32, limit: usize| {
        let [w, h] = size.map(|n| (n * 0.5 + 36.) / z);
        boxes
            .iter()
            .filter(|item| {
                let [l, t, r, b] = item.coverage;
                (hidden || item.visible) && r > x - w && b > y - h && l < x + w && t < y + h
            })
            .take(limit + 1)
            .count()
    };
    if count(center, zoom, DENSE) <= DENSE {
        return None;
    }
    // Anchor on real content even when the page centre falls in a gutter.
    let (_, focus) = boxes
        .iter()
        .filter(|item| hidden || item.visible)
        .map(|item| {
            let b = &item.bounds;
            (
                item.id,
                (b.x as f32 + b.w as f32 * 0.5, b.y as f32 + b.h as f32 * 0.5),
            )
        })
        .min_by_key(|&(id, (x, y))| {
            (
                Some(id) != selection,
                ((x - center.0).powi(2) + (y - center.1).powi(2)).to_bits(),
            )
        })?;
    let mut scale = zoom;
    // Overlapping artwork cannot be separated by zooming. Keep the overview
    // in that case and let the frame scheduler progressively mount it.
    let ceiling = zoom.max(2.);
    while scale < ceiling {
        scale = (scale * 2.).min(ceiling);
        if count(focus, scale, 640) <= 640 {
            return Some((focus, scale));
        }
    }
    None
}

impl Editor {
    pub(crate) fn fit_on_open(self) {
        self.fit(true);
        let [_, _, w, h] = self.canvas_viewport();
        let pose = self.scene.with(|scene| {
            opening_pose(
                &scene.data.borrow().boxes,
                self.camera.get(),
                self.zoom_factor(),
                [w, h],
                self.reveal_hidden(),
                self.selected.get(),
            )
        });
        if let Some((focus, zoom)) = pose {
            self.camera.set(focus);
            self.set_magnification(zoom);
        }
    }

    // Gesture queries share paint coverage and stacking order with the canvas,
    // independently of the native views already admitted by the mount budget.
    // The caller still performs exact rotated-edge, visibility and clip tests.
    pub(crate) fn nearby(self, rect: [f32; 4]) -> Vec<usize> {
        if self.stacking.with(Vec::len) < 256 {
            return self.page_ids();
        }
        self.scene.with(|view| {
            let data = view.data.borrow();
            in_view(&data.boxes, &data.index, rect, &[], false, true)
        })
    }
}

#[test]
fn text_updates_follow_layout_without_touching_unrelated_frames() {
    let runtime = ui::element::Runtime::default();
    let _guard = runtime.enter();
    let (owner, ()) = ui::element::create_root(|| {
        let ed = Editor::new(None);
        let mut doc = Document::blank();
        let mut frame = Layer::new("Frame", 0);
        frame.style.container = true;
        frame.flow = 1;
        let mut label = Layer::new("Label", 0);
        label.kind = 4;
        label.style.sizing = [layout::Size::Fixed; 2];
        let mut child = label.clone();
        child.parent = Some(0);
        doc.layers = vec![frame, child, label];
        doc.order = vec![0, 1, 2];
        ed.restore(doc);
        ed.relayout(None);
        for id in [1, 2] {
            ed.editing.set(Some(id));
            let mut expected = ed.layers.get();
            let value = "中文 Hello\nMicron";
            expected[id].override_fields(|l| l.content = value.into());
            layout::solve(&mut expected, &ed.page_ids(), []);
            gestures::change_text(ed, id, value);
            assert!(ed.layers.get() == expected);
            ed.editing.set(None);
            gestures::change_text(ed, id, "late event");
            assert_eq!(ed.get(id).content, value);
        }
    });
    owner.dispose();
}

#[test]
fn incremental_scene_matches_rebuild_after_overlapping_and_structural_edits() {
    let runtime = ui::element::Runtime::default();
    let _guard = runtime.enter();
    let (owner, ()) = ui::element::create_root(|| {
        let ed = Editor::new(None);
        let mut doc = Document::blank();
        doc.layers = vec![Layer::new("node", 0); 2 * RUN + 1];
        doc.order = (0..doc.layers.len()).collect();
        for l in &mut doc.layers[1..=RUN] {
            l.parent = Some(0);
        }
        ed.restore(doc);
        let scene = ed.scene;
        let verify = || {
            let live = scene.get();
            let data = live.data.borrow();
            let full = ed
                .stacking
                .with(|ids| ed.layers.with(|ls| PageScene::new(ls, ids)));
            assert!(data.boxes == full.boxes && data.extents == full.extents);
            for hidden in [false, true] {
                let v = [-50., -50., 300., 300.];
                assert_eq!(
                    in_view(&data.boxes, &data.index, v, &[], false, hidden),
                    in_view(&full.boxes, &full.index, v, &[], false, hidden)
                );
            }
        };
        verify();
        let before = scene.get().data.borrow().index.run(2);
        ed.layers.update(|ls| {
            ls[0].visible = false;
            ls[RUN].x = 9999;
        });
        verify();
        assert!(Rc::ptr_eq(&before, &scene.get().data.borrow().index.run(2)));
        ed.layers.update(|ls| ls[RUN].parent = None);
        verify();
        ed.order.update(|ids| ids.swap(RUN + 1, 2 * RUN));
        verify();
        ed.order.update(|ids| {
            ids.pop();
        });
        verify();
        ed.order.update(|ids| ids.push(RUN + 1));
        verify();
        ed.order.update(|ids| ids.clear());
        verify();
        ed.order.set((0..=2 * RUN).collect());
        verify();
        ed.layers.update(|ls| ls[0].visible = true);
        ed.changes.with(|_| ());
        ed.layers.update(|ls| ls[RUN].shadow = true);
        verify();
    });
    owner.dispose();
}

#[test]
fn scene_cache_reuses_pages_and_invalidates_after_history() {
    let runtime = ui::element::Runtime::default();
    let _guard = runtime.enter();
    let (owner, ()) = ui::element::create_root(|| {
        let ed = Editor::new(None);
        let mut doc = Document::blank();
        doc.pages.push("Two".into());
        doc.backgrounds.push(Default::default());
        doc.layers = vec![Layer::new("A", 0), Layer::new("B", 1)];
        doc.order = vec![0, 1];
        ed.restore(doc);
        let scene = ed.scene;
        let first = scene.get();
        ed.switch(1);
        assert_eq!(scene.get().data.borrow().boxes[0].id, 1);
        ed.switch(0);
        assert!(std::rc::Rc::ptr_eq(&first.data, &scene.get().data));
        ed.layers.update(|ls| {
            ls[0].fill ^= 1;
            ls[0].name.push('!');
        });
        assert!(first == scene.get());
        ed.layers.update(|ls| ls[1].x = 901);
        assert!(first == scene.get());
        ed.switch(1);
        assert_eq!(scene.get().data.borrow().boxes[0].bounds.x, 901);
        ed.switch(0);
        ed.checkpoint();
        ed.layers.update(|ls| ls[0].x = 123);
        assert_eq!(scene.get().data.borrow().boxes[0].bounds.x, 123);
        ed.history(false);
        assert_eq!(scene.get().data.borrow().boxes[0].bounds.x, 0);
        ed.history(true);
        assert_eq!(scene.get().data.borrow().boxes[0].bounds.x, 123);
    });
    owner.dispose();
}

mod camera;
mod mounts;
mod previews;
mod tiles;
// Keep scene coordinates immutable during a rigid page gesture. A resize
// maps each axis independently, including an anchored left or top edge.
#[derive(Clone, Copy, PartialEq)]
struct PageTransform {
    offset: (f32, f32),
    scale: (f32, f32),
}
impl PageTransform {
    const IDENTITY: Self = Self {
        offset: (0., 0.),
        scale: (1., 1.),
    };
    fn source(self, (x, y): (f32, f32), zoom: f32) -> ((f32, f32), f32) {
        // One conservative camera covers both axes of a non-uniform resize.
        (
            (
                (x - self.offset.0) / self.scale.0,
                (y - self.offset.1) / self.scale.1,
            ),
            zoom * self.scale.0.min(self.scale.1),
        )
    }
}

fn drag_space(ed: Editor) -> (Editor, ui::element::Memo<PageTransform>) {
    let shared = computed(move || {
        let resize = ed.multi_preview_active.get();
        (ed.dragging.get() || resize) && !ed.preview.get() && ed.editing.get().is_none()
          && !ed.motion.sampling() && ed.whole_page_move()
          // Unlike translation, resize leaves locked descendants in place.
          && (!resize || ed.stacking.with(|ids|ed.layers.with(|ls| ids.len()>512 && ids.iter().all(|&i| !ls[i].locked))))
    });
    let transform = computed(move || {
        if !shared.get() {
            return PageTransform::IDENTITY;
        }
        if let Some((from, to)) = ed.multi_preview.get() {
            let sx = to.w.max(1) as f32 / from.w.max(1) as f32;
            let sy = to.h.max(1) as f32 / from.h.max(1) as f32;
            return PageTransform {
                offset: (
                    to.x as f32 - from.x as f32 * sx,
                    to.y as f32 - from.y as f32 * sy,
                ),
                scale: (sx, sy),
            };
        }
        ed.drag.with(|d| PageTransform {
            offset: (gestures::pixels(d.x), gestures::pixels(d.y)),
            scale: (1., 1.),
        })
    });
    let layer_dragging = computed(move || ed.dragging.get() && !shared.get());
    let multi_preview_active = computed(move || ed.multi_preview_active.get() && !shared.get());
    (
        Editor {
            layer_dragging,
            multi_preview_active,
            ..ed
        },
        transform,
    )
}

pub fn canvas(ed: Editor) -> View {
    let (paint, transform) = drag_space(ed);
    // Native transforms follow every event. Spatial queries and admission
    // share one sample, even when the wheel crosses several tiles per frame.
    let pulse = signal(0u64);
    let moving = ed.camera_active;
    let sample = computed(move || {
        if moving.get()
            && ed.stacking.with(Vec::len) > 512
            && !ed.dragging.get()
            && !ed.preview.get()
        {
            pulse.get();
            (ed.camera.get_untracked(), ed.magnification.get_untracked())
        } else {
            // Query the pre-drag coordinates of the translated scene.
            transform.get().source(ed.camera.get(), ed.zoom_factor())
        }
    });
    let window = std::cell::Cell::new(camera::Window::default());
    let query = computed(move || {
        let [_, _, w, h] = ed.canvas_viewport();
        let mut state = window.get();
        // Keep neighbours through reversals. Only the smaller admission
        // window in mounts can create new native views on dense pages.
        let (center, zoom) = sample.get();
        let rect = state.query(center, zoom, [w, h]);
        window.set(state);
        rect
    });
    let origin = std::cell::Cell::new(None);
    let last_position = std::cell::Cell::new(None);
    let anchor = computed(move || {
        let pos = ed.camera.get();
        let base = ed.paint_zoom.get();
        // Retain the transform when a pan settles. Direct jumps (fit, page
        // changes, keyboard zoom) need a fresh native layout origin.
        let unchanged = last_position.replace(Some(pos)) == Some(pos);
        let a = if ed.camera_active.get() || unchanged {
            camera::anchor(origin.get(), pos, base)
        } else {
            pos
        };
        origin.set(Some(a));
        a
    });
    let scene = ed.scene;
    let extent =
        computed(move || scene.with(|s| s.data.borrow().extents[usize::from(ed.reveal_hidden())]));
    // Keep the actual handles mounted, not every descendant of a large
    // selected component. For a translation, query its source coordinates.
    let pins = computed(move || {
        if ed.stacking.with(Vec::len) < 128 || ed.preview.get() {
            return (Vec::new(), Vec::new());
        }
        let mut ids = ed.ids();
        ids.extend(ed.editing.get());
        ids.extend(ed.preview_root.get());
        if ids.is_empty() {
            return (Vec::new(), Vec::new());
        }
        ed.page_index.with(|idx| {
            let page = ed.page.get();
            let len = idx.pages.get(&page).map_or(0, Vec::len);
            let spans = ids.iter().filter_map(|&i| idx.span(page, i));
            let roots = pin_bits(len, spans.clone().map(|(a, _)| (a, a + 1)));
            (roots, pin_bits(len, spans))
        })
    });
    let drag_window = std::cell::Cell::new(camera::Window::default());
    let source = computed(move || {
        if !paint.layer_dragging.get() {
            return None;
        }
        let [_, _, w, h] = ed.canvas_viewport();
        let (x, y) = ed.camera.get();
        let delta = ed.drag.get();
        let mut state = drag_window.get();
        let rect = state.query(
            (x - gestures::pixels(delta.x), y - gestures::pixels(delta.y)),
            ed.zoom_factor(),
            [w, h],
        );
        drag_window.set(state);
        Some(rect)
    });
    let visible_ids = computed(move || {
        if ed.preview.get() {
            let Some(root) = ed.selected.get() else {
                return ed.page_ids();
            };
            return ed.branch_of(vec![root]);
        }
        // Switching tools does not change the visible scene. Only a
        // focused handoff can change which branch is shown in Dev Mode.
        if let Some(root) = ed.ui.inspect.focus.get()
            && ed.motion.mode.get() == 3
            && ed.layers.with(|ls| {
                ls.get(root)
                    .is_some_and(|l| l.page == ed.page.get() && l.handoff())
            })
        {
            return ed.branch_of(vec![root]);
        }
        // Variants and prototype tweens may move any object into view.
        if ed.stacking.with(Vec::len) < 128
            || ed.motion.tween_end.get() > 0
            || ed.motion.variants.with(|v| !v.is_empty())
        {
            return ed.page_ids();
        }
        let sampling = ed.motion.sampling();
        let viewport = query.get();
        scene.with(|s| {
            let s = s.data.borrow();
            pins.with(|(roots, branch)| {
                // Animation tracks and resize previews can move descendants
                // independently. Only live samples need offscreen animation targets.
                let retain_branch = !branch.is_empty()
                    && ((sampling && ed.motion.active())
                        || ed.preview_root.get().is_some()
                        || paint.multi_preview_active.get()
                        || ed.resize_preview.with(Option::is_some));
                let mut moving = Vec::new();
                let mask = if retain_branch {
                    branch
                } else if !branch.is_empty()
                    && let Some(rect) = source.get()
                {
                    moving.extend_from_slice(roots);
                    s.index
                        .pin_intersections(&mut moving, branch, rect, ed.reveal_hidden());
                    &moving
                } else {
                    roots
                };
                in_view(
                    &s.boxes,
                    &s.index,
                    viewport,
                    mask,
                    sampling,
                    ed.reveal_hidden(),
                )
            })
        })
    });

    let covered = signal(false);
    let (visible_ids, waiting) =
        mounts::scheduled(paint, visible_ids, scene, sample, moving, pulse, covered);
    // Keep the native editor in screen space, above the retained scene. Its
    // input, focus and IME range survive culling, rescaling and rebasing.
    let active = computed(move || {
        ed.editing
            .get()
            .filter(|id| visible_ids.with(|ids| ids.contains(id)))
    });
    let live = Editor {
        paint_zoom: ed.magnification,
        ..ed
    };
    let pointer = signal(None);
    let hint = computed(move || {
        if ed.ui.hand.get() || ed.preview.get() || !ed.popup.get().is_empty() {
            return None;
        }
        if let Some((_, op)) = ed.path_preview.get() {
            return Some(match op {
                micron_vector::Operation::Simplify(_) => glyph!("path-simplify"),
                _ => glyph!("path-offset"),
            });
        }
        if ed.vector.get().is_some() {
            return gestures::vector::tool_icon(ed.vector_tool.get());
        }
        None
    });
    // Panning and tool switches change the picking policy for the entire
    // scene. One parent update replaces a property update on every layer.
    let picking = move || {
        if ed.ui.hand.get()
            || (!ed.preview.get() && !matches!(ed.tool.get(), 0 | 19 | toolbar::COPY_COLORS))
        {
            PointerEvents::None
        } else {
            PointerEvents::Auto
        }
    };
    let pen_cursor = signal(None);
    let tip_position = signal(None::<(f32, f32)>);
    let viewport = signal((0f32, 0f32));
    view()
        .flex_1()
        .overflow_hidden()
        .on_layout(move |b: &ui::geometry::Bounds<ui::geometry::Points>| {
            ed.canvas_rect
                .set([b.origin.x.0, b.origin.y.0, b.size.width.0, b.size.height.0]);
            viewport.set((b.size.width.0, b.size.height.0))
        })
        .on_mouse_move(move |e: &MouseEvent| {
            if hint.get().is_some() {
                let [x, y, _, _] = ed.canvas_viewport();
                tip_position.set(Some((e.page_position.x.0 - x, e.page_position.y.0 - y)));
            }
            if !ed.others.with(Vec::is_empty)
                && !ed.dragging.get()
                && ed.marquee.with(Option::is_none)
                && ed.ui.resizing.with(Option::is_none)
            {
                let [x, y, w, h] = ed.canvas_viewport();
                pointer.set(Some((
                    e.page_position.x.0 - x - w / 2.,
                    e.page_position.y.0 - y - h / 2.,
                )));
            }
            if ed.ui.measure.get() != e.modifiers.alt {
                ed.ui.measure.set(e.modifiers.alt)
            }
        })
        .on_mouse_leave(move |_: &MouseEvent| {
            pen_cursor.set(None);
            tip_position.set(None);
            pointer.set(None);
            ed.ui.measure.set(false);
            ed.ui.hover.set(None);
        })
        .bg(move || {
            let mut b = ed.background();
            if let Some(preview) = ed.paint_preview.get()
                && let Some((color, opacity)) = preview.page_color()
                && ed.popup.get() == preview.popup
            {
                b.color = color;
                b.opacity = opacity;
            }
            rgb(b.on_white())
        })
        .on_pinch(move |e: &ui::element::PinchEvent| {
            ed.zoom_at(e.page_position.x.0, e.page_position.y.0, 1. + e.delta.0)
        })
        .on_wheel(move |e: &WheelEvent| {
            let d = e.delta.points(px(32.));
            if let Some(i) = ed.ui.crop.with(|crop| crop.as_ref().map(|c| c.0)) {
                let old = ed.layers.with(|ls| ls[i].style.crop_zoom);
                let zoom = (old as f32 * (-d.y.0 * 0.005).exp())
                    .round()
                    .clamp(100., 800.) as i32;
                if zoom != old {
                    ed.layers.update(|ls| ls[i].style.crop_zoom = zoom);
                }
                return;
            }
            if e.modifiers.ctrl || e.modifiers.cmd {
                ed.zoom_at(
                    e.page_position.x.0,
                    e.page_position.y.0,
                    (-d.y.0 * 0.0045).clamp(-0.5, 0.5).exp(),
                );
                return;
            }
            let ((cx, cy), z) = ed.gesture_pose();
            let delta = if e.modifiers.shift && d.x.0.abs() < 0.01 {
                [d.y.0 / z, 0.]
            } else {
                [d.x.0 / z, d.y.0 / z]
            };
            if ed.preview.get() && ed.slide_scroll.with(|s| s.enabled()) {
                ed.slide_scroll.update(|s| s.pan(delta));
                return;
            }
            ed.move_camera((cx + delta[0], cy + delta[1]), z);
        })
        .child(gestures::background(ed, pen_cursor))
        .child(
            view()
                .absolute()
                .left(relative(0.5))
                .top(relative(0.5))
                .child(
                    view()
                        .absolute()
                        .w(px(0.))
                        .h(px(0.))
                        .pointer_events(picking)
                        .translate_x(move || {
                            px((anchor.get().0 - ed.camera.get().0) * ed.zoom_factor())
                        })
                        .translate_y(move || {
                            px((anchor.get().1 - ed.camera.get().1) * ed.zoom_factor())
                        })
                        .child(
                            view()
                                .absolute()
                                .w(px(0.))
                                .h(px(0.))
                                .test_id("micron-retained-camera")
                                .scale(move || ed.zoom_factor() / ed.paint_zoom.get())
                                .child(
                                    view()
                                        .absolute()
                                        .translate_x(move || {
                                            px((transform.get().offset.0 - anchor.get().0)
                                                * ed.paint_zoom.get())
                                        })
                                        .translate_y(move || {
                                            px((transform.get().offset.1 - anchor.get().1)
                                                * ed.paint_zoom.get())
                                        })
                                        .child(
                                            view()
                                                .absolute()
                                                .w(px(0.))
                                                .h(px(0.))
                                                .pointer_events(PointerEvents::BoxNone)
                                                .test_id("micron-retained-camera")
                                                .scale_x(move || transform.get().scale.0)
                                                .scale_y(move || transform.get().scale.1)
                                                .child(mounts::paint(paint, visible_ids, active)),
                                        ),
                                ),
                        ),
                )
                .child(previews::overlay(ed, waiting, sample, covered))
                .child(dynamic(move || {
                    let Some(id) = active.get() else {
                        return view();
                    };
                    view()
                        .absolute()
                        .pointer_events(picking)
                        .left(move || px(-live.camera.get().0 * live.zoom_factor()))
                        .top(move || px(-live.camera.get().1 * live.zoom_factor()))
                        .child(clipped_object(
                            live,
                            id,
                            objects::signals::Signals::new(live),
                        ))
                }))
                .child(objects::focus_overlay(live, visible_ids, false))
                .child(objects::focus_overlay(live, visible_ids, true))
                .child(gestures::selection_box(ed))
                .child(gestures::guides(ed))
                .child(interaction::smart_handles(ed, pointer))
                .child(gestures::rubber_band(ed))
                .child(interaction::feedback(ed))
                .child(interaction::wires(ed))
                .child(drawing::pen_preview(ed, pen_cursor))
                .child(drawing::path_preview(ed)),
        )
        .child(options::grid(ed))
        .child(comments::pins(ed))
        .child(when(
            move || ed.path_preview.with(Option::is_some) && !ed.ui.hand.get(),
            move || gestures::vector::preview::surface(ed),
        ))
        .child(gestures::scrollbars(ed, extent, moving))
        .child(when(
            move || hint.get().is_some() && tip_position.with(Option::is_some),
            move || {
                center()
                    .absolute()
                    .pointer_events(PointerEvents::None)
                    .test_id("Tool indicator")
                    .left(move || px(tip_position.get().unwrap_or_default().0 + 11.))
                    .top(move || px(tip_position.get().unwrap_or_default().1 + 11.))
                    .w(px(18.))
                    .h(px(18.))
                    .rounded(px(4.))
                    .bg(rgb(PAPER))
                    .shadow_xs()
                    .child(dynamic(move || {
                        icon(hint.get().unwrap_or(glyph!("pointer")), 14., INK)
                    }))
            },
        ))
        .child(when(
            move || {
                ed.settings.chat.floating.get() && !ed.preview.get() && ed.popup.get().is_empty()
            },
            move || chat::floating(ed, viewport),
        ))
}

#[test]
#[ignore = "set MICRON_PERF_FIG to a local FIG fixture"]
fn fig_canvas_profile() {
    use std::time::Instant;
    let path = std::env::var_os("MICRON_PERF_FIG").unwrap();
    let bytes = std::fs::read(path).unwrap();
    let t = Instant::now();
    let mut doc = micron_fig::import(&bytes).unwrap();
    eprintln!(
        "PERF import {:?}, {} layers {} pages",
        t.elapsed(),
        doc.layers.len(),
        doc.pages.len()
    );
    let t = Instant::now();
    project::archive::prepare(&mut doc);
    let bytes = project::archive::encode(&doc).unwrap();
    eprintln!("PERF encode {:?}, {} bytes", t.elapsed(), bytes.len());
    let t = Instant::now();
    let decoded = project::decode_copy(&bytes).unwrap();
    eprintln!("PERF reopen {:?}", t.elapsed());
    let t = Instant::now();
    let warm = project::decode_copy(&bytes).unwrap();
    eprintln!("PERF warm reopen {:?}", t.elapsed());
    assert!(warm == decoded);
    drop(warm);
    assert_eq!(decoded.order, doc.order);
    assert_eq!(decoded.pages, doc.pages);
    assert!(
        decoded
            .layers
            .iter()
            .zip(&doc.layers)
            .all(|(a, b)| a.archive_id == b.archive_id && a.parent == b.parent && a.page == b.page)
    );
    let runtime = ui::element::Runtime::default();
    let _guard = runtime.enter();
    let (owner, ()) = ui::element::create_root(move || {
        let ed = Editor::new(None);
        let pages = doc.pages.len();
        let t = Instant::now();
        ed.restore(doc);
        ed.ui.versions.baseline(ed);
        eprintln!("PERF load {:?}", t.elapsed());
        let mut largest = (0, 0);
        for page in 0..pages {
            ed.switch(page);
            largest = largest.max((ed.stacking.with(Vec::len), page));
        }
        let t = Instant::now();
        for page in (0..pages).cycle().take(100) {
            ed.switch(page);
            std::hint::black_box(ed.stacking.with(Vec::len));
        }
        eprintln!("PERF 100 switches {:?}, largest {:?}", t.elapsed(), largest);
        ed.switch(largest.1);
        let boxes = ed
            .stacking
            .with(|order| ed.layers.with(|ls| scene_boxes(ls, order)));
        if boxes.is_empty() {
            return;
        }
        let index = runs(&boxes);
        // Replay identical camera samples with and without subtree pinning.
        let (first, end) = ed.page_index.with(|idx| {
            boxes
                .iter()
                .filter_map(|b| idx.span(largest.1, b.id))
                .max_by_key(|&(a, b)| b - a)
                .unwrap()
        });
        let branch = pin_bits(boxes.len(), std::iter::once((first, end)));
        let root = pin_bits(boxes.len(), std::iter::once((first, first + 1)));
        let b = boxes[(first + end) / 2].bounds;
        for size in [[1920., 1080.], [2560., 1440.], [3840., 2160.]] {
            let mut counts = [0; 2];
            let mut window = camera::Window::default();
            for frame in 0..120 {
                let pos = (b.x as f32 + frame as f32 * 16., b.y as f32);
                let r = window.query(pos, 1., size);
                for (i, mask) in [&branch, &root].into_iter().enumerate() {
                    counts[i] += in_view(&boxes, &index, r, mask, false, false).len();
                }
            }
            eprintln!(
                "PERF selected {} layers at {size:?}, mean mounted full={} culled={}",
                end - first,
                counts[0] / 120,
                counts[1] / 120
            );
        }

        let t = Instant::now();
        for i in 0..1000 {
            let x = boxes[boxes.len() / 2].bounds.x as f32 + (i % 100) as f32 * 20.;
            let y = boxes[boxes.len() / 2].bounds.y as f32;
            std::hint::black_box(in_view(
                &boxes,
                &index,
                [x, y, x + 1440., y + 900.],
                &[],
                false,
                false,
            ));
        }
        eprintln!("PERF 1000 viewport queries {:?}", t.elapsed());
        let b = boxes[boxes.len() / 2].bounds;
        for retained in [false, true] {
            let mut window = camera::Window::default();
            let mut last = None;
            let mut queries = 0;
            let t = Instant::now();
            for frame in 0..1200 {
                let a = frame as f32 * 0.01;
                let z = 2f32.powf(2. * a.sin());
                let pos = (b.x as f32 + 1400. * a.cos(), b.y as f32 + 750. * a.sin());
                let r = if retained {
                    window.query(pos, z, [1440., 900.])
                } else {
                    let cx = (pos.0 * z / 256.).round() * 256. / z;
                    let cy = (pos.1 * z / 256.).round() * 256. / z;
                    [cx - 976. / z, cy - 706. / z, cx + 976. / z, cy + 706. / z]
                };
                if !retained || last != Some(r) {
                    std::hint::black_box(in_view(&boxes, &index, r, &[], false, false));
                    queries += 1;
                }
                last = Some(r);
            }
            eprintln!(
                "PERF camera retained={retained} {queries} queries {:?}",
                t.elapsed()
            );
        }

        let t = Instant::now();
        for _ in 0..20 {
            std::hint::black_box(ed.snapshot());
        }
        eprintln!("PERF 20 snapshots {:?}", t.elapsed());
        let Some(id) = ed.stacking.with(|o| {
            o.iter()
                .copied()
                .find(|&i| ed.layers.with(|l| !l[i].locked && l[i].kind != 1))
        }) else {
            return;
        };
        eprintln!(
            "PERF sample {id} sources {} bindings {}",
            ed.layers
                .with(|l| l.iter().filter(|l| l.source.is_some()).count()),
            ed.layers
                .with(|l| l.iter().filter(|l| !l.bindings.is_empty()).count())
        );
        let t = Instant::now();
        for _ in 0..10 {
            ed.shift_precise(id, 1., 0.);
        }
        eprintln!("PERF 10 subtree shifts {:?}", t.elapsed());
        let original = ed.get(id).x;
        let t = Instant::now();
        for _ in 0..5 {
            ed.checkpoint();
            ed.layers.update(|ls| ls[id].x += 1);
        }
        eprintln!("PERF 5 edits {:?}", t.elapsed());
        let t = Instant::now();
        for _ in 0..5 {
            ed.history(false);
        }
        assert_eq!(ed.get(id).x, original);
        for _ in 0..5 {
            ed.history(true);
        }
        assert_eq!(ed.get(id).x, original + 5);
        eprintln!("PERF 5 undo 5 redo {:?}", t.elapsed());
        let t = Instant::now();
        for _ in 0..5 {
            std::hint::black_box(project::local_snapshot(ed));
        }
        eprintln!("PERF 5 save preparations {:?}", t.elapsed());
        let live = ed.scene;
        let _ = live.get();
        let t = Instant::now();
        for _ in 0..100 {
            ed.layers.update(|ls| ls[id].x += 1);
            std::hint::black_box(live.get());
        }
        eprintln!("PERF 100 incremental edits {:?}", t.elapsed());
        let t = Instant::now();
        for _ in 0..100 {
            ed.stacking.with(|ids| {
                ed.layers.with(|ls| {
                    std::hint::black_box(PageScene::new(ls, ids));
                })
            });
        }
        eprintln!("PERF 100 full scene builds {:?}", t.elapsed());
        ed.stacking.with(|ids| {
            ed.layers
                .with(|ls| assert!(live.get().data.borrow().boxes == scene_boxes(ls, ids)))
        });
    });
    owner.dispose();
}

#[test]
fn dense_opening_focuses_content_and_respects_stacked_artwork() {
    let mut layer = Layer::new("tile", 0);
    layer.w = 20;
    layer.h = 20;
    let mut boxes = (0..4096)
        .map(|i| {
            layer.x = (i % 64) as i32 * 100;
            layer.y = (i / 64) as i32 * 100;
            scene_box(i, &layer, (true, false))
        })
        .collect::<Vec<_>>();
    let open = |items: &[SceneBox]| {
        opening_pose(items, (3200., 3200.), 0.1, [1000., 800.], false, Some(0))
    };
    assert!(open(&boxes[..100]).is_none());
    let (pos, scale) = open(&boxes).unwrap();
    assert_eq!(pos, (10., 10.));
    assert!(scale > 0.1);
    for item in &mut boxes {
        item.coverage = [-100., -100., 7000., 7000.];
    }
    assert!(open(&boxes).is_none());
}

#[test]
fn whole_page_drag_respects_locked_roots_and_partial_selection() {
    let runtime = ui::element::Runtime::default();
    let _guard = runtime.enter();
    let (owner, ()) = ui::element::create_root(|| {
        let ed = Editor::new(None);
        let mut doc = Document::blank();
        doc.layers = vec![Layer::new("root", 0); 4];
        doc.layers[1].parent = Some(0);
        doc.order = vec![0, 1, 2, 3];
        ed.restore(doc);
        ed.select(vec![0]);
        assert!(mounts::moving_run(ed, &[0, 1]));
        assert!(!mounts::moving_run(ed, &[1, 2]));
        ed.select(vec![1]);
        assert!(!mounts::moving_run(ed, &[1]));
        ed.select(vec![0, 2, 3]);
        let (paint, shift) = drag_space(ed);
        ed.drag.update(|d| {
            d.x = 12500;
            d.y = -3000;
        });
        assert_eq!(shift.get().offset, (12.5, -3.));
        assert_eq!(paint.offset(1), (0., 0.));
        assert_eq!(ed.offset(1), shift.get().offset);
        ed.layers.update(|ls| ls[3].locked = true);
        assert_eq!(shift.get().offset, (0., 0.));
        assert_eq!(paint.offset(3), (0., 0.));
        assert_eq!(paint.offset(1), (12.5, -3.));
        ed.select(vec![0, 2]);
        ed.layers.update(|ls| ls[3].locked = false);
        assert_eq!(shift.get().offset, (0., 0.));
        ed.drag.set(Default::default());
        assert_eq!(paint.offset(1), (0., 0.));
    });
    owner.dispose();
}

#[test]
#[ignore = "set MICRON_TILE_FIG to exercise select-all on the largest page"]
fn fig_whole_page_drag() {
    let Ok(path) = std::env::var("MICRON_TILE_FIG") else {
        return;
    };
    let doc = micron_fig::import(&std::fs::read(path).unwrap()).unwrap();
    let runtime = ui::element::Runtime::default();
    let _guard = runtime.enter();
    let (owner, ()) = ui::element::create_root(move || {
        let ed = Editor::new(None);
        ed.restore(doc);
        let page = ed
            .page_index
            .with(|idx| *idx.pages.iter().max_by_key(|(_, v)| v.len()).unwrap().0);
        ed.switch(page);
        ed.select(vec![]);
        ed.set_magnification(0.05);
        ed.select_all();
        let ids = ed.page_ids();
        let (paint, shift) = drag_space(ed);
        eprintln!(
            "PAGE_DRAG roots={} layers={} shared={}",
            ed.ids().len(),
            ids.len(),
            ed.whole_page_move()
        );
        assert!(ed.whole_page_move());
        let before = ed
            .layers
            .with(|ls| ids.iter().map(|&i| ls[i].exact(0)).collect::<Vec<_>>());
        for n in 1..=120 {
            ed.drag.update(|d| d.x = 1000 * n);
            assert_eq!(shift.get().offset, (n as f32, 0.));
            assert!(!paint.layer_dragging.get());
        }
        assert!(ids.iter().all(|&i| paint.offset(i) == (0., 0.)));
        ed.drag.set(Default::default());
        assert_eq!(shift.get().offset, (0., 0.));
        let from = ed.bounds(&ed.ids()).unwrap();
        let mut to = from;
        to.w *= 2;
        to.x -= from.w;
        ed.multi_preview.set(Some((from, to)));
        eprintln!(
            "PAGE_RESIZE locked={} shared={}",
            ed.layers
                .with(|ls| ids.iter().filter(|&&i| ls[i].locked).count()),
            !paint.multi_preview_active.get()
        );
        if !paint.multi_preview_active.get() {
            let primary = ed.selected.get().unwrap();
            let original = ed.get(primary);
            assert_eq!(paint.display_axis(primary, 2), original.exact(2));
            assert_eq!(
                ed.display_axis(primary, 2),
                gestures::transformed(&original, from, to, 2)
            );
            assert_eq!(shift.get().scale, (2., 1.));
            for zoom in [0.05, 0.25, 1., 2.] {
                let (center, z) = shift.get().source((to.x as f32, to.y as f32), zoom);
                assert_eq!(center, (from.x as f32, from.y as f32));
                assert_eq!(z, zoom);
            }
        }
        ed.multi_preview.set(None);
        assert_eq!(shift.get().scale, (1., 1.));
        ed.translate_precise(120., 0., true).unwrap();
        ed.layers.with(|ls| {
            for (&i, x) in ids.iter().zip(before) {
                assert!((ls[i].exact(0) - x - 120.).abs() < 0.001);
            }
        });
    });
    owner.dispose();
}
