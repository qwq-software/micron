//! Reproject the source before reusing any native data. Only patch fields
//! represented by the edit. A structural change needs the full writer.
use super::*;
use kiwi::Value::{Bool, Float, Str};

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
    let (mut original, indices) = project(&file)?;
    for (a, b) in original.backgrounds.iter_mut().zip(&doc.backgrounds) {
        a.archive_id = b.archive_id
    }
    if original.pages != doc.pages
        || original.backgrounds != doc.backgrounds
        || original.order != doc.order
        || original.layers.len() != doc.layers.len()
        || original.variables != doc.variables
        || original.collections != doc.collections
    {
        return Ok(None);
    }
    let mut changed = HashSet::new();
    for (i, (a, b)) in original.layers.iter_mut().zip(&doc.layers).enumerate() {
        a.archive_id = b.archive_id;
        if a != b {
            changed.insert(i);
        }
    }
    if changed.is_empty() && doc.title == original.title {
        return Ok(Some(Output::Unchanged));
    }
    let V::Object(message) = &mut file.node_changes else {
        return Err(INVALID);
    };
    let Some(V::Array(nodes)) = message.get_mut("nodeChanges") else {
        return Err(INVALID);
    };
    let mut blobs = vec![];
    for node in nodes {
        let Some(&i) = indices.get(&guid(node)?) else {
            continue;
        };
        if !changed.remove(&i) {
            continue;
        }
        let a = &mut original.layers[i];
        let b = &doc.layers[i];
        let V::Object(n) = node else {
            return Err(INVALID);
        };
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
        if a.style.weight != b.style.weight {
            a.style.weight = b.style.weight;
            n.insert("strokeWeight", Float(b.style.weight as f32));
        }
        for (key, old, new) in [
            ("fillPaints", &mut a.fill, b.fill),
            (
                "strokePaints",
                &mut a.style.stroke_color,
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
            a.style.endpoints = b.style.endpoints;
        }
        if a != b && a.style.bitmap.is_none() && b.style.bitmap.is_none() {
            let mut before = kiwi::Fields::new();
            let mut after = kiwi::Fields::new();
            let mut images = appearance::Images::default();
            images.paint(&mut before, a, &mut vec![])?;
            images.paint(&mut after, b, &mut vec![])?;
            for (key, value) in after.iter() {
                if before.get(key) != Some(value) {
                    n.insert(key, value.clone());
                }
            }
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
