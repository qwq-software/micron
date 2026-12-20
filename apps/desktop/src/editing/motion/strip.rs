//! Timeline viewport and transient selection. Only committed keys enter document history.
use super::*;
use ui::{Cursor, TouchEvent, TouchPhase};
#[derive(Clone, Copy)]
pub(crate) struct Strip {
    pub(super) advanced: Signal<bool>,
    pub(super) details: Signal<bool>,
    pub(super) folded: Signal<bool>,
    size: Signal<f32>,
    zoom: Signal<i32>,
    start: Signal<i32>,
    pan_remainder: Signal<f32>,
    pub(super) grid: Signal<i32>,
    pub(crate) rate: Signal<i32>,
    pub(super) auto: Signal<bool>,
    selected: Signal<Vec<i32>>,
    drag: Signal<Option<(i32, i32)>>,
}
impl Strip {
    pub(super) fn new() -> Self {
        Self {
            advanced: signal(false),
            details: signal(false),
            folded: signal(false),
            size: signal(200.),
            zoom: signal(1),
            start: signal(0),
            pan_remainder: signal(0.),
            grid: signal(0),
            rate: signal(0),
            auto: signal(false),
            selected: signal(vec![]),
            drag: signal(None),
        }
    }
    pub(crate) fn clear(self) {
        self.selected.set(vec![]);
        self.drag.set(None)
    }
    pub(crate) fn reset(self) {
        self.clear();
        self.details.set(false);
        self.advanced.set(false);
        self.zoom.set(1);
        self.start.set(0);
        self.pan_remainder.set(0.);
        self.auto.set(false)
    }
    pub(crate) fn height(self) -> f32 {
        if self.folded.get() {
            48.
        } else {
            self.size
                .get()
                .max(if self.advanced.get() { 116. } else { 104. })
        }
    }
    pub(super) fn window(self, end: i32) -> (i32, i32) {
        let step = (end / (20 * self.zoom.get())).max(1);
        (self.start.get().clamp(0, end - 20 * step), step)
    }
    fn zoom_by(self, end: i32, at: i32, inward: bool) {
        self.pan_remainder.set(0.);
        let (s, t) = self.window(end);
        let anchor = if (s..=s + 20 * t).contains(&at) {
            at
        } else {
            s + 10 * t
        };
        self.zoom.update(|z| {
            *z = if inward {
                (*z * 2).min(64)
            } else {
                (*z / 2).max(1)
            }
        });
        let tick = self.window(end).1;
        self.start
            .set((anchor - (anchor - s) * tick / t).clamp(0, end - 20 * tick));
    }
    pub(super) fn reveal(self, end: i32, ms: i32) {
        let (s, t) = self.window(end);
        if !(s..=s + 20 * t).contains(&ms) {
            self.pan_remainder.set(0.);
            self.start.set((ms - 10 * t).clamp(0, end - 20 * t))
        }
    }
    fn pan(self, end: i32, n: i32) {
        let (s, t) = self.window(end);
        self.pan_remainder.set(0.);
        self.start.set((s + n * t).clamp(0, end - 20 * t))
    }
    pub(super) fn wheel(self, e: &WheelEvent, end: i32, width: f32) {
        let d = e.delta.points(px(32.));
        let (start, tick) = self.window(end);
        if e.modifiers.ctrl || e.modifiers.cmd {
            if d.y.0 != 0. {
                let at = timeline::ruler_time(width, e.position.x.0, start, tick);
                self.zoom_by(end, at, d.y.0 < 0.);
            }
        } else {
            let delta = if d.x.0.abs() > d.y.0.abs() {
                d.x.0
            } else {
                d.y.0
            };
            self.pan_pixels(end, width, delta);
        }
    }
    fn pan_pixels(self, end: i32, width: f32, delta: f32) {
        if !delta.is_finite() || delta == 0. {
            return;
        }
        let (start, tick) = self.window(end);
        let max = end - 20 * tick;
        let target = (start as f32
            + self.pan_remainder.get()
            + delta * tick as f32 / timeline::pitch(width))
        .clamp(0., max as f32);
        let next = target.round() as i32;
        self.pan_remainder.set(target - next as f32);
        if next != start {
            self.start.set(next);
        }
    }
    pub(super) fn snap(self, t: i32, end: i32) -> i32 {
        let g = self.grid.get();
        if g == 0 {
            t.clamp(0, end)
        } else {
            (tick_index(t.clamp(0, end), g) * g).min(end)
        }
    }
    pub(super) fn targets(self, at: i32) -> Vec<i32> {
        self.selected
            .with(|v| if v.contains(&at) { v.clone() } else { vec![at] })
    }
}
impl State {
    pub(crate) fn recording(self) -> bool {
        self.active() && self.strip.auto.get() && !self.playing.get()
    }
    pub(crate) fn sample_into(self, l: &mut Layer) {
        let p = sample_layer(l, self.time.get());
        apply_paint(l, p);
        (l.x, l.y, l.w, l.h, l.angle, l.opacity) = (p.x, p.y, p.w, p.h, p.angle, p.opacity);
    }
}
fn record(l: &mut Layer, mut k: Key, track: usize, ease: usize) {
    let keys = &mut l.style.keys;
    if k.ms > 0 && !keys.iter().any(|v| v.track == track) {
        let mut first = sample_layer(l, 0);
        first.ms = 0;
        first.track = track;
        first.ease = ease;
        first.curve = None;
        l.style.keys.push(first);
    }
    k.track = track;
    k.ease = ease;
    k.curve = None;
    if let Some(old) = l
        .style
        .keys
        .iter_mut()
        .find(|v| v.track == track && v.ms == k.ms)
    {
        k.ease = old.ease;
        k.curve = old.curve;
        k.spring = old.spring;
        *old = k
    } else {
        l.style.keys.push(k)
    }
    l.style.keys.sort_by_key(|k| (k.ms, k.track));
}
impl Editor {
    pub(crate) fn record_pose(self, ids: Vec<usize>, save: bool, apply: impl Fn(&mut Layer)) {
        let m = self.motion;
        let ms = m.time.get();
        let mut changes = vec![];
        for i in ids {
            let mut l = self.get(i);
            if l.locked {
                continue;
            }
            m.sample_into(&mut l);
            let a = Key::capture(&l, ms);
            apply(&mut l);
            let k = Key::capture(&l, ms);
            if !k.valid() {
                continue;
            }
            let diff = [
                (a.x, a.y) != (k.x, k.y),
                (a.w, a.h) != (k.w, k.h),
                a.angle != k.angle,
                a.opacity != k.opacity,
                a.fill != k.fill || a.fill_alpha != k.fill_alpha,
                a.stroke_color != k.stroke_color || a.stroke_alpha != k.stroke_alpha,
                a.weight != k.weight,
                a.radius != k.radius,
                a.blur != k.blur,
                a.spread != k.spread,
                a.strength != k.strength,
                a.end_color != k.end_color,
                a.gradient_angle != k.gradient_angle,
                l.style.corners.is_some() && a.corners[0] != k.corners[0],
                l.style.corners.is_some() && a.corners[1] != k.corners[1],
                l.style.corners.is_some() && a.corners[2] != k.corners[2],
                l.style.corners.is_some() && a.corners[3] != k.corners[3],
                a.trim_start != k.trim_start,
                a.trim_end != k.trim_end,
            ];
            let mut tracks = vec![];
            for (j, changed) in diff.into_iter().enumerate() {
                if changed {
                    let channel = j + 1;
                    let track = if channel > 4
                        || m.track.get() != 0
                        || l.style.keys.iter().any(|v| v.track == channel)
                    {
                        channel
                    } else {
                        0
                    };
                    if !tracks.contains(&track) {
                        tracks.push(track)
                    }
                }
            }
            if !tracks.is_empty() {
                changes.push((i, k, tracks))
            }
        }
        let Some(track) = changes.first().map(|v| v.2[0]) else {
            return;
        };
        if save {
            self.checkpoint()
        }
        let ease = m.ease.get();
        self.layers.update(|ls| {
            for (i, k, tracks) in changes {
                for t in tracks {
                    record(&mut ls[i], k, t, ease)
                }
            }
        });
        m.strip.clear();
        m.track.set(track);
        m.seek(ms);
    }
}
pub(super) fn bezier(c: [u16; 4], t: f64) -> f64 {
    if t <= 0. || t >= 1. {
        return t;
    }
    let [x, y, u, v] = c.map(|n| n as f64 / 1000.);
    let eval = |s: f64, a: f64, b: f64| s * (3. * (1. - s) * ((1. - s) * a + s * b) + s * s);
    let (mut lo, mut hi) = (0., 1.);
    for _ in 0..24 {
        let mid = (lo + hi) * 0.5;
        if eval(mid, x, u) < t {
            lo = mid
        } else {
            hi = mid
        }
    }
    eval((lo + hi) * 0.5, y, v)
}
fn parse_curve(s: &str) -> Option<[u16; 4]> {
    let mut it = s.split(',');
    let mut out = [0; 4];
    for n in &mut out {
        let v = it.next()?.trim().parse::<f64>().ok()?;
        if !(0.0..=1.0).contains(&v) {
            return None;
        }
        *n = (v * 1000.).round() as u16;
    }
    it.next().is_none().then_some(out)
}
pub(super) fn set_easing(ed: Editor, ease: Option<usize>, curve: Option<[u16; 4]>) {
    set_interpolation(ed, ease, curve, None)
}
pub(super) fn set_interpolation(
    ed: Editor,
    ease: Option<usize>,
    curve: Option<[u16; 4]>,
    spring: Option<[u16; 3]>,
) {
    let m = ed.motion;
    let track = m.track.get();
    let at = m.time.get();
    let targets = m.strip.targets(at);
    let matches = |k: &Key| (m.all_tracks.get() || k.track == track) && targets.contains(&k.ms);
    if !ed.ids().iter().any(|&i| {
        let l = ed.get(i);
        !l.locked && l.style.keys.iter().any(matches)
    }) {
        ed.notify("Select keyframe");
        return;
    }
    ed.mutate(|l| {
        for k in &mut l.style.keys {
            if matches(k) {
                if let Some(e) = ease {
                    k.ease = e
                }
                k.spring = spring;
                k.curve = curve
            }
        }
    });
    m.seek(at)
}
pub(super) fn curve_field(ed: Editor) -> View {
    let m = ed.motion;
    let bad = signal(false);
    let open = signal(false);
    view()
        .child(
            row()
                .gap(px(5.))
                .child(chip(
                    "Edit curve",
                    || tr("Bézier").into(),
                    move || open.update(|v| *v = !*v),
                ))
                .child(
                    input()
                        .test_id("Cubic Bezier")
                        .rounded(px(5.))
                        .px(px(8.))
                        .flex_1()
                        .h(px(24.))
                        .text_size(px(11.))
                        .text_color(rgb(tone(INK)))
                        .bg(rgb(tone(GRAY)))
                        .select_text_on_focus(true)
                        .value(move || {
                            let key = ed.selected.get().and_then(|i| {
                                ed.layers.with(|ls| {
                                    ls.get(i)?
                                        .style
                                        .keys
                                        .iter()
                                        .find(|k| k.track == m.track.get() && k.ms == m.time.get())
                                        .copied()
                                })
                            });
                            match key {
                                None => tr("Select keyframe").to_owned(),
                                Some(k) => k.curve.map_or_else(
                                    || {
                                        k.spring.map_or_else(
                                            || "x1, y1, x2, y2".to_owned(),
                                            |[a, b, c]| format!("{} · {a}/{b}/{c}", tr("Spring")),
                                        )
                                    },
                                    |c| c.map(|v| (v as f64 / 1000.).to_string()).join(", "),
                                ),
                            }
                        })
                        .on_submit(move |s: &str| {
                            let c = parse_curve(s);
                            bad.set(c.is_none());
                            if c.is_some() {
                                set_easing(ed, None, c)
                            }
                        }),
                )
                .child(when(move || bad.get(), || label("0–1"))),
        )
        .child(when(
            move || open.get(),
            move || dynamic(move || curve_plot(ed)),
        ))
}

