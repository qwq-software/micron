use super::*;
fn merge(dst: &mut V, src: &V) -> Result<(), String> {
    if let (Some(obj), Some(fields)) = (dst.as_object_mut(), src.as_object()) {
        for (k, v) in fields {
            merge(obj.entry(k).or_insert(V::Null), v)?
        }
    } else {
        *dst = src.clone()
    }
    Ok(())
}
fn apply_props(layer: &mut V, props: &V) -> Result<(), String> {
    merge(layer, props)?;
    for (axis, key) in ["x", "y", "w", "h"].into_iter().enumerate() {
        let Some(input) = props.get(key) else {
            continue;
        };
        let raw = numeric::thousandths(
            input
                .as_f64()
                .ok_or_else(|| format!("{key}: expected numeric geometry"))?,
        );
        if !raw.is_finite()
            || raw.abs() >= 10000000.
            || axis >= 2 && !(1.0..=100000.).contains(&raw)
        {
            return Err(format!("Invalid {key}"));
        }
        if axis >= 2 && props.pointer("/style/sizing").is_none() {
            let mode = layer
                .pointer_mut(&format!("/style/sizing/{}", axis - 2))
                .ok_or("Invalid sizing")?;
            *mode = json!(layout::Size::Fixed);
        }
        let anchor = raw.round() as i32;
        layer[key] = json!(anchor);
        let offset = layer
            .pointer_mut(&format!("/style/subpixels/{axis}"))
            .ok_or("Invalid subpixels")?;
        *offset = json!([anchor, ((raw - anchor as f64) * 1000.).round() as i16]);
    }
    Ok(())
}
pub(super) fn bounds(layer: &Layer) -> [f64; 4] {
    std::array::from_fn(|a| numeric::thousandths(layer.exact(a)))
}
// An update moves the current subtree in step order. A subsequent step can
// still set a child's absolute coordinates explicitly.
fn update_branch(doc: &mut V, id: usize, props: &V) -> Result<(), String> {
    let layers = doc["layers"].as_array_mut().ok_or("Missing layers")?;
    let layer = layers.get_mut(id).ok_or("Layer out of range")?;
    let mut adjusted;
    let props = if props
        .pointer("/style/lock_ratio")
        .or_else(|| layer.pointer("/style/lock_ratio"))
        .and_then(V::as_bool)
        == Some(true)
        && props.get("w").is_some() != props.get("h").is_some()
    {
        let mut original: Layer = document::decode_at(layer)?;
        // Respect bounds supplied in this step before deriving the second size.
        if let Some(min) = props.pointer("/style/minimum") {
            original.style.minimum = document::decode_at(min)?;
        }
        if let Some(max) = props.pointer("/style/maximum") {
            original.style.maximum = document::decode_at(max)?;
        }
        for (lo, hi) in original
            .style
            .minimum
            .into_iter()
            .zip(original.style.maximum)
        {
            if !(0..=100000).contains(&lo) || !(0..=100000).contains(&hi) || (hi != 0 && lo > hi) {
                return Err("Invalid size limits".into());
            }
        }
        let a = usize::from(props.get("h").is_some());
        let n = props[["w", "h"][a]]
            .as_f64()
            .filter(|x| (1.0..=100000.).contains(x))
            .ok_or("Invalid size")?;
        layout::set_dimension(&mut original, a, n, true);
        adjusted = props.clone();
        adjusted["w"] = json!(original.exact(2));
        adjusted["h"] = json!(original.exact(3));
        &adjusted
    } else {
        props
    };
    if props.get("x").is_none() && props.get("y").is_none() {
        return apply_props(layer, props);
    }
    let origin = |l: &V| -> Result<[f64; 2], String> {
        let mut pos = [0.; 2];
        for (a, k) in ["x", "y"].into_iter().enumerate() {
            pos[a] = l[k].as_f64().ok_or("Invalid position")?
                + l["style"]["subpixels"][a][1]
                    .as_f64()
                    .ok_or("Invalid subpixels")?
                    / 1000.;
        }
        Ok(pos)
    };
    let [x, y] = origin(layer)?;
    apply_props(layer, props)?;
    let [u, v] = origin(layer)?;
    if x == u && y == v {
        return Ok(());
    }
    let mut children = vec![Vec::new(); layers.len()];
    for (j, l) in layers.iter().enumerate() {
        if let Some(parent) = l["parent"]
            .as_u64()
            .and_then(|n| children.get_mut(n as usize))
        {
            parent.push(j)
        }
    }
    let mut pending = std::mem::take(&mut children[id]);
    while let Some(j) = pending.pop() {
        if j == id {
            return Err("Circular parent".into());
        }
        let [cx, cy] = origin(&layers[j])?;
        apply_props(&mut layers[j], &json!({"x":cx+(u-x),"y":cy+(v-y)}))?;
        pending.append(&mut children[j]);
    }
    Ok(())
}
pub(super) fn edit(doc: &mut V, steps: &[V]) -> ResultV {
    if !(1..=256).contains(&steps.len()) {
        return Err("Use 1–256 edits".into());
    }
    let mut refs = json!({});
    for (i, s) in steps.iter().enumerate() {
        if !doc.is_object() {
            return Err("Document root must be an object".into());
        }
        let resolve = |id: &V| {
            id.as_u64()
                .or_else(|| refs.get(id.as_str()?)?.as_u64())
                .map(|v| v as usize)
                .ok_or_else(|| format!("Unknown layer at step {i}"))
        };
        match s["op"].as_str().unwrap_or("") {
            "save_effect_style" | "apply_effect_style" | "remove_effect_style" => {
                let name = s["name"]
                    .as_str()
                    .map(str::trim)
                    .filter(|v| !v.is_empty() && v.len() <= 128)
                    .ok_or("Expected style name")?;
                let page = doc["page"].as_u64().ok_or("Missing page")? as usize;
                let mut bg: document::Background =
                    document::decode_at(&doc["backgrounds"][page]).map_err(|e| e.to_string())?;
                if s["op"] == "remove_effect_style" {
                    bg.effect_styles
                        .remove(name)
                        .ok_or("Unknown effect style")?;
                } else {
                    let id = resolve(&s["id"])?;
                    if !doc["order"]
                        .as_array()
                        .is_some_and(|v| v.contains(&json!(id)))
                    {
                        return Err("Inactive layer".into());
                    }
                    let mut l: Layer =
                        document::decode_at(&doc["layers"][id]).map_err(|e| e.to_string())?;
                    if l.page != page {
                        return Err("Select a layer on this page".into());
                    }
                    if s["op"] == "save_effect_style" {
                        if !l.shadow {
                            return Err("Add an effect first".into());
                        }
                        if bg.effect_styles.contains_key(name) {
                            return Err("Style name already exists".into());
                        }
                        if bg.effect_styles.len() >= 128 {
                            return Err("Effect limit reached".into());
                        }
                        bg.effect_styles.insert(name.to_owned(), l.effect_stack());
                    } else {
                        if l.locked {
                            return Err("Locked layer".into());
                        }
                        l.apply_effect_style(
                            bg.effect_styles.get(name).ok_or("Unknown effect style")?,
                        );
                        doc["layers"][id] = json!(l);
                        continue;
                    }
                }
                doc["backgrounds"][page] = json!(bg);
            }
            "boolean_path" | "shape_builder" => {
                let ids = s["ids"]
                    .as_array()
                    .ok_or("Expected ids")?
                    .iter()
                    .map(resolve)
                    .collect::<Result<Vec<_>, _>>()?;
                let action = s["props"]["action"].as_str().ok_or("Expected action")?;
                let seeds: Vec<[f64; 2]> = if s["op"] == "shape_builder" {
                    if !matches!(action, "merge" | "remove" | "extract") {
                        return Err("Unknown builder action".into());
                    }
                    document::decode_at(&s["props"]["points"])?
                } else {
                    vec![]
                };
                let mut next: commands::Document = document::decode_at(doc)?;
                boolean::build(&mut next, &ids, action, &seeds)?;
                *doc = json!(next);
            }
            "edit_width" | "edit_nodes" | "offset_path" | "simplify_path" | "bend_path" => {
                let id = resolve(&s["id"])?;
                doc["layers"][id] = json!(super::vector::edit(doc, id, s)?);
            }
            "effect" | "add_effect" => {
                let id = resolve(&s["id"])?;
                if !doc["order"]
                    .as_array()
                    .is_some_and(|order| order.contains(&json!(id)))
                {
                    return Err("Inactive layer".into());
                }
                let layer = doc["layers"]
                    .get_mut(id)
                    .filter(|layer| layer.is_object())
                    .ok_or("Invalid layer")?;
                if layer["locked"] == true {
                    return Err("Locked layer".into());
                }
                let kind = s["kind"].as_str().ok_or("Expected effect kind")?;
                if kind == "none" && s["op"] == "effect" {
                    layer["shadow"] = json!(false);
                    layer["style"]["extra_effects"] = json!([]);
                    continue;
                }
                let index = paint::EFFECTS
                    .iter()
                    .position(|name| name.eq_ignore_ascii_case(kind))
                    .ok_or("Unknown effect")?;
                if s["op"] == "add_effect" {
                    let mut target: Layer =
                        document::decode_at(layer).map_err(|e| format!("layers[{id}].{e}"))?;
                    if target.style.extra_effects.len() >= 31 {
                        return Err("Effect limit reached".into());
                    }
                    target.add_effect(index);
                    *layer = json!(target);
                }
                let mut options = json!({});
                if let Some(params) = s.get("props") {
                    for (key, value) in params.as_object().ok_or("Expected effect properties")? {
                        match key.as_str() {
                            "offset_x" | "offset_y" | "blur" | "spread" | "tint" | "strength"
                            | "muted" => layer["style"][key] = value.clone(),
                            "density" | "grain" | "frost" | "depth" | "tilt_x" | "tilt_y"
                            | "tilt_z" | "hue" | "saturation" | "distance" | "yaw" => {
                                options[key] = value.clone()
                            }
                            _ => return Err(format!("Unknown effect field: {key}")),
                        }
                    }
                }
                layer["shadow"] = json!(true);
                layer["style"]["effect"] = json!(index);
                if !options.as_object().unwrap().is_empty() {
                    merge(&mut layer["style"]["effect_options"], &options)?
                }
            }
            "create" | "update" => {
                let mut props = match s.get("props") {
                    Some(v) => v.clone(),
                    None if s["op"] == "create" => json!({}),
                    None => return Err("Expected props".into()),
                };
                if let Some(join) = props.pointer_mut("/style/stroke_join")
                    && let Some(name) = join.as_str()
                {
                    *join = json!(
                        STROKE_JOINS
                            .iter()
                            .position(|v| v.eq_ignore_ascii_case(name))
                            .ok_or("Invalid stroke join")?
                    );
                }
                if !props.is_object() {
                    return Err("Expected props".into());
                }
                for field in ["fill", "accent"] {
                    if let Some(hex) = props[field].as_str() {
                        let hex = hex
                            .strip_prefix('#')
                            .filter(|s| s.len() == 6 && s.bytes().all(|c| c.is_ascii_hexdigit()))
                            .ok_or("Use #RRGGBB")?;
                        props[field] =
                            json!(u32::from_str_radix(hex, 16).map_err(|_| "Invalid color")?);
                    }
                }
                if let Some(flow) = props["flow"].as_u64() {
                    if props.get("style").is_none() {
                        props["style"] = json!({})
                    }
                    if !props["style"].is_object() {
                        return Err("Expected style object".into());
                    }
                    props["style"]["container"] = json!(flow != 0);
                }
                for field in ["parent", "target", "source", "master_part"] {
                    if props[field].is_string() {
                        props[field] = json!(resolve(&props[field])?)
                    }
                }
                if s["op"] == "create" {
                    let kind = s["kind"].as_str().unwrap_or("Rectangle");
                    let n = editor::TOOLS
                        .iter()
                        .position(|&k| k == kind)
                        .filter(|n| !matches!(n, 0 | 6 | 8))
                        .ok_or("Invalid layer kind")?;
                    let id = doc["layers"].as_array().ok_or("Missing layers")?.len();
                    if id >= document::MAX_LAYERS {
                        return Err("Too many layers".into());
                    }
                    let mut l = drawing::new_layer(
                        n,
                        kind,
                        doc["page"].as_u64().ok_or("Missing page")? as usize,
                    );
                    if n == 1
                        && let Some(parent) = props["parent"].as_u64()
                        && doc["layers"][parent as usize]["kind"] == 1
                        && props.get("fill").is_none()
                    {
                        l.filled = false;
                    }
                    if n == 4 {
                        l.content = props["name"].as_str().unwrap_or("Text").to_owned();
                    }
                    if matches!(n, 3 | 10 | 15) {
                        l.filled = n == 3 && props.get("fill").is_some();
                        if props.get("points").is_none()
                            && props.pointer("/style/contours").is_none()
                        {
                            l.points = vec![(0., 0.), (1., 1.)];
                        }
                    }
                    if props.get("points").is_none() && props.pointer("/style/contours").is_none() {
                        drawing::default_polygon(&mut l);
                    }
                    let mut value = json!(l);
                    apply_props(&mut value, &props)
                        .map_err(|e| format!("steps[{i}].props: {e}"))?;
                    doc["layers"].as_array_mut().unwrap().push(value);
                    doc["order"]
                        .as_array_mut()
                        .ok_or("Missing order")?
                        .push(json!(id));
                    if let Some(alias) = s["as"].as_str() {
                        if refs.get(alias).is_some() {
                            return Err("Duplicate alias".into());
                        }
                        refs[alias] = json!(id)
                    }
                } else {
                    let id = resolve(&s["id"])?;
                    if !doc["order"]
                        .as_array()
                        .is_some_and(|order| order.contains(&json!(id)))
                    {
                        return Err("Inactive layer".into());
                    }
                    update_branch(doc, id, &props).map_err(|e| format!("steps[{i}].props: {e}"))?
                }
            }
            "create_variable" | "update_variable" => tokens::variable(doc, s)?,
            "bind_variable" | "unbind_variable" => tokens::binding(doc, resolve(&s["id"])?, s)?,
            "duration" => {
                let page = doc["page"].as_u64().ok_or("Invalid page")? as usize;
                let ms = s["ms"]
                    .as_u64()
                    .filter(|v| (1000..=20000).contains(v) && v % 1000 == 0)
                    .ok_or("Duration must be 1–20 whole seconds in ms")?;
                let bg = doc["backgrounds"]
                    .get_mut(page)
                    .filter(|v| v.is_object())
                    .ok_or("Invalid page background")?;
                bg["duration_ms"] = json!(ms);
            }
            "animation" | "clear_track" | "move_keyframes" | "keyframe" | "remove_keyframe"
            | "delete" => {
                let id = resolve(&s["id"])?;
                if !doc["order"]
                    .as_array()
                    .is_some_and(|order| order.contains(&json!(id)))
                {
                    return Err("Inactive layer".into());
                }
                if s["op"] == "delete" {
                    let mut layers: Vec<Layer> =
                        document::decode_at(&doc["layers"]).map_err(|e| format!("layers{e}"))?;
                    let removed = tree::subtree_mask(&layers, [id]);
                    let gone = |i: usize| removed.get(i) == Some(&Some(true));
                    for (n, l) in layers.iter_mut().enumerate() {
                        if gone(n) {
                            if l.locked || l.master_part.is_some() {
                                return Err("Cannot remove locked or linked parts".into());
                            }
                        } else if l.source.is_some_and(gone) || l.master_part.is_some_and(gone) {
                            return Err("Detach dependent instances first".into());
                        }
                        if l.target.is_some_and(gone) {
                            l.target = None;
                            l.interaction = None
                        }
                    }
                    for field in ["order", "selection"] {
                        doc[field]
                            .as_array_mut()
                            .ok_or("Invalid document")?
                            .retain(|v| !v.as_u64().is_some_and(|i| gone(i as usize)));
                    }
                    doc["layers"] = json!(layers);
                    continue;
                }
                use crate::motion::Keyframe;
                let mut layer: Layer = document::decode_at(&doc["layers"][id])
                    .map_err(|e| format!("layers[{id}].{e}"))?;
                if layer.locked {
                    return Err("Locked layer".into());
                }
                if s["op"] == "animation" {
                    let props = &s["props"];
                    let end = number(&doc["backgrounds"][layer.page], "duration_ms")?;
                    if props.get("style").is_some() {
                        let style: motion::Composite = document::decode_at(props)?;
                        style.apply(&mut layer, end)?;
                    } else {
                        let preset: motion::Preset = document::decode_at(props)?;
                        preset.apply(&mut layer, end)?;
                    }
                    doc["layers"][id] = json!(layer);
                    continue;
                }
                if s["op"] == "clear_track" {
                    let track = s["track"]
                        .as_u64()
                        .filter(|v| *v <= 19)
                        .ok_or("Invalid track")? as usize;
                    let before = layer.style.keys.len();
                    layer.style.keys.retain(|k| k.track != track);
                    if before == layer.style.keys.len() {
                        return Err("Empty track".into());
                    }
                    doc["layers"][id] = json!(layer);
                    continue;
                }
                if s["op"] == "move_keyframes" {
                    let track = s["track"]
                        .as_u64()
                        .filter(|v| *v <= 19)
                        .ok_or("Invalid track")? as usize;
                    let times: Vec<i32> = document::decode_at(&s["times"])?;
                    let delta = number(s, "delta_ms")?;
                    let end = number(&doc["backgrounds"][layer.page], "duration_ms")?;
                    motion::move_keys(&mut layer.style.keys, track, &times, delta, end)?;
                    doc["layers"][id] = json!(layer);
                    continue;
                }
                let ms = s["ms"]
                    .as_u64()
                    .filter(|&ms| ms <= 20000)
                    .ok_or("Invalid key time")? as i32;
                let track = s["track"]
                    .as_u64()
                    .filter(|&t| t <= 19)
                    .ok_or("Invalid track")? as usize;
                let index = layer
                    .style
                    .keys
                    .binary_search_by_key(&(ms, track), |k| (k.ms, k.track));
                if s["op"] == "remove_keyframe" {
                    layer
                        .style
                        .keys
                        .remove(index.map_err(|_| "No key on this track")?);
                } else {
                    let mut k = index
                        .ok()
                        .map(|i| layer.style.keys[i])
                        .unwrap_or_else(|| motion::Key::capture(&layer, ms));
                    k.track = track;
                    if let Some(props) = s.get("props") {
                        let mut value = json!(k);
                        for (name, v) in props.as_object().ok_or("Expected key properties")? {
                            let channel = match name.as_str() {
                                "x" | "y" => 1,
                                "w" | "h" => 2,
                                "angle" => 3,
                                "opacity" => 4,
                                "fill" => 5,
                                "stroke_color" => 6,
                                "weight" => 7,
                                "radius" => 8,
                                "blur" => 9,
                                "spread" => 10,
                                "strength" => 11,
                                "end_color" => 12,
                                "gradient_angle" => 13,
                                "top_left" => 14,
                                "top_right" => 15,
                                "bottom_left" => 16,
                                "bottom_right" => 17,
                                "trim_start" => 18,
                                "trim_end" => 19,
                                "fill_alpha" => 5,
                                "stroke_alpha" => 6,
                                "ease" | "curve" => 0,
                                _ => return Err("Invalid key property".into()),
                            };
                            if (track != 0 || channel > 4) && channel != 0 && channel != track {
                                return Err("Property belongs to another track".into());
                            }
                            if (14..18).contains(&channel) {
                                value["corners"][channel - 14] = v.clone()
                            } else {
                                value[name] = v.clone();
                            }
                        }
                        if props.get("ease").is_some() && props.get("curve").is_none() {
                            value["curve"] = V::Null;
                        }
                        k = serde_json::from_value(value).map_err(|_| "Invalid key value")?;
                    }
                    if !k.valid() {
                        return Err("Invalid key".into());
                    }
                    match index {
                        Ok(i) => layer.style.keys[i] = k,
                        Err(i) => layer.style.keys.insert(i, k),
                    }
                }
                doc["layers"][id] = json!(layer)
            }
            "create_mode" | "switch_mode" => {
                let mut vars: Vec<document::Variable> =
                    serde_json::from_value(doc["variables"].clone())
                        .map_err(|_| "Invalid variables")?;
                let name = s["value"].as_str().ok_or("Expected mode name")?.trim();
                if !document::resolve(&mut vars)
                    || !document::valid_variables(&vars)
                    || !variables::activate(&mut vars, name, s["op"] == "create_mode")
                {
                    return Err("Cannot create or switch mode".into());
                }
                doc["variables"] = json!(vars)
            }
            "select" => {
                doc["selection"] = json!(
                    s["ids"]
                        .as_array()
                        .ok_or("Expected ids")?
                        .iter()
                        .map(resolve)
                        .collect::<Result<Vec<_>, _>>()?
                )
            }
            "set" => {
                *doc.pointer_mut(s["path"].as_str().ok_or("Expected path")?)
                    .ok_or("Invalid JSON pointer")? = s.get("value").ok_or("Missing value")?.clone()
            }
            "append" => doc
                .pointer_mut(s["path"].as_str().ok_or("Expected path")?)
                .and_then(V::as_array_mut)
                .ok_or("Expected array")?
                .push(s.get("value").ok_or("Missing value")?.clone()),
            _ => return Err(format!("Invalid operation at step {i}")),
        }
    }
    Ok(refs)
}
#[test]
fn mcp_precision_handles_negative_and_integer_replacement() {
    let mut layer = json!(Layer::new("Sample", 0));
    apply_props(&mut layer, &json!({"x":-100.375,"w":83.5,"h":23.625})).unwrap();
    let mut l: Layer = serde_json::from_value(layer.clone()).unwrap();
    assert_eq!(bounds(&l), [-100.375, l.y as f64, 83.5, 23.625]);
    l.translate_precise(0.875, -0.5);
    assert_eq!(bounds(&l)[0], -99.5);
    apply_props(&mut layer, &json!({"x":-100,"w":84})).unwrap();
    let l: Layer = serde_json::from_value(layer).unwrap();
    assert_eq!(bounds(&l)[0], -100.);
    assert_eq!(bounds(&l)[2], 84.);
}

