use super::*;
pub(crate) fn start(ed: Editor, simplify: bool) {
    let Some(i) = ed.selected.get() else { return };
    let op = if simplify {
        Operation::Simplify(100)
    } else {
        Operation::Offset(20., false)
    };
    if ed.ids().len() != 1
        || ed.preview.get()
        || ed.motion.mode.get() == 3
        || !ed.children_of(i).is_empty()
        || ed.ancestors_match(i, |_, p| p.locked)
    {
        ed.notify("Select an editable shape or path");
        return;
    }
    if let Err(msg) = op.apply(&ed.get(i)) {
        ed.notify(msg);
        return;
    }
    ed.choose(0);
    ed.motion.stop();
    ed.path_preview.set(Some((i, op)));
}
pub(crate) fn apply(ed: Editor) {
    let Some((i, op)) = ed.path_preview.get() else {
        return;
    };
    if ed.selected.get() != Some(i)
        || ed.preview.get()
        || ed.motion.mode.get() == 3
        || ed.ancestors_match(i, |_, p| p.locked)
    {
        ed.path_preview.set(None);
        return;
    }
    let old = ed.get(i);
    match op.apply(&old) {
        Ok(next) => {
            ed.path_preview.set(None);
            if next != old {
                ed.edit(i, |l| *l = next)
            }
        }
        Err(msg) => ed.notify(msg),
    }
}
// Keep the gesture mounted even when an inset briefly collapses the path.
pub(crate) fn surface(ed: Editor) -> View {
    let start = signal(None);
    view()
        .absolute()
        .w_full()
        .h_full()
        .test_id("Path canvas")
        .cursor(move || {
            if start.with(|v| matches!(v, Some((_, _, _, true, _)))) {
                Cursor::NsResize
            } else {
                Cursor::EwResize
            }
        })
        .on_touch(move |e: &TouchEvent| {
            if e.phase == TouchPhase::Cancel {
                if let Some((initial, _, _, _, _)) = start.get() {
                    ed.path_preview.set(Some(initial));
                }
                start.set(None);
                return;
            }
            let Some(p) = e.points.first() else { return };
            let (x, y) = (p.page.x.0, p.page.y.0);
            let Some((id, op)) = ed.path_preview.get() else {
                return;
            };
            if e.phase == TouchPhase::Start {
                let l = ed.get(id);
                let (u, v) = ed.world_precise(x, y);
                let side =
                    |n: f32, axis| (n as f64 - l.exact(axis)) / l.exact(axis + 2).max(1.) - 0.5;
                let (sx, sy) = (side(u, 0), side(v, 1));
                let vertical = matches!(op, Operation::Offset(..)) && sy.abs() > sx.abs().max(0.25);
                let sign = if vertical && sy < 0. || !vertical && sx < -0.25 {
                    -1.
                } else {
                    1.
                };
                start.set(Some(((id, op), x, y, vertical, sign)));
                return;
            }
            let Some(((i, initial), ox, oy, vertical, sign)) = start.get() else {
                return;
            };
            if e.phase == TouchPhase::End {
                start.set(None)
            }
            if i != id {
                return;
            }
            let delta = if vertical { y - oy } else { x - ox };
            if delta == 0. {
                ed.path_preview.set(Some((i, initial)));
                return;
            }
            let next = match initial {
                Operation::Offset(n, round) => Operation::Offset(
                    (n + sign * f64::from(delta / ed.zoom_factor()))
                        .clamp(-10000., 10000.)
                        .round(),
                    round,
                ),
                Operation::Simplify(n) => Operation::Simplify(
                    (n as f32 + delta * 100. / 96.).round().clamp(0., 100.) as u8,
                ),
                _ => return,
            };
            if next != op {
                ed.path_preview.set(Some((id, next)));
            }
        })
}

