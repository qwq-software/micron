use crate::*;
use commands::Bounds;
pub use micron_vector::brush::Brush;
use micron_vector::brush::{brush_paths, outline};
pub(crate) use micron_vector::hit::stroke_hit;
use micron_vector::hit::{handles, segment_handles};
// Pen, brush and pencil keep independent settings during a drawing session.
const BRUSH_TOOLS: [usize; 3] = [3, 15, 10];
pub(super) const BRUSH_DEFAULTS: [Brush; 3] =
    [Brush::new(1, 100), Brush::new(8, 78), Brush::new(3, 100)];
fn brush_index(tool: usize) -> Option<usize> {
    BRUSH_TOOLS.iter().position(|&kind| kind == tool)
}
type Pixel = (i32, i32);

pub(super) const SHAPE_FILL: u32 = 0xd9d9d9;
pub(super) const SECTION_FILL: u32 = 0xe6e6e6;
pub(super) const NOTE_FILL: u32 = 0xfff4ad;

/// New native layers share the same paint and geometry defaults in the canvas
/// and command bridge. Importers and existing documents retain their own data.
pub(crate) fn new_layer(kind: usize, name: &str, page: usize) -> Layer {
    let mut l = Layer::new(name, page);
    l.kind = kind;
    l.w = 100;
    l.h = 100;
    l.fill = SHAPE_FILL;
    l.clip = kind == 1;
    match kind {
        1 => l.fill = PAPER,
        5 => l.fill = SECTION_FILL,
        document::SLICE_KIND => {
            l.filled = false;
            l.style.absolute = true;
        }
        4 => {
            l.fill = 0;
            l.content = "Text".into();
            l.h = 16;
            l.style.sizing = [layout::Size::Hug; 2];
            l.style.text_align = [0, 0];
        }
        9 | 14 => {
            l.filled = false;
            l.stroke = true;
            micron_vector::shapes::line_style(&mut l);
            l.h = 1;
            l.points = vec![(0., 0.5), (1., 0.5)];
        }
        _ => {
            if let Some(index) = brush_index(kind) {
                l.filled = false;
                l.stroke = true;
                // Drawing tools start on a centerline, even if the user later closes it.
                l.style.stroke_position = 1;
                BRUSH_DEFAULTS[index].apply(&mut l);
            }
        }
    }
    l
}
pub(crate) fn default_polygon(l: &mut Layer) {
    if matches!(l.kind, 11..=13) {
        micron_vector::shapes::radial(l, if l.kind == 12 { 5 } else { 3 }, 382, 0)
    }
}

// A dragged anchor owns one tangent. Adjacent cubics share its direction.
fn controls(points: &[Pixel], tangents: &[Pixel], n: usize) -> Option<[Pixel; 2]> {
    let (p, q) = (points[n], points[n + 1]);
    let a = tangents.get(n).copied().unwrap_or_default();
    let b = tangents.get(n + 1).copied().unwrap_or_default();
    (a != (0, 0) || b != (0, 0)).then_some([(p.0 + a.0, p.1 + a.1), (q.0 - b.0, q.1 - b.1)])
}

impl Editor {
    fn pen_anchor(self, pt: Pixel) -> Pixel {
        self.path.with(|p| {
            if p.len() >= 3
                && ((pt.0 - p[0].0) as f32).hypot((pt.1 - p[0].1) as f32) * self.zoom_factor() < 7.
            {
                p[0]
            } else {
                pt
            }
        })
    }

    pub(crate) fn pen_down(self, pt: Pixel) {
        let anchor = self.pen_anchor(pt);
        // A second click on the active node edits its outgoing tangent.
        if self.path.with(|p| p.last() == Some(&anchor)) {
            return;
        }
        self.path.update(|p| p.push(anchor));
        self.pen_tangents.update(|v| v.push((0, 0)));
    }
    pub(crate) fn pen_drag(self, delta: Pixel, end: bool) {
        let closed = self.path.with(|p| p.len() >= 4 && p.first() == p.last());
        self.pen_tangents.update(|v| {
            let tangent = if closed && delta == (0, 0) {
                v[0]
            } else {
                delta
            };
            if let Some(t) = v.last_mut() {
                *t = tangent
            }
        });
        if end && closed {
            self.finish_path(true)
        }
    }

