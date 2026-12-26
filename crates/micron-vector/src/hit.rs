//! Stroke picking in page coordinates, with a screen-space minimum tolerance.
use crate::{Layer, profiled_strokes};
// Limit each cubic to its segment envelope. Sharp reversals cannot overshoot
// the vector bounds, and the same handles are used for preview and export.
pub fn handles(points: &[(f32, f32)], i: usize) -> [f32; 4] {
    segment_handles(i, points.len(), |j| points[j])
}
pub fn segment_handles(i: usize, len: usize, get: impl Fn(usize) -> (f32, f32)) -> [f32; 4] {
    let a = get(i.saturating_sub(1));
    let b = get(i);
    let c = get(i + 1);
    let d = get((i + 2).min(len - 1));
    let axis = |a: f32, b: f32, c: f32, d: f32| {
        (
            (b + (c - a) / 6.).clamp(b.min(c), b.max(c)),
            (c - (d - b) / 6.).clamp(b.min(c), b.max(c)),
        )
    };
    let (x, u) = axis(a.0, b.0, c.0, d.0);
    let (y, v) = axis(a.1, b.1, c.1, d.1);
    [x, y, u, v]
}
pub(crate) fn local_point(l: &Layer, x: f64, y: f64) -> (f64, f64) {
    let (w, h) = (l.exact(2), l.exact(3));
    let (sin, cos) = (l.angle as f64).to_radians().sin_cos();
    let (dx, dy) = (x - l.exact(0) - w / 2., y - l.exact(1) - h / 2.);
    let x = w / 2. + (cos * dx + sin * dy) * if l.flip_x { -1. } else { 1. };
    let y = h / 2. + (cos * dy - sin * dx) * if l.flip_y { -1. } else { 1. };
    (x, y)
}

// The trim interval replaces the dash array, as in the SVG renderer. Skip
// complete periods before the query instead of expanding a long dashed line.
pub(crate) fn line_spans(
    l: &Layer,
    length: f64,
    low: f64,
    high: f64,
    mut visit: impl FnMut(f64, f64) -> bool,
) -> bool {
    let s = &l.style;
    if length <= 0. || high < 0. || low > length {
        return false;
    }
    if l.supports_trim() && (s.trim_start != 0 || s.trim_end != 100) {
        return s.trim_start < s.trim_end
            && visit(
                length * f64::from(s.trim_start) / 100.,
                length * f64::from(s.trim_end) / 100.,
            );
    }
    let Some(pattern) = s.stroke_dash.as_deref().filter(|p| Layer::valid_dash(p)) else {
        return visit(0., length);
    };
    let period = f64::from(pattern.iter().sum::<i32>());
    let mut start = (low.max(0.) / period).floor() * period;
    for &[dash, gap] in pattern.as_chunks::<2>().0.iter().cycle() {
        if start >= length || start > high {
            break;
        }
        let end = (start + f64::from(dash)).min(length);
        if end >= low && visit(start, end) {
            return true;
        }
        start = end + f64::from(gap);
    }
    false
}

fn straight_line(l: &Layer) -> bool {
    l.points.len() == 2
        && !l.closed_outline()
        && l.style.regions.is_empty()
        && l.style.width_profile == 0
        && !l.style.curves.as_ref().is_some_and(|c| c.contains_key(&0))
}

