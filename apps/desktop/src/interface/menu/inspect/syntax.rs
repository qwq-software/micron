use super::*;
use std::sync::LazyLock;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Ink {
    Plain,
    Key,
    String,
    Value,
    Function,
    Number,
    Variable,
    Comment,
}

// Only the declaration values and serialized JSON are scanned. Preserve every
// byte between matches, including whitespace and punctuation used for copying.
fn spans(source: &str, json: bool) -> impl Iterator<Item = (&str, Ink)> {
    static TOKENS: LazyLock<regex::Regex> = LazyLock::new(|| {
        regex::Regex::new(
        r#"(?s)/\*.*?\*/|"(?:\\.|[^"\\])*"|'(?:\\.|[^'\\])*'|#[a-fA-F0-9]+|[+-]?(?:\d+\.?\d*|\.\d+)(?:[Ee][+-]?\d+)?(?:%|[a-zA-Z]+)?|[-_a-zA-Z][\w-]*"#).unwrap()
    });
    let start = if json {
        0
    } else {
        source.find(':').map_or(0, |i| i + 1)
    };
    let mut cursor = 0;
    let mut pieces = Vec::new();
    for m in TOKENS.find_iter(&source[start..]) {
        let at = start + m.start();
        let end = start + m.end();
        let gap = &source[cursor..at];
        cursor = end;
        let token = m.as_str();
        let rest = &source[end..];
        let ink = match token.as_bytes()[0] {
            b'"' | b'\'' if json && rest.trim_start().starts_with(':') => Ink::Key,
            b'"' | b'\'' => Ink::String,
            b'/' => Ink::Comment,
            _ if token.starts_with("--") => Ink::Variable,
            _ if rest.starts_with('(') => Ink::Function,
            b'#' | b'0'..=b'9' | b'.' | b'+' => Ink::Number,
            b'-' if token
                .as_bytes()
                .get(1)
                .is_some_and(|b| b.is_ascii_digit() || *b == b'.') =>
            {
                Ink::Number
            }
            _ => Ink::Value,
        };
        if !gap.is_empty() {
            pieces.push((gap, Ink::Plain));
        }
        pieces.push((token, ink));
    }
    if cursor < source.len() {
        pieces.push((&source[cursor..], Ink::Plain));
    }
    pieces.into_iter()
}

// Native tooltips need a layout box. Split only at variable boundaries so
// ordinary declarations and JSON still shape as a single rich text run.
pub(super) fn css_line(source: &str, spec: &Handoff, rem: bool) -> View {
    let mut line = row().h(px(18.));
    let mut run = Vec::new();
    for (token, ink) in spans(source, false) {
        if ink == Ink::Variable
            && let Some(hint) = tokens::hint(token, spec, rem)
        {
            if !run.is_empty() {
                line = line.child(rich(std::mem::take(&mut run)));
            }
            line = line.child(
                view()
                    .test_id(&format!("inspect-token-{token}"))
                    .h(px(18.))
                    .tooltip(hint)
                    .child(rich([(token, ink)])),
            );
        } else {
            run.push((token, ink));
        }
    }
    if !run.is_empty() {
        line = line.child(rich(run));
    }
    line
}

pub(super) fn list_hint(source: &str, spec: &Handoff) -> Option<View> {
    spans(source, false)
        .filter(|(_, ink)| *ink == Ink::Variable)
        .find_map(|(name, _)| tokens::hint(name, spec, false))
}

fn rich<'a>(tokens: impl IntoIterator<Item = (&'a str, Ink)>) -> Text {
    let dark = theme::is_dark();
    text("")
        .font_family("JetBrains Mono")
        .text_size(px(11.))
        .line_height(ui::LineHeight::Points(px(18.)))
        .number_of_lines(1)
        .children(tokens.into_iter().map(|(token, kind)| {
            let (light, night) = match kind {
                Ink::Plain | Ink::Variable => (INK, 0xeeeeee),
                Ink::Comment => (0x737373, 0xaaaaaa),
                Ink::Key => (0x7345b5, 0xc6a9ff),
                Ink::String => (0x2062cb, 0x83baff),
                Ink::Function => (0xcc742d, 0xffba76),
                Ink::Value => (0xdf36ab, 0xff82cd),
                Ink::Number => (0x126c79, 0x70d8e4),
            };
            let span = text(token.to_owned()).text_color(rgb(if dark { night } else { light }));
            if kind == Ink::Variable {
                span.underline()
                    .text_decoration_dashed()
                    .text_decoration_color(rgb(if dark { 0x70bd92 } else { 0x9acaab }))
                    .underline_offset(px(2.))
            } else {
                span
            }
        }))
}

pub(super) fn block(lines: View, count: usize) -> View {
    let numbers = (1..=count)
        .map(|i| i.to_string())
        .collect::<Vec<_>>()
        .join("\n");
    outline()
        .rounded(px(6.))
        .overflow_hidden()
        .child(
            view()
                .py(px(8.))
                .px(px(5.))
                .items_end()
                .border_r_1()
                .border_color(rgb(tone(LINE)))
                .child(
                    text(numbers)
                        .text_size(px(11.))
                        .font_family("JetBrains Mono")
                        .text_color(rgb(tone(MUTED)))
                        .line_height(ui::LineHeight::Points(px(18.))),
                ),
        )
        .child(
            scroll()
                .horizontal()
                .flex_1()
                .h(px(16. + 18. * count as f32))
                .child(lines.py(px(8.))),
        )
}

/// Limit rendered spans for generated documents with embedded assets. Copy keeps the full source.
pub(crate) fn code_preview(source: &str) -> View {
    let mut rows = view().px(px(8.));
    let mut count = 0;
    for line in source.lines() {
        count += 1;
        if count > 80 {
            rows = rows.child(rich(spans("…", false)));
            break;
        }
        if let Some((end, _)) = line.char_indices().nth(400) {
            rows = rows.child(rich(spans(&format!("{}…", &line[..end]), false)));
        } else {
            rows = rows.child(rich(spans(line, false)));
        }
    }
    block(rows, count)
}

pub(super) fn json(source: &str) -> View {
    let lines = view()
        .px(px(8.))
        .children(source.lines().map(|s| rich(spans(s, true))));
    view().test_id("Inspect JSON").child(
        scroll()
            .max_h(px(268.))
            .child(block(lines, source.lines().count())),
    )
}

#[test]
fn code_tokens_preserve_punctuation_and_escaped_strings() {
    let css = "padding: var(--space-400, -0.25rem) solid #0af;";
    let json = r#"  "键": ["a\"b", null, true, -2.4e+10],"#;
    for (s, j) in [(css, false), (json, true), ("{}", true)] {
        assert_eq!(spans(s, j).map(|(t, _)| t).collect::<String>(), s);
    }
    assert!(spans(css, false).any(|t| t == ("--space-400", Ink::Variable)));
    assert!(spans(css, false).any(|t| t == ("var", Ink::Function)));
    assert!(spans(json, true).any(|t| t == (r#""a\"b""#, Ink::String)));
    assert!(spans(json, true).any(|t| t == ("-2.4e+10", Ink::Number)));
}
