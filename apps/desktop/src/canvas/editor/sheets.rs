//! Canvas documents keep their source in the project. Running a code layer is
//! an explicit, local session action and is never restored from a project.
use crate::*;
use document::CanvasSheet;
use micron_export::sheets::split_spec;
use micron_html::code::CodeFile;

pub(super) fn create(ed: Editor, code: bool, x: f32, y: f32, bounds: Option<commands::Bounds>) {
    insert(
        ed,
        if code {
            CanvasSheet::Code(String::new())
        } else {
            CanvasSheet::Spec(String::new())
        },
        x,
        y,
        bounds,
    )
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Format {
    Html,
    Markdown,
}
impl Format {
    fn wrap(self, source: String) -> CanvasSheet {
        match self {
            Self::Html => CanvasSheet::Code(source),
            Self::Markdown => CanvasSheet::Spec(source),
        }
    }
    fn open_label(self) -> &'static str {
        match self {
            Self::Html => "Open code…",
            Self::Markdown => "Markdown file",
        }
    }
}

pub(crate) fn open_code(ed: Editor, format: Format) {
    let destination = (ed.archive_id.get(), ed.page.get());
    import(ed, format, move |file, source| {
        let source = file.write("", &source);
        if destination == (ed.archive_id.get(), ed.page.get()) && ed.tool.get() == toolbar::CODE {
            let (x, y) = ed.camera.get();
            let (w, h) = CODE_SIZE;
            insert(
                ed,
                format.wrap(source),
                x - w as f32 / 2.,
                y - h as f32 / 2.,
                None,
            );
        }
    })
}

const CODE_SIZE: (i32, i32) = (1512, 982);
fn insert(ed: Editor, sheet: CanvasSheet, x: f32, y: f32, bounds: Option<commands::Bounds>) {
    let code = sheet.code();
    let name = ed.next_layer_name(if code { "Code" } else { "Spec" });
    let mut l = drawing::new_layer(2, &name, ed.page.get());
    let (w, h) = if code { CODE_SIZE } else { (816, 1056) };
    let b = bounds.unwrap_or(commands::Bounds {
        x: x.round() as i32,
        y: y.round() as i32,
        w,
        h,
    });
    (l.x, l.y, l.w, l.h) = (b.x, b.y, b.w, b.h);
    l.fill = if code { 0xf8faff } else { 0xffffff };
    l.style.sheet = Some(sheet);
    ed.add(l);
}

fn save(ed: Editor, i: usize, id: u64, next: CanvasSheet) {
    let l = ed.get(i);
    if l.archive_id != id || l.locked || ed.ancestors_match(i, |_, p| p.locked) {
        return;
    }
    if let Some(sheet) = l.style.sheet.clone()
        && sheet.code() == next.code()
        && sheet != next
    {
        ed.ui.inspect.running.set(None);
        ed.edit(i, |l| l.style.sheet = Some(next));
    }
}

fn import(ed: Editor, format: Format, apply: impl Fn(CodeFile, String) + 'static) {
    use ui::file_dialog::{FileFilter, OpenDialog};
    let filter = match format {
        Format::Html => FileFilter::new("HTML / CSS / JS", ["html", "htm", "css", "js"]),
        Format::Markdown => FileFilter::new("Markdown", ["md", "markdown"]),
    };
    ed.spawn(async move {
        let Ok(Some(files)) = pick_paths(OpenDialog::files().filter(filter)).await else {
            return;
        };
        let Some(path) = files.first() else { return };
        use std::io::Read;
        let mut s = String::new();
        const LIMIT: u64 = 2 * 1024 * 1024;
        match std::fs::File::open(path).and_then(|f| f.take(LIMIT + 1).read_to_string(&mut s)) {
            Ok(n) if n <= LIMIT as usize => {
                let file = if format == Format::Html {
                    CodeFile::from_extension(
                        path.extension()
                            .and_then(|ext| ext.to_str())
                            .unwrap_or_default(),
                    )
                } else {
                    CodeFile::Html
                };
                apply(file, s.trim_start_matches('\u{feff}').to_owned())
            }
            _ => ed.notify("Cannot read document"),
        }
    });
}

fn action(name: &'static str, src: &'static str, f: impl Fn() + 'static) -> View {
    button()
        .test_id(name)
        .tooltip(tip(name))
        .w(px(18.))
        .h(px(20.))
        .justify_center()
        .on_press(f)
        .child(icon(src, 13., BLUE))
}

fn open_editor(ed: Editor, i: usize) {
    ed.editing.set(None);
    ed.select(vec![i]);
    ed.popup.set("Sheet editor");
}

