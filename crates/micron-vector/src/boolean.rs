//! Shared normalized contours, world-space Boolean operations and shape builder.
use crate::{Layer, faces};
use i_overlay::{
    core::{fill_rule::FillRule, overlay_rule::OverlayRule},
    float::single::SingleFloatOverlay,
};
use micron_document::document;
pub type Rings = Vec<Vec<[f64; 2]>>;

pub fn local_rings(l: &Layer) -> Option<Rings> {
    shape_rings(l, false, false)
}
fn shape_rings(l: &Layer, include_frames: bool, allow_open: bool) -> Option<Rings> {
    let (w, h) = (l.exact(2), l.exact(3));
    let rings = if let Some(r) = &l.style.contours {
        if !allow_open && !l.filled && !l.closed_outline() {
            return None;
        }
        r.clone()
    } else if !l.points.is_empty() {
        if l.points.len() > 1024 || (!allow_open && !l.filled) {
            return None;
        }
        let mut rings = Vec::new();
        for part in crate::path::subpaths(l, 0..l.points.len()) {
            let (x, y) = part.first();
            let mut path = vec![[x as f64, y as f64]];
            for (start, end, curve) in part.segments() {
                if curve.is_some() {
                    for j in 1..32 {
                        let (u, v) =
                            crate::geometry::interpolate(start, end, curve, j as f32 / 32.);
                        path.push([u as f64, v as f64]);
                    }
                }
                path.push([end.0 as f64, end.1 as f64]);
            }
            rings.push(path);
        }
        if rings.is_empty() {
            return None;
        }
        rings
    } else if l.kind == 7 {
        vec![
            (0..96)
                .map(|n| {
                    let (s, c) = (n as f64 * std::f64::consts::TAU / 96.).sin_cos();
                    [0.5 + 0.5 * c, 0.5 + 0.5 * s]
                })
                .collect(),
        ]
    } else if l.kind == 2 || (include_frames && matches!(l.kind, 1 | 5)) {
        let mut path = vec![];
        for (q, r) in [0, 1, 3, 2]
            .into_iter()
            .map(|i| f64::from(l.paint_radii()[i]))
            .enumerate()
        {
            let cx = if q == 0 || q == 3 { r } else { w - r };
            let cy = if q < 2 { r } else { h - r };
            for n in 0..=16 {
                let (s, c) =
                    ((q as f64 + 2. + n as f64 / 16.) * std::f64::consts::FRAC_PI_2).sin_cos();
                path.push([(cx + r * c) / w, (cy + r * s) / h]);
                if r == 0. {
                    break;
                }
            }
        }
        vec![path]
    } else {
        return None;
    };
    let minimum = if allow_open && !l.filled { 2 } else { 3 };
    if rings
        .iter()
        .any(|p| p.len() < minimum || p.iter().flatten().any(|v| !v.is_finite()))
        || rings.iter().map(Vec::len).sum::<usize>() > 16384
    {
        return None;
    }
    Some(rings)
}
pub fn baseline(l: &Layer) -> Option<Vec<[f64; 2]>> {
    let mut paths = world_rings(l, shape_rings(l, false, true)?);
    if paths.len() != 1 {
        return None;
    }
    let mut points = paths.pop()?;
    if l.closed_outline()
        && points.first() != points.last()
        && let Some(first) = points.first().copied()
    {
        points.push(first);
    }
    Some(points)
}
pub fn rings(l: &Layer) -> Option<Rings> {
    Some(world_rings(l, local_rings(l)?))
}

pub fn selection_outline(l: &Layer) -> Rings {
    world_rings(
        l,
        shape_rings(l, true, false)
            .unwrap_or_else(|| vec![vec![[0., 0.], [1., 0.], [1., 1.], [0., 1.]]]),
    )
}

fn world_rings(l: &Layer, mut rings: Rings) -> Rings {
    let (w, h) = (l.exact(2), l.exact(3));
    let (s, c) = (l.angle as f64).to_radians().sin_cos();
    for pt in rings.iter_mut().flatten() {
        let x = (pt[0] - 0.5) * w * if l.flip_x { -1. } else { 1. };
        let y = (pt[1] - 0.5) * h * if l.flip_y { -1. } else { 1. };
        *pt = [
            l.exact(0) + w / 2. + c * x - s * y,
            l.exact(1) + h / 2. + s * x + c * y,
        ];
    }
    rings
}
fn operation(op: &str) -> Option<OverlayRule> {
    Some(match op {
        "Union" | "Flatten" => OverlayRule::Union,
        "Subtract" => OverlayRule::Difference,
        "Intersect" => OverlayRule::Intersect,
        "Exclude" => OverlayRule::Xor,
        _ => return None,
    })
}

