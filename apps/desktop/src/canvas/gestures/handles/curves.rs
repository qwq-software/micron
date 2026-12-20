use super::*;

pub(in super::super) fn curve_handles(ed: Editor, i: usize) -> AnyElement {
    // The handle tree stays mounted while coordinates change during a drag.
    let current = computed(move || {
        let l = ed.display_layer(i);
        if ed.vector.get() != Some(i) && (l.style.arc.is_some() || l.style.radial.is_some()) {
            return None;
        }
        if ed.vector.get() == Some(i) && l.points.is_empty() {
            micron_vector::path_copy(l)
        } else {
            Some(l)
        }
    });
    let segments = computed(move || {
        current.with(|value| {
            let Some(l) = value else { return vec![] };
            let Some(curves) = &l.style.curves else {
                return vec![];
            };
            let closed = micron_vector::closed(&l.points);
            curves
                .keys()
                .copied()
                .filter(|&n| {
                    let end = if closed && n + 2 == l.points.len() {
                        0
                    } else {
                        n + 1
                    };
                    super::super::vector::show_controls(ed, i, n, end)
                })
                .collect::<Vec<_>>()
        })
    });
    dynamic(move || {
        let mut body = view()
            .absolute()
            .w_full()
            .h_full()
            .pointer_events(PointerEvents::BoxNone);
        for n in segments.get() {
            for side in [0usize, 1] {
                let point = move |anchor: bool| {
                    current.with(|current| {
                        let Some(l) = current.as_ref() else {
                            return (0., 0.);
                        };
                        let (x, y) = if anchor {
                            l.points.get(n + side).copied().unwrap_or_default()
                        } else {
                            let Some(c) = l.style.curves.as_ref().and_then(|m| m.get(&n)) else {
                                return (0., 0.);
                            };
                            (c[2 * side], c[2 * side + 1])
                        };
                        let z = ed.zoom_factor();
                        let w = l.exact(2) as f32 * z;
                        let h = l.exact(3) as f32 * z;
                        let dx = (if l.flip_x { 0.5 - x } else { x - 0.5 }) * w;
                        let dy = (if l.flip_y { 0.5 - y } else { y - 0.5 }) * h;
                        let (sin, cos) = (l.angle as f32).to_radians().sin_cos();
                        (w * 0.5 + cos * dx - sin * dy, h * 0.5 + sin * dx + cos * dy)
                    })
                };
                let start = std::cell::RefCell::new(None::<(f32, f32, f32, f32, Layer)>);
                body = body
                    .child(dynamic(move || {
                        let (x, y) = point(true);
                        let (a, b) = point(false);
                        let pen = Painter::new()
                            .stroke_color(rgb(0xb3b3b3))
                            .line_width(1.)
                            .begin_path()
                            .move_to(x, y)
                            .line_to(a, b)
                            .stroke();
                        canvas(pen)
                            .absolute()
                            .w_full()
                            .h_full()
                            .pointer_events(PointerEvents::None)
                    }))
                    .child(
                        center()
                            .absolute()
                            .w(px(14.))
                            .h(px(14.))
                            .left(move || px(point(false).0 - 7.))
                            .top(move || px(point(false).1 - 7.))
                            .test_id(&format!("curve-{i}-{n}-{side}"))
                            .cursor(Cursor::Move)
                            .child(
                                view()
                                    .w(px(6.))
                                    .h(px(6.))
                                    .rotate(deg(45.))
                                    .bg(rgb(PAPER))
                                    .border_1()
                                    .border_color(rgb(BLUE))
                                    .pointer_events(PointerEvents::None),
                            )
                            .on_touch(move |e: &TouchEvent| {
                                if e.phase == TouchPhase::Cancel {
                                    if start.take().is_some() {
                                        super::super::vector::finish_node(ed, i, true);
                                    }
                                    return;
                                }
                                let Some(p) = e.points.first() else { return };
                                let (x, y) = (p.page.x.0, p.page.y.0);
                                if e.phase == TouchPhase::Start {
                                    let l = ed.get(i);
                                    if l.locked {
                                        return;
                                    }
                                    let (a, b) = point(false);
                                    start.replace(Some((x, y, a, b, l)));
                                    ed.ui.cancelled.set(false);
                                    return;
                                }
                                let mut state = start.borrow_mut();
                                let Some((sx, sy, a, b, old)) = state.as_ref() else {
                                    return;
                                };
                                if ed.ui.cancelled.get() {
                                    state.take();
                                    return;
                                }
                                if ed.ui.resizing.with_untracked(Option::is_none) {
                                    if (x - sx).hypot(y - sy) < 2. {
                                        if e.phase == TouchPhase::End {
                                            state.take();
                                        }
                                        return;
                                    }
                                    ed.ui.resizing.set(Some(ed.snapshot()));
                                }
                                let z = ed.zoom_factor();
                                let mut next = old.clone();
                                let l = &mut next;
                                if l.points.is_empty()
                                    && let Some(path) = micron_vector::path_copy(l.clone())
                                {
                                    *l = path
                                }
                                let w = l.exact(2) as f32 * z;
                                let h = l.exact(3) as f32 * z;
                                let fields = &mut **l;
                                if let Some(c) =
                                    fields.style.curves.as_mut().and_then(|m| m.get_mut(&n))
                                {
                                    let (mut dx, mut dy) =
                                        (a + x - sx - w * 0.5, b + y - sy - h * 0.5);
                                    if e.modifiers.shift {
                                        let (ax, ay) = point(true);
                                        let (u, v) = (ax - w * 0.5, ay - h * 0.5);
                                        let (tx, ty) =
                                            micron_vector::snap_tangent((dx - u, dy - v));
                                        dx = u + tx;
                                        dy = v + ty;
                                    }
                                    let (sin, cos) = (fields.angle as f32).to_radians().sin_cos();
                                    let u = (0.5 + (cos * dx + sin * dy) / w).clamp(0., 1.);
                                    let v = (0.5 + (cos * dy - sin * dx) / h).clamp(0., 1.);
                                    c[side * 2] = if fields.flip_x { 1. - u } else { u };
                                    c[side * 2 + 1] = if fields.flip_y { 1. - v } else { v };
                                    if ed.vector.get() == Some(i) && !e.modifiers.alt {
                                        let anchor = if n + side == l.points.len() - 1
                                            && micron_vector::closed(&l.points)
                                        {
                                            0
                                        } else {
                                            n + side
                                        };
                                        let mode = ed.mirror.with(|m| {
                                            m.get(&(i, anchor)).copied().unwrap_or_default()
                                        });
                                        micron_vector::link_handle(l, n, side, mode);
                                    }
                                }
                                super::super::vector::preview_node(ed, i, next);
                                if e.phase == TouchPhase::End {
                                    state.take();
                                    super::super::vector::finish_node(ed, i, false);
                                }
                            }),
                    );
            }
        }
        body
    })
}
