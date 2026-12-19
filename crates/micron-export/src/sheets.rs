//! Static sheet output. Never instantiate a browser or resolve external resources.
use crate::shape::{outline, xml};
use markdown::mdast::Node;
use micron_document::document::{CanvasSheet, Layer};
use std::fmt::Write;
use unicode_width::UnicodeWidthChar;

pub fn split_spec(s: &str) -> (&str, &str) {
    if let Some(s) = s.strip_prefix("# ") {
        let (title, body) = s.split_once('\n').unwrap_or((s, ""));
        (title.trim_end(), body)
    } else {
        ("", s)
    }
}

pub fn render(out: &mut String, layer: &Layer, id: usize) {
    let Some(sheet) = &layer.style.sheet else {
        return;
    };
    let (w, h) = (layer.w, layer.h);
    if w <= 0 || h <= 0 {
        return;
    }
    let _ = write!(
        out,
        r#"<defs><clipPath id="sheet{id}">{}</clipPath></defs><g clip-path="url(#sheet{id})" stroke="none" fill-opacity="1">"#,
        outline(layer)
    );
    match sheet {
        CanvasSheet::Code(_) | CanvasSheet::Wgsl(_) => {
            let _ = write!(
                out,
                r##"<defs><pattern id="dots{id}" width="10.5" height="10.5" patternUnits="userSpaceOnUse"><circle cx="1" cy="1" r=".75" fill="#c7ddff"/></pattern></defs><rect width="{w}" height="{h}" fill="url(#dots{id})"/>"##
            );
        }
        CanvasSheet::Spec(source) => {
            let z = (w as f32 / 380.).min(1.);
            let mut page = Page {
                out,
                width: w as f32 / z - 92.,
                bottom: h as f32 / z,
                y: 46.,
            };
            let _ = write!(
                page.out,
                r##"<g transform="scale({z})" font-family="Inter" fill="#202020">"##
            );
            let (title, body) = split_spec(source);
            if !title.is_empty() {
                page.block(title, 38., true);
            }
            if let Ok(tree) = markdown::to_mdast(body, &markdown::ParseOptions::gfm()) {
                page.node(&tree);
            } else {
                page.block(body, 16., false)
            }
            out.push_str("</g>");
        }
    }
    out.push_str("</g>");
}

struct Page<'a> {
    out: &'a mut String,
    width: f32,
    bottom: f32,
    y: f32,
}
impl Page<'_> {
    fn node(&mut self, n: &Node) {
        if self.y >= self.bottom {
            return;
        }
        match n {
            Node::Root(_) | Node::List(_) | Node::Blockquote(_) | Node::Table(_) => {
                for child in n.children().into_iter().flatten() {
                    self.node(child);
                }
            }
            Node::Heading(h) => {
                self.block(&n.to_string(), (34. - 4. * h.depth as f32).max(16.), true)
            }
            Node::ListItem(_) => self.block(&format!("• {}", n.to_string()), 16., false),
            Node::TableRow(r) => self.block(
                &r.children
                    .iter()
                    .map(ToString::to_string)
                    .collect::<Vec<_>>()
                    .join("   "),
                16.,
                false,
            ),
            Node::Html(_) | Node::Definition(_) => {}
            _ => self.block(&n.to_string(), 16., false),
        }
    }

    // Workers have no UI font metrics. Estimate advances in ems and wrap at
    // whitespace when possible, falling back to character boundaries for CJK.
    fn block(&mut self, value: &str, size: f32, bold: bool) {
        let weight = if bold { 700 } else { 400 };
        for mut line in value.lines() {
            if line.is_empty() {
                self.y += size * 1.4;
            }
            while !line.is_empty() && self.y < self.bottom {
                let mut advance = 0.;
                let mut end = line.len();
                let mut last_space = None;
                for (i, c) in line.char_indices() {
                    advance += c.width().unwrap_or(0) as f32 * size * 0.55;
                    if advance > self.width && i > 0 {
                        end = last_space.unwrap_or(i);
                        break;
                    }
                    if c.is_whitespace() {
                        last_space = Some(i + c.len_utf8());
                    }
                }
                self.y += size;
                let _ = write!(
                    self.out,
                    r#"<text x="46" y="{}" font-size="{size}" font-weight="{weight}">{}</text>"#,
                    self.y,
                    xml(&line[..end])
                );
                self.y += size * 0.35;
                line = &line[end..];
            }
        }
        self.y += if bold { 10. } else { 8. };
    }
}