#[test]
fn native_creation_defaults_and_explicit_overrides() {
    let mut doc = json!({"page":0,"layers":[],"order":[]});
    let mut steps = [
        "Rectangle",
        "Frame",
        "Section",
        "Text",
        "Line",
        "Arrow",
        "Polygon",
        "Star",
        "Slice",
        "Vector",
        "Ellipse",
    ]
    .map(|kind| json!({"op":"create","kind":kind,"props":{}}))
    .to_vec();
    steps.push(json!({"op":"create","kind":"Frame","props":{"parent":1}}));
    steps.push(json!({"op":"create","kind":"Rectangle","props":{"w":145,"h":76,"fill":12345}}));
    edit(&mut doc, &steps).unwrap();
    let ls: Vec<Layer> = serde_json::from_value(doc["layers"].clone()).unwrap();
    for i in [0, 6, 7, 10] {
        let l = &ls[i];
        assert_eq!(
            (l.w, l.h, l.fill, l.filled, l.stroke),
            (100, 100, 0xd9d9d9, true, false)
        );
    }
    assert!(ls[1].clip && ls[1].filled && !ls[11].filled);
    assert_eq!(ls[1].fill, 0xffffff);
    assert_eq!(ls[2].fill, 0xe6e6e6);
    assert_eq!(
        (ls[3].fill, ls[3].font_size, ls[3].style.text_align),
        (0, 12, [0, 0])
    );
    for i in [4, 5, 9] {
        assert!(ls[i].stroke && !ls[i].filled);
        assert_eq!(ls[i].style.stroke_color, 0);
    }
    assert_eq!(
        (ls[4].style.weight, ls[4].style.endpoints),
        (1, Some([0, 0]))
    );
    assert_eq!(
        (ls[5].style.weight, ls[5].style.endpoints),
        (2, Some([0, 3]))
    );
    assert_eq!((ls[6].points.len(), ls[7].points.len()), (3, 10));
    assert!(!ls[8].filled && ls[8].style.absolute);
    assert_eq!((ls[12].w, ls[12].h, ls[12].fill), (145, 76, 12345));
}