fn run_or_edit(ed: Editor, i: usize, id: u64) {
    let Some(empty) = ed.layers.with_untracked(|ls| {
        let layer = ls.get(i)?;
        let sheet = layer.style.sheet.as_ref()?;
        (layer.archive_id == id && sheet.code()).then(|| sheet.source().trim().is_empty())
    }) else {
        return;
    };
    if empty {
        open_editor(ed, i);
    } else {
        ed.select(vec![i]);
        ed.ui.inspect.running.set(Some(id));
    }
}

pub(super) fn header(ed: Editor, i: usize) -> View {
    let Some((code, id)) = ed.layers.with(|ls| {
        let layer = ls.get(i)?;
        Some((layer.style.sheet.as_ref()?.code(), layer.archive_id))
    }) else {
        return view();
    };
    let running = ed.ui.inspect.running;
    let open = move || open_editor(ed, i);
    // Only the gutter and title move the sheet. Keep body edits and header
    // actions independent, and let the selection handles take resize drags.
    let drag = std::rc::Rc::new(gestures::move_layer(ed, i, gestures::DragSource::Handle));
    let grip = |v: View| {
        let drag = drag.clone();
        v.cursor(Cursor::Move)
            .on_touch(move |event: &ui::TouchEvent| drag(event))
            .on_press(move |e: &PressEvent| {
                if e.clicks == 2 {
                    open()
                } else {
                    ed.pick(i, e.modifiers.shift)
                }
            })
    };
    let side = || view().absolute().top(px(0.)).bottom(px(0.)).w(px(8.));
    view()
        .absolute()
        .w_full()
        .h_full()
        .pointer_events(PointerEvents::BoxNone)
        .rotate(move || {
            deg(ed
                .layers
                .with(|ls| ls.get(i).map_or(0., |l| l.angle as f32)))
        })
        .child(grip(side().left(px(-8.))).test_id(&format!("sheet-left-{i}")))
        .child(grip(side().right(px(-8.))))
        .child(grip(
            view()
                .absolute()
                .left(px(-8.))
                .right(px(-8.))
                .bottom(px(-8.))
                .h(px(8.)),
        ))
        .child(
            row()
                .absolute()
                .test_id(&format!("sheet-header-{i}"))
                .left(px(0.))
                .right(px(0.))
                .top(px(-28.))
                .h(px(28.))
                .rounded_tl(px(6.))
                .rounded_tr(px(6.))
                .pr(px(8.))
                .bg(rgb(tone(0xf9f9f9)))
                .overflow_hidden()
                .child(
                    grip(row().flex_1().h_full().pl(px(8.)).gap(px(4.)))
                        .test_id(&format!("sheet-title-{i}"))
                        .child(icon(
                            if code {
                                glyph!("braces")
                            } else {
                                glyph!("tool-spec")
                            },
                            12.,
                            BLUE,
                        ))
                        .child(
                            text(move || {
                                ed.layers.with(|ls| {
                                    ls.get(i).map(|l| l.name.clone()).unwrap_or_default()
                                })
                            })
                            .number_of_lines(1)
                            .text_size(px(11.))
                            .text_color(rgb(BLUE)),
                        ),
                )
                .child(action("Agents", glyph!("sparkles"), move || {
                    ed.select(vec![i]);
                    let chat = ed.settings.chat;
                    chat.detached.set(false);
                    chat.history_open.set(false);
                    chat.floating.set(false);
                    ed.minimized.set(false);
                    ed.tab.set(1);
                }))
                .when(code, |v| {
                    v.child(action("Comment", glyph!("message-circle"), move || {
                        ed.choose(6)
                    }))
                })
                .child(
                    action(
                        if code {
                            "Open code editor"
                        } else {
                            "Open full-screen editor"
                        },
                        glyph!("sheet-expand"),
                        open,
                    )
                    .test_id(&format!("sheet-expand-{i}")),
                )
                .when(code, |v| {
                    v.child(dynamic(move || {
                        if running.get() == Some(id) {
                            action("Close preview", glyph!("sheet-stop"), move || {
                                running.set(None)
                            })
                        } else {
                            action("Run", glyph!("player-play"), move || run_or_edit(ed, i, id))
                        }
                    }))
                }),
        )
}

// The outer page owns the policy. User HTML only runs in an opaque-origin
// iframe, without access to the host, top navigation, forms or popups.
mod preview;
use preview::preview;

