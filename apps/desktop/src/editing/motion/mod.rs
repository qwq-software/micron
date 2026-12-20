use crate::*;
mod dynamics;
mod origin;
mod presets;
pub(crate) use origin::panel as origin_panel;
mod strip;
pub(crate) use presets::{
    Composite, Preset, animation_styles, animations, key, palette, transform,
};
use std::{collections::HashMap, sync::Arc};
pub(crate) use strip::move_keys;
type Tween = Arc<HashMap<usize, (Key, u32)>>;

pub fn duration(ed: Editor) -> i32 {
    ed.backgrounds
        .with(|b| b.get(ed.page.get()).map_or(2000, |bg| bg.duration_ms))
}
pub fn clamp_time(ed: Editor) {
    let end = duration(ed);
    if ed.motion.time.get() > end {
        ed.motion.time.set(end)
    }
}
pub fn reset_time(ed: Editor) {
    ed.motion.time.set(0)
}
fn duration_control(ed: Editor, id: &'static str) -> View {
    let panel = id == "Panel duration seconds";
    row()
        .gap(px(6.))
        .child(label("Duration").text_color(rgb(tone(if panel { MUTED } else { INK }))))
        .child(spacer())
        .child(
            input()
                .test_id(id)
                .w(px(if panel { 136. } else { 52. }))
                .rounded(px(5.))
                .px(px(8.))
                .h(px(24.))
                .bg(rgb(tone(GRAY)))
                .text_size(px(11.))
                .text_color(rgb(tone(INK)))
                .value(move || {
                    let ms = duration(ed);
                    let rate = ed.motion.strip.rate.get();
                    if !panel {
                        (ms / 1000).to_string()
                    } else if rate == 0 {
                        format!("00:{:02}:000 ms", ms / 1000)
                    } else {
                        format!("{} f", options::frame(ms, rate))
                    }
                })
                .select_text_on_focus(true)
                .on_submit(move |s: &str| {
                    let seconds = if panel {
                        let rate = ed.motion.strip.rate.get();
                        let v = s
                            .trim()
                            .trim_end_matches(if rate == 0 { "ms" } else { "f" })
                            .trim();
                        options::seek_input(v, rate)
                            .filter(|ms| ms % 1000 == 0)
                            .map(|ms| ms / 1000)
                    } else {
                        s.trim().parse().ok()
                    };
                    let Some(n) = seconds.filter(|n| (1..=20).contains(n)) else {
                        return;
                    };
                    if n * 1000 == duration(ed) {
                        return;
                    }
                    if ed
                        .page_ids()
                        .iter()
                        .any(|&i| ed.get(i).style.keys.last().is_some_and(|k| k.ms > n * 1000))
                    {
                        ed.notify("Move later keyframes first");
                        return;
                    }
                    ed.checkpoint();
                    ed.motion.stop();
                    ed.motion.time.update(|v| *v = (*v).min(n * 1000));
                    ed.backgrounds
                        .update(|b| b[ed.page.get()].duration_ms = n * 1000)
                }),
        )
        .when(!panel, |v| v.child(label("s")))
}
pub use crate::document::Key;
pub(crate) trait Keyframe {
    fn capture(l: &Layer, ms: i32) -> Self;
    fn sample(keys: &[Key], ms: i32) -> Self;
}
impl Keyframe for Key {
    fn capture(l: &Layer, ms: i32) -> Self {
        Self::from_layer(l, ms)
    }
    fn sample(keys: &[Key], ms: i32) -> Self {
        let n = keys.partition_point(|k| k.ms < ms);
        if n == 0 {
            return keys[0];
        }
        if n == keys.len() {
            return keys[n - 1];
        }
        let (a, b) = (keys[n - 1], keys[n]);
        let t = (ms - a.ms) as f64 / (b.ms - a.ms) as f64;
        let t = if let Some(s) = a.spring {
            dynamics::response(s, t, (b.ms - a.ms) as f64 / 1000.)
        } else if let Some(c) = a.curve {
            strip::bezier(c, t)
        } else {
            match a.ease {
                1 => t * t,
                2 => 1. - (1. - t) * (1. - t),
                3 => t * t * (3. - 2. * t),
                _ => t,
            }
        };
        let travel = |x: i32, y: i32| (x as f64 * (1. - t) + y as f64 * t).round() as i32;
        let t = t.clamp(0., 1.);
        let mix = |x: i32, y: i32| (x as f64 * (1. - t) + y as f64 * t).round() as i32;
        let rgb = |a: u32, b: u32| {
            [0u32, 8, 16]
                .into_iter()
                .map(|s| (mix(((a >> s) & 255) as i32, ((b >> s) & 255) as i32) as u32) << s)
                .sum()
        };
        Self {
            ms,
            track: 0,
            ease: 0,
            curve: None,
            spring: None,
            fill: rgb(a.fill, b.fill),
            stroke_color: rgb(a.stroke_color, b.stroke_color),
            fill_alpha: mix(a.fill_alpha, b.fill_alpha),
            stroke_alpha: mix(a.stroke_alpha, b.stroke_alpha),
            trim_start: mix(a.trim_start, b.trim_start),
            trim_end: mix(a.trim_end, b.trim_end),
            weight: mix(a.weight, b.weight),
            radius: mix(a.radius, b.radius),
            blur: mix(a.blur, b.blur),
            spread: mix(a.spread, b.spread),
            strength: mix(a.strength, b.strength),
            end_color: rgb(a.end_color, b.end_color),
            gradient_angle: mix(a.gradient_angle, b.gradient_angle),
            corners: std::array::from_fn(|i| mix(a.corners[i], b.corners[i])),
            x: travel(a.x, b.x),
            y: travel(a.y, b.y),
            w: travel(a.w, b.w).clamp(1, 100000),
            h: travel(a.h, b.h).clamp(1, 100000),
            angle: travel(a.angle, b.angle),
            opacity: mix(a.opacity, b.opacity),
        }
    }
}
#[derive(Clone, Copy)]
pub struct State {
    clocks: Signal<Arc<HashMap<usize, Vec<[u16; 2]>>>>,
    pub controls: prototype::controls::Runtime,
    pub runtime: Signal<Arc<HashMap<u64, document::Variable>>>,
    pub mode: Signal<usize>,
    pub variants: Signal<Arc<HashMap<usize, Layer>>>,
    pub reduced: Signal<bool>,
    pub all_tracks: Signal<bool>,
    pub tween_ease: Signal<usize>,
    pub tween: Signal<Tween>,
    pub tween_end: Signal<i32>,
    pub tween_time: Signal<i32>,
    pub(crate) time: Signal<i32>,
    pub playing: Signal<bool>,
    sample: Signal<bool>,
    muted: Signal<HashMap<usize, u32>>,
    pub(crate) strip: strip::Strip,
    pub(crate) browser_origin: Signal<Option<f32>>,
    track: Signal<usize>,
    ease: Signal<usize>,
    pub(crate) playback: Signal<Playback>,
    reverse: Signal<bool>,
    speed: Signal<usize>,
    pub overlay: Signal<Option<usize>>,
    pub origin: Signal<Option<usize>>,
    pub saved_selection: Signal<Vec<usize>>,
    pub saved: Signal<((f32, f32), f32)>,
}
impl State {
    pub fn seek(self, ms: i32) {
        self.reverse.set(false);
        self.playing.set(false);
        self.time.set(ms);
        self.sample.set(true)
    }
    pub fn new() -> Self {
        Self {
            clocks: signal(Arc::default()),
            runtime: signal(Arc::default()),
            controls: prototype::controls::Runtime::new(),
            mode: signal(1),
            variants: signal(Arc::default()),
            reduced: signal(false),
            all_tracks: signal(false),
            tween_ease: signal(3),
            tween: signal(Arc::default()),
            tween_time: signal(0),
            tween_end: signal(0),
            time: signal(0),
            playing: signal(false),
            sample: signal(false),
            muted: signal(HashMap::new()),
            strip: strip::Strip::new(),
            browser_origin: signal(None),
            track: signal(0),
            ease: signal(0),
            playback: signal(Playback::Once),
            reverse: signal(false),
            speed: signal(1),
            overlay: signal(None),
            origin: signal(None),
            saved_selection: signal(Vec::new()),
            saved: signal(((0., 0.), 1.)),
        }
    }
    pub fn active(self) -> bool {
        self.mode.get() == 2
    }
    pub fn sampling(self) -> bool {
        self.sample.get()
            || self.runtime.with(|v| !v.is_empty())
            || self.tween_end.get() > 0
            || self.variants.with(|m| !m.is_empty())
    }
    pub fn preview_layer(self, i: usize) -> Option<Layer> {
        self.variants.with(|m| m.get(&i).cloned())
    }
    pub fn animate(self, from: HashMap<usize, (Key, u32)>, ms: u16) {
        let ms = if self.reduced.get() { 0 } else { ms };
        self.tween.set(if ms == 0 {
            Arc::default()
        } else {
            Arc::new(from)
        });
        self.tween_time.set(0);
        self.tween_end.set(ms as i32)
    }
    pub fn color(self, i: usize, fill: u32) -> u32 {
        if self.tween_end.get() == 0 {
            return fill;
        }
        let Some((_, old)) = self.tween.with(|m| m.get(&i).copied()) else {
            return fill;
        };
        let t = self.tween_time.get() as f32 / self.tween_end.get() as f32;
        let t = match self.tween_ease.get() {
            0 => t,
            1 => t * t,
            2 => 1. - (1. - t) * (1. - t),
            _ => t * t * (3. - 2. * t),
        };
        [0, 8, 16]
            .into_iter()
            .map(|s| {
                ((((old >> s) & 255) as f32 * (1. - t) + ((fill >> s) & 255) as f32 * t).round()
                    as u32)
                    << s
            })
            .sum()
    }
    // Audition only: layer slots are valid until playback state is reset. Never
    // filter the document, exported frames, or keys captured while recording.
    pub(crate) fn muted_tracks(self, i: usize) -> u32 {
        self.muted.with(|v| v.get(&i).copied().unwrap_or(0))
    }
    pub(crate) fn mute_track(self, i: usize, t: usize, mute: bool) {
        self.muted.update(|map| {
            let mask = map.entry(i).or_default();
            if mute {
                *mask |= 1 << t
            } else {
                *mask &= !(1 << t)
            }
            if *mask == 0 {
                map.remove(&i);
            }
        });
        self.sample.set(true);
    }
    pub(crate) fn preview_pose(self, i: usize, l: &Layer) -> Key {
        if self.sample.get() && !l.style.keys.is_empty() {
            // Edit keys in their local clock; compose clocks when presenting.
            let ms = self.time.get();
            let local = self.clocks.with(|clocks| {
                clocks
                    .get(&i)
                    .map_or(ms, |stack| dynamics::apply_clocks(stack, ms))
            });
            sample_visible(l, local, self.muted_tracks(i))
        } else {
            Key::capture(l, 0)
        }
    }
    pub fn stop(self) {
        if !self.muted.with_untracked(HashMap::is_empty) {
            self.muted.update(HashMap::clear)
        }
        self.reverse.set(false);
        self.tween_end.set(0);
        self.tween.set(Arc::default());
        self.variants.set(Arc::default());
        self.playing.set(false);
        self.sample.set(false)
    }
    pub fn pose(self, l: &Layer) -> Key {
        if self.sample.get() && !l.style.keys.is_empty() {
            sample_layer(l, self.time.get())
        } else {
            Key::capture(l, 0)
        }
    }
}
// Geometry is stored in world coordinates. Compose the animated delta of each
// ancestor exactly once, leaving the document unchanged during playback.
fn compose(mut child: Key, base: &Layer, frame: Key) -> Key {
    let sx = frame.w as f64 / base.w.max(1) as f64;
    let sy = frame.h as f64 / base.h.max(1) as f64;
    let dx = (child.x as f64 + child.w as f64 / 2. - base.x as f64) * sx - frame.w as f64 / 2.;
    let dy = (child.y as f64 + child.h as f64 / 2. - base.y as f64) * sy - frame.h as f64 / 2.;
    let angle = frame.angle.saturating_sub(base.angle);
    let (sin, cos) = (angle as f64).to_radians().sin_cos();
    child.w = (child.w as f64 * sx).round().clamp(1., 100000.) as i32;
    child.h = (child.h as f64 * sy).round().clamp(1., 100000.) as i32;
    child.x = (frame.x as f64 + (frame.w - child.w) as f64 / 2. + dx * cos - dy * sin)
        .round()
        .clamp(-9999999., 9999999.) as i32;
    child.y = (frame.y as f64 + (frame.h - child.h) as f64 / 2. + dx * sin + dy * cos)
        .round()
        .clamp(-9999999., 9999999.) as i32;
    child.angle = child.angle.saturating_add(angle);
    child.opacity = (child.opacity * frame.opacity + 50) / 100;
    child
}
// Index animated containers only when the document or preview changes. A playhead
// tick samples each shared container once, without caching runtime bindings or tweens.
pub(crate) fn parent_samples(
    layers: Signal<Vec<Layer>>,
    m: State,
    page: Signal<usize>,
) -> ui::element::Memo<HashMap<usize, Key>> {
    let parents = computed(move || {
        // Static drawings never consult parent poses. Subscribe to the
        // document and page only during animation or prototype playback.
        if !m.sampling() {
            return Vec::new();
        }
        layers.with(|ls| {
            m.variants.with(|variants| {
                let get = |i: usize| variants.get(&i).or_else(|| ls.get(i));
                let current = page.get();
                let mut seen = vec![false; ls.len()];
                (0..ls.len())
                    .filter_map(|i| {
                        let p = get(i).filter(|l| l.page == current)?.parent?;
                        if p >= seen.len() || seen[p] {
                            return None;
                        }
                        seen[p] = true;
                        (!get(p)?.style.keys.is_empty()).then_some(p)
                    })
                    .collect::<Vec<_>>()
            })
        })
    });
    computed(move || {
        parents.with(|ids| {
            if ids.is_empty() {
                return HashMap::new();
            }
            layers.with(|ls| {
                m.variants.with(|variants| {
                    ids.iter()
                        .filter_map(|&i| {
                            Some((i, {
                                let l = variants.get(&i).or_else(|| ls.get(i))?;
                                origin::apply(l, m.preview_pose(i, l))
                            }))
                        })
                        .collect()
                })
            })
        })
    })
}
pub fn world_pose(ed: Editor, i: usize) -> Key {
    if !ed.motion.sampling() {
        return ed
            .layers
            .with(|ls| ls.get(i).map(|l| Key::capture(l, 0)))
            .unwrap_or_else(|| Key::capture(&ed.get(i), 0));
    }
    // Sampling runs for every visible layer. Borrow the document and variant
    // overrides rather than cloning each ancestor and its keyframes per tick.
    let m = ed.motion;
    let mut pose = ed.layers.with(|layers| {
        m.variants.with(|variants| {
            let get = |id: usize| variants.get(&id).or_else(|| layers.get(id));
            let Some(layer) = get(i) else {
                return Key::capture(&Layer::new("", 0), 0);
            };
            let mut pose = m.preview_pose(i, layer);
            if let Some(id) = layer.bindings.get("Height")
                && let Some(h) = m.runtime.with(|v| v.get(id)?.value.parse::<i32>().ok())
            {
                pose.h = h.clamp(1, 10000);
            }
            pose = origin::apply(layer, pose);
            let mut parent = layer.parent;
            while let Some(id) = parent
                && let Some(base) = get(id)
            {
                if !base.style.keys.is_empty() {
                    let frame = ed
                        .parent_samples
                        .with(|samples| samples.get(&id).copied())
                        .unwrap_or_else(|| origin::apply(base, m.preview_pose(id, base)));
                    pose = compose(pose, base, frame);
                }
                parent = base.parent;
            }
            pose
        })
    });
    let end = m.tween_end.get();
    if end > 0
        && let Some((mut from, _)) = m.tween.with(|t| t.get(&i).copied())
    {
        from.ms = 0;
        from.ease = m.tween_ease.get();
        from.curve = None;
        from.spring = None;
        pose.ms = end;
        return Key::sample(&[from, pose], m.tween_time.get());
    }
    pose
}
#[test]
fn frame_motion_moves_and_scales_descendants() {
    let mut frame = Layer::new("Frame", 0);
    (frame.x, frame.y, frame.w, frame.h) = (100, 50, 200, 200);
    let mut pose = Key::capture(&frame, 0);
    (pose.x, pose.y, pose.w, pose.h, pose.opacity) = (0, 10, 400, 400, 50);
    let mut item = Layer::new("Icon", 0);
    (item.x, item.y, item.w, item.h) = (130, 60, 20, 10);
    let k = compose(Key::capture(&item, 0), &frame, pose);
    assert_eq!((k.x, k.y, k.w, k.h, k.opacity), (60, 30, 40, 20, 50));
}
pub(crate) fn seek_to(ed: Editor, ms: i32) {
    let m = ed.motion;
    m.strip.reveal(duration(ed), ms);
    m.seek(ms);
    if let Some(i) = ed.selected.get() {
        let ease = ed.layers.with(|layers| {
            layers
                .get(i)?
                .style
                .keys
                .iter()
                .find(|k| k.track == m.track.get() && k.ms == ms)
                .map(|k| k.ease)
        });
        if let Some(ease) = ease {
            m.ease.set(ease)
        }
    }
}