pub fn stroke_hit(l: &Layer, x: f64, y: f64, zoom: f32) -> bool {
    if l.supports_trim() && l.style.trim_start >= l.style.trim_end {
        return false;
    }
    let half = f64::from(l.style.stroke_width()) * 0.5;
    let tolerance = half.max(4. / zoom as f64);
    let (w, h) = (l.exact(2), l.exact(3));
    let world = [x, y];
    let (x, y) = local_point(l, x, y);
    if !l.has_vector_path() && matches!(l.kind, 2 | 7) {
        // Work in local coordinates so flips and rotation also move the chosen side.
        let edges = [y, w - x, h - y, x];
        let nearest = edges.into_iter().fold(f64::INFINITY, f64::min);
        if let Some(side) = l.style.stroke_side.checked_sub(1)
            && edges.get(side).is_some_and(|&v| v > nearest + 1e-9)
        {
            return false;
        }
        if crate::boolean::patterned(l) {
            return crate::boolean::patterned_hit(l, world, tolerance);
        }
        // Keep the minimum screen-space target centered on the painted band.
        let center = l.stroke_outset() - half;
        let contains = |offset: f64| {
            if nearest < -offset {
                return false;
            }
            if l.kind == 7 {
                let (a, b) = (w * 0.5 + offset, h * 0.5 + offset);
                return a > 0. && b > 0. && ((x - w * 0.5) / a).hypot((y - h * 0.5) / b) <= 1.;
            }
            let corner = usize::from(x > w * 0.5) + 2 * usize::from(y > h * 0.5);
            let r = f64::from(l.paint_radii()[corner]);
            let dx = (r - x.min(w - x)).max(0.);
            let dy = (r - y.min(h - y)).max(0.);
            dx.hypot(dy) <= (r + offset).max(0.)
        };
        return contains(center + tolerance) && !contains(center - tolerance - 1e-9);
    }
    if l.endpoint_shapes()
        .iter()
        .any(|poly| crate::inside(poly, (x as f32, y as f32)))
    {
        return true;
    }
    if straight_line(l) {
        let [a, b] = [l.points[0], l.points[1]].map(|(u, v)| (f64::from(u) * w, f64::from(v) * h));
        let (dx, dy) = (b.0 - a.0, b.1 - a.1);
        let len = dx.hypot(dy);
        if len > 0. {
            let (u, v) = ((x - a.0) / len, (y - a.1) / len);
            let along = u * dx + v * dy;
            let across = (u * dy - v * dx).abs();
            if across > tolerance {
                return false;
            }
            return line_spans(
                l,
                len,
                along - tolerance,
                along + tolerance,
                |start, end| {
                    let past = (start - along).max(along - end).max(0.);
                    match l.style.cap {
                        1 => past.hypot(across) <= tolerance,
                        2 => past <= tolerance,
                        _ => past <= 1e-9,
                    }
                },
            );
        }
    }
    if crate::boolean::patterned(l) {
        return crate::boolean::patterned_hit(l, world, tolerance);
    }
    if l.style.regions.is_empty()
        && let Some(mut paths) = profiled_strokes(l)
    {
        let local = |[u, v]: [f64; 2]| (u * w / l.w as f64 - x, v * h / l.h as f64 - y);
        return paths.any(|path| {
            let mut prev = local(path[path.len() - 1]);
            let mut inside = false;
            for p in path {
                let next = local(p);
                if distance(prev, next) <= 4. / zoom as f64 {
                    return true;
                }
                if (prev.1 > 0.) != (next.1 > 0.)
                    && prev.0 - prev.1 * (next.0 - prev.0) / (next.1 - prev.1) > 0.
                {
                    inside = !inside;
                }
                prev = next;
            }
            inside
        });
    }
    let shift = l.stroke_outset() - half;
    let reach = tolerance + shift.max(0.);
    if x < -reach || x > w + reach || y < -reach || y > h + reach {
        return false;
    }
    // The same contour bounds a solid on one side and empty space on the
    // other. Use the whole path's parity so holes reverse the painted side.
    let tolerance = if shift == 0. {
        tolerance
    } else if crate::boolean::path_contains(l, [x / w, y / h]) {
        tolerance - shift
    } else {
        tolerance + shift
    }
    .max(1e-9);
    if let Some(paths) = &l.style.contours {
        let local = |[u, v]: [f64; 2]| (u * w - x, v * h - y);
        return paths.iter().any(|ring| {
            ring.windows(2)
                .any(|p| distance(local(p[0]), local(p[1])) <= tolerance)
                || (ring.len() > 1
                    && l.contour_closed(ring)
                    && distance(local(ring[0]), local(ring[ring.len() - 1])) <= tolerance)
        });
    }
    let scale = |(u, v): (f32, f32)| (u as f64 * w - x, v as f64 * h - y);
    l.style
        .regions
        .iter()
        .any(|&(a, b, _)| match (l.points.get(a), l.points.get(b)) {
            (Some(&u), Some(&v)) => distance(scale(u), scale(v)) <= tolerance,
            _ => false,
        })
        || crate::path::subpaths(l, 0..l.points.len()).any(|path| {
            if l.closed_outline() && distance(scale(path.last()), scale(path.first())) <= tolerance
            {
                return true;
            }
            path.segments().any(|(start, end, curve)| {
                let (a, d) = (scale(start), scale(end));
                if let Some(&[u, v, r, s]) = curve {
                    cubic_hit([a, scale((u, v)), scale((r, s)), d], tolerance, 10)
                } else {
                    distance(a, d) <= tolerance
                }
            })
        })
}
type Point2 = (f64, f64);
fn distance((x, y): Point2, (u, v): Point2) -> f64 {
    let (dx, dy) = (u - x, v - y);
    let t = (-(x * dx + y * dy) / (dx * dx + dy * dy).max(f64::EPSILON)).clamp(0., 1.);
    (x + t * dx).hypot(y + t * dy)
}
// The pointer is the origin. Prune by the control hull before subdividing;
// straight segments and distant curves require no allocation or tessellation.
fn cubic_hit(points: [Point2; 4], tol: f64, depth: u8) -> bool {
    if points.iter().all(|p| p.0 > tol)
        || points.iter().all(|p| p.0 < -tol)
        || points.iter().all(|p| p.1 > tol)
        || points.iter().all(|p| p.1 < -tol)
    {
        return false;
    }
    let [a, b, c, d] = points;
    let deviation = |p: Point2| distance((a.0 - p.0, a.1 - p.1), (d.0 - p.0, d.1 - p.1));
    if depth == 0 || (deviation(b) <= tol * 0.05 && deviation(c) <= tol * 0.05) {
        return distance(a, d) <= tol;
    }
    let mid = |p: Point2, q: Point2| ((p.0 + q.0) * 0.5, (p.1 + q.1) * 0.5);
    let (ab, bc, cd) = (mid(a, b), mid(b, c), mid(c, d));
    let (left, right) = (mid(ab, bc), mid(bc, cd));
    let center = mid(left, right);
    cubic_hit([a, ab, left, center], tol, depth - 1)
        || cubic_hit([center, right, cd, d], tol, depth - 1)
}
#[test]
fn sample_thin_strokes_without_picking_their_empty_bounds() {
    let mut line = Layer::new("Ink", 0);
    line.w = 200;
    line.h = 100;
    line.style.weight = 1;
    line.points = vec![(0., 0.), (1., 1.)];
    assert!(stroke_hit(&line, 100., 51., 1.));
    assert!(!stroke_hit(&line, 100., 65., 1.));
    assert!(stroke_hit(&line, 100., 65., 0.25));
    let points = [(0., 0.), (0.3, 1.), (0.5, 0.), (1., 1.)];
    for i in 0..points.len() - 1 {
        assert!(handles(&points, i).iter().all(|v| (0.0..=1.0).contains(v)));
    }
}