pub(super) fn body(ed: Editor, i: usize, sheet: &CanvasSheet) -> View {
    let (id, width, height) = ed.layers.with_untracked(|ls| {
        ls.get(i)
            .map(|l| (l.archive_id, l.w.max(1), l.h.max(1)))
            .unwrap_or((0, 1, 1))
    });
    if sheet.code() {
        if ed.ui.inspect.running.get() == Some(id)
            && ed.selected.get() == Some(i)
            && !ed.preview.get()
        {
            return preview(sheet.source(), ed.ui.inspect.preview_revision.get());
        }
        // Keep the idle sheet useful without running untrusted source on load.
        let zoom = ed.paint_zoom.get();
        let empty = sheet.source().trim().is_empty();
        return center()
            .test_id("Code canvas")
            .w_full()
            .h_full()
            .bg(rgb(0xf8faff))
            .when(
                !ed.preview.get() && width as f32 * zoom >= 156. && height as f32 * zoom >= 48.,
                |v| {
                    v.child(
                        button()
                            .test_id("Code sheet action")
                            .flex_row()
                            .p(px(8.))
                            .on_press(move || run_or_edit(ed, i, id))
                            .gap(px(6.))
                            .child(icon(
                                if empty {
                                    glyph!("braces")
                                } else {
                                    glyph!("player-play")
                                },
                                15.,
                                0x526783,
                            ))
                            .child(
                                label(if empty { "Open code editor" } else { "Run" })
                                    .text_color(rgb(0x526783)),
                            ),
                    )
                },
            );
    }
    let zoom = ed.paint_zoom.get();
    let z = zoom * (width as f32 / 380.).min(1.);
    let source = sheet.source();
    let (title, content) = split_spec(source);
    let measured = signal(0_i32);
    // Measure the unconstrained content including padding, not its clipped viewport.
    let paper = view()
        .w_full()
        .flex_shrink_0()
        .on_layout(move |b: &ui::geometry::Bounds<ui::geometry::Points>| {
            measured.set((b.size.height.0 / zoom).ceil() as i32);
        })
        .p(px(46. * z))
        .gap(px(14. * z));
    let content_view = paper
        .child(
            text(
                if title.is_empty() {
                    tr("Untitled")
                } else {
                    title
                }
                .to_owned(),
            )
            .font_weight(FontWeight(700))
            .text_size(px(38. * z))
            .text_color(rgb(if title.is_empty() { 0xbcbcbc } else { 0x202020 })),
        )
        .child(if source.is_empty() {
            row()
                .flex_wrap()
                .gap(px(8. * z))
                .child(
                    button()
                        .test_id("Start typing")
                        .on_press(move || {
                            ed.edit_leaf(i);
                        })
                        .child(
                            text(tr("Start typing, or import"))
                                .text_size(px(16. * z))
                                .text_color(rgb(0xbcbcbc)),
                        ),
                )
                .child(
                    button()
                        .test_id("Import Markdown file")
                        .gap(px(4. * z))
                        .child(icon(glyph!("file"), 13. * z, 0xbcbcbc))
                        .on_press(move || {
                            let project = ed.archive_id.get();
                            import(ed, Format::Markdown, move |_, s| {
                                if project == ed.archive_id.get() {
                                    save(ed, i, id, CanvasSheet::Spec(s))
                                }
                            })
                        })
                        .child(
                            text(tr("Markdown file"))
                                .text_size(px(13. * z))
                                .text_color(rgb(0x999999)),
                        ),
                )
        } else {
            markdown(content, z)
        });
    view()
        .w_full()
        .h_full()
        .test_id("Spec canvas")
        .bg(rgb(0xffffff))
        .overflow_hidden()
        .child(content_view)
        .child(when(
            move || {
                ed.selected.get() == Some(i)
                    && ed.others.with(Vec::is_empty)
                    && !ed.preview.get()
                    && ed.motion.mode.get() != 3
            },
            move || {
                action("Fit to content", glyph!("fit"), move || {
                    let height = measured.get();
                    let layer = ed.get(i);
                    if height > 0
                        && height != layer.h
                        && layer.archive_id == id
                        && !ed.ancestors_match(i, |_, p| p.locked)
                    {
                        ed.edit(i, |layer| {
                            layout::set_dimension(layer, 1, height as f64, false)
                        });
                    }
                })
                .absolute()
                .right(px(10.))
                .bottom(px(10.))
                .rounded(px(5.))
                .bg(rgb(PAPER))
                .shadow_sm()
            },
        ))
}

fn markdown(content: &str, z: f32) -> View {
    view().child(
        nsh_base::text_view()
            .markdown(content.to_owned())
            .selectable(false)
            // Imported Markdown must not fetch external images when a project opens.
            .render_image(
                |image: &ui::element::InContext<
                    nsh_base::text_view::Image,
                    nsh_base::TextViewImageContext,
                >| text(image.0.alt.clone()),
            )
            .pointer_events(PointerEvents::None)
            .text_color(rgb(0x202020))
            .text_size(px(16. * z)),
    )
}