fn tick_index(ms: i32, tick_ms: i32) -> i32 {
    (ms + tick_ms / 2) / tick_ms
}

fn key_ticks(keys: &[Key], track: usize, tick_ms: i32) -> [Option<i32>; 21] {
    key_ticks_from(keys, track, tick_ms, 0)
}
fn key_ticks_from(keys: &[Key], track: usize, tick_ms: i32, start: i32) -> [Option<i32>; 21] {
    let mut ticks = [None; 21];
    for k in keys.iter().filter(|k| k.track == track) {
        if k.ms < start || k.ms > start + 20 * tick_ms {
            continue;
        }
        let n = tick_index(k.ms - start, tick_ms);
        if let Some(slot) = ticks.get_mut(n as usize) {
            let center = start + n * tick_ms;
            if slot.is_none_or(|old| k.ms.abs_diff(center) < center.abs_diff(old)) {
                *slot = Some(k.ms);
            }
        }
    }
    ticks
}

fn toggle_key(ed: Editor) {
    let m = ed.motion;
    let time = m.time.get();
    let remove = ed
        .ids()
        .into_iter()
        .filter_map(|i| {
            let l = ed.get(i);
            (!l.locked).then_some(l)
        })
        .all(|l| {
            l.style
                .keys
                .iter()
                .any(|k| k.track == m.track.get() && k.ms == time)
        });
    ed.mutate(|l| {
        let mut k = m.pose(l);
        k.ms = time;
        k.curve = None;
        k.spring = None;
        k.track = m.track.get();
        k.ease = m.ease.get();
        if remove {
            l.style
                .keys
                .retain(|k| k.track != m.track.get() || k.ms != time);
        } else if !l
            .style
            .keys
            .iter()
            .any(|k| k.track == m.track.get() && k.ms == time)
        {
            l.style.keys.push(k);
            l.style.keys.sort_by_key(|k| (k.ms, k.track))
        }
    });
    m.strip.clear();
    m.seek(time);
}

