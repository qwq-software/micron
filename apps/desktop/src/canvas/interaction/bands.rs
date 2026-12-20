use super::*;

pub(super) type Marks = ui::element::Memo<[Vec<layout::Gap>; 2]>;

// Draw all visible stripes in one canvas. Clip before tessellating so a zoomed
// document cannot generate a line for each offscreen stripe.
pub(super) fn bands(ed: Editor, i: usize, marks: Marks) -> View {
    view()
        .absolute()
        .w_full()
        .h_full()
        .pointer_events(PointerEvents::None)
        .child(dynamic(move || {
            let mut pen = Painter::new();
            let z = ed.zoom_factor();
            let [left, top, right, bottom] = viewport(ed, i, z);
            let mut rects = Vec::new();
            marks.with(|both| {
                for (axis, list) in both.iter().enumerate() {
                    for m in list {
                        let [x, y] = m.center.map(|v| v as f32 * z);
                        let [a, b] = m.size.map(|v| v as f32 * z * 0.5);
                        let (x0, y0, x1, y1) = (
                            (x - a).max(left),
                            (y - b).max(top),
                            (x + a).min(right),
                            (y + b).min(bottom),
                        );
                        if x1 - x0 >= 1. && y1 - y0 >= 1. {
                            rects.push(([x0, y0, x1, y1], axis));
                        }
                    }
                }
            });
            pen = pen.fill_color(rgba(0xff42b013));
            for &([x, y, r, b], _) in &rects {
                pen = pen.fill_rect(x, y, r - x, b - y);
            }
            pen = pen
                .stroke_color(rgba(0xff48b955))
                .line_width(1.25)
                .begin_path();
            for &([x, y, r, b], _) in &rects {
                let d = ((x + y) / 7.).ceil() * 7.;
                for k in 0..(((r + b - d) / 7.).ceil() as usize).min(4096) {
                    let d = d + 7. * k as f32;
                    let a = x.max(d - b);
                    let end = r.min(d - y);
                    pen = pen.move_to(a, d - a).line_to(end, d - end);
                }
            }
            pen = pen
                .stroke()
                .stroke_color(rgba(0xc251ffc0))
                .line_width(0.75)
                .line_dash(&[px(4.), px(3.)])
                .begin_path();
            for ([x, y, r, b], axis) in rects {
                if axis == 1 {
                    pen = pen.move_to(x, y).line_to(r, y).move_to(x, b).line_to(r, b);
                } else {
                    pen = pen.move_to(x, y).line_to(x, b).move_to(r, y).line_to(r, b);
                }
            }
            canvas(pen.stroke()).absolute().w_full().h_full()
        }))
}
pub(super) fn viewport(ed: Editor, i: usize, z: f32) -> [f32; 4] {
    let (cx, cy) = ed.camera.get();
    let [_, _, w, h] = ed.canvas_viewport();
    let l = ed.get(i);
    let left = (cx - l.exact(0) as f32) * z - w / 2. - 8.;
    let top = (cy - l.exact(1) as f32) * z - h / 2. - 8.;
    [left, top, left + w + 16., top + h + 16.]
}