#[test]
fn sample_transformed_cubic_not_its_chord() {
    let mut line = Layer::new("Curve", 0);
    line.w = 200;
    line.h = 100;
    line.style.weight = 1;
    line.points = vec![(0., 0.), (1., 0.)];
    line.style.curves = Some([(0, [0., 1., 1., 1.])].into_iter().collect());
    assert!(stroke_hit(&line, 100., 75., 1.));
    assert!(!stroke_hit(&line, 100., 0., 1.));
    line.angle = 90;
    line.flip_y = true;
    assert!(stroke_hit(&line, 125., 50., 1.));
    assert!(!stroke_hit(&line, 75., 50., 1.));
}

#[test]
fn tapered_hit_follows_visible_width() {
    let mut l = Layer::new("Path", 0);
    l.w = 200;
    l.h = 40;
    l.filled = false;
    l.stroke = true;
    l.style.weight = 30;
    l.points = vec![(0., 0.5), (1., 0.5)];
    l.style.width_profile = 1;
    assert!(stroke_hit(&l, 10., 31., 1.));
    assert!(!stroke_hit(&l, 190., 31., 1.));
    l.style.width_reversed = true;
    assert!(stroke_hit(&l, 190., 31., 1.));
    l.style.width_profile = 6;
    l.style.width_points = [(5000, 400)].into();
    assert!(stroke_hit(&l, 100., 75., 1.));
    assert!(!stroke_hit(&l, 100., 90., 1.));
}

