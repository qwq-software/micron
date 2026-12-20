//! Keep simple horizontal SVG text editable. Text on a path, independently
//! positioned glyphs and unsupported span effects stay in the raster fallback.
use super::*;

type SpanAttributes = ((usize, Option<String>), i32, u32, i32, usize);

fn attrs(s: &usvg::TextSpan) -> Option<SpanAttributes> {
    if !s.is_visible()
        || s.stroke().is_some()
        || s.text_length().is_some()
        || s.word_spacing() != 0.
        || s.decoration().overline().is_some()
    {
        return None;
    }
    let fill = s.fill()?;
    let family = s
        .font()
        .families()
        .iter()
        .find_map(|f| match f {
            usvg::FontFamily::Named(name) => Some(document::font_index(name)),
            usvg::FontFamily::Monospace => Some((13, None)),
            usvg::FontFamily::Serif => Some((2, None)),
            usvg::FontFamily::SansSerif => Some((0, None)),
            _ => None,
        })
        .unwrap_or_default();
    let decoration = if s.decoration().underline().is_some() {
        1
    } else if s.decoration().line_through().is_some() {
        2
    } else {
        0
    };
    Some((
        family,
        s.font().weight() as i32,
        solid(fill.paint())?,
        (fill.opacity().get() * 100.).round() as i32,
        decoration,
    ))
}

pub(super) fn layer(t: &usvg::Text) -> Option<(Layer, [f32; 4], f32)> {
    let [chunk] = t.chunks() else { return None };
    let tr = t.abs_transform();
    if !matches!(t.writing_mode(), usvg::WritingMode::LeftToRight)
        || !matches!(chunk.text_flow(), usvg::TextFlow::Linear)
        || t.dx()
            .iter()
            .chain(t.dy())
            .chain(t.rotate())
            .any(|n| *n != 0.)
        || tr.sx <= 0.
        || tr.kx != 0.
        || tr.ky != 0.
        || (tr.sx - tr.sy).abs() > 0.001
        || chunk.text().len() > 65536
        || chunk.spans().len() > 256
    {
        return None;
    }
    let first = chunk.spans().first()?;
    let ((family, custom_family), weight, color, alpha, decoration) = attrs(first)?;
    let mut l = Layer::new(if t.id().is_empty() { "Text" } else { t.id() }, 0);
    l.kind = 4;
    l.clip = false;
    l.content = chunk.text().into();
    l.font_size = (first.font_size().get() * tr.sy).round().clamp(1., 512.) as i32;
    l.style.tracking = (first.letter_spacing() * tr.sx).round().clamp(-100., 500.) as i32;
    l.style.family = family;
    l.style.typography.family = custom_family;
    l.style.font_weight = weight;
    l.bold = weight >= 600;
    l.fill = color;
    l.style.alpha = alpha;
    l.style.decoration = decoration;
    for span in chunk.spans().iter().skip(1) {
        let ((family, custom_family), weight, color, a, d) = attrs(span)?;
        if span.font_size() != first.font_size()
            || span.letter_spacing() != first.letter_spacing()
            || a != alpha
            || d != decoration
            || l.content.get(span.start()..span.end())?.is_empty()
        {
            return None;
        }
        l.style.runs.push(document::Run {
            custom_family,
            start: span.start(),
            end: span.end(),
            color,
            family,
            weight,
        });
    }
    let b = t.abs_bounding_box();
    let w = b.width().ceil().max(1.);
    let h = b.height().ceil().max(1.);
    l.style.line_height = h.min(10000.) as i32;
    let align = match chunk.anchor() {
        usvg::TextAnchor::Start => 0,
        usvg::TextAnchor::Middle => 1,
        usvg::TextAnchor::End => 2,
    };
    l.style.text_align = [align, 0];
    let left = chunk
        .x()
        .map_or(b.left(), |x| tr.tx + x * tr.sx - w * align as f32 / 2.);
    let top = chunk.y().map_or(b.top(), |y| {
        tr.ty + y * tr.sy - h / 2. - l.font_size as f32 / 3.
    });
    Some((l, [left, top, w, h], 0.))
}
