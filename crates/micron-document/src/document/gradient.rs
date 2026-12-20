//! FIG stores a layer-to-paint transform, while SVG needs the reverse direction.
use super::{Deserialize, Serialize, Style};

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct GradientSpace {
    pub matrix: [f32; 6],
    // Editing the angle rotates around the imported center, without changing its axes.
    pub initial_angle: i32,
}

fn inverse([a, b, x, c, d, y]: [f32; 6]) -> Option<[f32; 6]> {
    let det = a * d - b * c;
    if !det.is_finite() || det == 0. {
        return None;
    }
    let result = [
        d / det,
        -b / det,
        (b * y - d * x) / det,
        -c / det,
        a / det,
        (c * x - a * y) / det,
    ];
    result.iter().all(|v| v.is_finite()).then_some(result)
}

impl GradientSpace {
    pub fn valid(&self) -> bool {
        inverse(self.matrix).is_some_and(|m| m.iter().all(|v| v.abs() < 1e10))
    }
}

impl Style {
    /// Extend endpoint colors to the edges, retaining duplicate stops at hard transitions.
    pub fn import_gradient_stops(&mut self, stops: &[(u8, u32, u8)], opacity: f32) -> Option<u32> {
        let [first, .., last] = stops else {
            return None;
        };
        let start = usize::from(first.0 == 0);
        let end = stops.len() - usize::from(last.0 == 100);
        if end - start > 32 || stops.windows(2).any(|w| w[0].0 > w[1].0) {
            return None;
        }
        let middle = &stops[start..end];
        self.stops = middle.iter().map(|&(p, c, _)| (p, c)).collect();
        self.end_color = last.1;
        self.stop_alpha.clear();
        self.alpha = if stops.iter().all(|stop| stop.2 == first.2) {
            (opacity * f32::from(first.2)).round() as i32
        } else {
            self.stop_alpha = std::iter::once(first.2)
                .chain(middle.iter().map(|s| s.2))
                .chain([last.2])
                .collect();
            (opacity * 100.).round() as i32
        };
        Some(first.1)
    }

    pub fn gradient_center(&self, w: f32, h: f32) -> (f32, f32) {
        if self.gradient_space.is_none() {
            return (w * 0.5, h * 0.5);
        }
        let [a, b, c, d, x, y] = self.gradient_to_layer(w, h);
        (x + (a + c) * 0.5, y + (b + d) * 0.5)
    }

    /// Row-major affine mapping from normalized layer coordinates to paint space.
    pub fn gradient_matrix(&self, w: f32, h: f32) -> [f32; 6] {
        let (w, h) = (w.max(0.0001), h.max(0.0001));
        if let Some(space) = self.gradient_space
            && let Some([u, v, x, r, s, y]) = inverse(space.matrix)
        {
            let delta = self.gradient_angle.rem_euclid(360) - space.initial_angle.rem_euclid(360);
            if delta == 0 {
                return space.matrix;
            }
            let (sin, cos) = (delta as f32).to_radians().sin_cos();
            let (cx, cy) = (x + (u + v) * 0.5, y + (r + s) * 0.5);
            let [a, b, _, c, d, _] = space.matrix;
            let (a, b, c, d) = (
                a * cos - b * sin * w / h,
                b * cos + a * sin * h / w,
                c * cos - d * sin * w / h,
                d * cos + c * sin * h / w,
            );
            return [a, b, 0.5 - a * cx - b * cy, c, d, 0.5 - c * cx - d * cy];
        }
        let (cos, sin, span) = self.gradient_axis(w, h);
        let (a, b, c, d) = (
            cos * w / span,
            sin * h / span,
            -sin * w / span,
            cos * h / span,
        );
        [a, b, (1. - a - b) * 0.5, c, d, (1. - c - d) * 0.5]
    }

    /// SVG matrix order (column-major), with translation in layer pixels.
    pub fn gradient_to_layer(&self, w: f32, h: f32) -> [f32; 6] {
        let [a, b, x, c, d, y] =
            inverse(self.gradient_matrix(w, h)).unwrap_or([1., 0., 0., 0., 1., 0.]);
        [a * w, c * h, b * w, d * h, x * w, y * h]
    }
}

#[test]
fn rotated_ellipse_keeps_the_same_highlight() {
    let s = Style {
        gradient: 2,
        gradient_space: Some(GradientSpace {
            matrix: [1., 0., 0.25, 0., 2., -0.1],
            initial_angle: 0,
        }),
        gradient_angle: 90,
        ..Default::default()
    };
    let [a, b, c, d, x, y] = s.gradient_to_layer(200., 100.);
    for (value, expected) in [
        (x + 0.5 * (a + c), 50.),
        (y + 0.5 * (b + d), 30.),
        (b, 200.),
        (c, -50.),
    ] {
        assert!((value - expected).abs() < 0.001);
    }
    assert!(
        !GradientSpace {
            matrix: [0.; 6],
            initial_angle: 0
        }
        .valid()
    );
}
