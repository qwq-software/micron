//! Generate only numeric values from native tracks. Never replay imported stylesheets.
use micron_document::document::{Key, Layer};
use std::fmt::Write;

fn easing(k: &Key) -> String {
    let points = k.curve.or(match k.ease {
        1 => Some([333, 0, 667, 333]),
        2 => Some([333, 667, 667, 1000]),
        3 => Some([333, 0, 667, 1000]),
        _ => None,
    });
    match points {
        None => "linear".into(),
        Some(values) => {
            let [a, b, c, d] = values.map(|v| v as f32 / 1000.);
            format!("cubic-bezier({a},{b},{c},{d})")
        }
    }
}

pub fn css(l: &Layer, id: usize) -> (String, String) {
    generate(l, id, Target::Css)
}

#[derive(Clone, Copy, PartialEq)]
enum Target {
    Css,
    Transform,
    Shape(bool),
    Border,
}

// A full pose supplies only channels without a more specific property track.
fn channel(l: &Layer, track: usize) -> usize {
    if track <= 4 && !l.style.keys.iter().any(|k| k.track == track) {
        0
    } else {
        track
    }
}

pub fn has_trim(l: &Layer) -> bool {
    l.stroke && l.supports_trim() && l.style.keys.iter().any(|k| matches!(k.track, 18 | 19))
}

// Normalized path distances let the browser measure ellipses and Béziers.
// Register each end independently so the tracks can have different timings.
pub const TRIM_PROPERTIES: &str = r#"<style>@property --micron-start { syntax: "&lt;number&gt;"; inherits: false; initial-value: 0; }
@property --micron-end { syntax: "&lt;number&gt;"; inherits: false; initial-value: 100; }</style>"#;

pub fn has_transform(l: &Layer) -> bool {
    l.style.keys.iter().any(|k| k.track <= 4)
}
pub fn owns_opacity(l: &Layer) -> bool {
    let t = channel(l, 4);
    l.style.keys.iter().any(|k| k.track == t)
}

// Target the paint geometry, not the enclosing group. In particular a
// rectangular stroke is a separate, offset shape and must stay hollow.
pub fn svg(l: &Layer, id: usize, rectangular: bool) -> String {
    let mut out = String::new();
    for (class, target) in [
        ("pose", Target::Transform),
        ("shape", Target::Shape(rectangular)),
        ("border", Target::Border),
    ] {
        if target == Target::Border && !rectangular {
            continue;
        }
        let (declarations, rules) = generate(l, id, target);
        if !declarations.is_empty() {
            let _ = writeln!(out, ".m-{class}-{id} {{ {declarations} }}{rules}");
        }
    }
    if out.is_empty() {
        out
    } else {
        format!("<style>{out}</style>")
    }
}

fn generate(l: &Layer, id: usize, target: Target) -> (String, String) {
    let svg = target != Target::Css;
    let mut animations = vec![];
    let mut rules = String::new();
    let mut transform = false;
    let mut fixed = String::new();
    let tracks = match target {
        Target::Transform => 1..=4,
        Target::Css => 1..=8,
        _ => 5..=8,
    };
    let trim = matches!(target, Target::Shape(false) | Target::Border) && has_trim(l);
    if trim {
        let _ = writeln!(
            fixed,
            "--micron-start: {}; --micron-end: {}; stroke-dasharray: calc(max(0, var(--micron-end) - var(--micron-start)) * 1px) 100px; stroke-dashoffset: calc(-1px * var(--micron-start));",
            l.style.trim_start, l.style.trim_end
        );
    }
    for track in tracks.chain([18, 19].into_iter().filter(|_| trim)) {
        if target == Target::Border && track == 5 {
            continue;
        }
        if matches!(target,Target::Shape(rect) if !l.stroke || rect) && (track == 6 || track == 7) {
            continue;
        }
        if svg && track == 5 && (!l.filled || l.style.gradient != 0 || l.style.bitmap.is_some()) {
            continue;
        }
        if svg
            && track == 8
            && (l.kind == 7 || l.kind == 4 || !l.points.is_empty() || l.style.corners.is_some())
        {
            continue;
        }
        let source = channel(l, track);
        let keys: Vec<_> = l.style.keys.iter().filter(|k| k.track == source).collect();
        let (Some(first), Some(last)) = (keys.first(), keys.last()) else {
            continue;
        };
        let duration = last.ms - first.ms;
        transform |= track <= 3;
        if duration > 0 {
            let suffix = if target == Target::Border {
                "-border"
            } else {
                ""
            };
            let name = format!("micron-{id}-{track}{suffix}");
            animations.push(format!("{name} {duration}ms linear {}ms both", first.ms));
            let _ = writeln!(rules, "@keyframes {name} {{");
        }
        for k in &keys {
            let alpha = |a: i32| (a * 255 + 50) / 100;
            let prop = match track {
                1 => format!(
                    "translate: {}px {}px",
                    i64::from(k.x) - i64::from(l.x),
                    i64::from(k.y) - i64::from(l.y)
                ),
                2 => format!(
                    "scale: {} {}",
                    k.w as f64 / l.w.max(1) as f64,
                    k.h as f64 / l.h.max(1) as f64
                ),
                3 => format!("rotate: {}deg", i64::from(k.angle) - i64::from(l.angle)),
                4 => format!("opacity: {}", k.opacity as f32 / 100.),
                18 => format!("--micron-start: {}", k.trim_start),
                19 => format!("--micron-end: {}", k.trim_end),
                5 if svg || l.has_vector_path() => format!(
                    "fill: #{:06X}; fill-opacity: {}",
                    k.fill,
                    k.fill_alpha as f32 / 100.
                ),
                6 if svg || l.has_vector_path() => format!(
                    "stroke: #{:06X}; stroke-opacity: {}",
                    k.stroke_color,
                    k.stroke_alpha as f32 / 100.
                ),
                7 if target == Target::Border
                    && (l.kind == 7 || l.has_vector_path() || l.style.corners.is_some()) =>
                {
                    format!(
                        "stroke-width: {}px",
                        if l.style.stroke_position == 1 {
                            k.weight
                        } else {
                            2 * k.weight
                        }
                    )
                }
                7 if target == Target::Border => {
                    let d = (l.style.stroke_position as f64 - 1.) * k.weight as f64 / 2.;
                    format!(
                        "stroke-width: {}px; x: {}px; y: {}px; width: {}px; height: {}px",
                        k.weight,
                        -d,
                        -d,
                        (l.w as f64 + 2. * d).max(0.),
                        (l.h as f64 + 2. * d).max(0.)
                    )
                }
                7 if svg || l.has_vector_path() => format!("stroke-width: {}px", k.weight),
                8 if svg => {
                    let d = if target == Target::Border && k.radius > 0 {
                        (l.style.stroke_position as f64 - 1.) * f64::from(l.style.stroke_width())
                            / 2.
                    } else {
                        0.
                    };
                    format!("rx: {}px", (k.radius as f64 + d).max(0.))
                }
                5 => format!(
                    "{}: #{:06X}{:02X}",
                    if l.kind == 4 {
                        "color"
                    } else {
                        "background-color"
                    },
                    k.fill,
                    alpha(k.fill_alpha)
                ),
                6 => format!(
                    "border-color: #{:06X}{:02X}",
                    k.stroke_color,
                    alpha(k.stroke_alpha)
                ),
                7 => format!("border-width: {}px", k.weight),
                _ => format!("border-radius: {}px", k.radius),
            };
            if duration <= 0 {
                let _ = writeln!(fixed, "{prop};");
                continue;
            }
            let pct = (k.ms - first.ms) as f64 * 100. / duration as f64;
            let _ = writeln!(
                rules,
                "  {pct}% {{ {prop}; animation-timing-function: {}; }}",
                easing(k)
            );
        }
        if duration > 0 {
            rules.push_str("}\n");
        }
    }
    let mut declarations = fixed;
    if transform {
        let [x, y] = l.style.motion_origin;
        if svg {
            let [u, v] = pivot(l);
            let _ = writeln!(declarations, "transform-origin: {u}px {v}px;");
        } else {
            let _ = writeln!(declarations, "transform-origin: {x}% {y}%;");
        }
    }
    if !animations.is_empty() {
        let _ = writeln!(declarations, "animation: {};", animations.join(", "));
    }
    (declarations, rules)
}

