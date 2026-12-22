use super::*;

mod curves;
mod layout_preview;
mod line;
mod primitives;
mod radius;

pub(super) use curves::curve_handles;
use line::line_handles;
pub(super) use micron_document::resize::resized;
use micron_document::resize::rotated;
use primitives::primitive_handles;
use radius::radius_handles;

pub(super) fn corner(color: u32) -> View {
    view()
        .w(px(8.))
        .h(px(8.))
        .border_1()
        .border_color(rgb(color))
        .bg(rgb(PAPER))
        .pointer_events(PointerEvents::None)
}

pub(super) fn dimension_badge(color: u32, dimensions: impl Fn() -> String + 'static) -> View {
    center()
        .test_id("Selection size")
        .absolute()
        .left(relative(0.5))
        .ml(px(-56.))
        .top(relative(1.))
        .mt(px(7.))
        .w(px(112.))
        .pointer_events(PointerEvents::None)
        .child(
            text(dimensions)
                .number_of_lines(1)
                .font_family("Inter")
                .font_weight(FontWeight::MEDIUM)
                .text_size(px(11.))
                .bg(rgb(color))
                .text_color(rgb(PAPER))
                .rounded(px(3.))
                .px(px(4.))
                .py(px(1.)),
        )
}
fn constraint_guides(ed: Editor, i: usize) -> View {
    let mut v = view().absolute().pointer_events(PointerEvents::None);
    if !ed.others.with(Vec::is_empty) || ed.drag.get() != Drag::default() || ed.motion.sampling() {
        return v;
    }
    let l = ed.get(i);
    let Some(parent) = l.parent else { return v };
    let frame = ed.get(parent);
    if frame.kind != 1
        || frame.is_group
        || (frame.style.container && !l.style.absolute)
        || l.angle != 0
        || frame.angle != 0
        || l.kind == document::SLICE_KIND
    {
        return v;
    }
    let z = ed.zoom_factor();
    for axis in 0..2 {
        let rule = l.style.constraints[axis];
        let low = (frame.exact(axis) - l.exact(axis)) as f32 * z;
        let high = low + frame.exact(axis + 2) as f32 * z;
        let size = l.exact(axis + 2) as f32 * z;
        let mid = l.exact(3 - axis) as f32 * z / 2.;
        for (side, a, b) in [
            (0, low, 0.),
            (1, size, high),
            (2, (low + high) / 2., size / 2.),
        ] {
            if side != rule && !(side < 2 && rule == 3) {
                continue;
            }
            let start = a.min(b);
            let len = (a - b).abs();
            if len < 1. {
                continue;
            }
            let line = view().absolute().border_dashed().border_color(rgb(BLUE));
            v = v.child(if axis == 0 {
                line.left(px(start)).top(px(mid)).w(px(len)).border_t_1()
            } else {
                line.left(px(mid)).top(px(start)).h(px(len)).border_l_1()
            });
        }
    }
    v
}
pub(super) fn selection_actions(ed: Editor, color: u32, frame: bool) -> View {
    let action = |id: &'static str, glyph: &'static str| {
        button()
            .test_id(&format!("selection-{id}"))
            .tooltip(tip(id))
            .w(px(18.))
            .h(px(18.))
            .child(icon(glyph, 14., color))
    };
    row()
        .absolute()
        .right(px(-3.))
        .top(px(-23.))
        .child(action("Actions…", glyph!("nav-agents")).on_press(move || ed.popup.set("Actions…")))
        .when(frame, |v| {
            v.child(
                action("Build with code", glyph!("code"))
                    .on_press(move || chrome::ask_agent(ed, tr("Build with code"))),
            )
        })
}

