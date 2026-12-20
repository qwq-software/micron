//! Culling, native layout and the camera have independent invalidation rates.
//! Rectangles are in document coordinates. Guard distances are in screen pixels.
#[derive(Default, Copy, Clone)]
pub(super) struct Window(Option<[f32; 4]>);

impl Window {
    pub(super) fn query(&mut self, (x, y): (f32, f32), zoom: f32, [w, h]: [f32; 2]) -> [f32; 4] {
        let half = [w * 0.5 / zoom, h * 0.5 / zoom];
        let mut r = self.0.unwrap_or_default();
        // Advance only the exhausted edge. Keep the trailing strip for short
        // reversals, in preference to destroying and remounting both edges.
        // A jump or a scale change must never grow the window without bound.
        for (axis, center) in [x, y].into_iter().enumerate() {
            let lo = center - half[axis];
            let hi = center + half[axis];
            let (a, b) = (r[axis], r[axis + 2]);
            let guard = 24. / zoom;
            let lead = 208. / zoom;
            let trail = 528. / zoom;
            if self.0.is_none() || lo >= b || hi <= a || b - a > hi - lo + trail + lead {
                r[axis] = lo - lead;
                r[axis + 2] = hi + lead;
            } else if lo < a + guard || hi > b - guard {
                r[axis] = if lo < a + guard {
                    lo - lead
                } else {
                    a.max(lo - trail)
                };
                r[axis + 2] = if hi > b - guard {
                    hi + lead
                } else {
                    b.min(hi + trail)
                };
            }
        }
        self.0 = Some(r);
        r
    }
}

// Keep translation small for native transforms without rebasing at tile edges.
pub(super) fn anchor(old: Option<(f32, f32)>, pos: (f32, f32), base: f32) -> (f32, f32) {
    old.filter(|a| (a.0 - pos.0).abs().max((a.1 - pos.1).abs()) * base < 4096.)
        .unwrap_or(pos)
}

#[test]
fn pan_zoom_and_reversals_keep_the_screen_covered() {
    let mut state = Window::default();
    let mut last = None;
    let mut queries = 0;
    let mut origin = None;
    for frame in 0..1200 {
        let t = frame as f32 * 0.01;
        let pos = (1400. * t.cos(), 750. * t.sin());
        let z = 2f32.powf(2. * t.sin());
        let w = if frame < 600 { 1440. } else { 995. };
        let r = state.query(pos, z, [w, 900.]);
        assert!(r[0] <= pos.0 - w * 0.5 / z && r[2] >= pos.0 + w * 0.5 / z);
        assert!(r[1] <= pos.1 - 450. / z && r[3] >= pos.1 + 450. / z);
        queries += usize::from(last != Some(r));
        last = Some(r);
        let base = 2f32.powf(z.log2().round());
        let a = anchor(origin, pos, base);
        origin = Some(a);
        let projected = (123. * base - a.0 * base) * (z / base) + (a.0 - pos.0) * z;
        assert!((projected - (123. - pos.0) * z).abs() < 0.002);
    }
    assert!(queries < 200, "{queries} queries");
}

#[test]
fn no_rebinding_at_old_tile_boundary() {
    let mut window = Window::default();
    let first = window.query((127., 127.), 1., [1440., 900.]);
    for i in 0..200 {
        let p = 127. + (i % 2) as f32 * 2.;
        assert_eq!(first, window.query((p, p), 1., [1440., 900.]));
    }
    assert_ne!(first, window.query((-5000., 6000.), 1., [1440., 900.]));
}

#[test]
fn short_reversals_reuse_both_edges_without_perpendicular_churn() {
    let mut state = Window::default();
    let mut query = |x| state.query((x, 0.), 1., [2560., 1440.]);
    let initial = query(0.);
    let second = query(200.);
    assert_eq!(initial[0], second[0]);
    assert_eq!(initial[1], second[1]);
    assert_eq!(initial[3], second[3]);
    assert!(second[2] > initial[2]);
    for x in [120., 80., 0., 145., 22.] {
        assert_eq!(query(x), second);
    }
    for x in (300..15000).step_by(40) {
        let r = query(x as f32);
        assert!(r[2] - r[0] <= 2560. + 736.);
    }
}