pub fn combine(a: &Layer, b: &Layer, op: &str) -> Option<Layer> {
    let rule = operation(op)?;
    let (left, right) = (rings(a)?, rings(b)?);
    let paths = overlay(&left, &right, rule).ok()?;
    vector_result(a, op, paths)
}
pub fn vector_result(a: &Layer, op: &str, mut paths: Rings) -> Option<Layer> {
    // Remove repeated seam points before checking the document's node budget.
    for ring in &mut paths {
        ring.dedup();
        if ring.first() == ring.last() {
            ring.pop();
        }
    }
    paths.retain(|r| r.len() >= 3);
    if paths.is_empty()
        || paths.iter().map(Vec::len).sum::<usize>() > 16384
        || paths.iter().flatten().flatten().any(|v| !v.is_finite())
    {
        return None;
    }
    let mut result = Layer::new(op, a.page);
    result.archive_id = a.archive_id;
    result.kind = 3;
    result.parent = a.parent;
    result.style.rank = a.style.rank;
    result.fill = a.fill;
    result.filled = true;
    result.opacity = a.opacity;
    result.style.alpha = a.style.alpha;
    for axis in 0..2 {
        let (lo, hi) = paths
            .iter()
            .flatten()
            .fold((f64::INFINITY, f64::NEG_INFINITY), |(min, max), p| {
                (min.min(p[axis]), max.max(p[axis]))
            });
        let size = hi - lo;
        if !(1.0..=100000.).contains(&size) {
            return None;
        }
        for p in paths.iter_mut().flatten() {
            p[axis] = ((p[axis] - lo) / size).clamp(0., 1.)
        }
        if axis == 0 {
            result.x = lo.round() as i32;
            result.w = size.round() as i32
        } else {
            result.y = lo.round() as i32;
            result.h = size.round() as i32
        }
        result.set_fraction(axis, lo);
        result.set_fraction(axis + 2, size);
    }
    result.style.explicit_contours = false;
    result.style.contours = Some(paths);
    Some(result)
}

pub fn outlined(l: &Layer) -> Option<Layer> {
    let border = if let Some(paths) = crate::profiled_strokes(l) {
        // Use the same sampled widths as canvas and SVG, including reversed
        // stops. Profile vertices are already in local pixels.
        if l.style.stroke_side != 0 {
            return None;
        }
        let (w, h) = (l.exact(2), l.exact(3));
        let rings = paths
            .map(|path| path.into_iter().map(|[x, y]| [x / w, y / h]).collect())
            .collect();
        world_rings(l, rings)
    } else {
        uniform_outline(l)?
    };
    let mut result = vector_result(l, &l.name, border)?;
    result.fill = l.style.stroke_color;
    result.opacity = l.opacity * l.style.stroke_alpha / 100;
    result.style.alpha = 100;
    Some(result)
}
fn uniform_outline(l: &Layer) -> Option<Rings> {
    use i_overlay::mesh::{
        stroke::offset::StrokeOffset,
        style::{LineJoin, StrokeStyle},
    };
    let closed = l.closed_outline();
    let paths = world_rings(l, shape_rings(l, false, true)?);
    let scale = if closed && l.style.stroke_position != 1 {
        2.
    } else {
        1.
    };
    let join = match l.style.stroke_join {
        1 => LineJoin::Miter((f64::from(l.style.miter_angle.unwrap_or(2896)) / 100.).to_radians()),
        2 => LineJoin::Bevel,
        _ => LineJoin::Round(0.1),
    };
    let style = StrokeStyle::new(scale * f64::from(l.style.stroke_width())).line_join(join);
    let mut border = paths
        .stroke(style, closed)
        .into_iter()
        .flatten()
        .collect::<Rings>();
    if scale == 2. {
        border = overlay(
            &border,
            &paths,
            if l.style.stroke_position == 0 {
                OverlayRule::Intersect
            } else {
                OverlayRule::Difference
            },
        )
        .ok()?;
    }
    Some(border)
}
fn overlay(a: &Rings, b: &Rings, rule: OverlayRule) -> Result<Rings, &'static str> {
    if a.iter().chain(b).map(Vec::len).sum::<usize>() > 8192 {
        return Err("Shape too complex");
    }
    Ok(flattened(a, b, rule))
}

