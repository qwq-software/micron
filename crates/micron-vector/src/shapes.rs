//! Parametric primitives materialize ordinary editable paths for export and hit testing.
use crate::{Layer, Point};
use std::f32::consts::{PI, TAU};

pub fn line_weight(kind: usize) -> i32 {
    if kind == 14 { 2 } else { 1 }
}
pub fn line_style(l: &mut Layer) {
    l.style.weight = line_weight(l.kind);
    l.style.stroke_position = usize::from(l.kind != 14);
    l.style.endpoints = Some([0, if l.kind == 14 { 3 } else { 0 }]);
}
pub fn length(l: &Layer) -> Option<f64> {
    if !matches!(l.kind, 9 | 14) || l.points.len() != 2 || l.style.curves.is_some() {
        return None;
    }
    let (a, b) = (l.points[0], l.points[1]);
    Some(((a.0 - b.0) as f64 * l.exact(2)).hypot((a.1 - b.1) as f64 * l.exact(3)))
}

/// Inspector angles are counterclockwise. Store the fractional direction in
/// the endpoints because the layer rotation is shared with integer keyframes.
pub fn bearing(l: &Layer) -> f64 {
    let [a, b] = l.points.as_slice() else {
        return 0.;
    };
    let dx = (b.0 - a.0) as f64 * l.exact(2) * if l.flip_x { -1. } else { 1. };
    let dy = (b.1 - a.1) as f64 * l.exact(3) * if l.flip_y { -1. } else { 1. };
    let angle = (-dy).atan2(dx).to_degrees() - l.angle as f64;
    (angle + 180.).rem_euclid(360.) - 180.
}

pub fn rotate_line(l: &mut Layer, degrees: f64) {
    if let Some(len) = length(l)
        && degrees.is_finite()
    {
        set_segment(l, len, degrees, false);
    }
}
pub fn resize_line(l: &mut Layer, len: f64) {
    if length(l).is_some() && (1. ..=1_000_000.).contains(&len) {
        set_segment(l, len, bearing(l), true);
    }
}

fn set_segment(l: &mut Layer, len: f64, degrees: f64, keep_start: bool) {
    let (sin, cos) = (-(degrees % 360. + l.angle as f64)).to_radians().sin_cos();
    let dx = len * cos * if l.flip_x { -1. } else { 1. };
    let dy = len * sin * if l.flip_y { -1. } else { 1. };
    // The document requires positive dimensions even for horizontal lines.
    let span = |d: f64| (d.abs() * 1000.).ceil().max(1000.) / 1000.;
    let (w, h) = (span(dx), span(dy));
    let mut x = l.exact(0) + l.exact(2) / 2.;
    let mut y = l.exact(1) + l.exact(3) / 2.;
    if keep_start {
        let (sx, sy) = crate::screen(l, l.points[0], 1.);
        x = l.exact(0) + sx as f64 + len * degrees.to_radians().cos() / 2.;
        y = l.exact(1) + sy as f64 - len * degrees.to_radians().sin() / 2.;
    }
    let (x, y) = (x - w / 2., y - h / 2.);
    [l.x, l.y, l.w, l.h] = [x, y, w, h].map(|n| n.round() as i32);
    for (axis, n) in [x, y, w, h].into_iter().enumerate() {
        l.set_fraction(axis, n);
    }
    let endpoint = |t: f64| ((0.5 + t * dx / w) as f32, (0.5 + t * dy / h) as f32);
    l.points[0] = endpoint(-0.5);
    l.points[1] = endpoint(0.5);
}

pub fn radial(l: &mut Layer, count: i32, ratio: i32, radius: i32) {
    let star = l.kind == 12;
    let count = count.clamp(3, if star { 60 } else { 100 });
    let ratio = ratio.clamp(1, 1000);
    l.style.radial = Some([count, ratio]);
    let n = count as usize * if star { 2 } else { 1 };
    let (w, h) = (l.exact(2).max(1.) as f32, l.exact(3).max(1.) as f32);
    let pts: Vec<_> = (0..n)
        .map(|i| {
            let (s, c) = (TAU * i as f32 / n as f32).sin_cos();
            let r = if star && i % 2 == 1 {
                ratio as f32 / 2000.
            } else {
                0.5
            };
            ((0.5 + s * r) * w, (0.5 - c * r) * h)
        })
        .collect();
    l.points.clear();
    l.style.curves = None;
    let norm = |(x, y): Point| ((x / w).clamp(0., 1.), (y / h).clamp(0., 1.));
    // Tangent distances are measured in pixels, even in non-square bounds.
    let mut max_r = w.min(h) * 0.5;
    let mut corners = Vec::new();
    for (i, &(x, y)) in pts.iter().enumerate() {
        let unit = |(a, b): Point| {
            let len = (a - x).hypot(b - y).max(1e-6);
            ((a - x) / len, (b - y) / len, len)
        };
        let u = unit(pts[(i + n - 1) % n]);
        let v = unit(pts[(i + 1) % n]);
        let half = (u.0 * v.0 + u.1 * v.1).clamp(-1., 1.).acos() * 0.5;
        let d = 1. / half.tan().max(1e-6);
        corners.push((u, v, d, 4. / 3. * ((PI - 2. * half) / 4.).tan()));
    }
    for i in 0..n {
        max_r = max_r.min(corners[i].1.2 / (corners[i].2 + corners[(i + 1) % n].2));
    }
    l.radius = radius.clamp(0, max_r.floor() as i32);
    if l.radius == 0 {
        l.points.extend(pts.into_iter().map(norm));
        return;
    }
    let r = l.radius as f32;
    let mut curves = std::collections::BTreeMap::new();
    for ((x, y), (u, v, d, k)) in pts.into_iter().zip(corners) {
        let at = |a: (f32, f32, f32), t: f32| norm((x + a.0 * t * r, y + a.1 * t * r));
        let (a, b) = (at(u, d - k), at(v, d - k));
        curves.insert(l.points.len(), [a.0, a.1, b.0, b.1]);
        l.points.extend([at(u, d), at(v, d)]);
    }
    l.style.curves = Some(curves);
}