const EASINGS: [&str; 4] = ["Linear", "Ease in", "Ease out", "Ease in-out"];
const SPEEDS: [&str; 3] = ["0.5×", "1×", "2×"];
fn current_easing(ed: Editor) -> Option<(usize, Option<[u16; 4]>)> {
    let target = (ed.motion.time.get(), ed.motion.track.get());
    let i = ed.selected.get()?;
    ed.layers.with(|layers| {
        let keys = &layers.get(i)?.style.keys;
        let index = keys
            .binary_search_by_key(&target, |k| (k.ms, k.track))
            .ok()?;
        Some((keys[index].ease, keys[index].curve))
    })
}
mod options;
pub(crate) use options::options_menu;
mod timeline;
pub use timeline::timeline;
#[test]
fn interpolation() {
    let mut l = Layer::new("key", 0);
    l.x = 10;
    let a = Key::capture(&l, 0);
    l.x = 110;
    l.opacity = 0;
    let b = Key::capture(&l, 1000);
    let k = Key::sample(&[a, b], 500);
    assert_eq!((k.x, k.opacity), (60, 50));
    assert_eq!(Key::sample(&[a, b], 2000), b);
    let mut eased = a;
    eased.ease = 1;
    assert_eq!(Key::sample(&[eased, b], 500).x, 35);
    eased.ease = 2;
    assert_eq!(Key::sample(&[eased, b], 500).x, 85);
    eased.ease = 4;
    assert!(!eased.valid());
}

