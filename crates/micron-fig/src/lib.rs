//! Editable subset of FIG archives. No scripts are evaluated.
mod appearance;
mod components;
mod motion;
mod network;
mod prototype;
mod roundtrip;
mod shape;
mod write;
use kiwi::Value as V;
use micron_document::document::{Background, Document, Layer, Size, validate};
use std::collections::{HashMap, HashSet};
pub use write::export_with_preview;
pub fn export(doc: &Document) -> Result<Vec<u8>> {
    export_with_preview(doc, || Ok(None))
}
type Id = (u32, u32);
type Result<T> = std::result::Result<T, &'static str>;
const INVALID: &str = "Invalid FIG archive";
const UNSUPPORTED: &str = "Unsupported FIG layer or paint";
pub const LIMIT: usize = micron_document::document::MAX_PROJECT_BYTES;
fn field<'a>(v: &'a V, key: &str) -> &'a V {
    v.get(key).unwrap_or(&V::Null)
}
fn str_at<'a>(v: &'a V, key: &str) -> &'a str {
    field(v, key).as_str().unwrap_or("")
}
fn flag(v: &V, key: &str, default: bool) -> bool {
    field(v, key).as_bool().unwrap_or(default)
}
fn num(v: &V, key: &str, default: f32) -> f32 {
    field(v, key).as_f32().unwrap_or(default)
}
fn guid(v: &V) -> Result<Id> {
    identifier(field(v, "guid"))
}
fn identifier(g: &V) -> Result<Id> {
    Ok((
        field(g, "sessionID").as_u32().ok_or(INVALID)?,
        field(g, "localID").as_u32().ok_or(INVALID)?,
    ))
}
fn color(c: &V) -> Result<u32> {
    let mut rgb = 0;
    for k in ["r", "g", "b"] {
        let n = num(c, k, f32::NAN);
        if !(0.0..=1.0).contains(&n) {
            return Err(INVALID);
        }
        rgb = rgb * 256 + (n * 255.).round() as u32;
    }
    Ok(rgb)
}
const CORNERS: [&str; 4] = [
    "rectangleTopLeftCornerRadius",
    "rectangleTopRightCornerRadius",
    "rectangleBottomLeftCornerRadius",
    "rectangleBottomRightCornerRadius",
];
fn layout(n: &V, l: &mut Layer, parent_flow: usize) -> Result<()> {
    let s = &mut l.style;
    s.constraints =
        ["horizontalConstraint", "verticalConstraint"].map(|key| match str_at(n, key) {
            "MAX" | "FIXED_MAX" => 1,
            "CENTER" => 2,
            "STRETCH" => 3,
            "SCALE" => 4,
            _ => 0,
        });
    for (key, out) in [("minSize", &mut s.minimum), ("maxSize", &mut s.maximum)] {
        if let Some(v) = field(n, key).get("value") {
            *out = ["x", "y"].map(|axis| num(v, axis, 0.).round() as i32);
        }
    }
    s.lock_ratio = flag(n, "proportionsConstrained", false);
    s.prototype_fixed = str_at(n, "scrollBehavior") == "FIXED_WHEN_CHILD_OF_SCROLLING_FRAME";
    s.prototype_sticky = str_at(n, "scrollBehavior") == "STICKY_SCROLLS";
    s.text_baseline = str_at(n, "stackCounterAlignItems") == "BASELINE";
    s.first_on_top = field(n, "stackReverseZIndex").as_bool();
    if flag(n, "rectangleCornerRadiiIndependent", false) {
        s.corners = Some(CORNERS.map(|k| num(n, k, 0.).round() as i32));
    }
    l.flow = match str_at(n, "stackMode") {
        "VERTICAL" => 1,
        "HORIZONTAL" => 2,
        "" | "NONE" => 0,
        _ => return Err("Unsupported FIG layout mode"),
    };
    s.container = l.flow != 0;
    if s.container {
        let main = usize::from(l.flow == 1);
        let px = |k, d| num(n, k, d).round() as i32;
        let pad = num(n, "stackPadding", 0.);
        let top = px("stackVerticalPadding", pad);
        let left = px("stackHorizontalPadding", pad);
        s.insets = Some([
            top,
            px("stackPaddingRight", left as f32),
            px("stackPaddingBottom", top as f32),
            left,
        ]);
        l.gap = px("stackSpacing", 0.);
        s.gap_y = px("stackCounterSpacing", l.gap.max(0) as f32);
        s.wrap = str_at(n, "stackWrap") == "WRAP";
        s.distribute = str_at(n, "stackPrimaryAlignItems") == "SPACE_BETWEEN";
        let mut align = [0; 2];
        for (axis, key, alignment) in [
            (main, "stackPrimarySizing", "stackPrimaryAlignItems"),
            (1 - main, "stackCounterSizing", "stackCounterAlignItems"),
        ] {
            if str_at(n, key).starts_with("RESIZE_TO_FIT") {
                s.sizing[axis] = Size::Hug;
            }
            align[axis] = match str_at(n, alignment) {
                "CENTER" => 1,
                "MAX" => 2,
                _ => 0,
            };
        }
        s.alignment = align[0] + 3 * align[1];
    }
    if parent_flow != 0 {
        s.absolute = str_at(n, "stackPositioning") == "ABSOLUTE";
        let main = usize::from(parent_flow == 1);
        if !s.absolute && num(n, "stackChildPrimaryGrow", 0.) > 0. {
            s.sizing[main] = Size::Fill;
        }
        if !s.absolute && str_at(n, "stackChildAlignSelf") == "STRETCH" {
            s.sizing[1 - main] = Size::Fill;
        }
    }
    Ok(())
}
fn layer(
    n: &V,
    page: usize,
    origin: [f64; 2],
    parent_flow: usize,
    assets: &mut appearance::Assets<'_>,
) -> Result<Layer> {
    let mut l = Layer::new(str_at(n, "name"), page);
    l.kind = match str_at(n, "type") {
        "CODE_INSTANCE" | "SPEC_BLOCK" | "FRAME" | "GROUP" | "COMPONENT" | "SYMBOL"
        | "INSTANCE" => 1,
        "SECTION" => 5,
        "RECTANGLE" | "ROUNDED_RECTANGLE" => 2,
        "LINE" => 9,
        "VECTOR" if num(field(n, "size"), "y", -1.) == 0. => 9,
        "VECTOR" => 3,
        "REGULAR_POLYGON" => 13,
        "STAR" => 12,
        "SLICE" => micron_document::document::SLICE_KIND,
        "TEXT" => 4,
        "ELLIPSE" => 7,
        _ => return Err(UNSUPPORTED),
    };
    use micron_document::document::CanvasSheet;
    l.style.sheet = match str_at(n, "type") {
        "SPEC_BLOCK" => Some(CanvasSheet::Spec(String::new())),
        "CODE_INSTANCE" => Some(CanvasSheet::Code(String::new())),
        _ => None,
    };
    l.component = matches!(str_at(n, "type"), "SYMBOL" | "COMPONENT");
    l.is_group = str_at(n, "type") == "GROUP";
    layout(n, &mut l, parent_flow)?;
    let t = field(n, "transform");

    let [a, b, c, d] = [
        num(t, "m00", 1.),
        num(t, "m01", 0.),
        num(t, "m10", 0.),
        num(t, "m11", 1.),
    ]
    .map(f64::from);
    if [(a * a + c * c - 1.), (b * b + d * d - 1.), a * b + c * d]
        .iter()
        .any(|v| !v.is_finite() || v.abs() > 1e-5)
    {
        return Err("Unsupported FIG rotation or transform");
    }
    l.flip_y = a * d - b * c < 0.;
    l.angle = c.atan2(a).to_degrees().round() as i32;
    if l.flip_y && l.angle.abs() > 90 {
        l.flip_y = false;
        l.flip_x = true;
        l.angle -= l.angle.signum() * 180;
    }
    let size = field(n, "size");
    let (w, h) = (num(size, "x", 0.) as f64, num(size, "y", 0.) as f64);
    let h = if l.kind == 9 { 1. } else { h };
    let values = [
        origin[0] + num(t, "m02", 0.) as f64 + ((a - 1.) * w + b * h) / 2.,
        origin[1] + num(t, "m12", 0.) as f64 + ((d - 1.) * h + c * w) / 2.,
        w.max(1.),
        h.max(1.),
    ];
    if values.iter().any(|x| !x.is_finite() || x.abs() >= 1e7)
        || !w.is_finite()
        || !h.is_finite()
        || w < 0.
        || h < 0.
    {
        return Err(UNSUPPORTED);
    }
    [l.x, l.y, l.w, l.h] = values.map(|v| v.round() as i32);
    for (i, v) in values.into_iter().enumerate() {
        l.set_fraction(i, v)
    }
    l.visible = flag(n, "visible", true);
    l.locked = flag(n, "locked", false);
    l.opacity = (num(n, "opacity", 1.) * 100.).round() as i32;
    l.radius = num(n, "cornerRadius", 0.).round() as i32;
    l.clip = l.kind == 1 && !l.is_group && !flag(n, "frameMaskDisabled", false);
    assets.apply(n, &mut l)?;
    shape::read(n, &mut l)?;
    if l.kind == 4 {
        match str_at(n, "textAutoResize") {
            "WIDTH_AND_HEIGHT" => l.style.sizing = [Size::Hug; 2],
            "HEIGHT" => l.style.sizing[1] = Size::Hug,
            _ => {}
        }
        l.content = str_at(field(n, "textData"), "characters").into();
        l.font_size = num(n, "fontSize", 12.).round() as i32;
        let metric = |key| {
            let v = field(n, key);
            let value = num(v, "value", 0.);
            match str_at(v, "units") {
                "PIXELS" => value,
                "PERCENT" => value * l.font_size as f32 / 100.,
                _ => 0.,
            }
            .round() as i32
        };
        l.style.line_height = metric("lineHeight");
        l.style.tracking = metric("letterSpacing");
        l.style.paragraph = num(n, "paragraphSpacing", 0.).round() as i32;
        l.style.decoration = match str_at(n, "textDecoration") {
            "UNDERLINE" => 1,
            "STRIKETHROUGH" => 2,
            _ => 0,
        };
        let font = field(n, "fontName");
        let weight = str_at(font, "style").to_ascii_lowercase().replace(' ', "");
        l.bold = weight.contains("bold") || weight == "black";
        l.style.font_weight = match weight.as_str() {
            "thin" => 100,
            "extralight" => 200,
            "light" => 300,
            "medium" => 500,
            "semibold" => 600,
            "extrabold" => 800,
            "black" => 900,
            _ => 0,
        };
        if let Some(v) = field(n, "fontVariations")
            .as_array()
            .into_iter()
            .flatten()
            .find(|v| field(v, "axisTag").as_u32() == Some(u32::from_be_bytes(*b"wght")))
        {
            l.style.font_weight = num(v, "value", 0.).round() as i32;
        }
        l.style.family = micron_document::document::FONTS
            .iter()
            .position(|s| s.eq_ignore_ascii_case(str_at(font, "family")))
            .unwrap_or(0);
        l.style.text_align = [
            match str_at(n, "textAlignHorizontal") {
                "CENTER" => 1,
                "RIGHT" => 2,
                _ => 0,
            },
            match str_at(n, "textAlignVertical") {
                "CENTER" => 1,
                "BOTTOM" => 2,
                _ => 0,
            },
        ];
    }
    Ok(l)
}
pub fn import(bytes: &[u8]) -> Result<Document> {
    if bytes.len() > LIMIT {
        return Err("FIG file exceeds 512 MiB");
    }
    let file = figfile::parse_fig(bytes).map_err(|_| INVALID)?;
    if !matches!(file.product, figfile::Product::Design) {
        return Err(INVALID);
    }
    let (mut doc, _) = project(&file)?;
    doc.fig_source = Some(bytes.into());
    Ok(doc)
}

