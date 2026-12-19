//! Manual property tracks. The visible node consumes a KEYFRAME expression.
//! Track nodes live on the internal canvas and use microseconds.
use super::*;
use kiwi::Value::{Array, Bool, Enum, Float, Int64, Str, Uint64};
use micron_document::document::Key;
use std::collections::BTreeMap;
use write::{id, obj, parent};

const FIELDS: [(&str, usize); 12] = [
    ("MOTION_TRANSLATION_X", 1),
    ("MOTION_TRANSLATION_Y", 1),
    ("WIDTH", 2),
    ("HEIGHT", 2),
    ("MOTION_ROTATION", 3),
    ("OPACITY", 4),
    ("STROKE_WEIGHT", 7),
    ("CORNER_RADIUS", 8),
    ("RECTANGLE_TOP_LEFT_CORNER_RADIUS", 14),
    ("RECTANGLE_TOP_RIGHT_CORNER_RADIUS", 15),
    ("RECTANGLE_BOTTOM_LEFT_CORNER_RADIUS", 16),
    ("RECTANGLE_BOTTOM_RIGHT_CORNER_RADIUS", 17),
];
const EASE: [&str; 4] = ["LINEAR", "IN_CUBIC", "OUT_CUBIC", "INOUT_CUBIC"];

// Paint and effect properties carry expressions on the paint itself.
const NESTED: [(&str, &str, usize); 6] = [
    ("fillPaints", "colorVar", 5),
    ("strokePaints", "colorVar", 6),
    ("fillPaints", "opacityVar", 5),
    ("strokePaints", "opacityVar", 6),
    ("effects", "radiusVar", 9),
    ("effects", "spreadVar", 10),
];
fn sample(l: &Layer, k: &Key, i: usize) -> V {
    if i < FIELDS.len() {
        return obj([("floatValue", Float(value(l, k, i)))]);
    }
    let v = match i - FIELDS.len() {
        0 => return obj([("colorValue", appearance::rgba(k.fill, 100))]),
        1 => return obj([("colorValue", appearance::rgba(k.stroke_color, 100))]),
        2 => k.fill_alpha as f32 / 100.,
        3 => k.stroke_alpha as f32 / 100.,
        4 => k.blur as f32,
        _ => k.spread as f32,
    };
    obj([("floatValue", Float(v))])
}
fn value(l: &Layer, k: &Key, i: usize) -> f32 {
    match i {
        0 => (k.x - l.x) as f32,
        1 => (k.y - l.y) as f32,
        2 => k.w as f32,
        3 => k.h as f32,
        4 => ((k.angle as f32) - (l.angle as f32)).to_radians(),
        5 => k.opacity as f32 / 100.,
        6 => k.weight as f32,
        7 => k.radius as f32,
        _ => k.corners[i - 8] as f32,
    }
}
fn easing(k: &Key) -> V {
    if let Some(curve) = k.curve {
        let [x, y, u, v] = curve.map(|a| Float(a as f32 / 1000.));
        let handles = obj([("p1x", x), ("p1y", y), ("p2x", u), ("p2y", v)]);
        obj([
            ("easingType", Enum("CUSTOM_CUBIC")),
            ("easingValue", obj([("bezierEasing", handles)])),
        ])
    } else {
        obj([("easingType", Enum(EASE[k.ease]))])
    }
}
fn binding(base: V, ty: &'static str, track: usize, timeline: usize) -> V {
    let manual = obj([
        ("keyframeTrackId", obj([("guid", id(track))])),
        ("timelineDefId", id(timeline)),
    ]);
    let parameter = obj([
        ("type", Enum("MANUAL")),
        ("value", obj([("manual", manual)])),
    ]);
    let params = obj([("parameters", Array(vec![parameter]))]);
    let parameter_type = Enum("KEYFRAME_TRACK_PARAMETER_DATA");
    let args = Array(vec![
        obj([
            ("value", base),
            ("dataType", Enum(ty)),
            ("resolvedDataType", Enum(ty)),
        ]),
        obj([
            ("value", obj([("keyframeTrackParameterValue", params)])),
            ("dataType", parameter_type.clone()),
            ("resolvedDataType", parameter_type),
        ]),
    ]);
    let expr = obj([
        ("expressionFunction", Enum("KEYFRAME")),
        ("expressionArguments", args),
    ]);
    obj([
        ("dataType", Enum("EXPRESSION")),
        ("resolvedDataType", Enum(ty)),
        ("value", obj([("expressionValue", expr)])),
    ])
}
pub(super) fn timeline(page: &mut kiwi::Fields, id_num: usize, duration: i32) {
    let data = obj([
        ("durationUs", Uint64(duration as u64 * 1000)),
        ("defaultTimeline", Bool(true)),
    ]);
    let entry = obj([("id", id(id_num)), ("data", data)]);
    page.insert(
        "timelineDefinitions",
        obj([("entries", Array(vec![entry]))]),
    );
}
pub(super) fn write(
    n: &mut kiwi::Fields,
    l: &Layer,
    timeline: usize,
    next: &mut usize,
    nodes: &mut Vec<V>,
) -> Result<()> {
    if l.style.keys.is_empty() {
        return Ok(());
    }
    let mut entries = vec![];
    let base = Key::from_layer(l, 0);
    let tracks = FIELDS
        .map(|(_, t)| t)
        .into_iter()
        .chain(NESTED.map(|(_, _, t)| t));
    for (i, track) in tracks.enumerate() {
        let mut keys = BTreeMap::new();
        for k in &l.style.keys {
            if k.track == track {
                keys.insert(k.ms, k);
            } else if k.track == 0 && track <= 4 {
                keys.entry(k.ms).or_insert(k);
            }
        }
        if keys.is_empty() {
            continue;
        }
        if *next + keys.len() > 250_000 {
            return Err("FIG document too complex");
        }
        let owner = *next;
        let initial = sample(l, &base, i);
        let ty = if initial.get("colorValue").is_some() {
            "COLOR"
        } else {
            "FLOAT"
        };
        let data = binding(initial, ty, owner, timeline);
        if i < FIELDS.len() {
            entries.push(obj([
                ("variableField", Enum(FIELDS[i].0)),
                ("variableData", data),
            ]));
        } else {
            let (key, attr, _) = NESTED[i - FIELDS.len()];
            let Some(Array(items)) = n.get_mut(key) else {
                continue;
            };
            let Some(V::Object(item)) = items.first_mut() else {
                continue;
            };
            if attr == "colorVar" && item.get("color").is_none() {
                continue;
            }
            item.insert(attr, data);
        }
        *next += 1;
        nodes.push(obj([
            ("guid", id(owner)),
            ("phase", Enum("CREATED")),
            ("type", Enum("KEYFRAME_TRACK")),
            ("parentIndex", parent(2, owner)),
            ("name", Str("Keyframe Track".into())),
            ("visible", Bool(true)),
            ("keyframeOperation", Enum("SET")),
        ]));
        for (ms, k) in keys {
            let v = obj([("value", sample(l, k, i)), ("valueType", Enum(ty))]);
            nodes.push(obj([
                ("guid", id(*next)),
                ("phase", Enum("CREATED")),
                ("type", Enum("KEYFRAME")),
                ("parentIndex", parent(owner, ms as usize)),
                ("name", Str("Keyframe".into())),
                ("visible", Bool(true)),
                ("timelinePosition", Int64(ms as i64 * 1000)),
                ("keyframeValue", v),
                ("easingData", easing(k)),
            ]));
            *next += 1;
        }
    }
    if !entries.is_empty() {
        n.insert(
            "parameterConsumptionMap",
            obj([("entries", Array(entries))]),
        );
    }
    Ok(())
}