fn curve_plot(ed: Editor) -> View {
    let m = ed.motion;
    let Some(key) = ed.selected.get().and_then(|i| {
        ed.layers.with(|ls| {
            ls.get(i)?
                .style
                .keys
                .iter()
                .find(|k| k.track == m.track.get() && k.ms == m.time.get())
                .copied()
        })
    }) else {
        return view().child(label("Select keyframe"));
    };
    if let Some(spring) = key.spring {
        let length = ed
            .selected
            .get()
            .and_then(|i| {
                ed.get(i)
                    .style
                    .keys
                    .iter()
                    .find(|k| k.track == key.track && k.ms > key.ms)
                    .map(|k| k.ms - key.ms)
            })
            .unwrap_or(1000);
        return view().p(px(10.)).child(dynamics::plot(spring, length));
    }
    let initial = key.curve.unwrap_or(match key.ease {
        1 => [333, 0, 667, 333],
        2 => [333, 667, 667, 1000],
        3 => [333, 0, 667, 1000],
        _ => [333, 333, 667, 667],
    });
    let draft = signal(initial);
    let bounds = signal((0., 0., 1., 1.));
    let coord = move |axis: usize, t: f32| {
        let c = draft.get();
        3. * (1. - t) * t * ((1. - t) * c[axis] as f32 + t * c[axis + 2] as f32) / 1000. + t * t * t
    };
    view().p(px(10.)).child(
        view()
            .h(px(92.))
            .bg(rgb(tone(GRAY)))
            .on_layout(move |b: &ui::geometry::Bounds<ui::geometry::Points>| {
                bounds.set((
                    b.origin.x.0,
                    b.origin.y.0,
                    b.size.width.0.max(1.),
                    b.size.height.0.max(1.),
                ))
            })
            .children((0..=64).map(move |n| {
                let t = n as f32 / 64.;
                view()
                    .absolute()
                    .pointer_events(PointerEvents::None)
                    .w(px(3.))
                    .h(px(3.))
                    .rounded(px(2.))
                    .bg(rgb(BLUE))
                    .left(move || relative(coord(0, t)))
                    .top(move || relative(1. - coord(1, t)))
            }))
            .children([0, 2].into_iter().map(move |i| {
                let before = signal(initial);
                button()
                    .test_id(&format!("curve-handle-{i}"))
                    .absolute()
                    .w(px(14.))
                    .h(px(14.))
                    .ml(px(-7.))
                    .mt(px(-7.))
                    .rounded(px(7.))
                    .bg(rgb(if i == 0 { BLUE } else { PURPLE }))
                    .left(move || relative(draft.get()[i] as f32 / 1000.))
                    .top(move || relative(1. - draft.get()[i + 1] as f32 / 1000.))
                    .on_touch(move |e: &TouchEvent| match e.phase {
                        TouchPhase::Cancel => draft.set(before.get()),
                        TouchPhase::Start => before.set(draft.get()),
                        TouchPhase::Move | TouchPhase::End => {
                            let Some(p) = e.points.first() else { return };
                            let (x, y, w, h) = bounds.get();
                            draft.update(|c| {
                                c[i] =
                                    (((p.page.x.0 - x) / w).clamp(0., 1.) * 1000.).round() as u16;
                                c[i + 1] = ((1. - (p.page.y.0 - y) / h).clamp(0., 1.) * 1000.)
                                    .round() as u16;
                            });
                            if e.phase == TouchPhase::End && draft.get() != before.get() {
                                set_easing(ed, None, Some(draft.get()))
                            }
                        }
                    })
            })),
    )
}
// Limit display density independently of the exact snapping interval.
pub(super) fn grid(s: Strip, ruler: Signal<f32>, start: i32, tick: i32) -> View {
    let g = s.grid.get();
    let mut v = view()
        .absolute()
        .w_full()
        .h_full()
        .pointer_events(PointerEvents::None);
    if g > 0 {
        let stride = g * ((tick + 3 * g - 1) / (3 * g)).max(1);
        let first = (start + stride - 1) / stride * stride;
        v = v.children(
            (first..=start + 20 * tick)
                .step_by(stride as usize)
                .map(|t| {
                    view()
                        .absolute()
                        .left(move || {
                            px(timeline::position(
                                ruler.get(),
                                (t - start) as f32 / tick as f32,
                            ))
                        })
                        .bottom(px(0.))
                        .h(px(if t % tick == 0 { 16. } else { 8. }))
                        .w(px(1.))
                        .bg(rgb(tone(MUTED)))
                }),
        )
    }
    v
}
pub(crate) fn move_keys(
    keys: &mut [Key],
    track: usize,
    times: &[i32],
    delta: i32,
    end: i32,
) -> Result<(), String> {
    if !(1..=256).contains(&times.len())
        || track >= TRACKS.len()
        || delta.unsigned_abs() > 20000
        || times.iter().any(|t| !(0..=end).contains(t))
        || times.iter().collect::<std::collections::HashSet<_>>().len() != times.len()
        || !can_move(keys, track, times, delta, end)
    {
        return Err("Missing, duplicate, colliding or out-of-range keyframes".into());
    }
    shift_keys(keys, track, times, delta);
    Ok(())
}
fn shift_keys(keys: &mut [Key], track: usize, times: &[i32], delta: i32) {
    for key in keys
        .iter_mut()
        .filter(|k| k.track == track && times.contains(&k.ms))
    {
        key.ms += delta;
    }
    keys.sort_by_key(|k| (k.ms, k.track));
}
fn can_move(keys: &[Key], track: usize, times: &[i32], delta: i32, end: i32) -> bool {
    let exists = |t| {
        keys.binary_search_by_key(&(t, track), |k| (k.ms, k.track))
            .is_ok()
    };
    delta != 0
        && times.iter().all(|&t| {
            exists(t)
                && (0..=end).contains(&(t + delta))
                && (!exists(t + delta) || times.contains(&(t + delta)))
        })
}
pub(super) fn shift(ed: Editor, at: i32, d: i32) {
    let Some(i) = ed.selected.get() else { return };
    let m = ed.motion;
    let track = m.track.get();
    let times = m.strip.targets(at);
    let l = ed.get(i);
    if l.locked || !can_move(&l.style.keys, track, &times, d, duration(ed)) {
        return;
    }
    ed.edit(i, |l| shift_keys(&mut l.style.keys, track, &times, d));
    m.strip
        .selected
        .set(times.into_iter().map(|t| t + d).collect());
    seek_to(ed, at + d)
}
fn choose(mut v: Vec<i32>, keys: &[i32], t: i32, range: bool, toggle: bool) -> Vec<i32> {
    if range && let Some(&a) = v.first() {
        v = vec![a];
        v.extend(
            keys.iter()
                .copied()
                .filter(|&k| k != a && (a.min(t)..=a.max(t)).contains(&k)),
        );
    } else if toggle {
        if v.contains(&t) {
            v.retain(|&x| x != t)
        } else {
            v.push(t)
        }
    } else {
        v = vec![t]
    }
    v
}
pub(super) fn markers(ed: Editor, ruler: Signal<f32>, start: i32, tick: i32) -> AnyElement {
    let m = ed.motion;
    let s = m.strip;
    let positions = computed(move || {
        let track = m.track.get();
        Arc::new(ed.selected.get().map_or_else(Vec::new, |i| {
            ed.layers.with(|ls| {
                ls.get(i)
                    .into_iter()
                    .flat_map(|l| &l.style.keys)
                    .filter(|k| k.track == track)
                    .map(|k| k.ms)
                    .collect()
            })
        }))
    });
    dynamic(move || {
        let times = positions.get();
        view()
            .absolute()
            .w_full()
            .h_full()
            .pointer_events(PointerEvents::BoxNone)
            .children(
                times
                    .iter()
                    .copied()
                    .filter(|&t| (start..=start + 20 * tick).contains(&t))
                    .map(|t| {
                        let keys = times.clone();
                        let down = signal(None::<f32>);
                        button()
                            .absolute()
                            .test_id(&format!("key-{t}"))
                            .top(px(50.))
                            .w(px(16.))
                            .h(px(18.))
                            .ml(px(-8.))
                            .cursor(Cursor::EwResize)
                            .left(move || {
                                let d = s.drag.get().map_or(0, |(a, d)| {
                                    if a == t
                                        || s.selected.with(|v| v.contains(&a) && v.contains(&t))
                                    {
                                        d
                                    } else {
                                        0
                                    }
                                });
                                px(timeline::position(
                                    ruler.get(),
                                    (t + d - start) as f32 / tick as f32,
                                ))
                            })
                            .bg(move || {
                                rgb(tone(if s.selected.with(|v| v.contains(&t)) {
                                    SELECT
                                } else {
                                    PAPER
                                }))
                            })
                            .child(icon(glyph!("diamond"), 13., BLUE))
                            .on_touch(move |e: &TouchEvent| {
                                if e.phase == TouchPhase::Cancel {
                                    down.set(None);
                                    s.drag.set(None);
                                    return;
                                }
                                let Some(p) = e.points.first() else { return };
                                let x = p.page.x.0;
                                if e.phase == TouchPhase::Start {
                                    down.set(Some(x));
                                    m.playing.set(false);
                                    return;
                                }
                                let Some(origin) = down.get() else { return };
                                let dx = x - origin;
                                let d = if dx.abs() < 3. {
                                    0
                                } else {
                                    s.snap(
                                        t + (dx * tick as f32 / timeline::pitch(ruler.get()))
                                            .round()
                                            as i32,
                                        duration(ed),
                                    ) - t
                                };
                                if e.phase == TouchPhase::Move {
                                    s.drag.set(Some((t, d)));
                                    return;
                                }
                                down.set(None);
                                s.drag.set(None);
                                if dx.abs() >= 3. {
                                    shift(ed, t, d)
                                }
                            })
                            .on_press(move |e: &PressEvent| {
                                let v = choose(
                                    s.selected.get(),
                                    &keys,
                                    t,
                                    e.modifiers.shift,
                                    e.modifiers.ctrl || e.modifiers.cmd,
                                );
                                let at = if v.contains(&t) {
                                    t
                                } else {
                                    v.last().copied().unwrap_or(t)
                                };
                                s.selected.set(v);
                                seek_to(ed, at)
                            })
                    }),
            )
    })
}
pub(super) fn handle(s: Strip) -> View {
    let origin = signal(None);
    view()
        .absolute()
        .top(px(-3.))
        .test_id("Resize timeline")
        .tooltip(tip("Resize timeline"))
        .h(px(6.))
        .w_full()
        .cursor(Cursor::NsResize)
        .on_touch(move |e: &TouchEvent| {
            if let Some(p) = e.points.first() {
                let y = p.page.y.0;
                match e.phase {
                    TouchPhase::Start => origin.set(Some((y, s.height()))),
                    TouchPhase::Move | TouchPhase::End => {
                        if let Some((a, h)) = origin.get() {
                            s.folded.set(false);
                            s.size.set((h + a - y).clamp(92., 320.))
                        }
                    }
                    TouchPhase::Cancel => {
                        if let Some((_, h)) = origin.get() {
                            s.size.set(h)
                        }
                    }
                }
            }
        })
}
fn chip(
    id: &'static str,
    caption: impl Fn() -> String + 'static,
    run: impl Fn() + 'static,
) -> View {
    button()
        .test_id(id)
        .tooltip(tip(id))
        .h(px(24.))
        .px(px(5.))
        .rounded(px(4.))
        .bg(rgb(tone(GRAY)))
        .on_press(run)
        .child(text(caption).text_size(px(11.)).text_color(rgb(tone(INK))))
}
pub(super) fn fold(s: Strip) -> View {
    button()
        .w(px(32.))
        .h(px(30.))
        .test_id("Fold timeline")
        .tooltip(tip("Fold timeline"))
        .on_press(move || s.folded.update(|v| *v = !*v))
        .child(icon(glyph!("motion-panel"), 16., INK))
}
pub(super) fn tools(ed: Editor) -> View {
    let m = ed.motion;
    let s = m.strip;
    row().gap(px(4.)).child(
        button()
            .test_id("Snap interval")
            .tooltip(tip("Snap interval"))
            .h(px(24.))
            .px(px(5.))
            .flex_row()
            .gap(px(4.))
            .bg(rgb(tone(GRAY)))
            .on_press(move |e: &PressEvent| paint::open(ed, e, "Snap interval"))
            .child(
                text(move || match s.grid.get() {
                    0 => tr("Snap off").to_string(),
                    n => format!("{} {n}ms", tr("Snap")),
                })
                .text_size(px(11.))
                .text_color(rgb(tone(INK))),
            )
            .child(down()),
    )
}
pub(super) fn zoom_tools(ed: Editor, full: bool) -> View {
    let m = ed.motion;
    let s = m.strip;
    row().gap(px(2.)).children(
        [
            ("Pan earlier", glyph!("chevron-right")),
            ("Zoom out timeline", glyph!("minus")),
            ("Fit timeline", ""),
            ("Zoom in timeline", glyph!("plus")),
            ("Pan later", glyph!("chevron-right")),
        ]
        .into_iter()
        .enumerate()
        .filter(move |(i, _)| full || matches!(i, 1 | 3))
        .map(move |(i, (id, src))| {
            let enabled = move || {
                let end = duration(ed);
                let (start, tick) = s.window(end);
                match i {
                    0 => start > 0,
                    1 => s.zoom.get() > 1,
                    2 => true,
                    3 => s.zoom.get() < 64 && tick > 1,
                    _ => start + tick * 20 < end,
                }
            };
            button()
                .w(px(if i == 2 { 38. } else { 24. }))
                .h(px(24.))
                .rounded(px(5.))
                .test_id(id)
                .tooltip(tip(id))
                .hover(move |v| v.bg(rgb(tone(if enabled() { GRAY } else { PAPER }))))
                .opacity(move || if enabled() { 1_f32 } else { 0.38 })
                .on_press(move || {
                    if !enabled() {
                        return;
                    }
                    match i {
                        0 => s.pan(duration(ed), -5),
                        1 | 3 => s.zoom_by(duration(ed), m.time.get(), i == 3),
                        2 => {
                            s.zoom.set(1);
                            s.pan_remainder.set(0.);
                            s.start.set(0)
                        }
                        _ => s.pan(duration(ed), 5),
                    }
                })
                .when(i == 2, |v| {
                    v.bg(rgb(tone(GRAY))).child(
                        text(move || format!("{}×", s.zoom.get()))
                            .text_size(px(11.))
                            .text_color(rgb(tone(INK))),
                    )
                })
                .when(i != 2, |v| {
                    v.child(icon(src, 14., INK).when(i == 0, |ic| ic.rotate(deg(180.))))
                })
        }),
    )
}