#[test]
fn move_nested_branch_in_transaction() {
    let mut doc = json!({"page":0,"layers":[],"order":[]});
    edit(
        &mut doc,
        &[
            json!({"op":"create","kind":"Frame","as":"a","props":{"x":2.125}}),
            json!({"op":"create","kind":"Frame","as":"b","props":{"parent":"a","x":3.25}}),
            json!({"op":"create","as":"c","props":{"parent":"b","x":5.25}}),
            json!({"op":"update","id":"a","props":{"x":-5.5,"y":10.25}}),
            json!({"op":"update","id":"c","props":{"y":7.75}}),
        ],
    )
    .unwrap();
    let layers: Vec<Layer> = serde_json::from_value(doc["layers"].clone()).unwrap();
    assert_eq!(bounds(&layers[1])[..2], [-4.375, 10.25]);
    assert_eq!(bounds(&layers[2])[..2], [-2.375, 7.75]);
}

#[test]
fn plugin_keyframes_edit_independent_channels_and_cleanup_links() {
    let mut doc = json!(document::Document::blank());
    edit(
        &mut doc,
        &[
            json!({"op":"create","kind":"Frame","as":"f","props":{}}),
            json!({"op":"create","as":"child","props":{"parent":"f"}}),
            json!({"op":"create","props":{"target":"child"}}),
            json!({"op":"keyframe","id":"child","ms":500,"track":4,"props":{"opacity":40}}),
            json!({"op":"keyframe","id":"child","ms":500,"track":1,"props":{"x":30}}),
            json!({"op":"keyframe","id":"child","ms":500,"track":4,"props":{"ease":2}}),
        ],
    )
    .unwrap();
    assert_eq!(doc["layers"][1]["style"]["keys"][1]["opacity"], 40);
    assert!(
        edit(
            &mut doc,
            &[json!({"op":"keyframe","id":1,"ms":500,"track":4,"props":{"x":1}})]
        )
        .is_err()
    );
    edit(
        &mut doc,
        &[
            json!({"op":"remove_keyframe","id":1,"ms":500,"track":1}),
            json!({"op":"delete","id":0}),
        ],
    )
    .unwrap();
    assert_eq!(doc["order"], json!([2]));
    assert!(doc["layers"][2]["target"].is_null());
    document::validate(&serde_json::from_value(doc).unwrap()).unwrap();
}

