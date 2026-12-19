use crate::*;
use i_overlay::{
    core::{fill_rule::FillRule, overlay_rule::OverlayRule},
    float::single::SingleFloatOverlay,
};
type Rings = Vec<Vec<[f64; 2]>>;

fn local_rings(l: &Layer) -> Option<Rings> {
    shape_rings(l, false)
}
fn shape_rings(l: &Layer, include_frames: bool) -> Option<Rings> {
    let (w, h) = (l.exact(2), l.exact(3));
    let rings = if let Some(r) = &l.style.contours {
        r.clone()
    } else if !l.points.is_empty() {
        if l.points.len() > 1024 || !l.filled {
            return None;
        }
        let mut path = vec![];
        for (n, &(x, y)) in l.points.iter().enumerate() {
            path.push([x as f64, y as f64]);
            if let Some(&[a, b, c, d]) = l.style.curves.as_ref().and_then(|m| m.get(&n)) {
                let &(u, v) = l.points.get(n + 1)?;
                for j in 1..32 {
                    let t = j as f32 / 32.;
                    let s = 1. - t;
                    let cubic = |p: f32, a: f32, b: f32, q: f32| {
                        (s * s * s * p + 3. * s * s * t * a + 3. * s * t * t * b + t * t * t * q)
                            as f64
                    };
                    path.push([cubic(x, a, c, u), cubic(y, b, d, v)]);
                }
            }
        }
        vec![path]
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
            .map(|i| l.radii()[i] as f64)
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
    if rings.iter().any(|p| p.len() < 3) || rings.iter().map(Vec::len).sum::<usize>() > 16384 {
        return None;
    }
    Some(rings)
}
pub(crate) fn baseline(l: &Layer) -> Option<Vec<[f64; 2]>> {
    let mut path = l.clone();
    path.filled = true;
    let mut paths = rings(&path)?;
    if paths.len() != 1 {
        return None;
    }
    let mut points = paths.pop()?;
    if (l.points.is_empty() || l.filled)
        && let Some(first) = points.first().copied()
    {
        points.push(first);
    }
    Some(points)
}
fn rings(l: &Layer) -> Option<Rings> {
    Some(world_rings(l, local_rings(l)?))
}

pub(crate) fn selection_outline(l: &Layer) -> Rings {
    world_rings(
        l,
        shape_rings(l, true).unwrap_or_else(|| vec![vec![[0., 0.], [1., 0.], [1., 1.], [0., 1.]]]),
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
fn combine(a: &Layer, b: &Layer, op: &str) -> Option<Layer> {
    let rule = match op {
        "Union" => OverlayRule::Union,
        "Subtract" => OverlayRule::Difference,
        "Intersect" => OverlayRule::Intersect,
        "Exclude" => OverlayRule::Xor,
        _ => return None,
    };
    let (left, right) = (rings(a)?, rings(b)?);
    if left.iter().chain(&right).map(Vec::len).sum::<usize>() > 4096 {
        return None;
    }
    let paths: Rings = left
        .overlay(&right, rule, FillRule::EvenOdd)
        .into_iter()
        .flatten()
        .collect();
    vector_result(a, op, paths)
}
fn vector_result(a: &Layer, op: &str, mut paths: Rings) -> Option<Layer> {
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
    result.style.contours = Some(paths);
    Some(result)
}

fn outlined(l: &Layer) -> Option<Layer> {
    use i_overlay::mesh::{
        stroke::offset::StrokeOffset,
        style::{LineJoin, StrokeStyle},
    };
    let closed = l.closed_outline();
    let mut shape = l.clone();
    shape.filled = true;
    let paths = rings(&shape)?;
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
    let style = StrokeStyle::new(scale * l.style.weight as f64).line_join(join);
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
    let mut result = vector_result(l, &l.name, border)?;
    result.fill = l.style.stroke_color;
    result.opacity = l.opacity * l.style.stroke_alpha / 100;
    Some(result)
}
pub(crate) fn outline_stroke(ed: Editor) {
    let mut changes = Vec::new();
    for i in ed.roots() {
        let l = ed.get(i);
        if !l.stroke
            || l.locked
            || l.component
            || l.instance
            || !ed.children_of(i).is_empty()
            || ed.ancestors_match(i, |_, p| p.locked || p.instance)
        {
            continue;
        }
        if let Some(result) = outlined(&l) {
            changes.push((i, l, result))
        }
    }
    if changes.is_empty() {
        ed.notify("Select a layer with a stroke");
        return;
    }
    let before = ed.snapshot();
    let n = changes.iter().filter(|(_, l, _)| l.filled).count();
    let Some(ids) = document::insertion_slots(before.layers.len(), &before.order, n) else {
        ed.notify("Too many layers");
        return;
    };
    let mut ids = ids.into_iter();
    if let Err(msg) = ed.layer_transaction(before, || {
        let mut order = ed.order.get();
        let mut selected = vec![];
        ed.layers.update(|ls| {
            for (i, l, mut result) in changes {
                let j = if l.filled {
                    ls[i].stroke = false;
                    let j = ids.next().unwrap();
                    result.archive_id = project::archive::fresh();
                    let pos = order.iter().position(|&k| k == i).unwrap();
                    order.insert(pos + 1, j);
                    j
                } else {
                    i
                };
                if j == ls.len() {
                    ls.push(result)
                } else {
                    ls[j] = result
                }
                selected.push(j);
            }
        });
        ed.order.set(order);
        ed.select(selected)
    }) {
        ed.notify(msg)
    }
}
pub fn apply(ed: Editor, op: &str) {
    let ids = ed.ids();
    let mask = op == "Use as mask";
    let flatten = op == "Flatten";
    if flatten && (ids.is_empty() || ids.len() > 64) {
        ed.notify("Select up to 64 closed shapes");
        return;
    }
    if !flatten && !mask && ids.len() > 2 {
        if ed.preview.get() || ed.motion.mode.get() == 3 {
            return;
        }
        let before = ed.snapshot();
        let mut next = before.clone();
        if let Err(msg) = build(&mut next, &ids, op, &[]) {
            ed.notify(msg);
            return;
        }
        if let Err(msg) = ed.layer_transaction(before, || {
            ed.layers.set(next.layers);
            ed.order.set(next.order);
            ed.select(next.selection)
        }) {
            ed.notify(msg)
        }
        return;
    }
    if !flatten && ids.len() < 2 {
        ed.notify("Select two shapes");
        return;
    }
    let order = ed.order.get();
    let selected: std::collections::HashSet<_> = ids.into_iter().collect();
    let ordered: Vec<_> = order
        .iter()
        .copied()
        .filter(|id| selected.contains(id))
        .collect();
    if ordered.len() != selected.len() {
        return;
    }
    let i = ordered[0];
    let a = ed.get(i);
    if ordered.iter().any(|&k| {
        let l = ed.get(k);
        l.parent != a.parent
            || l.locked
            || l.component
            || l.instance
            || l.master_part.is_some()
            || (!mask || k == i) && !ed.children_of(k).is_empty()
    }) {
        ed.notify("Select unlocked sibling shapes");
        return;
    }
    if mask {
        let contours = if a.kind == 2 && a.points.is_empty() {
            None
        } else {
            let Some(paths) = local_rings(&a) else {
                ed.notify("Use a closed shape below the content");
                return;
            };
            Some(paths)
        };
        if a.style.bitmap.is_some() {
            ed.notify("Use a shape below the content");
            return;
        }
        ed.checkpoint();
        ed.layers.update(|ls| {
            let m = &mut ls[i];
            m.kind = 1;
            m.clip = true;
            m.stroke = false;
            m.filled = false;
            m.shadow = false;
            m.style.extra_effects.clear();
            m.style.paints.clear();
            m.style.contours = contours;
            m.points.clear();
            m.style.curves = None;
            m.style.regions.clear();
            if m.style.contours.is_some() {
                m.radius = 0;
                m.style.corners = None;
            }
            for &child in &ordered[1..] {
                ls[child].parent = Some(i)
            }
        });
        ed.order.update(|o| {
            o.retain(|&k| k != i);
            let index = o.iter().position(|&k| k == ordered[1]).unwrap();
            o.insert(index, i)
        });
    } else {
        let result = if flatten {
            let mut paths = Vec::new();
            for &id in &ordered {
                let layer = ed.get(id);
                let Some(r) = rings(&layer).filter(|_| {
                    layer.style.bitmap.is_none()
                        && layer.style.gradient == 0
                        && layer.style.paints.is_empty()
                        && layer.style.face_fills.is_empty()
                        && layer.bindings.is_empty()
                        && layer.interaction.is_none()
                        && layer.target.is_none()
                        && layer.filled
                        && !layer.stroke
                        && !layer.shadow
                        && layer.style.keys.is_empty()
                }) else {
                    ed.notify("Select simple filled shapes");
                    return;
                };
                if paths.is_empty() {
                    paths = r;
                } else {
                    paths = paths
                        .overlay(&r, OverlayRule::Union, FillRule::EvenOdd)
                        .into_iter()
                        .flatten()
                        .collect();
                }
                if paths.iter().map(Vec::len).sum::<usize>() > 4096 {
                    ed.notify("Shape too complex");
                    return;
                }
            }
            vector_result(&a, op, paths)
        } else {
            combine(&a, &ed.get(ordered[1]), op)
        };
        let Some(result) = result else {
            ed.notify("Empty or unsupported boolean result");
            return;
        };
        let mut doc = ed.snapshot();
        doc.layers[i] = result.clone();
        doc.order.retain(|&id| id == i || !selected.contains(&id));
        doc.selection = vec![i];
        if document::validate(&doc).is_err() {
            ed.notify("Invalid boolean result");
            return;
        }
        ed.checkpoint();
        ed.layers.update(|ls| ls[i] = result);
        if ordered.len() > 1 {
            ed.delete_branch(ordered[1..].to_vec());
        }
    }
    ed.select(vec![i]);
    ed.relayout(None)
}

#[test]
fn subtraction_retains_hole_and_reusable_contours() {
    let mut a = Layer::new("A", 0);
    a.kind = 2;
    a.w = 100;
    a.h = 100;
    let mut b = a.clone();
    b.x = a.x + 25;
    b.y = a.y + 25;
    b.w = 50;
    b.h = 50;
    for op in ["Subtract", "Exclude"] {
        let c = combine(&a, &b, op).unwrap();
        assert_eq!(c.style.contours.as_ref().unwrap().len(), 2);
        let png = export::encode(std::slice::from_ref(&c), 1, "PNG", None).unwrap();
        let img = image::load_from_memory(&png).unwrap().to_rgba8();
        assert_eq!(img.get_pixel(50, 50)[3], 0);
        assert_eq!(img.get_pixel(5, 5)[3], 255);
        assert_eq!(
            combine(&c, &b, "Union")
                .unwrap()
                .style
                .contours
                .unwrap()
                .len(),
            1
        );
    }
    assert_eq!(combine(&a, &b, "Intersect").unwrap().w, 50);
}

#[test]
fn ellipse_mask_clips_transparent_corners_including_scaled_export() {
    let mut mask = Layer::new("Mask", 0);
    mask.kind = 7;
    mask.w = 100;
    mask.h = 60;
    mask.filled = false;
    mask.stroke = false;
    mask.style.contours = Some(local_rings(&mask).unwrap());
    mask.kind = 1;
    mask.clip = true;
    let mut child = Layer::new("Ink", 0);
    child.parent = Some(0);
    child.w = 100;
    child.h = 60;
    child.filled = true;
    for scale in [1, 2] {
        let bytes = export::encode(&[mask.clone(), child.clone()], scale, "PNG", None).unwrap();
        let pixels = resvg::tiny_skia::Pixmap::decode_png(&bytes).unwrap();
        assert_eq!(pixels.pixel(2, 2).unwrap().alpha(), 0);
        assert_eq!(
            pixels
                .pixel(50 * scale as u32, 30 * scale as u32)
                .unwrap()
                .alpha(),
            255
        );
    }
}
fn overlay(a: &Rings, b: &Rings, rule: OverlayRule) -> Result<Rings, &'static str> {
    if a.iter().chain(b).map(Vec::len).sum::<usize>() > 8192 {
        return Err("Shape too complex");
    }
    Ok(a.overlay(b, rule, FillRule::EvenOdd)
        .into_iter()
        .flatten()
        .collect::<Rings>())
}

fn contains_point(rings: &Rings, seed: [f64; 2]) -> bool {
    rings.iter().filter(|p| faces::contains(p, seed)).count() % 2 == 1
}
fn region(paths: &[Rings], seed: [f64; 2]) -> Result<Rings, &'static str> {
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
    Ok(cell
        .overlay(&Rings::new(), OverlayRule::Subject, FillRule::EvenOdd)
        .into_iter()
        .find(|shape| contains_point(shape, seed))
        .unwrap_or_default())
}
pub(crate) fn hovered_region(ed: Editor, seed: [f64; 2]) -> Rings {
    let ids = ed.ids();
    if ids.len() > 64 {
        return vec![];
    }
    let Some(paths) = ids
        .into_iter()
        .map(|id| rings(&ed.get(id)))
        .collect::<Option<Vec<_>>>()
    else {
        return vec![];
    };
    region(&paths, seed).unwrap_or_default()
}

// Partition in page coordinates. Only the cells touched by the gesture are
// extracted/merged. Keep the untouched portions on their original layers.
pub(crate) fn build(
    doc: &mut commands::Document,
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
            || doc
                .layers
                .iter()
                .any(|v| v.parent == Some(i) || v.target == Some(i) || v.source == Some(i))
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
        let rule = match op {
            "Union" | "Flatten" => OverlayRule::Union,
            "Subtract" => OverlayRule::Difference,
            "Intersect" => OverlayRule::Intersect,
            "Exclude" => OverlayRule::Xor,
            _ => return Err("Unsupported operation"),
        };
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
pub(crate) fn gesture(ed: Editor, seeds: &[[f64; 2]], remove: bool) {
    if ed.preview.get() || ed.motion.mode.get() == 3 {
        return;
    }
    let before = ed.snapshot();
    let mut next = before.clone();
    let result = build(
        &mut next,
        &before.selection,
        if remove {
            "remove"
        } else if seeds.len() == 1 {
            "extract"
        } else {
            "merge"
        },
        seeds,
    );
    if let Err(msg) = result {
        ed.notify(msg);
        return;
    }
    if let Err(msg) = ed.layer_transaction(before, || {
        ed.layers.set(next.layers);
        ed.order.set(next.order);
        ed.select(next.selection)
    }) {
        ed.notify(msg)
    }
}
#[test]
fn extract_overlap_retains_both_remainders() {
    let mut doc = commands::Document::blank();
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
