//! Translate finite CSS animation timelines to editable property tracks.
//! Layout must finish before relative translations and scales become poses.
use super::*;
mod svg;
use document::Key;
use std::collections::{BTreeMap, HashMap};
pub(in crate::import) use svg::SvgMotion;

type Curve = Option<[u16; 4]>;
#[derive(Default)]
pub(in crate::import) struct Rules(HashMap<String, Vec<(Vec<f32>, String)>>);

// Mask keyframes in place so the stylesheet's byte ranges still resolve URLs
// against the right external stylesheet. Quoted strings and comments are inert.
impl Rules {
    pub(in crate::import) fn extract(sheet: &mut String) -> Result<Self> {
        let mut rules = Self::default();
        if !sheet.contains("keyframes") {
            return Ok(rules);
        }
        let mut bytes = sheet.as_bytes().to_vec();
        let mut stack = Vec::new();
        let mut start = 0;
        let mut quote = None;
        let mut comment = false;
        let mut escaped = false;
        let mut name = None;
        let mut frames = vec![];
        let mut blocks = 0;
        for (i, c) in sheet.char_indices() {
            if comment {
                if c == '/' && bytes[i - 1] == b'*' {
                    comment = false;
                }
                continue;
            }
            if escaped {
                escaped = false;
                continue;
            }
            if c == '\\' {
                escaped = true;
                continue;
            }
            if let Some(q) = quote {
                if c == q {
                    quote = None
                }
                continue;
            }
            if c == '/' && bytes.get(i + 1) == Some(&b'*') {
                comment = true;
                continue;
            }
            if matches!(c, '\'' | '"') {
                quote = Some(c);
                continue;
            }
            match c {
                '{' => {
                    if stack.is_empty() {
                        let head = &sheet[start..i];
                        if let Some(pos) = head.rfind('@') {
                            let head = &head[pos..];
                            if let Some(key) = head
                                .strip_prefix("@keyframes ")
                                .or_else(|| head.strip_prefix("@-webkit-keyframes "))
                            {
                                name = Some((start + pos, key.trim().to_owned()));
                            }
                        }
                    }
                    if stack.len() >= 64 {
                        return Err(LARGE);
                    }
                    stack.push((start, i));
                    start = i + 1;
                }
                '}' => {
                    let Some((label, open)) = stack.pop() else {
                        continue;
                    };
                    if name.is_some() && stack.len() == 1 {
                        let offsets = sheet[label..open]
                            .split(',')
                            .filter_map(|v| match v.trim() {
                                "from" => Some(0.),
                                "to" => Some(100.),
                                s => number(s.strip_suffix('%')?)
                                    .filter(|n| (0.0..=100.).contains(n)),
                            })
                            .collect::<Vec<_>>();
                        blocks += offsets.len() + 1;
                        if blocks > 4096 || i - open > 32768 {
                            return Err(LARGE);
                        }
                        frames.push((offsets, sheet[open + 1..i].to_owned()));
                    } else if stack.is_empty()
                        && let Some((at, key)) = name.take()
                    {
                        rules.0.insert(key, std::mem::take(&mut frames));
                        bytes[at..=i].fill(b' ');
                    }
                    start = i + 1;
                }
                ';' if stack.is_empty() => start = i + 1,
                _ => {}
            }
        }
        *sheet = String::from_utf8(bytes).map_err(|_| INVALID)?;
        Ok(rules)
    }
}

fn time(s: &str) -> Option<i32> {
    let ms = if let Some(n) = s.strip_suffix("ms") {
        number(n)?
    } else {
        number(s.strip_suffix('s')?)? * 1000.
    };
    Some(ms.round() as i32)
}