pub(super) fn resolve_bindings(
    next: &mut commands::Document,
    old: &commands::Document,
) -> Result<(), String> {
    use variables::VariableBinding;
    if !document::resolve(&mut next.variables) {
        return Err("Invalid variable alias".into());
    }
    let unchanged = next.variables == old.variables;
    let lookup = next
        .variables
        .iter()
        .map(|v| (v.id, v))
        .collect::<std::collections::HashMap<_, _>>();
    for (i, l) in next.layers.iter_mut().enumerate() {
        let before = old.layers.get(i);
        if let Some(prev) = before {
            if l.content != prev.content
                && !prev.style.runs.is_empty()
                && l.style.runs == prev.style.runs
            {
                let data = &mut **l;
                advanced::adjust_runs(&mut data.style.runs, &prev.content, &data.content);
            }
            if !l.bindings.is_empty() {
                variables::detach_changes(l, prev)
            }
        }
        if l.bindings.is_empty() || (unchanged && before.is_some_and(|p| p.bindings == l.bindings))
        {
            continue;
        }
        for (field, id) in l.bindings.clone() {
            let v = lookup
                .get(&id)
                .filter(|v| v.property() == field)
                .ok_or("Missing or mismatched variable")?;
            v.write(l, None);
        }
    }
    variables::scoped_values(&mut next.layers, &next.variables, &next.backgrounds);
    Ok(())
}

