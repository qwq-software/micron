//! Reproject the source before reusing any native data. Only patch fields
//! represented by the edit. Decline edits we cannot patch safely.
use super::*;
use kiwi::Value::{Bool, Float, Str};

// Compare the two Micron projections, never the rounded projection against
// raw FIG values. Keep native-only fields on paints, effects and stops.
fn patch_fields(native: &mut kiwi::Fields, before: &kiwi::Fields, after: &kiwi::Fields) {
    for (key, old) in before.iter() {
        match after.get(key) {
            None => {
                native.remove(key);
            }
            Some(new) if old != new => {
                if let Some(raw) = native.get_mut(key) {
                    patch_value(raw, old, new);
                } else {
                    native.insert(key, new.clone());
                }
            }
            _ => {}
        }
    }
    for (key, new) in after.iter() {
        if before.get(key).is_none() {
            native.insert(key, new.clone());
        }
    }
}

fn patch_value(raw: &mut V, old: &V, new: &V) {
    if old == new {
        return;
    }
    match (raw, old, new) {
        (V::Object(n), V::Object(a), V::Object(b)) if a.get("type") == b.get("type") => {
            patch_fields(n, a, b)
        }
        (V::Array(n), V::Array(a), V::Array(b)) if n.len() == a.len() && a.len() == b.len() => {
            for ((item, from), to) in n.iter_mut().zip(a).zip(b) {
                patch_value(item, from, to);
            }
        }
        (target, _, value) => *target = value.clone(),
    }
}

pub(super) enum Output {
    Unchanged,
    Edited(Box<figfile::FigFile>),
}

