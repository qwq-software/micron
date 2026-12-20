use crate::{Layer, Point, compound};
pub fn closed(p: &[Point]) -> bool {
    p.len() > 2 && p.first() == p.last()
}
pub fn screen(l: &Layer, (x, y): Point, z: f32) -> Point {
    let (w, h) = (l.exact(2) as f32 * z, l.exact(3) as f32 * z);
    let u = (if l.flip_x { 0.5 - x } else { x - 0.5 }) * w;
    let v = (if l.flip_y { 0.5 - y } else { y - 0.5 }) * h;
    let (s, c) = (l.angle as f32).to_radians().sin_cos();
    (w * 0.5 + c * u - s * v, h * 0.5 + s * u + c * v)
}
/// Pull a cubic at parameter t, or set a mirrored tangent at a vertex (None).
/// Calculate against the gesture's original path so reboxing cannot accumulate drift.
pub fn pull_curve(source: &Layer, n: usize, t: Option<f32>, (dx, dy): Point) -> Option<Layer> {
    if source.locked
        || source.instance
        || compound::multiple(source)
        || !dx.is_finite()
        || !dy.is_finite()
    {
        return None;
    }
    let mut l = path_copy(source.clone())?;
    let (s, c) = (l.angle as f32).to_radians().sin_cos();
    let x = (c * dx + s * dy) / l.exact(2).max(0.001) as f32 * if l.flip_x { -1. } else { 1. };
    let y = (c * dy - s * dx) / l.exact(3).max(0.001) as f32 * if l.flip_y { -1. } else { 1. };
    let &(a, b) = l.points.get(n)?;
    let data = &mut *l;
    let map = data.style.curves.get_or_insert_with(Default::default);
    if let Some(t) = t {
        let &(u, v) = data.points.get(n + 1)?;
        // Moving both controls by the same amount displaces B(t) by 3t(1-t) times that amount.
        let t = t.clamp(0.05, 0.95);
        let weight = 3. * t * (1. - t);
        let controls = map.entry(n).or_insert([
            a + (u - a) / 3.,
            b + (v - b) / 3.,
            u - (u - a) / 3.,
            v - (v - b) / 3.,
        ]);
        for p in controls.as_chunks_mut::<2>().0 {
            p[0] += x / weight;
            p[1] += y / weight;
        }
    } else {
        if let Some(&(u, v)) = data.points.get(n + 1) {
            let p = map.entry(n).or_insert([a, b, u, v]);
            p[0] = a + x;
            p[1] = b + y;
        }
        if let Some(prev) = n
            .checked_sub(1)
            .or_else(|| closed(&data.points).then(|| data.points.len() - 2))
        {
            let (u, v) = data.points[prev];
            let p = map.entry(prev).or_insert([u, v, a, b]);
            p[2] = a - x;
            p[3] = b - y;
        }
    }
    if matches!(l.kind, 9 | 14) {
        l.kind = 3;
    }
    rebox(&mut l)?;
    (l.w <= 100000 && l.h <= 100000).then_some(l)
}

pub fn moved(l: &Layer, ids: &[usize], dx: f32, dy: f32) -> Option<Layer> {
    if compound::multiple(l) {
        return compound::edit(l, ids, Some((dx, dy)));
    }
    translate_nodes(l, |n| ids.contains(&n).then_some((dx, dy)))
}

// Rebox only once. Reboxing after each point changes the coordinate system
// underneath subsequent points, especially on rotated and flipped paths.
pub fn translate_nodes(l: &Layer, delta: impl Fn(usize) -> Option<Point>) -> Option<Layer> {
    if compound::multiple(l) {
        return compound::translate_nodes(l, delta);
    }
    let mut result = path_copy(l.clone())?;
    let mut points = std::mem::take(&mut result.points);
    let last = points.len() - 1;
    let looped = closed(&points);
    let mut changed = false;
    for (n, p) in points.iter_mut().enumerate() {
        let Some((dx, dy)) = delta(if looped && n == last { 0 } else { n }) else {
            continue;
        };
        if !dx.is_finite() || !dy.is_finite() {
            return None;
        }
        let (s, c) = (l.angle as f32).to_radians().sin_cos();
        let x = (c * dx + s * dy) / l.exact(2).max(0.001) as f32 * if l.flip_x { -1. } else { 1. };
        let y = (c * dy - s * dx) / l.exact(3).max(0.001) as f32 * if l.flip_y { -1. } else { 1. };

        let next = (p.0 + x, p.1 + y);
        if next == *p {
            continue;
        }
        changed = true;
        if let Some(curves) = result.style.curves.as_mut() {
            for (seg, k) in [(n, 0), (n.wrapping_sub(1), 2)] {
                if let Some(a) = curves.get_mut(&seg) {
                    a[k] += x;
                    a[k + 1] += y;
                }
            }
        }
        *p = next;
    }
    if !changed {
        return None;
    }
    result.points = points;
    rebox(&mut result)?;
    Some(result)
}
// Keep normalized coordinates serializable while retaining the world position
// of every stationary anchor, including on rotated or mirrored layers.
pub(crate) fn rebox(l: &mut Layer) -> Option<()> {
    let (w, h) = (l.exact(2) as f32, l.exact(3) as f32);
    let (mut left, mut top, mut right, mut bottom) = (
        f32::INFINITY,
        f32::INFINITY,
        f32::NEG_INFINITY,
        f32::NEG_INFINITY,
    );
    let mut extend = |x: f32, y: f32| {
        left = left.min(x);
        right = right.max(x);
        top = top.min(y);
        bottom = bottom.max(y)
    };
    for &(x, y) in &l.points {
        extend(x, y)
    }
    for &[a, b, c, d] in l.style.curves.iter().flat_map(|m| m.values()) {
        extend(a, b);
        extend(c, d)
    }
    let nw = ((right - left) * w).max(1.);
    let nh = ((bottom - top) * h).max(1.);
    if !nw.is_finite() || !nh.is_finite() || nw > 1_000_000. || nh > 1_000_000. {
        return None;
    }
    let (cx, cy) = screen(l, (left + nw / (2. * w), top + nh / (2. * h)), 1.);
    l.translate_precise((cx - nw / 2.) as f64, (cy - nh / 2.) as f64);
    l.w = nw.round() as i32;
    l.h = nh.round() as i32;
    l.set_fraction(2, nw as f64);
    l.set_fraction(3, nh as f64);
    let norm = |x: f32, y: f32| {
        (
            ((x - left) * w / nw).clamp(0., 1.),
            ((y - top) * h / nh).clamp(0., 1.),
        )
    };
    for p in &mut l.points {
        *p = norm(p.0, p.1)
    }
    for a in l.style.curves.iter_mut().flat_map(|m| m.values_mut()) {
        (a[0], a[1]) = norm(a[0], a[1]);
        (a[2], a[3]) = norm(a[2], a[3]);
    }
    for (p, _) in &mut l.style.face_fills {
        let (x, y) = norm(p[0] as f32, p[1] as f32);
        *p = [x as f64, y as f64];
    }
    Some(())
}

