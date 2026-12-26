use crate::*;
mod bands;
mod smart;
pub(crate) use smart::{smart_handles, spacing_drag};
use std::time::Duration;
use ui::time::Instant;
type RepeatOffset = (Vec<usize>, [f64; 2], i32);
#[derive(Clone, Copy)]
pub struct State {
    pub deleting: Signal<Option<Vec<(std::path::PathBuf, String)>>>,
    pub project_tab: Signal<usize>,
    pub project_query: Signal<String>,
    pub selected_projects: Signal<Vec<usize>>,
    pub hover: Signal<Option<usize>>,
    pub edit_candidate: Signal<Option<usize>>,
    pub measure: Signal<bool>,
    pub hand: Signal<bool>,
    pub smart_marks: Signal<Vec<usize>>,
    pub cancelled: Signal<bool>,
    pub spacing_input: Signal<Option<(usize, usize)>>,
    pub resizing: Signal<Option<commands::Document>>,
    pub adjusting: Signal<Option<(usize, Layer)>>,
    pub range: Signal<Option<(usize, usize, usize)>>,
    pub crop: Signal<Option<(usize, Layer)>>,
    pub versions: workspace::versions::State,
    pub prototype: Signal<bool>,
    pub paint_index: Signal<Option<usize>>,
    pub inspect: menu::InspectState,
    pub wire: Signal<Option<(usize, f32, f32)>>,
    pub trail: Signal<Vec<usize>>,
    pub drop: Signal<Option<layer_drag::DropTarget>>,
    pub repeat: Signal<Option<RepeatOffset>>,
    pub nudge: Signal<Option<(Vec<usize>, Instant)>>,
}
impl State {
    pub fn new() -> Self {
        Self {
            deleting: signal(None),
            project_tab: signal(0),
            project_query: signal(String::new()),
            selected_projects: signal(vec![]),
            hover: signal(None),
            edit_candidate: signal(None),
            measure: signal(false),
            hand: signal(false),
            smart_marks: signal(vec![]),
            cancelled: signal(false),
            spacing_input: signal(None),
            resizing: signal(None),
            adjusting: signal(None),
            range: signal(None),
            crop: signal(None),
            versions: workspace::versions::State::new(),
            prototype: signal(false),
            paint_index: signal(None),
            inspect: menu::InspectState::new(),
            wire: signal(None),
            trail: signal(vec![]),
            drop: signal(None),
            repeat: signal(None),
            nudge: signal(None),
        }
    }
}
impl Editor {
    pub fn cancel_adjustment(self) {
        if let Some((i, old)) = self.ui.adjusting.get() {
            self.ui.adjusting.set(None);
            self.ui.cancelled.set(true);
            if self.page_ids().contains(&i) {
                self.layers.update(|ls| ls[i] = old);
                self.relayout(None)
            }
        }
    }
    pub fn nudge(self, x: f64, y: f64) {
        if !self.motion.recording() && self.nudge_layout(x, y) {
            return;
        }
        let ids = self.ids();
        let merge = self.ui.nudge.with(|v| {
            v.as_ref()
                .is_some_and(|(old, t)| *old == ids && t.elapsed() < Duration::from_millis(480))
        });
        if let Err(reason) = self.translate_precise(x, y, !merge) {
            self.ui.nudge.set(None);
            self.notify(reason);
            return;
        }
        if !self.motion.recording() && (x != 0. || y != 0.) {
            self.nudge_sections();
        }
        self.ui.nudge.set(Some((ids, Instant::now())))
    }
}
pub fn feedback(ed: Editor) -> AnyElement {
    dynamic(move || {
        let v = view().absolute().pointer_events(PointerEvents::None);
        if ed.preview.get() || (ed.motion.mode.get() != 3 && !ed.ui.measure.get()) {
            return v;
        }
        let Some(i) = ed.selected.get() else { return v };
        let Some(j) = ed.ui.hover.get().filter(|&j| j != i && ed.visible(j)) else {
            return v;
        };
        let c = ed.camera.get();
        let z = ed.zoom_factor();
        let l = layout::world_edges(&ed.get(i));
        let b = layout::world_edges(&ed.get(j));
        let mut out = v;
        for axis in 0..2 {
            let cross = 1 - axis;
            let lo = l[cross].max(b[cross]);
            let hi = l[cross + 2].min(b[cross + 2]);
            let center = if hi >= lo {
                (lo + hi) / 2.
            } else {
                (l[cross] + l[cross + 2]) / 2.
            } as f32;
            for (a, end) in distances([l[axis], l[axis + 2]], [b[axis], b[axis + 2]]) {
                let delta = ((end - a) * 100.).round() / 100.;
                if delta <= 0. {
                    continue;
                }
                let len = (end - a) as f32 * z;
                let (x, y, w, h) = if axis == 0 {
                    ((a as f32 - c.0) * z, (center - c.1) * z, len, 1.)
                } else {
                    ((center - c.0) * z, (a as f32 - c.1) * z, 1., len)
                };
                out = out
                    .child(
                        view()
                            .absolute()
                            .left(px(x))
                            .top(px(y))
                            .w(px(w))
                            .h(px(h))
                            .bg(rgb(0xf24822)),
                    )
                    .child(
                        text(delta.to_string())
                            .absolute()
                            .left(px(x + w / 2.))
                            .top(px(y + h / 2. - 15.))
                            .text_size(px(11.))
                            .text_color(rgb(PAPER))
                            .bg(rgb(0xf24822))
                            .px(px(4.)),
                    );
            }
        }
        out
    })
}