fn timing(s: &str) -> Option<Curve> {
    Some(match s {
        "linear" => None,
        "ease" => Some([250, 100, 250, 1000]),
        "ease-in" => Some([420, 0, 1000, 1000]),
        "ease-out" => Some([0, 0, 580, 1000]),
        "ease-in-out" => Some([420, 0, 580, 1000]),
        _ => {
            let mut args = s
                .strip_prefix("cubic-bezier(")?
                .strip_suffix(')')?
                .split(',');
            let mut curve = [0; 4];
            for n in &mut curve {
                let f = number(args.next()?.trim())?;
                if !(0.0..=1.).contains(&f) {
                    return None;
                }
                *n = (f * 1000.).round() as u16;
            }
            if args.next().is_some() {
                return None;
            }
            Some(curve)
        }
    })
}

#[derive(Clone)]
struct Animation {
    name: String,
    duration: i32,
    delay: i32,
    curve: Curve,
    cycles: usize,
    reverse: bool,
    alternate: bool,
    backwards: bool,
    forwards: bool,
}
impl Default for Animation {
    fn default() -> Self {
        Self {
            name: String::new(),
            duration: 0,
            delay: 0,
            curve: timing("ease").unwrap(),
            cycles: 1,
            reverse: false,
            alternate: false,
            backwards: false,
            forwards: false,
        }
    }
}

impl Animation {
    fn set(&mut self, key: &str, v: &str) {
        match key {
            "name" => self.name = v.to_owned(),
            "duration" => self.duration = time(v).unwrap_or(0),
            "delay" => self.delay = time(v).unwrap_or(0),
            "timing-function" => {
                if let Some(curve) = timing(v) {
                    self.curve = curve
                }
            }
            "iteration-count" => {
                self.cycles = if v == "infinite" {
                    1
                } else {
                    v.parse::<usize>().unwrap_or(1).min(64)
                }
            }
            "direction" => {
                self.reverse = matches!(v, "reverse" | "alternate-reverse");
                self.alternate = v.starts_with("alternate")
            }
            "fill-mode" => {
                self.backwards = matches!(v, "both" | "backwards");
                self.forwards = matches!(v, "both" | "forwards")
            }
            _ => {}
        }
    }
    fn shorthand(s: &str) -> Self {
        let mut a = Self::default();
        let mut duration = false;
        for word in paint::split(s, char::is_whitespace) {
            let key = match word {
                "normal" | "reverse" | "alternate" | "alternate-reverse" => "direction",
                "forwards" | "backwards" | "both" | "none" => "fill-mode",
                "running" | "paused" => continue,
                "infinite" => "iteration-count",
                _ if time(word).is_some() => {
                    if duration {
                        "delay"
                    } else {
                        duration = true;
                        "duration"
                    }
                }
                _ if timing(word).is_some() => "timing-function",
                _ if number(word).is_some() => "iteration-count",
                _ => "name",
            };
            a.set(key, word);
        }
        a
    }
}

#[derive(Default)]
pub(in crate::import) struct Animations(Vec<Animation>);
impl Animations {
    pub(super) fn declaration(&mut self, prop: &str, v: &str) {
        let values = paint::split(v, |c| c == ',').take(16).collect::<Vec<_>>();
        if values.is_empty() {
            return;
        }
        if prop == "animation" {
            self.0 = values.into_iter().map(Animation::shorthand).collect();
            return;
        }
        let Some(key) = prop.strip_prefix("animation-") else {
            return;
        };
        // Longhand lists repeat independently, even when the names come last.
        if !matches!(
            key,
            "name"
                | "duration"
                | "delay"
                | "iteration-count"
                | "direction"
                | "fill-mode"
                | "timing-function"
        ) {
            return;
        }
        if self.0.len() < 16 {
            let count = self.0.len();
            for i in count..16 {
                let mut next = if count == 0 {
                    Animation::default()
                } else {
                    self.0[i % count].clone()
                };
                next.name.clear();
                self.0.push(next);
            }
        }
        for (i, a) in self.0.iter_mut().enumerate() {
            if key == "name" && i >= values.len() {
                a.name.clear()
            } else {
                a.set(key, values[i % values.len()]);
            }
        }
    }
}