fn flattened(a: &Rings, b: &Rings, rule: OverlayRule) -> Rings {
    a.overlay(b, rule, FillRule::EvenOdd)
        .into_iter()
        .flatten()
        .collect::<Rings>()
}

fn contains_point(rings: &Rings, seed: [f64; 2]) -> bool {
    rings.iter().filter(|p| faces::contains(p, seed)).count() % 2 == 1
}
pub fn region(paths: &[Rings], seed: [f64; 2]) -> Result<Rings, &'static str> {
    let mask: Vec<_> = paths.iter().map(|r| contains_point(r, seed)).collect();
    let Some(first) = mask.iter().position(|v| *v) else {
        return Ok(vec![]);
    };
    let mut cell = paths[first].clone();
    for (j, r) in paths.iter().enumerate() {
        if j != first {
            cell = overlay(
                &cell,
                r,
                if mask[j] {
                    OverlayRule::Intersect
                } else {
                    OverlayRule::Difference
                },
            )?
        }
    }
    // Preserve interior holes and distinguish disconnected cells with the same membership.
    Ok(crate::compound::normalize(&cell)
        .into_iter()
        .find(|shape| contains_point(shape, seed))
        .unwrap_or_default())
}
// Partition in page coordinates. Only the cells touched by the gesture are
// extracted/merged. Keep the untouched portions on their original layers.
pub fn build(
    doc: &mut document::Document,
    ids: &[usize],
    op: &str,
    seeds: &[[f64; 2]],
) -> Result<(), &'static str> {
    let active: std::collections::HashSet<_> = ids.iter().copied().collect();
    let order: Vec<_> = doc
        .order
        .iter()
        .copied()
        .filter(|i| active.contains(i))
        .collect();
    if ids.is_empty()
        || ids.len() > 64
        || ids.len() != order.len()
        || order.iter().any(|&i| i >= doc.layers.len())
    {
        return Err("Select unlocked sibling shapes");
    }
    // Scan incoming references once instead of scanning the document for every operand.
    if doc.layers.iter().any(|v| {
        [v.parent, v.target, v.source]
            .into_iter()
            .flatten()
            .any(|id| active.contains(&id))
    }) {
        return Err("Select simple filled shapes");
    }
    let root = order[0];
    let mut paths = vec![];
    for &i in &order {
        let l = &doc.layers[i];
        if l.page != doc.page
            || l.parent != doc.layers[root].parent
            || l.component
            || l.instance
            || l.master_part.is_some()
            || l.style.bitmap.is_some()
            || l.style.gradient != 0
            || !l.style.paints.is_empty()
            || !l.style.face_fills.is_empty()
            || !l.style.regions.is_empty()
            || !l.style.keys.is_empty()
            || l.interaction.is_some()
            || !l.bindings.is_empty()
        {
            return Err("Select simple filled shapes");
        }
        let mut at = Some(i);
        let mut visited = std::collections::HashSet::new();
        while let Some(j) = at {
            let p = doc.layers.get(j).ok_or("Invalid parent")?;
            if p.locked || !visited.insert(j) {
                return Err("Locked layer");
            }
            at = p.parent
        }
        paths.push(rings(l).ok_or("Select simple filled shapes")?);
    }
    let mut out = vec![];
    let builder = matches!(op, "merge" | "extract" | "remove");
    if builder {
        if seeds.is_empty() || seeds.len() > 256 {
            return Err("Expected region points");
        }
        for &seed in seeds {
            if contains_point(&out, seed) {
                continue;
            }
            let component = region(&paths, seed)?;
            if component.is_empty() {
                continue;
            }
            out = if out.is_empty() {
                component
            } else {
                overlay(&out, &component, OverlayRule::Union)?
            };
        }
    } else {
        let rule = operation(op).ok_or("Unsupported operation")?;
        if ids.len() < 2 && op != "Flatten" {
            return Err("Select two shapes");
        }
        out = paths[0].clone();
        for r in &paths[1..] {
            out = overlay(&out, r, rule)?;
        }
    }
    if out.is_empty() {
        return Err("Empty or unsupported boolean result");
    }
    let mut replacements = vec![];
    let mut vacant = vec![];
    for (k, &i) in order.iter().enumerate() {
        let rest = if builder {
            overlay(&paths[k], &out, OverlayRule::Difference)?
        } else {
            vec![]
        };
        if rest.is_empty() {
            vacant.push(i)
        } else if rest != paths[k] {
            let l = &doc.layers[i];
            replacements.push((
                i,
                vector_result(l, &l.name, rest).ok_or("Invalid boolean result")?,
            ));
        }
    }
    let mut result = None;
    if op != "remove" {
        let mut l = vector_result(&doc.layers[root], if builder { "Vector" } else { op }, out)
            .ok_or("Invalid boolean result")?;
        let id = if vacant.is_empty() {
            if doc.layers.len() >= document::MAX_LAYERS {
                return Err("Layer limit reached");
            }
            l.archive_id = Layer::new("Vector", doc.page).archive_id;
            doc.layers.len()
        } else {
            let id = vacant.remove(0);
            l.archive_id = doc.layers[id].archive_id;
            id
        };
        result = Some((id, l));
    }
    for (i, l) in replacements {
        doc.layers[i] = l;
    }
    doc.order.retain(|i| !vacant.contains(i));
    doc.selection.clear();
    if let Some((id, l)) = result {
        if id == doc.layers.len() {
            doc.layers.push(l);
            doc.order.push(id)
        } else {
            doc.layers[id] = l
        }
        doc.selection.push(id);
    }
    Ok(())
}
pub fn union(a: &Rings, b: &Rings) -> Rings {
    flattened(a, b, OverlayRule::Union)
}
pub fn clip_selection(area: &Rings, l: &Layer) -> Rings {
    flattened(area, &selection_outline(l), OverlayRule::Intersect)
}

