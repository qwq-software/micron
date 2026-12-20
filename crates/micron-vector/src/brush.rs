//! Pressure and texture geometry shared by live previews and committed paths.
use crate::Layer;
#[cfg(test)]
use micron_document::document;
#[derive(Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Brush {
    pub profile: usize,
    pub color: u32,
    pub cap: usize,
    pub width: i32,
    pub alpha: i32,
}
impl Brush {
    pub const fn new(width: i32, alpha: i32) -> Self {
        Self {
            profile: 0,
            cap: 1,
            color: 0,
            width,
            alpha,
        }
    }
    pub fn apply(self, l: &mut Layer) {
        l.style.stroke_color = self.color;
        l.style.stroke_alpha = self.alpha;
        l.style.weight = self.width;
        l.style.cap = self.cap;
    }
}
// Bake pressure and edge texture as ordinary vector geometry. Preview and file
// export use identical samples, with no noise regenerated during redraw.
fn ribbon(pts: &[(i32, i32)], ps: &[f32], b: Brush) -> Option<Vec<[f64; 2]>> {
    let n = pts.len();
    if n < 2 || (b.profile == 0 && ps.iter().take(n).all(|&p| p == 1.)) {
        return None;
    }
    // Width depends on distance along the stroke, not pointer event frequency.
    let distance =
        |a: (i32, i32), b: (i32, i32)| (a.0 as f64 - b.0 as f64).hypot(a.1 as f64 - b.1 as f64);
    let mut travelled = 0.;
    let mut last = 0;
    let total = if matches!(b.profile, 1 | 4 | 5) {
        pts.windows(2)
            .map(|p| distance(p[0], p[1]))
            .sum::<f64>()
            .max(1.)
    } else {
        0.
    };
    let count = n.min(8192);
    let mut ring = vec![[0.; 2]; count * 2];
    for j in 0..count {
        let i = j * (n - 1) / (count - 1);
        let a = pts[i.saturating_sub(1)];
        let c = pts[(i + 1).min(n - 1)];
        let (dx, dy) = (c.0 as f64 - a.0 as f64, c.1 as f64 - a.1 as f64);
        let len = dx.hypot(dy).max(1.);
        if total > 0. {
            while last < i {
                travelled += distance(pts[last], pts[last + 1]);
                last += 1;
            }
        }
        let t = travelled / total.max(1.);
        let mut r = b.width as f64 * 0.5 * ps.get(i).copied().unwrap_or(1.) as f64;
        r *= match b.profile {
            1 => 0.1 + 0.9 * (4. * t * (1. - t)).sqrt(),
            4 => 0.1 + 0.9 * t,
            5 => 1. - 0.9 * t,
            _ => 1.,
        };
        for (side, index) in [(1., j), (-1., count * 2 - 1 - j)] {
            let grain = if b.profile == 2 {
                0.6 + 0.4 * ((index as u32).wrapping_mul(2654435761) >> 24) as f64 / 255.
            } else {
                1.
            };
            let d = side * r * grain / len;
            ring[index] = [pts[i].0 as f64 - dy * d, pts[i].1 as f64 + dx * d];
        }
    }
    Some(ring)
}

pub fn brush_paths(pts: &[(i32, i32)], ps: &[f32], b: Brush) -> Option<Vec<Vec<[f64; 2]>>> {
    if b.profile != 3 {
        return ribbon(pts, ps, b).map(|p| vec![p]);
    }
    let mut paths = Vec::new();
    let mut distance = 0.;
    let spacing = (b.width as f64 * 0.6).max(2.);
    for (i, pair) in pts.windows(2).enumerate() {
        let (x, y) = (pair[0].0 as f64, pair[0].1 as f64);
        let (dx, dy) = (pair[1].0 as f64 - x, pair[1].1 as f64 - y);
        let len = dx.hypot(dy);
        if len == 0. {
            continue;
        }
        while distance < len {
            if paths.len() == 2048 {
                return Some(paths);
            }
            let t = distance / len;
            let noise = ((paths.len() as u32).wrapping_mul(2654435761) >> 24) as f64 / 255.;
            let drift = (noise - 0.5) * spacing / len;
            let p0 = ps.get(i).copied().unwrap_or(1.) as f64;
            let p1 = ps.get(i + 1).map_or(p0, |p| *p as f64);
            let r = spacing * (0.14 + 0.28 * noise) * (p0 + (p1 - p0) * t);
            paths.push(
                (0..8)
                    .map(|n| {
                        let (sin, cos) = (n as f64 * std::f64::consts::FRAC_PI_4).sin_cos();
                        [
                            x + dx * t - dy * drift + cos * r,
                            y + dy * t + dx * drift + sin * r,
                        ]
                    })
                    .collect(),
            );
            distance += spacing;
        }
        distance -= len;
    }
    (!paths.is_empty()).then_some(paths)
}
pub fn outline(l: &mut Layer, mut ring: Vec<Vec<[f64; 2]>>, b: Brush) {
    let mut bounds = [0.; 4];
    for axis in 0..2 {
        let lo = ring
            .iter()
            .flatten()
            .map(|p| p[axis])
            .fold(f64::INFINITY, f64::min);
        let hi = ring
            .iter()
            .flatten()
            .map(|p| p[axis])
            .fold(f64::NEG_INFINITY, f64::max);
        if hi <= lo || hi - lo > 100000. {
            return;
        }
        let span = (hi - lo).max(1.);
        bounds[axis] = lo;
        bounds[axis + 2] = span;
        for p in ring.iter_mut().flatten() {
            p[axis] = ((p[axis] - lo) / span).clamp(0., 1.);
        }
    }
    l.kind = 3;
    l.points.clear();
    l.style.curves = None;
    l.style.contours = Some(ring);
    l.fill = b.color;
    l.filled = true;
    l.style.alpha = b.alpha;
    l.stroke = false;
    [l.x, l.y, l.w, l.h] = bounds.map(|v| v.round() as i32);
    for (axis, v) in bounds.into_iter().enumerate() {
        l.set_fraction(axis, v);
    }
}
#[test]
fn pressure_and_texture_are_deterministic_bounded_vectors() {
    let b = Brush {
        profile: 0,
        width: 20,
        alpha: 88,
        color: 0x33cc00,
        cap: 1,
    };
    let pts = [(0, 0), (50, 0), (100, 0)];
    assert!(ribbon(&pts, &[1.; 3], b).is_none());
    let ring = ribbon(&pts, &[0.25, 1., 0.5], b).unwrap();
    assert_eq!(ring[0], [0., 2.5]);
    assert_eq!(ring[1], [50., 10.]);
    let mut doc = document::Document::blank();
    let mut l = Layer::new("Ink", 0);
    outline(&mut l, vec![ring], b);
    assert_eq!((l.y, l.h, l.fill), (-10, 20, b.color));
    doc.layers.push(l);
    doc.order.push(0);
    document::validate(&doc).unwrap();
    let dots = brush_paths(&pts, &[], Brush { profile: 3, ..b }).unwrap();
    assert!(dots.len() > 1 && dots.iter().all(|d| d.len() == 8));
    for (profile, expected) in [(4, 1.9), (5, 9.1)] {
        let points = ribbon(&[(0, 0), (10, 0), (100, 0)], &[], Brush { profile, ..b }).unwrap();
        assert!((points[1][1] - expected).abs() < 1e-6);
    }
    let dry = Brush { profile: 2, ..b };
    assert_eq!(ribbon(&pts, &[], dry), ribbon(&pts, &[], dry));
    assert!(ribbon(&vec![(2, 4); 10000], &[], dry).unwrap().len() <= 16384);
}