// Bound each animation once, without sampling the entire document per frame.
// Interpolated channels stay within their key extrema. For rotation include the
// swept circle of the farthest corner, including an off-center transform origin.
#[derive(Clone, Copy)]
pub struct Envelope {
    pivot: [f64; 2],
    scale: [f64; 2],
    shift: [f64; 4],
    rotate: bool,
    stroke: f64,
}

fn pivot(l: &Layer) -> [f64; 2] {
    let [x, y] = l.style.motion_origin;
    [
        l.exact(0) + l.exact(2) * x as f64 / 100.,
        l.exact(1) + l.exact(3) * y as f64 / 100.,
    ]
}

impl Envelope {
    pub fn new(l: &Layer) -> Self {
        let mut e = Self {
            pivot: pivot(l),
            scale: [1.; 2],
            shift: [0.; 4],
            rotate: false,
            stroke: 0.,
        };
        let tracks = [channel(l, 1), channel(l, 2), channel(l, 3)];
        for k in &l.style.keys {
            if k.track == tracks[0] {
                let (x, y) = (k.x as f64 - l.x as f64, k.y as f64 - l.y as f64);
                e.shift[0] = e.shift[0].min(x);
                e.shift[1] = e.shift[1].min(y);
                e.shift[2] = e.shift[2].max(x);
                e.shift[3] = e.shift[3].max(y);
            }
            if k.track == tracks[1] {
                e.scale[0] = e.scale[0].max(k.w as f64 / l.w.max(1) as f64);
                e.scale[1] = e.scale[1].max(k.h as f64 / l.h.max(1) as f64);
            }
            if k.track == tracks[2] && k.angle != l.angle {
                e.rotate = true;
            }
            if k.track == 7 && l.stroke {
                let factor = if l.points.is_empty() && l.kind != 7 {
                    l.style.stroke_position as f64 / 2.
                } else {
                    0.5
                };
                e.stroke = e
                    .stroke
                    .max((k.weight as f64 - f64::from(l.style.stroke_width())) * factor);
            }
        }
        e
    }
    pub fn apply(&self, bounds: (f64, f64, f64, f64), own: bool) -> (f64, f64, f64, f64) {
        let [x, y] = self.pivot;
        let [sx, sy] = self.scale;
        let [dx, dy, right, bottom] = self.shift;
        let pad = if own { self.stroke } else { 0. };
        let (left, top, r, b) = bounds;
        let (mut x0, mut y0, mut x1, mut y1) =
            (left - x - pad, top - y - pad, r - x + pad, b - y + pad);
        if self.rotate {
            let radius = (x0.abs().max(x1.abs()) * sx).hypot(y0.abs().max(y1.abs()) * sy);
            (x0, y0, x1, y1) = (-radius, -radius, radius, radius);
        } else {
            x0 = x0.min(x0 * sx);
            y0 = y0.min(y0 * sy);
            x1 = x1.max(x1 * sx);
            y1 = y1.max(y1 * sy);
        }
        (x + x0 + dx, y + y0 + dy, x + x1 + right, y + y1 + bottom)
    }
}