#[test]
fn pull_preserves_world_endpoints_and_tracks_cursor() {
    for angle in [0, 45, 90] {
        let mut l = Layer::new("Stroke", 0);
        l.kind = 9;
        l.filled = false;
        l.angle = angle;
        l.flip_x = true;
        l.w = 180;
        l.h = 1;
        l.points = vec![(0., 0.5), (1., 0.5)];
        let world = |l: &Layer, t| {
            let (x, y) = screen(l, sample(l, 0, t), 1.);
            (x + l.exact(0) as f32, y + l.exact(1) as f32)
        };
        let next = pull_curve(&l, 0, Some(0.3), (10., -80.)).unwrap();
        for (t, dx, dy) in [(0., 0., 0.), (0.3, 10., -80.), (1., 0., 0.)] {
            let (a, b) = world(&l, t);
            let (x, y) = world(&next, t);
            assert!((a + dx - x).hypot(b + dy - y) < 0.02);
        }
        assert!(!next.filled);
    }
}

#[test]
fn rotating_flipping_and_crossing_original_bounds_preserves_world_coordinates() {
    for angle in [0, 30, 90, 180, -45] {
        for flip in [true, false] {
            let mut l = Layer::new("box", 0);
            l.kind = 2;
            l.w = 120;
            l.h = 60;
            l.angle = angle;
            l.flip_x = flip;
            l.flip_y = !flip;
            let world = |l: &Layer, n: usize| {
                let (x, y) = screen(l, crate::editable_points(l).unwrap()[n], 1.);
                (l.exact(0) as f32 + x, l.exact(1) as f32 + y)
            };
            let next = moved(&l, &[0], -152., -71.).unwrap();
            for n in 0..4 {
                let (a, b) = world(&l, n);
                let (x, y) = world(&next, n);
                let (dx, dy) = if n == 0 { (-152., -71.) } else { (0., 0.) };
                assert!((x - a - dx).abs() < 0.003 && (y - b - dy).abs() < 0.003);
            }
            assert_eq!(next.points.first(), next.points.last());
            assert!(l.points.is_empty());
        }
    }
}

pub fn path_copy(mut l: Layer) -> Option<Layer> {
    let p = crate::editable_points(&l)?;
    crate::set_path(&mut l, p);
    if l.filled && l.points.len() >= 3 && !closed(&l.points) {
        let first = l.points[0];
        l.points.push(first);
    }
    Some(l)
}
pub fn sample(l: &Layer, n: usize, t: f32) -> Point {
    let ((x, y), (a, b)) = (l.points[n], l.points[n + 1]);
    interpolate(
        (x, y),
        (a, b),
        l.style.curves.as_ref().and_then(|c| c.get(&n)),
        t,
    )
}

/// Use the same polynomial for editor handles, stroke profiles and boolean contours.
pub(crate) fn interpolate((x, y): Point, (a, b): Point, curve: Option<&[f32; 4]>, t: f32) -> Point {
    let s = 1. - t;
    if let Some(&[u, v, r, q]) = curve {
        (
            s * s * s * x + 3. * s * s * t * u + 3. * s * t * t * r + t * t * t * a,
            s * s * s * y + 3. * s * s * t * v + 3. * s * t * t * q + t * t * t * b,
        )
    } else {
        (s * x + t * a, s * y + t * b)
    }
}

/// Even-odd hit test for a closed lasso whose last point repeats its first.
pub fn inside(poly: &[Point], (x, y): Point) -> bool {
    let mut hit = false;
    for edge in poly.windows(2) {
        let [(a, b), (c, d)] = [edge[0], edge[1]];
        if (b > y) != (d > y) && x < (c - a) * (y - b) / (d - b) + a {
            hit = !hit
        }
    }
    hit
}
