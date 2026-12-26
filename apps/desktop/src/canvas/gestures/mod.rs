mod handles;
pub(crate) mod vector;
use crate::*;
use commands::Bounds;
pub use handles::handles;
pub(crate) use handles::screen_bounds;

// Component outlines stay purple inside the shared blue selection bounds.
pub(crate) fn selection_color(l: &Layer) -> u32 {
    if l.component || l.instance {
        0x9747ff
    } else {
        BLUE
    }
}
mod multiple;
pub(crate) use multiple::{selection_box, transformed};
mod marquee;
mod picking;
pub(crate) use marquee::drop_hit;
pub(crate) use picking::{body_hit, press_layer};
use ui::{TouchEvent, TouchPhase};

impl Editor {
    pub fn context(self, i: Option<usize>, e: &ContextMenuEvent) {
        if self.preview.get() {
            return;
        }
        match i {
            Some(j) if !self.contains(j) => {
                self.pick(j, false);
                self.reveal_layer(j);
            }
            None if self.selected.get().is_some() => self.select(vec![]),
            _ => {}
        }
        self.cursor.set((e.page_position.x.0, e.page_position.y.0));
        self.popup.set("Edit")
    }
    // Pointer callbacks can run outside the window's layout scope. Always
    // transform and cull against the same measured canvas, including split panes.
    pub(crate) fn canvas_viewport(self) -> [f32; 4] {
        let rect = self.canvas_rect.get();
        if rect[2] > 0. && rect[3] > 0. {
            rect
        } else {
            [
                self.left_width(),
                0.,
                self.canvas_width(),
                self.canvas_height(),
            ]
        }
    }
    pub fn world(self, x: f32, y: f32) -> (i32, i32) {
        let (x, y) = self.world_precise(x, y);
        ((x + 0.5).floor() as i32, (y + 0.5).floor() as i32)
    }
    pub(crate) fn world_precise(self, x: f32, y: f32) -> (f32, f32) {
        let cam = self.camera.get();
        let z = self.zoom_factor();
        let [left, top, w, h] = self.canvas_viewport();
        (
            (x - left - w * 0.5) / z + cam.0,
            (y - top - h * 0.5) / z + cam.1,
        )
    }
}
// Keep the old selection order, then append newly hit roots in paint order.
fn toggle_hits(ids: &mut Vec<usize>, hits: impl Iterator<Item = usize>) {
    if ids.is_empty() {
        ids.extend(hits);
        return;
    }
    let mut keep: std::collections::HashSet<_> = ids.iter().copied().collect();
    let added: Vec<_> = hits.filter(|i| !keep.remove(i)).collect();
    ids.retain(|i| keep.contains(i));
    ids.extend(added);
}

#[test]
fn large_shift_marquee_preserves_selection_order() {
    let mut ids: Vec<_> = (0..10000).rev().collect();
    toggle_hits(&mut ids, 5000..15000);
    assert_eq!(ids, (0..5000).rev().chain(10000..15000).collect::<Vec<_>>());
}

fn canvas_cursor(tool: usize, hand: bool, dragging: bool) -> Cursor {
    if dragging {
        return Cursor::Grabbing;
    }
    if hand || tool == 8 {
        return Cursor::Grab;
    }
    match tool {
        0 | 19 => Cursor::Default,
        4 => Cursor::Text,
        _ => Cursor::Crosshair,
    }
}
fn resize_cursor(x: i32, y: i32) -> Cursor {
    match (x, y) {
        (0, _) => Cursor::NsResize,
        (_, 0) => Cursor::EwResize,
        _ if x == y => Cursor::NwseResize,
        _ => Cursor::NeswResize,
    }
}
#[test]
fn tool_and_handle_cursors_follow_gesture_direction() {
    assert_eq!(canvas_cursor(4, false, false), Cursor::Text);
    assert_eq!(canvas_cursor(1, false, false), Cursor::Crosshair);
    assert_eq!(canvas_cursor(4, true, false), Cursor::Grab);
    assert_eq!(canvas_cursor(8, false, true), Cursor::Grabbing);
    for d in [-1, 1] {
        assert_eq!(resize_cursor(0, d), Cursor::NsResize);
        assert_eq!(resize_cursor(d, 0), Cursor::EwResize);
        assert_eq!(resize_cursor(d, d), Cursor::NwseResize);
        assert_eq!(resize_cursor(d, -d), Cursor::NeswResize);
    }
}
#[test]
fn sparse_marquee_respects_offscreen_parents_and_paint_order() {
    let runtime = ui::element::Runtime::default();
    let _guard = runtime.enter();
    let (owner, ()) = ui::element::create_root(|| {
        let ed = Editor::new(None);
        let mut ls = vec![Layer::new("shape", 0); 500];
        for (i, l) in ls.iter_mut().enumerate() {
            l.x = i as i32 * 500;
            l.y = 0;
            l.w = 50;
            l.h = 50;
        }
        ls[1].kind = 1;
        ls[1].clip = false;
        ls[1].locked = true;
        ls[3].parent = Some(1);
        ls[4].x = 1500;
        ed.layers.set(ls);
        ed.order.set((0..500).collect());
        ed.page.set(0);
        let rect = Bounds {
            x: 1490,
            y: -10,
            w: 70,
            h: 70,
        };
        assert_eq!(ed.region_selection(rect, true, false, &[]), [4]);
        ed.layers.update(|ls| ls[1].locked = false);
        assert_eq!(ed.region_selection(rect, true, false, &[]), [3, 4]);
        ed.layers.update(|ls| ls[4].x = 4000);
        assert_eq!(ed.region_selection(rect, true, false, &[]), [3]);
    });
    owner.dispose();
}

impl Editor {
    pub(crate) fn region_selection(
        self,
        rect: Bounds,
        deep: bool,
        toggle: bool,
        scope: &[usize],
    ) -> Vec<usize> {
        let hits = self.layers.with_untracked(|ls| {
            let visibility = self.canvas_visibility();
            if scope.is_empty() {
                let x = rect.x as f32;
                let y = rect.y as f32;
                let mut hits = self.nearby([x, y, x + rect.w as f32, y + rect.h as f32]);
                if hits.len() * 4 >= self.stacking.with(Vec::len) {
                    return self
                        .stacking
                        .with(|page| marquee::select(ls, page, rect, deep, visibility));
                }
                // Offscreen parents can still lock, hide or group children.
                // Visit shared ancestors once and restore the exact DFS order.
                let page = self.page.get();
                self.page_index.with(|idx| {
                    let mut seen = vec![false; ls.len()];
                    for &id in &hits {
                        seen[id] = true;
                    }
                    let mut pos = 0;
                    while pos < hits.len() {
                        if let Some(parent) = ls[hits[pos]].parent
                            && idx.span(page, parent).is_some()
                            && !std::mem::replace(&mut seen[parent], true)
                        {
                            hits.push(parent);
                        }
                        pos += 1;
                    }
                    hits.sort_unstable_by_key(|&id| idx.span(page, id).unwrap().0);
                });
                marquee::select(ls, &hits, rect, deep, visibility)
            } else {
                marquee::matching_hits(ls, scope, rect, visibility)
            }
        });
        if !toggle {
            return hits;
        }
        let mut ids = self.ids();
        toggle_hits(&mut ids, hits.into_iter());
        ids
    }
}

