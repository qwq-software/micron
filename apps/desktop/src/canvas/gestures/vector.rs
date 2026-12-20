mod builder;
pub(crate) mod preview;
mod width;

use super::*;
use micron_vector::{
    Operation, Point, closed, compound, cut, erased, inside, moved, path_copy, sample, screen,
    split_segment,
};

const LASSO: usize = 1;
const PAINT: usize = 2;
const BEND: usize = 3;
const CUT: usize = 4;
const ERASE: usize = 5;
const MORE: usize = 6;
const FINISH: usize = 7;
pub(crate) const PEN: usize = 8;
pub(crate) const BUILDER: usize = 9;
pub(crate) const WIDTH: usize = 10;

impl Editor {
    pub(crate) fn end_vector(self) {
        self.path_preview.set(None);
        if self.vector.get().is_some() {
            self.width_selection.set(vec![]);
            self.vector.set(None);
            self.vertices.set(vec![]);
            self.mirror.update(|m| m.clear());
            self.vector_tool.set(0);
        }
    }
    pub(crate) fn edit_leaf(self, i: usize) -> bool {
        if self.preview.get()
            || self.motion.mode.get() == 3
            || self.ancestors_match(i, |_, p| p.locked)
            || !self.children_of(i).is_empty()
        {
            return false;
        }
        let l = self.get(i);
        if l.locked || l.instance {
            return false;
        }
        if let Some(sheet) = &l.style.sheet {
            self.select(vec![i]);
            if sheet.code() {
                self.popup.set("Sheet editor");
            } else {
                self.editing.set(Some(i));
            }
            return true;
        }
        if l.style.bitmap.is_some() {
            self.select(vec![i]);
            self.ui.crop.set(Some((i, l)));
            self.layers.update(|ls| ls[i].style.image_mode = 2)
        } else if l.kind == 4 {
            self.select(vec![i]);
            self.checkpoint();
            self.editing.set(Some(i))
        } else if compound::nodes(&l).is_some_and(|p| (2..=1025).contains(&p.len())) {
            self.choose(0);
            self.select(vec![i]);
            self.motion.stop();
            self.vector.set(Some(i));
        } else {
            return false;
        }
        true
    }
}

pub(crate) fn writable(ed: Editor, i: usize) -> bool {
    ed.vector.get() == Some(i)
        && !ed.preview.get()
        && ed.motion.mode.get() != 3
        && !ed.ancestors_match(i, |_, p| p.locked)
        && ed.layers.with(|ls| ls.get(i).is_some_and(|l| !l.locked))
}
pub(crate) fn nudge(ed: Editor, i: usize, dx: f32, dy: f32) {
    if writable(ed, i)
        && ed.vector_tool.get() != WIDTH
        && let Some(next) = moved(&ed.get(i), &ed.vertices.get(), dx, dy)
    {
        ed.edit(i, |l| *l = next)
    }
}
pub(crate) fn erase(ed: Editor, i: usize) {
    if !writable(ed, i) {
        return;
    }
    if ed.vector_tool.get() == WIDTH {
        width::delete(ed, i);
        return;
    }
    if let Some(l) = erased(&ed.get(i), &ed.vertices.get()) {
        ed.vertices.set(vec![]);
        ed.edit(i, |layer| *layer = l);
    }
}
fn action(ed: Editor, i: usize, n: usize) {
    match ed.vector_tool.get() {
        ERASE => erase(ed, i),
        CUT => {
            if let Some(l) = cut(&ed.get(i), n) {
                ed.vertices.set(vec![]);
                ed.edit(i, |layer| *layer = l);
            }
        }
        BEND => bend(ed, i, n),
        _ => {}
    }
}
// Keep pointer samples local to the active path. Publish one document mutation
// on release so layout, instance propagation and undo see the same geometry.
pub(super) fn preview_node(ed: Editor, i: usize, next: Layer) {
    if ed
        .shape_preview
        .with_untracked(|p| p.as_ref().is_none_or(|(id, l)| *id != i || *l != next))
    {
        ed.shape_preview.set(Some((i, next)));
    }
}

