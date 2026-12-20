use crate::document::Layer;
impl Layer {
    /// Convert between physical [x,y] and [main,cross] order. The mapping
    /// is its own inverse. Grid tracks always use column then row order.
    pub fn flow_axes<T>(&self, [x, y]: [T; 2]) -> [T; 2] {
        if self.flow == 1 { [y, x] } else { [x, y] }
    }
    pub fn gaps_xy(&self) -> [i32; 2] {
        self.flow_axes([if self.auto_gap() { 0 } else { self.gap }, self.style.gap_y])
    }

    pub fn contour_closed(&self, ring: &[[f64; 2]]) -> bool {
        !self.style.explicit_contours || ring.first() == ring.last()
    }

    pub fn stroke_outset(&self) -> f64 {
        let position = if self.closed_outline() {
            self.style.stroke_position as f64
        } else {
            1.
        };
        f64::from(self.style.stroke_width()) * position * 0.5
    }

    /// Native outlines remain closed when their paint is hidden. Open pen paths
    /// only acquire a closing segment through fill or an explicit closing node.
    pub fn closed_outline(&self) -> bool {
        if let Some(paths) = &self.style.contours {
            return paths.iter().all(|path| self.contour_closed(path));
        }
        self.kind != 4
            && (self.points.is_empty()
                || self.style.radial.is_some()
                || self.style.arc.is_some()
                || (self.points.len() >= 3
                    && (self.filled || self.points.first() == self.points.last())))
    }

    pub fn has_vector_path(&self) -> bool {
        !self.points.is_empty() || self.style.contours.is_some()
    }

    pub fn exact(&self, a: usize) -> f64 {
        let n = [self.x, self.y, self.w, self.h][a];
        let (anchor, delta) = self.style.subpixels[a];
        n as f64
            + if anchor == n || a < 2 {
                delta as f64 / 1000.
            } else {
                0.
            }
    }
    pub fn set_fraction(&mut self, a: usize, raw: f64) {
        let n = [self.x, self.y, self.w, self.h][a];
        self.style.subpixels[a] = (
            n,
            if n == raw.round() as i32 && (a < 2 || raw >= 1.) {
                ((raw - n as f64) * 1000.).round() as i16
            } else {
                0
            },
        )
    }
}
impl Layer {
    pub fn translate_precise(&mut self, dx: f64, dy: f64) {
        for (axis, delta) in [dx, dy].into_iter().enumerate() {
            if delta == 0. {
                continue;
            }
            let world = thousandths(self.exact(axis) + delta);
            if axis == 0 {
                self.x = world.round() as i32
            } else {
                self.y = world.round() as i32
            }
            self.set_fraction(axis, world);
        }
    }
}
pub fn thousandths(v: f64) -> f64 {
    (v * 1000.).round() / 1000.
}

impl Layer {
    pub fn set_padding_edges(&mut self, edges: [i32; 4]) {
        let edges = edges.map(|v| v.clamp(0, 10000));
        self.style.padding = edges[0];
        self.style.insets = (edges != [edges[0]; 4]).then_some(edges);
    }
    pub fn auto_gap(&self) -> bool {
        matches!(self.flow, 1 | 2)
            && self.style.distribute
            && self.style.sizing[usize::from(self.flow == 1)] != crate::document::Size::Hug
    }
    /// Paint can use the half-pixel radius of odd-sized capsules.
    pub fn paint_radii(&self) -> [f32; 4] {
        let max = self.w.min(self.h).max(0) as f32 * 0.5;
        self.style
            .corners
            .unwrap_or([self.radius; 4])
            .map(|r| (r as f32).clamp(0., max))
    }
    pub fn radii(&self) -> [i32; 4] {
        self.style
            .corners
            .unwrap_or([self.radius; 4])
            .map(|n| n.clamp(0, self.w.min(self.h).max(0) / 2))
    }
}

