//! Dimensions shared by layout, numeric edits and canvas drags.
use crate::document::{Layer, Size::Fixed, Style};

#[derive(Clone, Copy, PartialEq, Default)]
pub struct Bounds {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}
impl Bounds {
    pub fn from_points(a: (i32, i32), b: (i32, i32)) -> Self {
        Self {
            x: a.0.min(b.0),
            y: a.1.min(b.1),
            w: (b.0 - a.0).abs().max(1),
            h: (b.1 - a.1).abs().max(1),
        }
    }
}

impl Style {
    /// Storage uses zero for an unset bound. A nonzero minimum wins conflicts
    /// during import. Inspector edits resolve conflicts in favor of the edited side.
    pub fn set_axis_limits(&mut self, axis: usize, min: i32, max: i32) {
        let min = min.clamp(0, 100_000);
        let max = max.clamp(0, 100_000);
        self.minimum[axis] = min;
        self.maximum[axis] = if max == 0 { 0 } else { max.max(min) };
    }

    pub fn axis_limits(&self, axis: usize) -> [i32; 2] {
        let min = self.minimum[axis].clamp(1, 100_000);
        let max = self.maximum[axis];
        [
            min,
            if max == 0 {
                100_000
            } else {
                max.clamp(min, 100_000)
            },
        ]
    }
}

impl Layer {
    pub fn dim(&self, a: usize) -> i32 {
        if a == 0 { self.w } else { self.h }
    }
    pub fn bounded(&self, a: usize, n: i32) -> i32 {
        let [min, max] = self.style.axis_limits(a);
        n.clamp(min, max)
    }
    pub fn bounded_exact(&self, axis: usize, value: f64) -> f64 {
        let [min, max] = self.style.axis_limits(axis);
        crate::thousandths(value).clamp(f64::from(min), f64::from(max))
    }
    pub fn resize_axis(&mut self, a: usize, n: i32) {
        let n = self.bounded(a, n);
        if self.dim(a) != n {
            self.style.subpixels[a + 2] = (n, 0)
        }
        if a == 0 { self.w = n } else { self.h = n }
    }
}

pub fn resize_exact(l: &mut Layer, axis: usize, value: f64) {
    let raw = l.bounded_exact(axis, value);
    l.resize_axis(axis, raw.round() as i32);
    l.set_fraction(axis + 2, raw);
}

// Scale from the exact starting dimensions. Rounding before computing
// the ratio causes visible drift after alternating width and height edits.
// Canvas handles and inspector edits must agree when either axis reaches a limit.
fn bounded_scale(l: &Layer, sizes: [f64; 2], requested: f64) -> f64 {
    let mut low = 0_f64;
    let mut high = f64::INFINITY;
    for (a, size) in sizes.into_iter().enumerate() {
        let [min, max] = l.style.axis_limits(a);
        low = low.max(f64::from(min) / size);
        high = high.min(f64::from(max) / size);
    }
    requested.max(low).min(high)
}

pub fn set_dimension(l: &mut Layer, axis: usize, value: f64, linked: bool) {
    l.style.sizing[axis] = Fixed;
    if !linked {
        resize_exact(l, axis, value);
        return;
    }
    let sizes = [l.exact(2), l.exact(3)];
    let scale = bounded_scale(l, sizes, value / sizes[axis]);
    l.style.sizing = [Fixed; 2];
    for (a, size) in sizes.into_iter().enumerate() {
        resize_exact(l, a, size * scale);
    }
}

#[test]
fn imported_limits_normalize_bounds() {
    let mut layer = Layer::new("Frame", 0);
    layer.style.set_axis_limits(0, 60, 20);
    assert_eq!(layer.style.axis_limits(0), [60, 60]);
    layer.style.set_axis_limits(0, 30, 0);
    assert_eq!(layer.style.axis_limits(0), [30, 100_000]);
    layer.style.set_axis_limits(1, -1, 200_000);
    assert_eq!(layer.style.axis_limits(1), [1, 100_000]);
}

pub fn rotated((x, y): (f32, f32), angle: f32) -> (f32, f32) {
    let (s, c) = angle.to_radians().sin_cos();
    (x * c - y * s, x * s + y * c)
}

/// Drag a handle in canvas pixels. Each axis uses -1, 0 or 1 for the active edge.
pub fn resized(
    layer: &Layer,
    b: Bounds,
    (x, y): (i32, i32),
    (dx, dy): (f32, f32),
    center: bool,
    proportional: bool,
) -> Bounds {
    let (dx, dy) = rotated((dx, dy), -(layer.angle as f32));
    let k = if center { 2. } else { 1. };
    let mut w = b.w as f32 + dx * x as f32 * k;
    let mut h = b.h as f32 + dy * y as f32 * k;
    if proportional {
        let (a, c) = (b.w as f32, b.h as f32);
        let scale = if x == 0 {
            h / c
        } else if y == 0 {
            w / a
        } else {
            (a * w + c * h) / (a * a + c * c)
        };
        let scale = bounded_scale(layer, [a as f64, c as f64], scale as f64) as f32;
        w = a * scale;
        h = c * scale;
    }
    let (w, h) = (
        layer.bounded(0, w.round() as i32),
        layer.bounded(1, h.round() as i32),
    );
    // Keep the opposite handle stationary in canvas coordinates.
    if layer.angle % 360 != 0 && !center {
        let dw = (w - b.w) as f32 * 0.5;
        let dh = (h - b.h) as f32 * 0.5;
        let (cx, cy) = rotated((dw * x as f32, dh * y as f32), layer.angle as f32);
        return Bounds {
            x: b.x + (cx - dw).round() as i32,
            y: b.y + (cy - dh).round() as i32,
            w,
            h,
        };
    }
    let offset = |axis, delta| {
        if center || axis == 0 {
            delta / 2
        } else if axis < 0 {
            delta
        } else {
            0
        }
    };
    Bounds {
        x: b.x + offset(x, b.w - w),
        y: b.y + offset(y, b.h - h),
        w,
        h,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn resize_limits_keep_opposite_edges_center_and_ratio() {
        let mut l = Layer::new("Frame", 1);
        l.style.container = true;
        l.style.minimum = [80, 30];
        l.style.maximum = [140, 60];
        let b = Bounds {
            x: 100,
            y: 50,
            w: 100,
            h: 50,
        };
        let drag = |offset, center, ratio| resized(&l, b, (-1, -1), offset, center, ratio);
        let small = drag((70., 40.), false, false);
        assert_eq!((small.x, small.y, small.w, small.h), (120, 70, 80, 30));
        let big = drag((-80., -40.), false, true);
        assert_eq!((big.x, big.y, big.w, big.h), (80, 40, 120, 60));
        let center = drag((-80., -40.), true, false);
        assert_eq!((center.x, center.y, center.w, center.h), (80, 45, 140, 60));
    }

    #[test]
    fn resize_rotated_edges_keeps_opposite_edge_fixed() {
        let mut layer = Layer::new("Rotated", 0);
        let b = Bounds {
            x: 10,
            y: 30,
            w: 504,
            h: 354,
        };
        for angle in [270, 90, 180, 36, -54] {
            layer.angle = angle;
            let delta = rotated((60., 0.), angle as f32);
            let next = resized(&layer, b, (1, 0), delta, false, false);
            assert_eq!((next.w, next.h), (564, 354));
            assert!(((next.x - b.x + 30) as f32 - delta.0 / 2.).abs() <= 0.51);
            assert!(((next.y - b.y) as f32 - delta.1 / 2.).abs() <= 0.51);
        }
    }
}
