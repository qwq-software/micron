use super::*;

pub(super) fn primitive_handles(ed: Editor, i: usize, color: u32) -> impl IntoElement {
    when(
        move || {
            ed.tool.get() == 0
                && !ed.ui.prototype.get()
                && ed.others.with(Vec::is_empty)
                && !ed.motion.active()
                && ed.vector.get().is_none()
                && !ed.ancestors_match(i, |_, l| l.locked)
                && ed.layers.with(|ls| {
                    ls.get(i).is_some_and(|l| {
                        !l.locked
                            && (l.style.radial.is_some() || l.kind == 7)
                            && l.w.min(l.h) as f32 * ed.zoom_factor() >= 48.
                    })
                })
        },
        move || {
            let shape = untracked(|| ed.get(i));
            let ellipse = shape.kind == 7;
            let star = shape.kind == 12;
            let active = signal(None::<usize>);
            let hover = signal(None::<usize>);
            let labels = if ellipse {
                ["Arc sweep", "Arc start", "Inner radius"]
            } else {
                ["Radius", "Count", "Ratio"]
            };
            view()
                .absolute()
                .w_full()
                .h_full()
                .pointer_events(PointerEvents::BoxNone)
                .children((0..if ellipse || star { 3 } else { 2 }).map(move |k| {
                    let start = signal(None::<(f32, f32, i32)>);
                    let read = move |l: &Layer| {
                        if ellipse {
                            l.style.arc.unwrap_or([0, 100, 0])[[1, 0, 2][k]]
                        } else {
                            let [n, r] = l.style.radial.unwrap_or([3, 382]);
                            [l.radius, n, r][k]
                        }
                    };
                    let position = computed(move || {
                        let l = ed.display_layer(i);
                        let z = ed.zoom_factor();
                        let [n, ratio] = l.style.radial.unwrap_or([3, 382]);
                        let [a, s, r] = l.style.arc.unwrap_or([0, 100, 0]);
                        let (angle, d) = if ellipse {
                            let t = (a as f32).to_radians();
                            match k {
                                0 => (t + s as f32 * std::f32::consts::TAU / 100., 0.5),
                                1 => (t, 0.5 - 14. / (z * l.w.min(l.h) as f32)),
                                _ => (t + s as f32 * std::f32::consts::PI / 100., r as f32 / 200.),
                            }
                        } else {
                            let step = std::f32::consts::PI / n as f32;
                            let (t, d) = match k {
                                0 => (
                                    0.,
                                    (0.5 - (l.radius as f32 / l.h as f32
                                        * if star { 3.2 } else { 2. })
                                    .max(11. / (l.h as f32 * z)))
                                    .max(0.),
                                ),
                                1 => (step * 2., 0.5),
                                _ => (step, ratio as f32 / 2000.),
                            };
                            (t - std::f32::consts::FRAC_PI_2, d)
                        };
                        micron_vector::screen(&l, (0.5 + d * angle.cos(), 0.5 + d * angle.sin()), z)
                    });
                    center()
                        .absolute()
                        .w(px(14.))
                        .h(px(14.))
                        .left(move || px(position.get().0 - 7.))
                        .top(move || px(position.get().1 - 7.))
                        .test_id(&format!("shape-{i}-{k}"))
                        // A solid ellipse needs only the sweep handle. Leave its centre available for moving.
                        .style_when(
                            move || {
                                ellipse
                                    && k > 0
                                    && active.get() != Some(k)
                                    && ed.layers.with(|ls| {
                                        ls.get(i).is_some_and(|l| {
                                            l.style
                                                .arc
                                                .is_none_or(|[_, s, r]| s.abs() == 100 && r == 0)
                                        })
                                    })
                            },
                            |v| v.opacity(0_f32).pointer_events(PointerEvents::None),
                        )
                        .on_mouse_enter(move |_: &MouseEvent| hover.set(Some(k)))
                        .on_mouse_leave(move |_: &MouseEvent| hover.set(None))
                        .on_touch(move |e: &TouchEvent| {
                            if e.phase == TouchPhase::Cancel
                                || (e.phase != TouchPhase::Start && ed.ui.cancelled.get())
                            {
                                active.set(None);
                                start.set(None);
                                ed.finish_resize(true);
                                return;
                            }
                            let Some(pt) = e.points.first() else { return };
                            let (x, y) = (pt.page.x.0, pt.page.y.0);
                            let before = ed.get(i);
                            if e.phase == TouchPhase::Start {
                                ed.ui.cancelled.set(false);
                                ed.ui.resizing.set(Some(ed.snapshot()));
                                start.set(Some((x, y, read(&before))));
                                active.set(Some(k));
                                return;
                            }
                            let Some((ox, oy, base)) = start.get() else {
                                return;
                            };
                            if !shape_drag(ed, e.phase, (x - ox).hypot(y - oy)) {
                                if e.phase == TouchPhase::End {
                                    active.set(None);
                                    start.set(None);
                                }
                                return;
                            }
                            let (sin, cos) = (before.angle as f32).to_radians().sin_cos();
                            let dx = ((x - ox) * cos + (y - oy) * sin) / ed.zoom_factor()
                                * if before.flip_x { -1. } else { 1. };
                            let dy = ((y - oy) * cos - (x - ox) * sin) / ed.zoom_factor()
                                * if before.flip_y { -1. } else { 1. };
                            let mut next = before.clone();
                            if ellipse {
                                let [a, s, r] = before.style.arc.unwrap_or([0, 100, 0]);
                                let t = (a as f32).to_radians();
                                let theta = if k == 0 {
                                    t + base as f32 * std::f32::consts::TAU / 100.
                                } else {
                                    (base as f32).to_radians()
                                };
                                let delta = (theta.sin() + 2. * dy / before.h as f32)
                                    .atan2(theta.cos() + 2. * dx / before.w as f32)
                                    - theta;
                                let angle = delta.sin().atan2(delta.cos());
                                let (a, s, r) = match k {
                                    0 => {
                                        let v = base
                                            + (angle * 100. / std::f32::consts::TAU).round() as i32;
                                        (
                                            a,
                                            if v > 100 {
                                                v - 100
                                            } else if v < -100 {
                                                v + 100
                                            } else {
                                                v
                                            },
                                            r,
                                        )
                                    }
                                    1 => (base + angle.to_degrees().round() as i32, s, r),
                                    _ => {
                                        let mid = t + s as f32 * std::f32::consts::PI / 100.;
                                        (
                                            a,
                                            s,
                                            base + (200.
                                                * (dx * mid.cos() / before.w as f32
                                                    + dy * mid.sin() / before.h as f32))
                                                .round()
                                                as i32,
                                        )
                                    }
                                };
                                micron_vector::shapes::arc(&mut next, a, s, r);
                            } else if let Some([n, r]) = before.style.radial {
                                let theta = std::f32::consts::PI / n as f32;
                                let (n, r, rad) = match k {
                                    0 => (
                                        n,
                                        r,
                                        base + (dy / if star { 3.2 } else { 2. }).round() as i32,
                                    ),
                                    1 => (
                                        base - (dy * ed.zoom_factor() / 8.).round() as i32,
                                        r,
                                        before.radius,
                                    ),
                                    _ => (
                                        n,
                                        base + (2000.
                                            * (dx * theta.sin() / before.w as f32
                                                - dy * theta.cos() / before.h as f32))
                                            .round()
                                            as i32,
                                        before.radius,
                                    ),
                                };
                                micron_vector::shapes::radial(&mut next, n, r, rad);
                            }
                            if read(&next) == read(&before) {
                                next = before.clone();
                            }
                            shape_sample(ed, i, e.phase, &before, next);
                            if e.phase == TouchPhase::End {
                                active.set(None);
                                start.set(None);
                                ed.finish_resize(false);
                            }
                        })
                        .child(
                            view()
                                .w(px(9.))
                                .h(px(9.))
                                .rounded(px(5.))
                                .border_1()
                                .border_color(rgb(color))
                                .bg(rgb(PAPER))
                                .pointer_events(PointerEvents::None),
                        )
                        .child(when(
                            move || active.get().or(hover.get()) == Some(k),
                            move || {
                                text(move || {
                                    let v = read(&ed.display_layer(i));
                                    let value = match (ellipse, k) {
                                        (true, 1) => format!("{v}°"),
                                        (true, _) => format!("{v}%"),
                                        (false, 2) => format!("{}%", v as f32 / 10.),
                                        _ => v.to_string(),
                                    };
                                    format!("{} {value}", tr(labels[k]))
                                })
                                .absolute()
                                .top(px(-22.))
                                .left(px(12.))
                                .number_of_lines(1)
                                .text_size(px(11.))
                                .bg(rgb(color))
                                .text_color(rgb(PAPER))
                                .rounded(px(3.))
                                .px(px(4.))
                                .pointer_events(PointerEvents::None)
                            },
                        ))
                }))
        },
    )
}
