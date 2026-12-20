use crate::boolean::Rings;
use crate::{Layer, Operation, Point, geometry, operations, screen};
#[cfg(test)]
use crate::{erased, moved};
use i_overlay::{
    core::{fill_rule::FillRule, overlay_rule::OverlayRule},
    float::single::SingleFloatOverlay,
    mesh::{
        outline::offset::OutlineOffset,
        style::{LineJoin, OutlineStyle},
    },
};
const LIMIT: usize = 16384;

// Normalize the entire region at once. A hole is determined by containment,
// not by the order or winding of the contours supplied by an importer.
pub(super) fn normalize(rings: &Rings) -> Vec<Rings> {
    rings.overlay(&Rings::new(), OverlayRule::Subject, FillRule::EvenOdd)
}

pub(super) fn apply(
    source: &Layer,
    op: Operation,
    mut rings: Rings,
) -> Result<Layer, &'static str> {
    if !source.closed_outline()
        || source.kind != 3
        || !source.style.regions.is_empty()
        || !source.style.face_fills.is_empty()
        || rings.is_empty()
        || rings.iter().map(Vec::len).sum::<usize>() > LIMIT
        || rings
            .iter()
            .any(|r| r.len() < 3 || r.iter().flatten().any(|v| !v.is_finite()))
    {
        return Err("Select a simple closed path");
    }
    let (w, h) = (source.exact(2), source.exact(3));
    for p in rings.iter_mut().flatten() {
        p[0] *= w;
        p[1] *= h;
    }
    let shapes = normalize(&rings);
    if shapes.is_empty() {
        return Err("Invalid path bounds");
    }
    let paths = match op {
        Operation::Offset(amount, round) => {
            if !amount.is_finite() || amount.abs() > 10000. {
                return Err("Invalid offset");
            }
            if amount == 0. {
                return Ok(source.clone());
            }
            let style = OutlineStyle::new(amount).line_join(if round {
                LineJoin::Round(0.12)
            } else {
                LineJoin::Miter(0.2)
            });
            shapes.outline(&style)
        }
        Operation::Simplify(detail) if detail <= 100 => {
            if detail == 100 {
                return Ok(source.clone());
            }
            // Reduce the tolerance when an approximation would merge islands or lose holes.
            let signature = |shapes: &[Rings]| {
                let mut counts: Vec<_> = shapes.iter().map(Vec::len).collect();
                counts.sort_unstable();
                counts
            };
            let mut result = None;
            for retry in 0..=6 {
                let mut approx = Vec::new();
                for ring in shapes.iter().flatten() {
                    let mut path = ring.clone();
                    path.push(path[0]);
                    let (mut lo, mut hi) = ([f64::INFINITY; 2], [f64::NEG_INFINITY; 2]);
                    for p in ring {
                        for i in 0..2 {
                            lo[i] = lo[i].min(p[i]);
                            hi[i] = hi[i].max(p[i]);
                        }
                    }
                    let tol = operations::tolerance(hi[0] - lo[0], hi[1] - lo[1], detail)
                        / 2f64.powi(retry);
                    let indices = operations::simplify_indices(
                        path.len(),
                        tol,
                        |i| (path[i][0], path[i][1]),
                        None,
                    );
                    if indices.len() < 4 {
                        approx.push(ring.clone())
                    } else {
                        approx.push(
                            indices[..indices.len() - 1]
                                .iter()
                                .map(|&i| path[i])
                                .collect(),
                        )
                    }
                }
                let next = normalize(&approx);
                if signature(&next) == signature(&shapes) {
                    result = Some(next);
                    break;
                }
            }
            result.ok_or("Unsupported simplification")?
        }
        _ => return Err("Unsupported simplification"),
    };
    let mut contours: Rings = paths.into_iter().flatten().collect();
    let n = contours.iter().map(Vec::len).sum::<usize>();
    if n < 3 {
        return Err("Offset collapses the path");
    }
    if n > LIMIT {
        return Err("Unsupported path size");
    }
    let mut layer = source.clone();
    layer.style.curves = None;
    layer.style.contours = None;
    if contours.len() == 1 && n <= 1024 && source.style.contours.is_none() {
        layer.points = contours
            .remove(0)
            .into_iter()
            .map(|[x, y]| ((x / w) as f32, (y / h) as f32))
            .collect();
        let first = layer.points[0];
        layer.points.push(first);
        geometry::rebox(&mut layer).ok_or("Invalid path bounds")?;
    } else {
        rebox(source, &mut layer, contours)?;
    }
    if layer.w > 100000 || layer.h > 100000 {
        return Err("Invalid path bounds");
    }
    Ok(layer)
}