pub(super) fn duration(canvas: &V) -> Option<i32> {
    let defs = field(field(canvas, "timelineDefinitions"), "entries").as_array()?;
    let data = field(defs.first()?, "data");
    match field(data, "durationUs") {
        Uint64(us) if (1_000_000..=20_000_000).contains(us) => {
            Some(us.div_ceil(1_000_000) as i32 * 1000)
        }
        _ => None,
    }
}
fn manual(entry: &V) -> Option<Id> {
    let expr = field(field(entry, "value"), "expressionValue");
    if str_at(expr, "expressionFunction") != "KEYFRAME" {
        return None;
    }
    let arg = field(expr, "expressionArguments").as_array()?.get(1)?;
    let params = field(field(arg, "value"), "keyframeTrackParameterValue");
    let p = field(params, "parameters").as_array()?.first()?;
    let manual = field(field(p, "value"), "manual");
    guid(field(manual, "keyframeTrackId")).ok()
}
pub(super) fn read(n: &V, l: &mut Layer, children: &HashMap<Id, Vec<&V>>) -> Result<()> {
    let mut keys = BTreeMap::new();
    let entries = field(field(n, "parameterConsumptionMap"), "entries")
        .as_array()
        .into_iter()
        .flatten();
    let props = entries.filter_map(|e| {
        let i = FIELDS
            .iter()
            .position(|f| f.0 == str_at(e, "variableField"))?;
        Some((i, FIELDS[i].1, field(e, "variableData")))
    });
    let nested = NESTED
        .into_iter()
        .enumerate()
        .filter_map(|(i, (key, attr, track))| {
            Some((
                FIELDS.len() + i,
                track,
                field(n, key).as_array()?.first()?.get(attr)?,
            ))
        });
    let mut seen = HashSet::new();
    for (i, track, data) in props.chain(nested) {
        let Some(frames) = manual(data).and_then(|id| children.get(&id)) else {
            continue;
        };
        if !seen.insert(i) || frames.len() > 20001 {
            return Err(UNSUPPORTED);
        }
        for frame in frames {
            if str_at(frame, "type") != "KEYFRAME" {
                continue;
            }
            let ms = match field(frame, "timelinePosition") {
                Int64(t) if (0..=20_000_000).contains(t) => (*t / 1000) as i32,
                V::Null => 0,
                _ => return Err(UNSUPPORTED),
            };
            let raw = field(field(frame, "keyframeValue"), "value");
            let v = if i == 12 || i == 13 {
                color(field(raw, "colorValue"))? as f32
            } else {
                num(raw, "floatValue", f32::NAN)
            };
            if !v.is_finite() || v.abs() > 20_000_000. {
                return Err(INVALID);
            }
            let k = keys
                .entry((ms, track))
                .or_insert_with(|| Key::from_layer(l, ms));
            k.track = track;
            let ease = field(frame, "easingData");
            k.ease = EASE
                .iter()
                .position(|&s| s == str_at(ease, "easingType"))
                .unwrap_or_default();
            if let Some(b) = field(ease, "easingValue").get("bezierEasing") {
                k.curve = Some(
                    ["p1x", "p1y", "p2x", "p2y"]
                        .map(|key| (num(b, key, 0.) * 1000.).round() as u16),
                );
            }
            let a = v.round() as i32;
            match i {
                0 => k.x = l.x + a,
                1 => k.y = l.y + a,
                2 => k.w = a,
                3 => k.h = a,
                4 => k.angle = l.angle.saturating_add(v.to_degrees().round() as i32),
                5 => k.opacity = (v * 100.).round() as i32,
                6 => k.weight = a,
                7 => k.radius = a,
                8..=11 => k.corners[i - 8] = a,
                12 => k.fill = a as u32,
                13 => k.stroke_color = a as u32,
                14 => k.fill_alpha = (v * 100.).round() as i32,
                15 => k.stroke_alpha = (v * 100.).round() as i32,
                16 => k.blur = a,
                _ => k.spread = a,
            }
        }
    }
    l.style.keys = keys.into_values().collect();
    Ok(())
}