pub fn background(ed: Editor, pen_cursor: Signal<Option<(f32, f32)>>) -> View {
    let matching = computed(move || ed.matching_scope());
    let start = signal(None::<(f32, f32)>);
    let pan = signal((0., 0.));
    let panning = signal(false);
    view()
        .absolute()
        .w_full()
        .h_full()
        .test_id("canvas")
        .on_mouse_leave(move |_: &MouseEvent| ed.ui.hover.set(None))
        .on_mouse_move(move |e: &MouseEvent| {
            if start.get().is_none() {
                ed.canvas_hover(None, e);
            }
            if ed.tool.get() == 3 && start.get().is_none() && !ed.path.with(Vec::is_empty) {
                pen_cursor.set(Some((e.page_position.x.0, e.page_position.y.0)));
            }
        })
        .cursor(move || {
            if ed.preview.get() {
                Cursor::Default
            } else {
                canvas_cursor(
                    ed.tool.get(),
                    ed.ui.hand.get(),
                    panning.get() && start.get().is_some() && !ed.ui.cancelled.get(),
                )
            }
        })
        .on_press(move || {
            if ed.preview.get() {
                motion::advance(ed, 1)
            }
        })
        .on_context_menu(move |e: &ContextMenuEvent| ed.canvas_context(None, e))
        .on_touch(move |e: &TouchEvent| {
            if e.phase == TouchPhase::Cancel {
                let had_start = start.get().is_some();
                start.set(None);
                ed.marquee.set(None);
                ed.draft.set(None);
                if ed.tool.get() == 3 && had_start && !panning.get() {
                    ed.path.update(|p| {
                        p.pop();
                    });
                    ed.pen_tangents.update(|v| {
                        v.pop();
                    });
                } else if ed.tool.get() != 3 {
                    ed.path.set(vec![]);
                }
                return;
            }
            let Some(p) = e.points.first() else { return };
            let (x, y) = (p.page.x.0, p.page.y.0);
            if ed.preview.get() {
                return;
            }
            match e.phase {
                TouchPhase::Start => {
                    pen_cursor.set(None);
                    ed.ui.cancelled.set(false);
                    ed.popup.set("");
                    start.set(Some((x, y)));
                    ed.flush_camera();
                    pan.set(ed.camera.get());
                    panning.set(ed.ui.hand.get() || ed.tool.get() == 8);
                    if !panning.get()
                        && matches!(ed.tool.get(), 10 | 15)
                        && (e.modifiers.ctrl || e.modifiers.cmd)
                    {
                        start.set(None);
                        let (wx, wy) = ed.world_precise(x, y);
                        let (x, y) = (wx as f64, wy as f64);
                        let sample = ed.layers.with(|ls| {
                            ed.page_ids().into_iter().rev().find_map(|i| {
                                let l = ls.get(i)?;
                                if !l.visible
                                    || (!l.stroke && !l.filled)
                                    || !body_hit(l, x, y, ed.zoom_factor())
                                    || ed.ancestors_match(i, |_, a| {
                                        !a.visible || a.clip && !marquee::drop_hit(a, x, y)
                                    })
                                {
                                    return None;
                                }
                                Some(if l.stroke {
                                    (
                                        l.style.stroke_color,
                                        l.style.stroke_alpha,
                                        Some((l.style.weight, l.style.cap)),
                                    )
                                } else {
                                    (l.fill, l.style.alpha, None)
                                })
                            })
                        });
                        if let Some((color, alpha, width)) = sample
                            && let Some(b) = ed.brush()
                        {
                            b.update(|v| {
                                v.color = color;
                                v.alpha = alpha;
                                if let Some((w, cap)) = width {
                                    v.cap = cap;
                                    v.width = w;
                                }
                            })
                        }
                        return;
                    }
                    if !panning.get() && ed.tool.get() == 3 {
                        ed.pen_down(ed.world(x, y));
                    }
                    if !panning.get() && matches!(ed.tool.get(), 9 | 10 | 14 | 15) {
                        ed.pressure
                            .set(vec![drawing::pressure(p.pointer_type, p.pressure)]);
                        ed.path.set(vec![ed.world(x, y)]);
                    }
                    ed.draft.set(None)
                }
                TouchPhase::Move | TouchPhase::End => {
                    if ed.ui.cancelled.get() {
                        start.set(None);
                        return;
                    }
                    let Some((sx, sy)) = start.get() else { return };
                    let z = ed.zoom_factor();
                    if panning.get() {
                        let (cx, cy) = pan.get();
                        let next = (cx - (x - sx) / z, cy - (y - sy) / z);
                        if ed.gesture_pose().0 != next {
                            ed.move_camera(next, z);
                        }
                        if e.phase == TouchPhase::End {
                            ed.flush_camera();
                            start.set(None);
                            panning.set(false);
                        }
                        return;
                    }
                    let a = ed.world(sx, sy);
                    let mut b = (
                        a.0 + ((x - sx) / z).round() as i32,
                        a.1 + ((y - sy) / z).round() as i32,
                    );
                    let moved = (x - sx).abs().max((y - sy).abs()) >= 3.;
                    if ed.tool.get() == toolbar::COPY_COLORS {
                        if e.phase == TouchPhase::End {
                            ed.choose(0)
                        }
                    } else if ed.tool.get() == 6 {
                        if e.phase == TouchPhase::End {
                            ed.cursor.set((sx, sy));
                            ed.reply_to.set(None);
                            ed.popup.set("New comment");
                        }
                    } else if ed.tool.get() == 3 {
                        let mut delta = if moved {
                            (b.0 - a.0, b.1 - a.1)
                        } else {
                            (0, 0)
                        };
                        if moved && e.modifiers.shift {
                            let (x, y) = (delta.0 as f32, delta.1 as f32);
                            let (x, y) = micron_vector::snap_tangent((x, y));
                            delta = (x.round() as i32, y.round() as i32);
                        }
                        ed.pen_drag(delta, e.phase == TouchPhase::End);
                    } else if matches!(ed.tool.get(), 9 | 10 | 14 | 15) {
                        if matches!(ed.tool.get(), 10 | 15) && e.modifiers.shift {
                            ed.path.set(vec![a, b]);
                            if e.phase == TouchPhase::End {
                                ed.finish_path(false);
                            }
                            return;
                        }
                        if matches!(ed.tool.get(), 9 | 14) && moved && e.modifiers.shift {
                            let (dx, dy) = ((b.0 - a.0) as f32, (b.1 - a.1) as f32);
                            let step = std::f32::consts::FRAC_PI_4;
                            let (s, c) = ((dy.atan2(dx) / step).round() * step).sin_cos();
                            let len = dx.hypot(dy);
                            b = (
                                a.0 + (c * len).round() as i32,
                                a.1 + (s * len).round() as i32,
                            );
                        }
                        if matches!(ed.tool.get(), 9 | 14) && e.phase == TouchPhase::Move {
                            ed.path.set(vec![a, b])
                        }
                        if matches!(ed.tool.get(), 9 | 14) && e.phase == TouchPhase::End {
                            ed.path.set(vec![a]);
                            if !moved {
                                b = (a.0 + 100, a.1)
                            }
                        }
                        if e.phase == TouchPhase::End || matches!(ed.tool.get(), 10 | 15) {
                            if ed.tool.get() == 15 {
                                let n = ed.path.with(Vec::len);
                                ed.pressure.update(|v| {
                                    v.truncate(n);
                                    let prev = v.last().copied().unwrap_or(1.);
                                    v.resize(n, prev);
                                    v.push(if e.phase == TouchPhase::End {
                                        prev
                                    } else {
                                        drawing::pressure(p.pointer_type, p.pressure)
                                    });
                                });
                            }
                            ed.draw_path(b, e.phase == TouchPhase::End)
                        }
                    } else if ed.tool.get() == 8 {
                        let z = ed.zoom_factor();
                        ed.camera
                            .set((pan.get().0 - (x - sx) / z, pan.get().1 - (y - sy) / z));
                    } else {
                        if e.modifiers.shift && ed.tool.get() != 0 {
                            let side = (b.0 - a.0).abs().max((b.1 - a.1).abs());
                            b = (
                                a.0 + if b.0 < a.0 { -side } else { side },
                                a.1 + if b.1 < a.1 { -side } else { side },
                            );
                        }
                        let bounds = moved.then(|| {
                            let origin = if e.modifiers.alt
                                && matches!(
                                    ed.tool.get(),
                                    1 | 2 | 5 | 7 | 11
                                        ..=13 | toolbar::SLICE | toolbar::CODE | toolbar::SPEC
                                ) {
                                (2 * a.0 - b.0, 2 * a.1 - b.1)
                            } else {
                                a
                            };
                            Bounds::from_points(origin, b)
                        });
                        if ed.draft.get() != bounds {
                            ed.draft.set(bounds);
                        }
                        if matches!(ed.tool.get(), 0 | 19) {
                            let ids = if let Some(rect) = bounds {
                                let deep = e.modifiers.cmd || e.modifiers.ctrl;
                                if e.modifiers.shift && !deep {
                                    matching
                                        .with(|scope| ed.region_selection(rect, false, true, scope))
                                } else {
                                    ed.region_selection(rect, deep, e.modifiers.shift, &[])
                                }
                            } else if e.phase == TouchPhase::End
                                && let Some(hit) = ed.pointer_layer(None, sx, sy)
                            {
                                // A cached layer may be visible before its native view mounts.
                                ed.marquee.set(None);
                                start.set(None);
                                press_layer(
                                    ed,
                                    hit,
                                    1,
                                    e.modifiers.cmd || e.modifiers.ctrl,
                                    e.modifiers.shift,
                                );
                                return;
                            } else if e.modifiers.shift {
                                ed.ids()
                            } else {
                                vec![]
                            };
                            if e.phase == TouchPhase::End {
                                batch(|| {
                                    ed.select(ids);
                                    ed.marquee.set(None);
                                })
                            } else {
                                let next = bounds.map(|_| ids.into_iter().collect());
                                if ed.marquee.with_untracked(|old| *old != next) {
                                    ed.marquee.set(next)
                                }
                            }
                        } else if e.phase == TouchPhase::End {
                            ed.draw(a.0 as f32, a.1 as f32, bounds)
                        }
                    }
                    if e.phase == TouchPhase::End {
                        start.set(None);
                        ed.draft.set(None)
                    }
                }
                TouchPhase::Cancel => {}
            }
        })
}
pub fn rubber_band(ed: Editor) -> impl IntoElement {
    // Keep the marquee mounted during the gesture. Only update its bounds.
    let rect = move || ed.draft.get().unwrap_or_default();
    when(
        move || matches!(ed.tool.get(), 0 | 19),
        move || {
            when(
                move || ed.draft.get().is_some(),
                move || {
                    view()
                        .absolute()
                        .pointer_events(PointerEvents::None)
                        .left(move || px((rect().x as f32 - ed.camera.get().0) * ed.zoom_factor()))
                        .top(move || px((rect().y as f32 - ed.camera.get().1) * ed.zoom_factor()))
                        .w(move || px(rect().w as f32 * ed.zoom_factor()))
                        .h(move || px(rect().h as f32 * ed.zoom_factor()))
                        .border_1()
                        .border_color(rgb(BLUE))
                        .bg(rgba(0x0d99ff1c))
                },
            )
        },
    )
    .otherwise(move || {
        dynamic(move || {
            let Some(b) = ed.draft.get() else {
                return view().absolute();
            };
            let z = ed.zoom_factor();
            let c = ed.camera.get();
            view()
                .absolute()
                .pointer_events(PointerEvents::None)
                .left(px((b.x as f32 - c.0) * z))
                .top(px((b.y as f32 - c.1) * z))
                .w(px(b.w as f32 * z))
                .h(px(b.h as f32 * z))
                .border_1()
                .border_color(rgb(BLUE))
                .when(!matches!(ed.tool.get(), 7 | 11..=13), |v| {
                    match ed.tool.get() {
                        2 => v.bg(rgb(drawing::SHAPE_FILL)),
                        5 => v.bg(rgb(drawing::SECTION_FILL)),
                        toolbar::STICKY => v.bg(rgb(drawing::NOTE_FILL)),
                        toolbar::SLICE => v.border_dashed(),
                        toolbar::CODE | toolbar::SPEC => v.bg(rgb(PAPER)),
                        1 => {
                            // A partially overlapping frame stays opaque when released.
                            let mut frame = drawing::new_layer(1, "", ed.page.get());
                            (frame.x, frame.y, frame.w, frame.h) = (b.x, b.y, b.w, b.h);
                            if ed
                                .parent_for(&frame)
                                .is_some_and(|p| ed.layers.with(|ls| ls[p].kind == 1))
                            {
                                v
                            } else {
                                v.bg(rgb(frame.fill))
                            }
                        }
                        _ => v,
                    }
                })
                .when(matches!(ed.tool.get(), 7 | 11..=13), |v| {
                    let mut l = drawing::new_layer(ed.tool.get(), "", 0);
                    l.w = b.w;
                    l.h = b.h;
                    l.stroke = true;
                    l.style.stroke_color = BLUE;
                    drawing::default_polygon(&mut l);
                    v.child(drawing::shape(&l, z))
                })
        })
    })
}
// Content edits cannot add keyframes or restructure the page. In an
// ordinary leaf the only intrinsic dependency is its own text measurement.
// Linked copies and variable overrides retain the full propagation path.
pub(crate) fn change_text(ed: Editor, i: usize, value: &str) {
    let Some(before) = ed.layers.with_untracked(|ls| ls.get(i).cloned()) else {
        return;
    };
    if before.kind != 4 || before.content == value || ed.editing.get_untracked() != Some(i) {
        return;
    }
    let page = ed.page.get_untracked();
    if before.page != page {
        return;
    }
    let linked = before.component
        || before.instance
        || before.source.is_some()
        || before.master_part.is_some()
        || before.library_link.is_some()
        || !before.bindings.is_empty()
        || (before.parent.is_some()
            && ed
                .layers
                .with_untracked(|ls| ls.iter().any(|l| l.master_part.or(l.source) == Some(i))));
    batch(|| {
        if linked {
            ed.layers
                .update(|ls| ls[i].override_fields(|l| l.content = value.into()));
            ed.sync_component(i, &before);
            ed.relayout(None);
            return;
        }
        ed.page_index.with_untracked(|idx| {
            let Some((start, end)) = idx.span(page, i) else {
                return;
            };
            ed.layers.update(|ls| {
                ls[i].override_fields(|l| l.content = value.into());
                let parent_layout = ls[i]
                    .parent
                    .and_then(|p| ls.get(p))
                    .is_some_and(|p| p.is_group || p.style.container);
                if end == start + 1 && !parent_layout && !ls[i].style.container {
                    ls[i].measure_label();
                    return;
                }
                // Constraints may propagate through all ancestors of an auto
                // layout. Sibling top-level frames have no such dependency.
                let mut root = i;
                for _ in 0..ls.len() {
                    let Some(p) = ls[root].parent.filter(|p| idx.span(page, *p).is_some()) else {
                        break;
                    };
                    root = p;
                }
                layout::solve_branch(ls, idx, page, root);
            })
        });
    });
}

