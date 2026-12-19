use super::*;
use ui::{TouchEvent, TouchPhase};
const PINK: u32 = 0xf2488a;

pub(crate) fn smart_handles(ed: Editor, pointer: Signal<Option<(f32, f32)>>) -> View {
    let preview = move || ed.marquee.with(Option::is_some);
    let mut overlay = view().absolute().pointer_events(move || {
        if preview() {
            PointerEvents::None
        } else {
            PointerEvents::BoxNone
        }
    });
    let plans = [0, 1].map(|axis| {
        computed(move || {
            if ed.tool.get() != 0
                || ed.preview.get()
                || ed.motion.mode.get() == 3
                || ed.vector.get().is_some()
                || ed.editing.get().is_some()
                || ed.ui.hand.get()
            {
                return None;
            }
            ed.marquee.with(|hits| match hits {
                Some(ids) => ed.spacing_for(axis, ids.iter().copied().collect()),
                None => ed.smart_spacing(axis),
            })
        })
    });
    let slots = computed(move || {
        for plan in plans {
            if let Some(items) = plan.with(|v| v.as_ref().map(|s| s.slots.clone())) {
                return items;
            }
        }
        Vec::new()
    });
    // Pointer movement only compares against a cached envelope, independent of layer count.
    let envelope = computed(move || {
        slots.with(|items| {
            items.iter().map(|(_, r)| *r).reduce(|a, b| {
                [
                    a[0].min(b[0]),
                    a[1].min(b[1]),
                    a[2].max(b[2]),
                    a[3].max(b[3]),
                ]
            })
        })
    });
    let hovered = computed(move || {
        let Some([left, top, right, bottom]) = envelope.get() else {
            return false;
        };
        let Some((x, y)) = pointer.get() else {
            return false;
        };
        let (cx, cy) = ed.camera.get();
        let z = ed.zoom_factor();
        (left..=right).contains(&f64::from(x / z + cx))
            && (top..=bottom).contains(&f64::from(y / z + cy))
    });
    for (axis, plan) in plans.into_iter().enumerate() {
        // Keep each gesture owner alive while the gap and camera change.
        overlay = overlay.child(each(
            move || {
                if preview() {
                    return Vec::new();
                }
                plan.with(|v| (0..v.as_ref().map_or(0, |s| s.handles.len())).collect::<Vec<_>>())
            },
            |k| *k,
            move |k, _| handle(ed, axis, k.get_untracked(), plan, hovered),
        ));
    }
    let target = signal(None::<usize>);
    let previous_marks = signal(Vec::new());
    overlay.child(each(
        move || slots.get(),
        |(id, _)| *id,
        move |slot, _| {
            let id = slot.get_untracked().0;
            let origin = signal(None::<(f32, f32)>);
            let active = move || !preview() && ed.ui.smart_marks.with(|marks| marks.contains(&id));
            let pos = move |axis: usize| {
                let r = slot.get().1;
                let (cx, cy) = ed.camera.get();
                ((r[axis] + r[axis + 2]) as f32 * 0.5 - [cx, cy][axis]) * ed.zoom_factor()
            };
            center()
                .absolute()
                .w(px(14.))
                .h(px(14.))
                .left(move || px(pos(0) - 7.))
                .top(move || px(pos(1) - 7.))
                .test_id(&format!("smart-ring-{id}"))
                .cursor(Cursor::Move)
                .child(
                    center()
                        .test_id(&format!("smart-center-{id}"))
                        .scale(move || {
                            if preview() || hovered.get() || active() || target.get() == Some(id) {
                                1_f32
                            } else {
                                0.4
                            }
                        })
                        .w(px(12.))
                        .h(px(12.))
                        .rounded(px(6.))
                        .border_1()
                        .border_color(rgb(PAPER))
                        .child(
                            center()
                                .w(px(10.))
                                .h(px(10.))
                                .rounded(px(5.))
                                .border_1()
                                .border_color(rgb(PINK))
                                .child(
                                    view()
                                        .w(px(8.))
                                        .h(px(8.))
                                        .rounded(px(4.))
                                        .border_1()
                                        .border_color(move || {
                                            rgb(if active() { PINK } else { PAPER })
                                        })
                                        .bg(move || if active() { rgb(PINK) } else { rgba(0) }),
                                ),
                        ),
                )
                .child(when(
                    move || target.get() == Some(id) && !ed.ui.cancelled.get(),
                    move || {
                        let half = move |a: usize| {
                            let r = slot.get().1;
                            (r[a + 2] - r[a]) as f32 * ed.zoom_factor() / 2.
                        };
                        view()
                            .absolute()
                            .pointer_events(PointerEvents::None)
                            .test_id("smart-drop")
                            .left(move || px(7. - half(0)))
                            .top(move || px(7. - half(1)))
                            .w(move || px(half(0) * 2.))
                            .h(move || px(half(1) * 2.))
                            .border_1()
                            .border_color(rgb(0x0d99ff))
                    },
                ))
                .on_touch(move |e: &TouchEvent| {
                    let point = e.points.first().map(|p| (p.page.x.0, p.page.y.0));
                    if e.phase == TouchPhase::Start {
                        target.set(None);
                        if point.is_some() {
                            ed.ui.cancelled.set(false);
                            ed.ui.resizing.set(Some(ed.snapshot()));
                            previous_marks.set(ed.ui.smart_marks.get());
                            ed.mark_smart(id, e.modifiers.shift);
                            origin.set(point);
                        }
                        return;
                    }
                    let Some((x, y)) = origin.get() else {
                        return;
                    };
                    if e.phase == TouchPhase::Cancel || ed.ui.cancelled.get() {
                        origin.set(None);
                        target.set(None);
                        ed.ui.smart_marks.set(previous_marks.get());
                        if !ed.ui.cancelled.get() {
                            ed.finish_resize(true);
                        }
                        return;
                    }
                    if let Some((tx, ty)) = point {
                        let r = slot.get().1;
                        let px = (r[0] + r[2]) * 0.5 + ((tx - x) / ed.zoom_factor()) as f64;
                        let py = (r[1] + r[3]) * 0.5 + ((ty - y) / ed.zoom_factor()) as f64;
                        target.set(slots.with(|items| {
                            items
                                .iter()
                                .find(|(i, b)| {
                                    *i != id
                                        && px >= b[0]
                                        && px <= b[2]
                                        && py >= b[1]
                                        && py <= b[3]
                                        && !ed.ui.smart_marks.with(|m| m.contains(i))
                                })
                                .map(|s| s.0)
                        }));
                    }
                    if e.phase == TouchPhase::End {
                        let dest = target.get();
                        origin.set(None);
                        target.set(None);
                        ed.finish_resize(false);
                        if let Some(to) = dest
                            && let Err(reason) = {
                                let mut marks = ed.ui.smart_marks.get();
                                let grid = plans
                                    .iter()
                                    .find_map(|p| p.with(|v| v.as_ref().map(|s| s.grid())))
                                    .unwrap_or(false);
                                let swap = e.modifiers.ctrl || e.modifiers.cmd;
                                if grid || swap || !marks.contains(&id) {
                                    marks = vec![id];
                                }
                                ed.reorder_smart(&marks, to, swap)
                            }
                        {
                            ed.notify(reason);
                        }
                    }
                })
        },
    ))
}

