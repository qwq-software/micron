use super::*;

#[derive(Clone, Copy)]
pub(super) struct Style {
    pub name: &'static str,
    pub group: usize,
    // Offset, relative size, rotation and relative alpha at the accent pose.
    pub pose: [i32; 5],
}
const fn style(name: &'static str, group: usize, pose: [i32; 5]) -> Style {
    Style { name, group, pose }
}

pub(super) const STYLES: &[Style] = &[
    style("Burst", 2, [0, 0, 35, -24, 0]),
    style("Ignite", 2, [0, 24, 65, 10, 0]),
    style("Sweep", 2, [-120, 0, 100, -8, 0]),
    style("Slam", 2, [0, -24, 190, 0, 10]),
    style("Descend", 2, [0, -80, 100, 0, 0]),
    style("Magnify", 2, [0, 0, 150, 0, 0]),
    style("Glide", 2, [-64, 0, 95, 0, 0]),
    style("Drop", 2, [0, -140, 90, 6, 0]),
    style("Reveal", 2, [0, 0, 95, 0, 0]),
    style("Rise", 2, [0, 48, 100, 0, 0]),
    style("Tip", 2, [-12, 8, 100, -40, 0]),
    style("Feather", 2, [12, 26, 95, -12, 0]),
    style("Crank", 3, [0, 0, 92, -45, 100]),
    style("Press", 3, [0, 3, 90, 0, 100]),
    style("Pop", 3, [0, -8, 120, 0, 100]),
    style("Scoot", 3, [32, 0, 100, 5, 100]),
    style("Spin", 3, [0, 0, 100, 360, 100]),
    style("Flip", 3, [0, 0, 1, 0, 100]),
    style("Tick", 3, [0, 0, 105, 12, 100]),
    style("Creep", 3, [8, 0, 102, 0, 100]),
    style("Float", 3, [0, -18, 100, -3, 100]),
    style("Orbit", 3, [0, -40, 100, 0, 100]),
    style("Breathe", 3, [0, 0, 108, 0, 85]),
    style("Pulse", 3, [0, 0, 115, 0, 60]),
    style("Launch", 4, [0, -160, 90, 0, 0]),
    style("Vanish", 4, [0, 0, 75, 0, 0]),
    style("Flick", 4, [80, -70, 90, 30, 0]),
    style("Swipe", 4, [120, 0, 100, 0, 0]),
    style("Poof", 4, [0, 0, 145, 12, 0]),
    style("Deflate", 4, [0, 24, 15, 0, 0]),
    style("Fling", 4, [-120, -48, 80, -90, 0]),
    style("Splat", 4, [0, 72, 35, 0, 0]),
    style("Evaporate", 4, [0, -40, 105, 0, 0]),
    style("Recede", 4, [0, 0, 40, 0, 0]),
    style("Sink", 4, [0, 64, 100, 0, 0]),
    style("Tumble", 4, [32, 100, 80, 90, 0]),
];