pub fn edit_text(ed: Editor, i: usize) -> View {
    let layer = ed.layers.with_untracked(|ls| ls[i].clone());
    let tracking = layer.text_px(document::TextMetric::Tracking);
    let font_size = layer.font_px();
    view().w_full().child(
        input()
            .font_family(layer.font_name().to_owned())
            .font_feature_settings(
                ui::FontFeatureSettings::new(&fonts::features(&layer)).unwrap_or_default(),
            )
            .font_weight(FontWeight(layer.weight() as u16))
            .letter_spacing(move || px(tracking * ed.zoom_factor()))
            .multiline(true)
            .test_id("inline-text")
            .on_selection_change(move |s: &ui::element::Selection| advanced::selection(ed, i, s))
            .auto_focus(true)
            .select_text_on_focus(true)
            .default_value(layer.content.clone())
            .text_size(move || px(font_size * ed.zoom_factor()))
            .text_color(rgb(if layer.filled { layer.fill } else { INK }))
            .on_change(move |s: &str| change_text(ed, i, s))
            .on_submit(move |_: &str| ed.editing.set(None))
            .on_blur(move || ed.editing.set(None)),
    )
}

#[derive(Clone, Copy, Default, PartialEq)]
pub struct Drag {
    insertion: Option<[f32; 4]>,
    absolute: bool,
    pub x: i64,
    pub y: i64,
    guides: [Guides; 2],
    spans: [[Option<(i64, i64)>; 3]; 2],
    spacing: [Option<Spacing>; 2],
}
// All drag, guide and gap coordinates use the same precision as document geometry.
// A half-pixel midpoint must also attract an integer edge (and vice versa).
const UNIT: i64 = 1000;
fn units(px: f64) -> i64 {
    (px * UNIT as f64).round() as i64
}
pub(crate) fn pixels(value: i64) -> f32 {
    (value as f64 / UNIT as f64) as f32
}
type Guides = [Option<i64>; 3];
#[derive(Default)]
struct SnapAxis {
    targets: Vec<i64>,
    spans: std::collections::HashMap<i64, (i64, i64)>,
}
fn anchors(low: i64, high: i64) -> [i64; 3] {
    [low, low + (high - low) / 2, high]
}
impl SnapAxis {
    fn insert(&mut self, low: i64, high: i64) {
        for v in anchors(low, high) {
            self.targets.push(v)
        }
    }
    fn add_box(&mut self, low: i64, high: i64, start: i64, end: i64) {
        self.insert(low, high);
        for anchor in anchors(low, high) {
            self.spans
                .entry(anchor)
                .and_modify(|s| {
                    s.0 = s.0.min(start);
                    s.1 = s.1.max(end)
                })
                .or_insert((start, end));
        }
    }
    fn finish(&mut self) {
        self.targets.sort_unstable();
        self.targets.dedup();
    }
    fn matches(&self, edges: [i64; 3], delta: i64) -> Guides {
        edges.map(|v| {
            let target = v + delta;
            self.targets
                .binary_search(&target)
                .is_ok()
                .then_some(target)
        })
    }
    // Only move the grabbed edge. A center match needs twice its displacement
    // because the opposite edge remains stationary.
    fn resize(&self, pos: &mut i32, size: &mut i32, side: i32, tolerance: i32) -> Guides {
        let edge = if side < 0 { *pos } else { *pos + *size };
        let center = *pos * 2 + *size;
        let mut best = None;
        for (point, scale) in [
            (i64::from(edge) * UNIT, UNIT),
            (i64::from(center) * UNIT / 2, UNIT / 2),
        ] {
            let points = &self.targets;
            let n = points.partition_point(|&x| x < point);
            for &target in &points[n.saturating_sub(1)..(n + 1).min(points.len())] {
                if (target - point) % scale != 0 {
                    continue;
                }
                let delta = ((target - point) / scale) as i32;
                if delta.abs() > tolerance || !(1..=100000).contains(&(*size + side * delta)) {
                    continue;
                }
                let low = *pos + if side < 0 { delta } else { 0 };
                let high = low + *size + side * delta;
                let guides =
                    self.matches(anchors(i64::from(low) * UNIT, i64::from(high) * UNIT), 0);
                let rank = (delta.abs(), guides.iter().filter(|g| g.is_none()).count());
                if best.is_none_or(|(r, _, _)| rank < r) {
                    best = Some((rank, delta, guides))
                }
            }
        }
        if let Some((_, delta, guides)) = best {
            *size += side * delta;
            if side < 0 {
                *pos += delta
            }
            guides
        } else {
            [None; 3]
        }
    }
    fn nearest(&self, edges: [i64; 3], tolerance: i64) -> (i64, Guides) {
        let mut best = None;
        // Check both neighbours per anchor. Equal-distance ties favour simultaneous
        // matches, then the midpoint. A closer line always wins over a farther one.
        for v in edges {
            let points = &self.targets;
            let idx = points.partition_point(|&p| p < v);
            for &target in &points[idx.saturating_sub(1)..(idx + 1).min(points.len())] {
                let delta = target - v;
                if delta.abs() > tolerance {
                    continue;
                }
                let guides = self.matches(edges, delta);
                if delta == 0 {
                    return (0, guides);
                }
                let rank = (
                    delta.abs(),
                    guides.iter().filter(|v| v.is_none()).count(),
                    guides[1].is_none(),
                );
                if best.is_none_or(|(prev, _, _)| rank < prev) {
                    best = Some((rank, delta, guides))
                }
            }
        }
        best.map_or((0, [None; 3]), |(_, delta, guides)| (delta, guides))
    }
}
#[derive(Default)]
struct SnapIndex {
    bounds: [i64; 4],
    axes: [SnapAxis; 2],
    siblings: Vec<[i64; 4]>,
    gutters: [Vec<Gutter>; 2],
    edges: [spacing::Edges; 2],
}
impl SnapIndex {
    fn build(ed: Editor, include_spacing: bool) -> Self {
        // There are no stationary neighbours to snap to.
        if ed.whole_page_move() {
            return Self::default();
        }
        let mut index = Self {
            bounds: [i64::MAX, i64::MAX, i64::MIN, i64::MIN],
            ..Default::default()
        };
        let ids = ed.layers.with_untracked(|ls| {
            ed.ids()
                .into_iter()
                .filter(|&i| !ls[i].locked)
                .collect::<Vec<_>>()
        });
        if ids.is_empty() {
            return Self::default();
        }
        let mut moving = vec![false; ed.layers.with_untracked(Vec::len)];
        for i in ed.branch_of(ids.clone()) {
            moving[i] = true;
        }
        let camera = ed.camera.get();
        let z = ed.zoom_factor();
        let [_, _, w, h] = ed.canvas_viewport();
        let width = (w + 32.) / (2. * z);
        let height = (h + 32.) / (2. * z);
        ed.layers.with_untracked(|ls| {
            let edges = |l: &Layer| layout::world_edges(l).map(units);
            let parent = ls[ids[0]].parent;
            let same_parent = ids.iter().all(|&i| ls[i].parent == parent);
            for i in ids {
                let b = edges(&ls[i]);
                for a in 0..2 {
                    index.bounds[a] = index.bounds[a].min(b[a]);
                    index.bounds[a + 2] = index.bounds[a + 2].max(b[a + 2]);
                }
            }
            for j in ed.nearby([
                camera.0 - width,
                camera.1 - height,
                camera.0 + width,
                camera.1 + height,
            ]) {
                let l = &ls[j];
                // Nested decorations in unrelated frames should not steal an alignment.
                if moving[j]
                    || !l.visible
                    || (same_parent && l.parent != parent && Some(j) != parent)
                {
                    continue;
                }
                let [x, y, r, b] = edges(l);
                if x as f32 > UNIT as f32 * (camera.0 + width)
                    || (r as f32) < UNIT as f32 * (camera.0 - width)
                    || y as f32 > UNIT as f32 * (camera.1 + height)
                    || (b as f32) < UNIT as f32 * (camera.1 - height)
                    || ed.ancestors_match(j, |_, l| !l.visible)
                {
                    continue;
                }
                if include_spacing && same_parent && l.parent == parent {
                    index.siblings.push([x, y, r, b]);
                }
                index.axes[0].add_box(x, r, y, b);
                index.axes[1].add_box(y, b, x, r);
            }
        });
        for axis in &mut index.axes {
            axis.finish()
        }
        index.edges = std::array::from_fn(|a| spacing::Edges::build(&index.siblings, a));
        index.gutters = std::array::from_fn(|a| gutters(&index.siblings, a));
        index
    }
    fn snap(&self, mut d: Drag, z: f32, constrain: bool) -> Drag {
        let [x, y, r, b] = self.bounds;
        let bounds = [x + d.x, y + d.y, r + d.x, b + d.y];
        for (a, offset) in [&mut d.x, &mut d.y].into_iter().enumerate() {
            let edges = anchors(self.bounds[a], self.bounds[a + 2]).map(|v| v + *offset);
            let tolerance = if constrain && *offset == 0 {
                0
            } else {
                units(4. / z as f64)
            };
            let (delta, guides) = self.axes[a].nearest(edges, tolerance);
            if let Some((step, gaps)) =
                self.edges[a].spacing(bounds, &self.siblings, &self.gutters[a], a, tolerance)
                && (guides == [None; 3] || step.abs() <= delta.abs())
            {
                *offset += step;
                d.spacing[a] = Some(gaps);
                d.guides[a] = self.axes[a].matches(edges, step);
            } else {
                *offset += delta;
                d.guides[a] = guides;
            }
        }
        let snapped = [x + d.x, y + d.y, r + d.x, b + d.y];
        self.set_spans(&mut d, snapped);
        d
    }
    // Use the final geometry on both axes, including any perpendicular snap.
    fn set_spans(&self, drag: &mut Drag, bounds: [i64; 4]) {
        for a in 0..2 {
            let cross = 1 - a;
            drag.spans[a] = drag.guides[a].map(|g| {
                let &(start, end) = self.axes[a].spans.get(&g?)?;
                Some((start.min(bounds[cross]), end.max(bounds[cross + 2])))
            });
        }
    }