impl State {
    pub fn toggle(self, end: i32) {
        if !self.playing.get() && self.time.get() >= end && !self.reverse.get() {
            self.time.set(0)
        }
        self.sample.set(true);
        self.playing.update(|v| *v = !*v)
    }
}
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Playback {
    Once,
    Loop,
    PingPong,
}

impl Playback {
    fn label(self) -> &'static str {
        match self {
            Self::Once => "Play once",
            Self::Loop => "Loop",
            Self::PingPong => "Ping-pong",
        }
    }
    // Fold elapsed time over whole cycles, including stalls longer than a pass.
    fn advance(self, time: i32, reverse: bool, delta: i64, end: i32) -> (i32, bool) {
        let span = i64::from(end);
        let pos = i64::from(time);
        match self {
            Self::Once => ((pos + delta).min(span) as i32, false),
            Self::Loop => (((pos + delta) % span) as i32, false),
            Self::PingPong => {
                let start = if reverse { 2 * span - pos } else { pos };
                let phase = (start + delta) % (2 * span);
                ((span - (phase - span).abs()) as i32, phase >= span)
            }
        }
    }
}

fn elapsed_ms(remainder: &std::cell::Cell<u128>, nanos: u128) -> i64 {
    let total = remainder.get() + nanos;
    remainder.set(total % 1_000_000);
    (total / 1_000_000) as i64
}

