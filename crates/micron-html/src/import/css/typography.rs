//! Resolve relative text units against the computed size, regardless of declaration order.
use super::*;

pub(super) fn length(value: &str, em: f32) -> Option<f32> {
    if let Some(n) = value.strip_suffix('%') {
        return Some(number(n)? * em / 100.);
    }
    if let Some(n) = value.strip_suffix("pt") {
        return Some(number(n)? * 4. / 3.);
    }
    if !value.ends_with("rem")
        && let Some(n) = value.strip_suffix("em")
    {
        return Some(number(n)? * em);
    }
    px(value)
}

pub(super) fn apply_family(font: &mut Font, v: &str) {
    let name = v
        .split(',')
        .next()
        .unwrap_or("")
        .trim()
        .trim_matches(['\'', '"']);
    font.family = family(v).unwrap_or_default();
    font.typography.family = if family(name).is_none() {
        document::font_index(name).1
    } else {
        None
    };
}
fn family(names: &str) -> Option<usize> {
    names.split(',').find_map(|name| {
        let name = name.trim().trim_matches(['\'', '"']);
        let family = match name {
            "sans-serif" | "system-ui" | "ui-sans-serif" => "Inter",
            "serif" | "ui-serif" => "Georgia",
            "monospace" | "ui-monospace" => "JetBrains Mono",
            _ => name,
        };
        document::FONTS
            .iter()
            .position(|f| f.eq_ignore_ascii_case(family))
    })
}

pub(super) fn weight(value: &str, parent: i32) -> Option<i32> {
    Some(match value {
        "normal" => 400,
        "bold" => 700,
        "bolder" => match parent {
            ..=349 => 400,
            350..=549 => 700,
            _ => 900,
        },
        "lighter" => match parent {
            ..=549 => 100,
            550..=749 => 400,
            _ => 700,
        },
        _ => value
            .parse::<i32>()
            .ok()
            .filter(|n| (1..=1000).contains(n))?,
    })
}

// A unitless line height remains a ratio when inherited. Lengths and percentages
// are computed once on the element declaring them.
pub(super) fn leading(font: &mut Font, raw: &str) {
    if let Some(ratio) = number(raw).filter(|n| *n >= 0.) {
        font.ratio = Some(ratio);
    } else if raw == "normal" {
        font.ratio = None;
        font.line = 0.;
    } else if let Some(px) = length(raw, font.size).filter(|n| *n >= 0.) {
        font.ratio = None;
        font.line = px.min(10000.);
    }
}

pub(super) fn shorthand(
    value: &str,
    parent_size: f32,
    parent_weight: i32,
    font: &mut Font,
) -> Option<String> {
    let mut rest = value.trim();
    let mut w = 400;
    let size = loop {
        let end = rest
            .find(|c: char| c.is_whitespace() || c == '/')
            .unwrap_or(rest.len());
        let word = &rest[..end];
        if word.is_empty() {
            return None;
        }
        rest = rest[end..].trim_start();
        if let Some(n) = weight(word, parent_weight) {
            w = n;
            continue;
        }
        if matches!(word, "italic" | "oblique" | "small-caps") {
            continue;
        }
        break length(word, parent_size)?;
    };
    let mut line = "normal";
    if let Some(suffix) = rest.strip_prefix('/') {
        let s = suffix.trim_start();
        let end = s.find(char::is_whitespace)?;
        line = &s[..end];
        rest = s[end..].trim();
    }
    if rest.is_empty() || size <= 0. {
        return None;
    }
    apply_family(font, rest);
    font.typography.axes.clear();
    font.typography.no_kerning = false;
    font.typography.small_caps = false;
    font.weight = w;
    font.size = size;
    font.size_id = None;
    Some(line.to_owned())
}