    fn resize_spans(&self, drag: &mut Drag, bounds: Bounds) {
        let [x, y, w, h] = [bounds.x, bounds.y, bounds.w, bounds.h].map(|v| i64::from(v) * UNIT);
        self.set_spans(drag, [x, y, x + w, y + h]);
    }
}

#[test]
fn resize_guides_stop_at_aligned_objects() {
    let mut index = SnapIndex::default();
    index.axes[0].add_box(units(30.), units(60.), units(-20.), units(10.));
    index.axes[1].add_box(units(75.), units(90.), units(40.), units(100.));
    let mut drag = Drag::default();
    drag.guides[0][2] = Some(units(30.));
    drag.guides[1][2] = Some(units(75.));
    index.resize_spans(
        &mut drag,
        Bounds {
            x: -5,
            y: 25,
            w: 35,
            h: 50,
        },
    );
    assert_eq!(drag.spans[0][2], Some((units(-20.), units(75.))));
    assert_eq!(drag.spans[1][2], Some((units(-5.), units(100.))));
    assert_eq!(drag.spans[0][1], None);
}

#[test]
fn resize_snaps_both_directions_without_moving_opposite_edge() {
    let mut axis = SnapAxis::default();
    axis.insert(10000, 50000);
    axis.finish();
    let (mut pos, mut size) = (10, 38);
    assert_eq!(
        axis.resize(&mut pos, &mut size, 1, 4),
        [Some(10000), Some(30000), Some(50000)]
    );
    assert_eq!((pos, size), (10, 40));
    pos = 13;
    size = 37;
    axis.resize(&mut pos, &mut size, -1, 4);
    assert_eq!((pos, size), (10, 40));
}
#[test]
fn aligned_edges_and_half_pixel_centers() {
    let mut axis = SnapAxis::default();
    axis.insert(20, 62);
    axis.finish();
    assert_eq!(
        axis.nearest([16, 37, 58], 4),
        (4, [Some(20), Some(41), Some(62)])
    );
    assert_eq!(axis.nearest([16, 37, 58], 1), (0, [None; 3]));
    assert_eq!(axis.nearest([31, 41, 51], 4), (0, [None, Some(41), None]));
    assert_eq!(axis.nearest([30, 40, 50], 4), (1, [None, Some(41), None]));
}
#[test]
fn simultaneous_alignment_breaks_ties_without_defeating_axis_lock() {
    let mut index = SnapIndex {
        bounds: [0, 0, 40, 40],
        ..Default::default()
    };
    for axis in &mut index.axes {
        axis.insert(-2, -2);
        axis.insert(2, 82);
        axis.finish()
    }
    let d = index.snap(Drag::default(), 1., false);
    assert_eq!((d.x, d.y), (2, 2));
    assert_eq!(d.guides[0], [Some(2), None, Some(42)]);
    let constrained = index.snap(
        Drag {
            x: 1,
            ..Default::default()
        },
        1.,
        true,
    );
    assert_eq!(constrained.y, 0);
    assert_eq!(constrained.guides[1], [None; 3]);
}