pub(super) fn finish_node(ed: Editor, i: usize, cancel: bool) {
    if !ed.ui.resizing.with_untracked(Option::is_some) {
        return;
    }
    batch(|| {
        let mut draft = None;
        ed.shape_preview.update(|p| draft = p.take());
        if !cancel
            && !ed.ui.cancelled.get()
            && let Some((id, next)) = draft
            && id == i
            && ed.layers.with_untracked(|ls| {
                ls.get(i).is_some_and(|old| {
                    old.archive_id == next.archive_id && old != &next && !old.locked
                })
            })
        {
            ed.modify_layers(vec![i], |l| *l = next.clone());
        }
        ed.finish_resize(cancel);
    });
}

pub(super) fn bend_drag(ed: Editor, i: usize, node: Option<usize>) -> impl Fn(&TouchEvent) {
    let start = std::cell::RefCell::new(None::<(Point, Layer, usize, Option<f32>)>);
    move |e| {
        if e.phase == TouchPhase::Cancel || !editing(ed, i) || ed.vector_tool.get() != BEND {
            if start.take().is_some() {
                finish_node(ed, i, true)
            }
            return;
        }
        let Some(p) = e.points.first() else { return };
        let (x, y) = (p.page.x.0, p.page.y.0);
        let z = ed.zoom_factor();
        if e.phase == TouchPhase::Start {
            activate(ed, i);
            if !writable(ed, i) {
                return;
            }
            let old = ed.get(i);
            let (n, t) = if let Some(n) = node {
                (n, None)
            } else {
                let Some(l) = path_copy(old.clone()) else {
                    return;
                };
                let Some((n, t)) = hit_path(&l, z, p.location.x.0, p.location.y.0).0 else {
                    return;
                };
                (n, Some(t))
            };
            ed.ui.cancelled.set(false);
            start.replace(Some(((x, y), old, n, t)));
            return;
        }
        let mut state = start.borrow_mut();
        let Some(((sx, sy), old, n, t)) = state.as_ref() else {
            return;
        };
        let end = e.phase == TouchPhase::End;
        let (dx, dy) = (x - sx, y - sy);
        if !ed.ui.cancelled.get()
            && writable(ed, i)
            && (dx.hypot(dy) >= 2. || ed.ui.resizing.with(Option::is_some))
        {
            if ed.ui.resizing.with(Option::is_none) {
                ed.ui.resizing.set(Some(ed.snapshot()));
                ed.vertices.set(vec![*n]);
            }
            let next = if dx == 0. && dy == 0. {
                Some(old.clone())
            } else {
                micron_vector::pull_curve(old, *n, *t, (dx / z, dy / z))
            };
            if let Some(l) = next {
                preview_node(ed, i, l)
            }
        }
        if end {
            state.take();
            finish_node(ed, i, false);
        }
    }
}
pub(super) fn bending(ed: Editor, i: usize) -> bool {
    editing(ed, i) && ed.vector_tool.get() == BEND
}
fn drag(ed: Editor, i: usize, n: usize) -> impl Fn(&TouchEvent) {
    let pull = bend_drag(ed, i, Some(n));
    let start = std::cell::RefCell::new(None::<(Point, Layer, Vec<bool>)>);
    move |e| {
        if bending(ed, i) {
            pull(e);
            return;
        }
        if e.phase == TouchPhase::Start {
            activate(ed, i)
        }
        if e.phase == TouchPhase::Cancel || !writable(ed, i) {
            if start.take().is_some() {
                finish_node(ed, i, true)
            }
            return;
        }
        if e.phase == TouchPhase::End {
            if start.take().is_some() {
                finish_node(ed, i, false)
            }
            return;
        }
        let Some(p) = e.points.first() else { return };
        let (x, y) = (p.page.x.0, p.page.y.0);
        if e.phase == TouchPhase::Start {
            if e.modifiers.shift || ed.vector_tool.get() != 0 {
                return;
            }
            if !ed.vertices.with(|v| v.contains(&n)) {
                ed.vertices.set(vec![n]);
            }
            ed.ui.cancelled.set(false);
            // Freeze membership once per gesture, including closed-path aliases.
            let layer = ed.get(i);
            let Some(nodes) = compound::nodes(&layer) else {
                return;
            };
            let mut selected = vec![false; nodes.len()];
            ed.vertices.with_untracked(|ids| {
                for &id in ids {
                    if let Some(hit) = selected.get_mut(id) {
                        *hit = true;
                    }
                }
            });
            start.replace(Some(((x, y), layer, selected)));
            return;
        }
        let borrowed = start.borrow();
        let Some(((sx, sy), l, selected)) = borrowed.as_ref() else {
            return;
        };
        if ed.ui.cancelled.get() {
            return;
        }
        let z = ed.zoom_factor();
        let (mut dx, mut dy) = (x - sx, y - sy);
        if e.modifiers.shift {
            if dx.abs() > dy.abs() {
                dy = 0.
            } else {
                dx = 0.
            }
        }
        if ed.ui.resizing.with(Option::is_none) {
            if dx.hypot(dy) < 2. {
                return;
            }
            ed.ui.resizing.set(Some(ed.snapshot()));
        }
        let delta = (dx / z, dy / z);
        let next = micron_vector::translate_nodes(l, |id| {
            selected.get(id).copied().unwrap_or(false).then_some(delta)
        })
        .unwrap_or_else(|| l.clone());
        preview_node(ed, i, next);
    }
}
pub(crate) const PATH_GRAY: u32 = 0xb3b3b3;

