//! Convert the resolved SVG paint space to normalized layer-to-paint coordinates.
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
    let (gradient, matrix): (&usvg::BaseGradient, [f32; 6]) = match fill.paint() {
        usvg::Paint::Color(c) => {
            layer.fill = rgb(*c);
            layer.style.alpha = (fill.opacity().get() * 100.).round() as i32;
            return Some(());
        }
        usvg::Paint::LinearGradient(g) => {
            let (dx, dy) = (g.x2() - g.x1(), g.y2() - g.y1());
            let norm = dx * dx + dy * dy;
            let m = project(path, b, g, |p| {
                let (x, y) = (p.x - g.x1(), p.y - g.y1());
                [(x * dx + y * dy) / norm, 0.5 + (y * dx - x * dy) / norm]
            })?;
            layer.style.gradient = 1;
            layer.style.gradient_angle = ((m[1] / b.height())
                .atan2(m[0] / b.width())
                .to_degrees()
                .round() as i32)
                .rem_euclid(360);
            (g, m)
        }
        usvg::Paint::RadialGradient(g) => {
            // Two focal centers cannot be represented by one affine transform.
            if (g.fx() - g.cx()).abs() > 1e-5
                || (g.fy() - g.cy()).abs() > 1e-5
                || g.fr().get() != 0.
            {
                return None;
            }
            layer.style.gradient = 2;
            let diameter = g.r().get() * 2.;
            (
                g,
                project(path, b, g, |p| {
                    [
                        0.5 + (p.x - g.cx()) / diameter,
                        0.5 + (p.y - g.cy()) / diameter,
                    ]
                })?,
            )
        }
        _ => return None,
    };
    let space = document::GradientSpace {
        matrix,
        initial_angle: layer.style.gradient_angle,
    };
    if !space.valid()
        || !matches!(gradient.spread_method(), usvg::SpreadMethod::Pad)
        || gradient.stops().len() > 34
    {
        return None;
    }
    layer.style.gradient_space = Some(space);
    let stops: Vec<_> = gradient
        .stops()
        .iter()
        .map(|s| {
            (
                (s.offset().get() * 100.).round() as u8,
                rgb(s.color()),
                (s.opacity().get() * 100.).round() as u8,
            )
        })
        .collect();
    layer.fill = layer
        .style
        .import_gradient_stops(&stops, fill.opacity().get())?;
    Some(())
}

fn project(
    path: &usvg::Path,
    b: Rect,
    g: &usvg::BaseGradient,
    paint: impl Fn(Point) -> [f32; 2],
) -> Option<[f32; 6]> {
    let inv = path.abs_transform().pre_concat(g.transform()).invert()?;
    let at = |x, y| {
        let mut p = Point::from_xy(x, y);
        inv.map_point(&mut p);
        paint(p)
    };
    let [x, y] = at(b.left(), b.top());
    let [u, v] = at(b.right(), b.top());
    let [r, s] = at(b.left(), b.bottom());
    Some([u - x, r - x, x, v - y, s - y, y])
}