fn handle(
    ed: Editor,
    axis: usize,
    k: usize,
    plan: ui::element::Memo<Option<commands::SmartSpacing>>,
    hovered: ui::element::Memo<bool>,
) -> View {
    let origin = signal(None::<(f32, f64)>);
    let active = move || origin.get().is_some() && !ed.ui.cancelled.get();
    let point = move || {
        let [x, y] = plan.with(|v| {
            v.as_ref()
                .and_then(|s| s.handles.get(k))
                .copied()
                .unwrap_or_default()
        });
        let (cx, cy) = ed.camera.get();
        (
            (x as f32 - cx) * ed.zoom_factor(),
            (y as f32 - cy) * ed.zoom_factor(),
        )
    };
    let (w, h) = if axis == 0 { (10., 22.) } else { (22., 10.) };
    center()
        .absolute()
        .test_id(&format!("smart-gap-{axis}-{k}"))
        .w(px(w))
        .h(px(h))
        .left(move || px(point().0 - w / 2.))
        .top(move || px(point().1 - h / 2.))
        .cursor(if axis == 0 {
            Cursor::EwResize
        } else {
            Cursor::NsResize
        })
        .child(
            view()
                .w(px(if axis == 0 { 4. } else { 18. }))
                .h(px(if axis == 0 { 18. } else { 4. }))
                .rounded(px(2.))
                .bg(rgb(PINK))
                .border_1()
                .border_color(rgb(PAPER))
                .opacity(move || {
                    if active() || hovered.get() {
                        1_f32
                    } else {
                        0_f32
                    }
                }),
        )
        .child(when(active, move || {
            center()
                .absolute()
                .top(px(-23.))
                .w(px(64.))
                .pointer_events(PointerEvents::None)
                .child(
                    text(move || {
                        plan.with(|v| format!("{} px", v.as_ref().map_or(0., |s| s.value)))
                    })
                    .text_size(px(11.))
                    .px(px(4.))
                    .rounded(px(4.))
                    .bg(rgb(PINK))
                    .text_color(rgb(PAPER)),
                )
        }))
        .on_touch(spacing_drag(ed, axis, origin, false))
}

pub(crate) fn spacing_drag(
    ed: Editor,
    axis: usize,
    origin: Signal<Option<(f32, f64)>>,
    inspector: bool,
) -> impl Fn(&TouchEvent) {
    move |e: &TouchEvent| {
        if e.phase == TouchPhase::Cancel || ed.ui.cancelled.get() && e.phase != TouchPhase::Start {
            if origin.get().is_some() && !ed.ui.cancelled.get() {
                ed.finish_resize(true);
            }
            origin.set(None);
            return;
        }
        let p = e.points.first().map(|p| {
            if inspector || axis == 0 {
                p.page.x.0
            } else {
                p.page.y.0
            }
        });
        if e.phase == TouchPhase::Start {
            if let (Some(x), Some(gap)) = (p, ed.smart_spacing(axis).map(|s| s.value)) {
                ed.ui.cancelled.set(false);
                ed.ui.resizing.set(Some(ed.snapshot()));
                origin.set(Some((x, gap)));
            }
            return;
        }
        let Some((x, gap)) = origin.get() else {
            return;
        };
        if let Some(to) = p {
            let delta = ((to - x) / if inspector { 1. } else { ed.zoom_factor() }) as f64;
            let step = if e.modifiers.shift {
                ed.settings.nudge_step(true)
            } else if ed.options.pixel_snap.get() {
                1.
            } else {
                0.001
            };
            let next = if delta == 0. {
                gap
            } else {
                ((gap + delta) / step).round() * step
            };
            if (delta != 0. || ed.smart_spacing(axis).is_some_and(|s| s.value != gap))
                && let Err(reason) = ed.set_smart_spacing(axis, next.clamp(0., 100000.), true)
            {
                ed.notify(reason);
                ed.finish_resize(true);
                origin.set(None);
                return;
            }
        }
        if e.phase == TouchPhase::End {
            origin.set(None);
            ed.finish_resize(false);
        }
    }
}