// Use the same candidate for preview and commit. Avoid laying out unrelated
// pages on every keystroke and only propagate changes that have dependents.
pub(super) fn layout_changes(
    next: &mut commands::Document,
    snapshot: &commands::Document,
) -> Result<(), String> {
    let sources = next
        .layers
        .iter()
        .filter_map(|l| l.master_part.or(l.source))
        .collect::<std::collections::BTreeSet<_>>();
    if !sources.is_empty() || next.layers.iter().any(|l| l.library_link.is_some()) {
        for (l, old) in next.layers.iter_mut().zip(&snapshot.layers) {
            if (l.instance || l.master_part.is_some() || l.library_link.is_some())
                && l.source == old.source
                && l != old
            {
                l.record_changes(old)
            }
        }
        for id in sources {
            if let Some(old) = snapshot.layers.get(id)
                && next.layers.get(id).is_some_and(|l| l != old)
            {
                library::propagate(&mut next.layers, id, old);
            }
        }
        structure::reconcile(&mut next.layers, &mut next.order);
        let live = next
            .order
            .iter()
            .copied()
            .collect::<std::collections::HashSet<_>>();
        next.selection.retain(|i| live.contains(i));
        document::validate(next)?;
    }
    let mut pages = vec![Vec::new(); next.pages.len()];
    let mut previous = vec![Vec::new(); snapshot.pages.len()];
    for &id in &next.order {
        pages[next.layers[id].page].push(id)
    }
    for &id in &snapshot.order {
        previous[snapshot.layers[id].page].push(id)
    }
    for (page, ids) in pages.iter().enumerate() {
        if ids.is_empty()
            || previous.get(page) == Some(ids)
                && ids.iter().all(|&id| snapshot.layers[id] == next.layers[id])
        {
            continue;
        }
        let last = ids
            .iter()
            .filter_map(|&id| next.layers[id].style.keys.last().map(|k| k.ms))
            .max()
            .unwrap_or_default();
        let duration = &mut next.backgrounds[page].duration_ms;
        if last > *duration {
            *duration = (last + 999) / 1000 * 1000;
        }
        let sizes = ids.iter().filter_map(|&id| {
            snapshot
                .layers
                .get(id)
                .map(|l| (id, l.exact(2), l.exact(3)))
        });
        layout::solve(&mut next.layers, ids, sizes);
    }
    document::validate(next)?;
    Ok(())
}