// Marker and hit target are in screen units, independent of document zoom.
pub(crate) fn anchor(selected: impl Fn() -> bool + Copy + 'static) -> View {
    let size = move || px(if selected() { 10. } else { 8. });
    view()
        .w(size)
        .h(size)
        .rounded(px(5.))
        .border_1()
        .border_color(move || rgb(if selected() { PAPER } else { BLUE }))
        .bg(move || rgb(if selected() { BLUE } else { PAPER }))
        .pointer_events(PointerEvents::None)
}

pub(crate) fn show_controls(ed: Editor, i: usize, n: usize, end: usize) -> bool {
    if ed.vector.get().is_none() {
        return true;
    }
    ed.vector.get() == Some(i)
        && (ed.vector_tool.get() == BEND
            || ed
                .vertices
                .with(|ids| ids.contains(&n) || ids.contains(&end)))
}
pub(crate) fn handles(ed: Editor, i: usize, hover: Signal<Hover>) -> View {
    let pts = computed(move || {
        let l = &ed.display_layer(i);
        let Some(mut p) = compound::nodes(l) else {
            return vec![];
        };
        if !compound::multiple(l) && closed(&p) {
            p.pop();
        }
        let z = ed.zoom_factor();
        p.into_iter().map(|a| screen(l, a, z)).collect::<Vec<_>>()
    });
    let count = computed(move || pts.with(|p| p.len()));
    let trace = signal(Vec::<Point>::new());
    view()
        .absolute()
        .w_full()
        .h_full()
        .pointer_events(PointerEvents::BoxNone)
        .child(outline(ed, i, hover))
        .child(dynamic(move || {
            let mut body = view()
                .absolute()
                .w_full()
                .h_full()
                .pointer_events(PointerEvents::BoxNone);
            for n in 0..count.get() {
                let pos = move || pts.with(|p| p.get(n).copied().unwrap_or_default());
                body = body.child(
                    center()
                        .absolute()
                        .w(px(14.))
                        .h(px(14.))
                        .left(move || px(pos().0 - 7.))
                        .top(move || px(pos().1 - 7.))
                        .test_id(&format!("vertex-{n}"))
                        .cursor(move || {
                            if ed.vector_tool.get() == 0 {
                                Cursor::Move
                            } else {
                                Cursor::Crosshair
                            }
                        })
                        .child(
                            anchor(move || {
                                ed.vector.get() == Some(i) && ed.vertices.with(|v| v.contains(&n))
                            })
                            .test_id(&format!("anchor-{i}-{n}")),
                        )
                        .on_touch(drag(ed, i, n))
                        .on_press(move |e: &PressEvent| {
                            activate(ed, i);
                            if !writable(ed, i) {
                                return;
                            }
                            if e.modifiers.shift {
                                ed.vertices.update(|v| {
                                    if v.contains(&n) {
                                        v.retain(|&j| j != n)
                                    } else {
                                        v.push(n)
                                    }
                                });
                                return;
                            }
                            ed.vertices.set(vec![n]);
                            action(ed, i, n)
                        }),
                );
            }
            body
        }))
        .child(super::handles::curve_handles(ed, i))
        .child(when(
            move || ed.vector_tool.get() == LASSO,
            move || {
                view()
                    .absolute()
                    .w_full()
                    .h_full()
                    .on_touch(move |e: &TouchEvent| match e.phase {
                        TouchPhase::Cancel => trace.set(vec![]),
                        TouchPhase::End => {
                            activate(ed, i);
                            let mut poly = trace.get();
                            trace.set(vec![]);
                            if poly.len() > 2 {
                                poly.push(poly[0]);
                                ed.vertices.set(pts.with(|p| {
                                    p.iter()
                                        .enumerate()
                                        .filter_map(|(k, &v)| inside(&poly, v).then_some(k))
                                        .collect()
                                }));
                                ed.vector_tool.set(0);
                            }
                        }
                        _ => {
                            if let Some(p) = e.points.first() {
                                trace.update(|v| {
                                    if e.phase == TouchPhase::Start {
                                        v.clear()
                                    }
                                    v.push((p.location.x.0, p.location.y.0))
                                })
                            }
                        }
                    })
                    .child(dynamic(move || {
                        let path = trace.get();
                        let mut pen = Painter::new()
                            .stroke_color(rgb(BLUE))
                            .line_width(1.)
                            .begin_path();
                        if let Some(&(x, y)) = path.first() {
                            pen = pen.move_to(x, y);
                            for &(a, b) in &path[1..] {
                                pen = pen.line_to(a, b)
                            }
                            pen = pen.line_to(x, y);
                        }
                        canvas(pen.stroke())
                            .absolute()
                            .w_full()
                            .h_full()
                            .pointer_events(PointerEvents::None)
                    }))
            },
        ))
        .child(when(
            move || ed.vector_tool.get() == WIDTH,
            move || width::surface(ed, i),
        ))
        .child(when(
            move || ed.vector_tool.get() == BUILDER,
            move || builder::layer(ed, i),
        ))
}
pub(crate) fn tool_icon(tool: usize) -> Option<&'static str> {
    Some(match tool {
        LASSO => glyph!("vector-lasso"),
        PAINT => glyph!("vector-paint"),
        BEND => glyph!("vector-bend"),
        CUT => glyph!("vector-cut"),
        ERASE => glyph!("vector-erase"),
        PEN => glyph!("pen-nib"),
        BUILDER => glyph!("vector-builder"),
        WIDTH => glyph!("vector-width"),
        _ => return None,
    })
}
pub(crate) fn toolbar(ed: Editor) -> View {
    let mut bar = row()
        .h(px(40.))
        .px(px(8.))
        .gap(px(4.))
        .bg(rgb(tone(PAPER)))
        .rounded(px(13.))
        .shadow_md();
    for (k, (title, symbol)) in [
        ("Move", Some(glyph!("vector-move"))),
        ("Lasso", tool_icon(LASSO)),
        ("Paint", tool_icon(PAINT)),
        ("Bend", tool_icon(BEND)),
        ("Cut", tool_icon(CUT)),
        ("Erase", tool_icon(ERASE)),
        ("More", None),
        ("Finish vector editing", None),
    ]
    .into_iter()
    .enumerate()
    {
        if k == FINISH {
            bar = bar.child(when(
                move || ed.vector_tool.get() == WIDTH && !ed.width_selection.with(Vec::is_empty),
                move || width::field(ed),
            ));
        }
        if matches!(k, PAINT | MORE | FINISH) {
            bar = bar.child(view().w(px(1.)).h_full().bg(rgb(0xe6e6e6)));
        }
        let active = move || {
            ed.vector_tool.get() == k
                || k == MORE
                    && (ed.popup.get() == "Vector tools"
                        || matches!(ed.vector_tool.get(), WIDTH | BUILDER))
        };
        let mut b = button()
            .test_id(&format!("vector-{k}"))
            .tooltip(tip(title))
            .h(px(24.))
            .px(px(8.))
            .rounded(px(5.))
            .bg(move || {
                rgb(if active() && k == MORE {
                    0xe5f4ff
                } else if active() {
                    BLUE
                } else {
                    tone(PAPER)
                })
            })
            .on_press(move |e: &PressEvent| {
                if k == FINISH {
                    ed.end_vector();
                    return;
                }
                if k == MORE {
                    paint::open(ed, e, "Vector tools");
                    return;
                }
                tool(ed, k);
            });
        if k == FINISH {
            b = b.child(icon(glyph!("x"), 16., INK))
        } else {
            b = b.child(
                row()
                    .gap(px(4.))
                    .children(symbol.map(|src| {
                        dynamic(move || icon(src, 16., if active() { PAPER } else { INK }))
                    }))
                    .child(label(title).text_color(move || {
                        rgb(if active() && k == MORE {
                            BLUE
                        } else if active() {
                            PAPER
                        } else {
                            tone(INK)
                        })
                    }))
                    .when(k == MORE, |v| v.child(down())),
            );
        }
        bar = bar.child(b);
    }
    bar.test_id("vector-toolbar")
        .mb(px(8.))
        .scale(move || ((ed.canvas_width() - 16.) / 570.).clamp(0.45, 1.))
}