#[test]
fn extract_overlap_retains_both_remainders() {
    let mut doc = document::Document::blank();
    for x in [0, 50] {
        let mut l = Layer::new("Box", 0);
        l.kind = 2;
        l.filled = true;
        l.x = x;
        l.w = 100;
        l.h = 80;
        doc.layers.push(l)
    }
    doc.order = vec![0, 1];
    for op in ["Union", "Subtract", "Intersect", "Exclude", "Flatten"] {
        let mut copy = doc.clone();
        build(&mut copy, &[0, 1], op, &[]).unwrap();
        document::validate(&copy).unwrap();
        assert_eq!(copy.order.len(), 1);
    }
    build(&mut doc, &[0, 1], "extract", &[[70., 30.]]).unwrap();
    document::validate(&doc).unwrap();
    assert_eq!(doc.order.len(), 3);
    assert!(doc.layers.iter().all(|l| l.w == 50));
}

#[test]
fn builder_distinguishes_disconnected_cells() {
    let rect = |x, y, w, h| vec![vec![[x, y], [x + w, y], [x + w, y + h], [x, y + h]]];
    let paths = [rect(0., 0., 100., 80.), rect(40., -20., 20., 120.)];
    let left = region(&paths, [20., 50.]).unwrap();
    assert!(contains_point(&left, [10., 40.]));
    assert!(!contains_point(&left, [80., 40.]));
}

#[test]
fn boolean_result_handles_seams_and_rejects_invalid_points() {
    let l = Layer::new("Path", 0);
    let mut ring = vec![[0., 0.], [0., 0.], [20., 0.], [20., 10.], [0., 0.]];
    let result = vector_result(&l, "Union", vec![ring.clone()]).unwrap();
    assert_eq!(result.style.contours.as_ref().unwrap()[0].len(), 3);
    ring[2][1] = f64::NAN;
    assert!(vector_result(&l, "Union", vec![ring]).is_none());
}

#[test]
fn outline_uses_variable_width_stops() {
    let mut l = Layer::new("Ink", 0);
    l.kind = 3;
    l.w = 100;
    l.h = 20;
    l.stroke = true;
    l.filled = false;
    l.points = vec![(0., 0.5), (1., 0.5)];
    l.style.weight = 10;
    l.style.alpha = 10;
    assert_eq!(baseline(&l).unwrap().len(), 2);
    assert!(outlined(&l).is_some());
    assert!(rings(&l).is_none());
    crate::width::apply(&mut l, [(0, 100), (5000, 200), (10000, 100)].into());
    let result = outlined(&l).unwrap();
    assert_eq!(result.h, 20);
    assert_eq!(result.style.alpha, 100);
    assert!(
        result.style.contours.as_ref().unwrap()[0]
            .iter()
            .any(|p| p[0] == 0.5 && p[1] == 1.)
    );
}