fn project(file: &figfile::FigFile) -> Result<(Document, HashMap<Id, usize>)> {
    let nodes = field(&file.node_changes, "nodeChanges")
        .as_array()
        .ok_or(INVALID)?;
    let mut children: HashMap<Id, Vec<&V>> = HashMap::new();
    let mut ids = HashSet::with_capacity(nodes.len());
    let mut root = None;
    let mut pending = Vec::new();
    for n in nodes {
        if str_at(n, "phase") == "REMOVED" {
            continue;
        }
        let id = guid(n)?;
        if !ids.insert(id) {
            return Err(INVALID);
        }
        let kind = str_at(n, "type");
        if kind == "CANVAS" && flag(n, "internalOnly", false) {
            pending.push(n);
        }
        if kind == "DOCUMENT" {
            if root.replace(id).is_some() {
                return Err(INVALID);
            }
        } else {
            children
                .entry(guid(field(n, "parentIndex"))?)
                .or_default()
                .push(n)
        }
    }
    for list in children.values_mut() {
        if list.len() > 32 {
            list.sort_by_cached_key(|n| str_at(field(n, "parentIndex"), "position"))
        } else {
            list.sort_by_key(|n| str_at(field(n, "parentIndex"), "position"))
        }
    }
    // Library masters can live on an internal page. Materialize their
    // descendants at each reference without exposing the library as a page.
    let mut hidden = HashSet::new();
    while let Some(n) = pending.pop() {
        let id = guid(n)?;
        if hidden.insert(id)
            && let Some(list) = children.get(&id)
        {
            pending.extend(list)
        }
    }
    let mut indices = HashMap::with_capacity(ids.len());
    drop(ids);
    let mut links = vec![];
    let mut instances = vec![];
    let mut assets = appearance::Assets::new(&file.images);
    let mut doc = Document::blank();
    doc.pages.clear();
    doc.backgrounds.clear();
    if let Some((_, data)) = file.other_entries.iter().find(|(k, _)| k == "meta.json")
        && let Ok(meta) = serde_json::from_slice::<serde_json::Value>(data)
        && let Some(title) = meta["file_name"].as_str()
    {
        doc.title = title.into()
    }
    for canvas in children.remove(&root.ok_or(INVALID)?).unwrap_or_default() {
        if flag(canvas, "internalOnly", false) {
            continue;
        }
        if str_at(canvas, "type") != "CANVAS" {
            return Err(INVALID);
        }
        let page = doc.pages.len();
        if page >= 500 {
            return Err("FIG document too complex");
        }
        doc.pages.push(str_at(canvas, "name").into());
        let mut bg = Background::default();
        if let Some(ms) = motion::duration(canvas) {
            bg.duration_ms = ms;
        }
        if let Some(c) = canvas.get("backgroundColor") {
            bg.color = color(c)?
        }
        bg.opacity = (num(canvas, "backgroundOpacity", 1.) * 100.).round() as u8;
        bg.export = !flag(canvas, "exportBackgroundDisabled", false);
        bg.visible = flag(canvas, "backgroundEnabled", true);
        doc.backgrounds.push(bg);
        let mut stack = vec![(canvas, None, [0., 0.], 0, None::<&V>)];
        while let Some((n, parent, origin, depth, owner)) = stack.pop() {
            let mut child_key = guid(n)?;
            let mut child_owner = owner;
            let (next, pos) = if depth == 0 {
                (None, origin)
            } else {
                if depth > 100 || doc.layers.len() >= micron_document::document::MAX_LAYERS {
                    return Err("FIG document too complex");
                }
                let mut l = layer(
                    n,
                    page,
                    origin,
                    parent.map_or(0, |i: usize| doc.layers[i].flow),
                    &mut assets,
                )?;
                if l.kind == 3 {
                    network::read(n, &mut l, &file.blobs)?;
                } else if l.kind == 9 {
                    match shape::read_line(n, &mut l, origin, &file.blobs) {
                        Err(UNSUPPORTED) => {
                            l.kind = 3;
                            network::read(n, &mut l, &file.blobs)?;
                        }
                        other => other?,
                    }
                }
                motion::read(n, &mut l, &children)?;
                l.parent = parent;
                let i = doc.layers.len();
                if let Some(symbol) = owner {
                    l.component = false;
                    for v in field(symbol, "symbolOverrides")
                        .as_array()
                        .into_iter()
                        .flatten()
                    {
                        if let Some([g]) = field(field(v, "guidPath"), "guids")
                            .as_array()
                            .map(Vec::as_slice)
                            && identifier(g)? == child_key
                        {
                            components::apply_override(&mut l, v)?;
                        }
                    }
                } else {
                    indices.insert(child_key, i);
                }
                let pos = [l.exact(0), l.exact(1)];
                if str_at(n, "type") == "INSTANCE" {
                    let symbol = field(n, "symbolData");
                    let master = identifier(field(symbol, "symbolID"))?;
                    if hidden.contains(&master) && !children.contains_key(&child_key) {
                        child_key = master;
                        child_owner = Some(symbol);
                    } else {
                        l.instance = true;
                        instances.push((i, master, symbol));
                    }
                }
                if n.get("prototypeInteractions").is_some() {
                    links.push((i, n));
                }
                doc.order.push(i);
                doc.layers.push(l);
                (Some(i), pos)
            };
            if let Some(list) = children.get(&child_key) {
                for &child in list.iter().rev() {
                    stack.push((child, next, pos, depth + 1, child_owner))
                }
            }
        }
    }
    for (i, n) in links {
        prototype::read(n, &mut doc.layers[i], &indices);
    }
    components::expand(&mut doc, instances, &indices)?;
    if doc.pages.is_empty() {
        return Err(INVALID);
    }
    validate(&doc).map_err(|_| INVALID)?;
    Ok((doc, indices))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn doc(l: Layer) -> Document {
        let mut d = Document::blank();
        d.title = "图形".into();
        d.layers.push(l);
        d.order.push(0);
        d
    }
    fn reopen(l: Layer) -> Layer {
        let d = import(&export(&doc(l)).unwrap()).unwrap();
        assert_eq!(d.title, "图形");
        d.layers.into_iter().next().unwrap()
    }
    #[test]
    fn stacked_solid_paints_preserve_visibility_and_order() {
        let mut l = Layer::new("Stack", 0);
        l.stroke = false;
        l.style.weight = 9;
        l.style.stroke_color = 0x123456;
        l.style.gradient = 1;
        for (kind, color, hidden) in [
            (0, 0xaabbcc, false),
            (0, 0x231122, true),
            (1, 0x332211, false),
            (1, 0x123abc, true),
        ] {
            l.style.paints.push(micron_document::document::Paint {
                kind,
                color,
                hidden,
                alpha: 37,
                width: if kind == 1 { 9 } else { 2 },
                x: 0,
                y: 4,
                blur: 8,
            });
        }
        let out = reopen(l.clone());
        assert!(!out.stroke && out.filled);
        assert_eq!(out.style.gradient, 1);
        assert_eq!(out.style.stroke_color, l.style.stroke_color);
        assert!(out.style.paints == l.style.paints);
    }
    #[test]
    fn gradient_stop_opacity_is_independent_of_paint_opacity() {
        for kind in [1, 2] {
            let mut l = Layer::new("Fade", 0);
            l.style.gradient = kind;
            l.style.stops = vec![(25, 0x0000ff)];
            l.style.stop_alpha = vec![0, 45, 100];
            l.style.alpha = 70;
            let out = reopen(l);
            assert_eq!(out.style.stop_alpha, [0, 45, 100]);
            assert_eq!(out.style.alpha, 70);
        }
    }
    #[test]
    fn transformed_gradient_and_effects() {
        let mut l = Layer::new("Gradient", 0);
        l.angle = 35;
        l.flip_x = true;
        l.x = -10;
        l.set_fraction(0, -10.25);
        l.style.gradient = 1;
        l.style.gradient_angle = 57;
        l.style.stops = vec![(25, 0x789abc)];
        l.style.end_color = 0x996644;
        l.style.alpha = 56;
        l.style.cap = 2;
        l.style.blend = Some("soft-light".into());
        l.style.corner_smoothing = 42;
        l.stroke = true;
        l.style.stroke_join = 2;
        l.style.stroke_position = 2;
        l.add_effect(1);
        l.add_effect(2);
        let out = reopen(l.clone());
        assert_eq!(out.angle, 35);
        assert!(out.flip_x);
        assert_eq!(out.exact(0), -10.25);
        assert_eq!(out.exact(1), 0.);
        assert_eq!(out.style.gradient_angle, 57);
        assert_eq!(out.style.stops, l.style.stops);
        assert_eq!(out.style.end_color, l.style.end_color);
        assert_eq!(out.style.alpha, 56);
        assert_eq!(out.style.cap, 2);
        assert_eq!(out.style.blend, l.style.blend);
        assert_eq!(out.style.corner_smoothing, 42);
        assert_eq!(out.style.stroke_position, 2);
        assert_eq!(out.style.stroke_join, 2);
        assert!(out.effect_stack() == l.effect_stack());
    }
    #[test]
    fn editable_cubic_and_compound_rings() {
        let mut l = Layer::new("Path", 0);
        l.kind = 3;
        l.points = vec![(0., 0.), (1., 0.), (1., 1.), (0., 0.)];
        l.style.curves = Some([(0, [0.25, 0.5, 0.75, 0.5])].into());
        let out = reopen(l.clone());
        assert_eq!(out.points, l.points);
        assert_eq!(out.style.curves, l.style.curves);
        l.points.clear();
        l.style.curves = None;
        l.style.contours = Some(vec![
            vec![[0., 0.], [1., 0.], [1., 1.], [0., 1.], [0., 0.]],
            vec![[0.25, 0.25], [0.25, 0.75], [0.75, 0.75], [0.25, 0.25]],
        ]);
        assert_eq!(reopen(l.clone()).style.contours, l.style.contours);
    }
    #[test]
    fn truncated_network_is_rejected() {
        let mut l = Layer::new("Path", 0);
        l.kind = 3;
        l.points = vec![(0., 0.), (1., 1.)];
        let bytes = export(&doc(l)).unwrap();
        let mut file = figfile::parse_fig(&bytes).unwrap();
        let V::Object(message) = &mut file.node_changes else {
            panic!()
        };
        message.insert(
            "blobs",
            V::Array(vec![write::obj([("bytes", V::Bytes(vec![0; 7]))])]),
        );
        assert_eq!(
            import(&figfile::write_fig(&file).unwrap()).err(),
            Some(INVALID)
        );
    }
}