pub(super) fn update(doc: &Document) -> Result<Option<Output>> {
    let Some(bytes) = doc.fig_source.as_ref() else {
        return Ok(None);
    };
    if bytes.len() > LIMIT {
        return Err(INVALID);
    }
    let mut file = figfile::parse_fig(bytes).map_err(|_| INVALID)?;
    if !matches!(file.product, figfile::Product::Design) {
        return Err(INVALID);
    }
    let (mut original, mut indices) = project(&file)?;
    for (a, b) in original.backgrounds.iter_mut().zip(&doc.backgrounds) {
        a.archive_id = b.archive_id
    }
    let structural = original.order != doc.order || original.layers.len() != doc.layers.len();
    if structural && !reconcile(&mut file, &mut original, &mut indices, doc)? {
        return Ok(None);
    }
    let page_edits = original.pages != doc.pages || original.backgrounds != doc.backgrounds;
    if original.pages.len() != doc.pages.len()
        || original
            .backgrounds
            .iter()
            .zip(&doc.backgrounds)
            .any(|(a, b)| a.duration_ms != b.duration_ms)
        || original.order != doc.order
        || original.layers.len() != doc.layers.len()
        || original.variables != doc.variables
        || original.statuses != doc.statuses
        || original.collections != doc.collections
    {
        return Ok(None);
    }
    // Micron positions are world-space. FIG translations are parent-local.
    // Subtract inherited motion even for stationary children, and leave
    // materialized instance descendants alone when the whole instance moves.
    let mut shifts = HashMap::new();
    for (i, (a, b)) in original.layers.iter().zip(&doc.layers).enumerate() {
        if a.parent != b.parent || a.page != b.page {
            return Ok(None);
        }
        let delta = [0, 1].map(|axis| b.exact(axis) - a.exact(axis));
        if delta != [0., 0.] {
            shifts.insert(i, delta);
        }
    }
    let mut changed = HashSet::new();
    let mut local = HashMap::new();
    for (i, (a, b)) in original.layers.iter_mut().zip(&doc.layers).enumerate() {
        a.archive_id = b.archive_id;
        if !shifts.is_empty() {
            let own = shifts.get(&i).copied().unwrap_or_default();
            let parent = a
                .parent
                .and_then(|p| shifts.get(&p))
                .copied()
                .unwrap_or_default();
            let delta = [0, 1].map(|k| own[k] - parent[k]);
            if delta.iter().any(|v| v.abs() > 1e-7) {
                local.insert(i, delta);
            }
            if a.x != b.x || a.y != b.y || a.style.subpixels[..2] != b.style.subpixels[..2] {
                a.x = b.x;
                a.y = b.y;
                a.style.subpixels[..2].copy_from_slice(&b.style.subpixels[..2]);
            }
        }
        if a != b || local.contains_key(&i) {
            changed.insert(i);
        }
    }
    if !structural && !page_edits && changed.is_empty() && doc.title == original.title {
        return Ok(Some(Output::Unchanged));
    }
    let V::Object(message) = &mut file.node_changes else {
        return Err(INVALID);
    };
    let Some(V::Array(nodes)) = message.get_mut("nodeChanges") else {
        return Err(INVALID);
    };
    if page_edits {
        let mut pages: Vec<_> = nodes
            .iter_mut()
            .filter(|n| {
                str_at(n, "type") == "CANVAS"
                    && str_at(n, "phase") != "REMOVED"
                    && !flag(n, "internalOnly", false)
            })
            .collect();
        pages.sort_by_cached_key(|n| str_at(field(n, "parentIndex"), "position").to_owned());
        if pages.len() != doc.pages.len() {
            return Ok(None);
        }
        for (i, page) in pages.into_iter().enumerate() {
            let V::Object(n) = page else {
                return Err(INVALID);
            };
            if original.pages[i] != doc.pages[i] {
                n.insert("name", Str(doc.pages[i].clone()));
            }
            let (a, b) = (&original.backgrounds[i], &doc.backgrounds[i]);
            if a.color != b.color {
                n.insert("backgroundColor", appearance::rgba(b.color, 100));
            }
            if a.opacity != b.opacity {
                n.insert("backgroundOpacity", Float(b.opacity as f32 / 100.));
            }
            if a.visible != b.visible {
                n.insert("backgroundEnabled", Bool(b.visible));
            }
            if a.export != b.export {
                n.insert("exportBackgroundDisabled", Bool(!b.export));
            }
        }
    }
    // Use the original matrices, including fractional rotations that the
    // editor displays as whole degrees. Node records may be out of order.
    let mut transforms = HashMap::new();
    if !local.is_empty() {
        for node in nodes.iter() {
            if str_at(node, "phase") != "REMOVED"
                && let Some(&i) = indices.get(&guid(node)?)
            {
                transforms.insert(i, Transform::read(node));
            }
        }
    }
    let mut blobs = vec![];
    for node in nodes {
        if str_at(node, "phase") == "REMOVED" {
            continue;
        }
        let Some(&i) = indices.get(&guid(node)?) else {
            continue;
        };
        if !changed.remove(&i) {
            continue;
        }
        let a = &mut original.layers[i];
        let b = &doc.layers[i];
        if let Some(&[dx, dy]) = local.get(&i) {
            let mut ancestor = a.parent;
            let mut parent = Transform::IDENTITY;
            while let Some(p) = ancestor {
                let Some(t) = transforms.get(&p) else {
                    return Ok(None);
                };
                parent = t.compose(parent);
                ancestor = doc.layers[p].parent;
            }
            let Transform([u, v, _, w, z, _]) = parent.inverse();
            let Transform([r, s, x, t, q, y]) = transforms[&i];
            let V::Object(n) = node else {
                return Err(INVALID);
            };
            let tx = Float((x + u * dx + v * dy) as f32);
            let ty = Float((y + w * dx + z * dy) as f32);
            if let Some(V::Object(matrix)) = n.get_mut("transform") {
                matrix.insert("m02", tx);
                matrix.insert("m12", ty);
            } else {
                n.insert(
                    "transform",
                    write::matrix(
                        [r, s, x + u * dx + v * dy, t, q, y + w * dx + z * dy].map(|n| n as f32),
                    ),
                );
            }
        }
        let V::Object(n) = node else {
            return Err(INVALID);
        };
        if a.angle == 0
            && !a.flip_x
            && !a.flip_y
            && !matches!(a.kind, 9 | 14)
            && (a.w != b.w || a.h != b.h || a.style.subpixels[2..] != b.style.subpixels[2..])
        {
            let Some(V::Object(size)) = n.get_mut("size") else {
                return Ok(None);
            };
            for (axis, key) in [(2, "x"), (3, "y")] {
                if a.exact(axis) != b.exact(axis) {
                    size.insert(key, Float(b.exact(axis) as f32));
                }
            }
            a.w = b.w;
            a.h = b.h;
            a.style.subpixels[2..].copy_from_slice(&b.style.subpixels[2..]);
            if a.kind == 4 {
                n.remove("derivedTextData");
            }
        }
        if a.kind == 4 && b.kind == 4 {
            let mut before = kiwi::Fields::new();
            let mut after = kiwi::Fields::new();
            write::text(&mut before, a);
            write::text(&mut after, b);
            if before != after {
                patch_fields(n, &before, &after);
                n.remove("derivedTextData");
                a.content.clone_from(&b.content);
                a.bold = b.bold;
                a.font_size = b.font_size;
                a.style.family = b.style.family;
                a.style.font_weight = b.style.font_weight;
                a.style.line_height = b.style.line_height;
                a.style.tracking = b.style.tracking;
                a.style.paragraph = b.style.paragraph;
                a.style.typography.clone_from(&b.style.typography);
                a.style.text_align = b.style.text_align;
                a.style.decoration = b.style.decoration;
                a.style.sizing = b.style.sizing;
            }
        }
        if a.name != b.name {
            a.name.clone_from(&b.name);
            n.insert("name", Str(b.name.clone()));
        }
        if a.visible != b.visible {
            a.visible = b.visible;
            n.insert("visible", Bool(b.visible));
        }
        if a.locked != b.locked {
            a.locked = b.locked;
            n.insert("locked", Bool(b.locked));
        }
        if a.opacity != b.opacity {
            a.opacity = b.opacity;
            n.insert("opacity", Float(b.opacity as f32 / 100.));
        }
        if a.radius != b.radius {
            a.radius = b.radius;
            n.insert("cornerRadius", Float(b.radius as f32));
        }
        if a.style.weight != b.style.weight || a.style.stroke_milli != b.style.stroke_milli {
            a.style.stroke_milli = b.style.stroke_milli;
            a.style.weight = b.style.weight;
            n.insert("strokeWeight", Float(b.style.stroke_width()));
        }
        let fields = &mut **a;
        for (key, old, new) in [
            ("fillPaints", &mut fields.fill, b.fill),
            (
                "strokePaints",
                &mut fields.style.stroke_color,
                b.style.stroke_color,
            ),
        ] {
            if *old != new {
                let Some(V::Array(paints)) = n.get_mut(key) else {
                    return Ok(None);
                };
                let Some(first) = paints.first_mut() else {
                    return Ok(None);
                };
                if str_at(first, "type") != "SOLID" {
                    return Ok(None);
                }
                let alpha = field(field(first, "color"), "a").clone();
                let V::Object(paint) = first else {
                    return Err(INVALID);
                };
                let mut color = appearance::rgba(new, 100);
                if let V::Object(c) = &mut color
                    && !matches!(alpha, V::Null)
                {
                    c.insert("a", alpha);
                }
                // The editor may prefer the authored color over the RGB fallback.
                if paint.get("authoredColor").is_some() {
                    paint.insert(
                        "authoredColor",
                        write::obj([
                            ("space", V::Enum("DEFAULT")),
                            ("c0", field(&color, "r").clone()),
                            ("c1", field(&color, "g").clone()),
                            ("c2", field(&color, "b").clone()),
                            ("c3", field(&color, "a").clone()),
                        ]),
                    );
                }
                paint.insert("color", color);
                *old = new;
            }
        }
        if a.kind == 3
            && (a.points != b.points
                || a.style.curves != b.style.curves
                || a.style.contours != b.style.contours
                || a.style.explicit_contours != b.style.explicit_contours
                || a.style.endpoints != b.style.endpoints)
        {
            // Blob indices may be shared by many instances. Never replace a
            // source blob in place or leave cached geometry for the old path.
            blobs.push(write::vector(n, b, file.blobs.len() + blobs.len())?);
            n.remove("fillGeometry");
            n.remove("strokeGeometry");
            a.points.clone_from(&b.points);
            a.style.curves.clone_from(&b.style.curves);
            a.style.contours.clone_from(&b.style.contours);
            a.style.explicit_contours = b.style.explicit_contours;
            a.style.endpoints = b.style.endpoints;
        }
        if a != b && a.style.bitmap.is_none() && b.style.bitmap.is_none() {
            let mut before = kiwi::Fields::new();
            let mut after = kiwi::Fields::new();
            let mut images = appearance::Images::default();
            images.paint(&mut before, a, &mut vec![])?;
            images.paint(&mut after, b, &mut vec![])?;
            patch_fields(n, &before, &after);
            a.shadow = b.shadow;
            a.style.extra_effects.clone_from(&b.style.extra_effects);
            a.apply_effect_style(&b.effect_stack());
            a.filled = b.filled;
            a.stroke = b.stroke;
            a.style.alpha = b.style.alpha;
            a.style.stroke_alpha = b.style.stroke_alpha;
            a.style.stroke_position = b.style.stroke_position;
            a.style.stroke_join = b.style.stroke_join;
            a.style.cap = b.style.cap;
            a.style.corner_smoothing = b.style.corner_smoothing;
            a.style.blend.clone_from(&b.style.blend);
            a.style.paints.clone_from(&b.style.paints);
            a.style.gradient = b.style.gradient;
            a.style.gradient_angle = b.style.gradient_angle;
            a.style.gradient_space = b.style.gradient_space;
            a.style.stops.clone_from(&b.style.stops);
            a.style.stop_alpha.clone_from(&b.style.stop_alpha);
            a.style.end_color = b.style.end_color;
        }
        if a != b {
            return Ok(None);
        }
    }
    if !changed.is_empty() {
        return Ok(None);
    }
    if !blobs.is_empty() {
        let Some(V::Array(table)) = message.get_mut("blobs") else {
            return Err(INVALID);
        };
        table.extend(blobs);
    }
    Ok(Some(Output::Edited(Box::new(file))))
}