// Selection labels live in screen axes. Only the grips and guides use the layer transform.
pub(crate) fn screen_bounds(w: f32, h: f32, angle: i32) -> [f32; 4] {
    let (width, height) = match angle.rem_euclid(180) {
        0 => (w, h),
        90 => (h, w),
        degrees => {
            let (sin, cos) = (degrees as f32).to_radians().sin_cos();
            (w * cos.abs() + h * sin.abs(), w * sin.abs() + h * cos.abs())
        }
    };
    [(w - width) * 0.5, (h - height) * 0.5, width, height]
}

fn screen_overlay(bounds: impl Fn() -> [f32; 4] + 'static) -> View {
    let rect = computed(bounds);
    view()
        .absolute()
        .pointer_events(PointerEvents::BoxNone)
        .left(move || px(rect.get()[0]))
        .top(move || px(rect.get()[1]))
        .w(move || px(rect.get()[2]))
        .h(move || px(rect.get()[3]))
}

#[test]
fn selection_overlay_tracks_rotated_extents() {
    for a in [-180, 0, 180, 360] {
        assert_eq!(screen_bounds(284., 117., a), [0., 0., 284., 117.]);
    }
    for a in [-90, 90, 270] {
        assert_eq!(screen_bounds(284., 117., a), [83.5, -83.5, 117., 284.]);
    }
    let [x, y, w, h] = screen_bounds(100., 60., 45);
    assert!((w - 80. * 2f32.sqrt()).abs() < 0.001 && (w - h).abs() < 0.001);
    assert_eq!((x + w / 2., y + h / 2.), (50., 30.));
}

