//! Isolated HTML preview with inline scripts in an opaque-origin child frame.
use super::*;

pub(super) fn preview_html(source: &str, revision: u64) -> String {
    use std::fmt::Write;
    let mut page = String::with_capacity(source.len() + 768);
    page.push_str(r#"<!doctype html><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><meta http-equiv="Content-Security-Policy" content="default-src 'none'; frame-src about:; style-src 'unsafe-inline'; script-src 'unsafe-inline'; connect-src 'none'; worker-src 'none'; object-src 'none'; img-src data: blob:; media-src data: blob:; font-src data:; base-uri 'none'; form-action 'none'"><style>body{margin:0}iframe{position:fixed;inset:0;width:100%;height:100%;border:0}</style><iframe sandbox="allow-scripts" srcdoc=""#);
    let trimmed = source.trim_start_matches(['\u{feff}', ' ', '\n', '\r', '\t']);
    if !["<!doctype", "<html"].iter().any(|tag| {
        trimmed
            .get(..tag.len())
            .is_some_and(|prefix| prefix.eq_ignore_ascii_case(tag))
    }) {
        page.push_str("&lt;!doctype html&gt;&lt;style&gt;:where(html,body){margin:0;height:100%}&lt;/style&gt;");
    }
    // Copy verbatim runs without four whole-document replacements.
    let mut start = 0;
    for (offset, byte) in source.bytes().enumerate() {
        let entity = match byte {
            b'&' => "&amp;",
            b'"' => "&quot;",
            b'<' => "&lt;",
            b'>' => "&gt;",
            _ => continue,
        };
        page.push_str(&source[start..offset]);
        page.push_str(entity);
        start = offset + 1;
    }
    page.push_str(&source[start..]);
    write!(page, r#""></iframe><!--preview-{revision}-->"#).unwrap();
    page
}

pub(super) fn preview(source: &str, revision: u64) -> View {
    view().size_full().test_id("Code preview").child(
        ui::element::web_view_html(preview_html(source, revision), None)
            .java_script_enabled(true)
            .allow_navigation(Vec::<String>::new())
            .w_full()
            .h_full(),
    )
}

#[test]
fn fragments_fill_the_viewport_and_full_pages_keep_their_defaults() {
    let html = preview_html("<b>设计 & CSS</b>", 7);
    assert!(html.contains("height:100%") && html.contains(":where(html,body)"));
    assert!(html.contains("&lt;b&gt;设计 &amp; CSS&lt;/b&gt;"));
    assert!(html.ends_with("<!--preview-7-->"));
    assert!(!preview_html("  <!DOCTYPE html><html></html>", 0).contains(":where("));
}