    pub fn brush(self) -> Option<Signal<Brush>> {
        Some(self.brushes[brush_index(self.tool.get())?])
    }
    pub fn choose(self, n: usize) {
        self.end_vector();
        self.ui.smart_marks.set(vec![]);
        self.path.set(vec![]);
        self.pen_tangents.set(vec![]);
        toolbar::remember_choice(self, n);
        self.tool.set(n);
        if n == 6 {
            self.ui.versions.hide();
            self.options.comments.set(true);
            self.select(vec![])
        }
        self.editing.set(None)
    }
    pub fn finish_path(self, closed: bool) {
        let points = self.path.get();
        let tool = self.tool.get();
        if points.len() < 2 {
            return;
        }
        let mut curves = std::collections::BTreeMap::new();
        if tool == 3 {
            self.pen_tangents.with(|v| {
                for n in 0..points.len() - 1 {
                    if let Some(c) = controls(&points, v, n) {
                        curves.insert(n, c);
                    }
                }
            });
        }
        let mut min = points[0];
        let mut max = min;
        for &(x, y) in points.iter().chain(curves.values().flatten()) {
            min = (min.0.min(x), min.1.min(y));
            max = (max.0.max(x), max.1.max(y));
        }
        let b = Bounds::from_points(min, max);
        let mut l = new_layer(
            tool,
            &self.next_layer_name(editor::TOOLS[tool]),
            self.page.get(),
        );
        if let Some(style) = self.brush() {
            style.get().apply(&mut l);
        }
        l.x = b.x;
        l.y = b.y;
        l.w = b.w;
        l.h = b.h;
        let local = |(x, y): Pixel| ((x - b.x) as f32 / b.w as f32, (y - b.y) as f32 / b.h as f32);
        l.points = points.into_iter().map(local).collect();
        if !curves.is_empty() {
            l.style.curves = Some(
                curves
                    .into_iter()
                    .map(|(n, [a, b])| {
                        let ((x, y), (u, v)) = (local(a), local(b));
                        (n, [x, y, u, v])
                    })
                    .collect(),
            );
        }
        if tool == 15 {
            let b = self.brushes[1].get();
            self.path.with(|pts| {
                self.pressure.with(|ps| {
                    if let Some(ring) = brush_paths(pts, ps, b) {
                        outline(&mut l, ring, b);
                    }
                })
            });
        }
        if tool == 15 && l.points.len() >= 3 {
            l.style.curves = Some(
                (0..l.points.len() - 1)
                    .map(|i| (i, handles(&l.points, i)))
                    .collect(),
            );
        }
        self.path.set(vec![]);
        self.pen_tangents.set(vec![]);
        batch(|| {
            self.add(l);
            if closed
                && tool == 3
                && self.tool.get() == 0
                && let Some(i) = self.selected.get()
            {
                self.edit_leaf(i);
            }
            if matches!(tool, 10 | 15) {
                self.tool.set(tool);
            }
        })
    }
    pub fn draw_path(self, pt: (i32, i32), end: bool) {
        let z = self.zoom_factor();
        let tool = self.tool.get();
        let (last, len) = self.path.with(|p| (p.last().copied(), p.len()));
        if !end
            && tool == 15
            && last.is_some_and(|p| ((pt.0 - p.0) as f32).hypot((pt.1 - p.1) as f32) * z < 2.)
        {
            return;
        }
        if end && len == 1 && last == Some(pt) && matches!(tool, 10 | 15) {
            // A single tap is a dot, not a dangling one-point path.
            self.path.update(|v| v.push(pt));
        }
        if last != Some(pt) {
            self.path.update(|v| {
                if tool == 10 && v.len() >= 2 {
                    let a = v[v.len() - 2];
                    let b = v[v.len() - 1];
                    let delta = |(x, y): (i32, i32)| {
                        (
                            i128::from(x) - i128::from(b.0),
                            i128::from(y) - i128::from(b.1),
                        )
                    };
                    let (ax, ay) = delta(a);
                    let (cx, cy) = delta(pt);
                    if ax * cy == ay * cx && ax * cx + ay * cy < 0 {
                        v.pop();
                    }
                }
                v.push(pt)
            })
        }
        if end && self.tool.get() != 3 {
            self.finish_path(false)
        }
    }
}
// Keep pointer motion independent of the committed segments and undo state.
pub(super) fn pen_preview(ed: Editor, cursor: Signal<Option<(f32, f32)>>) -> AnyElement {
    dynamic(move || {
        let empty = || view().absolute().pointer_events(PointerEvents::None);
        if ed.tool.get() != 3 || ed.preview.get() || ed.ui.hand.get() || !ed.popup.get().is_empty()
        {
            return empty();
        }
        let Some((x, y)) = cursor.get() else {
            return empty();
        };
        let Some(start) = ed.path.with(|p| p.last().copied()) else {
            return empty();
        };
        let end = ed.pen_anchor(ed.world(x, y));
        if start == end {
            return empty();
        }
        // A click on the first anchor restores its incoming tangent in pen_drag.
        let closing = ed.path.with(|p| p.len() >= 3 && p[0] == end);
        let tangents = ed.pen_tangents.with(|v| {
            [
                v.last().copied().unwrap_or_default(),
                if closing {
                    v.first().copied().unwrap_or_default()
                } else {
                    (0, 0)
                },
            ]
        });
        let z = ed.zoom_factor();
        let cam = ed.camera.get();
        let size = window();
        let screen = |(x, y): Pixel| {
            point(
                px((x as f32 - cam.0) * z + size.width.0 / 2.),
                px((y as f32 - cam.1) * z + size.height.0 / 2.),
            )
        };
        let from = screen(start);
        let to = screen(end);
        let pen = Painter::new()
            .stroke_color(rgb(BLUE))
            .line_width(1.)
            .begin_path()
            .move_to(from.x.0, from.y.0);
        let pen = match controls(&[start, end], &tangents, 0) {
            Some([a, b]) => pen.bezier_curve_to(screen(a), screen(b), to),
            None => pen.line_to(to.x.0, to.y.0),
        };
        empty()
            .test_id("Pen next segment")
            .left(px(-size.width.0 / 2.))
            .top(px(-size.height.0 / 2.))
            .w(size.width)
            .h(size.height)
            .child(canvas(pen.stroke()).absolute().w(size.width).h(size.height))
    })
}