#[test]
fn compound_hole_and_islands() {
    let mut l = Layer::new("Donut", 0);
    l.kind = 3;
    l.w = 100;
    l.h = 100;
    l.filled = true;
    let square = |a: f64, b: f64| vec![[a, a], [b, a], [b, b], [a, b]];
    l.style.contours = Some(vec![square(0., 1.), square(0.2, 0.8), square(0.4, 0.6)]);
    for (amt, outer, hole) in [(5., 110., 50.), (-5., 90., 70.)] {
        let result = Operation::Offset(amt, false).apply(&l).unwrap();
        let paths = result.style.contours.as_ref().unwrap();
        assert_eq!(paths.len(), 3);
        let mut sizes: Vec<_> = paths
            .iter()
            .map(|p| {
                let xs = || p.iter().map(|p| p[0]);
                (xs().fold(f64::NEG_INFINITY, f64::max) - xs().fold(f64::INFINITY, f64::min))
                    * result.exact(2)
            })
            .collect();
        sizes.sort_by(f64::total_cmp);
        assert!(
            (sizes[2] - outer).abs() < 0.01 && (sizes[1] - hole).abs() < 0.01,
            "{sizes:?}"
        );
        assert_eq!(
            Operation::Simplify(10)
                .apply(&result)
                .unwrap()
                .style
                .contours
                .as_ref()
                .unwrap()
                .len(),
            3
        );
    }
    let mut bridge = vec![
        [0., 0.],
        [0.4, 0.],
        [0.4, 0.48],
        [0.6, 0.48],
        [0.6, 0.],
        [1., 0.],
        [1., 1.],
        [0.6, 1.],
        [0.6, 0.52],
        [0.4, 0.52],
        [0.4, 1.],
        [0., 1.],
    ];
    bridge.reverse();
    l.style.contours = Some(vec![bridge]);
    assert_eq!(
        Operation::Offset(-4., false)
            .apply(&l)
            .unwrap()
            .style
            .contours
            .as_ref()
            .unwrap()
            .len(),
        2
    );
}

