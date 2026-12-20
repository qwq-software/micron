//! Declarative HTML and SVG. Script execution is forbidden; all I/O goes through resources.
//! Resolve the cascade once, then use Taffy to freeze CSS boxes into world coordinates.
mod css;
mod native;
mod resources;
mod vector;
use html5ever::{parse_document, tendril::TendrilSink};
use markup5ever_rcdom::{Handle, NodeData, RcDom};
use micron_document::document::{self, Bitmap, Document, Layer};
use simplecss::{AttributeOperator, Element, PseudoClass, StyleSheet};
use std::cell::Cell;
use taffy::prelude::*;

pub const LIMIT: usize = 16 << 20;
const LARGE: &str = "HTML exceeds import limits";
const INVALID: &str = "Invalid HTML document";
type Result<T> = std::result::Result<T, &'static str>;

struct Node {
    handle: Handle,
    parent: Option<usize>,
    previous: Option<usize>,
    depth: usize,
}
impl Node {
    fn tag(&self) -> &str {
        match &self.handle.data {
            NodeData::Element { name, .. } => name.local.as_ref(),
            _ => "",
        }
    }
    fn attr(&self, key: &str) -> Option<String> {
        let NodeData::Element { attrs, .. } = &self.handle.data else {
            return None;
        };
        attrs
            .borrow()
            .iter()
            .find(|a| a.name.local.as_ref() == key)
            .map(|a| a.value.to_string())
    }
    fn text(&self) -> String {
        let mut s = String::new();
        for child in self.handle.children.borrow().iter() {
            if let NodeData::Text { contents } = &child.data {
                s.push_str(&contents.borrow())
            }
        }
        s
    }
}
#[derive(Clone, Copy)]
struct Match<'a> {
    nodes: &'a [Node],
    id: usize,
    budget: &'a Cell<usize>,
}
impl Match<'_> {
    fn step(&self, id: Option<usize>) -> Option<Self> {
        self.budget.set(self.budget.get().saturating_sub(1));
        if self.budget.get() == 0 {
            return None;
        }
        Some(Self { id: id?, ..*self })
    }
}
impl Element for Match<'_> {
    fn parent_element(&self) -> Option<Self> {
        self.step(self.nodes[self.id].parent)
    }
    fn prev_sibling_element(&self) -> Option<Self> {
        self.step(self.nodes[self.id].previous)
    }
    fn has_local_name(&self, name: &str) -> bool {
        self.nodes[self.id].tag().eq_ignore_ascii_case(name)
    }
    fn attribute_matches(&self, key: &str, op: AttributeOperator<'_>) -> bool {
        let NodeData::Element { attrs, .. } = &self.nodes[self.id].handle.data else {
            return false;
        };
        attrs
            .borrow()
            .iter()
            .any(|a| a.name.local.as_ref() == key && op.matches(&a.value))
    }
    fn pseudo_class_matches(&self, p: PseudoClass<'_>) -> bool {
        matches!(p, PseudoClass::FirstChild) && self.nodes[self.id].previous.is_none()
    }
}

fn flatten(root: Handle) -> Result<Vec<Node>> {
    let mut nodes = vec![Node {
        handle: root,
        parent: None,
        previous: None,
        depth: 0,
    }];
    let mut i = 0;
    while i < nodes.len() {
        let depth = nodes[i].depth + 1;
        let handle = nodes[i].handle.clone();
        let mut previous = None;
        if nodes[i].tag() == "input" {
            let field = &nodes[i];
            let kind = field.attr("type").unwrap_or_default().to_ascii_lowercase();
            let visible = match kind.as_str() {
                "password" => field.attr("placeholder"),
                "hidden" | "file" | "checkbox" | "radio" | "image" => None,
                _ => field
                    .attr("value")
                    .filter(|s| !s.is_empty())
                    .or_else(|| field.attr("placeholder")),
            };
            if let Some(text) = visible {
                if nodes.len() >= 30000 || depth > 64 {
                    return Err(LARGE);
                }
                nodes.push(Node {
                    handle: markup5ever_rcdom::Node::new(NodeData::Text {
                        contents: std::cell::RefCell::new(text.into()),
                    }),
                    parent: Some(i),
                    previous: None,
                    depth,
                });
            }
        }
        for child in handle.children.borrow().iter() {
            if !matches!(child.data, NodeData::Element { .. } | NodeData::Text { .. }) {
                continue;
            }
            if nodes.len() >= 30000 || depth > 64 {
                return Err(LARGE);
            }
            nodes.push(Node {
                handle: child.clone(),
                parent: Some(i),
                previous,
                depth,
            });
            if matches!(child.data, NodeData::Element { .. }) {
                previous = Some(nodes.len() - 1)
            }
        }
        i += 1;
    }
    Ok(nodes)
}

