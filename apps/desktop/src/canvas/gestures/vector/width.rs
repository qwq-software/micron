use super::*;
use micron_vector::width::{WidthPoints, apply, base, points, set_width, shift};
pub(super) fn delete(ed: Editor, i: usize) {
    let keys = ed.width_selection.get();
    let mut map = points(&ed.get(i));
    let n = map.len();
    map.retain(|k, _| !keys.contains(k));
    if n != map.len() {
        ed.edit(i, |l| apply(l, map));
    }
    ed.width_selection.set(vec![]);
}

#[derive(Clone, Copy)]
struct Handle {
    pos: Point,
    normal: Point,
}
impl Handle {
    fn end(self, offset: f32) -> Point {
        (
            self.pos.0 + self.normal.0 * offset,
            self.pos.1 + self.normal.1 * offset,
        )
    }
}
fn dist(a: Point, b: Point) -> f32 {
    (a.0 - b.0).hypot(a.1 - b.1)
}
struct Rail {
    samples: Vec<(Point, f32)>,
    length: f32,
}
impl Rail {
    fn new(l: &Layer, z: f32) -> Option<Self> {
        let mut pts = micron_vector::centerline(l);
        if pts.len() < 2 {
            return None;
        }
        if l.points.is_empty() || l.filled {
            pts.push(pts[0]);
        }
        let mut samples = Vec::new();
        let mut length = 0.;
        for [x, y] in pts {
            let p = screen(l, ((x / l.exact(2)) as f32, (y / l.exact(3)) as f32), z);
            if let Some(&(last, _)) = samples.last() {
                let len = dist(last, p);
                if len < 1e-5 {
                    continue;
                }
                length += len;
            }
            samples.push((p, length));
        }
        (length > 0.).then_some(Self { samples, length })
    }
    fn at(&self, k: u16) -> Handle {
        let d = k as f32 / 10000. * self.length;
        let j = self
            .samples
            .partition_point(|p| p.1 < d)
            .clamp(1, self.samples.len() - 1);
        let ((a, b), start) = self.samples[j - 1];
        let ((c, e), end) = self.samples[j];
        let u = (d - start) / (end - start);
        Handle {
            pos: (a + (c - a) * u, b + (e - b) * u),
            normal: ((e - b) / (end - start), (a - c) / (end - start)),
        }
    }
    fn project(&self, p: Point) -> (u16, f32) {
        let (mut key, mut best) = (0, f32::INFINITY);
        for pair in self.samples.windows(2) {
            let ((a, b), s) = pair[0];
            let ((c, d), e) = pair[1];
            let (x, y) = (c - a, d - b);
            let t = (((p.0 - a) * x + (p.1 - b) * y) / (x * x + y * y)).clamp(0., 1.);
            let delta = dist(p, (a + x * t, b + y * t));
            if delta < best {
                best = delta;
                key = ((s + (e - s) * t) / self.length * 10000.).round() as u16;
            }
        }
        (key, best)
    }
    // Pointer-down and hover must use the same distance test and snapped key.
    fn candidate(
        &self,
        l: &Layer,
        z: f32,
        p: Point,
        map: &WidthPoints,
        snap: bool,
    ) -> Option<(u16, u16)> {
        let (k, d) = self.project(p);
        let width = |key: u16| l.style.width_at(f64::from(key) / 10000.) as f32;
        if d > 9. + width(k) * base(l) * z / 2. {
            return None;
        }
        let k = if snap {
            self.snap(l, z, k, map, &[])
        } else {
            k
        };
        if map.len() >= document::Style::MAX_WIDTH_POINTS && !map.contains_key(&k) {
            return None;
        }
        Some((k, (width(k) * 100.).round() as u16))
    }
    fn snap(&self, l: &Layer, z: f32, k: u16, map: &WidthPoints, exclude: &[u16]) -> u16 {
        let mut candidates = vec![0, 10000];
        if l.points.is_empty() && l.kind == 7 {
            candidates.extend([2500, 5000, 7500])
        } else {
            // Original nodes occur in order in the flattened path. Keep this scan linear.
            let mut cursor = 0;
            for node in path_copy(l.clone())
                .into_iter()
                .flat_map(|v| v.points.clone())
            {
                let pt = screen(l, node, z);
                if let Some(j) = self.samples[cursor..]
                    .iter()
                    .position(|&(p, _)| dist(p, pt) < 0.01)
                {
                    cursor += j;
                    candidates.push((10000. * self.samples[cursor].1 / self.length).round() as u16);
                }
            }
        }
        candidates.sort_unstable();
        candidates.dedup();
        let others: Vec<_> = map
            .keys()
            .copied()
            .filter(|t| !exclude.contains(t))
            .collect();
        let mids = |v: &[u16]| v.windows(2).map(|p| (p[0] + p[1]) / 2).collect::<Vec<_>>();
        candidates.extend(mids(&candidates));
        candidates.extend(mids(&others));
        candidates
            .into_iter()
            .min_by_key(|t| t.abs_diff(k))
            .filter(|t| t.abs_diff(k) as f32 * self.length <= 50000.)
            .unwrap_or(k)
    }
}

