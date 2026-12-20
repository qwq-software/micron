//! CSS subset for static design import. Rules arrive in specificity and source order.
use super::*;
pub(super) mod motion;
mod tokens;
mod typography;
use simplecss::DeclarationTokenizer;
pub(super) use tokens::Tokens;

// simplecss accepts CSS2 identifiers. Adapt custom property names only at
// declaration boundaries; never rewrite values such as URLs or var() references.
pub(super) fn normalize(css: &str) -> String {
    let mut out = String::with_capacity(css.len());
    let mut start = 0;
    let mut quote = None;
    let mut escape = false;
    let mut depth = 0usize;
    let append = |out: &mut String, part: &str| {
        if let Some(rest) = part.trim_start().strip_prefix("--") {
            out.push_str("micron-var-");
            out.push_str(rest)
        } else {
            out.push_str(part)
        }
    };
    let mut comment = false;
    let bytes = css.as_bytes();
    for (i, c) in css.char_indices() {
        if comment {
            if c == '/' && bytes[i - 1] == b'*' {
                comment = false;
            }
            continue;
        }
        if escape {
            escape = false;
            continue;
        }
        if c == '\\' {
            escape = true;
            continue;
        }
        if let Some(q) = quote {
            if c == q {
                quote = None;
            }
            continue;
        }
        if matches!(c, '\'' | '"') {
            quote = Some(c);
            continue;
        }
        if c == '/' && bytes.get(i + 1) == Some(&b'*') {
            comment = true;
            continue;
        }
        // A bare slash stops CSS2 tokenization (ratios, grid placement).
        // Shield it only at top level, leaving url(), comments and strings alone.
        if depth == 0 && c == '/' {
            append(&mut out, &css[start..i]);
            out.push_str("'\u{e001}'");
            start = i + 1;
            continue;
        }
        // simplecss stops at the first closing parenthesis of a function.
        // Shield nested closers until the declaration has been tokenized.
        if c == '(' {
            depth += 1
        }
        if c == ')' {
            depth = depth.saturating_sub(1);
            if depth > 0 {
                append(&mut out, &css[start..i]);
                out.push('\u{e000}');
                start = i + 1;
            }
        }
        if depth == 0 && matches!(c, ';' | '{' | '}') {
            let part = &css[start..i];
            let trimmed = part.trim();
            if c == '{' && trimmed == ":root" {
                out.push_str("body")
            } else {
                append(&mut out, part)
            }
            out.push(c);
            start = i + 1;
        }
    }
    append(&mut out, &css[start..]);
    out
}

type Variables = std::rc::Rc<std::collections::HashMap<String, std::rc::Rc<str>>>;
fn expand(raw: &str, vars: &Variables) -> Option<String> {
    let mut text = raw.to_owned();
    for _ in 0..16 {
        let Some(start) = text.rfind("var(") else {
            return Some(text);
        };
        let rest = &text[start + 4..];
        let mut depth = 0;
        let end = rest.find(|c| {
            match c {
                '(' => depth += 1,
                ')' if depth == 0 => return true,
                ')' => depth -= 1,
                _ => {}
            }
            false
        })?;
        let mut args = rest[..end].splitn(2, ',');
        let key = args.next()?.trim().strip_prefix("--")?;
        let value = vars
            .get(key)
            .map(|v| v.as_ref())
            .or_else(|| args.next().map(str::trim))?;
        if value.len() + text.len() > 32768 || value.contains("url(") {
            return None;
        }
        let replacement = value.to_owned();
        text.replace_range(start..start + 5 + end, &replacement);
    }
    None
}

