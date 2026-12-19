//! Build a fresh design archive. Never copy an imported file's internal pages,
//! executable plugin metadata or stale preview into a different document.
use super::*;
use kiwi::Value::{Bool, Enum, Float, Str, Uint};
use micron_document::document::FONTS;

pub(super) fn obj<const N: usize>(fields: [(&str, V); N]) -> V {
    V::Object(fields.into_iter().collect())
}
pub(super) fn id(n: usize) -> V {
    obj([("sessionID", Uint(0)), ("localID", Uint(n as u32))])
}
pub(super) fn parent(owner: usize, order: usize) -> V {
    obj([
        ("guid", id(owner)),
        ("position", Str(format!("a{order:07}"))),
    ])
}
pub(super) fn matrix([a, b, x, c, d, y]: [f32; 6]) -> V {
    obj([
        ("m00", Float(a)),
        ("m01", Float(b)),
        ("m02", Float(x)),
        ("m10", Float(c)),
        ("m11", Float(d)),
        ("m12", Float(y)),
    ])
}
fn layout(n: &mut kiwi::Fields, l: &Layer, p: Option<&Layer>) -> Result<()> {
    let s = &l.style;
    for (key, index) in ["horizontalConstraint", "verticalConstraint"]
        .into_iter()
        .zip(s.constraints)
    {
        n.insert(
            key,
            Enum(["MIN", "MAX", "CENTER", "STRETCH", "SCALE"][index]),
        );
    }
    for (key, [x, y]) in [("minSize", s.minimum), ("maxSize", s.maximum)] {
        if [x, y] != [0, 0] {
            let vector = obj([("x", Float(x as f32)), ("y", Float(y as f32))]);
            n.insert(key, obj([("value", vector)]));
        }
    }
    n.insert("proportionsConstrained", Bool(s.lock_ratio));
    if s.prototype_fixed || s.prototype_sticky {
        n.insert(
            "scrollBehavior",
            Enum(if s.prototype_sticky {
                "STICKY_SCROLLS"
            } else {
                "FIXED_WHEN_CHILD_OF_SCROLLING_FRAME"
            }),
        );
    }
    if let Some(corners) = s.corners {
        n.insert("rectangleCornerRadiiIndependent", Bool(true));
        for (key, r) in CORNERS.into_iter().zip(corners) {
            n.insert(key, Float(r as f32));
        }
    }
    if l.flow > 2 {
        return Err("Unsupported FIG layout mode");
    }
    if l.flow != 0 {
        let main = usize::from(l.flow == 1);
        let [top, right, bottom, left] = s.insets.unwrap_or([s.padding; 4]);
        let align = [s.alignment % 3, s.alignment / 3].map(|i| ["MIN", "CENTER", "MAX"][i]);
        n.insert(
            "stackMode",
            Enum(if main == 1 { "VERTICAL" } else { "HORIZONTAL" }),
        );
        for (k, v) in [
            ("stackVerticalPadding", top),
            ("stackHorizontalPadding", left),
            ("stackPaddingRight", right),
            ("stackPaddingBottom", bottom),
            ("stackSpacing", l.gap),
            ("stackCounterSpacing", s.gap_y),
        ] {
            n.insert(k, Float(v as f32));
        }
        n.insert(
            "stackPrimaryAlignItems",
            Enum(if s.distribute {
                "SPACE_BETWEEN"
            } else {
                align[main]
            }),
        );
        n.insert(
            "stackCounterAlignItems",
            Enum(if s.text_baseline && main == 0 {
                "BASELINE"
            } else {
                align[1 - main]
            }),
        );
        if let Some(first) = s.first_on_top {
            n.insert("stackReverseZIndex", Bool(first));
        }
        for (key, axis) in [
            ("stackPrimarySizing", main),
            ("stackCounterSizing", 1 - main),
        ] {
            n.insert(
                key,
                Enum(if s.sizing[axis] == Size::Hug {
                    "RESIZE_TO_FIT"
                } else {
                    "FIXED"
                }),
            );
        }
        n.insert("stackWrap", Enum(if s.wrap { "WRAP" } else { "NO_WRAP" }));
    }
    if let Some(p) = p.filter(|p| p.flow != 0) {
        let main = usize::from(p.flow == 1);
        n.insert(
            "stackPositioning",
            Enum(if s.absolute { "ABSOLUTE" } else { "AUTO" }),
        );
        n.insert(
            "stackChildPrimaryGrow",
            Float(if s.sizing[main] == Size::Fill { 1. } else { 0. }),
        );
        n.insert(
            "stackChildAlignSelf",
            Enum(if s.sizing[1 - main] == Size::Fill {
                "STRETCH"
            } else {
                "AUTO"
            }),
        );
    }
    Ok(())
}
fn text(n: &mut kiwi::Fields, l: &Layer) {
    let s = &l.style;
    n.insert("textData", obj([("characters", Str(l.content.clone()))]));
    n.insert(
        "textAutoResize",
        Enum(match s.sizing {
            [Size::Hug, Size::Hug] => "WIDTH_AND_HEIGHT",
            [_, Size::Hug] => "HEIGHT",
            _ => "NONE",
        }),
    );
    n.insert("fontSize", Float(l.font_size as f32));
    n.insert(
        "textAlignHorizontal",
        Enum(["LEFT", "CENTER", "RIGHT"][s.text_align[0]]),
    );
    n.insert(
        "textAlignVertical",
        Enum(["TOP", "CENTER", "BOTTOM"][s.text_align[1]]),
    );
    n.insert(
        "textDecoration",
        Enum(["NONE", "UNDERLINE", "STRIKETHROUGH"][s.decoration]),
    );
    n.insert("paragraphSpacing", Float(s.paragraph as f32));
    for (k, v) in [("letterSpacing", s.tracking), ("lineHeight", s.line_height)] {
        if v != 0 {
            n.insert(
                k,
                obj([("value", Float(v as f32)), ("units", Enum("PIXELS"))]),
            );
        }
    }
    let family = FONTS[s.family];
    let style = match s.font_weight {
        0 if l.bold => "Bold",
        0 => "Regular",
        1..=149 => "Thin",
        150..=249 => "Extra Light",
        250..=349 => "Light",
        350..=449 => "Regular",
        450..=549 => "Medium",
        550..=649 => "Semi Bold",
        650..=749 => "Bold",
        750..=849 => "Extra Bold",
        _ => "Black",
    };
    if s.font_weight != 0 {
        n.insert(
            "fontVariations",
            V::Array(vec![obj([
                ("axisTag", Uint(u32::from_be_bytes(*b"wght"))),
                ("axisName", Str("Weight".into())),
                ("value", Float(s.font_weight as f32)),
            ])]),
        );
    }
    n.insert(
        "fontName",
        obj([
            ("family", Str(family.into())),
            ("style", Str(style.into())),
            (
                "postscript",
                Str(format!(
                    "{}-{}",
                    family.replace(' ', ""),
                    style.replace(' ', "")
                )),
            ),
        ]),
    );
}
pub fn export_with_preview(
    doc: &Document,
    preview: impl FnOnce() -> Result<Option<Vec<u8>>>,
) -> Result<Vec<u8>> {
    validate(doc).map_err(|_| INVALID)?;
    if doc.pages.is_empty() {
        return Err(INVALID);
    }
    if let Some(result) = roundtrip::update(doc)? {
        return match result {
            roundtrip::Output::Unchanged => Ok(doc.fig_source.as_deref().ok_or(INVALID)?.to_vec()),
            roundtrip::Output::Edited(file) => finish(*file, doc, preview),
        };
    }
    let mut file = figfile::parse_fig(include_bytes!("empty.fig")).map_err(|_| INVALID)?;
    let V::Object(message) = &mut file.node_changes else {
        return Err(INVALID);
    };
    let Some(V::Array(nodes)) = message.get_mut("nodeChanges") else {
        return Err(INVALID);
    };
    let V::Object(template) = nodes.remove(1) else {
        return Err(INVALID);
    };
    nodes.reserve(doc.pages.len() + doc.order.len());
    let timelines = 3 + doc.pages.len() + doc.layers.len();
    let animated: HashSet<_> = doc
        .order
        .iter()
        .map(|&i| &doc.layers[i])
        .filter(|l| !l.style.keys.is_empty())
        .map(|l| l.page)
        .collect();
    for (i, (name, bg)) in doc.pages.iter().zip(&doc.backgrounds).enumerate() {
        let mut page = template.clone();
        page.insert("guid", id(i + 3));
        page.insert("name", Str(name.clone()));
        page.insert("parentIndex", parent(0, i));
        page.insert("backgroundColor", appearance::rgba(bg.color, 100));
        page.insert("backgroundOpacity", Float(bg.opacity as f32 / 100.));
        page.insert("exportBackgroundDisabled", Bool(!bg.export));
        page.insert("backgroundEnabled", Bool(bg.visible));
        if animated.contains(&i) {
            motion::timeline(&mut page, timelines + i, bg.duration_ms);
        }
        nodes.push(V::Object(page));
    }
    let base = 3 + doc.pages.len();
    let mut next = timelines + doc.pages.len();
    let mut blobs = Vec::new();
    let mut images = appearance::Images::default();
    let plan = components::Plan::new(doc);
    for (order, &index) in doc.order.iter().enumerate() {
        if plan.inherited.contains(&index) {
            continue;
        }
        let l = &doc.layers[index];
        let p = l.parent.map(|i| &doc.layers[i]);
        let kind = match l.kind {
            1 if plan.linked.contains_key(&index) => "INSTANCE",
            1 if l.component => "SYMBOL",
            1 if l.is_group => "GROUP",
            1 => "FRAME",
            2 => "ROUNDED_RECTANGLE",
            3 | 9 | 10 | 14 | 15 => "VECTOR",
            11 | 13 => "REGULAR_POLYGON",
            12 => "STAR",
            micron_document::document::SLICE_KIND => "SLICE",
            4 => "TEXT",
            5 => "SECTION",
            7 => "ELLIPSE",
            _ => return Err(UNSUPPORTED),
        };
        let mut n = kiwi::Fields::new();
        n.insert("guid", id(base + index));
        n.insert("phase", Enum("CREATED"));
        n.insert("type", Enum(kind));
        if let Some(&source) = plan.linked.get(&index) {
            n.insert(
                "symbolData",
                obj([
                    ("symbolID", id(base + source)),
                    ("symbolOverrides", V::Array(vec![])),
                    ("uniformScaleFactor", Float(1.)),
                ]),
            );
        }
        n.insert("name", Str(l.name.clone()));
        n.insert(
            "parentIndex",
            parent(l.parent.map_or(3 + l.page, |i| base + i), order),
        );
        let (w, h) = (l.exact(2) as f32, l.exact(3) as f32);
        n.insert("size", obj([("x", Float(w)), ("y", Float(h))]));
        if matches!(l.kind, 3 | 10 | 15) {
            blobs.push(vector(&mut n, l, blobs.len())?);
        }
        // Editor transforms are about the center, archive matrices about the local origin.
        let (sin, cos) = (l.angle as f32).to_radians().sin_cos();
        let sx = if l.flip_x { -1. } else { 1. };
        let sy = if l.flip_y { -1. } else { 1. };
        let (a, b, c, d) = (sx * cos, -sy * sin, sx * sin, sy * cos);
        let local = |i| (l.exact(i) - p.map_or(0., |p| p.exact(i))) as f32;
        n.insert(
            "transform",
            matrix([
                a,
                b,
                local(0) + ((1. - a) * w - b * h) / 2.,
                c,
                d,
                local(1) + ((1. - d) * h - c * w) / 2.,
            ]),
        );
        n.insert("visible", Bool(l.visible));
        n.insert("locked", Bool(l.locked));
        n.insert("opacity", Float(l.opacity as f32 / 100.));
        n.insert("cornerRadius", Float(l.radius as f32));
        n.insert("frameMaskDisabled", Bool(!l.clip));
        layout(&mut n, l, p)?;
        if l.kind == 4 {
            text(&mut n, l);
        }
        images.paint(&mut n, l, &mut file.images)?;
        shape::write(&mut n, l)?;
        if matches!(l.kind, 9 | 14) {
            shape::line(&mut n, l, [local(0), local(1)], &mut blobs)?;
        }
        prototype::write(&mut n, l, base, &mut next);
        motion::write(&mut n, l, timelines + l.page, &mut next, nodes)?;
        nodes.push(V::Object(n));
    }
    message.insert("blobs", V::Array(blobs));
    finish(file, doc, preview)
}
fn finish(
    mut file: figfile::FigFile,
    doc: &Document,
    preview: impl FnOnce() -> Result<Option<Vec<u8>>>,
) -> Result<Vec<u8>> {
    if let Some((_, data)) = file
        .other_entries
        .iter_mut()
        .find(|(k, _)| k == "meta.json")
    {
        let mut meta: serde_json::Value = serde_json::from_slice(data).map_err(|_| INVALID)?;
        meta["file_name"] = doc.title.clone().into();
        *data = serde_json::to_vec(&meta).map_err(|_| INVALID)?;
    }
    if let Some(png) = preview()? {
        let (_, data) = file
            .other_entries
            .iter_mut()
            .find(|(k, _)| k == "thumbnail.png")
            .ok_or(INVALID)?;
        *data = png;
    }
    let bytes = figfile::write_fig(&file).map_err(|_| INVALID)?;
    if bytes.len() > LIMIT {
        return Err("FIG file exceeds 512 MiB");
    }
    Ok(bytes)
}

pub(super) fn vector(n: &mut kiwi::Fields, l: &Layer, index: usize) -> Result<V> {
    let (w, h) = (l.exact(2) as f32, l.exact(3) as f32);
    let (ends, styles) = if l.style.endpoints.is_some() && l.points.first() != l.points.last() {
        shape::endpoint_styles(l)?
    } else {
        ([0, 0], vec![])
    };
    n.insert(
        "vectorData",
        obj([
            ("vectorNetworkBlob", Uint(index as u32)),
            ("styleOverrideTable", V::Array(styles)),
            ("normalizedSize", obj([("x", Float(w)), ("y", Float(h))])),
        ]),
    );
    Ok(obj([("bytes", V::Bytes(network::encode(l, ends)?))]))
}