pub(crate) fn tool(ed: Editor, k: usize) {
    let Some(i) = ed.vector.get() else { return };
    if !writable(ed, i) {
        return;
    }
    if matches!(k, CUT | BEND | PAINT | PEN)
        && ed.ids().iter().any(|&j| compound::multiple(&ed.get(j)))
    {
        ed.notify("Select a simple closed path");
        return;
    }
    if k == WIDTH {
        let l = ed.get(i);
        if !micron_vector::width::editable(&l) {
            ed.notify("Select an unbranched stroke");
            return;
        }
    }
    ed.width_selection.set(vec![]);
    ed.vector_tool.set(k);
}
pub(crate) fn insert(ed: Editor, i: usize, x: f32, y: f32) {
    if !writable(ed, i) {
        return;
    }
    let Some(mut l) = path_copy(ed.get(i)) else {
        return;
    };
    if l.points.len() >= 1025 {
        return;
    }
    let z = ed.zoom_factor();
    let best = hit_path(&l, z, x, y).0;
    if ed.vector_tool.get() == BEND {
        if let Some((n, _)) = best {
            bend(ed, i, n)
        }
        return;
    }
    if let Some((n, t)) = best
        && (0.001..0.999).contains(&t)
    {
        split_segment(&mut l, n, t);
        ed.edit(i, |layer| *layer = l);
        ed.vertices.set(vec![n + 1]);
    }
}