fn rebox(source: &Layer, layer: &mut Layer, mut contours: Rings) -> Result<(), &'static str> {
    let (w, h) = (source.exact(2), source.exact(3));
    if layer.style.width_profile != 0 {
        return Err("Select an unbranched stroke");
    }
    let mut lo = [f64::INFINITY; 2];
    let mut hi = [f64::NEG_INFINITY; 2];
    for p in contours.iter().flatten() {
        for i in 0..2 {
            lo[i] = lo[i].min(p[i]);
            hi[i] = hi[i].max(p[i]);
        }
    }
    let (nw, nh) = (hi[0] - lo[0], hi[1] - lo[1]);
    if !(1.0..=100000.).contains(&nw) || !(1.0..=100000.).contains(&nh) {
        return Err("Invalid path bounds");
    }
    let (cx, cy) = screen(
        source,
        (
            ((lo[0] + nw / 2.) / w) as f32,
            ((lo[1] + nh / 2.) / h) as f32,
        ),
        1.,
    );
    layer.translate_precise(cx as f64 - nw / 2., cy as f64 - nh / 2.);
    layer.w = nw.round() as i32;
    layer.h = nh.round() as i32;
    layer.set_fraction(2, nw);
    layer.set_fraction(3, nh);
    for p in contours.iter_mut().flatten() {
        p[0] = ((p[0] - lo[0]) / nw).clamp(0., 1.);
        p[1] = ((p[1] - lo[1]) / nh).clamp(0., 1.);
    }
    layer.points.clear();
    layer.style.contours = Some(contours);
    Ok(())
}
// Node indices are flattened only for selection. Rings retain separate closing
// edges, so a drag cannot connect the outside of a shape to the inside of a hole.
fn open_ring(r: &[[f64; 2]]) -> &[[f64; 2]] {
    if r.len() > 1 && r.first() == r.last() {
        &r[..r.len() - 1]
    } else {
        r
    }
}
pub fn contour_nodes(l: &Layer, node: usize) -> Option<std::ops::Range<usize>> {
    let mut start = 0;
    for ring in l.style.contours.as_ref()? {
        let end = start + open_ring(ring).len();
        if node < end {
            return Some(start..end);
        }
        start = end;
    }
    None
}
pub fn multiple(l: &Layer) -> bool {
    l.kind == 3 && l.style.contours.as_ref().is_some_and(|r| r.len() > 1)
}
pub fn nodes(l: &Layer) -> Option<Vec<Point>> {
    if !multiple(l) {
        return crate::editable_points(l);
    }
    let rings = l.style.contours.as_ref()?;
    if l.style.bitmap.is_some()
        || rings
            .iter()
            .any(|r| open_ring(r).len() < if l.contour_closed(r) { 3 } else { 2 })
    {
        return None;
    }
    Some(
        rings
            .iter()
            .flat_map(|r| open_ring(r))
            .map(|p| (p[0] as f32, p[1] as f32))
            .collect(),
    )
}
pub(super) fn edit(source: &Layer, ids: &[usize], delta: Option<Point>) -> Option<Layer> {
    if ids.is_empty() || *ids.iter().max()? >= nodes(source)?.len() {
        return None;
    }
    if let Some(d) = delta {
        return translate_nodes(source, |n| ids.contains(&n).then_some(d));
    }
    transform_nodes(source, |n| (!ids.contains(&n)).then_some((0., 0.)))
}
pub(super) fn translate_nodes(
    source: &Layer,
    delta: impl Fn(usize) -> Option<Point>,
) -> Option<Layer> {
    transform_nodes(source, |n| Some(delta(n).unwrap_or_default()))
}
fn transform_nodes(source: &Layer, delta: impl Fn(usize) -> Option<Point>) -> Option<Layer> {
    let (w, h) = (source.exact(2), source.exact(3));
    let (sin, cos) = (source.angle as f64).to_radians().sin_cos();
    let mut rings = vec![];
    let mut index = 0;
    for ring in source.style.contours.as_ref()? {
        let mut out = vec![];
        for &[u, v] in open_ring(ring) {
            let offset = delta(index);
            index += 1;
            if let Some((dx, dy)) = offset {
                if !dx.is_finite() || !dy.is_finite() {
                    return None;
                }
                let x = (cos * dx as f64 + sin * dy as f64) * if source.flip_x { -1. } else { 1. };
                let y = (cos * dy as f64 - sin * dx as f64) * if source.flip_y { -1. } else { 1. };
                out.push([u * w + x, v * h + y]);
            }
        }
        if out.is_empty() {
            continue;
        }
        let closed = source.contour_closed(ring);
        if out.len() < if closed { 3 } else { 2 } {
            return None;
        }
        if source.style.explicit_contours && closed {
            out.push(out[0]);
        }
        rings.push(out);
    }
    if rings.is_empty() {
        return None;
    }
    let mut layer = source.clone();
    rebox(source, &mut layer, rings).ok()?;
    Some(layer)
}
#[test]
fn compound_node_edits_preserve_sibling_and_winding() {
    let mut l = Layer::new("Ring", 0);
    l.kind = 3;
    l.w = 100;
    l.h = 100;
    l.angle = 90;
    l.flip_x = true;
    l.style.contours = Some(vec![
        vec![[0., 0.], [1., 0.], [1., 1.], [0., 1.], [0., 0.]],
        vec![[0.2, 0.2], [0.2, 0.8], [0.8, 0.8], [0.8, 0.2]],
    ]);
    let next = moved(&l, &[0, 4], 10., 10.).unwrap();
    let world = |l: &Layer, j| {
        let (x, y) = screen(l, nodes(l).unwrap()[j], 1.);
        (l.exact(0) as f32 + x, l.exact(1) as f32 + y)
    };
    for j in 0..8 {
        let (x, y) = world(&l, j);
        let (a, b) = world(&next, j);
        let d = if j == 0 || j == 4 { 10. } else { 0. };
        assert!((a - x - d).abs() < 0.001 && (b - y - d).abs() < 0.001);
    }
    assert!(erased(&l, &[0, 1]).is_none());
    assert_eq!(
        erased(&l, &[4, 5, 6, 7])
            .unwrap()
            .style
            .contours
            .as_ref()
            .unwrap()
            .len(),
        1
    );
}