#[test]
fn edits_keep_unrelated_native_data_and_update_geometry() {
    let mut doc = Document::blank();
    let mut path = Layer::new("Path", 0);
    path.kind = 3;
    path.points = vec![(0., 0.), (0.4, 0.5), (1., 1.)];
    path.style.endpoints = Some([3, 7]);
    path.stroke = true;
    path.filled = false;
    for kind in [4, 5, 6] {
        path.add_effect(kind)
    }
    doc.layers.push(path);
    doc.order.push(0);
    let mut original = figfile::parse_fig(&export(&doc).unwrap()).unwrap();
    original
        .other_entries
        .push(("custom.txt".into(), b"native".to_vec()));
    let bytes = figfile::write_fig(&original).unwrap();
    let mut edited = import(&bytes).unwrap();
    assert_eq!(edited.layers[0].style.endpoints, Some([3, 7]));
    let l = &mut edited.layers[0];
    l.style.stroke_alpha = 38;
    l.style.endpoints = Some([2, 5]);
    l.points[1] = (0.25, 0.75);
    l.style.edit_effect(0, |fx| fx.effect_options.frost = 22);
    l.style.edit_effect(1, |fx| fx.effect_options.grain = 7);
    l.style.edit_effect(2, |fx| fx.effect_options.density = 51);
    let updated = export(&edited).unwrap();
    let file = figfile::parse_fig(&updated).unwrap();
    assert!(
        file.other_entries
            .iter()
            .any(|(k, b)| k == "custom.txt" && b == b"native")
    );
    assert_eq!(file.blobs.len(), original.blobs.len() + 1);
    let reopened = import(&updated).unwrap();
    let path = &reopened.layers[0];
    assert_eq!(path.points, edited.layers[0].points);
    assert_eq!(path.style.endpoints, Some([2, 5]));
    assert_eq!(path.style.stroke_alpha, 38);
    assert_eq!(path.effect_stack(), edited.layers[0].effect_stack());
    assert_eq!(export(&reopened).unwrap(), updated);
}