#[derive(Clone)]
pub(super) struct Font {
    size: f32,
    weight: i32,
    family: usize,
    typography: document::Typography,
    color: u32,
    alpha: i32,
    line: f32,
    ratio: Option<f32>,
    align: usize,
    tracking: i32,
    decoration: usize,
    vars: Variables,
    color_id: Option<u64>,
    size_id: Option<u64>,
}
impl Default for Font {
    fn default() -> Self {
        Self {
            size: 16.,
            weight: 400,
            family: 0,
            typography: Default::default(),
            color: 0,
            alpha: 100,
            line: 0.,
            ratio: None,
            align: 0,
            tracking: 0,
            decoration: 0,
            vars: Default::default(),
            color_id: None,
            size_id: None,
        }
    }
}
impl Font {
    pub(super) fn text(&self, content: String) -> (Layer, (f32, f32)) {
        let mut l = Layer::new(&content.chars().take(48).collect::<String>(), 0);
        l.kind = 4;
        if let Some(id) = self.color_id {
            l.bindings.insert("Fill".into(), id);
        }
        if let Some(id) = self.size_id {
            l.bindings.insert("Font Size".into(), id);
        }
        l.fill = self.color;
        l.style.alpha = self.alpha;
        l.font_size = self.size.round() as i32;
        l.style.font_weight = self.weight;
        l.bold = self.weight >= 600;
        l.style.family = self.family;
        l.style.typography = self.typography.clone();
        l.style.text_align = [self.align, 0];
        l.style.tracking = self.tracking;
        l.style.decoration = self.decoration;
        l.clip = false;
        let line = if let Some(r) = self.ratio {
            (self.size * r).clamp(1., 10000.)
        } else if self.line > 0. {
            self.line
        } else {
            self.size * 1.2
        };
        l.style.line_height = line.round() as i32;
        // Cache intrinsic metrics outside the layout passes. The UI font engine is thread-local.
        let width = content
            .chars()
            .map(|c| if c.is_ascii() { 0.56 } else { 1. })
            .sum::<f32>()
            * self.size
            + self.typography.indent as f32
            + self.tracking as f32 * content.chars().count().saturating_sub(1) as f32;
        l.content = content;
        (l, (width.max(1.).ceil(), line.ceil()))
    }
}
fn number(v: &str) -> Option<f32> {
    v.parse::<f32>()
        .ok()
        .filter(|n| n.is_finite() && n.abs() <= 100000.)
}
pub(super) fn px(v: &str) -> Option<f32> {
    if let Some(n) = v.strip_suffix("rem") {
        return Some(number(n)? * 16.);
    }
    number(v.strip_suffix("px").unwrap_or(v))
}
fn size<T: FromLength + FromPercent + TaffyAuto>(v: &str) -> T {
    if let Some(n) = v.strip_suffix('%').and_then(number) {
        percent(n / 100.)
    } else {
        px(v).map(length).unwrap_or(T::AUTO)
    }
}
fn sides<T: Copy>(v: &str, parse: impl Fn(&str) -> T) -> Rect<T> {
    let mut parts = v.split_whitespace().map(&parse);
    let top = parts.next().unwrap_or_else(|| parse("0"));
    let right = parts.next().unwrap_or(top);
    let bottom = parts.next().unwrap_or(top);
    let left = parts.next().unwrap_or(right);
    Rect {
        top,
        right,
        bottom,
        left,
    }
}
fn color(v: &str) -> Option<(u32, i32)> {
    let c = v.parse::<svgtypes::Color>().ok()?;
    Some((
        u32::from_be_bytes([0, c.red, c.green, c.blue]),
        (i32::from(c.alpha) * 100 + 127) / 255,
    ))
}
pub(super) fn resolve(
    el: Match<'_>,
    sheet: &StyleSheet<'_>,
    mut font: Font,
    z: &mut i32,
    sources: &resources::Sheet,
    assets: &mut resources::Resources,
    tokens: &mut Tokens,
) -> Result<Option<(Layer, Style, Font, motion::Animations)>> {
    let n = &el.nodes[el.id];
    let tag = n.tag();
    let component = n.attr("data-component");
    let name = component.clone().or_else(|| n.attr("id")).or_else(|| {
        n.attr("class")
            .and_then(|s| s.split_whitespace().next().map(str::to_owned))
    });
    let mut l = Layer::new(
        &name
            .as_deref()
            .unwrap_or(tag)
            .chars()
            .take(128)
            .collect::<String>(),
        0,
    );
    l.kind = 1;
    l.filled = false;
    l.clip = false;
    l.component = component.is_some();
    let mut style = Style {
        display: Display::Block,
        box_sizing: BoxSizing::ContentBox,
        ..Default::default()
    };
    if tag == "body" {
        style.size.width = percent(1.);
        style.box_sizing = BoxSizing::BorderBox;
    }
    if tag == "input" {
        style.size.width = length(180.);
        style.size.height = length(28.);
        style.display = Display::Flex;
        style.align_items = AlignItems::CENTER;
    }
    if tag == "button" {
        style.display = Display::Flex;
        style.align_items = AlignItems::CENTER;
        style.justify_content = JustifyContent::CENTER;
    }
    let (parent_size, parent_weight) = (font.size, font.weight);
    let mut indent = None;
    let (mut leading, mut tracking) = (None, None);
    if matches!(tag, "u" | "ins") {
        font.decoration = 1;
    }
    if matches!(tag, "s" | "del" | "strike") {
        font.decoration = 2;
    }
    if matches!(tag, "code" | "pre" | "kbd" | "samp") {
        typography::apply_family(&mut font, "monospace");
    }
    if matches!(tag, "h1" | "h2" | "h3" | "h4" | "b" | "strong") {
        if tag.starts_with('h') {
            font.size_id = None;
        }
        font.weight = 700;
        font.size *= match tag {
            "h1" => 2.,
            "h2" => 1.5,
            "h3" => 1.17,
            _ => 1.,
        };
    }
    if let Some(v) = n.attr("width") {
        style.size.width = size(&v)
    }
    if let Some(v) = n.attr("height") {
        style.size.height = size(&v)
    }
    let inline = n.attr("style").unwrap_or_default();
    if inline.len() > 32768 {
        return Err(LARGE);
    }
    let inline = normalize(&inline);
    let mut declarations = Vec::new();
    for rule in &sheet.rules {
        if rule.selector.matches(&el) {
            declarations.extend(rule.declarations.iter().cloned());
        }
        if declarations.len() > 4096 {
            return Err(LARGE);
        }
    }
    declarations.extend(DeclarationTokenizer::from(inline.as_str()));
    el.budget
        .set(el.budget.get().saturating_sub(declarations.len()));
    if el.budget.get() == 0 {
        return Err(LARGE);
    }
    let mut hidden = false;
    let mut blurs = [None; 2];
    let mut animations = motion::Animations::default();
    let mut gradient = None;
    let mut background = None;
    let pad = |v: &str| {
        if let Some(n) = v.strip_suffix('%').and_then(number) {
            percent(n / 100.)
        } else {
            length(px(v).unwrap_or(0.).max(0.))
        }
    };
    let cascade = declarations
        .iter()
        .filter(|d| !d.important)
        .chain(declarations.iter().filter(|d| d.important));
    for d in cascade.clone() {
        if let Some(key) = d.name.strip_prefix("micron-var-") {
            let cost = font.vars.len() * 8 + key.len() + d.value.len();
            el.budget
                .set(el.budget.get().checked_sub(cost).ok_or(LARGE)?);
            if font.vars.len() >= 512 || key.len() > 128 {
                return Err(LARGE);
            }
            std::rc::Rc::make_mut(&mut font.vars).insert(
                key.to_owned(),
                d.value
                    .trim()
                    .replace('\u{e000}', ")")
                    .replace("'\u{e001}'", "/")
                    .into(),
            );
        }
    }
    for d in cascade {
        let expanded;
        let unshielded;
        let mut v = d.value.trim();
        if v.contains(['\u{e000}', '\u{e001}']) {
            unshielded = v.replace('\u{e000}', ")").replace("'\u{e001}'", "/");
            v = &unshielded;
        }
        let raw = v;
        if v.contains("var(") {
            let Some(value) = expand(v, &font.vars) else {
                continue;
            };
            el.budget
                .set(el.budget.get().checked_sub(value.len()).ok_or(LARGE)?);
            expanded = value;
            v = &expanded;
        }
        match d.name {
            name if name.starts_with("animation") => animations.declaration(name, v),
            "transform-origin" => {
                let mut items = v.split_whitespace();
                let mut x = items.next().unwrap_or("center");
                let mut y = items.next().unwrap_or("center");
                if matches!(x, "top" | "bottom") {
                    std::mem::swap(&mut x, &mut y)
                }
                for (i, term) in [x, y].into_iter().enumerate() {
                    l.style.motion_origin[i] = match term {
                        "top" | "left" => 0,
                        "bottom" | "right" => 100,
                        _ => term
                            .strip_suffix('%')
                            .and_then(number)
                            .unwrap_or(50.)
                            .round()
                            .clamp(0., 100.) as u8,
                    }
                }
            }
            "display" => {
                style.display = match v {
                    "none" => Display::None,
                    "grid" | "inline-grid" => Display::Grid,
                    "flex" | "inline-flex" => Display::Flex,
                    _ => Display::Block,
                }
            }
            "z-index" => *z = v.parse().unwrap_or(0),
            "visibility" => hidden = v == "hidden",
            "overflow" => l.clip = matches!(v, "hidden" | "clip" | "scroll" | "auto"),
            "box-sizing" => {
                style.box_sizing = if v == "border-box" {
                    BoxSizing::BorderBox
                } else {
                    BoxSizing::ContentBox
                }
            }
            "width" => style.size.width = size(v),
            "height" => style.size.height = size(v),
            "min-width" => style.min_size.width = size(v),
            "min-height" => style.min_size.height = size(v),
            "max-width" => style.max_size.width = size(v),
            "max-height" => style.max_size.height = size(v),
            "position" => {
                style.position = if matches!(v, "absolute" | "fixed") {
                    Position::Absolute
                } else {
                    Position::Relative
                }
            }
            "inset" => style.inset = sides(v, size),
            "aspect-ratio" => {
                let (w, h) = v.split_once('/').unwrap_or((v, "1"));
                style.aspect_ratio = number(w.trim())
                    .zip(number(h.trim()))
                    .and_then(|(a, b)| (a > 0. && b > 0.).then_some(a / b))
                    .filter(|r| r.is_finite());
            }
            "padding-inline" | "padding-block" => {
                let mut args = v.split_whitespace();
                if let Some(first) = args.next() {
                    let pair = (pad(first), pad(args.next().unwrap_or(first)));
                    if d.name == "padding-inline" {
                        (style.padding.left, style.padding.right) = pair
                    } else {
                        (style.padding.top, style.padding.bottom) = pair
                    }
                }
            }
            "left" => style.inset.left = size(v),
            "right" => style.inset.right = size(v),
            "top" => style.inset.top = size(v),
            "bottom" => style.inset.bottom = size(v),
            "margin" => style.margin = sides(v, size),
            "margin-top" => style.margin.top = size(v),
            "margin-bottom" => style.margin.bottom = size(v),
            "margin-left" => style.margin.left = size(v),
            "margin-right" => style.margin.right = size(v),
            "padding" => style.padding = sides(v, pad),
            "padding-top" => style.padding.top = pad(v),
            "padding-bottom" => style.padding.bottom = pad(v),
            "padding-left" => style.padding.left = pad(v),
            "padding-right" => style.padding.right = pad(v),
            "gap" => {
                let mut iter = v.split_whitespace().map(pad);
                let y = iter.next().unwrap_or(length(0.));
                style.gap = Size {
                    width: iter.next().unwrap_or(y),
                    height: y,
                }
            }
            "grid-column" | "grid-row" | "grid-column-end" | "grid-row-end" => {
                let axis = usize::from(d.name.starts_with("grid-row"));
                let value = match v.split_once('/') {
                    Some((start, end)) if start.trim() == "auto" => end.trim(),
                    _ => v,
                };
                let span = if value == "auto" {
                    Some(1)
                } else {
                    value
                        .strip_prefix("span ")
                        .and_then(|n| n.trim().parse::<usize>().ok())
                };
                if let Some(n @ 1..=64) = span {
                    l.style.span[axis] = n;
                    let line = taffy::style_helpers::span(n as u16);
                    if axis == 0 {
                        style.grid_column = line
                    } else {
                        style.grid_row = line
                    }
                }
            }
            "grid-template-columns" | "grid-template-rows" => {
                let axis = usize::from(d.name.ends_with("rows"));
                if let Some(tracks) = native::tracks(v) {
                    let grid = tracks
                        .iter()
                        .map(|&n| {
                            if n < 0 {
                                fr(-n as f32)
                            } else {
                                length(n as f32)
                            }
                        })
                        .collect();
                    if axis == 0 {
                        style.grid_template_columns = grid;
                    } else {
                        style.grid_template_rows = grid;
                    }
                    l.style.tracks.get_or_insert_with(Default::default)[axis] = tracks;
                }
            }
            "row-gap" => style.gap.height = pad(v),
            "column-gap" => style.gap.width = pad(v),
            "flex-direction" => {
                style.flex_direction = match v {
                    "column" => FlexDirection::Column,
                    "column-reverse" => FlexDirection::ColumnReverse,
                    "row-reverse" => FlexDirection::RowReverse,
                    _ => FlexDirection::Row,
                }
            }
            "flex-wrap" => {
                style.flex_wrap = if v == "wrap" {
                    FlexWrap::Wrap
                } else {
                    FlexWrap::NoWrap
                }
            }
            "flex-grow" => {
                if let Some(n) = number(v) {
                    style.flex_grow = n.max(0.)
                }
            }
            "flex-shrink" => {
                if let Some(n) = number(v) {
                    style.flex_shrink = n.max(0.)
                }
            }
            "flex-basis" => style.flex_basis = size(v),
            "flex" => flex(&mut style, v),
            "align-items" => {
                style.align_items = match v {
                    "center" => AlignItems::CENTER,
                    "flex-end" | "end" => AlignItems::END,
                    "stretch" => AlignItems::STRETCH,
                    "baseline" => AlignItems::BASELINE,
                    _ => AlignItems::START,
                }
            }
            "justify-content" => {
                style.justify_content = match v {
                    "center" => JustifyContent::CENTER,
                    "flex-end" | "end" => JustifyContent::END,
                    "space-between" => JustifyContent::SPACE_BETWEEN,
                    "space-around" => JustifyContent::SPACE_AROUND,
                    "space-evenly" => JustifyContent::SPACE_EVENLY,
                    _ => JustifyContent::START,
                }
            }
            "object-fit" | "background-size" => {
                l.style.image_mode = match v {
                    "contain" => 1,
                    "fill" | "100% 100%" => 3,
                    _ => 0,
                }
            }
            "background" | "background-color" | "background-image" => {
                if d.name != "background-color" {
                    gradient = paint::gradient(v);
                    background =
                        resources::css_url(v).map(|raw| (raw.to_owned(), sources.base(d.value)));
                }

                if let Some((c, a)) = color(v) {
                    l.fill = c;
                    l.filled = a != 0;
                    l.style.alpha = a;
                    l.bindings.remove("Fill");
                    if a > 0
                        && let Some(id) = tokens.record(raw, &font.vars, "Fill", format!("{c:06X}"))
                    {
                        l.bindings.insert("Fill".into(), id);
                    }
                }
            }
            "opacity" => {
                if let Some(f) = number(v) {
                    l.opacity = (f.clamp(0., 1.) * 100.).round() as i32
                }
            }
            "letter-spacing" => tracking = Some(v.to_owned()),
            "text-decoration" | "text-decoration-line" => {
                font.decoration = if v.contains("underline") {
                    1
                } else if v.contains("line-through") {
                    2
                } else {
                    0
                }
            }
            "border-radius" => {
                let r = sides(v, |s| px(s).unwrap_or(0.).round().clamp(0., 100000.) as i32);
                l.bindings.remove("Radius");
                if let Some(n) = px(v)
                    && n.fract() == 0.
                    && (0.0..=10000.).contains(&n)
                    && let Some(id) = tokens.record(raw, &font.vars, "Radius", n.to_string())
                {
                    l.bindings.insert("Radius".into(), id);
                }
                l.radius = r.top;
                // CSS is clockwise. Micron indexes the lower corners left-to-right.
                let corners = [r.top, r.right, r.left, r.bottom];
                l.style.corners = corners.iter().any(|&v| v != l.radius).then_some(corners);
            }
            "border-top-left-radius"
            | "border-top-right-radius"
            | "border-bottom-left-radius"
            | "border-bottom-right-radius" => {
                if let Some(r) = px(v).filter(|r| *r >= 0.) {
                    l.bindings.remove("Radius");
                    let mut corners = l.style.corners.unwrap_or([l.radius; 4]);
                    let i = usize::from(d.name.contains("bottom")) * 2
                        + usize::from(d.name.contains("right"));
                    corners[i] = r.round().min(100000.) as i32;
                    l.radius = corners[0];
                    l.style.corners = (corners != [l.radius; 4]).then_some(corners);
                }
            }
            "mix-blend-mode" if document::BLENDS.contains(&v) => {
                l.style.blend = (v != "normal").then(|| v.to_owned());
            }
            "filter" | "backdrop-filter" | "-webkit-backdrop-filter" => {
                let slot = &mut blurs[usize::from(d.name != "filter")];
                if v == "none" {
                    *slot = None
                } else if let Some(radius) = v
                    .strip_prefix("blur(")
                    .and_then(|v| v.strip_suffix(')'))
                    .and_then(|v| px(v.trim()))
                    .filter(|n| *n >= 0.)
                {
                    // Micron stores twice the SVG Gaussian standard deviation.
                    *slot = Some((radius * 2.).round().clamp(0., 256.) as i32);
                }
            }
            "box-shadow" => paint::shadows(&mut l, v, font.color),
            "border" | "border-width" | "border-color" | "border-top" | "border-right"
            | "border-bottom" | "border-left" => {
                let side = match d.name {
                    "border-top" => 1,
                    "border-right" => 2,
                    "border-bottom" => 3,
                    "border-left" => 4,
                    _ => 0,
                };
                if d.name != "border-color" && d.name != "border-width" {
                    l.style.stroke_color = font.color;
                    l.style.stroke_alpha = font.alpha;
                }
                for part in paint::split(v, char::is_whitespace) {
                    if let Some(width) = px(part) {
                        l.stroke = width > 0.;
                        l.style.set_stroke_width(width);
                        let width = width.max(0.);
                        l.style.stroke_side = side;
                        let mut edges = Rect::length(0.);
                        match side {
                            1 => edges.top = length(width),
                            2 => edges.right = length(width),
                            3 => edges.bottom = length(width),
                            4 => edges.left = length(width),
                            _ => edges = Rect::length(width),
                        }
                        style.border = edges;
                    } else if let Some((c, a)) = color(part) {
                        l.style.stroke_color = c;
                        l.style.stroke_alpha = a;
                    }
                }
                if matches!(v, "none" | "hidden") && (side == 0 || l.style.stroke_side == side) {
                    l.stroke = false;
                    style.border = Rect::length(0.);
                }
            }
            "color" => {
                if let Some((c, a)) = color(v) {
                    font.color = c;
                    font.alpha = a;
                    font.color_id = tokens.record(raw, &font.vars, "Fill", format!("{c:06X}"));
                }
            }
            "font" => {
                if let Some(line) = typography::shorthand(v, parent_size, parent_weight, &mut font)
                {
                    leading = Some(line);
                }
            }
            "font-size" => {
                if let Some(f) = typography::length(v, parent_size).filter(|n| *n > 0.) {
                    font.size = f;
                    font.size_id = if f.fract() == 0. && (1.0..=512.).contains(&f) {
                        tokens.record(raw, &font.vars, "Font Size", f.to_string())
                    } else {
                        None
                    };
                }
            }
            "font-family" => typography::apply_family(&mut font, v),
            "text-indent" => indent = Some(v.to_owned()),
            "font-kerning" => font.typography.no_kerning = v == "none",
            "font-variant" | "font-variant-caps" => font.typography.small_caps = v == "small-caps",
            "font-variation-settings" => {
                font.typography.axes.clear();
                for pair in v.split(',') {
                    let mut parts = pair.split_whitespace();
                    if let (Some(tag), Some(n)) = (
                        parts.next(),
                        parts
                            .next()
                            .and_then(|s| s.parse::<f32>().ok())
                            .filter(|n| n.is_finite()),
                    ) {
                        let tag = tag.trim_matches(['\'', '"']);
                        if tag == "wght" {
                            font.weight = n.round().clamp(1., 1000.) as i32
                        } else {
                            font.typography.set_axis(tag, n)
                        }
                    }
                }
            }
            "font-weight" => {
                if let Some(w) = typography::weight(v, parent_weight) {
                    font.weight = w
                }
            }
            "line-height" => leading = Some(v.to_owned()),
            "text-align" => {
                font.align = match v {
                    "center" => 1,
                    "right" | "end" => 2,
                    _ => 0,
                }
            }
            _ => {}
        }
    }
    font.size = font.size.clamp(1., 512.);
    if let Some(n) = indent
        .as_deref()
        .and_then(|v| typography::length(v, font.size))
    {
        font.typography.indent = n.round().clamp(0., 10000.) as i32;
    }
    if let Some(line) = leading {
        typography::leading(&mut font, &line);
    }
    if let Some(space) = tracking {
        font.tracking = typography::length(&space, font.size)
            .unwrap_or(0.)
            .round()
            .clamp(-100., 500.) as i32;
    }
    if hidden || style.display == Display::None {
        return Ok(None);
    }
    if blurs.iter().any(Option::is_some) {
        let mut effects = l.effect_stack();
        for (i, radius) in blurs.into_iter().enumerate() {
            if let Some(blur) = radius
                && blur > 0
                && effects.len() < 32
            {
                let mut effect = document::Effect::new(i + 2);
                effect.blur = blur;
                effects.push(effect);
            }
        }
        l.apply_effect_style(&effects);
    }
    if let Some(g) = gradient {
        l.bindings.remove("Fill");
        g.apply(&mut l);
    }
    if let Some((raw, base)) = background
        && let Some(image) = assets.image(&raw, base)
    {
        l.bindings.remove("Fill");
        l.style.bitmap = Some(image);
        l.filled = true;
    }
    Ok(Some((l, style, font, animations)))
}

pub(super) mod paint;

fn flex(style: &mut Style, v: &str) {
    let args = v.split_whitespace().collect::<Vec<_>>();
    let (grow, shrink, basis) = match args.as_slice() {
        ["none"] => (0., 0., Dimension::AUTO),
        ["initial"] => (0., 1., Dimension::AUTO),
        ["auto"] => (1., 1., Dimension::AUTO),
        [n] if number(n).is_some() => (number(n).unwrap(), 1., percent(0.)),
        [basis] => (1., 1., size(basis)),
        [a, b] if number(b).is_some() => (number(a).unwrap_or(1.), number(b).unwrap(), percent(0.)),
        [a, basis] => (number(a).unwrap_or(1.), 1., size(basis)),
        [a, b, basis] => (
            number(a).unwrap_or(1.),
            number(b).unwrap_or(1.),
            size(basis),
        ),
        _ => return,
    };
    if grow >= 0. && shrink >= 0. {
        style.flex_grow = grow;
        style.flex_shrink = shrink;
        style.flex_basis = basis;
    }
}