// Hover and node insertion use the same screen-space tolerance and curve samples.
fn hit_path(l: &Layer, z: f32, x: f32, y: f32) -> (Option<(usize, f32)>, bool) {
    let mut interior = false;
    let mut best = None;
    let mut distance = 8.;
    for n in 0..l.points.len().saturating_sub(1) {
        let steps = if l.style.curves.as_ref().is_some_and(|c| c.contains_key(&n)) {
            48
        } else {
            1
        };
        let mut start = screen(l, l.points[n], z);
        for j in 1..=steps {
            let end = screen(l, sample(l, n, j as f32 / steps as f32), z);
            if (start.1 > y) != (end.1 > y)
                && x < (end.0 - start.0) * (y - start.1) / (end.1 - start.1) + start.0
            {
                interior = !interior;
            }
            let (dx, dy) = (end.0 - start.0, end.1 - start.1);
            let u = (((x - start.0) * dx + (y - start.1) * dy) / (dx * dx + dy * dy).max(1e-8))
                .clamp(0., 1.);
            let d = (start.0 + dx * u - x).hypot(start.1 + dy * u - y);
            if d < distance {
                distance = d;
                best = Some((n, (j as f32 - 1. + u) / steps as f32));
            }
            start = end;
        }
    }
    (best, interior && l.filled && closed(&l.points))
}

pub(crate) type Hover = (Option<usize>, bool, Option<usize>);
pub(crate) fn hover(ed: Editor, i: usize, e: &MouseEvent) -> Hover {
    let hit = |l: &Layer| {
        if ed.vector_tool.get() == PAINT {
            let seed = faces::seed(l, ed.zoom_factor(), e.position.x.0, e.position.y.0);
            return (None, false, micron_vector::faces::face_at(l, seed));
        }
        let (edge, face) = hit_path(l, ed.zoom_factor(), e.position.x.0, e.position.y.0);
        (edge.map(|(n, _)| n), face && edge.is_none(), None)
    };
    ed.layers.with(|ls| {
        let l = &ls[i];
        if compound::multiple(l) {
            return Hover::default();
        }
        if l.points.is_empty() {
            path_copy(l.clone()).as_ref().map(hit).unwrap_or_default()
        } else {
            hit(l)
        }
    })
}