#[test]
fn curve_roundtrip_and_sampling() {
    let mut l = Layer::new("animation", 0);
    l.x = 0;
    let mut a = Key::capture(&l, 0);
    a.curve = parse_curve("0.42,0,1,1");
    let b = Key {
        ms: 1000,
        x: 100,
        ..a
    };
    assert_eq!(Key::sample(&[a, b], 500).x, 32);
    assert_eq!(
        serde_json::from_str::<Key>(&serde_json::to_string(&a).unwrap()).unwrap(),
        a
    );
    assert!(parse_curve("NaN,0,0,1").is_none());
    assert!(parse_curve("0,0,2,1").is_none());
}
#[test]
fn selection_and_collision() {
    let keys = [100, 200, 300];
    let times = choose(vec![100], &keys, 300, true, false);
    assert_eq!(times, keys);
    let times = choose(times, &keys, 200, false, true);
    assert_eq!(times, [100, 300]);
    let k = Key::capture(&Layer::new("a", 0), 0);
    let frames = keys.map(|ms| Key { ms, ..k });
    assert!(!can_move(&frames, 0, &times, 100, 500));
    assert!(!can_move(&frames, 0, &times, -101, 500));
    assert!(can_move(&frames, 0, &keys, 100, 500));
}
#[test]
fn recording_preserves_base_and_existing_easing() {
    let mut l = Layer::new("a", 0);
    l.x = 0;
    let mut k = Key::capture(&l, 1000);
    k.x = 100;
    record(&mut l, k, 1, 2);
    k.x = 200;
    record(&mut l, k, 1, 0);
    assert_eq!(l.style.keys.len(), 2);
    assert_eq!(l.style.keys[1].ease, 2);
    assert_eq!(sample_layer(&l, 0).x, 0);
    assert_eq!(sample_layer(&l, 1000).x, 200);
    assert_eq!(l.x, 0);
}

