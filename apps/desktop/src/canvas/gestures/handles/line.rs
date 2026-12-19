use super::*;

pub(super) fn line_handles(ed: Editor, i: usize, color: u32) -> View {
    let segment = computed(move || {
        let l = ed.display_layer(i);
        let z = ed.zoom_factor();
        let at = |n| micron_vector::screen(&l, l.points.get(n).copied().unwrap_or_default(), z);
        let (a, b) = (at(0), at(1));
        let angle = (b.1 - a.1).atan2(b.0 - a.0).to_degrees();
        (a, b, (angle + 90.).rem_euclid(180.) - 90.)
    });
    view()
        .absolute()
        .w_full()
        .h_full()
        .pointer_events(PointerEvents::BoxNone)
        .child(dynamic(move || {
            let (a, b, _) = segment.get();
            view()
                .absolute()
                .w_full()
                .h_full()
                .pointer_events(PointerEvents::None)
                .child(
                    canvas(
                        Painter::new()
                            .begin_path()
                            .move_to(a.0, a.1)
                            .line_to(b.0, b.1)
                            .stroke_color(rgb(color))
                            .line_width(1.)
                            .stroke(),
                    )
                    .w_full()
                    .h_full(),
                )
        }))
        .children([0, 1].map(move |side| {
            let start = signal(None::<(f32, f32)>);
            let point = move || {
                let (a, b, _) = segment.get();
                [a, b][side]
            };
            center()
                .absolute()
                .w(px(16.))
                .h(px(16.))
                .left(move || px(point().0 - 8.))
                .top(move || px(point().1 - 8.))
                .test_id(&format!("line-{i}-{side}"))
                .on_touch(move |e: &TouchEvent| {
                    if e.phase == TouchPhase::Cancel
                        || (e.phase != TouchPhase::Start && ed.ui.cancelled.get())
                    {
                        start.set(None);
                        ed.finish_resize(true);
                        return;
                    }
                    let Some(p) = e.points.first() else { return };
                    let (x, y) = (p.page.x.0, p.page.y.0);
                    if e.phase == TouchPhase::Start {
                        if ed.get(i).locked
                            || ed.ancestors_match(i, |_, l| l.locked)
                            || ed.motion.recording()
                        {
                            return;
                        }
                        start.set(Some((x, y)));
                        ed.ui.cancelled.set(false);
                        ed.ui.resizing.set(Some(ed.snapshot()));
                        return;
                    }
                    let Some((ox, oy)) = start.get() else { return };
                    if !shape_drag(ed, e.phase, (x - ox).hypot(y - oy)) {
                        if e.phase == TouchPhase::End {
                            start.set(None);
                        }
                        return;
                    }
                    let Some(l) = ed
                        .ui
                        .resizing
                        .with(|doc| doc.as_ref()?.layers.get(i).cloned())
                    else {
                        return;
                    };
                    let z = ed.zoom_factor();
                    let (mut dx, mut dy) = ((x - ox) / z, (y - oy) / z);
                    if e.modifiers.shift {
                        let a = micron_vector::screen(&l, l.points[side], 1.);
                        let b = micron_vector::screen(&l, l.points[1 - side], 1.);
                        let (u, v) = (a.0 - b.0 + dx, a.1 - b.1 + dy);
                        let q = std::f32::consts::FRAC_PI_4;
                        let (s, c) = ((v.atan2(u) / q).round() * q).sin_cos();
                        dx = b.0 - a.0 + c * u.hypot(v);
                        dy = b.1 - a.1 + s * u.hypot(v);
                    }
                    if let Some(next) = micron_vector::moved(&l, &[side], dx, dy)
                        .or_else(|| (dx == 0. && dy == 0.).then_some(l))
                    {
                        shape_sample(ed, i, e.phase, &ed.get(i), next);
                    }
                    if e.phase == TouchPhase::End {
                        start.set(None);
                        ed.finish_resize(false)
                    }
                })
                .child(
                    view()
                        .w(px(8.))
                        .h(px(8.))
                        .border_1()
                        .border_color(rgb(color))
                        .bg(rgb(PAPER))
                        .rotate(move || deg(segment.get().2))
                        .pointer_events(PointerEvents::None),
                )
        }))
        .child(when(
            move || {
                let (a, b, _) = segment.get();
                ed.motion.mode.get() == 1
                    && !ed.ui.prototype.get()
                    && ed.others.with(Vec::is_empty)
                    && ed.drag.get() == Drag::default()
                    && ed.ui.resizing.with(Option::is_none)
                    && (b.0 - a.0).hypot(b.1 - a.1) >= 80.
            },
            move || {
                // Anchor the action just above the visually rightmost endpoint.
                let anchor = move || {
                    let (a, b, angle) = segment.get();
                    let p = if a.0 > b.0 || (a.0 == b.0 && a.1 < b.1) {
                        a
                    } else {
                        b
                    };
                    let (sin, cos) = angle.to_radians().sin_cos();
                    (p.0 - 6. * cos + 15. * sin, p.1 - 6. * sin - 15. * cos)
                };
                button()
                    .test_id("selection-Actions…")
                    .tooltip(tip("Actions…"))
                    .absolute()
                    .w(px(18.))
                    .h(px(18.))
                    .left(move || px(anchor().0 - 9.))
                    .top(move || px(anchor().1 - 9.))
                    .on_press(move || ed.popup.set("Actions…"))
                    .child(icon(glyph!("nav-agents"), 14., color))
            },
        ))
        .child(
            center()
                .test_id("Selection size")
                .absolute()
                .w(px(112.))
                .h(px(18.))
                .pointer_events(PointerEvents::None)
                .left(move || {
                    let (a, b, t) = segment.get();
                    px((a.0 + b.0) * 0.5 - 56. - t.to_radians().sin() * 20.)
                })
                .top(move || {
                    let (a, b, t) = segment.get();
                    px((a.1 + b.1) * 0.5 - 9. + t.to_radians().cos() * 20.)
                })
                .rotate(move || deg(segment.get().2))
                .child(
                    text(move || {
                        format!(
                            "{} × 0",
                            (micron_vector::shapes::length(&ed.display_layer(i))
                                .unwrap_or_default()
                                * 100.)
                                .round()
                                / 100.
                        )
                    })
                    .number_of_lines(1)
                    .bg(rgb(color))
                    .text_color(rgb(PAPER))
                    .rounded(px(3.))
                    .px(px(4.))
                    .font_family("Inter")
                    .font_weight(FontWeight::MEDIUM)
                    .py(px(1.))
                    .text_size(px(11.)),
                ),
        )
}