#[test]
fn flat_vector_stays_vector_and_line_stays_line() {
    let mut doc = Document::blank();
    let mut line = Layer::new("Stroke", 0);
    line.kind = 9;
    line.stroke = true;
    line.filled = false;
    line.points = vec![(0., 0.5), (1., 0.5)];
    doc.layers.push(line);
    doc.order.push(0);
    let bytes = export(&doc).unwrap();
    let mut file = figfile::parse_fig(&bytes).unwrap();
    let mut extended = file.blobs.clone();
    extended[0].extend([0; 4]);
    let V::Object(message) = &mut file.node_changes else {
        panic!()
    };
    let Some(V::Array(nodes)) = message.get_mut("nodeChanges") else {
        panic!()
    };
    let stroke = nodes
        .iter_mut()
        .find(|n| str_at(n, "name") == "Stroke")
        .unwrap();
    assert_eq!(str_at(stroke, "type"), "LINE");
    let mut line = Layer::new("Extended", 0);
    shape::read_line(stroke, &mut line, Transform::IDENTITY, &extended).unwrap();
    assert_eq!(line.kind, 9);
    assert_eq!(import(&bytes).unwrap().layers[0].kind, 9);
    let V::Object(n) = stroke else { panic!() };
    n.insert("type", V::Enum("VECTOR"));
    let bytes = figfile::write_fig(&file).unwrap();
    let vector = import(&bytes).unwrap();
    assert_eq!(vector.layers[0].kind, 3);
    assert_eq!(vector.layers[0].points, vec![(0., 0.5), (1., 0.5)]);
    assert_eq!(export(&vector).unwrap(), bytes);
}