#[test]
fn named_effect_edits_use_document_validation() {
    let mut d = commands::Document::blank();
    d.layers.push(Layer::new("Rectangle", 0));
    d.order.push(0);
    let mut data = json!(d);
    edit(
        &mut data,
        &[json!({"op":"effect","kind":"Noise","id":0,"props":{"density":35,"grain":2}})],
    )
    .unwrap();
    let layer: Layer = serde_json::from_value(data["layers"][0].clone()).unwrap();
    assert!(layer.shadow);
    assert_eq!(layer.style.effect_options.density, 35);
    assert_eq!(layer.style.effect, 4);
    assert!(
        edit(
            &mut data,
            &[json!({"op":"effect","kind":"Glass","id":0,"props":{"unknown":1}})]
        )
        .is_err()
    );
    edit(
        &mut data,
        &[json!({"op":"add_effect","kind":"Shader","id":0,"props":{"hue":-32}})],
    )
    .unwrap();
    let stack = &data["layers"][0]["style"];
    assert_eq!(stack["effect_options"]["hue"], -32);
    assert_eq!(stack["extra_effects"][0]["effect_options"]["density"], 35);
    edit(&mut data, &[json!({"op":"effect","kind":"none","id":0})]).unwrap();
    assert_eq!(data["layers"][0]["style"]["extra_effects"], json!([]));
    assert_eq!(data["layers"][0]["shadow"], false);
}