#[derive(Default)]
struct Images {
    fonts: Option<SvgFonts>,
    cache: micron_document::bitmaps::BitmapCache<[u8; 32], { 96 << 20 }>,
}
impl Images {
    fn load(&mut self, uri: String) -> Result<Bitmap> {
        self.decode(&Self::data_bytes(&uri)?)
    }
    fn data_bytes(uri: &str) -> Result<Vec<u8>> {
        use base64::Engine;
        let (head, data) = uri.split_once(',').ok_or(INVALID)?;
        let bytes = if head.ends_with(";base64") {
            base64::engine::general_purpose::STANDARD
                .decode(data)
                .map_err(|_| INVALID)?
        } else {
            percent_encoding::percent_decode_str(data).collect()
        };
        Ok(bytes)
    }
    fn decode(&mut self, bytes: &[u8]) -> Result<Bitmap> {
        let key = {
            use sha2::Digest;
            <[u8; 32]>::from(sha2::Sha256::digest(bytes))
        };
        let fonts = self.fonts;
        self.cache
            .get_or_decode(key, LARGE, |budget| resources::decode(bytes, fonts, budget))
    }
}

fn extend_timeline(doc: &mut Document) {
    if let Some(ms) = doc
        .layers
        .iter()
        .filter_map(|l| l.style.keys.last().map(|k| k.ms))
        .max()
    {
        doc.backgrounds[0].duration_ms = doc.backgrounds[0]
            .duration_ms
            .max(((ms.clamp(0, 20000) + 999) / 1000) * 1000);
    }
}

fn reopen(nodes: &[Node], mut doc: Document) -> Result<Document> {
    let mut owner = vec![None; nodes.len()];
    let mut images = Images::default();
    for (i, n) in nodes.iter().enumerate() {
        owner[i] = n.parent.and_then(|p| owner[p]);
        if n.tag() == "g"
            && let Some(data) = n.attr("data-drawing")
        {
            let id = doc.layers.len();
            if id >= 10000 || n.attr("data-index").and_then(|v| v.parse().ok()) != Some(id) {
                return Err(INVALID);
            }
            let mut layer = crate::drawing(&data).ok_or(INVALID)?;
            if let Some(motion) = n.attr("data-motion") {
                (layer.style.motion_origin, layer.style.keys) =
                    serde_json::from_str(&motion).map_err(|_| INVALID)?;
            }
            if let Some(value) = n.attr("data-typography") {
                layer.style.typography = serde_json::from_str(&value).map_err(|_| INVALID)?;
            }
            if let Some(data) = n.attr("data-path-style") {
                let s = &mut layer.style;
                (
                    s.explicit_contours,
                    s.stroke_dash,
                    s.miter_angle,
                    s.endpoints,
                ) = serde_json::from_str(&data).map_err(|_| INVALID)?;
            }
            if let Some(width) = n.attr("data-stroke-milli") {
                layer.style.stroke_milli = Some(width.parse().map_err(|_| INVALID)?);
            }
            if let Some(gradient) = n.attr("data-gradient") {
                let style = &mut layer.style;
                (style.gradient_space, style.stop_alpha) =
                    serde_json::from_str(&gradient).map_err(|_| INVALID)?;
            }
            if let Some(trim) = n.attr("data-trim") {
                (layer.style.trim_start, layer.style.trim_end) =
                    serde_json::from_str(&trim).map_err(|_| INVALID)?;
            }
            layer.style.lock_ratio = n.attr("data-lock-ratio").as_deref() == Some("true");
            if let Some(extra) = n.attr("data-geometry") {
                let style = &mut layer.style;
                (
                    style.text_baseline,
                    style.include_strokes,
                    style.first_on_top,
                    style.regions,
                ) = serde_json::from_str(&extra).map_err(|_| INVALID)?;
            }
            doc.layers.push(layer);
            doc.order.push(id);
            owner[i] = Some(id);
        } else if n.tag() == "image"
            && let Some(id) = owner[i]
            && let Some(uri) = n.attr("href")
        {
            if !uri.starts_with("data:image/") {
                return Err(INVALID);
            }
            doc.layers[id].style.bitmap = Some(images.load(uri)?);
        }
    }
    if doc.layers.is_empty() {
        return Err(INVALID);
    }
    extend_timeline(&mut doc);
    document::validate(&doc).map_err(|_| INVALID)?;
    Ok(doc)
}

