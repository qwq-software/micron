//! Decode and validate a single path edit against the transaction's working document.
use super::*;
use micron_vector::width::{apply, base, points, set_width, shift};
use micron_vector::{
    Operation, Point, closed, compound, cut, erased, inside, moved, path_copy, screen,
};
pub(super) fn edit(doc: &V, id: usize, s: &V) -> Result<Layer, String> {
    let layers = doc["layers"].as_array().ok_or("Missing layers")?;
    let order = doc["order"].as_array().ok_or("Missing order")?;
    if !order.contains(&json!(id))
        || id >= layers.len()
        || layers[id]["page"] != doc["page"]
        || order
            .iter()
            .filter_map(V::as_u64)
            .any(|j| layers.get(j as usize).is_some_and(|l| l["parent"] == id))
    {
        return Err("Expected active leaf on this page".into());
    }
    let mut parent = Some(id);
    let mut seen = std::collections::HashSet::new();
    while let Some(j) = parent {
        let l = layers.get(j).ok_or("Invalid ancestor")?;
        if !seen.insert(j) || l["locked"] == true {
            return Err("Locked or cyclic path".into());
        }
        parent = l["parent"].as_u64().map(|v| v as usize);
    }
    let l: Layer = document::decode_at(&layers[id])?;
    let p = &s["props"];
    let operation = match s["op"].as_str() {
        Some("edit_width") => return edit_width(&l, p).map_err(str::to_owned),
        Some("edit_nodes") => return edit_nodes(&l, p),
        Some("offset_path") => Operation::Offset(
            p["amount"].as_f64().ok_or("Expected amount")?,
            match p.get("join") {
                None => false,
                Some(v) if v == "round" => true,
                Some(v) if v == "square" => false,
                _ => return Err("Expected square or round".into()),
            },
        ),
        Some("simplify_path") => Operation::Simplify(
            p["detail"]
                .as_u64()
                .filter(|v| *v <= 100)
                .ok_or("Expected detail 0..100")? as u8,
        ),
        Some("bend_path") => Operation::Bend(
            p["segment"].as_u64().ok_or("Expected segment")? as usize,
            p.get("handles")
                .map(|v| {
                    serde_json::from_value(v.clone())
                        .map_err(|_| "Expected four handle coordinates")
                })
                .transpose()?,
        ),
        _ => return Err("Unknown path operation".into()),
    };
    operation.apply(&l).map_err(str::to_owned)
}
fn edit_nodes(source: &Layer, p: &serde_json::Value) -> Result<Layer, String> {
    if source.locked || source.instance || source.style.bitmap.is_some() {
        return Err("Expected editable path".into());
    }
    let multi = compound::multiple(source);
    let points = compound::nodes(source).ok_or("Expected editable path")?;
    if !(2..=1025).contains(&points.len()) {
        return Err("Invalid vertex count".into());
    }
    let count = points.len() - usize::from(!multi && closed(&points));
    let action = p["action"].as_str().ok_or("Expected node action")?;
    if multi && !matches!(action, "move" | "erase") {
        return Err("Unsupported compound operation".into());
    }
    if action == "paint" {
        let seed: [f64; 2] = document::decode_at(&p["seed"])?;
        if !seed.iter().all(|x| (0.0..=1.0).contains(x)) {
            return Err("Expected normalized seed".into());
        }
        let mut l = path_copy(source.clone()).ok_or("Expected editable path")?;
        faces::toggle(&mut l, seed).map_err(str::to_owned)?;
        return Ok(l);
    }
    let ids: Vec<usize> = if let Some(poly) = p.get("lasso") {
        let mut poly: Vec<Point> = document::decode_at(poly)?;
        if !(3..=2048).contains(&poly.len()) {
            return Err("Invalid lasso".into());
        }
        poly.push(poly[0]);
        (0..count)
            .filter(|&j| inside(&poly, screen(source, points[j], 1.)))
            .collect()
    } else {
        document::decode_at(&p["nodes"])?
    };
    if ids.is_empty() || ids.len() > count || ids.iter().any(|&j| j >= count) {
        return Err("Invalid nodes".into());
    }
    match action {
        "move" => {
            let [dx, dy]: [f32; 2] = document::decode_at(&p["delta"])?;
            if !dx.is_finite() || !dy.is_finite() {
                return Err("Invalid delta".into());
            }
            moved(source, &ids, dx, dy)
        }
        "erase" => erased(source, &ids),
        "cut" if ids.len() == 1 => cut(source, ids[0]),
        _ => None,
    }
    .ok_or_else(|| "Unsupported node operation".into())
}
fn edit_width(l: &Layer, p: &serde_json::Value) -> Result<Layer, &'static str> {
    if !micron_vector::width::editable(l) {
        return Err("Select an unbranched stroke");
    }
    if !l.style.valid_width_profile() {
        return Err("Invalid width profile");
    }
    let mut keys: Vec<u16> = serde_json::from_value(p["positions"].clone())
        .map_err(|_| "Expected width point positions")?;
    let n = keys.len();
    keys.sort_unstable();
    keys.dedup();
    if n == 0 || n > document::Style::MAX_WIDTH_POINTS || n != keys.len() || keys[n - 1] > 10000 {
        return Err("Invalid width point positions");
    }
    let mut map = points(l);
    match p["action"].as_str() {
        Some("set") => set_width(
            &mut map,
            &keys,
            p["width"].as_f64().ok_or("Expected width")? as f32,
            base(l),
        )?,
        _ if keys.iter().any(|k| !map.contains_key(k)) => return Err("Unknown width point"),
        Some("delete") => map.retain(|k, _| !keys.contains(k)),
        Some("move") => {
            let delta = p["delta"]
                .as_i64()
                .filter(|d| (-10000..=10000).contains(d))
                .ok_or("Invalid width delta")? as i32;
            let (next, moved) = shift(&map, &keys, delta);
            if moved[0] as i32 - keys[0] as i32 != delta {
                return Err("Width points cannot cross");
            }
            map = next;
        }
        _ => return Err("Invalid width action"),
    }
    let mut result = l.clone();
    apply(&mut result, map);
    Ok(result)
}