// Separated intervals have a single gap. Overlapping intervals expose both insets.
fn distances([a, b]: [f64; 2], [c, d]: [f64; 2]) -> [(f64, f64); 2] {
    if b <= c || d <= a {
        [(b.min(d), a.max(c)), (0., 0.)]
    } else {
        [(a.min(c), a.max(c)), (b.min(d), b.max(d))]
    }
}
#[test]
fn measurement_is_symmetric_and_preserves_both_insets() {
    for (a, b, want) in [
        ([0., 100.], [5.25, 80.], [(0., 5.25), (80., 100.)]),
        ([2., 4.], [6., 8.], [(4., 6.), (0., 0.)]),
        ([1., 5.], [5., 9.], [(5., 5.), (0., 0.)]),
    ] {
        assert_eq!(distances(a, b), want);
        assert_eq!(distances(b, a), want);
    }
}

use ui::{TouchEvent, TouchPhase};
mod layer_drag;
pub use layer_drag::{ROW_HEIGHT, indent, tree_drag};
pub fn port(ed: Editor, i: usize) -> View {
    view()
        .absolute()
        .right(px(-7.))
        .top(relative(0.5))
        .mt(px(-7.))
        .w(px(14.))
        .h(px(14.))
        .rounded(px(7.))
        .bg(rgb(BLUE))
        .border_1()
        .border_color(rgb(PAPER))
        .test_id("Prototype connector")
        .cursor(Cursor::Crosshair)
        .on_touch(move |e: &TouchEvent| {
            if e.phase == TouchPhase::Cancel {
                ed.ui.wire.set(None);
                return;
            }
            if e.phase == TouchPhase::Start {
                ed.ui.cancelled.set(false)
            }
            if ed.ui.cancelled.get() {
                return;
            }
            if let Some(p) = e.points.first() {
                ed.ui.wire.set(Some((i, p.page.x.0, p.page.y.0)))
            }
            if e.phase == TouchPhase::End {
                if let Some((_, x, y)) = ed.ui.wire.get() {
                    let (x, y) = ed.world(x, y);
                    if let Some(j) = ed.page_ids().into_iter().rev().find(|&j| {
                        let l = ed.get(j);
                        j != i
                            && ed.visible(j)
                            && x >= l.x
                            && x <= l.x + l.w
                            && y >= l.y
                            && y <= l.y + l.h
                    }) {
                        ed.edit(i, |l| l.target = Some(j))
                    }
                }
                ed.ui.wire.set(None)
            }
        })
}
pub fn wires(ed: Editor) -> AnyElement {
    dynamic(move || {
        let v = view().absolute().pointer_events(PointerEvents::None);
        if !ed.ui.prototype.get() || ed.preview.get() {
            return v;
        }
        let Some(i) = ed.selected.get() else { return v };
        let l = ed.get(i);
        let (x, y) = if let Some((_, x, y)) = ed.ui.wire.get() {
            ed.world(x, y)
        } else if let Some(j) = l.target.filter(|j| ed.page_ids().contains(j)) {
            let t = ed.get(j);
            (t.x, t.y + t.h / 2)
        } else {
            return v;
        };
        let c = ed.camera.get();
        let z = ed.zoom_factor();
        let (a, b) = (l.x + l.w, l.y + l.h / 2);
        let (dx, dy) = ((x - a) as f32 * z, (y - b) as f32 * z);
        let (w, h) = (dx.abs() + 8., dy.abs() + 8.);
        let (sx, sy) = (4. - dx.min(0.), 4. - dy.min(0.));
        let xml = format!(
            r##"<svg xmlns="http://www.w3.org/2000/svg" width="{w}" height="{h}"><path d="M{sx} {sy} c{} 0 {} {dy} {dx} {dy}" fill="none" stroke="#0d99ff" stroke-width="2"/><circle cx="{}" cy="{}" r="3" fill="#0d99ff"/></svg>"##,
            dx / 2.,
            dx / 2.,
            sx + dx,
            sy + dy
        );
        v.left(px((a as f32 - c.0) * z - sx))
            .top(px((b as f32 - c.1) * z - sy))
            .child(svg(ImageSrc::svg_markup(&xml)).w(px(w)).h(px(h)))
    })
}