// A data URL contains its own comma. Consume the URL before the descriptor.
fn candidates(mut set: &str) -> impl Iterator<Item = String> + '_ {
    std::iter::from_fn(move || {
        set = set.trim_start_matches(|c: char| c == ',' || c.is_ascii_whitespace());
        if set.is_empty() {
            return None;
        }
        let end = set
            .find(|c: char| c.is_ascii_whitespace())
            .unwrap_or(set.len());
        let url = &set[..end];
        set = if url.ends_with(',') {
            &set[end..]
        } else {
            set[end..].split_once(',').map_or("", |(_, rest)| rest)
        };
        Some(url.trim_end_matches(',').to_owned())
    })
}

pub type SvgFonts = fn(bool) -> resvg::usvg::Options<'static>;
pub const SVG_LIMIT: usize = 1 << 20;

// Standalone SVG never enters the HTML resource loader.
pub fn read_svg(bytes: &[u8], fonts: SvgFonts) -> Result<Document> {
    if bytes.len() > SVG_LIMIT {
        return Err(LARGE);
    }
    let xml =
        resvg::usvg::roxmltree::Document::parse(std::str::from_utf8(bytes).map_err(|_| INVALID)?)
            .map_err(|_| INVALID)?;
    if !xml.root_element().has_tag_name("svg") {
        return Err(INVALID);
    }
    let mut images = Images {
        fonts: Some(fonts),
        ..Default::default()
    };
    let mut doc = Document::blank();
    doc.title = "SVG".into();
    let mut frame = Layer::new("SVG", 0);
    frame.kind = 1;
    frame.filled = false;
    let budget = Cell::new(8_000_000);
    match images.convert(bytes).ok_or(INVALID)? {
        vector::Artwork::Raster(image) => {
            (frame.w, frame.h) = (image.w as i32, image.h as i32);
            frame.filled = true;
            frame.style.bitmap = Some(image);
            doc.layers.push(frame);
        }
        vector::Artwork::Vector(art) => {
            frame.w = art.size[0].round().max(1.) as i32;
            frame.h = art.size[1].round().max(1.) as i32;
            doc.layers.push(frame);
            for (rank, child) in art.place(0, &doc.layers[0], &budget).enumerate() {
                let mut child = child?;
                child.style.rank = rank;
                doc.layers.push(child);
            }
        }
    }
    doc.order = (0..doc.layers.len()).collect();
    extend_timeline(&mut doc);
    document::validate(&doc).map_err(|_| INVALID)?;
    Ok(doc)
}