pub fn clock(m: State, end: i32) {
    let remainder = std::cell::Cell::new(0);
    let tween_remainder = std::cell::Cell::new(0);
    let last = std::cell::Cell::new(ui::time::Instant::now());
    let _timer = set_interval(std::time::Duration::from_millis(16), move || {
        let now = ui::time::Instant::now();
        let dt = now.duration_since(last.replace(now));
        if m.tween_end.get() > 0 {
            let next = i64::from(m.tween_time.get()) + elapsed_ms(&tween_remainder, dt.as_nanos());
            if next >= i64::from(m.tween_end.get()) {
                m.tween_end.set(0);
                m.tween.set(Arc::default())
            } else {
                m.tween_time.set(next as i32)
            }
        }
        if !m.playing.get() {
            return;
        }
        let scaled = dt.as_nanos() * [1, 2, 4][m.speed.get()] / 2;
        let mode = m.playback.get();
        let (next, reverse) = mode.advance(
            m.time.get(),
            m.reverse.get(),
            elapsed_ms(&remainder, scaled),
            end,
        );
        if reverse != m.reverse.get() {
            m.reverse.set(reverse);
        }
        m.time.set(next);
        if next == end && mode == Playback::Once {
            m.playing.set(false);
        }
    });
}
mod player;
use player::step;
pub use player::{
    advance, back, exit, jump, navigation, neighbor, player, restart, slide_index, slides,
    start_frame,
};
fn parse_time(value: &str) -> Option<i32> {
    let value = value.trim().trim_end_matches("ms").trim();
    if !value.contains(':') {
        return value.parse().ok();
    }
    let mut fields = value.split(':');
    let minutes: u32 = fields.next()?.parse().ok()?;
    let seconds: u32 = fields.next()?.parse().ok()?;
    let ms: u32 = fields.next()?.parse().ok()?;
    if fields.next().is_some() || seconds >= 60 || ms >= 1000 {
        return None;
    }
    minutes
        .checked_mul(60_000)?
        .checked_add(seconds * 1000 + ms)?
        .try_into()
        .ok()
}

