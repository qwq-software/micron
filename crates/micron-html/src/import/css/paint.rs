use super::*;

// Keep commas and spaces in functional colors intact.
pub(in crate::import) fn split(
    value: &str,
    separator: fn(char) -> bool,
) -> impl Iterator<Item = &str> {
    let mut depth = 0usize;
    value
        .split(move |c| {
            match c {
                '(' => depth += 1,
                ')' => depth = depth.saturating_sub(1),
                _ => {}
            }
            depth == 0 && separator(c)
        })
        .map(str::trim)
        .filter(|s| !s.is_empty())
}

pub(super) fn shadows(l: &mut Layer, value: &str, current: u32) {
    if value == "none" {
        l.shadow = false;
        l.style.extra_effects.clear();
        return;
    }
    let stack: Option<Vec<_>> = split(value, |c| c == ',')
        .take(32)
        .map(|part| {
            let mut dims = Vec::new();
            let mut paint = (current, 100);
            let mut inset = false;
            for word in split(part, char::is_whitespace) {
                if word == "inset" {
                    inset = true
                } else if let Some(n) = px(word) {
                    dims.push(n.round().clamp(-99999., 99999.) as i32)
                } else {
                    paint = color(word)?
                }
            }
            if !(2..=4).contains(&dims.len()) {
                return None;
            }
            let mut fx = document::Effect::new(usize::from(!inset));
            fx.offset_x = dims[0];
            fx.offset_y = dims[1];
            fx.blur = dims.get(2).copied().unwrap_or(0).clamp(0, 256);
            fx.spread = dims.get(3).copied().unwrap_or(0).clamp(-256, 256);
            (fx.tint, fx.strength) = paint;
            Some(fx)
        })
        .collect();
    if let Some(stack) = stack {
        l.apply_effect_style(&stack)
    }
}

pub(super) struct Gradient {
    radial: bool,
    angle: i32,
    space: Option<document::GradientSpace>,
    stops: Vec<(u8, u32, u8)>,
}
impl Gradient {
    pub(super) fn apply(self, l: &mut Layer) {
        let Some(fill) = l.style.import_gradient_stops(&self.stops, 1.) else {
            return;
        };
        l.filled = true;
        l.fill = fill;
        l.style.gradient = if self.radial { 2 } else { 1 };
        l.style.gradient_angle = self.angle;
        l.style.gradient_space = self.space;
    }
}

fn ellipse(header: &str, initial_angle: i32) -> Option<document::GradientSpace> {
    let percent = |v: &str| Some(number(v.strip_suffix('%')?)? / 100.);
    let (size, center) = header.split_once(" at ").unwrap_or((header, "50% 50%"));
    let mut xy = center.split_whitespace();
    let (cx, cy) = (percent(xy.next()?)?, percent(xy.next()?)?);
    let mut radii = size
        .strip_prefix("ellipse ")
        .unwrap_or(size)
        .split_whitespace();
    let (rx, ry) = (percent(radii.next()?)?, percent(radii.next()?)?);
    if rx <= 0. || ry <= 0. || radii.next().is_some() || xy.next().is_some() {
        return None;
    }
    let (a, d) = (0.5 / rx, 0.5 / ry);
    let space = document::GradientSpace {
        matrix: [a, 0., 0.5 - a * cx, 0., d, 0.5 - d * cy],
        initial_angle,
    };
    space.valid().then_some(space)
}

pub(super) fn gradient(v: &str) -> Option<Gradient> {
    let (name, args) = v.strip_suffix(')')?.split_once('(')?;
    let radial = match name {
        "linear-gradient" => false,
        "radial-gradient" => true,
        _ => return None,
    };
    let mut parts = split(args, |c| c == ',').peekable();
    let mut angle = if radial { 0 } else { 90 };
    let mut space = None;
    let first = *parts.peek()?;
    if radial {
        if matches!(
            first,
            "circle" | "ellipse" | "circle at center" | "ellipse at center"
        ) {
            parts.next();
        } else if let Some(m) = ellipse(first, angle) {
            space = Some(m);
            parts.next();
        }
    } else if first.starts_with("to ")
        || first.ends_with("deg")
        || first.ends_with("turn")
        || first.ends_with("rad")
    {
        angle = match parts.next()? {
            "to right" => 0,
            "to bottom right" | "to right bottom" => 45,
            "to bottom" => 90,
            "to bottom left" | "to left bottom" => 135,
            "to left" => 180,
            "to top left" | "to left top" => 225,
            "to top" => 270,
            "to top right" | "to right top" => 315,
            s => (if let Some(n) = s.strip_suffix("turn") {
                number(n)? * 360.
            } else if let Some(n) = s.strip_suffix("grad") {
                number(n)? * 0.9
            } else if let Some(n) = s.strip_suffix("rad") {
                number(n)?.to_degrees()
            } else {
                number(s.strip_suffix("deg")?)?
            } - 90.)
                .rem_euclid(360.)
                .round() as i32,
        };
    }
    let mut stops = Vec::new();
    let mut anchor = 0;
    while let Some(part) = parts.next() {
        let mut tokens = split(part, char::is_whitespace);
        let (rgb, a) = color(tokens.next()?)?;
        if stops.len() >= 34 {
            return None;
        }
        let pos = match tokens.next() {
            Some(p) => Some(number(p.strip_suffix('%')?)?.clamp(0., 100.)),
            None if stops.is_empty() => Some(0.),
            None => None,
        };
        let second = tokens.next().map(|s| number(s.strip_suffix('%')?));
        if tokens.next().is_some() || (second.is_some() && stops.len() >= 33) {
            return None;
        }
        let i = stops.len();
        stops.push((0u8, rgb, a as u8));
        if i == 0 {
            stops[0].0 = pos? as u8;
        } else if pos.is_some() || parts.peek().is_none() {
            let start = stops[anchor].0 as f32;
            let end = pos.unwrap_or(100.).max(start);
            // Distribute implicit stops between adjacent explicit positions.
            for (j, stop) in stops.iter_mut().enumerate().skip(anchor + 1) {
                stop.0 = (start + (end - start) * (j - anchor) as f32 / (i - anchor) as f32).round()
                    as u8;
            }
            anchor = i;
        }
        if let Some(end) = second {
            stops.push((
                end?.clamp(stops[i].0 as f32, 100.).round() as u8,
                rgb,
                a as u8,
            ));
            anchor = i + 1;
        }
    }
    (stops.len() >= 2).then_some(Gradient {
        radial,
        angle,
        space,
        stops,
    })
}