#[test]
fn translated_child_keeps_native_records_under_rotated_parent() {
    let mut doc = Document::blank();
    let mut frame = Layer::new("Frame", 0);
    frame.kind = 1;
    frame.angle = 90;
    let mut child = Layer::new("Child", 0);
    child.kind = 2;
    child.parent = Some(0);
    doc.layers = vec![frame, child];
    doc.order = vec![0, 1];
    let mut file = figfile::parse_fig(&export(&doc).unwrap()).unwrap();
    file.other_entries.push(("extra.bin".into(), vec![1, 2, 3]));
    let mut edited = import(&figfile::write_fig(&file).unwrap()).unwrap();
    edited.layers[0].translate_precise(12., -10.);
    edited.layers[1].translate_precise(8.5, 3.);
    let bytes = export(&edited).unwrap();
    let native = figfile::parse_fig(&bytes).unwrap();
    assert!(native.other_entries.iter().any(|(k, _)| k == "extra.bin"));
    let reopened = import(&bytes).unwrap();
    for (a, b) in reopened.layers.iter().zip(&edited.layers) {
        assert_eq!((a.exact(0), a.exact(1)), (b.exact(0), b.exact(1)));
    }
    edited.layers.pop();
    edited.order.pop();
    let output = export(&edited).unwrap();
    assert_eq!(import(&output).unwrap().layers.len(), 1);
    assert!(
        figfile::parse_fig(&output)
            .unwrap()
            .other_entries
            .iter()
            .any(|(k, _)| k == "extra.bin")
    );
}