#[cfg(test)]
mod parity {
    use super::*;
    use micron_document::document::Key;
    #[test]
    fn independent_channels_layout_and_type() {
        let mut l = Layer::new("Text", 0);
        l.kind = 4;
        l.filled = true;
        l.stroke = true;
        l.content = "Sample".into();
        l.style.font_weight = 525;
        l.style.minimum = [20, 15];
        l.style.maximum = [300, 400];
        l.style.lock_ratio = true;
        l.style.prototype_sticky = true;
        l.style.miter_angle = Some(4500);
        let mut keys = vec![];
        for track in [1, 2, 3, 4, 5, 6, 7, 8, 14, 15, 16, 17] {
            let mut k = Key::from_layer(&l, 450);
            k.track = track;
            match track {
                1 => {
                    k.x += 15;
                    k.y -= 18
                }
                2 => {
                    k.w += 30;
                    k.h += 10
                }
                3 => k.angle = 37,
                4 => k.opacity = 41,
                5 => {
                    k.fill = 0xffa3d7;
                    k.fill_alpha = 25
                }
                6 => {
                    k.stroke_color = 0x0102ab;
                    k.stroke_alpha = 82
                }
                7 => k.weight = 4,
                8 => k.radius = 3,
                _ => k.corners[track - 14] = 11,
            }
            keys.push(k);
        }
        let mut last = keys[0];
        last.ms = 950;
        last.x += 30;
        keys.push(last);
        l.style.keys = keys;
        let mut d = Document::blank();
        d.layers.push(l.clone());
        d.order.push(0);
        let out = import(&export(&d).unwrap()).unwrap();
        let s = &out.layers[0].style;
        assert_eq!(s.font_weight, 525);
        assert_eq!(s.minimum, l.style.minimum);
        assert_eq!(s.maximum, l.style.maximum);
        assert!(s.prototype_sticky && s.lock_ratio);
        assert_eq!(s.miter_angle, l.style.miter_angle);
        assert_eq!(s.keys, l.style.keys);
    }
}