#[test]
fn effect_style_transaction_survives_archive() {
    let mut doc = commands::Document::blank();
    let mut l = Layer::new("Example", 0);
    l.kind = 2;
    doc.layers.push(l);
    doc.order.push(0);
    let mut data = json!(doc);
    edit(
        &mut data,
        &[
            json!({"op":"add_effect","kind":"Noise","id":0,"props":{"density":31}}),
            json!({"op":"add_effect","kind":"Drop shadow","id":0}),
            json!({"op":"save_effect_style","name":"Elevation","id":0}),
            json!({"op":"effect","kind":"none","id":0}),
            json!({"op":"apply_effect_style","name":"Elevation","id":0}),
        ],
    )
    .unwrap();
    let d: commands::Document = serde_json::from_value(data.clone()).unwrap();
    document::validate(&d).unwrap();
    let bytes = project::archive::encode(&d).unwrap();
    let restored = project::archive::read(std::io::Cursor::new(bytes)).unwrap();
    assert_eq!(
        restored.backgrounds[0].effect_styles["Elevation"],
        restored.layers[0].effect_stack()
    );
    assert_eq!(
        restored.layers[0].style.extra_effects[0]
            .effect_options
            .density,
        31
    );
    edit(
        &mut data,
        &[json!({"op":"remove_effect_style","name":"Elevation"})],
    )
    .unwrap();
    assert!(data["backgrounds"][0].get("effect_styles").is_none());
}

#[test]
fn custom_width_profile_transaction_validates_sample_range() {
    let mut d = commands::Document::blank();
    d.layers.push(Layer::new("Shape", 0));
    d.order.push(0);
    let mut data = json!(d);
    edit(&mut data,&[json!({"op":"update","id":0,"props":{"stroke":true,"style":{"width_profile":6,"width_samples":[100,90,70,25,0],"width_reversed":true}}})]).unwrap();
    let mut result: commands::Document = serde_json::from_value(data).unwrap();
    document::validate(&result).unwrap();
    assert_eq!(result.layers[0].style.width_at(0.25), 0.25);
    result.layers[0].style.width_samples[0] = 101;
    assert!(document::validate(&result).is_err());
}

#[test]
fn mcp_dimension_update_overrides_only_the_requested_axis() {
    let mut doc = json!({"page":0,"layers":[],"order":[]});
    edit(&mut doc,&[
        json!({"op":"create","kind":"Frame","as":"frame","props":{"flow":1,"w":280,"h":180}}),
        json!({"op":"create","as":"child","props":{"parent":"frame","style":{"sizing":["Fill","Fill"]}}}),
        json!({"op":"update","id":"child","props":{"w":123.625}}),
    ]).unwrap();
    let mut ls: Vec<Layer> = serde_json::from_value(doc["layers"].clone()).unwrap();
    layout::solve(&mut ls, &[0, 1], []);
    assert_eq!(
        ls[1].style.sizing,
        [layout::Size::Fixed, layout::Size::Fill]
    );
    assert_eq!([ls[1].exact(2), ls[1].exact(3)], [123.625, 180.]);
    edit(
        &mut doc,
        &[json!({"op":"update","id":1,"props":{"w":100,"style":{"sizing":["Fill","Fill"]}}})],
    )
    .unwrap();
    let mut ls: Vec<Layer> = serde_json::from_value(doc["layers"].clone()).unwrap();
    layout::solve(&mut ls, &[0, 1], []);
    assert_eq!(ls[1].exact(2), 280.);
}