pub fn arc(l: &mut Layer, start: i32, sweep: i32, inner: i32) {
    let (start, sweep, inner) = (
        start.rem_euclid(360),
        sweep.clamp(-100, 100),
        inner.clamp(0, 100),
    );
    l.points.clear();
    l.style.curves = None;
    l.style.arc = None;
    if sweep.abs() == 100 && inner == 0 && start == 0 && sweep > 0 {
        return;
    }
    l.style.arc = Some([start, sweep, inner]);
    let a = (start as f32).to_radians();
    let b = a + TAU * sweep as f32 / 100.;
    let mut curves = std::collections::BTreeMap::new();
    let mut ring = |from: f32, to: f32, r: f32| {
        let at = |t: f32, k: f32| {
            let (s, c) = t.sin_cos();
            (
                (0.5 + r * (c - k * s)).clamp(0., 1.),
                (0.5 + r * (s + k * c)).clamp(0., 1.),
            )
        };
        let mut t = from;
        l.points.push(at(t, 0.));
        // Split at extrema to keep control points inside normalized coordinates.
        for _ in 0..6 {
            if (to - t).abs() < 1e-6 {
                break;
            }
            let q = PI / 2.;
            let end = if to > t {
                ((t / q + 1e-5).floor() + 1.) * q
            } else {
                ((t / q - 1e-5).ceil() - 1.) * q
            }
            .clamp(from.min(to), from.max(to));
            let k = 4. / 3. * ((end - t) / 4.).tan();
            let (u, v) = (at(t, k), at(end, -k));
            curves.insert(l.points.len() - 1, [u.0, u.1, v.0, v.1]);
            l.points.push(at(end, 0.));
            t = end;
        }
    };
    ring(a, b, 0.5);
    if inner > 0 {
        ring(b, a, inner as f32 / 200.)
    } else if sweep.abs() != 100 {
        l.points.push((0.5, 0.5));
    }
    if l.points.last() != l.points.first() {
        let first = l.points[0];
        l.points.push(first);
    }
    if !curves.is_empty() {
        l.style.curves = Some(curves)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn tangent_shapes_survive_as_editable_paths() {
        let mut l = Layer::new("Shape", 0);
        l.w = 6339;
        l.h = 6339;
        l.kind = 12;
        radial(&mut l, 5, 382, 462);
        assert_eq!(l.radius, 462);
        assert_eq!(l.style.curves.as_ref().unwrap().len(), 10);
        let path = crate::path_copy(l.clone()).unwrap();
        assert_eq!(path.kind, 3);
        assert!(path.style.radial.is_none());
        assert_eq!(path.style.curves, l.style.curves);
        radial(&mut l, 61, 382, 0);
        assert_eq!(l.points.len(), 120);
        l.kind = 13;
        radial(&mut l, 3, 382, 0);
        assert_eq!(l.points.len(), 3);
        assert!((l.points[1].1 - 0.75).abs() < 1e-5);
    }
    #[test]
    fn arcs_split_at_extrema_and_return_to_native_ellipse() {
        let mut l = Layer::new("Ellipse", 0);
        l.kind = 7;
        for sweep in [-100, -73, 20, 100] {
            arc(&mut l, 335, sweep, 35);
            assert_eq!(l.points.first(), l.points.last());
            assert!(
                l.style
                    .curves
                    .as_ref()
                    .unwrap()
                    .values()
                    .flatten()
                    .all(|v| (0. ..=1.).contains(v))
            );
        }
        arc(&mut l, 0, 100, 0);
        assert!(l.points.is_empty() && l.style.curves.is_none() && l.style.arc.is_none());
    }
    #[test]
    fn markers_do_not_change_shaft_length() {
        let mut l = Layer::new("Arrow", 0);
        l.kind = 14;
        l.w = 160;
        l.h = 120;
        l.stroke = true;
        l.filled = false;
        l.points = vec![(0., 0.), (1., 1.)];
        line_style(&mut l);
        assert_eq!(l.style.endpoints, Some([0, 3]));
        for n in 0..8 {
            l.style.endpoints = Some([n, 7]);
            assert_eq!(l.endpoint_shapes().len(), if n == 0 { 1 } else { 2 });
            assert_eq!(length(&l), Some(200.));
        }
    }
}