#[test]
fn open_contours_do_not_hit_a_phantom_diagonal() {
    let mut l = Layer::new("Path", 0);
    l.kind = 3;
    l.x = 0;
    l.y = 0;
    l.w = 100;
    l.h = 100;
    l.filled = false;
    l.stroke = true;
    l.style.explicit_contours = true;
    l.style.contours = Some(vec![
        vec![[0., 0.], [1., 0.], [1., 1.]],
        vec![[0., 0.8], [0.1, 0.8]],
    ]);
    assert!(!stroke_hit(&l, 50., 50., 1.));
    assert!(stroke_hit(&l, 5., 80., 1.));
}

#[test]
fn primitive_stroke_follows_alignment_and_rounded_corners() {
    let mut l = Layer::new("border", 0);
    l.kind = 2;
    l.w = 120;
    l.h = 80;
    l.stroke = true;
    l.filled = false;
    l.style.weight = 12;
    l.style.corners = Some([30, 0, 0, 0]);
    assert!(!stroke_hit(&l, 1., 1., 2.));
    assert!(stroke_hit(&l, 119., 1., 2.));
    assert!(stroke_hit(&l, 10., 10., 2.));
    for (position, low, high) in [(0, 0., 12.), (1, -6., 6.), (2, -12., 0.)] {
        l.style.stroke_position = position;
        for y in [low, high] {
            assert!(stroke_hit(&l, 60., y, 2.));
        }
        assert!(!stroke_hit(&l, 60., low - 0.1, 2.));
        assert!(!stroke_hit(&l, 60., high + 0.1, 2.));
    }
    l.style.stroke_side = 1;
    l.flip_y = true;
    assert!(stroke_hit(&l, 60., 86., 2.));
    assert!(!stroke_hit(&l, 60., -6., 2.));
}

#[test]
fn aligned_stroke_respects_holes_and_unpainted_side() {
    let mut l = Layer::new("Cutout", 0);
    l.kind = 3;
    l.w = 100;
    l.h = 100;
    l.filled = false;
    l.stroke = true;
    l.style.weight = 12;
    l.style.contours = Some(vec![
        vec![[0., 0.], [1., 0.], [1., 1.], [0., 1.]],
        vec![[0.3, 0.3], [0.7, 0.3], [0.7, 0.7], [0.3, 0.7]],
    ]);
    for (position, expected) in [
        (0, [false, true, true, false]),
        (1, [false, false, false, false]),
        (2, [true, false, false, true]),
    ] {
        l.style.stroke_position = position;
        assert_eq!(
            [-9., 9., 21., 39.].map(|y| stroke_hit(&l, 50., y, 2.)),
            expected
        );
        assert!(!stroke_hit(&l, 50., 50., 2.));
    }
}

#[test]
fn aligned_stroke_follows_rotated_flipped_path() {
    let mut l = Layer::new("Triangle", 0);
    l.kind = 3;
    l.w = 100;
    l.h = 100;
    l.filled = false;
    l.stroke = true;
    l.style.weight = 12;
    l.style.stroke_position = 2;
    l.points = vec![(0., 0.), (1., 0.), (0., 1.), (0., 0.)];
    l.angle = 90;
    l.flip_y = true;
    assert!(stroke_hit(&l, -10., 50., 2.));
    assert!(!stroke_hit(&l, 4., 50., 2.));
    assert!(stroke_hit(&l, 55., 55., 2.));
}

#[test]
fn aligned_stroke_on_long_closed_path() {
    let mut l = Layer::new("Long path", 0);
    l.kind = 3;
    l.w = 100;
    l.h = 100;
    l.filled = false;
    l.stroke = true;
    l.style.weight = 12;
    l.points = (0..=1024).map(|n| (n as f32 / 1024., 0.)).collect();
    l.points.extend([(1., 1.), (0., 1.), (0., 0.)]);
    assert!(stroke_hit(&l, 50., 10., 2.));
    assert!(!stroke_hit(&l, 50., -2., 2.));
}
