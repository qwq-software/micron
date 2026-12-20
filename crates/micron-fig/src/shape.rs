//! Parametric shapes retain their editable parameters. Straight strokes use a
//! zero-height network; their direction belongs to the transform, not the box.
use super::*;
use kiwi::Value::{Array, Enum, Float, Str, Uint};
use micron_document::document::{SLICE_KIND, SliceExport};
use micron_vector::shapes;
use std::f32::consts::TAU;
use write::obj;

const CAPS: [&str; 8] = [
    "NONE",
    "ROUND",
    "SQUARE",
    "ARROW_LINES",
    "ARROW_EQUILATERAL",
    "TRIANGLE_FILLED",
    "CIRCLE_FILLED",
    "DIAMOND_FILLED",
];
const FORMATS: [&str; 4] = ["PNG", "JPEG", "SVG", "PDF"];
pub(super) fn write(n: &mut kiwi::Fields, l: &Layer) -> Result<()> {
    if l.style.miter_angle.is_some() {
        n.insert("miterLimit", Float(l.miter_limit() as f32));
    }
    if let Some(dash) = &l.style.stroke_dash {
        n.insert(
            "dashPattern",
            Array(dash.iter().map(|&d| Float(d as f32)).collect()),
        );
    }
    if matches!(l.kind, 11..=13) {
        let [count, inner] = l
            .style
            .radial
            .unwrap_or([if l.kind == 12 { 5 } else { 3 }, 382]);
        n.insert("count", Uint(count as u32));
        if l.kind == 12 {
            n.insert("starInnerScale", Float(inner as f32 / 1000.));
        }
    }
    if let Some([a, s, r]) = l.style.arc {
        let start = (a as f32).to_radians();
        n.insert(
            "arcData",
            obj([
                ("startingAngle", Float(start)),
                ("endingAngle", Float(start + TAU * s as f32 / 100.)),
                ("innerRadius", Float(r as f32 / 100.)),
            ]),
        );
    }
    if let Some(ex) = &l.slice_export {
        let fmt = FORMATS.get(ex.format).ok_or(UNSUPPORTED)?;
        n.insert(
            "exportSettings",
            Array(vec![obj([
                ("imageType", Enum(fmt)),
                ("suffix", Str(ex.suffix.clone())),
                (
                    "constraint",
                    obj([
                        ("type", Enum("CONTENT_SCALE")),
                        ("value", Float(ex.scale as f32)),
                    ]),
                ),
            ])]),
        );
    }
    Ok(())
}
pub(super) fn read(n: &V, l: &mut Layer) -> Result<()> {
    if let Some(limit) = n.get("miterLimit").and_then(V::as_f32).filter(|v| *v >= 1.) {
        l.style.miter_angle = Some(
            (200. * limit.recip().asin().to_degrees())
                .round()
                .clamp(100., 18000.) as u16,
        );
    }
    if let Some(ds) = field(n, "dashPattern").as_array().filter(|v| !v.is_empty()) {
        l.style.stroke_dash = Some(
            ds.iter()
                .map(|x| x.as_f32().unwrap_or_default().round() as i32)
                .collect(),
        );
    }
    if matches!(l.kind, 12 | 13) {
        let count = num(n, "count", if l.kind == 12 { 5. } else { 3. }) as i32;
        let inner = (num(n, "starInnerScale", 0.382) * 1000.).round() as i32;
        shapes::radial(l, count, inner, l.radius);
    }
    if l.kind == 7
        && let Some(arc) = n.get("arcData")
    {
        let start = num(arc, "startingAngle", 0.);
        let sweep = (num(arc, "endingAngle", TAU) - start) / TAU;
        shapes::arc(
            l,
            start.to_degrees().round() as i32,
            (sweep * 100.).round() as i32,
            (num(arc, "innerRadius", 0.) * 100.).round() as i32,
        );
    }
    if l.kind == SLICE_KIND
        && let Some(ex) = field(n, "exportSettings")
            .as_array()
            .and_then(|a| a.first())
    {
        let constraint = field(ex, "constraint");
        if !matches!(str_at(constraint, "type"), "" | "CONTENT_SCALE") {
            return Err(UNSUPPORTED);
        }
        l.slice_export = Some(SliceExport {
            format: FORMATS
                .iter()
                .position(|&s| s == str_at(ex, "imageType"))
                .ok_or(UNSUPPORTED)?,
            scale: num(constraint, "value", 1.) as usize,
            suffix: str_at(ex, "suffix").into(),
        });
    }
    Ok(())
}