#[test]
fn center_odd_frame_and_fractional_child_at_high_zoom() {
    let mut index = SnapIndex {
        bounds: [units(40.25), units(21.), units(60.25), units(59.)],
        ..Default::default()
    };
    index.axes[0].add_box(0, units(101.), 0, units(81.));
    index.axes[1].insert(0, units(81.));
    for axis in &mut index.axes {
        axis.finish()
    }
    let d = index.snap(Drag::default(), 8., false);
    assert_eq!((d.x, d.y), (250, 500));
    assert_eq!(d.spans[0][1], Some((0, 81000)));
    assert_eq!(
        d.guides,
        [[None, Some(50500), None], [None, Some(40500), None]]
    );
    let horizontal = index.snap(
        Drag {
            x: 100,
            ..Default::default()
        },
        8.,
        true,
    );
    assert_eq!((horizontal.x, horizontal.y), (250, 0));
    assert!(index.snap(Drag::default(), 20., false) == Drag::default());
}
impl Editor {
    pub fn in_unclipped_branch(self, i: usize) -> bool {
        self.unclipped.get().is_some_and(|root| {
            i == root
                || self
                    .page_index
                    .with(|idx| idx.contains(self.page.get(), root, i))
        })
    }
    // Jump over descendants using the page's contiguous subtree spans.
    // Reject partial selections, locked roots and malformed hierarchies.
    pub(crate) fn whole_page_move(self) -> bool {
        if self.others.with(Vec::is_empty) || self.selected.get().is_none() {
            return false;
        }
        let page = self.page.get();
        self.page_index.with(|index| {
            let Some(order) = index.pages.get(&page) else {
                return false;
            };
            self.layers.with(|ls| {
                let mut cursor = 0;
                let mut roots = 0;
                while let Some(&id) = order.get(cursor) {
                    if !self.contains(id)
                        || !ls.get(id).is_some_and(|l| l.parent.is_none() && !l.locked)
                    {
                        return false;
                    }
                    let Some((start, end)) = index.span(page, id) else {
                        return false;
                    };
                    if start != cursor || end <= cursor {
                        return false;
                    }
                    cursor = end;
                    roots += 1;
                }
                roots == self.others.with(Vec::len) + 1
            })
        })
    }
    pub(crate) fn moves_with_selection(self, i: usize) -> bool {
        if self.others.with(Vec::is_empty) {
            let Some(root) = self.selected.get() else {
                return false;
            };
            return self
                .page_index
                .with(|idx| idx.contains(self.page.get(), root, i))
                && self.layers.with(|ls| !ls[root].locked);
        }
        self.contains(i) && self.layers.with(|ls| ls.get(i).is_some_and(|l| !l.locked))
            || self.ancestors_match(i, |p, f| self.contains(p) && !f.locked)
    }
    pub fn offset(self, i: usize) -> (f32, f32) {
        if self.preview.get() {
            let (x, y) = self.slide_scroll.with(|s| s.offset(i));
            return (x as f32, y as f32);
        }
        if self.layer_dragging.get() && self.moves_with_selection(i) {
            let d = self.drag.get();
            (pixels(d.x), pixels(d.y))
        } else {
            (0., 0.)
        }
    }
}
#[derive(Clone, Copy)]
pub enum DragSource {
    Body,
    Handle,
}