fn outline(ed: Editor, i: usize, hover: Signal<Hover>) -> AnyElement {
    dynamic(move || {
        let source = ed.display_layer(i);
        if compound::multiple(&source) {
            let mut pen = Painter::new()
                .stroke_color(rgb(PATH_GRAY))
                .line_width(1.)
                .begin_path();
            for ring in source.style.contours.iter().flatten() {
                for (j, &[x, y]) in ring
                    .iter()
                    .chain(ring.first().filter(|_| source.contour_closed(ring)))
                    .enumerate()
                {
                    let (x, y) = screen(&source, (x as f32, y as f32), ed.zoom_factor());
                    pen = if j == 0 {
                        pen.move_to(x, y)
                    } else {
                        pen.line_to(x, y)
                    };
                }
            }
            return view()
                .absolute()
                .w_full()
                .h_full()
                .pointer_events(PointerEvents::None)
                .child(canvas(pen.stroke()).absolute().w_full().h_full());
        }
        let Some(l) = path_copy(source) else {
            return view();
        };
        let z = ed.zoom_factor();
        let bending = ed.vector.get() == Some(i) && ed.vector_tool.get() == BEND;
        let (edge, face, region) = hover.get();
        let segment = if bending {
            edge.or_else(|| ed.vertices.with(|ids| ids.first().copied()))
        } else {
            edge
        };
        let mut pen = Painter::new()
            .stroke_color(rgb(PATH_GRAY))
            .line_width(1.)
            .begin_path();
        let point_px = |x, y| {
            let (u, v) = screen(&l, (x, y), z);
            point(px(u), px(v))
        };
        for (n, &p) in l.points.iter().enumerate() {
            let (x, y) = screen(&l, p, z);
            if n > 0 && (segment == Some(n - 1) || n >= 2 && segment == Some(n - 2)) {
                let (u, v) = screen(&l, l.points[n - 1], z);
                pen = pen
                    .stroke()
                    .stroke_color(rgb(if segment == Some(n - 1) {
                        BLUE
                    } else {
                        PATH_GRAY
                    }))
                    .begin_path()
                    .move_to(u, v);
            }
            pen = if n == 0 {
                pen.move_to(x, y)
            } else if let Some(&[a, b, c, d]) =
                l.style.curves.as_ref().and_then(|v| v.get(&(n - 1)))
            {
                pen.bezier_curve_to(point_px(a, b), point_px(c, d), point(px(x), px(y)))
            } else {
                pen.line_to(x, y)
            };
        }
        // Hatch only a selected closed face. Intersect diagonals
        // with polygon edges so the feedback never paints the empty bounding box.
        let mut pts = Vec::new();
        if ed.vector_tool.get() == PAINT && ed.vector.get() == Some(i) {
            if let Some(ring) = region.and_then(|id| micron_vector::faces::boundary(&l, id)) {
                pts.extend(
                    ring.into_iter()
                        .map(|[x, y]| screen(&l, (x as f32, y as f32), z)),
                );
            }
        } else if l.filled
            && face
            && !matches!(ed.vector_tool.get(), BUILDER | WIDTH)
            && closed(&l.points)
            && l.points.len() <= 128
            && ed.vector.get() == Some(i)
            && ed.vertices.with(Vec::is_empty)
        {
            for n in 0..l.points.len() - 1 {
                let steps = if l.style.curves.as_ref().is_some_and(|m| m.contains_key(&n)) {
                    32
                } else {
                    1
                };
                for j in 0..steps {
                    pts.push(screen(&l, sample(&l, n, j as f32 / steps as f32), z));
                }
            }
        }
        if pts.len() >= 3 {
            pts.push(pts[0]);
            pen = pen.stroke().stroke_color(rgb(BLUE)).begin_path();
            let min = pts.iter().map(|(x, y)| x + y).fold(f32::INFINITY, f32::min);
            let max = pts
                .iter()
                .map(|(x, y)| x + y)
                .fold(f32::NEG_INFINITY, f32::max);
            let step = ((max - min) / 512.).max(10.);
            let mut hits = Vec::new();
            for j in 1..=512 {
                let d = min + j as f32 * step;
                if d >= max {
                    break;
                }
                hits.clear();
                for edge in pts.windows(2) {
                    let ((a, b), (c, e)) = (edge[0], edge[1]);
                    if (a + b > d) != (c + e > d) {
                        hits.push(a + (c - a) * (d - a - b) / ((c + e) - (a + b)))
                    }
                }
                hits.sort_by(f32::total_cmp);
                // The even–odd fill rule pairs entry and exit intersections.
                for pair in hits.as_chunks::<2>().0 {
                    pen = pen
                        .move_to(pair[0], d - pair[0])
                        .line_to(pair[1], d - pair[1]);
                }
            }
        }
        view()
            .absolute()
            .w_full()
            .h_full()
            .pointer_events(PointerEvents::None)
            .child(
                canvas(pen.stroke())
                    .absolute()
                    .w_full()
                    .h_full()
                    .pointer_events(PointerEvents::None),
            )
    })
}
pub(crate) fn extend(ed: Editor, i: usize) -> bool {
    let l = ed.get(i);
    if l.locked
        || l.instance
        || !ed.children_of(i).is_empty()
        || ed.ancestors_match(i, |_, p| p.locked || p.instance)
        || !compound::nodes(&l).is_some_and(|p| (2..=1025).contains(&p.len()))
    {
        return false;
    }
    ed.others.update(|ids| ids.push(i));
    true
}
pub(crate) fn edit_object(ed: Editor) {
    if !enter(ed) {
        ed.notify("Select an editable shape or path");
    }
}

