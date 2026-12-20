use crate::Layer;
use std::f64::consts::{FRAC_PI_2, TAU};

type Point = [f64; 2];
pub fn centerline(l: &Layer) -> Vec<Point> {
    let (w, h) = (l.w as f64, l.h as f64);
    let mut pts = Vec::new();
    if !l.points.is_empty() {
        return crate::path::subpaths(l, 0..l.points.len())
            .next()
            .map(|path| sample_path(l, path))
            .unwrap_or_default();
    } else if l.kind == 7 {
        for j in 0..128 {
            let (sin, cos) = (j as f64 * TAU / 128.).sin_cos();
            pts.push([(1. + cos) * w / 2., (1. + sin) * h / 2.]);
        }
    } else {
        let [a, b, c, d] = l.radii().map(f64::from);
        let mut last = [a, 0.];
        pts.push(last);
        for (k, (x, y, r)) in [(w - b, b, b), (w - d, h - d, d), (c, h - c, c), (a, a, a)]
            .into_iter()
            .enumerate()
        {
            let at = |j: usize| {
                let (sin, cos) = ((k as f64 - 1. + j as f64 / 16.) * FRAC_PI_2).sin_cos();
                [x + r * cos, y + r * sin]
            };
            let to = at(0);
            for j in 1..=32 {
                let t = j as f64 / 32.;
                pts.push([
                    last[0] + (to[0] - last[0]) * t,
                    last[1] + (to[1] - last[1]) * t,
                ]);
            }
            if r > 0. {
                pts.extend((1..=16).map(at));
            }
            last = at(16);
        }
    }
    pts.dedup_by(|a, b| distance(*a, *b) < 1e-6);
    pts
}

fn sample_path(l: &Layer, path: crate::path::Subpath<'_>) -> Vec<Point> {
    let (w, h) = (l.w as f64, l.h as f64);
    let mut pts = Vec::new();
    let mut add = |x: f32, y: f32| pts.push([x as f64 * w, y as f64 * h]);
    let first = path.first();
    add(first.0, first.1);
    for ((x, y), (u, v), curve) in path.segments() {
        let steps = if l.points.len() > 8192 {
            1
        } else if curve.is_some() || l.points.len() < 32 {
            (8192 / l.points.len()).min(32)
        } else {
            1
        };
        for j in 1..=steps {
            let t = j as f32 / steps as f32;
            let (px, py) = crate::geometry::interpolate((x, y), (u, v), curve, t);
            add(px, py);
        }
    }

    if l.closed_outline() {
        let from = *pts.last().unwrap();
        let to = pts[0];
        for j in 1..=32 {
            let t = j as f64 / 32.;
            pts.push([
                from[0] + (to[0] - from[0]) * t,
                from[1] + (to[1] - from[1]) * t,
            ]);
        }
    }

    pts.dedup_by(|a, b| distance(*a, *b) < 1e-6);
    pts
}

fn distance(a: Point, b: Point) -> f64 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}
fn normal(a: Point, b: Point) -> Point {
    let len = distance(a, b);
    [(a[1] - b[1]) / len, (b[0] - a[0]) / len]
}

// Build both edges in local coordinates. The shared seam retains both endpoint
// widths on closed shapes, including asymmetric presets.
pub fn profiled_stroke(l: &Layer) -> Option<Vec<Point>> {
    if !l.stroke || !l.supports_profile() || l.style.width_profile == 0 {
        return None;
    }
    profile(l, centerline(l), false)
}

/// Keep the inner and outer outlines independent, with the same width stops.
pub fn profiled_strokes(l: &Layer) -> Option<impl Iterator<Item = Vec<Point>> + '_> {
    let first = profiled_stroke(l)?;
    let rest = crate::path::subpaths(l, 0..l.points.len())
        .skip(1)
        .filter_map(move |path| profile(l, sample_path(l, path), true));
    Some(std::iter::once(first).chain(rest))
}

fn profile(l: &Layer, mut pts: Vec<Point>, hole: bool) -> Option<Vec<Point>> {
    let closed = l.closed_outline();
    if pts.len() < 2 {
        return None;
    }
    if closed {
        if distance(pts[0], *pts.last()?) < 1e-6 {
            pts.pop();
        }
        if pts.len() < 3 {
            return None;
        }
        pts.push(pts[0]);
    }
    let total: f64 = pts.windows(2).map(|p| distance(p[0], p[1])).sum();
    // Sample every explicit width stop, even on a long straight segment.
    if l.style.width_profile == 6 && !l.style.width_points.is_empty() {
        let mut stops: Vec<_> = l
            .style
            .width_points
            .keys()
            .map(|&k| if l.style.width_reversed { 10000 - k } else { k })
            .collect();
        stops.sort_unstable();
        let mut stops = stops
            .into_iter()
            .map(|k| total * k as f64 / 10000.)
            .peekable();
        let mut sampled = vec![pts[0]];
        let mut start = 0.;
        for pair in pts.windows(2) {
            let [a, b] = [pair[0], pair[1]];
            let len = distance(a, b);
            while let Some(&s) = stops.peek().filter(|&&s| s <= start + len) {
                stops.next();
                if s > start + 1e-6 && s < start + len - 1e-6 {
                    let t = (s - start) / len;
                    sampled.push([a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]);
                }
            }
            sampled.push(b);
            start += len;
        }
        pts = sampled;
    }
    // Winding changes the inward normal, but must not flip stroke alignment.
    let inside = if closed {
        let area = pts
            .windows(2)
            .map(|p| p[0][0] * p[1][1] - p[1][0] * p[0][1])
            .sum::<f64>();
        let fraction = l.style.stroke_position as f64 * 0.5;
        if (area < 0.) != hole {
            fraction
        } else {
            1. - fraction
        }
    } else {
        0.5
    };
    let mut length = 0.;
    let mut edges = [Vec::with_capacity(pts.len()), Vec::with_capacity(pts.len())];
    for (i, &p) in pts.iter().enumerate() {
        if i > 0 {
            length += distance(pts[i - 1], p);
        }
        let prev = if i > 0 {
            normal(pts[i - 1], p)
        } else if closed {
            normal(pts[pts.len() - 2], p)
        } else {
            normal(p, pts[1])
        };
        let next = if i + 1 < pts.len() {
            normal(p, pts[i + 1])
        } else if closed {
            normal(p, pts[1])
        } else {
            prev
        };
        let dot = (prev[0] * next[0] + prev[1] * next[1]).clamp(-1., 1.);
        let turn = prev[0] * next[1] - prev[1] * next[0];
        let width = f64::from(l.style.stroke_width()) * l.style.width_at(length / total);
        for (edge, factor) in edges.iter_mut().zip([inside, inside - 1.]) {
            let d = width * factor;
            let mut push = |x: f64, y: f64| edge.push([p[0] + d * x, p[1] + d * y]);
            if dot < -0.875 || (turn * d < 0. && dot < 0.999 && l.style.stroke_join != 1) {
                let steps = if l.style.stroke_join == 0 { 8 } else { 1 };
                let angle = prev[1].atan2(prev[0]);
                for j in 0..=steps {
                    let (y, x) = (angle + turn.atan2(dot) * j as f64 / steps as f64).sin_cos();
                    push(x, y);
                }
            } else {
                push(
                    (prev[0] + next[0]) / (1. + dot),
                    (prev[1] + next[1]) / (1. + dot),
                );
            }
        }
    }
    let [mut a, b] = edges;
    a.extend(b.into_iter().rev());
    Some(a)
}