pub(super) fn inline(ed: Editor, i: usize) -> View {
    let l = ed.layers.with_untracked(|ls| ls[i].clone());
    let id = l.archive_id;
    let z = ed.zoom_factor() * (l.w as f32 / 380.).min(1.);
    let value = l
        .style
        .sheet
        .clone()
        .map(|s| s.source().to_owned())
        .unwrap_or_default();
    let started = std::cell::Cell::new(false);
    view()
        .w_full()
        .h_full()
        .bg(rgb(0xffffff))
        .p(px(46. * z))
        .child(
            input()
                .test_id("Spec editor")
                .multiline(true)
                .auto_focus(true)
                .text_size(px(16. * z))
                .text_color(rgb(0x202020))
                .flex_1()
                .default_value(value)
                .on_change(move |s: &str| {
                    let before = ed.get(i);
                    if before.archive_id != id
                        || before.locked
                        || ed.editing.get() != Some(i)
                        || ed.ancestors_match(i, |_, p| p.locked)
                    {
                        return;
                    }
                    if !started.replace(true) {
                        ed.checkpoint();
                    }
                    ed.layers.update(|ls| {
                        ls[i].override_fields(|l| l.style.sheet = Some(CanvasSheet::Spec(s.into())))
                    });
                    ed.sync_component(i, &before);
                })
                .on_blur(move || {
                    if ed.editing.get() == Some(i) {
                        ed.editing.set(None)
                    }
                }),
        )
}

mod workspace;
pub(crate) use workspace::expanded;

/// Keep the main tool palette mounted while the selected code layer changes.
pub(crate) fn code_bar(ed: Editor, i: usize) -> View {
    let id = untracked(|| ed.get(i).archive_id);
    row()
        .mb(px(8.))
        .h(px(40.))
        .px(px(8.))
        .gap(px(4.))
        .rounded(px(13.))
        .bg(rgb(tone(PAPER)))
        .shadow_md()
        .child(when(
            move || ed.ui.inspect.running.get() == Some(id),
            move || {
                action("Reload", glyph!("rotate-clockwise"), move || {
                    ed.ui.inspect.preview_revision.update(|v| *v += 1)
                })
            },
        ))
        .child(
            button()
                .flex_row()
                .gap(px(6.))
                .px(px(8.))
                .h(px(26.))
                .test_id("Open code editor")
                .on_press(move || {
                    ed.edit_leaf(i);
                })
                .child(icon(glyph!("braces"), 15., INK))
                .child(label("Open code editor")),
        )
}

#[cfg(test)]
mod tests {
    use super::preview::preview_html;
    use super::*;
    #[test]
    fn click_creates_independent_sheets_and_undo_stops_preview() {
        let runtime = ui::element::Runtime::default();
        let _guard = runtime.enter();
        let (owner, ()) = ui::element::create_root(|| {
            let ed = Editor::new(None);
            toolbar::code_tool(ed, toolbar::CODE);
            ed.draw(10., 20., None);
            let i = ed.selected.get().unwrap();
            let l = ed.get(i);
            assert_eq!((l.w, l.h), (1512, 982));
            assert!(matches!(l.style.sheet, Some(CanvasSheet::Code(_))));
            toolbar::code_tool(ed, toolbar::SPEC);
            ed.draw(-1000., 20., None);
            let spec = ed.get(ed.selected.get().unwrap());
            assert_eq!((spec.w, spec.h), (816, 1056));
            assert!(matches!(spec.style.sheet, Some(CanvasSheet::Spec(_))));
            ed.ui.inspect.running.set(Some(l.archive_id));
            ed.history(false);
            assert_eq!(ed.ui.inspect.running.get(), None);
            assert_eq!(ed.selected.get(), Some(i));
        });
        owner.dispose();
    }

    #[test]
    fn source_stays_inside_preview_attribute() {
        let page = preview_html(r#""></iframe><script>alert(1)</script>&"#, 0);
        assert_eq!(page.matches("</iframe>").count(), 1);
        assert!(!page.contains("<script>"));
        assert!(page.contains(r#"sandbox="allow-scripts" srcdoc=""#));
        assert!(page.contains("script-src 'unsafe-inline'"));
        assert!(page.contains("connect-src 'none'"));
        assert!(!page.contains("allow-same-origin"));
        assert!(page.contains("&lt;script&gt;alert(1)&lt;/script&gt;"));
    }
    #[test]
    fn spec_heading_is_optional() {
        assert_eq!(split_spec("# Heading\r\nBody"), ("Heading", "Body"));
        assert_eq!(split_spec("## Details"), ("", "## Details"));
    }
}