pub(crate) fn animation_styles() -> serde_json::Value {
    let group = |n| {
        STYLES
            .iter()
            .filter(|s| s.group == n)
            .map(|s| s.name)
            .collect::<Vec<_>>()
    };
    serde_json::json!({"enter":group(2),"cycle":group(3),"exit":group(4)})
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Composite {
    style: String,
    #[serde(default)]
    delay_ms: i32,
    duration_ms: Option<i32>,
    #[serde(default)]
    replace: bool,
}

impl Composite {
    pub(crate) fn apply(&self, l: &mut Layer, end: i32) -> Result<(), &'static str> {
        let s = STYLES
            .iter()
            .find(|s| s.name.eq_ignore_ascii_case(self.style.trim()))
            .ok_or("Unknown animation style")?;
        let start = self.delay_ms;
        let cycle = s.group == 3;
        let duration = self.duration_ms.unwrap_or(if cycle { 800 } else { 500 });
        let finish = start.checked_add(duration).ok_or("Invalid duration")?;
        let min_duration = match s.name {
            "Orbit" => 12,
            _ if cycle => 2,
            _ => 1,
        };
        if l.locked || start < 0 || duration < min_duration || finish > end {
            return Err("Check layer lock, easing and timeline range");
        }
        let [dx, dy, scale, rotation, alpha] = s.pose;
        let tracks = [
            false,
            dx != 0 || dy != 0,
            scale != 100,
            rotation != 0,
            alpha != 100,
        ];
        let uses = |k: &Key| tracks.get(k.track).copied().unwrap_or(false);
        if !self.replace && l.style.keys.iter().any(uses) {
            return Err("Track already has keys");
        }
        let mut added = Vec::new();
        for (track, &active) in tracks.iter().enumerate() {
            if !active {
                continue;
            }
            let mut base = Key::capture(l, start);
            base.track = track;
            base.ease = 2;
            if s.name == "Orbit" {
                for step in 0..=12 {
                    let angle = std::f64::consts::TAU * step as f64 / 12.;
                    let mut k = base;
                    k.ms = start + duration * step / 12;
                    k.x += (angle.sin() * 20.).round() as i32;
                    k.y += ((angle.cos() - 1.) * 20.).round() as i32;
                    k.ease = 0;
                    added.push(k);
                }
                continue;
            }
            let mut accent = base;
            match track {
                1 => {
                    accent.x = base.x.saturating_add(dx);
                    accent.y = base.y.saturating_add(dy);
                }
                2 => {
                    accent.w = scaled(base.w, scale);
                    if s.name != "Flip" {
                        accent.h = scaled(base.h, scale);
                    }
                }
                3 => accent.angle = base.angle.saturating_add(rotation),
                4 => accent.opacity = (base.opacity * alpha + 50) / 100,
                _ => unreachable!(),
            }
            if s.name == "Spin" {
                base.ease = 0;
                accent.ease = 0;
                accent.ms = finish;
                added.extend([base, accent]);
                continue;
            }
            if s.group == 2 {
                std::mem::swap(&mut base, &mut accent);
            }
            added.push(base);
            accent.ms = if cycle { start + duration / 2 } else { finish };
            added.push(accent);
            if cycle {
                base.ms = finish;
                added.push(base);
            }
        }
        if !added.iter().all(Key::valid) {
            return Err("Invalid animation value");
        }
        l.style.keys.retain(|k| !uses(k));
        l.style.keys.extend(added);
        l.style.keys.sort_by_key(|k| (k.ms, k.track));
        Ok(())
    }
}

pub(super) fn apply_selection(ed: Editor, s: Style) -> Result<(), &'static str> {
    let request = Composite {
        style: s.name.into(),
        delay_ms: ed.motion.time.get(),
        duration_ms: None,
        replace: false,
    };
    let ids = ed.movable_selection();
    if ids.is_empty() || ids.len() != ed.ids().len() {
        return Err("Locked layer");
    }
    let mut changes = std::collections::HashMap::new();
    for &id in &ids {
        let mut l = ed.get(id);
        request.apply(&mut l, duration(ed))?;
        changes.insert(id, l.style.keys.clone());
    }
    ed.layer_transaction(ed.snapshot(), || {
        ed.modify_indexed(ids, |i, l| l.style.keys.clone_from(&changes[&i]))
    })?;
    ed.dismiss_popup();
    Ok(())
}

#[test]
fn styles_are_atomic_and_cycles_return_to_the_base() {
    for style in STYLES {
        let mut layer = Layer::new("Shape", 0);
        let p = Composite {
            style: style.name.into(),
            delay_ms: 150,
            duration_ms: Some(500),
            replace: false,
        };
        assert!(p.apply(&mut layer, 649).is_err());
        assert!(layer.style.keys.is_empty());
        p.apply(&mut layer, 650).unwrap();
        let keys = layer.style.keys.clone();
        assert_eq!(keys.first().unwrap().ms, 150);
        assert_eq!(keys.last().unwrap().ms, 650);
        assert!(p.apply(&mut layer, 650).is_err());
        assert_eq!(layer.style.keys, keys);
        if style.group == 3 {
            for k in keys.iter().filter(|k| k.ms == 150) {
                let mut last = *k;
                last.ms = 650;
                if style.name == "Spin" {
                    last.angle += 360;
                }
                assert!(keys.contains(&last));
            }
        }
    }
}