#[test]
fn changing_paint_opacity_keeps_unmodeled_fields_and_exact_color() {
    let paint = |alpha, r| {
        write::obj([
            ("opacity", Float(alpha)),
            ("color", write::obj([("r", Float(r))])),
        ])
    };
    let mut native = paint(1., 0.123456);
    let V::Object(n) = &mut native else {
        unreachable!()
    };
    n.insert("blendMode", V::Enum("SCREEN"));
    patch_value(&mut native, &paint(1., 0.12), &paint(0.4, 0.12));
    assert_eq!(num(&native, "opacity", 0.), 0.4);
    assert_eq!(str_at(&native, "blendMode"), "SCREEN");
    assert_eq!(num(field(&native, "color"), "r", 0.), 0.123456);
}

// Reconcile physical node identities before applying ordinary field edits.
// A virtual instance child has no independent FIG record.
fn reconcile(
    file: &mut figfile::FigFile,
    original: &mut Document,
    indices: &mut HashMap<Id, usize>,
    doc: &Document,
) -> Result<bool> {
    use kiwi::Value::{Array, Object, Uint};
    let ids: HashMap<_, _> = indices
        .iter()
        .map(|(&id, &i)| (original.layers[i].archive_id, (i, id)))
        .collect();
    let mut mapped = HashMap::new();
    let mut native = HashMap::new();
    let mut added = Vec::new();
    for &i in &doc.order {
        let l = &doc.layers[i];
        if let Some(&(old, id)) = ids.get(&l.archive_id) {
            if mapped.insert(old, i).is_some() {
                return Ok(false);
            }
            native.insert(i, id);
        } else if original
            .layers
            .get(i)
            .is_some_and(|a| a.archive_id == 0 && a.kind == l.kind && a.parent == l.parent)
        {
            if mapped.insert(i, i).is_some() {
                return Ok(false);
            }
        } else {
            if l.instance || l.target.is_some() || !l.style.keys.is_empty() {
                return Ok(false);
            }
            added.push(i);
        }
    }
    // Legacy archives assigned random IDs. Avoid guessing their correspondence.
    if !ids.is_empty() && native.is_empty() && !doc.order.is_empty() {
        return Ok(false);
    }
    let Object(msg) = &mut file.node_changes else {
        return Err(INVALID);
    };
    let Some(Array(nodes)) = msg.get_mut("nodeChanges") else {
        return Err(INVALID);
    };
    let mut pages = Vec::new();
    let mut sessions = HashSet::new();
    for node in nodes.iter() {
        let id = guid(node)?;
        sessions.insert(id.0);
        if str_at(node, "type") == "CANVAS"
            && !flag(node, "internalOnly", false)
            && str_at(node, "phase") != "REMOVED"
        {
            pages.push((
                str_at(field(node, "parentIndex"), "position").to_owned(),
                id,
            ));
        }
    }
    pages.sort_by(|a, b| a.0.cmp(&b.0));
    if pages.len() != doc.pages.len() {
        return Ok(false);
    }
    let session = (1..u32::MAX)
        .find(|s| !sessions.contains(s))
        .ok_or(INVALID)?;
    for &i in &added {
        native.insert(i, (session, i as u32 + 1));
    }
    let id_value = |(a, b): Id| write::obj([("sessionID", Uint(a)), ("localID", Uint(b))]);
    let mut parents = HashMap::new();
    for (rank, &i) in doc.order.iter().enumerate() {
        let Some(&id) = native.get(&i) else { continue };
        let layer = &doc.layers[i];
        let owner = if let Some(p) = layer.parent {
            let Some(&parent) = native.get(&p) else {
                return Ok(false);
            };
            parent
        } else {
            pages[layer.page].1
        };
        parents.insert(
            id,
            write::obj([
                ("guid", id_value(owner)),
                ("position", Str(format!("a{rank:07}"))),
            ]),
        );
    }
    let mut aligned = doc.layers.clone();
    for (&old, &i) in &mapped {
        let mut l = original.layers[old].clone();
        let fields = &mut *l;
        for slot in [
            &mut fields.parent,
            &mut fields.source,
            &mut fields.target,
            &mut fields.master_part,
        ] {
            if let Some(j) = *slot {
                let Some(&index) = mapped.get(&j) else {
                    return Ok(false);
                };
                *slot = Some(index);
            }
        }
        aligned[i] = l;
    }
    nodes.retain_mut(|n| {
        let Ok(id) = guid(n) else { return true };
        if !indices.contains_key(&id) || str_at(n, "phase") == "REMOVED" {
            return true;
        }
        let Some(parent) = parents.remove(&id) else {
            return false;
        };
        if let Object(fields) = n {
            fields.insert("parentIndex", parent);
        }
        true
    });
    let mut blobs = match msg.remove("blobs") {
        Some(Array(values)) => values,
        None => vec![],
        _ => return Err(INVALID),
    };
    let Some(Array(nodes)) = msg.get_mut("nodeChanges") else {
        return Err(INVALID);
    };
    let mut images = appearance::Images::default();
    let mut assets = vec![];
    for i in added {
        let l = &doc.layers[i];
        let id = native[&i];
        let n = write::node(
            l,
            l.parent.map(|p| &doc.layers[p]),
            id_value(id),
            parents.remove(&id).ok_or(INVALID)?,
            false,
            &mut images,
            &mut assets,
            &mut blobs,
        )?;
        nodes.push(Object(n));
    }
    for (name, data) in assets {
        if !file.images.iter().any(|(k, _)| *k == name) {
            file.images.push((name, data))
        }
    }
    msg.insert("blobs", Array(blobs));
    *indices = native.into_iter().map(|(i, id)| (id, i)).collect();
    original.layers = aligned;
    original.order.clone_from(&doc.order);
    Ok(true)
}