pub(crate) fn enter(ed: Editor) -> bool {
    let ids = ed.ids();
    if ids.len() == 1 {
        return ed.edit_leaf(ids[0]);
    }
    let Some(i) = ed.selected.get() else {
        return false;
    };
    if ed.preview.get() || ed.motion.mode.get() == 3 {
        return false;
    }
    // Do not partially enter a mixed frame, text or locked selection.
    let selected: std::collections::HashSet<_> = ids.iter().copied().collect();
    if !ed.layers.with(|ls| {
        ls.iter()
            .all(|l| !l.parent.is_some_and(|j| selected.contains(&j)))
    }) || ids.iter().any(|&j| {
        let l = ed.get(j);
        l.locked
            || l.instance
            || ed.ancestors_match(j, |_, p| p.locked)
            || !compound::nodes(&l).is_some_and(|p| (2..=1025).contains(&p.len()))
    }) {
        return false;
    }
    ed.choose(0);
    ed.motion.stop();
    ed.width_selection.set(vec![]);
    ed.vector.set(Some(i));
    true
}
pub(crate) fn editing(ed: Editor, i: usize) -> bool {
    ed.vector.get().is_some() && ed.contains(i)
}
fn activate(ed: Editor, i: usize) {
    if editing(ed, i) && ed.vector.get() != Some(i) {
        ed.vertices.set(vec![]);
        ed.width_selection.set(vec![]);
        ed.vector.set(Some(i));
    }
}
pub(crate) fn select_points(ed: Editor, i: usize) {
    if let Some(points) = compound::nodes(&ed.get(i)) {
        ed.vertices.set(
            (0..points.len() - usize::from(!compound::multiple(&ed.get(i)) && closed(&points)))
                .collect(),
        );
    }
}
pub(crate) fn click(ed: Editor, i: usize, e: &PressEvent) {
    activate(ed, i);
    match ed.vector_tool.get() {
        PEN | BEND => insert(ed, i, e.position.x.0, e.position.y.0),
        PAINT => faces::paint(ed, i, e.position.x.0, e.position.y.0),
        LASSO => {}
        _ => ed.vertices.set(vec![]),
    }
}
#[test]
fn ellipse_hover_ignores_empty_corners_and_tracks_zoom() {
    let mut l = Layer::new("Ellipse", 0);
    l.kind = 7;
    l.filled = true;
    l.w = 100;
    l.h = 100;
    let path = path_copy(l).unwrap();
    for z in [1., 2., 4.] {
        assert_eq!(hit_path(&path, z, 2. * z, 2. * z), (None, false));
        assert_eq!(hit_path(&path, z, 50. * z, 50. * z), (None, true));
        assert!(hit_path(&path, z, 50. * z, 5.).0.is_some());
        assert!(hit_path(&path, z, 50. * z, 10.).0.is_none());
    }
}
#[test]
fn node_samples_are_local_until_release() {
    let runtime = ui::element::Runtime::default();
    let _guard = runtime.enter();
    let (owner, ()) = ui::element::create_root(|| {
        let ed = Editor::new(None);
        let mut line = Layer::new("Line", 0);
        line.kind = 3;
        line.w = 180;
        line.h = 120;
        line.points = vec![(0., 0.), (1., 1.)];
        ed.layers.set(vec![line.clone()]);
        ed.order.set(vec![0]);
        ed.select(vec![0]);
        assert!(enter(ed));
        ed.ui.resizing.set(Some(ed.snapshot()));
        for n in 1..=500 {
            let next = moved(&line, &[1], n as f32, 0.).unwrap();
            preview_node(ed, 0, next);
            assert_eq!(ed.get(0), line);
        }
        assert!(ed.past.with(Vec::is_empty));
        let last = ed.display_layer(0);
        assert_ne!(last, line);
        finish_node(ed, 0, false);
        assert_eq!(ed.get(0), last);
        assert_eq!(ed.past.with(Vec::len), 1);
        ed.ui.resizing.set(Some(ed.snapshot()));
        preview_node(ed, 0, line.clone());
        finish_node(ed, 0, true);
        assert_eq!(ed.display_layer(0), last);
        assert_eq!(ed.past.with(Vec::len), 1);
        ed.history(false);
        assert_eq!(ed.get(0), line);
    });
    owner.dispose();
}