pub fn read(bytes: &[u8], path: Option<&std::path::Path>) -> Result<(Document, usize)> {
    read_with_fonts(bytes, path, None)
}
pub fn read_with_fonts(
    bytes: &[u8],
    path: Option<&std::path::Path>,
    fonts: Option<SvgFonts>,
) -> Result<(Document, usize)> {
    if bytes.len() > LIMIT || bytes.iter().filter(|&&c| c == b'<').count() > 60000 {
        return Err(LARGE);
    }
    let source = std::str::from_utf8(bytes)
        .map_err(|_| INVALID)?
        .trim_start_matches('\u{feff}');
    let dom = parse_document(RcDom::default(), Default::default()).one(source);
    let nodes = flatten(dom.document.clone())?;

    let mut doc = Document::blank();
    doc.title = "HTML".into();
    for n in &nodes {
        match n.tag() {
            "body" if n.attr("data-micron").as_deref() == Some("1") => {
                return reopen(&nodes, doc).map(|d| (d, 0));
            }
            "title" => doc.title = n.text().trim().chars().take(128).collect(),
            _ => {}
        }
    }
    let mut assets = resources::Resources::new(path, &nodes);
    assets.images.fonts = fonts;
    let mut sources = assets.sheet(&nodes)?;
    let motion = css::motion::Rules::extract(&mut sources.text)?;
    let mut animations = Vec::new();
    let sheet = &sources.text;
    // A comma-separated rule expands into one declaration list per selector.
    if sheet.len() > 512 * 1024
        || sheet.split('}').any(|block| {
            block.split_once('{').is_some_and(|(selector, body)| {
                selector.len() > 1024 || selector.split(',').count() > 64 || body.len() > 32768
            })
        })
    {
        return Err(LARGE);
    }
    let css = StyleSheet::parse(sheet);
    if css.rules.len().saturating_mul(nodes.len()) > 8_000_000 {
        return Err(LARGE);
    }
    let budget = Cell::new(8_000_000);
    let mut tree = TaffyTree::<(f32, f32)>::new();
    let mut placed: Vec<(NodeId, css::Font)> = Vec::new();
    let mut parents = vec![None; nodes.len()];
    let mut stacking = Vec::new();
    let mut vectors = Vec::new();
    let mut tokens = css::Tokens::default();
    let mut vector_count = 0;
    let mut point_count = 0;
    let mut pictures = std::collections::HashMap::<usize, Vec<String>>::new();
    for (id, n) in nodes.iter().enumerate() {
        let tag = n.tag();
        let parent = n.parent.and_then(|i| parents[i]);
        if tag != "body" && parent.is_none() {
            continue;
        }
        if tag == "source" {
            // Only unconditional sources can be selected without a browser viewport.
            if let Some(p) = n.parent
                && nodes[p].tag() == "picture"
                && n.attr("media").is_none()
                && let Some(set) = n.attr("srcset")
            {
                let urls = pictures.entry(p).or_default();
                urls.extend(candidates(&set).take(2usize.saturating_sub(urls.len())));
            }
            continue;
        }
        if matches!(
            tag,
            "script"
                | "style"
                | "title"
                | "noscript"
                | "head"
                | "link"
                | "meta"
                | "iframe"
                | "object"
                | "template"
                | "embed"
                | "audio"
                | "video"
        ) || n.attr("hidden").is_some()
            || (tag == "input"
                && n.attr("type")
                    .is_some_and(|s| s.eq_ignore_ascii_case("hidden")))
        {
            continue;
        }
        let inherited = parent
            .map(|i: usize| placed[i].1.clone())
            .unwrap_or_default();
        let mut z = 0;
        let (mut layer, style, font, measure) = if let NodeData::Text { contents } = &n.handle.data
        {
            if contents.borrow().len() > 256 * 1024 {
                return Err(LARGE);
            }
            let content = contents
                .borrow()
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" ");
            if content.is_empty() {
                continue;
            }
            let (l, measure) = inherited.text(content);
            (l, Style::default(), inherited, Some(measure))
        } else {
            let el = Match {
                nodes: &nodes,
                id,
                budget: &budget,
            };
            let Some((mut l, mut style, font, animation)) = css::resolve(
                el,
                &css,
                inherited,
                &mut z,
                &sources,
                &mut assets,
                &mut tokens,
            )?
            else {
                continue;
            };
            animations.push((placed.len(), animation));
            let art = match tag {
                "img" => {
                    let srcset = n.attr("srcset").unwrap_or_default();
                    let mut candidates = n
                        .parent
                        .and_then(|p| pictures.remove(&p))
                        .into_iter()
                        .flatten()
                        .chain(n.attr("src"))
                        .chain(n.attr("data-src"))
                        .chain(candidates(&srcset))
                        .filter(|s| !s.trim().is_empty())
                        .take(6)
                        .peekable();
                    let requested = candidates.peek().is_some();
                    let result = candidates.find_map(|src| assets.artwork(&src));
                    if requested && result.is_none() {
                        assets.missed += 1
                    }
                    result
                }
                "svg" => {
                    let result = assets.inline_svg(n);
                    if result.is_none() {
                        assets.missed += 1
                    }
                    result
                }
                _ => None,
            };
            if let Some(art) = art {
                let [w, h] = match art {
                    vector::Artwork::Raster(image) => {
                        let size = [image.w as f32, image.h as f32];
                        l.style.bitmap = Some(image);
                        l.filled = true;
                        size
                    }
                    vector::Artwork::Vector(v) => {
                        let size = v.size;
                        vector_count += v.count();
                        point_count += v.points();
                        if point_count > 200_000 {
                            return Err(LARGE);
                        }
                        vectors.push((placed.len(), v));
                        l.clip = true;
                        size
                    }
                };
                if style.size.width.is_auto() && style.size.height.is_auto() {
                    style.size.width = length(w)
                }
                style.aspect_ratio.get_or_insert(w / h);
            }
            // Resolve the missing dimension for both replaced and block elements.
            if let Some(ratio) = style.aspect_ratio {
                use taffy::util::MaybeResolve;
                let fixed = |d: Dimension| d.maybe_resolve(None, |_, _| 0.);
                if style.size.height.is_auto()
                    && let Some(width) = fixed(style.size.width)
                {
                    style.size.height = length((width / ratio).clamp(0., 100000.));
                } else if style.size.width.is_auto()
                    && let Some(height) = fixed(style.size.height)
                {
                    style.size.width = length((height * ratio).clamp(0., 100000.));
                }
            }
            (l, style, font, None)
        };
        if placed.len() + vector_count >= 10000 || budget.get() == 0 {
            return Err(LARGE);
        }
        layer.parent = parent;
        let node = match measure {
            Some(m) => tree.new_leaf_with_context(style, m),
            None => tree.new_leaf(style),
        }
        .map_err(|_| INVALID)?;
        if let Some(i) = parent {
            tree.add_child(placed[i].0, node).map_err(|_| INVALID)?;
        }
        if tag != "svg" {
            parents[id] = Some(placed.len());
        }
        placed.push((node, font));
        doc.layers.push(layer);
        stacking.push(z);
    }
    if doc.layers.len() < 2 && !doc.layers.first().is_some_and(|l| l.filled) {
        return Err("No visible HTML content");
    }
    tree.compute_layout_with_measure(
        placed[0].0,
        Size {
            width: AvailableSpace::Definite(1440.),
            height: AvailableSpace::MaxContent,
        },
        |inputs, _, ctx, style| {
            taffy::compute_leaf_layout(
                inputs,
                style,
                |_, _| 0.,
                |known, space| {
                    let Some(&(natural, line)) = ctx.as_deref() else {
                        return Size::ZERO;
                    };
                    let width = known
                        .width
                        .unwrap_or_else(|| match space.width {
                            AvailableSpace::Definite(w) => w.min(natural),
                            AvailableSpace::MinContent => line / 2.,
                            _ => natural,
                        })
                        .max(1.);
                    Size {
                        width,
                        height: known
                            .height
                            .unwrap_or_else(|| (natural / width).ceil() * line),
                    }
                },
            )
        },
    )
    .map_err(|_| INVALID)?;
    let mut children = vec![Vec::new(); placed.len()];
    for (i, (node, _)) in placed.iter().enumerate() {
        let b = tree.layout(*node).map_err(|_| INVALID)?;
        let (x, y) = if let Some(p) = doc.layers[i].parent {
            children[p].push(i);
            (doc.layers[p].x, doc.layers[p].y)
        } else {
            (0, 0)
        };
        let parent_flow = doc.layers[i].parent.map_or(0, |id| doc.layers[id].flow);
        let l = &mut doc.layers[i];
        l.x = x.saturating_add(b.location.x as i32);
        l.y = y.saturating_add(b.location.y as i32);
        l.w = (b.size.width as i32).max(1);
        l.h = (b.size.height as i32).max(1);
        native::layout(l, tree.style(*node).map_err(|_| INVALID)?, b, parent_flow);
    }
    for (id, anim) in animations {
        anim.apply(&mut doc.layers[id], &placed[id].1, &motion, &budget)?;
    }
    for (parent, art) in vectors {
        for child in art.place(parent, &doc.layers[parent], &budget) {
            let child = child?;
            children[parent].push(doc.layers.len());
            children.push(Vec::new());
            stacking.push(0);
            doc.layers.push(child);
        }
    }
    // Keep source order for equal z-index; each subtree paints as one unit.
    for siblings in &mut children {
        for (rank, &child) in siblings.iter().enumerate() {
            doc.layers[child].style.rank = rank;
        }
        siblings.sort_by_key(|&i| stacking[i]);
    }
    let mut stack = vec![0];
    while let Some(i) = stack.pop() {
        doc.order.push(i);
        stack.extend(children[i].iter().rev().copied());
    }
    tokens.finish(&mut doc);
    extend_timeline(&mut doc);
    document::validate(&doc).map_err(|_| INVALID)?;
    Ok((doc, assets.missed))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn import(bytes: &[u8]) -> Result<Document> {
        read(bytes, None).map(|v| v.0)
    }
    #[test]
    fn imported_type_survives_editable_html() {
        let d=import(br#"<p style="text-indent:1em;font:20px 'Missing Family', serif;font-variation-settings:'wdth' 93.5;font-kerning:none;font-variant:small-caps">Text</p>"#).unwrap();
        let mut l = d.layers.into_iter().find(|l| l.kind == 4).unwrap();
        assert_eq!(l.font_name(), "Missing Family");
        let t = &l.style.typography;
        assert_eq!(t.indent, 20);
        assert_eq!(t.axes["wdth"], 93500);
        assert!(t.no_kerning && t.small_caps);
        l.parent = None;
        l.style.typography.family = Some("O'Brien & Co".into());
        let mut svg =
            String::from(r#"<svg xmlns="http://www.w3.org/2000/svg" width="200" height="50">"#);
        crate::begin(&mut svg, 0, &l).unwrap();
        svg.push_str("</g></svg>");
        let out = import(&crate::page(&svg)).unwrap();
        assert_eq!(out.layers[0].style.typography, l.style.typography);
    }
    #[test]
    fn stylesheet_components_layout_and_cascade() {
        let doc=import(br#"<!doctype html><title>Demo &amp; test</title>
        <style>body{width:640px} .card {display:flex; gap:12px; padding:16px; background:#abcdef;border-radius:8px} .card > button{width:100px;height:40px;color:red!important} #save{background:#345678}</style>
        <section class="card" data-component="Card"><button id="save" style="color:blue;font-size:18px">Save &amp; go</button><button>Cancel</button></section>
        <script>throw 1</script><div style="display:none">Secret</div>"#).unwrap();
        assert_eq!(doc.title, "Demo & test");
        assert_eq!(doc.layers.len(), 6);
        let card = &doc.layers[1];
        assert!(card.component);
        assert_eq!(
            (card.w, card.h, card.fill, card.radius),
            (640, 72, 0xabcdef, 8)
        );
        let first = &doc.layers[2];
        assert_eq!(
            (first.x, first.y, first.fill, first.parent),
            (16, 16, 0x345678, Some(1))
        );
        assert_eq!(doc.layers[3].x, 128);
        let label = &doc.layers[4];
        assert_eq!(label.content, "Save & go");
        assert_eq!(
            (label.kind, label.font_size, label.fill, label.parent),
            (4, 18, 0xff0000, Some(2))
        );
        assert_eq!(doc.order, [0, 1, 2, 4, 3, 5]);
    }
    #[test]
    fn bounded_and_static() {
        assert_eq!(import("<div>".repeat(80).as_bytes()).err(), Some(LARGE));
        assert!(import(b"<script>alert('x')</script>").is_err());
        assert!(import(&[0xff]).is_err());
        let doc =
            import(b"<img src='file:///private.png'><iframe src='https://example.org'></iframe>")
                .unwrap();
        assert_eq!(doc.layers.len(), 2);
        assert!(doc.layers[1].style.bitmap.is_none());
    }
    #[test]
    fn wide_page() {
        let html = format!(
            "<style>.item{{height:24px;color:#456}}</style>{}",
            "<div class=item>Row</div>".repeat(1000)
        );
        let start = std::time::Instant::now();
        let doc = import(html.as_bytes()).unwrap();
        assert_eq!(doc.layers.len(), 2001);
        assert_eq!(doc.layers[0].h, 24000);
        eprintln!("2001 layers in {:?}", start.elapsed());
    }
}

#[test]
fn scoped_styles() {
    let (d,_)=read(br#"<style>:root{--brand:#123456;--gap:12px}.c{display:flex;gap:var(--gap);background:var(--brand);border-radius:1px 2px 3px 4px;box-shadow:1px 4px 12px -2px rgba(0, 0, 0, 0.5);letter-spacing:2px;text-decoration:underline}</style><div class=c><span style='--brand:#fedcba;color:var(--brand)'>A</span><span style='color:var(--absent,var(--brand))'>B</span></div>"#,None).unwrap();
    let card = &d.layers[1];
    assert_eq!((card.fill, card.gap), (0x123456, 12));
    assert_eq!(card.style.corners, Some([1, 2, 4, 3]));
    assert!(card.shadow);
    assert_eq!(card.style.effect, 1);
    assert_eq!(
        (card.style.blur, card.style.spread, card.style.strength),
        (12, -2, 50)
    );
    assert_eq!((d.layers[4].fill, d.layers[5].fill), (0xfedcba, 0x123456));
    assert_eq!(
        (d.layers[4].style.tracking, d.layers[5].style.decoration),
        (2, 1)
    );
}

#[test]
fn form_text_is_editable_and_private_values_are_excluded() {
    let (d,_)=read(br#"<input value='Hello'><input type=hidden value='secret'><input type=password value='secret' placeholder='Password'>"#,None).unwrap();
    assert_eq!(
        d.layers
            .iter()
            .filter(|l| l.kind == 4)
            .map(|l| l.content.as_str())
            .collect::<Vec<_>>(),
        ["Hello", "Password"]
    );
}
