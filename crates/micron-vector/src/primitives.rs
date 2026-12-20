use crate::Layer;
pub fn editable_points(l: &Layer) -> Option<Vec<(f32, f32)>> {
    if let Some(paths) = &l.style.contours
        && l.kind == 3
        && paths.len() == 1
        && l.style.bitmap.is_none()
    {
        let mut p: Vec<_> = paths[0]
            .iter()
            .map(|&[x, y]| (x as f32, y as f32))
            .collect();
        if p.len() < 2 {
            return None;
        }
        if l.contour_closed(&paths[0]) && p.first() != p.last() {
            p.push(p[0]);
        }
        return Some(p);
    }
    if l.style.contours.is_some() || l.style.bitmap.is_some() {
        return None;
    }
    if !l.points.is_empty() {
        return Some(l.points.clone());
    }
    if !matches!(l.kind, 2 | 7) {
        return None;
    }
    if l.kind == 7 {
        return Some(vec![(1., 0.5), (0.5, 1.), (0., 0.5), (0.5, 0.), (1., 0.5)]);
    }
    Some(rounded_path(l).0)
}
type Cubics = std::collections::BTreeMap<usize, [f32; 4]>;
// Build one cubic per quarter arc, omitting zero-length edges at capsule ends.
fn rounded_path(l: &Layer) -> (Vec<(f32, f32)>, Cubics) {
    let mut points = vec![];
    let mut curves = Cubics::new();
    for (i, (x, y)) in [(0., 0.), (1., 0.), (1., 1.), (0., 1.)]
        .into_iter()
        .enumerate()
    {
        let radius = l.paint_radii()[[0, 1, 3, 2][i]];
        let (rx, ry) = (radius / l.exact(2) as f32, radius / l.exact(3) as f32);
        let (a, b) = match i {
            0 => ((0., ry), (rx, 0.)),
            1 => ((1. - rx, 0.), (1., ry)),
            2 => ((1., 1. - ry), (1. - rx, 1.)),
            _ => ((rx, 1.), (0., 1. - ry)),
        };
        if points.last() != Some(&a) {
            points.push(a)
        }
        if a != b {
            let k = 0.5522848;
            curves.insert(
                points.len() - 1,
                [
                    a.0 + k * (x - a.0),
                    a.1 + k * (y - a.1),
                    b.0 + k * (x - b.0),
                    b.1 + k * (y - b.1),
                ],
            );
            points.push(b);
        }
    }
    if points.first() != points.last() {
        points.push(points[0])
    }
    (points, curves)
}
#[test]
fn rounded_rectangle_editing_retains_tangents() {
    let mut l = Layer::new("Card", 0);
    l.kind = 2;
    l.w = 120;
    l.h = 80;
    l.radius = 15;
    let p = editable_points(&l).unwrap();
    assert_eq!(p.len(), 9);
    assert_eq!(p[0], (0., 0.1875));
    assert_eq!(p[1], (0.125, 0.));
    set_path(&mut l, p);
    assert_eq!(l.style.curves.as_ref().unwrap().len(), 4);
}
pub fn set_path(l: &mut Layer, points: Vec<(f32, f32)>) {
    if l.style.radial.take().is_some() || l.style.arc.take().is_some() {
        l.kind = 3;
        l.radius = 0;
    }
    if l.points.is_empty() {
        if l.kind == 7 {
            // Four cubic quarters instead of exposing tessellation as editable nodes.
            let a = 0.5 + 0.2761424;
            let b = 1. - a;
            l.style.curves = Some(
                [
                    (0, [1., a, a, 1.]),
                    (1, [b, 1., 0., a]),
                    (2, [0., b, b, 0.]),
                    (3, [a, 0., 1., b]),
                ]
                .into(),
            );
        }
        if l.kind == 2 && (l.radius != 0 || l.style.corners.is_some()) {
            let curves = rounded_path(l).1;
            if !curves.is_empty() {
                l.style.curves = Some(curves);
            }
        }
        l.style.contours = None;
        l.style.explicit_contours = false;
        l.kind = 3;
        l.style.corners = None;
        l.radius = 0;
        l.style.corner_smoothing = 0;
    }
    l.points = points;
}