#[test]
fn locked_update_preserves_ratio_unless_both_dimensions_are_explicit() {
    let mut l = Layer::new("Rectangle", 0);
    l.w = 200;
    l.h = 100;
    l.style.lock_ratio = true;
    let mut doc = json!({"layers":[l]});
    update_branch(&mut doc, 0, &json!({"w":83.5})).unwrap();
    let l: Layer = document::decode_at(&doc["layers"][0]).unwrap();
    assert_eq!(l.exact(3), 41.75);
    update_branch(&mut doc, 0, &json!({"w":50,"h":30})).unwrap();
    let l: Layer = document::decode_at(&doc["layers"][0]).unwrap();
    assert_eq!(l.exact(3), 30.);
    update_branch(&mut doc, 0, &json!({"h":120,"style":{"maximum":[100,0]}})).unwrap();
    let l: Layer = document::decode_at(&doc["layers"][0]).unwrap();
    assert_eq!([l.exact(2), l.exact(3)], [100., 60.]);
    assert!(update_branch(&mut doc, 0, &json!({"w":12,"style":{"minimum":[101,0]}})).is_err());
}

#[test]
fn mcp_vector_steps() {
    let mut d = commands::Document::blank();
    let mut l = Layer::new("Box", 0);
    l.kind = 2;
    l.w = 230;
    l.h = 193;
    l.filled = true;
    d.layers.push(l);
    d.order.push(0);
    let mut data = json!(d);
    edit(
        &mut data,
        &[
            json!({"op":"offset_path","id":0,"props":{"amount":-17}}),
            json!({"op":"simplify_path","id":0,"props":{"detail":50}}),
            json!({"op":"bend_path","id":0,"props":{"segment":0,"handles":[0.2,0.2,0.7,0.4]}}),
        ],
    )
    .unwrap();
    let result: commands::Document = serde_json::from_value(data.clone()).unwrap();
    document::validate(&result).unwrap();
    assert_eq!(result.layers[0].w, 196);
    assert!(result.layers[0].style.curves.is_some());
    data["layers"][0]["locked"] = json!(true);
    assert!(
        edit(
            &mut data,
            &[json!({"op":"offset_path","id":0,"props":{"amount":1}})]
        )
        .is_err()
    );
}

#[test]
fn mcp_shape_and_width_steps() {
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
    for (op, action, w) in [
        ("shape_builder", "extract", 50),
        ("boolean_path", "Union", 150),
    ] {
        let mut data = json!(doc);
        edit(&mut data,&[json!({"op":op,"ids":[0,1],"props":{"action":action,"points":[[70.,30.]]}}),json!({"op":"update","id":0,"props":{"stroke":true,"style":{"width_profile":6,"width_points":{"0":100,"5000":200,"10000":0}}}})]).unwrap();
        let d: commands::Document = document::decode_at(&data).unwrap();
        document::validate(&d).unwrap();
        assert_eq!(d.layers[0].w, w);
        assert_eq!(d.layers[0].style.width_at(0.25), 1.5);
    }
}

#[test]
fn mcp_width_points() {
    let mut d = commands::Document::blank();
    let mut l = Layer::new("Stroke", 0);
    l.kind = 2;
    l.stroke = true;
    l.style.weight = 10;
    d.layers.push(l);
    d.order.push(0);
    let mut data = json!(d);
    let step = |p: V| json!({"op":"edit_width","id":0,"props":p});
    edit(
        &mut data,
        &[
            step(json!({"action":"set","positions":[2000,5000,9000],"width":15})),
            step(json!({"action":"move","positions":[2000,5000],"delta":500})),
            step(json!({"action":"delete","positions":[2500]})),
        ],
    )
    .unwrap();
    let doc: commands::Document = document::decode_at(&data).unwrap();
    document::validate(&doc).unwrap();
    assert_eq!(
        doc.layers[0].style.width_points,
        [(5500, 150), (9000, 150)].into()
    );
    assert!(
        edit(
            &mut data,
            &[step(
                json!({"action":"move","positions":[5500],"delta":3600})
            )]
        )
        .is_err()
    );
}
#[test]
fn mcp_node_tools() {
    let mut d = commands::Document::blank();
    let mut l = Layer::new("Box", 0);
    l.kind = 2;
    l.w = 100;
    l.h = 100;
    l.filled = true;
    d.layers.push(l);
    d.order.push(0);
    for props in [
        json!({"action":"move","lasso":[[-1,-1],[10,-1],[10,10],[-1,10]],"delta":[5,5]}),
        json!({"action":"paint","seed":[0.5,0.5]}),
        json!({"action":"erase","nodes":[1]}),
        json!({"action":"cut","nodes":[2]}),
    ] {
        let mut data = json!(d);
        edit(
            &mut data,
            &[json!({"op":"edit_nodes","id":0,"props":props})],
        )
        .unwrap();
        let doc: commands::Document = document::decode_at(&data).unwrap();
        document::validate(&doc).unwrap();
        let l = &doc.layers[0];
        match props["action"].as_str().unwrap() {
            "paint" => assert_eq!(l.style.face_fills.len(), 1),
            "erase" => assert_eq!(l.points.len(), 4),
            "cut" => assert!(l.stroke && !l.filled),
            _ => assert!(l.points[0].0 > 0.),
        }
    }
}