pub fn move_layer(ed: Editor, i: usize, source: DragSource) -> impl Fn(&TouchEvent) {
    let pull = vector::bend_drag(ed, i, None);
    let crop_start = signal([50, 50]);
    let previous = std::cell::Cell::new(None);
    let index = std::cell::RefCell::new(None::<SnapIndex>);
    let frames = std::cell::RefCell::new(None::<tree::DropWindow>);
    let target = signal(None::<usize>);
    let start = signal(None::<(f32, f32)>);
    move |e: &TouchEvent| {
        if ed.preview.get() {
            if e.phase == TouchPhase::Cancel {
                start.set(None);
                return;
            }
            if let Some(p) = e.points.first() {
                let pos = (p.page.x.0, p.page.y.0);
                if e.phase == TouchPhase::Start {
                    start.set(Some(pos));
                    prototype::trigger(ed, i, document::Trigger::Press)
                } else if let Some((x, y)) = start.get()
                    && (pos.0 - x).hypot(pos.1 - y) >= 6.
                {
                    start.set(None);
                    prototype::trigger(ed, i, document::Trigger::Drag)
                }
            }
            if e.phase == TouchPhase::End {
                start.set(None)
            }
            return;
        }
        if vector::bending(ed, i) {
            pull(e);
            return;
        }
        if ed.motion.mode.get() == 3 || ed.editing.get() == Some(i) {
            return;
        }
        if e.phase == TouchPhase::Cancel {
            start.set(None);
            ed.drag.set(Drag::default());
            return;
        }
        let Some(p) = e.points.first() else { return };
        let (x, y) = (p.page.x.0, p.page.y.0);
        if ed.tool.get() == toolbar::COPY_COLORS
            || ed.path_preview.get().is_some()
            || vector::editing(ed, i)
        {
            start.set(None);
            return;
        }
        if e.phase == TouchPhase::Start {
            index.replace(None);
            frames.replace(None);
            previous.set(None);
            target.set(None);
            crop_start.set(ed.layers.with_untracked(|ls| ls[i].style.crop_position));
            ed.ui.cancelled.set(false);
            start.set(Some((x, y)));
            return;
        }
        let Some((sx, sy)) = start.get() else { return };
        if ed.ui.cancelled.get() {
            start.set(None);
            return;
        }
        let end = e.phase == TouchPhase::End;
        if end {
            start.set(None);
        }
        if (x - sx).abs().max((y - sy).abs()) < 3. {
            previous.set(None);
            if ed.drag.get() != Drag::default() {
                ed.drag.set(Drag::default());
            }
            return;
        }
        if ed.ui.crop.with(|v| v.as_ref().is_some_and(|t| t.0 == i)) {
            let l = ed.get(i);
            if let Some(img) = &l.style.bitmap {
                let [_, _, w, h] = img.placement(&l);
                let mut pos = crop_start.get();
                for (axis, d, excess) in [(0, x - sx, w - l.w as f32), (1, y - sy, h - l.h as f32)]
                {
                    if excess > 0.01 {
                        pos[axis] = (pos[axis] as f32 - d * 100. / (ed.zoom_factor() * excess))
                            .round()
                            .clamp(0., 100.) as i32
                    }
                }
                if pos != l.style.crop_position {
                    ed.layers.update(|ls| ls[i].style.crop_position = pos)
                }
            }
            return;
        }
        let i = if let Some(j) = target.get() {
            j
        } else {
            let Some(hit) = ed.resolve_pointer(Some(i), sx, sy, source) else {
                return;
            };
            let j = ed.canvas_target(hit, e.modifiers.cmd || e.modifiers.ctrl, false);
            if !ed.contains(j) {
                ed.pick(j, e.modifiers.shift);
                ed.reveal_layer(j)
            }
            target.set(Some(j));
            j
        };
        if !ed.contains(i) {
            ed.drag.set(Drag::default());
            return;
        }
        let z = ed.zoom_factor();
        let quantize = |distance: f32, axis| {
            let delta = distance as f64 / z as f64;
            units(if ed.options.pixel_snap.get() && distance != 0. {
                let start = ed.layers.with_untracked(|ls| ls[i].exact(axis));
                (start + delta).round() - start
            } else {
                delta
            })
        };
        let mut d = Drag {
            x: quantize(x - sx, 0),
            y: quantize(y - sy, 1),
            ..Drag::default()
        };
        if e.modifiers.shift {
            if d.x.abs() > d.y.abs() {
                d.y = 0
            } else {
                d.x = 0
            }
        }
        let snap = ed.options.snap.get() && !e.modifiers.cmd && !e.modifiers.ctrl;
        // Trackpads can send several samples for the same snapped document
        // coordinate. Always process release and modifier changes.
        let sample = (
            d.x,
            d.y,
            z,
            snap,
            e.modifiers.shift,
            e.modifiers.alt,
            e.modifiers.cmd || e.modifiers.ctrl,
        );
        if !end && previous.replace(Some(sample)) == Some(sample) {
            return;
        }
        if snap {
            d = index
                .borrow_mut()
                .get_or_insert_with(|| SnapIndex::build(ed, true))
                .snap(d, z, e.modifiers.shift);
        }
        if !e.modifiers.alt && ed.others.with(Vec::is_empty) && !ed.motion.recording() {
            d.absolute = (e.modifiers.cmd || e.modifiers.ctrl)
                && ed.layers.with_untracked(|ls| {
                    let l = &ls[i];
                    !l.locked
                        && l.master_part.is_none()
                        && l.parent
                            .is_some_and(|p| ls[p].style.container && !ls[p].locked)
                });
            if !end && !d.absolute {
                d.insertion = ed.insertion_hint(
                    i,
                    [d.x as f64 / UNIT as f64, d.y as f64 / UNIT as f64],
                    &mut frames.borrow_mut(),
                );
            }
        }
        if end {
            index.replace(None);
            frames.replace(None);
            // Clear the preview offset and commit the new hierarchy in one frame.
            batch(|| {
                ed.drag.set(Drag::default());
                let dx = d.x as f64 / UNIT as f64;
                let dy = d.y as f64 / UNIT as f64;
                if e.modifiers.alt {
                    ed.duplicate(Some([dx, dy]));
                } else if d.x != 0 || d.y != 0 {
                    if let Err(reason) = ed.translate_precise(dx, dy, true) {
                        ed.notify(reason);
                        return;
                    }
                    if d.absolute {
                        ed.layers.update(|ls| {
                            ls[i].style.absolute = true;
                            layout::normalize_child_sizing(&mut ls[i], true);
                        });
                        ed.relayout_local(i, None);
                    } else if !ed.motion.recording() && !ed.whole_page_move() {
                        // Translating all roots preserves every relative layout.
                        ed.drop_selection()
                    }
                }
            })
        } else if ed.drag.get() != d {
            ed.drag.set(d)
        }
    }
}
pub fn guides(ed: Editor) -> AnyElement {
    let guides = computed(move || {
        ed.drag
            .with(|d| (d.guides, d.spacing, d.spans, d.insertion, d.absolute))
    });
    dynamic(move || {
        let ([gx, gy], gaps, spans, marker, absolute) = guides.get();
        if let Some([x, y, w, h]) = marker {
            let c = ed.camera.get();
            let z = ed.zoom_factor();
            return view()
                .absolute()
                .pointer_events(PointerEvents::None)
                .test_id("Flow insertion")
                .left(px((x - c.0) * z - if w == 0. { 1. } else { 0. }))
                .top(px((y - c.1) * z - if h == 0. { 1. } else { 0. }))
                .w(px((w * z).max(2.)))
                .h(px((h * z).max(2.)))
                .rounded(px(1.))
                .bg(rgb(BLUE));
        }
        if absolute && let Some(i) = ed.selected.get() {
            let l = ed.get(i);
            let (dx, dy) = ed.offset(i);
            let z = ed.zoom_factor();
            let c = ed.camera.get();
            return view()
                .absolute()
                .pointer_events(PointerEvents::None)
                .left(px((l.x as f32 + dx - c.0) * z))
                .top(px((l.y as f32 + dy - c.1) * z - 24.))
                .bg(rgb(BLUE))
                .rounded(px(4.))
                .px(px(6.))
                .py(px(3.))
                .child(
                    text(tr("Absolute position"))
                        .text_size(px(11.))
                        .text_color(rgb(0xffffff)),
                );
        }
        if gx == [None; 3] && gy == [None; 3] && gaps == [None; 2] {
            return view().absolute().pointer_events(PointerEvents::None);
        }
        let c = ed.camera.get();
        let z = ed.zoom_factor();
        const ALIGN: u32 = 0xf24822;
        let mut v = view().absolute().pointer_events(PointerEvents::None);
        for gap in gaps.into_iter().flatten() {
            for Measure {
                axis,
                lo,
                hi,
                cross,
            } in gap
            {
                let horizontal = axis == 0;
                let cross = (pixels(cross) - if horizontal { c.1 } else { c.0 }) * z;
                let start = (pixels(lo) - if horizontal { c.0 } else { c.1 }) * z;
                let length = pixels(hi - lo);
                let span = length * z;
                let (x, y, w, h) = if horizontal {
                    (start, cross, span, 1.)
                } else {
                    (cross, start, 1., span)
                };
                v = v
                    .child(
                        view()
                            .absolute()
                            .left(px(x))
                            .top(px(y))
                            .w(px(w))
                            .h(px(h))
                            .bg(rgb(0xf24885)),
                    )
                    .child(
                        center()
                            .absolute()
                            .test_id("Equal spacing")
                            .left(px(x + w / 2. - 22.))
                            .top(px(y + h / 2. - 9.))
                            .w(px(44.))
                            .h(px(18.))
                            .child(
                                text(length.to_string())
                                    .text_size(px(10.))
                                    .font_family("Inter")
                                    .text_color(rgb(PAPER))
                                    .bg(rgb(0xd82b71))
                                    .px(px(4.))
                                    .rounded(px(3.)),
                            ),
                    );
            }
        }
        // Snap overlays live in screen space. Merge shared corner markers
        // when horizontal and vertical guides meet.
        let mut marks = Vec::new();
        for (axis, lines) in [gx, gy].into_iter().enumerate() {
            let vertical = axis == 0;
            for (k, guide) in lines.into_iter().enumerate() {
                let (Some(value), Some((lo, hi))) = (guide, spans[axis][k]) else {
                    continue;
                };
                if lines[..k].contains(&guide) {
                    continue;
                }
                let at = ((pixels(value) - [c.0, c.1][axis]) * z).round();
                let [start, end] = [lo, hi].map(|n| ((pixels(n) - [c.1, c.0][axis]) * z).round());
                let (x, y, w, h) = if vertical {
                    (at, start, 1., end - start)
                } else {
                    (start, at, end - start, 1.)
                };
                v = v.child(
                    view()
                        .absolute()
                        .test_id(if vertical {
                            "Snap vertical"
                        } else {
                            "Snap horizontal"
                        })
                        .left(px(x))
                        .top(px(y))
                        .w(px(w))
                        .h(px(h))
                        .bg(rgb(ALIGN)),
                );
                for pos in [start, end] {
                    let point = if vertical { (at, pos) } else { (pos, at) };
                    if !marks.contains(&point) {
                        marks.push(point);
                    }
                }
            }
        }
        for (x, y) in marks {
            for angle in [-45., 45.] {
                v = v.child(
                    view()
                        .absolute()
                        .left(px(x - 3.))
                        .top(px(y))
                        .w(px(7.))
                        .h(px(1.))
                        .bg(rgb(ALIGN))
                        .rotate(deg(angle)),
                );
            }
        }
        v
    })
}