pub fn handles(ed: Editor, i: usize) -> View {
    let layer = ed.get(i);
    let color = selection_color(&layer);
    if micron_vector::shapes::length(&layer).is_some() && ed.tool.get() == 0 {
        return line_handles(ed, i, color);
    }
    let local = move || {
        view()
            .absolute()
            .w_full()
            .h_full()
            .pointer_events(PointerEvents::BoxNone)
            .rotate(move || deg(motion::world_pose(ed, i).angle as f32))
    };
    let size = (layer.w, layer.h);
    view()
        .absolute()
        .w_full()
        .h_full()
        .pointer_events(PointerEvents::BoxNone)
        .child(
            local().children(
                [
                    (-1, -1),
                    (0, -1),
                    (1, -1),
                    (-1, 0),
                    (1, 0),
                    (-1, 1),
                    (0, 1),
                    (1, 1),
                ]
                .into_iter()
                .map(move |(x, y)| {
                    let origin = signal(None::<(f32, f32, Bounds)>);
                    let started = std::cell::Cell::new(false);
                    let preview = std::cell::RefCell::new(None);
                    let last = std::cell::Cell::new(None);
                    let smart = std::cell::RefCell::new(None);
                    let descendants = std::cell::RefCell::new(Vec::new());
                    let originals = signal(Vec::<(usize, Layer)>::new());
                    let index = std::cell::RefCell::new(None::<SnapIndex>);
                    let edge = center().absolute();
                    let edge = if x == 0 && size.0 as f32 * ed.zoom_factor() > 36. {
                        edge.left(px(8.)).right(px(8.))
                    } else {
                        edge.w(px(12.))
                            .left(relative((x + 1) as f32 / 2.))
                            .ml(px(-6.))
                    };
                    let edge = if y == 0 && size.1 as f32 * ed.zoom_factor() > 36. {
                        edge.top(px(8.)).bottom(px(8.))
                    } else {
                        edge.h(px(12.))
                            .top(relative((y + 1) as f32 / 2.))
                            .mt(px(-6.))
                    };
                    edge.test_id(&format!("resize-{i}-{x}-{y}"))
                        .on_press(move |e: &PressEvent| {
                            if e.clicks == 2
                                && (x == 0 || y == 0)
                                && ed.tool.get() != 19
                                && !ed.motion.recording()
                            {
                                let mode = if e.modifiers.alt {
                                    layout::Size::Fill
                                } else {
                                    layout::Size::Hug
                                };
                                origin.set(None);
                                ed.finish_resize(false);
                                ed.set_sizing(&[i], usize::from(x == 0), mode);
                            }
                        })
                        .cursor(resize_cursor(x, y))
                        .on_context_menu(move |e: &ContextMenuEvent| ed.context(Some(i), e))
                        .on_touch(move |e: &TouchEvent| {
                            if e.phase == TouchPhase::Cancel
                                || (e.phase != TouchPhase::Start && ed.ui.cancelled.get())
                            {
                                origin.set(None);
                                preview.take();
                                smart.replace(None);
                                originals.set(vec![]);
                                index.replace(None);
                                ed.finish_resize(true);
                                return;
                            }
                            let Some(p) = e.points.first() else { return };
                            let (px, py) = (p.page.x.0, p.page.y.0);
                            match e.phase {
                                TouchPhase::Start => {
                                    preview.take();
                                    last.set(None);
                                    smart.replace(None);
                                    if ed.tool.get() == 0
                                        && !ed.motion.recording()
                                        && ed.ui.smart_marks.with(|m| m.contains(&i))
                                    {
                                        let mut marks = ed.ui.smart_marks.get();
                                        if marks.len() > 1
                                            && (0..2).any(|a| {
                                                ed.smart_spacing(a).is_some_and(|p| p.grid())
                                            })
                                        {
                                            marks = vec![i];
                                        }
                                        match ed.smart_resize_plan(&marks) {
                                            Ok(plan) => {
                                                smart.replace(Some(plan));
                                            }
                                            Err(reason) => {
                                                ed.notify(reason);
                                                return;
                                            }
                                        }
                                    }
                                    if ed.tool.get() == 19 {
                                        let ids = ed.branch_of(vec![i]);
                                        originals.set(ed.layers.with_untracked(|ls| {
                                            ids.into_iter().map(|j| (j, ls[j].clone())).collect()
                                        }));
                                    }
                                    index.replace(None);
                                    let mut b = ed.bounds(&[i]).unwrap();
                                    if ed.motion.recording() && ed.tool.get() != 19 {
                                        let mut l = ed.get(i);
                                        ed.motion.sample_into(&mut l);
                                        (b.x, b.y, b.w, b.h) = (l.x, l.y, l.w, l.h);
                                    }
                                    if ed.get(i).kind == 1 {
                                        *descendants.borrow_mut() = ed.branch_of(vec![i]);
                                    }
                                    origin.set(Some((px, py, b)));
                                    ed.ui.cancelled.set(false);
                                    started.set(false)
                                }
                                TouchPhase::Move | TouchPhase::End | TouchPhase::Cancel => {
                                    let Some((sx, sy, b)) = origin.get() else {
                                        return;
                                    };
                                    // Snapshot only on a real drag. A press can still turn
                                    // into a double-click or a small amount of hand jitter.
                                    if !started.get() {
                                        if (px - sx).hypot(py - sy) < 2. {
                                            if e.phase == TouchPhase::End {
                                                origin.set(None);
                                                originals.set(vec![]);
                                            }
                                            return;
                                        }
                                        ed.ui.resizing.set(Some(ed.snapshot()));
                                        started.set(true);
                                    }
                                    let z = ed.zoom_factor();
                                    if !originals.with(Vec::is_empty) {
                                        let angle = ed.get(i).angle as f32;
                                        let (u, v) =
                                            rotated(((px - sx) / z, (py - sy) / z), -angle);
                                        let (dx, dy) = (u * x as f32, v * y as f32);
                                        let bw = if x == 0 { 0. } else { b.w as f32 };
                                        let bh = if y == 0 { 0. } else { b.h as f32 };
                                        let factor = (1.
                                            + (dx * bw + dy * bh) / (bw * bw + bh * bh).max(1.))
                                        .clamp(0.001, 100000. / b.w.max(b.h).max(1) as f32);
                                        let (ax, ay) =
                                            rotated(((x * b.w) as f32, (y * b.h) as f32), angle);
                                        let anchor = (
                                            b.x + ((b.w as f32 - ax) * 0.5).round() as i32,
                                            b.y + ((b.h as f32 - ay) * 0.5).round() as i32,
                                        );
                                        if e.phase == TouchPhase::Move {
                                            let mut state = preview.borrow_mut();
                                            if state.is_none() {
                                                *state = layout_preview::Plan::new(ed, i);
                                            }
                                            if let Some(plan) = state.as_ref() {
                                                ed.branch_preview
                                                    .set(Some(plan.scale(anchor, factor)));
                                            }
                                        } else {
                                            batch(|| {
                                                originals.with(|items| {
                                                    ed.layers.update(|ls| {
                                                        for (j, l) in items {
                                                            ls[*j] =
                                                                scaled(l.clone(), anchor, factor);
                                                        }
                                                        library::propagate_many(
                                                            ls,
                                                            items
                                                                .iter()
                                                                .filter(|(_, l)| {
                                                                    l.parent.is_some()
                                                                        || (l.component
                                                                            && !l.instance)
                                                                })
                                                                .map(|(j, l)| (*j, l)),
                                                        );
                                                    })
                                                });
                                                ed.relayout(None);
                                                ed.finish_resize(false);
                                            });
                                            originals.set(vec![]);
                                            preview.take();
                                            origin.set(None);
                                        }
                                        return;
                                    }
                                    let prev = ed.get(i);
                                    let proportional = if prev.style.lock_ratio {
                                        !e.modifiers.ctrl
                                    } else {
                                        e.modifiers.shift
                                    };
                                    let mut next = resized(
                                        &prev,
                                        b,
                                        (x, y),
                                        ((px - sx) / z, (py - sy) / z),
                                        e.modifiers.alt,
                                        proportional,
                                    );
                                    let mut feedback = Drag::default();
                                    if !proportional
                                        && !e.modifiers.alt
                                        && !e.modifiers.cmd
                                        && !e.modifiers.ctrl
                                        && ed.options.snap.get()
                                        && ed.layers.with_untracked(|ls| ls[i].angle % 360 == 0)
                                    {
                                        let mut cache = index.borrow_mut();
                                        let targets = cache
                                            .get_or_insert_with(|| SnapIndex::build(ed, false));
                                        for (a, side, pos, size, start) in [
                                            (0, x, &mut next.x, &mut next.w, b.w),
                                            (1, y, &mut next.y, &mut next.h, b.h),
                                        ] {
                                            if side != 0 && *size != start {
                                                let before = (*pos, *size);
                                                feedback.guides[a] = targets.axes[a].resize(
                                                    pos,
                                                    size,
                                                    side,
                                                    (4. / z).floor() as i32,
                                                );
                                                if prev.bounded(a, *size) != *size {
                                                    (*pos, *size) = before;
                                                    feedback.guides[a] = [None; 3];
                                                }
                                            }
                                        }
                                        targets.resize_spans(&mut feedback, next);
                                    }
                                    if e.phase == TouchPhase::End {
                                        index.replace(None);
                                    } else if ed.drag.get() != feedback {
                                        ed.drag.set(feedback)
                                    }
                                    let Bounds { x: nx, y: ny, w, h } = next;
                                    if let Some(plan) = smart.take() {
                                        let anchor = [x, y].map(|side| {
                                            if e.modifiers.alt || side == 0 {
                                                0.5
                                            } else if side < 0 {
                                                1.
                                            } else {
                                                0.
                                            }
                                        });
                                        plan.preview(
                                            ed,
                                            [(w - b.w) as f64, (h - b.h) as f64],
                                            anchor,
                                            e.modifiers.shift,
                                            e.modifiers.ctrl,
                                        );
                                        if e.phase == TouchPhase::End {
                                            let result = crate::document::validate(&ed.snapshot());
                                            ed.finish_resize(result.is_err());
                                            if let Err(reason) = result {
                                                ed.notify(reason);
                                            }
                                            origin.set(None);
                                        } else {
                                            smart.replace(Some(plan));
                                        }
                                        return;
                                    }
                                    if ed.motion.recording() {
                                        ed.record_pose(vec![i], false, |l| {
                                            (l.x, l.y, l.w, l.h) = (nx, ny, w, h)
                                        });
                                        if e.phase == TouchPhase::End {
                                            ed.finish_resize(false);
                                            origin.set(None)
                                        }
                                        return;
                                    }
                                    // Free leaves have no dependent layout to solve mid-gesture.
                                    // The normal End path still performs sizing, layout and history.
                                    if e.phase == TouchPhase::Move
                                        && matches!(prev.kind, 2 | 3 | 7 | 9..=15)
                                        && !prev.is_group
                                        && !prev.component
                                        && !prev.instance
                                        && prev.bindings.is_empty()
                                        && prev.style.keys.is_empty()
                                        && ed.selected.get() == Some(i)
                                        && !ed.motion.sampling()
                                        && !ed.ancestors_match(i, |_, p| {
                                            p.flow != 0
                                                || p.is_group
                                                || p.component
                                                || p.instance
                                                || p.style.contours.is_some()
                                        })
                                    {
                                        if ed.resize_preview.get() != Some((i, next)) {
                                            ed.resize_preview.set(Some((i, next)));
                                        }
                                        return;
                                    }
                                    let frame = prev.kind == 1 && !prev.is_group;
                                    let ignore = frame
                                        && (e.modifiers.cmd
                                            || (e.modifiers.ctrl && !prev.style.lock_ratio));
                                    let flow_child = !prev.is_group
                                        && prev.parent.is_some_and(|p| {
                                            ed.layers.with_untracked(|ls| ls[p].style.container)
                                        });
                                    if (frame || flow_child)
                                        && e.phase == TouchPhase::Move
                                        && !ed.motion.sampling()
                                    {
                                        let sample = (next, ignore);
                                        if last.get() == Some(sample) {
                                            return;
                                        }
                                        let mut state = preview.borrow_mut();
                                        if state.is_none() {
                                            *state = layout_preview::Plan::new(ed, i);
                                        }
                                        if let Some(plan) = state.as_ref() {
                                            last.set(Some(sample));
                                            ed.branch_preview
                                                .set(Some(plan.sample(b, next, ignore)));
                                            return;
                                        }
                                    }
                                    preview.take();
                                    if !frame
                                        && e.phase == TouchPhase::Move
                                        && (prev.x, prev.y, prev.w, prev.h) == (nx, ny, w, h)
                                    {
                                        return;
                                    }
                                    let siblings = if e.phase == TouchPhase::End
                                        && !proportional
                                        && !prev.style.lock_ratio
                                        && ed.layers.with_untracked(|ls| {
                                            layout::supports_sizing(ls, &prev, layout::Size::Fill)
                                        }) {
                                        prev.parent.map(|p| ed.children_of(p))
                                    } else {
                                        None
                                    };
                                    batch(|| {
                                        ed.layers.update(|ls| {
                                            ed.ui.resizing.with_untracked(|snapshot| {
                                                if let Some(doc) = snapshot {
                                                    let ids = descendants.borrow();
                                                    layout_preview::resize(
                                                        ls,
                                                        &doc.layers,
                                                        i,
                                                        if frame { &ids[..] } else { &[] },
                                                        b,
                                                        next,
                                                        ignore,
                                                    );
                                                }
                                            });
                                            if let Some(ids) = &siblings {
                                                ls[i].style.sizing =
                                                    layout::drag_sizing(ls, ids, i, [b.w, b.h]);
                                            }
                                        });
                                        if prev.is_group {
                                            let now = ed.get(i);
                                            ed.shift_children(i, now.x - prev.x, now.y - prev.y);
                                        }
                                        let previous = if ignore {
                                            None
                                        } else if frame {
                                            Some((i, b.w, b.h))
                                        } else {
                                            Some((i, prev.w, prev.h))
                                        };
                                        if frame || flow_child {
                                            ed.relayout_local(
                                                i,
                                                previous.map(|(id, w, h)| (id, w as f64, h as f64)),
                                            );
                                        } else {
                                            ed.relayout(previous);
                                        }
                                        if e.phase != TouchPhase::Move {
                                            if e.phase == TouchPhase::End && prev.kind == 5 {
                                                ed.adopt_section(i)
                                            }
                                            ed.finish_resize(false);
                                            origin.set(None)
                                        }
                                    });
                                }
                            }
                        })
                        .when(x != 0 && y != 0, |v| v.child(corner(color)))
                }),
            ),
        )
        .child(when(
            move || !ed.resize_preview.with(|p| p.is_some_and(|(id, _)| id == i)),
            move || {
                view()
                    .absolute()
                    .w_full()
                    .h_full()
                    .pointer_events(PointerEvents::BoxNone)
                    .child(local().child(radius_handles(ed, i, color)))
                    .child(primitive_handles(ed, i, color))
                    .child(curve_handles(ed, i))
            },
        ))
        .child(local().child(dynamic(move || constraint_guides(ed, i))))
        .child(
            screen_overlay(move || {
                let z = ed.zoom_factor();
                let pose = motion::world_pose(ed, i);
                let (w, h) = if ed.motion.sampling() {
                    (pose.w as f32, pose.h as f32)
                } else {
                    (ed.display_axis(i, 2) as f32, ed.display_axis(i, 3) as f32)
                };
                screen_bounds(w * z, h * z, pose.angle)
            })
            .child(when(
                move || {
                    ed.tool.get() == 0
                        && ed.motion.mode.get() == 1
                        && !ed.ui.prototype.get()
                        && ed.others.with(Vec::is_empty)
                        && ed.drag.get() == Drag::default()
                        && ed.resize_preview.with(Option::is_none)
                        && ed.layers.with(|ls| {
                            ls.get(i).is_some_and(|l| {
                                l.kind != document::SLICE_KIND
                                    && l.kind != 5
                                    && l.style.sheet.is_none()
                                    && l.w as f32 * ed.zoom_factor() >= 80.
                            })
                        })
                },
                move || {
                    selection_actions(
                        ed,
                        color,
                        layer.kind == 1 && !layer.is_group && !layer.component && !layer.instance,
                    )
                },
            ))
            .child(dimension_badge(color, move || {
                ed.layers.with(|ls| {
                    ls.get(i)
                        .map(|l| {
                            micron_vector::shapes::length(l).map_or_else(
                                || format!("{} × {}", ed.display_axis(i, 2), ed.display_axis(i, 3)),
                                |len| format!("{} × 0", (len * 100.).round() / 100.),
                            )
                        })
                        .unwrap_or_default()
                })
            })),
        )
}
// Shape handles calculate absolute values from the press position. Publish
// intermediate samples only to paint and inspector readers. Override tracking
// and component propagation run once on release.
fn shape_drag(ed: Editor, phase: TouchPhase, distance: f32) -> bool {
    if distance >= 2. || ed.shape_preview.with_untracked(Option::is_some) {
        return true;
    }
    if phase == TouchPhase::End {
        ed.finish_resize(false);
    }
    false
}

fn shape_sample(ed: Editor, i: usize, phase: TouchPhase, before: &Layer, next: Layer) {
    if phase == TouchPhase::Move {
        if ed
            .shape_preview
            .with_untracked(|v| v.as_ref().map_or(before, |(_, l)| l) != &next)
        {
            ed.shape_preview.set(Some((i, next)));
        }
    } else if &next != before {
        ed.layers.update(|ls| ls[i].override_fields(|l| *l = next));
        ed.sync_component(i, before);
    }
}
