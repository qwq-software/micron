use super::*;
pub(crate) fn layer(ed: Editor, i: usize) -> View {
    let seeds = signal(Vec::<[f64; 2]>::new());
    let at = signal(None::<(f32, f32)>);
    view()
        .absolute()
        .w_full()
        .h_full()
        .test_id(&format!("vector-surface-{i}"))
        .on_mouse_move(move |e: &MouseEvent| at.set(Some((e.position.x.0, e.position.y.0))))
        .on_mouse_leave(move |_: &MouseEvent| {
            if seeds.get().is_empty() {
                at.set(None)
            }
        })
        .on_touch(move |e: &TouchEvent| {
            if e.phase == TouchPhase::Cancel {
                seeds.set(vec![]);
                return;
            }
            if e.phase == TouchPhase::Start {
                activate(ed, i);
                seeds.set(vec![]);
            }
            if !writable(ed, i) {
                return;
            }
            let l = ed.get(i);
            let z = ed.zoom_factor();
            if let Some(p) = e.points.first() {
                let (x, y) = (p.location.x.0, p.location.y.0);
                at.set(Some((x, y)));
                let pt = [l.exact(0) + (x / z) as f64, l.exact(1) + (y / z) as f64];
                seeds.update(|v| {
                    if v.len() < 256
                        && v.last()
                            .is_none_or(|a| (a[0] - pt[0]).hypot(a[1] - pt[1]) > 1.)
                    {
                        v.push(pt)
                    }
                });
            }
            if e.phase == TouchPhase::End {
                let points = seeds.get();
                seeds.set(vec![]);
                if !points.is_empty() {
                    boolean::gesture(ed, &points, e.modifiers.alt)
                }
            }
        })
        .child(dynamic(move || {
            let mut body = view()
                .absolute()
                .w_full()
                .h_full()
                .pointer_events(PointerEvents::None);
            let Some((x, y)) = at.get() else { return body };
            let l = ed.get(i);
            let z = ed.zoom_factor();
            let path = seeds.get();
            let mut pen = Painter::new()
                .stroke_color(rgb(BLUE))
                .line_width(2.)
                .begin_path();
            let seed = [l.exact(0) + (x / z) as f64, l.exact(1) + (y / z) as f64];
            for ring in boolean::hovered_region(ed, seed) {
                for (j, p) in ring.iter().chain(ring.first()).enumerate() {
                    let a = (p[0] - l.exact(0)) as f32 * z;
                    let b = (p[1] - l.exact(1)) as f32 * z;
                    pen = if j == 0 {
                        pen.move_to(a, b)
                    } else {
                        pen.line_to(a, b)
                    };
                }
            }
            for (j, p) in path.iter().enumerate() {
                let (a, b) = (
                    ((p[0] - l.exact(0)) as f32) * z,
                    ((p[1] - l.exact(1)) as f32) * z,
                );
                pen = if j == 0 {
                    pen.move_to(a, b)
                } else {
                    pen.line_to(a, b)
                }
            }
            body = body.child(canvas(pen.stroke()).absolute().w_full().h_full());
            body
        }))
}