#[test]
fn reorder_add_and_edit_text_keep_native_ids_and_resources() {
    let mut d = Document::blank();
    let mut label = Layer::new("Caption", 0);
    label.kind = 4;
    label.content = "Before".into();
    let mut rect = Layer::new("Box", 0);
    rect.kind = 2;
    d.layers = vec![label, rect];
    d.order = vec![0, 1];
    let mut file = figfile::parse_fig(&export(&d).unwrap()).unwrap();
    file.other_entries.push(("extra.bin".into(), vec![4]));
    let mut d = import(&figfile::write_fig(&file).unwrap()).unwrap();
    let caption_id = d.layers[0].archive_id;
    d.layers[0].content = "After 修改".into();
    d.layers[0].w = 234;
    d.pages[0] = "Renamed".into();
    d.backgrounds[0].opacity = 65;
    let mut extra = Layer::new("New", 0);
    extra.kind = 3;
    extra.points = vec![(0., 0.), (1., 1.)];
    d.layers.push(extra);
    d.order = vec![1, 2, 0];
    let bytes = export(&d).unwrap();
    let out = import(&bytes).unwrap();
    assert_eq!(
        out.layers
            .iter()
            .map(|l| l.name.as_str())
            .collect::<Vec<_>>(),
        ["Box", "New", "Caption"]
    );
    assert_eq!(out.layers[2].content, "After 修改");
    assert_eq!(out.layers[2].archive_id, caption_id);
    assert_eq!(out.layers[2].w, 234);
    assert_eq!(out.pages[0], "Renamed");
    assert_eq!(out.backgrounds[0].opacity, 65);
    assert!(
        figfile::parse_fig(&bytes)
            .unwrap()
            .other_entries
            .iter()
            .any(|(k, _)| k == "extra.bin")
    );
}