// Always transform the drag-start geometry so rounding never accumulates.
fn scaled(mut l: Layer, anchor: (i32, i32), factor: f32) -> Layer {
    let n = |v: i32| (v as f32 * factor).round() as i32;
    let coord = |v: i32, a: i32| {
        a.saturating_add(n(v.saturating_sub(a)))
            .clamp(-9999999, 9999999)
    };
    let dim = |v| n(v).clamp(1, 100000);
    let space = |v| n(v).clamp(0, 10000);
    l.x = coord(l.x, anchor.0);
    l.y = coord(l.y, anchor.1);
    l.w = dim(l.w);
    l.h = dim(l.h);
    l.radius = space(l.radius);
    l.scale_text_metrics(factor);
    l.gap = n(l.gap).clamp(-10000, 10000);
    let s = &mut l.style;
    s.corners = s.corners.map(|a| a.map(space));
    s.insets = s.insets.map(|a| a.map(space));
    s.minimum = s.minimum.map(|v| n(v).clamp(0, 100000));
    s.maximum = s.maximum.map(|v| if v == 0 { 0 } else { dim(v) });
    s.padding = space(s.padding);
    s.gap_y = space(s.gap_y);
    s.set_stroke_width(s.stroke_width() * factor);
    s.blur = n(s.blur).clamp(0, 256);
    s.spread = n(s.spread).clamp(-256, 256);
    s.offset_x = n(s.offset_x).clamp(-99999, 99999);
    s.offset_y = n(s.offset_y).clamp(-99999, 99999);
    for k in &mut s.keys {
        k.x = coord(k.x, anchor.0);
        k.y = coord(k.y, anchor.1);
        k.w = dim(k.w);
        k.h = dim(k.h);
    }
    l
}
#[test]
fn scale_keeps_anchor_and_scales_child_metrics() {
    let mut l = Layer::new("Title", 0);
    (l.x, l.y, l.w, l.h) = (20, 30, 80, 20);
    l.font_size = 12;
    l.style.insets = Some([1, 2, 3, 4]);
    let result = scaled(l, (100, 50), 2.);
    assert_eq!((result.x, result.y, result.w, result.h), (-60, 10, 160, 40));
    assert_eq!(result.font_size, 24);
    assert_eq!(result.style.insets, Some([2, 4, 6, 8]));
}

mod scrollbars;
pub use scrollbars::scrollbars;

mod spacing;
use spacing::{Gutter, Measure, Spacing, gutters};