pub(super) fn line(
    n: &mut kiwi::Fields,
    l: &Layer,
    parent: Option<&Layer>,
    blobs: &mut Vec<V>,
) -> Result<()> {
    let length = shapes::length(l).filter(|&x| x > 0.).ok_or(UNSUPPORTED)? as f32;
    let (x, y) = micron_vector::screen(l, l.points[0], 1.);
    let (sin, cos) = (-(shapes::bearing(l) as f32)).to_radians().sin_cos();
    n.insert("size", obj([("x", Float(length)), ("y", Float(0.))]));
    n.insert(
        "transform",
        Transform([
            cos as f64,
            -sin as f64,
            l.exact(0) + x as f64,
            sin as f64,
            cos as f64,
            l.exact(1) + y as f64,
        ])
        .relative(parent),
    );
    let (ids, styles) = endpoint_styles(l)?;
    // Two vertices, one segment, no fill regions. The segment has zero tangents.
    let words = [
        2,
        1,
        0,
        ids[0],
        0,
        0,
        ids[1],
        100f32.to_bits(),
        0,
        0,
        0,
        0,
        0,
        1,
        0,
        0,
    ];
    n.insert(
        "vectorData",
        obj([
            ("vectorNetworkBlob", Uint(blobs.len() as u32)),
            (
                "normalizedSize",
                obj([("x", Float(100.)), ("y", Float(0.))]),
            ),
            ("styleOverrideTable", Array(styles)),
        ]),
    );
    blobs.push(obj([(
        "bytes",
        V::Bytes(words.into_iter().flat_map(u32::to_le_bytes).collect()),
    )]));
    Ok(())
}

pub(super) fn read_line(n: &V, l: &mut Layer, world: Transform, blobs: &[Vec<u8>]) -> Result<()> {
    let data = field(n, "vectorData");
    let mut ends = [l.style.cap; 2];
    if let Some(idx) = field(data, "vectorNetworkBlob").as_u32() {
        let bytes = blobs.get(idx as usize).ok_or(INVALID)?;
        // LINE geometry comes from the transform and size. Some producers
        // attach an extended network. Only read caps from known vertex slots.
        if bytes.len() < 12 {
            return Err(INVALID);
        }
        let word = |i: usize| u32::from_le_bytes(bytes[i * 4..i * 4 + 4].try_into().unwrap());
        if word(0) == 2 && word(1) == 1 {
            if bytes.len() < 64 {
                return Err(INVALID);
            }
            let ids = match [word(10), word(13)] {
                [0, 1] => [word(3), word(6)],
                [1, 0] => [word(6), word(3)],
                _ => return Err(INVALID),
            };
            ends = read_ends(data, ids, l.style.cap)?;
        }
    }
    l.kind = if ends.iter().any(|&v| v >= 3) { 14 } else { 9 };
    l.style.endpoints = Some(ends);
    let Transform([a, _, tx, c, _, ty]) = world;
    let len = num(field(n, "size"), "x", 0.) as f64;
    let dx = len * a;
    let dy = len * c;
    let w = dx.abs().max(1.);
    let h = dy.abs().max(1.);
    let x = tx + (dx - w) / 2.;
    let y = ty + (dy - h) / 2.;
    [l.x, l.y, l.w, l.h] = [x, y, w, h].map(|v| v.round() as i32);
    for (i, v) in [x, y, w, h].into_iter().enumerate() {
        l.set_fraction(i, v)
    }
    l.angle = 0;
    l.flip_x = false;
    l.flip_y = false;
    l.points = [-0.5, 0.5]
        .map(|s| ((0.5 + s * dx / w) as f32, (0.5 + s * dy / h) as f32))
        .to_vec();
    Ok(())
}

pub(super) fn endpoint_styles(l: &Layer) -> Result<([u32; 2], Vec<V>)> {
    let ends = l.style.endpoints.unwrap_or([l.style.cap; 2]);
    let mut styles = vec![];
    let mut ids = [0u32; 2];
    for (side, cap) in ends.into_iter().enumerate() {
        if cap != 0 {
            ids[side] = styles.len() as u32 + 1;
            styles.push(obj([
                ("styleID", Uint(ids[side])),
                ("strokeCap", Enum(CAPS.get(cap).ok_or(UNSUPPORTED)?)),
            ]));
        }
    }
    Ok((ids, styles))
}

pub(super) fn read_ends(data: &V, ids: [u32; 2], cap: usize) -> Result<[usize; 2]> {
    let mut ends = [cap; 2];
    for (side, id) in ids.into_iter().enumerate() {
        if id == 0 {
            continue;
        }
        if let Some(entry) = field(data, "styleOverrideTable")
            .as_array()
            .into_iter()
            .flatten()
            .find(|s| field(s, "styleID").as_u32() == Some(id))
        {
            ends[side] = CAPS
                .iter()
                .position(|&c| c == str_at(entry, "strokeCap"))
                .unwrap_or(cap);
        }
    }
    Ok(ends)
}