impl crate::document::Style {
    /// Preserve imported precision while integer controls and keyframes keep
    /// their existing range. Ignore stale precision after an integer edit.
    pub fn stroke_width(&self) -> f32 {
        self.stroke_milli
            .map(|v| v as f32 / 1000.)
            .filter(|v| v.round().max(1.) as i32 == self.weight)
            .unwrap_or(self.weight as f32)
    }
    pub fn set_stroke_width(&mut self, value: f32) {
        let value = if value.is_finite() {
            value.clamp(0.001, 200.)
        } else {
            1.
        };
        let milli = (value * 1000.).round() as u32;
        self.weight = ((milli + 500) / 1000).max(1) as i32;
        self.stroke_milli = (!milli.is_multiple_of(1000)).then_some(milli);
    }
    /// Relative width along the path, shared by the preset picker and stroke tessellation.
    pub fn width_at(&self, fraction: f64) -> f64 {
        let t = if self.width_reversed {
            1. - fraction
        } else {
            fraction
        }
        .clamp(0., 1.);
        if self.width_profile == 6 && !self.width_points.is_empty() {
            let p = (t * 10000.).round() as u16;
            let (a, x) = self
                .width_points
                .range(..=p)
                .next_back()
                .map(|(&k, &v)| (k, v))
                .unwrap_or((0, 100));
            let (b, y) = self
                .width_points
                .range(p..)
                .next()
                .map(|(&k, &v)| (k, v))
                .unwrap_or((10000, 100));
            return (x as f64 + (y as f64 - x as f64) * (p - a) as f64 / (b - a).max(1) as f64)
                / 100.;
        }
        match self.width_profile {
            1 => 1. - t,
            2 => 1. - 0.8 * t,
            3 => 0.45 + 0.55 * (1. - (1. - 4. * t).max(0.).powi(2)) - 0.8 * t * t,
            4 => 4. * t * (1. - t),
            5 => 0.4 + 2.4 * t * (1. - t),
            6 => {
                let index = ((t * 4.) as usize).min(3);
                let [a, b] = [self.width_samples[index], self.width_samples[index + 1]];
                (a as f64 + (b - a) as f64 * (t * 4. - index as f64)) / 100.
            }
            _ => 1.,
        }
    }
}
impl Layer {
    pub fn supports_profile(&self) -> bool {
        self.kind != 4
            && self.style.contours.is_none()
            && (self.points.is_empty() || self.points.len() >= if self.filled { 3 } else { 2 })
    }
}

impl Layer {
    /// The serialized ring joins its two loops for node editing. Skip both
    /// connectors when stroking it, so a full circle has no radial seam.
    pub fn ring_break(&self, n: usize) -> bool {
        self.style
            .arc
            .is_some_and(|[_, s, r]| s.unsigned_abs() == 100 && r > 0)
            && n > 0
            && !self
                .style
                .curves
                .as_ref()
                .is_some_and(|c| c.contains_key(&(n - 1)))
    }
    /// Line arrow vertices in units of stroke weight, along and across the shaft.
    pub const LINE_ARROW: [(f32, f32); 6] = [
        (-4.4, -3.6),
        (0.7, 0.),
        (-4.4, 3.6),
        (-5., 2.8),
        (-1., 0.),
        (-5., -2.8),
    ];

    /// Endpoint silhouettes in layer pixels shared by the renderer and SVG writer.
    pub fn endpoint_shapes(&self) -> Vec<Vec<(f32, f32)>> {
        let l = self;
        let mut paths = vec![];
        if !l.stroke || l.points.len() < 2 || l.closed_outline() || l.filled {
            return paths;
        }
        let Some(ends) = l.style.endpoints else {
            return paths;
        };
        let xy = |(x, y): (f32, f32)| (x * l.exact(2) as f32, y * l.exact(3) as f32);
        let w = l.style.stroke_width();
        for (side, id) in ends.into_iter().enumerate() {
            if id == 0 {
                continue;
            }
            let n = if side == 0 { 0 } else { l.points.len() - 2 };
            let (x, y) = xy(l.points[n + side]);
            let mut adj = xy(l.points[n + 1 - side]);
            if let Some(c) = l.style.curves.as_ref().and_then(|m| m.get(&n)) {
                let p = xy((c[2 * side], c[2 * side + 1]));
                if p != (x, y) {
                    adj = p;
                }
            }
            let (dx, dy) = (x - adj.0, y - adj.1);
            let len = dx.hypot(dy);
            if len < 1e-6 {
                continue;
            }
            let at = |a: f32, b: f32| {
                (
                    x + w * (dx * a - dy * b) / len,
                    y + w * (dy * a + dx * b) / len,
                )
            };
            let path = match id {
                1 | 6 => {
                    let r = if id == 1 { 0.5 } else { 2. };
                    (0..32)
                        .map(|i| {
                            let (s, c) = (i as f32 * std::f32::consts::TAU / 32.).sin_cos();
                            at(c * r, s * r)
                        })
                        .collect()
                }
                2 => vec![at(0., -0.5), at(0.5, -0.5), at(0.5, 0.5), at(0., 0.5)],
                3 => Self::LINE_ARROW.map(|(a, b)| at(a, b)).into(),
                4 => vec![at(0., 0.), at(-5., 3.), at(-5., -3.)],
                5 => vec![at(-5., 0.), at(0., 3.), at(0., -3.)],
                7 => vec![at(0., 0.), at(-3., 2.), at(-6., 0.), at(-3., -2.)],
                _ => continue,
            };
            paths.push(path);
        }
        paths
    }
}