pub(crate) fn overlay(ed: Editor, i: usize) -> AnyElement {
    dynamic(move || {
        let Some((id, op)) = ed.path_preview.get() else {
            return view();
        };
        if id != i {
            return view();
        }
        let source = ed.get(i);
        let Ok(next) = op.apply(&source) else {
            return view();
        };
        let Some(l) = (if next.style.contours.is_some() {
            Some(next)
        } else {
            path_copy(next)
        }) else {
            return view();
        };
        let z = ed.zoom_factor();
        let (dx, dy) = (
            ((l.exact(0) - source.exact(0)) as f32) * z,
            ((l.exact(1) - source.exact(1)) as f32) * z,
        );
        let mut pen = Painter::new()
            .stroke_color(rgb(if matches!(op, Operation::Offset(..)) {
                0xff00b8
            } else {
                0xb3b3b3
            }))
            .line_width(1.)
            .begin_path();
        let mut body = view()
            .absolute()
            .w_full()
            .h_full()
            .test_id("path-preview")
            .pointer_events(PointerEvents::None);
        let marker = |x: f32, y: f32| anchor(|| false).absolute().left(px(x - 4.)).top(px(y - 4.));
        if let Some(paths) = &l.style.contours {
            for ring in paths {
                for (j, &[x, y]) in ring
                    .iter()
                    .chain(ring.first().filter(|_| l.contour_closed(ring)))
                    .enumerate()
                {
                    let (u, v) = screen(&l, (x as f32, y as f32), z);
                    pen = if j == 0 {
                        pen.move_to(u + dx, v + dy)
                    } else {
                        pen.line_to(u + dx, v + dy)
                    };
                    if matches!(op, Operation::Simplify(_)) && j < ring.len() {
                        body = body.child(marker(u + dx, v + dy));
                    }
                }
            }
        }
        for (n, &p) in l.points.iter().enumerate() {
            let (x, y) = screen(&l, p, z);
            let (x, y) = (x + dx, y + dy);
            if n == 0 {
                pen = pen.move_to(x, y)
            } else if let Some(&[a, b, c, d]) =
                l.style.curves.as_ref().and_then(|v| v.get(&(n - 1)))
            {
                let point_px = |x, y| {
                    let (u, v) = screen(&l, (x, y), z);
                    point(px(u + dx), px(v + dy))
                };
                pen = pen.bezier_curve_to(point_px(a, b), point_px(c, d), point(px(x), px(y)));
            } else {
                pen = pen.line_to(x, y)
            }
            if matches!(op, Operation::Simplify(_)) {
                body = body.child(marker(x, y));
            }
        }
        view()
            .absolute()
            .w_full()
            .h_full()
            .pointer_events(PointerEvents::None)
            .child(canvas(pen.stroke()).absolute().w_full().h_full())
            .child(body)
    })
}
pub(crate) fn bar(ed: Editor) -> View {
    let simple = ed
        .path_preview
        .with(|v| matches!(v, Some((_, Operation::Simplify(_)))));
    let value = move || match ed.path_preview.get() {
        Some((_, Operation::Offset(v, _))) => v,
        Some((_, Operation::Simplify(v))) => v as f64,
        _ => 0.,
    };
    let set = move |v: f64| {
        ed.path_preview.update(|state| {
            if let Some((_, op)) = state {
                match op {
                    Operation::Offset(x, _) => *x = v,
                    Operation::Simplify(x) => *x = v as u8,
                    _ => {}
                }
            }
        })
    };
    let ratio = move || {
        if simple {
            value() as f32 / 100.
        } else {
            (0.5 + value() as f32 / 200.).clamp(0., 1.)
        }
    };
    let draft = signal(None::<String>);
    let mut bar = row()
        .h(px(40.))
        .gap(px(8.))
        .px(px(8.))
        .bg(rgb(tone(PAPER)))
        .rounded(px(13.))
        .shadow_md()
        .child(bold(if simple { "Simplify" } else { "Offset" }))
        .child(view().h_full().w(px(1.)).bg(rgb(tone(LINE))));
    let mut field = row().bg(rgb(tone(GRAY))).h(px(24.)).rounded(px(5.));
    if !simple {
        field = field
            .child(
                input()
                    .test_id("Offset amount")
                    .select_text_on_focus(true)
                    .w(px(64.))
                    .px(px(8.))
                    .h(px(24.))
                    .text_size(px(11.))
                    .text_color(rgb(tone(INK)))
                    .value(move || draft.get().unwrap_or_else(|| value().to_string()))
                    .on_change(move |s: &str| {
                        draft.set(Some(s.to_string()));
                        if let Ok(v) = s.parse::<f64>()
                            && v.abs() <= 10000.
                        {
                            set(v)
                        }
                    })
                    .on_blur(move || draft.set(None))
                    .on_submit(move |s: &str| {
                        if let Ok(v) = s.parse::<f64>()
                            && v.abs() <= 10000.
                        {
                            set(v);
                            apply(ed)
                        }
                    }),
            )
            .child(view().h_full().w(px(1.)).bg(rgb(tone(PAPER))));
    }
    let slider = view()
        .test_id("Path slider")
        .cursor(Cursor::EwResize)
        .w(px(120.))
        .h(px(24.))
        .justify_center()
        .on_touch(move |e: &TouchEvent| {
            if let Some(p) = e.points.first()
                && e.phase != TouchPhase::Cancel
            {
                let t = ((p.location.x.0 - 12.) / 96.).clamp(0., 1.) as f64;
                draft.set(None);
                set(if simple { t * 100. } else { t * 200. - 100. }.round());
            }
        })
        .child(
            view()
                .mx(px(12.))
                .h(px(4.))
                .rounded(px(2.))
                .bg(rgb(tone(LINE)))
                .child(
                    view()
                        .absolute()
                        .left(move || px(if simple { 0. } else { 96. * ratio().min(0.5) }))
                        .w(move || px(96. * (ratio() - if simple { 0. } else { 0.5 }).abs()))
                        .h_full()
                        .bg(rgb(BLUE)),
                ),
        )
        .child(
            view()
                .absolute()
                .test_id("Path thumb")
                .left(move || px(6. + 96. * ratio()))
                .top(px(6.))
                .w(px(12.))
                .h(px(12.))
                .rounded(px(6.))
                .bg(rgb(PAPER))
                .shadow_xs(),
        );
    bar = bar.child(field.child(slider));
    if simple {
        bar = bar.child(
            text(move || {
                let Some((i, Operation::Simplify(n))) = ed.path_preview.get() else {
                    return String::new();
                };
                let l = ed.get(i);
                format!(
                    "ε {:.2} px",
                    micron_vector::tolerance(l.exact(2), l.exact(3), n)
                )
            })
            .text_size(px(11.))
            .text_color(rgb(tone(MUTED))),
        );
    }
    if !simple {
        let mut joins = row().bg(rgb(tone(GRAY))).rounded(px(5.));
        for round in [false, true] {
            let name = if round { "Round" } else { "Square" };
            let active = move || matches!(ed.path_preview.get(), Some((_,Operation::Offset(_,r))) if round==r);
            joins = joins.child(
                button()
                    .test_id(name)
                    .tooltip(tip(name))
                    .w(px(24.))
                    .h(px(24.))
                    .rounded(px(5.))
                    .border_1()
                    .border_color(move || rgb(tone(if active() { LINE } else { GRAY })))
                    .bg(move || rgb(tone(if active() { PAPER } else { GRAY })))
                    .on_press(move || {
                        ed.path_preview.update(|s| {
                            if let Some((_, Operation::Offset(_, r))) = s {
                                *r = round
                            }
                        })
                    })
                    .child(icon(
                        if round {
                            glyph!("offset-round")
                        } else {
                            glyph!("offset-square")
                        },
                        16.,
                        INK,
                    )),
            );
        }
        bar = bar.child(joins);
    }
    view()
        .mb(px(8.))
        .items_center()
        .pointer_events(PointerEvents::BoxNone)
        .child(
            bar.child(view().h_full().w(px(1.)).bg(rgb(tone(LINE))))
                .child(
                    button()
                        .test_id("Cancel path")
                        .h(px(24.))
                        .px(px(8.))
                        .border_1()
                        .border_color(rgb(tone(LINE)))
                        .child(label("Cancel"))
                        .on_press(move || ed.path_preview.set(None)),
                )
                .child(
                    primary_button()
                        .test_id("Apply path")
                        .w(px(24.))
                        .h(px(24.))
                        .tooltip(tip("Apply"))
                        .child(icon(glyph!("check"), 16., PAPER))
                        .on_press(move || apply(ed)),
                ),
        )
}