// The viewport is transient. Validate the entire request before touching any
// signal; document edits (including duration) go through editor_edit instead.
#[derive(serde::Deserialize, Default)]
#[serde(deny_unknown_fields)]
struct TimelineOptions {
    active: Option<bool>,
    auto_key: Option<bool>,
    folded: Option<bool>,
    height: Option<i32>,
    zoom: Option<i32>,
    start_ms: Option<i32>,
    snap_ms: Option<i32>,
    display_fps: Option<i32>,
    track: Option<usize>,
    selected_ms: Option<Vec<i32>>,
    speed: Option<f64>,
    playback: Option<String>,
}
impl TimelineOptions {
    fn validate(&self, end: i32) -> Result<(), String> {
        if self.height.is_some_and(|h| !(92..=320).contains(&h))
            || self
                .zoom
                .is_some_and(|z| !matches!(z, 1 | 2 | 4 | 8 | 16 | 32 | 64))
            || self.start_ms.is_some_and(|t| !(0..=end).contains(&t))
            || self
                .snap_ms
                .is_some_and(|g| !options::INTERVALS.contains(&g))
            || self
                .display_fps
                .is_some_and(|rate| !options::RATES.contains(&rate))
            || self.track.is_some_and(|t| t >= TRACKS.len())
            || self.speed.is_some_and(|v| ![0.5, 1., 2.].contains(&v))
            || self
                .playback
                .as_deref()
                .is_some_and(|s| !matches!(s, "once" | "loop" | "ping_pong"))
        {
            return Err("Invalid timeline options".into());
        }
        Ok(())
    }
}
impl State {
    pub(crate) fn timeline_info(self, end: i32) -> serde_json::Value {
        let s = self.strip;
        let (start, tick) = s.window(end);
        serde_json::json!({"active":self.active(),"duration_ms":end,"time_ms":self.time.get(),"playing":self.playing.get(),"playback":match self.playback.get(){Playback::Once=>"once",Playback::Loop=>"loop",Playback::PingPong=>"ping_pong"},"speed":([0.5,1.,2.][self.speed.get()]),"track":self.track.get(),"auto_key":s.auto.get(),"folded":s.folded.get(),"height":s.size.get(),"zoom":s.zoom.get(),"start_ms":start,"tick_ms":tick,"snap_ms":s.grid.get(),"display_fps":s.rate.get(),"selected_ms":s.selected.get()})
    }
    pub(crate) fn configure_timeline(
        self,
        ed: Editor,
        options: &serde_json::Value,
    ) -> Result<(), String> {
        let v: TimelineOptions = document::decode_at(options)?;
        let end = duration(ed);
        v.validate(end)?;
        if let Some(times) = &v.selected_ms
            && !times.is_empty()
        {
            let id = ed
                .selected
                .get()
                .ok_or("Select a layer before selecting keys")?;
            let track = v.track.unwrap_or_else(|| self.track.get());
            if times.len() > 256
                || times.iter().collect::<std::collections::HashSet<_>>().len() != times.len()
                || !ed.layers.with(|ls| {
                    ls.get(id).is_some_and(|l| {
                        times.iter().all(|&t| {
                            l.style
                                .keys
                                .binary_search_by_key(&(t, track), |k| (k.ms, k.track))
                                .is_ok()
                        })
                    })
                })
            {
                return Err("Expected unique key times on selected track".into());
            }
        }
        if ed.preview.get() || self.strip.drag.get().is_some() {
            return Err("Finish preview or keyframe drag first".into());
        }
        let s = self.strip;
        batch(|| {
            if let Some(active) = v.active
                && active != self.active()
            {
                toolbar::mode(ed, if active { 2 } else { 1 })
            }
            if let Some(track) = v.track {
                self.track.set(track);
                s.clear();
            }
            if let Some(times) = v.selected_ms {
                s.selected.set(times)
            }
            if let Some(value) = v.auto_key {
                s.auto.set(value)
            }
            if let Some(value) = v.folded {
                s.folded.set(value)
            }
            if let Some(value) = v.height {
                s.size.set(value as f32)
            }
            if let Some(value) = v.zoom {
                s.zoom.set(value)
            }
            if let Some(value) = v.start_ms {
                s.start.set(value)
            }
            if v.zoom.is_some() || v.start_ms.is_some() {
                s.start.set(s.window(end).0)
            }
            if let Some(rate) = v.display_fps {
                s.rate.set(rate)
            }
            if let Some(value) = v.snap_ms {
                s.grid.set(value)
            }
            if let Some(value) = v.speed {
                self.speed.set(if value == 0.5 {
                    0
                } else if value == 1. {
                    1
                } else {
                    2
                })
            }
            if let Some(value) = v.playback {
                self.reverse.set(false);
                self.playback.set(match value.as_str() {
                    "once" => Playback::Once,
                    "loop" => Playback::Loop,
                    _ => Playback::PingPong,
                })
            }
        });
        Ok(())
    }
}
#[test]
fn timeline_options_are_bounded() {
    for v in [
        serde_json::json!({"zoom":3}),
        serde_json::json!({"height":90}),
        serde_json::json!({"start_ms":2001}),
        serde_json::json!({"snap_ms":-1}),
        serde_json::json!({"track":20}),
        serde_json::json!({"speed":0}),
        serde_json::json!({"display_fps":29}),
    ] {
        assert!(
            serde_json::from_value::<TimelineOptions>(v)
                .unwrap()
                .validate(2000)
                .is_err()
        )
    }
    assert!(
        serde_json::from_value::<TimelineOptions>(
            serde_json::json!({"auto_key":true,"zoom":8,"playback":"loop","track":3,"snap_ms":25,"display_fps":60})
        )
        .unwrap()
        .validate(2000)
        .is_ok()
    );
}

#[test]
fn zoom_stays_under_pointer_and_pan_accumulates_subpixels() {
    let runtime = ui::element::Runtime::default();
    let _guard = runtime.enter();
    let (owner, ()) = ui::element::create_root(|| {
        let s = Strip::new();
        s.zoom_by(2000, 1500, true);
        assert_eq!(s.window(2000), (750, 50));
        for _ in 0..8 {
            s.pan_pixels(2000, 2036., 0.25);
        }
        assert_eq!(s.window(2000), (751, 50));
        s.pan_pixels(2000, 2036., -4000.);
        assert_eq!(s.window(2000), (0, 50));
        s.pan_pixels(2000, 2036., 4000.);
        assert_eq!(s.window(2000), (1000, 50));
    });
    owner.dispose()
}
