//! Preview documents are isolated from the host. Only the compiled program is
//! shared between the editor and canvas, never the playback clock.
use super::*;

pub(super) fn preview_html(source: &str, revision: u64) -> String {
    use std::fmt::Write;
    let mut page = String::with_capacity(source.len() + 768);
    page.push_str(r#"<!doctype html><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><meta http-equiv="Content-Security-Policy" content="default-src 'none'; frame-src about:; style-src 'unsafe-inline'; script-src 'none'; img-src data: blob:; media-src data: blob:; font-src data:; base-uri 'none'; form-action 'none'"><style>body{margin:0}iframe{position:fixed;inset:0;width:100%;height:100%;border:0}</style><iframe sandbox="" srcdoc=""#);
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

fn compile(
    cache: Signal<Option<ui::shader::Shader>>,
    source: &str,
) -> Result<ui::shader::Shader, ui::shader::ShaderError> {
    if let Some(program) =
        cache.with_untracked(|last| last.as_ref().filter(|s| s.source() == source).cloned())
    {
        return Ok(program);
    }
    let shader = ui::shader::Shader::compile(source)?;
    cache.set(Some(shader.clone()));
    Ok(shader)
}

pub(super) fn preview(ed: Editor, source: &str, wgsl: bool, revision: u64) -> View {
    if !wgsl {
        return view().size_full().test_id("Code preview").child(
            ui::element::web_view_html(preview_html(source, revision), None)
                .allow_navigation(Vec::<String>::new())
                .w_full()
                .h_full(),
        );
    }
    let shader = match compile(ed.ui.inspect.preview_shader, source) {
        Ok(shader) => shader,
        Err(err) => {
            return view().flex_1().p(px(16.)).test_id("WGSL error").child(
                scroll()
                    .flex_1()
                    .child(text(err.to_string()).text_color(rgb(0xd43838))),
            );
        }
    };
    let animated = shader.animated();
    let paused = signal(false);
    let error = signal(String::new());
    view().size_full().test_id("WGSL preview").child(
        when(
            move || error.with(String::is_empty),
            move || {
                view()
                    .size_full()
                    .child(
                        ui::element::shader()
                            .source(shader.clone())
                            .paused(move || paused.get())
                            .w_full()
                            .h_full()
                            .on_error(move |e: &ui::element::ShaderErrorEvent| {
                                error.set(e.message.clone())
                            }),
                    )
                    .when(animated, |v| {
                        v.child(dynamic(move || {
                            let (name, glyph) = if paused.get() {
                                ("Resume", glyph!("player-play"))
                            } else {
                                ("Pause", glyph!("pause"))
                            };
                            button()
                                .test_id(name)
                                .tooltip(tip(name))
                                .absolute()
                                .bottom(px(12.))
                                .right(px(12.))
                                .w(px(28.))
                                .h(px(28.))
                                .bg(rgb(tone(PAPER)))
                                .shadow_sm()
                                .on_press(move || paused.update(|p| *p = !*p))
                                .child(icon(glyph, 14., INK))
                        }))
                    })
            },
        )
        .otherwise(move || text(error.get()).text_color(rgb(0xd43838))),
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

#[test]
fn shader_reuse_is_content_based_and_errors_never_display_old_programs() {
    let runtime = ui::element::Runtime::default();
    let _guard = runtime.enter();
    let (owner, ()) = ui::element::create_root(|| {
        let cache = signal(None);
        let first = compile(cache, EXAMPLE).unwrap();
        assert!(first.animated());
        assert!(compile(cache, "invalid").is_err());
        let second = compile(cache, EXAMPLE).unwrap();
        assert!(std::ptr::eq(first.source(), second.source()));
        let still = compile(
            cache,
            "fn shade(uv: vec2f) -> vec4f { return vec4f(uv, 0., 1.); }",
        )
        .unwrap();
        assert!(!still.animated());
        assert_ne!(still.source(), first.source());
    });
    owner.dispose();
}
