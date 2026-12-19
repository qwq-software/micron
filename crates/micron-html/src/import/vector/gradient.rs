//! Convert the resolved SVG paint space to Micron's centered gradient axis.
use super::*;
use resvg::tiny_skia::{Point, Rect};
fn rgb(c: usvg::Color) -> u32 {
    u32::from_be_bytes([0, c.red, c.green, c.blue])
}

pub(super) fn apply(
    layer: &mut Layer,
    path: &usvg::Path,
    b: Rect,
    fill: &usvg::Fill,
) -> Option<()> {
    let (gradient, offset, extent): (&usvg::BaseGradient, f32, f32) = match fill.paint() {
        usvg::Paint::Color(c) => {
            layer.fill = rgb(*c);
            layer.style.alpha = (fill.opacity().get() * 100.).round() as i32;
            return Some(());
        }
        usvg::Paint::LinearGradient(g) => {
            // Sample the inverse projection, not the transformed endpoint angle.
            // Object bounding box gradients can have different X/Y scales.
            let inv = path.abs_transform().pre_concat(g.transform()).invert()?;
            let (dx, dy) = (g.x2() - g.x1(), g.y2() - g.y1());
            let at = |x, y| {
                let mut p = Point::from_xy(x, y);
                inv.map_point(&mut p);
                ((p.x - g.x1()) * dx + (p.y - g.y1()) * dy) / (dx * dx + dy * dy)
            };
            let t = at(b.left(), b.top());
            let u = at(b.right(), b.top()) - t;
            let v = at(b.left(), b.bottom()) - t;
            let angle = (v / b.height()).atan2(u / b.width()).to_degrees();
            if !angle.is_finite() {
                return None;
            }
            layer.style.gradient = 1;
            layer.style.gradient_angle = (angle.round() as i32).rem_euclid(360);
            (g, t + u.min(0.) + v.min(0.), u.abs() + v.abs())
        }
        usvg::Paint::RadialGradient(g) => {
            let tr = path.abs_transform().pre_concat(g.transform());
            let mut center = Point::from_xy(g.cx(), g.cy());
            tr.map_point(&mut center);
            let (sx, sy) = tr.get_scale();
            if (g.fx() - g.cx()).abs() > 1e-5
                || (g.fy() - g.cy()).abs() > 1e-5
                || g.fr().get() != 0.
                || (center.x - (b.left() + b.right()) * 0.5).abs() > 0.001
                || (center.y - (b.top() + b.bottom()) * 0.5).abs() > 0.001
                || (sx - sy).abs() > sx * 0.001
                || (tr.sx * tr.kx + tr.ky * tr.sy).abs() > sx * sy * 0.001
            {
                return None;
            }
            layer.style.gradient = 2;
            (g, 0., b.width().hypot(b.height()) / (2. * g.r().get() * sx))
        }
        _ => return None,
    };
    let stops = gradient.stops();
    if !matches!(gradient.spread_method(), usvg::SpreadMethod::Pad)
        || !(2..=32).contains(&stops.len())
        || !extent.is_finite()
        || extent <= 0.
        || !offset.is_finite()
    {
        return None;
    }
    let alpha = stops[0].opacity();
    if stops.iter().any(|s| s.opacity() != alpha) {
        return None;
    }
    layer.style.alpha = (fill.opacity().get() * alpha.get() * 100.).round() as i32;
    // Clip a user-space gradient to the object, padding short ramps at both ends.
    let sample = |t: f32| {
        let i = stops.partition_point(|s| s.offset().get() <= t);
        if i == 0 {
            return rgb(stops[0].color());
        }
        if i == stops.len() {
            return rgb(stops[i - 1].color());
        }
        let (a, b) = (&stops[i - 1], &stops[i]);
        let f = (t - a.offset().get()) / (b.offset().get() - a.offset().get());
        let mix = |x: u8, y: u8| (x as f32 * (1. - f) + y as f32 * f).round() as u8;
        let (a, b) = (a.color(), b.color());
        u32::from_be_bytes([
            0,
            mix(a.red, b.red),
            mix(a.green, b.green),
            mix(a.blue, b.blue),
        ])
    };
    layer.fill = sample(offset);
    layer.style.end_color = sample(offset + extent);
    for stop in stops {
        let pos = ((stop.offset().get() - offset) / extent * 100.).round();
        if pos > 0. && pos < 100. {
            layer.style.stops.push((pos as u8, rgb(stop.color())));
        }
    }
    Some(())
}