#[derive(Clone, PartialEq)]
struct Drag {
    start: Point,
    key: u16,
    side: f32,
    map: WidthPoints,
    keys: Vec<u16>,
}
impl Drag {
    fn preview(
        &self,
        l: &Layer,
        r: &Rail,
        z: f32,
        p: Point,
        snap: bool,
        pixel: bool,
    ) -> (WidthPoints, Vec<u16>) {
        if dist(self.start, p) < 1. {
            return (self.map.clone(), self.keys.clone());
        }
        if self.side == 0. {
            let mut t = r.project(p).0;
            if snap {
                t = r.snap(l, z, t, &self.map, &self.keys)
            }
            return shift(&self.map, &self.keys, t as i32 - self.key as i32);
        }
        let (x, y) = r.at(self.key).normal;
        let mut delta = ((p.0 - self.start.0) * x + (p.1 - self.start.1) * y) * self.side * 2. / z;
        if pixel {
            let old = self.map[&self.key] as f32 * base(l) / 100.;
            delta = (old + delta).round() - old;
        }
        let mut map = self.map.clone();
        for k in &self.keys {
            map.insert(
                *k,
                (map[k] as f32 + delta * 100. / base(l))
                    .round()
                    .clamp(0., 400.) as u16,
            );
        }
        (map, self.keys.clone())
    }
}
fn span(l: &Layer, z: f32, w: u16) -> f32 {
    (w as f32 * base(l) * z / 200.).max(10.)
}
fn dot(p: Point, selected: bool) -> View {
    view()
        .absolute()
        .left(px(p.0 - 3.5))
        .top(px(p.1 - 3.5))
        .w(px(7.))
        .h(px(7.))
        .rounded(px(4.))
        .border_1()
        .border_color(rgb(0xff00b8))
        .bg(rgb(if selected { 0xff00b8 } else { PAPER }))
        .pointer_events(PointerEvents::None)
}
pub(super) fn surface(ed: Editor, i: usize) -> View {
    let drag = signal(None::<Drag>);
    let previous = signal(Vec::<u16>::new());
    let at = signal(None::<Point>);
    let ctrl = signal(false);
    let preview = move |d: &Drag, l: &Layer, r: &Rail, z: f32| {
        d.preview(
            l,
            r,
            z,
            at.get().unwrap_or(d.start),
            !ctrl.get() && ed.options.snap.get(),
            !ctrl.get() && ed.options.pixel_snap.get(),
        )
    };
    // Leave room for both handles when the centerline lies on the layer boundary.
    let pad = move || {
        (ed.layers.with(|ls| ls.get(i).map_or(1., base)) * ed.zoom_factor() * 2. + 6.)
            .clamp(16., 96.)
    };
    view()
        .absolute()
        .left(move || px(-pad()))
        .top(move || px(-pad()))
        .right(move || px(-pad()))
        .bottom(move || px(-pad()))
        .test_id(&format!("vector-surface-{i}"))
        .on_mouse_move(move |e: &MouseEvent| {
            at.set(Some((e.position.x.0 - pad(), e.position.y.0 - pad())));
            ctrl.set(e.modifiers.ctrl)
        })
        .on_mouse_leave(move |_: &MouseEvent| {
            if drag.get().is_none() {
                at.set(None)
            }
        })
        .on_touch(move |e: &TouchEvent| {
            if e.phase == TouchPhase::Start {
                activate(ed, i);
                previous.set(ed.width_selection.get());
                ed.ui.cancelled.set(false);
            }
            if e.phase == TouchPhase::Cancel || !writable(ed, i) || ed.ui.cancelled.get() {
                if drag.get().is_some() {
                    ed.finish_resize(true);
                    ed.width_selection.set(previous.get());
                }
                drag.set(None);
                at.set(None);
                return;
            }
            let l = ed.get(i);
            let z = ed.zoom_factor();
            if !micron_vector::width::editable(&l) {
                return;
            }
            let Some(r) = Rail::new(&l, z) else { return };
            ctrl.set(e.modifiers.ctrl);
            if let Some(pt) = e.points.first() {
                at.set(Some((pt.location.x.0 - pad(), pt.location.y.0 - pad())))
            }
            if e.phase == TouchPhase::Start {
                drag.set(None);
                let Some(p) = at.get() else { return };
                let mut map = points(&l);
                let mut keys = ed.width_selection.get();
                keys.retain(|k| map.contains_key(k));
                let mut hit = None;
                let mut best = 6.;
                for (&k, &w) in &map {
                    let h = r.at(k);
                    for side in [0., 1., -1.] {
                        if side != 0. && !keys.contains(&k) {
                            continue;
                        }
                        let d = dist(h.end(side * span(&l, z, w)), p);
                        if d < best {
                            best = d;
                            hit = Some((k, side));
                        }
                    }
                }
                let (key, side) = if let Some(hit) = hit {
                    hit
                } else {
                    let Some((k, w)) =
                        r.candidate(&l, z, p, &map, !ctrl.get() && ed.options.snap.get())
                    else {
                        ed.width_selection.set(vec![]);
                        return;
                    };
                    if e.modifiers.alt && !map.contains_key(&k) {
                        return;
                    }
                    map.entry(k).or_insert(w);
                    (k, 0.)
                };
                if e.modifiers.alt {
                    ed.width_selection.set(vec![key]);
                    delete(ed, i);
                    return;
                }
                if keys.contains(&key) && e.modifiers.shift {
                    keys.retain(|k| *k != key);
                    ed.width_selection.set(keys);
                    return;
                }
                if !keys.contains(&key) {
                    if !e.modifiers.shift {
                        keys.clear()
                    }
                    keys.push(key);
                }
                ed.width_selection.set(keys.clone());
                drag.set(Some(Drag {
                    start: p,
                    key,
                    side,
                    map,
                    keys,
                }));
            }
            if matches!(e.phase, TouchPhase::Move | TouchPhase::End)
                && let Some(d) = drag.get()
            {
                let (map, keys) = preview(&d, &l, &r, z);
                // Keep a single undo snapshot for the entire gesture. Recompute from the
                // initial selection on every frame so reversing direction loses no precision.
                if map != points(&l) {
                    if ed.ui.resizing.with(Option::is_none) {
                        ed.ui.resizing.set(Some(ed.snapshot()));
                    }
                    ed.modify_layers(vec![i], |l| apply(l, map.clone()));
                }
                ed.width_selection.set(keys);
                if e.phase == TouchPhase::End {
                    drag.set(None);
                    ed.finish_resize(false);
                }
            }
        })
        .child(dynamic(move || {
            let mut body = view()
                .absolute()
                .w_full()
                .h_full()
                .pointer_events(PointerEvents::None);
            let l = ed.get(i);
            let z = ed.zoom_factor();
            let Some(r) = Rail::new(&l, z) else {
                return body;
            };
            let (mut map, keys) = if let Some(d) = drag.get() {
                preview(&d, &l, &r, z)
            } else {
                (
                    points(&l),
                    if ed.vector.get() == Some(i) {
                        ed.width_selection.get()
                    } else {
                        vec![]
                    },
                )
            };
            let hover = if let Some(p) = at.get()
                && drag.get().is_none()
                && !map.keys().any(|&t| dist(r.at(t).pos, p) < 6.)
                && let Some((k, w)) =
                    r.candidate(&l, z, p, &map, !ctrl.get() && ed.options.snap.get())
            {
                map.entry(k).or_insert(w);
                Some(k)
            } else {
                None
            };
            let mut lines = Painter::new()
                .stroke_color(rgb(0xff00b8))
                .line_width(1.)
                .begin_path();
            for (k, w) in map {
                let h = r.at(k);
                let active = keys.contains(&k);
                if active || hover == Some(k) {
                    let s = span(&l, z, w);
                    let a = h.end(-s);
                    let b = h.end(s);
                    lines = lines.move_to(a.0, a.1).line_to(b.0, b.1);
                    body = body.child(dot(a, false)).child(dot(b, false));
                }
                body = body.child(dot(h.pos, active));
            }
            view()
                .absolute()
                .left(px(pad()))
                .top(px(pad()))
                .right(px(pad()))
                .bottom(px(pad()))
                .pointer_events(PointerEvents::None)
                .child(canvas(lines.stroke()).absolute().w_full().h_full())
                .child(body)
        }))
}
pub(super) fn field(ed: Editor) -> View {
    let draft = signal(None::<String>);
    row()
        .gap(px(4.))
        .child(
            input()
                .test_id("Width value")
                .select_text_on_focus(true)
                .w(px(56.))
                .h(px(24.))
                .px(px(6.))
                .rounded(px(5.))
                .bg(rgb(tone(GRAY)))
                .text_size(px(11.))
                .text_color(rgb(tone(INK)))
                .value(move || {
                    draft.get().unwrap_or_else(|| {
                        let Some(i) = ed.vector.get() else {
                            return String::new();
                        };
                        let l = ed.get(i);
                        let map = points(&l);
                        let keys = ed.width_selection.get();
                        let mut values = keys.iter().filter_map(|k| map.get(k));
                        let Some(&v) = values.next() else {
                            return String::new();
                        };
                        if values.any(|w| *w != v) {
                            return "—".to_owned();
                        }
                        (v as f32 * base(&l) / 100.).to_string()
                    })
                })
                .on_change(move |s: &str| draft.set(Some(s.to_owned())))
                .on_blur(move || draft.set(None))
                .on_submit(move |s: &str| {
                    draft.set(None);
                    if let Some(i) = ed.vector.get()
                        && writable(ed, i)
                        && let Ok(px) = s.trim().parse::<f32>()
                    {
                        let l = ed.get(i);
                        let mut map = points(&l);
                        let keys = ed.width_selection.get();
                        if !keys.is_empty()
                            && keys.iter().all(|k| map.contains_key(k))
                            && set_width(&mut map, &keys, px, base(&l)).is_ok()
                            && map != points(&l)
                        {
                            ed.edit(i, |l| apply(l, map));
                        }
                    }
                }),
        )
        .child(label("px"))
        .child(
            input()
                .test_id("Width position")
                .select_text_on_focus(true)
                .w(px(48.))
                .h(px(24.))
                .rounded(px(5.))
                .bg(rgb(tone(GRAY)))
                .text_size(px(11.))
                .text_color(rgb(tone(INK)))
                .value(move || {
                    ed.width_selection.with(|ids| {
                        ids.first()
                            .map(|&k| (k as f32 / 100.).to_string())
                            .unwrap_or_default()
                    })
                })
                .on_submit(move |raw: &str| {
                    let keys = ed.width_selection.get();
                    if let Some(i) = ed.vector.get()
                        && writable(ed, i)
                        && let Some(&first) = keys.first()
                        && let Ok(t) = raw.trim().parse::<f32>()
                        && (0. ..=100.).contains(&t)
                    {
                        let map = points(&ed.get(i));
                        let (next, new_keys) = micron_vector::width::shift(
                            &map,
                            &keys,
                            (t * 100.).round() as i32 - first as i32,
                        );
                        if next != map {
                            ed.edit(i, |l| apply(l, next));
                            ed.width_selection.set(new_keys)
                        }
                    }
                }),
        )
        .child(label("%"))
}
#[test]
fn width_linked_handles() {
    let mut l = Layer::new("Stroke", 0);
    l.w = 100;
    l.h = 100;
    l.stroke = true;
    l.style.weight = 10;
    l.filled = false;
    l.points = vec![(0., 0.5), (1., 0.5)];
    l.style.width_profile = 6;
    l.style.width_reversed = true;
    l.style.width_points = WidthPoints::from([(9000, 60), (6000, 120), (4000, 80)]);
    let r = Rail::new(&l, 2.).unwrap();
    let d = Drag {
        start: (20., 90.),
        key: 1000,
        keys: vec![1000, 4000],
        map: points(&l),
        side: 1.,
    };
    let (m, _) = d.preview(&l, &r, 2., (20., 85.), false, false);
    assert_eq!(m, WidthPoints::from([(1000, 110), (4000, 170), (6000, 80)]));
    let (m, keys) = shift(&d.map, &d.keys, 3000);
    assert_eq!(keys, [2999, 5999]);
    assert_eq!(m[&6000], 80);
    assert_eq!(r.snap(&l, 2., 4900, &d.map, &[]), 5000);
    for (angle, x, y) in [(0, 0., -1.), (90, 1., 0.)] {
        l.angle = angle;
        let r = Rail::new(&l, 2.).unwrap();
        let (k, _) = r.project((100., 100.));
        assert_eq!(k, 5000);
        assert!(dist(r.at(k).normal, (x, y)) < 0.001);
    }
}
