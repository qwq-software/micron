//! Variable operations on the transaction candidate. IDs are document IDs, not
//! row offsets. Mode switches and binding propagation use the editor resolvers.
use super::*;

pub(super) fn variable(doc: &mut V, step: &V) -> Result<(), String> {
    let mut vars: Vec<document::Variable> = document::decode_at(&doc["variables"])?;
    let id = step["id"].as_u64().ok_or("Expected numeric variable id")?;
    let fields = step["props"]
        .as_object()
        .ok_or("Expected variable properties")?;
    let create = step["op"] == "create_variable";
    if fields.is_empty()
        || fields.keys().any(|k| {
            !matches!(k.as_str(), "name" | "value" | "alias")
                && !(create && matches!(k.as_str(), "group" | "collection"))
        })
    {
        return Err("Invalid variable properties".into());
    }
    let existing = vars.iter().position(|v| v.id == id);
    let mut v = if create {
        if existing.is_some() {
            return Err("Duplicate variable id".into());
        }
        document::Variable {
            formula: None,
            collection: match fields.get("collection") {
                Some(v) => v
                    .as_str()
                    .ok_or("Expected collection name")?
                    .trim()
                    .to_owned(),
                None => document::default_collection(),
            },
            id,
            group: step["props"]["group"]
                .as_str()
                .ok_or("Expected group")?
                .into(),
            name: String::new(),
            alias: None,
            value: String::new(),
            modes: None,
        }
    } else {
        vars[existing.ok_or("Unknown variable id")?].clone()
    };
    if let Some(name) = fields.get("name") {
        v.name = name.as_str().ok_or("Expected name")?.trim().into()
    }
    if v.name.is_empty()
        || v.name.len() > 256
        || vars
            .iter()
            .any(|other| other.id != id && other.group == v.group && other.name == v.name)
    {
        return Err("Invalid or duplicate variable name".into());
    }
    if !matches!(
        v.property(),
        "Fill" | "Radius" | "Stroke" | "Height" | "Space" | "Weight" | "Font Size" | "Line Height"
    ) {
        return Err("Unsupported variable group".into());
    }
    if let Some(value) = fields.get("value") {
        if fields.get("alias").is_some_and(|a| !a.is_null()) {
            return Err("Use a value or alias, not both".into());
        }
        v.formula = None;
        v.alias = None;
        v.value = if v.property() == "Fill" {
            let raw = value.as_str().ok_or("Expected #RRGGBB")?;
            let hex = raw.strip_prefix('#').unwrap_or(raw);
            if hex.len() != 6 || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
                return Err("Expected #RRGGBB".into());
            }
            hex.to_ascii_uppercase()
        } else {
            value
                .as_u64()
                .filter(|n| *n <= 10000)
                .ok_or("Expected integer 0–10000")?
                .to_string()
        };
    }
    if let Some(alias) = fields.get("alias") {
        v.formula = None;
        v.alias = serde_json::from_value(alias.clone()).map_err(|_| "Invalid alias")?;
    }
    if let Some(index) = existing {
        vars[index] = v;
    } else {
        if v.alias.is_none() && v.value.is_empty() {
            return Err("Missing initial value or alias".into());
        }
        v.modes = vars.first().and_then(|first| first.modes.clone());
        if let Some(modes) = &mut v.modes {
            let source = v
                .alias
                .map(|a| {
                    vars.iter()
                        .find(|x| x.id == a)
                        .ok_or("Missing variable source")
                })
                .transpose()?;
            for (mode, item) in &mut modes.other {
                let value = if let Some(src) = source {
                    &src.modes
                        .as_ref()
                        .and_then(|m| m.other.get(mode))
                        .ok_or("Missing mode")?
                        .0
                } else {
                    &v.value
                };
                *item = (value.clone(), v.alias)
            }
        }
        vars.push(v);
    }
    if !document::resolve(&mut vars) || !document::valid_variables(&vars) {
        return Err("Invalid variable alias or mode".into());
    }
    doc["variables"] = json!(vars);
    Ok(())
}

pub(super) fn binding(doc: &mut V, id: usize, step: &V) -> Result<(), String> {
    if !doc["order"]
        .as_array()
        .is_some_and(|o| o.contains(&json!(id)))
        || doc["layers"][id]["locked"] != false
    {
        return Err("Expected active unlocked layer".into());
    }
    let var_id = step["value"].as_u64().ok_or("Expected variable id")?;
    let v: document::Variable = document::decode_at(
        doc["variables"]
            .as_array()
            .and_then(|vs| vs.iter().find(|v| v["id"] == var_id))
            .ok_or("Unknown variable id")?,
    )?;
    let bindings = doc["layers"][id]["bindings"]
        .as_object_mut()
        .ok_or("Invalid bindings")?;
    if step["op"] == "bind_variable" {
        bindings.insert(v.property().into(), json!(var_id));
    } else if bindings.get(v.property()) == Some(&json!(var_id)) {
        bindings.remove(v.property());
    } else {
        return Err("Layer does not use that variable".into());
    }
    Ok(())
}