fn distance(s: &str, size: i32) -> Option<f32> {
    if let Some(v) = s.strip_suffix('%') {
        Some(number(v)? * size as f32 / 100.)
    } else {
        px(s)
    }
}
fn angle(s: &str) -> Option<i32> {
    let a = if let Some(n) = s.strip_suffix("turn") {
        number(n)? * 360.
    } else if let Some(n) = s.strip_suffix("rad") {
        number(n)?.to_degrees()
    } else {
        number(s.strip_suffix("deg").unwrap_or(s))?
    };
    (a.abs() <= 36000.).then_some(a.round() as i32)
}
fn transform(v: &str, k: &mut Key) -> Option<u32> {
    let mut mask = 0;
    if v == "none" {
        return Some(0);
    }
    let mut rest = v;
    while !rest.is_empty() {
        let (name, args) = rest.split_once('(')?;
        let (args, tail) = args.split_once(')')?;
        rest = tail.trim_start();
        let mut parts = paint::split(args, |c| c == ',' || c.is_whitespace());
        let a = parts.next()?;
        let b = parts.next();
        let z = parts.next();
        let name = match name.trim() {
            "translate3d" if z.and_then(px) == Some(0.) => "translate",
            "scale3d" if z.and_then(number) == Some(1.) => "scale",
            _ if z.is_some() => return None,
            name => name,
        };
        if parts.next().is_some() {
            return None;
        }
        match name {
            "translate" | "translateX" | "translateY" if mask & !2 == 0 => {
                let (x, y) = if name == "translateY" {
                    ("0", a)
                } else {
                    (a, b.unwrap_or("0"))
                };
                k.x = k.x.checked_add(distance(x, k.w)?.round() as i32)?;
                k.y = k.y.checked_add(distance(y, k.h)?.round() as i32)?;
                mask |= 2;
            }
            "scale" | "scaleX" | "scaleY" => {
                let factor = |s: &str| {
                    if let Some(n) = s.strip_suffix('%') {
                        number(n).map(|v| v / 100.)
                    } else {
                        number(s)
                    }
                };
                let (x, y) = match name {
                    "scaleY" => (1., factor(a)?),
                    "scaleX" => (factor(a)?, 1.),
                    _ => (factor(a)?, factor(b.unwrap_or(a))?),
                };
                if x < 0. || y < 0. {
                    return None;
                }
                k.w = ((k.w as f32 * x).round() as i32).max(1);
                k.h = ((k.h as f32 * y).round() as i32).max(1);
                mask |= 4;
            }
            "rotate" | "rotateZ" => {
                k.angle = angle(a)?;
                mask |= 8;
            }
            _ => return None,
        }
    }
    Some(mask)
}

fn property(k: &mut Key, name: &str, v: &str) -> Option<u32> {
    match name {
        "transform" => transform(v, k),
        "translate" | "rotate" | "scale" => transform(&format!("{name}({v})"), k),
        "opacity" => {
            k.opacity = if let Some(n) = v.strip_suffix('%') {
                number(n)?
            } else {
                number(v)? * 100.
            }
            .clamp(0., 100.)
            .round() as i32;
            Some(1 << 4)
        }
        "background" | "background-color" | "fill" => {
            (k.fill, k.fill_alpha) = color(v)?;
            Some(1 << 5)
        }
        "border-color" | "stroke" => {
            (k.stroke_color, k.stroke_alpha) = color(v)?;
            Some(1 << 6)
        }
        "border-width" | "stroke-width" => {
            k.weight = px(v)?.round() as i32;
            Some(1 << 7)
        }
        "border-radius" => {
            k.radius = px(v)?.round() as i32;
            Some(1 << 8)
        }
        _ => None,
    }
}

