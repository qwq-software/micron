use super::*;

// Both the preview and the committed edit use the original selection as their
// coordinate space. Repeated samples must not accumulate rounding errors.
pub(crate) fn transformed(l: &Layer, from: Bounds, to: Bounds, axis: usize) -> f64 {
    let a = axis % 2;
    let scale = [to.w, to.h][a] as f64 / [from.w, from.h][a].max(1) as f64;
    if axis < 2 {
        [to.x, to.y][a] as f64 + (l.exact(axis) - [from.x, from.y][a] as f64) * scale
    } else {
        let raw = l.exact(axis) * scale;
        let bounded = l.bounded(a, raw.round() as i32);
        if bounded == raw.round() as i32 {
            raw.max(1.)
        } else {
            bounded as f64
        }
    }
}

fn commit(ed: Editor, from: Bounds, to: Bounds) {
    let ids = ed.branch_of(ed.movable_selection());
    ed.resize_selection_layers(ids, |_, l| {
        let values: [f64; 4] = std::array::from_fn(|a| transformed(l, from, to, a));
        l.translate_precise(values[0] - l.exact(0), values[1] - l.exact(1));
        for a in 0..2 {
            if values[a + 2] != l.exact(a + 2) {
                l.resize_axis(a, values[a + 2].round() as i32);
                l.set_fraction(a + 2, values[a + 2]);
                l.style.sizing[a] = layout::Size::Fixed;
            }
        }
    });
}

pub(crate) fn selection_box(ed: Editor) -> impl IntoElement {
    let bounds = computed(move || {
        if ed.tool.get() != 0
            || ed.preview.get()
            || ed.motion.mode.get() == 3
            || ed.motion.recording()
            || ed.motion.sampling()
            || ed.vector.get().is_some()
            || ed.editing.get().is_some()
        {
            return None;
        }
        // Preview the hit set without changing the inspector or the undo selection.
        if let Some(ids) = ed
            .marquee
            .with(|hits| hits.as_ref().map(|v| v.iter().copied().collect::<Vec<_>>()))
        {
            return ed.bounds(&ids);
        }
        if ed.others.with(Vec::is_empty) || !ed.ui.smart_marks.with(Vec::is_empty) {
            return None;
        }
        let ids = ed.movable_selection();
        if ids.len() < 2 {
            return None;
        }
        ed.bounds(&ids)
    });
    let rect = move || {
        ed.multi_preview
            .get()
            .map(|(_, b)| b)
            .or_else(|| bounds.get())
            .unwrap_or_default()
    };
    let pos = move |a: usize| {
        let b = rect();
        let c = ed.camera.get();
        px(([b.x, b.y][a] as f32 - [c.0, c.1][a]) * ed.zoom_factor())
    };
    when(
        move || bounds.get().is_some(),
        move || {
            view()
                .absolute()
                .test_id("Selection bounds")
                .pointer_events(move || {
                    if ed.marquee.with(Option::is_some) {
                        PointerEvents::None
                    } else {
                        PointerEvents::BoxNone
                    }
                })
                .left(move || pos(0))
                .top(move || pos(1))
                .translate_x(move || px(pixels(ed.drag.get().x) * ed.zoom_factor()))
                .translate_y(move || px(pixels(ed.drag.get().y) * ed.zoom_factor()))
                .w(move || px(rect().w as f32 * ed.zoom_factor()))
                .h(move || px(rect().h as f32 * ed.zoom_factor()))
                .child(
                    view()
                        .absolute()
                        .w_full()
                        .h_full()
                        .border_1()
                        .border_color(rgb(BLUE))
                        .pointer_events(PointerEvents::None),
                )
                .children(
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
                        let start = signal(None::<(f32, f32, Bounds)>);
                        let limits = Layer::new("", 2);
                        let mut handle = center()
                            .absolute()
                            .cursor(resize_cursor(x, y))
                            .test_id(&format!("resize-selection-{x}-{y}"));
                        handle = if x == 0 {
                            handle.left(px(6.)).right(px(6.))
                        } else {
                            handle
                                .left(relative((x + 1) as f32 / 2.))
                                .ml(px(-6.))
                                .w(px(12.))
                        };
                        handle = if y == 0 {
                            handle.top(px(6.)).bottom(px(6.))
                        } else {
                            handle
                                .top(relative((y + 1) as f32 / 2.))
                                .mt(px(-6.))
                                .h(px(12.))
                        };
                        handle
                            .when(x != 0 && y != 0, |v| v.child(handles::corner(BLUE)))
                            .on_touch(move |e: &TouchEvent| {
                                if e.phase == TouchPhase::Cancel
                                    || (e.phase != TouchPhase::Start && ed.ui.cancelled.get())
                                {
                                    start.set(None);
                                    ed.multi_preview.set(None);
                                    return;
                                }
                                let Some(p) = e.points.first() else { return };
                                let (px, py) = (p.page.x.0, p.page.y.0);
                                if e.phase == TouchPhase::Start {
                                    ed.ui.cancelled.set(false);
                                    start.set(Some((px, py, rect())));
                                    return;
                                }
                                let Some((sx, sy, b)) = start.get() else {
                                    return;
                                };
                                let z = ed.zoom_factor();
                                if (px - sx).hypot(py - sy) < 2. && ed.multi_preview.get().is_none()
                                {
                                    if e.phase == TouchPhase::End {
                                        start.set(None);
                                    }
                                    return;
                                }
                                let next = if (px - sx).hypot(py - sy) < 2. {
                                    b
                                } else {
                                    handles::resized(
                                        &limits,
                                        b,
                                        (x, y),
                                        ((px - sx) / z, (py - sy) / z),
                                        e.modifiers.alt,
                                        e.modifiers.shift,
                                    )
                                };
                                if e.phase == TouchPhase::End {
                                    start.set(None);
                                    batch(|| {
                                        ed.multi_preview.set(None);
                                        if next != b
                                            && let Err(reason) = ed
                                                .layer_transaction(ed.snapshot(), || {
                                                    commit(ed, b, next)
                                                })
                                        {
                                            ed.notify(reason);
                                        }
                                    });
                                } else if ed.multi_preview.get() != Some((b, next)) {
                                    ed.multi_preview.set(Some((b, next)));
                                }
                            })
                    }),
                )
                .child(when(
                    move || {
                        ed.motion.mode.get() == 1
                            && !ed.ui.prototype.get()
                            && ed.marquee.with(Option::is_none)
                            && ed.multi_preview.with(Option::is_none)
                            && ed.drag.get() == Drag::default()
                    },
                    move || handles::selection_actions(ed, BLUE, false),
                ))
                .child(handles::dimension_badge(BLUE, move || {
                    format!("{} × {}", rect().w, rect().h)
                }))
        },
    )
}