pub(crate) const TRACKS: [&str; 20] = [
    "Transform",
    "Position",
    "Size",
    "Rotation",
    "Opacity",
    "Fill",
    "Stroke color",
    "Stroke weight",
    "Corner radius",
    "Blur",
    "Spread",
    "Shadow opacity",
    "Gradient end",
    "Gradient angle",
    "Top left",
    "Top right",
    "Bottom left",
    "Bottom right",
    "Trim start",
    "Trim end",
];
mod tracks;
pub use tracks::tracks;
fn placed(layers: &[Layer], l: &Layer, ms: i32) -> Key {
    origin::apply(l, sample_layer(l, dynamics::local_time(layers, l, ms)))
}
pub(crate) fn poses(layers: &[Layer], ms: i32) -> impl Iterator<Item = Key> + '_ {
    // Cache local poses, not composed transforms: each parent rounds separately.
    let mut samples = HashMap::new();
    layers.iter().enumerate().map(move |(i, l)| {
        let local = samples
            .get(&i)
            .copied()
            .unwrap_or_else(|| placed(layers, l, ms));
        compose_parents(layers, l, local, |j| {
            *samples
                .entry(j)
                .or_insert_with(|| placed(layers, &layers[j], ms))
        })
    })
}
pub(crate) fn pose_at(layers: &[Layer], l: &Layer, ms: i32) -> Key {
    compose_parents(layers, l, placed(layers, l, ms), |j| {
        placed(layers, &layers[j], ms)
    })
}
fn compose_parents(
    layers: &[Layer],
    l: &Layer,
    mut pose: Key,
    mut sample: impl FnMut(usize) -> Key,
) -> Key {
    let mut parent = l.parent;
    while let Some(j) = parent {
        let base = &layers[j];
        if !base.style.keys.is_empty() {
            pose = compose(pose, base, sample(j))
        }
        parent = base.parent;
    }
    pose
}

