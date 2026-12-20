use super::*;

pub(super) fn radius_handles(ed: Editor, i: usize, color: u32) -> impl IntoElement {
    when(
        move || {
            ed.tool.get() == 0
                && !ed.ui.prototype.get()
                && ed.others.with(Vec::is_empty)
                && !ed.motion.active()
                && !ed.ancestors_match(i, |_, l| l.locked)
                && ed.layers.with(|ls| {
                    ls.get(i).is_some_and(|l| {
                        !l.locked
                            && !l.is_group
                            && l.kind == 2
                            && l.style.sheet.is_none()
                            && !l.component
                            && !l.instance
                            && l.style.contours.is_none()
                            && l.w.min(l.h) as f32 * ed.zoom_factor() >= 48.
                    })
                })
        },
        move || {
            let active = signal(None::<usize>);
            let over_handle = signal(false);
            let radii = computed(move || ed.display_layer(i).radii());
            view()
                .absolute()
                .w_full()
                .h_full()
                .pointer_events(PointerEvents::BoxNone)
                .child(
                    view()
                        .absolute()
                        .w_full()
                        .h_full()
                        .pointer_events(PointerEvents::None)
                        .rounded_tl(move || px(radii.get()[0] as f32 * ed.zoom_factor()))
                        .rounded_tr(move || px(radii.get()[1] as f32 * ed.zoom_factor()))
                        .rounded_bl(move || px(radii.get()[2] as f32 * ed.zoom_factor()))
                        .rounded_br(move || px(radii.get()[3] as f32 * ed.zoom_factor()))
                        .border_1()
                        .border_color(rgb(color)),
                )
                .children((0..4).map(move |k| {
                    let start = signal(None::<(f32, f32, i32, bool)>);
                    let (sx, sy) = (
                        if k % 2 == 0 { 1. } else { -1. },
                        if k < 2 { 1. } else { -1. },
                    );
                    let pos = move |x: bool| {
                        let l = ed.get(i);
                        let side = if x { l.w } else { l.h } as f32 * ed.zoom_factor();
                        let z = ed.zoom_factor();
                        let inset = (radii.get()[k] as f32 * z).max(14.).min(side / 2. - 7.);
                        px((if (if x { sx } else { sy }) > 0. {
                            inset
                        } else {
                            side - inset
                        }) - 7.)
                    };
                    center()
                        .absolute()
                        .w(px(14.))
                        .h(px(14.))
                        .left(move || pos(true))
                        .top(move || pos(false))
                        .test_id(&format!("radius-{i}-{k}"))
                        .tooltip(tip("Corner radius"))
                        .on_mouse_enter(move |_: &MouseEvent| over_handle.set(true))
                        .on_mouse_leave(move |_: &MouseEvent| over_handle.set(false))
                        .on_touch(move |e: &TouchEvent| {
                            if e.phase == TouchPhase::Cancel
                                || (e.phase != TouchPhase::Start && ed.ui.cancelled.get())
                            {
                                active.set(None);
                                start.set(None);
                                ed.finish_resize(true);
                                return;
                            }
                            let Some(p) = e.points.first() else { return };
                            let (x, y) = (p.page.x.0, p.page.y.0);
                            if e.phase == TouchPhase::Start {
                                ed.ui.cancelled.set(false);
                                ed.ui.resizing.set(Some(ed.snapshot()));
                                start.set(Some((
                                    x,
                                    y,
                                    radii.get()[k],
                                    e.modifiers.alt || ed.get(i).style.corners.is_some(),
                                )));
                                active.set(Some(k));
                                return;
                            }
                            let Some((ox, oy, base, single)) = start.get() else {
                                return;
                            };
                            if !shape_drag(ed, e.phase, (x - ox).hypot(y - oy)) {
                                if e.phase == TouchPhase::End {
                                    active.set(None);
                                    start.set(None);
                                }
                                return;
                            }
                            let before = ed.get(i);
                            let (sin, cos) = (before.angle as f32).to_radians().sin_cos();
                            let dx = ((x - ox) * cos + (y - oy) * sin) * sx;
                            let dy = ((y - oy) * cos - (x - ox) * sin) * sy;
                            let delta = if dx.abs() > dy.abs() { dx } else { dy };
                            let value = (base + (delta / ed.zoom_factor()).round() as i32)
                                .clamp(0, before.w.min(before.h) / 2);
                            let mut next = before.clone();
                            if value != before.radii()[k] {
                                if single {
                                    next.style.corners.get_or_insert([before.radius; 4])[k] = value;
                                } else {
                                    next.radius = value;
                                }
                            }
                            shape_sample(ed, i, e.phase, &before, next);
                            if e.phase == TouchPhase::End {
                                active.set(None);
                                start.set(None);
                                ed.finish_resize(false)
                            }
                        })
                        .child(
                            view()
                                .opacity(move || {
                                    if active.get().is_some()
                                        || over_handle.get()
                                        || (ed.ui.hover.get() == Some(i)
                                            && ed.drag.get() == Drag::default())
                                    {
                                        1_f32
                                    } else {
                                        0_f32
                                    }
                                })
                                .w(px(10.))
                                .h(px(10.))
                                .rounded(px(5.))
                                .border_1()
                                .border_color(rgb(color))
                                .bg(rgb(PAPER))
                                .pointer_events(PointerEvents::None),
                        )
                        .child(when(
                            move || active.get() == Some(k) && !ed.ui.cancelled.get(),
                            move || {
                                text(move || format!("{} {}", tr("Radius"), radii.get()[k]))
                                    .test_id("Radius badge")
                                    .absolute()
                                    .top(px(-22.))
                                    .when(k % 2 == 0, |v| v.left(px(12.)))
                                    .when(k % 2 == 1, |v| v.right(px(12.)))
                                    .number_of_lines(1)
                                    .font_family("Inter")
                                    .text_size(px(11.))
                                    .text_color(rgb(PAPER))
                                    .bg(rgb(color))
                                    .rounded(px(3.))
                                    .px(px(4.))
                                    .py(px(2.))
                                    .pointer_events(PointerEvents::None)
                            },
                        ))
                }))
        },
    )
}
