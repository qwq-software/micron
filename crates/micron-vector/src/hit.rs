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
pub fn stroke_hit(l: &Layer, x: f64, y: f64, zoom: f32) -> bool {
    let tolerance = (f64::from(l.style.stroke_width()) * 0.5).max(4. / zoom as f64);
    let (w, h) = (l.exact(2), l.exact(3));
    let (sin, cos) = (l.angle as f64).to_radians().sin_cos();
    let (dx, dy) = (x - l.exact(0) - w / 2., y - l.exact(1) - h / 2.);
    let x = w / 2. + (cos * dx + sin * dy) * if l.flip_x { -1. } else { 1. };
    let y = h / 2. + (cos * dy - sin * dx) * if l.flip_y { -1. } else { 1. };
    if l.endpoint_shapes()
        .iter()
        .any(|poly| crate::inside(poly, (x as f32, y as f32)))
    {
        return true;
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
    if x < -tolerance || x > w + tolerance || y < -tolerance || y > h + tolerance {
        return false;
    }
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