#[derive(Clone, Copy, PartialEq)]
enum PaddingScope {
    Single,
    Opposite,
    All,
}

fn spacing(l: &Layer, a: usize) -> i32 {
    match a {
        4 => l.gap,
        6 => l.style.gap_y,
        _ => l.style.padding_edges()[a],
    }
}

fn set_spacing(l: &mut Layer, a: usize, value: i32, scope: PaddingScope) {
    match a {
        4 => l.gap = value.clamp(if l.flow == 3 { 0 } else { -10000 }, 10000),
        6 => l.style.gap_y = value.clamp(0, 10000),
        _ => {
            let mut edges = l.style.padding_edges();
            edges[a] = value;
            match scope {
                PaddingScope::All => edges.fill(value),
                PaddingScope::Opposite => edges[(a + 2) % 4] = value,
                PaddingScope::Single => {}
            }
            l.set_padding_edges(edges);
        }
    }
}

// Keep the gesture owner mounted while the layout pass moves its children.
pub fn style_handles(ed: Editor, i: usize) -> View {
    let mut v = view()
        .absolute()
        .w_full()
        .h_full()
        .pointer_events(PointerEvents::BoxNone);

    let gaps = computed(move || {
        if !ed.get(i).style.container {
            return [Vec::new(), Vec::new()];
        }
        let ids = ed.children_of(i);
        ed.layers.with(|ls| layout::gap_marks(ls, i, &ids))
    });
    let active = signal(None::<(usize, usize)>);
    v = v.child(when(
        move || {
            let l = ed.get(i);
            l.style.container && !l.locked && l.w.min(l.h) as f32 * ed.zoom_factor() > 32.
        },
        move || bands::bands(ed, i, gaps),
    ));
    for a in 0..7 {
        if matches!(a, 4 | 6) {
            v = v.child(each(
                move || {
                    let axis = usize::from((ed.get(i).flow == 1) != (a == 6));
                    let z = ed.zoom_factor();
                    let [left, top, right, bottom] = bands::viewport(ed, i, z);
                    let mut slots = gaps.with(|g| {
                        g[axis]
                            .iter()
                            .enumerate()
                            .filter_map(|(k, m)| {
                                let [x, y] = m.center.map(|v| v as f32 * z);
                                (x >= left && x <= right && y >= top && y <= bottom).then_some(k)
                            })
                            .collect::<Vec<_>>()
                    });
                    // Keep a captured handle alive if a drag reflows the last row.
                    if let Some((field, k)) = active.get()
                        && field == a
                        && slots.binary_search(&k).is_err()
                        && !ed.ui.cancelled.get()
                        && (ed.ui.adjusting.with(Option::is_some)
                            || ed.ui.spacing_input.get() == Some((i, a)))
                    {
                        slots.push(k);
                    }
                    slots
                },
                |k| *k,
                move |k, _| style_control(ed, i, a, k.get_untracked(), gaps, active),
            ));
        } else {
            v = v.child(style_control(ed, i, a, 0, gaps, active));
        }
    }
    v
}
fn style_control(
    ed: Editor,
    i: usize,
    a: usize,
    slot: usize,
    gaps: bands::Marks,
    active: Signal<Option<(usize, usize)>>,
) -> View {
    let mut v = view()
        .absolute()
        .w_full()
        .h_full()
        .pointer_events(PointerEvents::BoxNone);
    let gap_axis = move || usize::from((ed.get(i).flow == 1) != (a == 6));
    let point = move || {
        let l = ed.get(i);
        let z = ed.zoom_factor();
        let w = l.w as f32 * z;
        let h = l.h as f32 * z;
        let pad = l.style.padding_edges()[a.min(3)] as f32 * z;
        match a {
            0 => (w * 0.35, (pad / 2.).max(7.)),
            1 => (w - (pad / 2.).max(7.), h * 0.35),
            2 => (w * 0.65, h - (pad / 2.).max(7.)),
            3 => ((pad / 2.).max(7.), h * 0.65),
            4 | 6 => {
                let [x, y] = gaps.with(|g| {
                    g[gap_axis()]
                        .get(slot)
                        .map(|m| m.center)
                        .unwrap_or_default()
                });
                (x as f32 * z, y as f32 * z)
            }
            _ => {
                let theta = (l.style.gradient_angle as f32).to_radians();
                let r = w.min(h) * 0.38;
                let (cx, cy) = l.style.gradient_center(w, h);
                (cx + r * theta.cos(), cy + r * theta.sin())
            }
        }
    };
    let scope = signal(PaddingScope::Single);
    let start = signal(None::<(f32, f32, Layer)>);
    v = v.child(when(
        move || {
            let l = ed.get(i);
            if start.with(Option::is_some) && !ed.ui.cancelled.get() {
                return true;
            }
            !l.locked
                && l.w.min(l.h) as f32 * ed.zoom_factor() > 32.
                && if a == 5 {
                    l.style.gradient == 1 && l.filled
                } else {
                    l.style.container && (a < 4 || gaps.with(|g| g[gap_axis()].get(slot).is_some()))
                }
        },
        move || {
            let vertical = move || a == 1 || a == 3 || matches!(a, 4 | 6) && gap_axis() == 0;
            let size = move || {
                if a == 5 {
                    (12., 12.)
                } else if matches!(a, 4 | 6) {
                    if vertical() { (4., 14.) } else { (14., 4.) }
                } else if vertical() {
                    (6., 16.)
                } else {
                    (16., 6.)
                }
            };
            let id = [
                "Inset top",
                "Inset right",
                "Inset bottom",
                "Inset left",
                "Layout gap",
                "Gradient direction",
                "Layout cross gap",
            ][a];
            let key = if slot == 0 {
                id.to_owned()
            } else {
                format!("{id} {slot}")
            };
            let extra = if matches!(a, 4 | 6) { 3. } else { 0. };
            view()
                .absolute()
                .test_id(&key)
                .left(move || px(point().0 - size().0 / 2. - extra))
                .top(move || px(point().1 - size().1 / 2. - extra))
                .w(move || px(size().0 + extra * 2.))
                .h(move || px(size().1 + extra * 2.))
                .child(
                    view()
                        .absolute()
                        .left(px(extra))
                        .top(px(extra))
                        .pointer_events(PointerEvents::None)
                        .w(move || px(size().0))
                        .h(move || px(size().1))
                        .rounded(px(6.))
                        .border_1()
                        .border_color(rgb(PAPER))
                        .bg(rgb(if a == 5 { BLUE } else { 0xf2488a })),
                )
                .cursor(move || {
                    if a == 5 {
                        Cursor::Move
                    } else if vertical() {
                        Cursor::EwResize
                    } else {
                        Cursor::NsResize
                    }
                })
                .on_context_menu(move |e: &ContextMenuEvent| ed.context(Some(i), e))
                .on_touch(move |e: &TouchEvent| {
                    if e.phase == TouchPhase::Cancel {
                        start.set(None);
                        active.set(None);
                        ed.cancel_adjustment();
                        return;
                    }
                    let Some(p) = e.points.first() else { return };
                    let (x, y) = (p.page.x.0, p.page.y.0);
                    if e.phase == TouchPhase::Start {
                        active.set(Some((a, slot)));
                        ed.ui.cancelled.set(false);
                        ed.ui.adjusting.set(Some((i, ed.get(i))));
                        start.set(Some((x, y, ed.get(i))));
                        return;
                    }
                    let Some((sx, sy, old)) = start.get() else {
                        return;
                    };
                    if e.phase == TouchPhase::End {
                        start.set(None)
                    }
                    if ed.ui.cancelled.get() {
                        return;
                    }
                    let step = if e.modifiers.shift && !(a < 4 && e.modifiers.alt) {
                        ed.settings.nudge_step(true) as f32
                    } else {
                        1.
                    };
                    let distance = if vertical() { x - sx } else { y - sy };
                    let delta =
                        ((distance / ed.zoom_factor() / step).round() * step).round() as i32;
                    let (wx, wy) = ed.world(x, y);
                    let sides = match (e.modifiers.alt, e.modifiers.shift) {
                        (true, true) => PaddingScope::All,
                        (true, false) => PaddingScope::Opposite,
                        _ => PaddingScope::Single,
                    };
                    if a != 5
                        && e.phase == TouchPhase::End
                        && delta == 0
                        && (x - sx).abs().max((y - sy).abs()) < 2.
                    {
                        ed.ui.adjusting.set(None);
                        ed.layers.update(|ls| ls[i] = old);
                        ed.relayout(None);
                        scope.set(sides);
                        ed.ui.spacing_input.set(Some((i, a)));
                        return;
                    }
                    let update = |l: &mut Layer| match a {
                        5 => {
                            let (cx, cy) = old.style.gradient_center(old.w as f32, old.h as f32);
                            l.style.gradient_angle = ((wy - old.y) as f32 - cy)
                                .atan2((wx - old.x) as f32 - cx)
                                .to_degrees()
                                .round() as i32
                        }
                        _ => {
                            let n = spacing(&old, a);
                            let value = if matches!(a, 1 | 2) {
                                n.saturating_sub(delta)
                            } else {
                                n.saturating_add(delta)
                            };
                            l.style.padding = old.style.padding;
                            l.style.insets = old.style.insets;
                            set_spacing(l, a, value, sides);
                        }
                    };
                    if e.phase == TouchPhase::End {
                        ed.ui.adjusting.set(None);
                        ed.layers.update(|ls| ls[i] = old.clone());
                        ed.relayout(None);
                        let mut next = old.clone();
                        update(&mut next);
                        if (a == 5 || delta != 0) && next != old {
                            ed.edit(i, update)
                        }
                    } else {
                        ed.layers.update(|ls| {
                            if a != 5 && delta == 0 {
                                ls[i] = old.clone()
                            } else {
                                update(&mut ls[i])
                            }
                        });
                        ed.relayout(None)
                    }
                })
        },
    ));
    if a != 5 {
        v = v.child(when(
            move || {
                active.get() == Some((a, slot))
                    && ed.ui.spacing_input.get() == Some((i, a))
                    && ed.get(i).style.container
            },
            move || {
                let draft = signal(spacing(&ed.get(i), a).to_string());
                let invalid = signal(false);
                input()
                    .absolute()
                    .left(move || px(point().0 - 30.))
                    .top(move || px(point().1 - 12.))
                    .w(px(60.))
                    .h(px(24.))
                    .px(px(6.))
                    .rounded(px(5.))
                    .border_1()
                    .border_color(move || rgb(if invalid.get() { 0xe13b36 } else { BLUE }))
                    .text_size(px(11.))
                    .text_color(rgb(tone(INK)))
                    .bg(rgb(tone(PAPER)))
                    .test_id("Canvas spacing")
                    .auto_focus(true)
                    .select_text_on_focus(true)
                    .value(move || draft.get())
                    .on_change(move |s: &str| {
                        draft.set(s.to_owned());
                        invalid.set(false);
                    })
                    .on_blur(move || {
                        if ed.ui.spacing_input.get() == Some((i, a)) {
                            ed.ui.spacing_input.set(None);
                        }
                    })
                    .on_submit(move |s: &str| {
                        if ed.ui.spacing_input.get() != Some((i, a)) {
                            return;
                        }
                        let Some(n) = numeric::decimal(s, "px") else {
                            invalid.set(true);
                            return;
                        };
                        ed.ui.spacing_input.set(None);
                        let old = ed.get(i);
                        if old.locked || !old.style.container {
                            return;
                        }
                        let mut next = old.clone();
                        set_spacing(&mut next, a, n.round() as i32, scope.get());
                        if next != old {
                            ed.edit(i, |l| *l = next);
                        }
                    })
            },
        ));
    }
    v
}