impl Animations {
    pub(in crate::import) fn apply(
        &self,
        l: &mut Layer,
        font: &Font,
        rules: &Rules,
        budget: &Cell<usize>,
    ) -> Result<()> {
        if self.0.is_empty() {
            return Ok(());
        }
        let mut base = Key::from_layer(l, 0);
        if !l.filled {
            base.fill_alpha = 0;
        }
        let mut output = BTreeMap::new();
        for a in &self.0 {
            let Some(blocks) = rules.0.get(&a.name) else {
                continue;
            };
            if a.duration <= 0 || a.delay < 0 || a.delay >= 20000 || a.cycles == 0 {
                continue;
            }
            let cycles = a.cycles.min(((20000 - a.delay) / a.duration) as usize);
            if cycles == 0 {
                continue;
            }
            let mut frames = Vec::new();
            let mut transforms = 0;
            for (times, body) in blocks {
                budget.set(
                    budget
                        .get()
                        .checked_sub(body.len() + times.len() * 16)
                        .ok_or(LARGE)?,
                );
                let mut pose = base;
                pose.curve = a.curve;
                let mut mask = 0;
                let mut transformed = false;
                for d in DeclarationTokenizer::from(body.as_str()) {
                    if d.important {
                        continue;
                    }
                    let raw = d.value.trim().replace('\u{e000}', ")");
                    let Some(v) = expand(&raw, &font.vars) else {
                        continue;
                    };
                    budget.set(budget.get().checked_sub(v.len()).ok_or(LARGE)?);
                    if d.name == "animation-timing-function" {
                        if let Some(curve) = timing(&v) {
                            pose.curve = curve
                        }
                        continue;
                    }
                    let mut next = pose;
                    if let Some(bits) = property(&mut next, d.name, &v) {
                        if d.name == "transform" {
                            transformed = true;
                            transforms |= bits;
                        }
                        mask |= bits;
                        pose = next;
                    }
                }
                for time in times {
                    frames.push((
                        (time * a.duration as f32 / 100.).round() as i32,
                        (pose, mask, transformed),
                    ));
                }
            }
            for track in 1..=8 {
                let active = |mask: u32, t: bool| {
                    (mask | if t { transforms } else { 0 }) & (1 << track) != 0
                };
                let mut keys = frames
                    .iter()
                    .filter_map(|&(ms, (k, mask, t))| active(mask, t).then_some((ms, k)))
                    .collect::<BTreeMap<_, _>>();
                if keys.is_empty() {
                    continue;
                }
                let mut normal = base;
                normal.curve = a.curve;
                keys.entry(0).or_insert(normal);
                keys.entry(a.duration).or_insert(normal);
                budget.set(
                    budget
                        .get()
                        .checked_sub(keys.len() * cycles * 32)
                        .ok_or(LARGE)?,
                );
                let mut timeline = BTreeMap::new();
                if a.delay > 0 && !a.backwards {
                    timeline.insert(0, normal);
                    timeline.insert(a.delay - 1, normal);
                }
                for cycle in 0..cycles {
                    let reverse = a.reverse ^ (a.alternate && cycle % 2 == 1);
                    let start = a.delay + cycle as i32 * a.duration;
                    let mut prior = a.curve;
                    for (&time, &key) in &keys {
                        let mut k = key;
                        if reverse {
                            k.curve =
                                prior.map(|[x, y, u, v]| [1000 - u, 1000 - v, 1000 - x, 1000 - y]);
                            prior = key.curve;
                        }
                        let mut ms = start + if reverse { a.duration - time } else { time };
                        if !a.alternate && cycle + 1 < cycles && ms == start + a.duration {
                            ms -= 1
                        }
                        timeline.insert(ms, k);
                    }
                }
                let end = a.delay + cycles as i32 * a.duration;
                if !a.forwards && end < 20000 {
                    timeline.insert(end + 1, base);
                }
                for (&ms, k) in &mut timeline {
                    k.ms = ms;
                    k.track = track;
                }
                if timeline.values().all(Key::valid) {
                    output.retain(|&(_, t), _| t != track);
                    for (ms, k) in timeline {
                        output.insert((ms, track), k);
                    }
                }
            }
        }
        l.style.keys = output.into_values().collect();
        if !l.filled && l.style.keys.iter().any(|k| k.track == 5) {
            l.filled = true;
            l.style.alpha = 0;
        }
        Ok(())
    }
}