pub fn path_preview(ed: Editor) -> AnyElement {
    dynamic(move || {
        ed.path.with(|points| {
            if points.is_empty() {
                return view().absolute();
            }
            let z = ed.zoom_factor();
            let cam = ed.camera.get();
            let size = window();
            let pen_tool = ed.tool.get() == 3;
            let mut pen = Painter::new()
                .stroke_color(rgb(if pen_tool {
                    gestures::vector::PATH_GRAY
                } else {
                    BLUE
                }))
                .line_width(if pen_tool { 1. } else { 1.5 });
            if let Some(style) = ed.brush() {
                let style = style.get();
                pen = pen
                    .stroke_color(paint::ink(style.color, style.alpha))
                    .line_width((style.width as f32 * z).max(1.))
                    .line_cap(
                        [
                            ui::canvas::LineCap::Butt,
                            ui::canvas::LineCap::Round,
                            ui::canvas::LineCap::Square,
                        ][style.cap],
                    );
            }
            if ed.tool.get() == 15 {
                let b = ed.brushes[1].get();
                if let Some(paths) = ed.pressure.with(|ps| brush_paths(points, ps, b)) {
                    pen = pen.begin_path();
                    for ring in paths {
                        for (i, [x, y]) in ring.into_iter().enumerate() {
                            let x = (x as f32 - cam.0) * z + size.width.0 / 2.;
                            let y = (y as f32 - cam.1) * z + size.height.0 / 2.;
                            pen = if i == 0 {
                                pen.move_to(x, y)
                            } else {
                                pen.line_to(x, y)
                            };
                        }
                        pen = pen.close_path();
                    }
                    return view().absolute().pointer_events(PointerEvents::None).child(
                        canvas(pen.fill_color(paint::ink(b.color, b.alpha)).fill())
                            .absolute()
                            .left(px(-size.width.0 / 2.))
                            .top(px(-size.height.0 / 2.))
                            .w(size.width)
                            .h(size.height),
                    );
                }
            }
            pen = pen.begin_path();
            let smooth = ed.tool.get() == 15 && points.len() >= 3;
            let screen = |x, y| {
                point(
                    px((x - cam.0) * z + size.width.0 / 2.),
                    px((y - cam.1) * z + size.height.0 / 2.),
                )
            };
            for (i, (x, y)) in points.iter().enumerate() {
                let x = (*x as f32 - cam.0) * z + size.width.0 / 2.;
                let y = (*y as f32 - cam.1) * z + size.height.0 / 2.;
                pen = if i == 0 {
                    pen.move_to(x, y)
                } else if pen_tool
                    && let Some([a, b]) = ed.pen_tangents.with(|v| controls(points, v, i - 1))
                {
                    pen.bezier_curve_to(
                        screen(a.0 as f32, a.1 as f32),
                        screen(b.0 as f32, b.1 as f32),
                        point(px(x), px(y)),
                    )
                } else if smooth {
                    let [a, b, c, d] = segment_handles(i - 1, points.len(), |j| {
                        let (x, y) = points[j];
                        (x as f32, y as f32)
                    });
                    pen.bezier_curve_to(screen(a, b), screen(c, d), point(px(x), px(y)))
                } else {
                    pen.line_to(x, y)
                };
            }
            if pen_tool
                && let Some(&(x, y)) = points.last()
                && let Some((dx, dy)) = ed.pen_tangents.with(|v| v.last().copied())
                && (dx, dy) != (0, 0)
            {
                let a = screen((x - dx) as f32, (y - dy) as f32);
                let b = screen((x + dx) as f32, (y + dy) as f32);
                pen = pen
                    .stroke()
                    .begin_path()
                    .line_width(1.)
                    .stroke_color(rgb(gestures::vector::PATH_GRAY))
                    .move_to(a.x.0, a.y.0)
                    .line_to(b.x.0, b.y.0);
                for p in [a, b] {
                    let (x, y) = (p.x.0, p.y.0);
                    pen = pen
                        .move_to(x, y - 4.)
                        .line_to(x + 4., y)
                        .line_to(x, y + 4.)
                        .line_to(x - 4., y)
                        .close_path();
                }
            }
            // Preview the same weight and marker geometry used after release.
            if let [a, b] = points.as_slice()
                && matches!(ed.tool.get(), 9 | 14)
            {
                let weight = micron_vector::shapes::line_weight(ed.tool.get()) as f32;
                pen = pen.line_width(weight * z).stroke();
                let (dx, dy) = ((b.0 - a.0) as f32, (b.1 - a.1) as f32);
                let len = dx.hypot(dy);
                if ed.tool.get() == 14 && len > 0. {
                    let tip = screen(b.0 as f32, b.1 as f32);
                    let unit = weight * z / len;
                    pen = pen.begin_path();
                    for (j, (u, v)) in Layer::LINE_ARROW.into_iter().enumerate() {
                        let pos = point(
                            px(tip.x.0 + unit * (u * dx - v * dy)),
                            px(tip.y.0 + unit * (u * dy + v * dx)),
                        );
                        pen = if j == 0 {
                            pen.move_to(pos.x.0, pos.y.0)
                        } else {
                            pen.line_to(pos.x.0, pos.y.0)
                        };
                    }
                    pen = pen.close_path().fill_color(rgb(BLUE)).fill();
                }
            } else {
                pen = pen.stroke();
            }
            view()
                .absolute()
                .pointer_events(PointerEvents::None)
                .child(
                    canvas(pen)
                        .absolute()
                        .left(px(-size.width.0 / 2.))
                        .top(px(-size.height.0 / 2.))
                        .w(size.width)
                        .h(size.height),
                )
                .when(pen_tool, |v| {
                    let last = points.len() - 1;
                    v.children(points.iter().copied().enumerate().map(move |(n, (x, y))| {
                        center()
                            .absolute()
                            .w(px(10.))
                            .h(px(10.))
                            .left(px((x as f32 - cam.0) * z - 5.))
                            .top(px((y as f32 - cam.1) * z - 5.))
                            .child(gestures::vector::anchor(move || n == last))
                    }))
                })
        })
    })
}
pub fn shape(l: &Layer, z: f32) -> CanvasView {
    draw_path(l, z, false)
}
pub(super) fn outline_path(l: &Layer, z: f32) -> CanvasView {
    draw_path(l, z, true)
}
fn draw_path(l: &Layer, z: f32, outline: bool) -> CanvasView {
    let w = l.exact(2) as f32 * z;
    let h = l.exact(3) as f32 * z;
    // Native canvas backings crop at their bounds, including round line
    // caps. Enlarge the backing only, leaving layout and hit coordinates intact.
    let pad = if outline {
        1.
    } else if l.stroke {
        (l.style.stroke_width() * z * 0.5).ceil() + 1.
    } else {
        0.
    };
    let mut pen = Painter::new().translate(pad, pad).begin_path();
    if outline && let Some(rings) = &l.style.contours {
        for ring in rings {
            for (i, &[x, y]) in ring.iter().enumerate() {
                let (x, y) = (x as f32 * w, y as f32 * h);
                pen = if i == 0 {
                    pen.move_to(x, y)
                } else {
                    pen.line_to(x, y)
                };
            }
            if l.contour_closed(ring) {
                pen = pen.close_path();
            }
        }
    } else if l.kind == 7 && l.points.is_empty() {
        pen = pen
            .ellipse(
                point(px(w / 2.), px(h / 2.)),
                size(px(w / 2.), px(h / 2.)),
                deg(0.),
                deg(0.),
                deg(360.),
                false,
            )
            .close_path()
    } else {
        for path in micron_vector::path::subpaths(l, 0..l.points.len()) {
            let (x, y) = path.first();
            pen = pen.move_to(x * w, y * h);
            for (_, (x, y), curve) in path.segments() {
                pen = if let Some(&[a, b, c, d]) = curve {
                    pen.bezier_curve_to(
                        point(px(a * w), px(b * h)),
                        point(px(c * w), px(d * h)),
                        point(px(x * w), px(y * h)),
                    )
                } else {
                    pen.line_to(x * w, y * h)
                };
            }
            if l.closed_outline() {
                pen = pen.close_path();
            }
        }
    }
    if outline {
        return canvas(pen.stroke_color(rgb(tone(INK))).line_width(1.).stroke())
            .absolute()
            .left(px(-pad))
            .top(px(-pad))
            .w(px(w + 2. * pad))
            .h(px(h + 2. * pad));
    }
    if l.filled {
        pen = if l.style.gradient == 0 {
            pen.fill_color(paint::ink(l.fill, l.style.alpha))
        } else {
            use ui::canvas::CanvasGradient;
            let mid = point(px(w / 2.), px(h / 2.));
            let (cos, sin, span) = l.style.gradient_axis(w, h);
            let reach = span * 0.5;
            let mut g = if l.style.gradient == 1 {
                let (dx, dy) = (reach * cos, reach * sin);
                CanvasGradient::linear(
                    point(px(w / 2. - dx), px(h / 2. - dy)),
                    point(px(w / 2. + dx), px(h / 2. + dy)),
                )
            } else {
                CanvasGradient::radial(mid, px(0.), mid, px(reach))
            };
            for (pos, color) in l.style.gradient_rgba(l.fill) {
                g = g.add_color_stop(percentage(f32::from(pos) / 100.), rgba(color));
            }
            pen.fill_style(g)
        }
        .fill()
    }
    if l.stroke {
        pen = pen
            .line_join(
                [
                    ui::canvas::LineJoin::Round,
                    ui::canvas::LineJoin::Miter,
                    ui::canvas::LineJoin::Bevel,
                ][l.style.stroke_join],
            )
            .line_cap(
                [
                    ui::canvas::LineCap::Butt,
                    ui::canvas::LineCap::Round,
                    ui::canvas::LineCap::Square,
                ][l.style.cap],
            )
            .stroke_color(paint::ink(l.style.stroke_color, l.style.stroke_alpha))
            .line_width(l.style.stroke_width() * z)
            .stroke()
    }
    for marker in l.endpoint_shapes() {
        pen = pen.begin_path();
        for (j, (x, y)) in marker.into_iter().enumerate() {
            pen = if j == 0 {
                pen.move_to(x * z, y * z)
            } else {
                pen.line_to(x * z, y * z)
            };
        }
        pen = pen
            .close_path()
            .fill_color(paint::ink(l.style.stroke_color, l.style.stroke_alpha))
            .fill();
    }
    canvas(pen)
        .absolute()
        .left(px(-pad))
        .top(px(-pad))
        .w(px(w + 2. * pad))
        .h(px(h + 2. * pad))
}
// Convert one plain text run to independently editable graphemes; never consume the path.
pub(crate) fn text_on_path(ed: Editor) {
    place_path_text(ed, 0., false)
}
pub(crate) fn place_path_text(ed: Editor, offset: f64, reverse: bool) {
    use unicode_segmentation::UnicodeSegmentation;
    let ids = ed.ids();
    let [i, j] = ids.as_slice() else {
        ed.notify("Select text and a path");
        return;
    };
    let (i, j) = if ed.get(*i).kind == 4 {
        (*i, *j)
    } else {
        (*j, *i)
    };
    let text = ed.get(i);
    let path = ed.get(j);
    if text.kind != 4
        || text.locked
        || text.component
        || text.instance
        || text.master_part.is_some()
        || text.source.is_some()
        || text.parent != path.parent
        || text.parent.is_some_and(|p| ed.get(p).flow != 0)
        || !text.style.runs.is_empty()
        || !text.style.keys.is_empty()
        || text.content.lines().count() != 1
        || text.content.graphemes(true).count() > 256
        || text.content.trim().is_empty()
        || !ed.children_of(i).is_empty()
    {
        ed.notify("Select plain text and a sibling path");
        return;
    }
    let Some(mut points) = boolean::baseline(&path) else {
        ed.notify("Select text and a path");
        return;
    };
    if reverse {
        points.reverse()
    }
    let mut segments = points
        .windows(2)
        .filter_map(|pair| {
            let [x, y] = pair[0];
            let dx = pair[1][0] - x;
            let dy = pair[1][1] - y;
            let len = dx.hypot(dy);
            (len > 0.0001).then_some((x, y, dx, dy, len))
        })
        .peekable();
    let mut distance = 0.;
    let mut letters = Vec::new();
    let measure = layout::advances(&text);
    for g in text.content.graphemes(true) {
        let width = measure(g);
        let half = width as f64 / 2.;
        distance += half;
        while segments.peek().is_some_and(|s| distance > s.4) {
            distance -= segments.next().unwrap().4;
        }
        let Some(&(x, y, dx, dy, len)) = segments.peek() else {
            ed.notify("Path too short");
            return;
        };
        if !g.trim().is_empty() {
            let mut letter = text.clone();
            letter.content = g.into();
            letter.name = g.into();
            letter.style.subpixels = Default::default();
            let height = f64::from(text.leading_px());
            let left = x + (dx * distance - dy * offset) / len - half;
            let top = y + (dy * distance + dx * offset) / len - height / 2.;
            letter.style.sizing = [layout::Size::Hug; 2];
            letter.x = left.round() as i32;
            letter.y = top.round() as i32;
            letter.w = width.round() as i32;
            letter.h = height.round().max(1.) as i32;
            for (axis, value) in [left, top, f64::from(width), height]
                .into_iter()
                .enumerate()
            {
                letter.set_fraction(axis, value);
            }
            letter.angle = dy.atan2(dx).to_degrees().round() as i32;
            if !letters.is_empty() {
                letter.archive_id = 0;
                letter.interaction = None;
                letter.target = None;
            }
            letters.push(letter);
        }
        distance += (half + f64::from(text.text_px(document::TextMetric::Tracking))).max(0.);
    }
    let mut doc = ed.snapshot();
    let Some(pos) = doc.order.iter().position(|&id| id == i) else {
        return;
    };
    let start = doc.layers.len();
    let mut iter = letters.into_iter();
    let Some(first) = iter.next() else {
        return;
    };
    doc.layers[i] = first;
    doc.layers.extend(iter);
    doc.order.splice(pos + 1..pos + 1, start..doc.layers.len());
    doc.selection = std::iter::once(i).chain(start..doc.layers.len()).collect();
    if document::validate(&doc).is_err() {
        ed.notify("Invalid text path");
        return;
    }
    ed.checkpoint();
    ed.layers.set(doc.layers);
    ed.order.set(doc.order);
    ed.select(doc.selection);
    ed.relayout(None);
}
pub fn pressure(kind: ui::PointerType, p: f32) -> f32 {
    if kind == ui::PointerType::Pen && p.is_finite() && p > 0. {
        p.clamp(0.05, 1.)
    } else {
        1.
    }
}
pub fn library() -> Vec<Brush> {
    let data = settings::directory().and_then(|d| {
        let path = d.join("brushes.json");
        (std::fs::metadata(&path).ok()?.len() < 8192)
            .then(|| std::fs::read_to_string(path).ok())
            .flatten()
    });

    data.and_then(|s| serde_json::from_str::<Vec<Brush>>(&s).ok())
        .unwrap_or_default()
        .into_iter()
        .filter(|b| {
            b.profile <= 5
                && b.cap <= 2
                && b.color <= 0xffffff
                && (1..=200).contains(&b.width)
                && (0..=100).contains(&b.alpha)
        })
        .take(6)
        .collect()
}
fn save_presets(ed: Editor, items: Vec<Brush>) {
    let Ok(data) = serde_json::to_string(&items) else {
        return;
    };

    let ok = settings::directory().is_some_and(|d| {
        std::fs::create_dir_all(&d)
            .and_then(|_| std::fs::write(d.join("brushes.json"), data))
            .is_ok()
    });

    if ok {
        ed.presets.set(items)
    } else {
        ed.popup.set("Cannot save settings")
    }
}
pub fn presets(ed: Editor, brush: Signal<Brush>, open: Signal<bool>) -> View {
    view().child(dynamic(move || {
        let items = ed.presets.get();
        let mut v = view();
        if items.len() < 6 {
            v = v.child(
                button()
                    .test_id("Save brush")
                    .h(px(28.))
                    .on_press(move || {
                        let mut items = ed.presets.get();
                        let b = brush.get();
                        if items.len() < 6 && !items.contains(&b) {
                            items.push(b);
                            save_presets(ed, items)
                        }
                    })
                    .child(label("Save brush")),
            );
        }
        for (i, b) in items.into_iter().enumerate() {
            v = v.child(
                row()
                    .h(px(28.))
                    .child(
                        button()
                            .flex_1()
                            .test_id(&format!("Custom brush {i}"))
                            .on_press(move || {
                                brush.set(b);
                                open.set(false)
                            })
                            .child(
                                text(format!(
                                    "{} · {}px · {}%",
                                    ["Ink", "Taper", "Dry", "Scatter", "Taper start", "Taper end"]
                                        [b.profile],
                                    b.width,
                                    b.alpha
                                ))
                                .text_size(px(11.))
                                .text_color(rgb(tone(INK))),
                            ),
                    )
                    .child(
                        button()
                            .w(px(24.))
                            .test_id(&format!("Remove brush {i}"))
                            .on_press(move || {
                                let mut items = ed.presets.get();
                                if items.get(i) == Some(&b) {
                                    items.remove(i);
                                    save_presets(ed, items)
                                }
                            })
                            .child(label("×")),
                    ),
            );
        }
        v
    }))
}

#[test]
fn pressure_only_uses_pen_samples() {
    assert_eq!(pressure(ui::PointerType::Mouse, 0.5), 1.);
    assert_eq!(pressure(ui::PointerType::Pen, 0.25), 0.25);
    assert_eq!(pressure(ui::PointerType::Pen, f32::NAN), 1.);
}
