//! Lossless source ranges for Code's virtual files. Never reserialize the DOM.
use html5ever::tokenizer::{
    BufferQueue, EndTag, Token, TokenSink, TokenSinkResult, Tokenizer, states,
};
use std::ops::Range;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CodeFile {
    Html,
    Css,
    Js,
}

impl CodeFile {
    pub fn from_extension(ext: &str) -> Self {
        match ext.to_ascii_lowercase().as_str() {
            "css" => Self::Css,
            "js" => Self::Js,
            _ => Self::Html,
        }
    }

    pub fn read(self, html: &str) -> &str {
        if self == Self::Html {
            return html;
        }
        Slots::scan(html, self).block.map_or("", |r| &html[r])
    }

    pub fn write(self, html: &str, value: &str) -> String {
        if self == Self::Html {
            return value.to_owned();
        }
        let slots = Slots::scan(html, self);
        let mut result = html.to_owned();
        if let Some(range) = slots.block {
            if &html[range.clone()] != value {
                result.replace_range(range, &self.escape_end(value));
            }
        } else if !value.is_empty() {
            let (tag, pos) = if self == Self::Css {
                ("style", Some(slots.style_at))
            } else {
                ("script", None)
            };
            let pos = pos.or(slots.body).or(slots.end).unwrap_or(html.len());
            result.insert_str(pos, &format!("<{tag}>{}</{tag}>", self.escape_end(value)));
        }
        result
    }

    // Literal closing tags inside strings would terminate the HTML raw-text block.
    fn escape_end(self, value: &str) -> String {
        let needle = if self == Self::Css {
            "</style"
        } else {
            "</script"
        };
        let mut out = String::with_capacity(value.len());
        for part in value.split_inclusive('<') {
            if out.ends_with('<')
                && part
                    .get(..needle.len() - 1)
                    .is_some_and(|s| s.eq_ignore_ascii_case(&needle[1..]))
            {
                out.push('\\');
            }
            out.push_str(part);
        }
        out
    }
}

#[derive(Default)]
struct Slots {
    block: Option<Range<usize>>,
    style_at: usize,
    body: Option<usize>,
    end: Option<usize>,
}
struct Scan<'a> {
    source: &'a str,
    offset: usize,
    wanted: CodeFile,
    templates: usize,
    start: Option<usize>,
    slots: Slots,
}

impl Slots {
    fn scan(source: &str, wanted: CodeFile) -> Self {
        let mut parser = Tokenizer::new(
            Scan {
                source,
                offset: 0,
                wanted,
                templates: 0,
                start: None,
                slots: Self::default(),
            },
            Default::default(),
        );
        let mut queue = BufferQueue::default();
        // A tag token is emitted at its closing '>', even with quoted '>' in attributes.
        for chunk in source.split_inclusive('>') {
            parser.sink.offset += chunk.len();
            queue.push_back(chunk.into());
            let _ = parser.feed(&mut queue);
            if parser.sink.slots.block.is_some() {
                break;
            }
        }
        parser.sink.slots
    }
}
impl TokenSink for Scan<'_> {
    type Handle = ();
    fn process_token(&mut self, token: Token, _: u64) -> TokenSinkResult<()> {
        use TokenSinkResult::{Continue, RawData};
        // Put a new stylesheet ahead of any script that reads computed styles.
        if matches!(token, Token::DoctypeToken(_)) && self.templates == 0 {
            self.slots.style_at = self.offset;
        }
        let Token::TagToken(tag) = token else {
            return Continue;
        };
        let name = tag.name.as_ref();
        let closing = tag.kind == EndTag;
        if name == "template" {
            self.templates = if closing {
                self.templates.saturating_sub(1)
            } else {
                self.templates + 1
            };
            return Continue;
        }
        if closing {
            if self.templates == 0 && matches!(name, "body" | "html" | "style" | "script") {
                let Some(at) = self.source[..self.offset].rfind('<') else {
                    return Continue;
                };
                match name {
                    "body" => self.slots.body = Some(at),
                    "html" => self.slots.end = Some(at),
                    _ => {
                        if let Some(start) = self.start.take() {
                            self.slots.block = Some(start..at)
                        }
                    }
                }
            }
            return Continue;
        }
        if self.templates == 0 {
            if matches!(name, "html" | "head") {
                self.slots.style_at = self.offset
            }
            let attr = |key: &str| {
                tag.attrs
                    .iter()
                    .find(|a| a.name.local.as_ref() == key)
                    .map(|a| a.value.trim())
            };
            let kind = attr("type").unwrap_or("").to_ascii_lowercase();
            let editable = match name {
                "style" => self.wanted == CodeFile::Css && matches!(kind.as_str(), "" | "text/css"),
                "script" => {
                    self.wanted == CodeFile::Js
                        && attr("src").is_none()
                        && matches!(
                            kind.as_str(),
                            "" | "module"
                                | "text/javascript"
                                | "application/javascript"
                                | "text/ecmascript"
                                | "application/ecmascript"
                        )
                }
                _ => false,
            };
            if editable {
                self.start = Some(self.offset)
            }
        }
        match name {
            "script" => RawData(states::ScriptData),
            "style" | "iframe" | "noscript" | "xmp" | "noembed" | "noframes" => {
                RawData(states::Rawtext)
            }
            "textarea" | "title" => RawData(states::Rcdata),
            "plaintext" => TokenSinkResult::Plaintext,
            _ => Continue,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::CodeFile::*;
    #[test]
    fn styles_precede_scripts_without_displacing_the_doctype() {
        let html = "<!DOCTYPE html><script>init()</script>";
        assert_eq!(
            Css.write(html, "b{}"),
            "<!DOCTYPE html><style>b{}</style><script>init()</script>"
        );
        assert_eq!(super::CodeFile::from_extension("JS"), Js);
        assert_eq!(super::CodeFile::from_extension("Css"), Css);
        assert_eq!(super::CodeFile::from_extension("html"), Html);
    }

    #[test]
    fn inline_files_preserve_other_blocks() {
        let html = r#"<!--<style>fake</style>--><textarea><script>x</script></textarea><template><style>x</style></template><STYLE data-x=">">中文</STYLE><script type="application/json">{}</script><script src="x"></script><SCRIPT type=module>a > b</SCRIPT><script>two</script>"#;
        assert_eq!(Css.read(html), "中文");
        assert_eq!(Js.read(html), "a > b");
        assert_eq!(Js.write(html, "ok"), html.replace("a > b", "ok"));
        assert_eq!(Css.write(html, ""), html.replace("中文", ""));
    }
    #[test]
    fn inline_files_insert_without_changing_document_or_fragment() {
        for html in ["<html><head></head><body>OK</body></html>", "<b>OK</b>"] {
            assert_eq!(Css.write(html, ""), html);
            let page = Js.write(&Css.write(html, "b{}"), "alert('</ScRiPt>')");
            assert_eq!(Css.read(&page), "b{}");
            assert_eq!(Js.read(&page), r"alert('<\/ScRiPt>')");
            assert_eq!(page.matches("</script>").count(), 1);
            if html.starts_with("<html>") {
                assert!(page.contains("</style></head><body>OK<script>"));
                assert!(page.ends_with("</script></body></html>"))
            }
        }
    }
}