#[test]
fn vector_scope_component_and_locked_ancestor() {
    let runtime = ui::element::Runtime::default();
    let _guard = runtime.enter();
    let (owner, ()) = ui::element::create_root(|| {
        let ed = Editor::new(None);
        let mut ls = vec![Layer::new("Icon", 0); 4];
        ls[0].kind = 1;
        ls[0].component = true;
        ls[1].kind = 7;
        ls[1].parent = Some(0);
        ls[2].kind = 2;
        ls[3].kind = 7;
        ls[3].master_part = Some(1);
        ls[3].overrides.insert("fill".into());
        ls[3].fill = 0xabcdef;
        ed.order.set((0..4).collect());
        ed.layers.set(ls);
        ed.select(vec![]);
        assert_eq!(ed.canvas_target(1, false, false), 0);
        assert_eq!(ed.canvas_target(1, true, false), 1);
        ed.select(vec![0]);
        assert_eq!(ed.canvas_target(1, false, true), 1);
        ed.select(vec![1, 2]);
        ed.layers.update(|ls| ls[0].locked = true);
        assert!(!enter(ed));
        ed.layers.update(|ls| ls[0].locked = false);
        ed.motion.mode.set(3);
        assert!(!enter(ed));
        ed.motion.mode.set(1);
        assert!(enter(ed));
        assert!(editing(ed, 1) && editing(ed, 2));
        activate(ed, 1);
        ed.vertices.set(vec![0]);
        nudge(ed, 1, 5., 0.);
        assert_eq!(ed.get(3).kind, 3);
        assert_eq!(ed.get(3).points, ed.get(1).points);
        assert_eq!(ed.get(3).style.curves.as_ref().unwrap().len(), 4);
        assert_eq!(ed.get(3).fill, 0xabcdef);
        ed.select(vec![2]);
        assert!(ed.vector.get().is_none());
    });
    owner.dispose();
}

fn bend(ed: Editor, i: usize, n: usize) {
    if writable(ed, i)
        && path_copy(ed.get(i))
            .is_some_and(|l| l.style.curves.as_ref().is_some_and(|c| c.contains_key(&n)))
    {
        ed.vertices.set(vec![n]);
        return;
    }
    if writable(ed, i)
        && let Ok(layer) = Operation::Bend(n, None).apply(&ed.get(i))
    {
        ed.vertices.set(vec![n]);
        ed.edit(i, |l| *l = layer);
    }
}
