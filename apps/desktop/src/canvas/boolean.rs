use crate::*;
use micron_vector::boolean::{
    Rings, combine, local_rings, outlined, region, rings, union, vector_result,
};
pub(crate) use micron_vector::boolean::{baseline, build, selection_contains};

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
                    paths = union(&paths, &r);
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
                .clone()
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
pub(crate) fn hovered_region(ed: Editor, seed: [f64; 2]) -> Rings {
    let ids = ed.ids();
    if ids.len() > 64 {
        return vec![];
    }
    let Some(paths) = ed.layers.with(|ls| {
        ids.into_iter()
            .map(|id| rings(ls.get(id)?))
            .collect::<Option<Vec<_>>>()
    }) else {
        return vec![];
    };
    region(&paths, seed).unwrap_or_default()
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
