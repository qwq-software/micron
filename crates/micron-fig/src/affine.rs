//! FIG stores transforms relative to the parent's top-left. Micron stores
//! world-space centers and an independent orientation for each layer.
use super::*;

#[derive(Clone, Copy)]
pub(super) struct Transform(pub [f64; 6]);
impl Transform {
    pub const IDENTITY: Self = Self([1., 0., 0., 0., 1., 0.]);

    pub fn read(node: &V) -> Self {
        let t = field(node, "transform");
        Self(
            [
                ("m00", 1.),
                ("m01", 0.),
                ("m02", 0.),
                ("m10", 0.),
                ("m11", 1.),
                ("m12", 0.),
            ]
            .map(|(k, v)| f64::from(num(t, k, v))),
        )
    }
    pub fn compose(self, local: Self) -> Self {
        let Self([a, b, x, c, d, y]) = self;
        let Self([e, f, u, g, h, v]) = local;
        Self([
            a * e + b * g,
            a * f + b * h,
            a * u + b * v + x,
            c * e + d * g,
            c * f + d * h,
            c * u + d * v + y,
        ])
    }
    pub fn layer(l: &Layer) -> Self {
        let (sin, cos) = f64::from(l.angle).to_radians().sin_cos();
        let sx = if l.flip_x { -1. } else { 1. };
        let sy = if l.flip_y { -1. } else { 1. };
        let (a, b, c, d) = (sx * cos, -sy * sin, sx * sin, sy * cos);
        let (w, h) = (l.exact(2), l.exact(3));
        Self([
            a,
            b,
            l.exact(0) + ((1. - a) * w - b * h) / 2.,
            c,
            d,
            l.exact(1) + ((1. - d) * h - c * w) / 2.,
        ])
    }
    pub fn orient(self, l: &mut Layer) {
        let Self([a, b, _, c, d, _]) = self;
        l.flip_x = false;
        l.flip_y = a * d - b * c < 0.;
        l.angle = c.atan2(a).to_degrees().round() as i32;
        if l.flip_y && l.angle.abs() > 90 {
            l.flip_y = false;
            l.flip_x = true;
            l.angle -= l.angle.signum() * 180;
        }
    }
    pub fn inverse(self) -> Self {
        // The linear part is orthogonal, including reflections.
        let Self([a, b, x, c, d, y]) = self;
        Self([a, c, -a * x - c * y, b, d, -b * x - d * y])
    }
    pub fn relative(self, parent: Option<&Layer>) -> V {
        let local = parent.map_or(self, |p| Self::layer(p).inverse().compose(self));
        write::matrix(local.0.map(|v| v as f32))
    }
    pub fn place(self, l: &mut Layer, w: f64, h: f64) -> Result<()> {
        let Transform([a, b, x, c, d, y]) = self;
        if [(a * a + c * c - 1.), (b * b + d * d - 1.), a * b + c * d]
            .iter()
            .any(|v| !v.is_finite() || v.abs() > 1e-5)
        {
            return Err("Unsupported FIG rotation or transform");
        }
        self.orient(l);
        // Keep the actual center even when the editor needs a one-pixel hit box.
        let values = [
            x + (a * w + b * h - w.max(1.)) / 2.,
            y + (d * h + c * w - h.max(1.)) / 2.,
            w.max(1.),
            h.max(1.),
        ];
        if values.iter().any(|x| !x.is_finite() || x.abs() >= 1e7)
            || !w.is_finite()
            || !h.is_finite()
            || w < 0.
            || h < 0.
        {
            return Err(UNSUPPORTED);
        }
        [l.x, l.y, l.w, l.h] = values.map(|v| v.round() as i32);
        for (i, v) in values.into_iter().enumerate() {
            l.set_fraction(i, v)
        }
        Ok(())
    }
}