// Rendering reuses the same output storage. Only the immutable source needs tracks.
pub(crate) fn sample_into(layers: &[Layer], ms: i32, frame: &mut [Layer]) {
    assert_eq!(layers.len(), frame.len());
    for ((base, out), pose) in layers.iter().zip(frame).zip(poses(layers, ms)) {
        (out.x, out.y, out.w, out.h, out.angle, out.opacity) =
            (pose.x, pose.y, pose.w, pose.h, pose.angle, pose.opacity);
        paint_values(
            out,
            pose,
            base.style.keys.iter().any(|k| (14..18).contains(&k.track)),
            base.style.keys.iter().any(|k| k.track == 8),
        );
    }
}
#[cfg(test)]
fn frame(layers: &[Layer], ms: i32) -> Vec<Layer> {
    let mut frame = layers.to_vec();
    sample_into(layers, ms, &mut frame);
    frame
}

// Each independent channel supersedes that part of the full pose. Keep just
// the two bracketing keys per channel rather than copying tracks per frame.
fn sample_layer(layer: &Layer, ms: i32) -> Key {
    sample_visible(layer, ms, 0)
}
fn sample_visible(layer: &Layer, ms: i32, muted: u32) -> Key {
    let keys = &layer.style.keys;
    if keys.is_empty() {
        return Key::capture(layer, ms);
    }

    if muted == 0 && keys.iter().all(|k| k.track == 0) {
        let mut pose = Key::sample(keys, ms);
        pose.fill = layer.fill;
        pose.fill_alpha = layer.style.alpha;
        pose.stroke_alpha = layer.style.stroke_alpha;
        pose.trim_start = layer.style.trim_start;
        pose.trim_end = layer.style.trim_end;
        pose.stroke_color = layer.style.stroke_color;
        pose.weight = layer.style.weight;
        pose.radius = layer.radius;
        pose.blur = layer.style.blur;
        pose.spread = layer.style.spread;
        pose.strength = layer.style.strength;
        pose.end_color = layer.style.end_color;
        pose.gradient_angle = layer.style.gradient_angle;
        pose.corners = layer.style.corners.unwrap_or([layer.radius; 4]);
        return pose;
    }
    let mut left = [None; TRACKS.len()];
    let mut right = [None; TRACKS.len()];
    for &k in keys {
        if muted & (1 << k.track) != 0 {
            continue;
        }
        if k.ms <= ms {
            left[k.track] = Some(k)
        } else if right[k.track].is_none() {
            right[k.track] = Some(k)
        }
    }
    let at = |t: usize| match (left[t], right[t]) {
        (Some(a), Some(b)) => Some(Key::sample(&[a, b], ms)),
        (a, b) => a.or(b),
    };
    let mut pose = at(0).unwrap_or_else(|| Key::capture(layer, ms));
    if let Some(k) = at(1) {
        (pose.x, pose.y) = (k.x, k.y)
    }
    if let Some(k) = at(2) {
        (pose.w, pose.h) = (k.w, k.h)
    }
    if let Some(k) = at(3) {
        pose.angle = k.angle
    }
    if let Some(k) = at(4) {
        pose.opacity = k.opacity
    }
    let fill = at(5);
    let stroke = at(6);
    pose.fill = fill.map_or(layer.fill, |k| k.fill);
    pose.fill_alpha = fill.map_or(layer.style.alpha, |k| k.fill_alpha);
    pose.stroke_alpha = stroke.map_or(layer.style.stroke_alpha, |k| k.stroke_alpha);
    pose.trim_start = at(18).map_or(layer.style.trim_start, |k| k.trim_start);
    pose.trim_end = at(19).map_or(layer.style.trim_end, |k| k.trim_end);
    pose.stroke_color = stroke.map_or(layer.style.stroke_color, |k| k.stroke_color);
    pose.weight = at(7).map_or(layer.style.weight, |k| k.weight);
    let uniform = at(8);
    pose.radius = uniform.map_or(layer.radius, |k| k.radius);
    pose.blur = at(9).map_or(layer.style.blur, |k| k.blur);
    pose.spread = at(10).map_or(layer.style.spread, |k| k.spread);
    pose.strength = at(11).map_or(layer.style.strength, |k| k.strength);
    pose.end_color = at(12).map_or(layer.style.end_color, |k| k.end_color);
    pose.gradient_angle = at(13).map_or(layer.style.gradient_angle, |k| k.gradient_angle);
    let base = if uniform.is_some() {
        [pose.radius; 4]
    } else {
        layer.style.corners.unwrap_or([layer.radius; 4])
    };
    pose.corners = std::array::from_fn(|i| at(14 + i).map_or(base[i], |k| k.corners[i]));
    pose
}
pub(crate) fn apply_paint(l: &mut Layer, k: Key) {
    let corners = l.style.keys.iter().any(|k| (14..18).contains(&k.track));
    let radius = l.style.keys.iter().any(|k| k.track == 8);
    paint_values(l, k, corners, radius);
}
fn paint_values(l: &mut Layer, k: Key, corners: bool, radius: bool) {
    l.fill = k.fill;
    l.style.stroke_color = k.stroke_color;
    l.style.alpha = k.fill_alpha;
    l.style.stroke_alpha = k.stroke_alpha;
    l.style.trim_start = k.trim_start;
    l.style.trim_end = k.trim_end;
    l.style.weight = k.weight;
    l.radius = k.radius;
    l.style.blur = k.blur;
    l.style.spread = k.spread;
    l.style.strength = k.strength;
    l.style.end_color = k.end_color;
    l.style.gradient_angle = k.gradient_angle;
    if corners {
        l.style.corners = Some(k.corners)
    } else if radius {
        l.style.corners = None;
    }
}
#[cfg(test)]
mod tests;
pub(crate) fn choose_track(ed: Editor) -> View {
    let m = ed.motion;
    view()
        .absolute()
        .right(px(ed.right_width() + 8.))
        .top(px(40.))
        .w(px(224.))
        .rounded(px(12.))
        .bg(rgb(tone(PAPER)))
        .p(px(12.))
        .shadow_xs()
        .child(
            scroll()
                .h(px((window().height.0 - 80.).clamp(80., 380.)))
                .child(
                    view().gap(px(4.)).children(
                        [
                            ("Transform", 0..5),
                            ("Appearance", 5..8),
                            ("Effects", 9..12),
                            ("Gradient", 12..14),
                            ("Corners", 14..18),
                            ("Path trim", 18..20),
                        ]
                        .into_iter()
                        .map(move |(group, range)| {
                            let mut ids = range.collect::<Vec<_>>();
                            if group == "Corners" {
                                ids.insert(0, 8);
                            }
                            view()
                                .child(label(group).text_color(rgb(tone(MUTED))))
                                .children(ids.chunks(2).map(move |pair| {
                                    row().gap(px(2.)).children(pair.iter().copied().map(
                                        move |track| {
                                            let title = TRACKS[track];
                                            button()
                                                .flex_1()
                                                .test_id(&format!("Choose track {track}"))
                                                .items_start()
                                                .px(px(8.))
                                                .h(px(24.))
                                                .rounded(px(5.))
                                                .bg(move || {
                                                    rgb(tone(if m.track.get() == track {
                                                        SELECT
                                                    } else {
                                                        PAPER
                                                    }))
                                                })
                                                .on_press(move || {
                                                    ed.dismiss_popup();
                                                    m.strip.clear();
                                                    m.track.set(track);
                                                    m.ease.set(
                                                        ed.selected
                                                            .get()
                                                            .and_then(|i| {
                                                                ed.get(i)
                                                                    .style
                                                                    .keys
                                                                    .clone()
                                                                    .into_iter()
                                                                    .find(|k| {
                                                                        k.track == track
                                                                            && k.ms == m.time.get()
                                                                    })
                                                            })
                                                            .map_or(0, |k| k.ease),
                                                    );
                                                })
                                                .child(label(title))
                                        },
                                    ))
                                }))
                        }),
                    ),
                ),
        )
}
