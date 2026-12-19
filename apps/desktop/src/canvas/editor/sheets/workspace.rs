//! Each sheet owns a single source format and a single editing buffer.
use super::*;

fn tab(
    name: &'static str,
    svg: &'static str,
    selected: impl Fn() -> bool + 'static,
    click: impl Fn() + 'static,
) -> View {
    button()
        .flex_row()
        .flex_shrink_0()
        .tooltip(tip(name))
        .h(px(28.))
        .px(px(10.))
        .gap(px(6.))
        .test_id(name)
        .bg(move || rgb(tone(if selected() { GRAY } else { PAPER })))
        .on_press(click)
        .child(icon(svg, 14., INK))
        .child(when(move || window().width.0 >= 720., move || label(name)))
}

fn reading_page(source: &str) -> impl IntoElement + use<> {
    let (heading, body) = split_spec(source);
    scroll()
        .flex_1()
        .bg(rgb(0xffffff))
        .test_id("Spec preview")
        .child(
            view().items_center().child(
                view()
                    .w_full()
                    .max_w(px(816.))
                    .p(px(46.))
                    .gap(px(14.))
                    .child(
                        text(
                            if heading.is_empty() {
                                tr("Untitled")
                            } else {
                                heading
                            }
                            .to_owned(),
                        )
                        .text_size(px(38.))
                        .font_weight(FontWeight(700))
                        .text_color(rgb(if heading.is_empty() {
                            0xbcbcbc
                        } else {
                            0x202020
                        })),
                    )
                    .child(markdown(body, 1.)),
            ),
        )
}

pub(crate) fn expanded(ed: Editor) -> View {
    let Some(i) = ed.selected.get() else {
        return view();
    };
    let Some(l) = ed.layers.with_untracked(|ls| ls.get(i).cloned()) else {
        return view();
    };
    let Some(sheet) = l.style.sheet else {
        return view();
    };
    let id = l.archive_id;
    match sheet {
        CanvasSheet::Code(source) if source.is_empty() => {
            let choice = signal(None);
            view()
                .absolute()
                .size_full()
                .bg(rgb(tone(PAPER)))
                .child(dynamic(move || {
                    if let Some(format) = choice.get() {
                        let source = if format == Format::Wgsl { EXAMPLE } else { "" };
                        return editing(ed, i, id, l.name.clone(), format, source.into());
                    }
                    let option = move |format, name, svg, file| {
                        button()
                            .test_id(name)
                            .w(px(136.))
                            .h(px(104.))
                            .gap(px(6.))
                            .border_1()
                            .border_color(rgb(tone(LINE)))
                            .hover(|v| v.bg(rgb(tone(SELECT))).border_color(rgb(tone(BLUE))))
                            .on_press(move || choice.set(Some(format)))
                            .child(icon(svg, 22., BLUE))
                            .child(bold(name))
                            .child(text(file).text_size(px(11.)).text_color(rgb(tone(MUTED))))
                    };
                    center()
                        .flex_1()
                        .gap(px(16.))
                        .child(bold("Build with code"))
                        .child(
                            row()
                                .gap(px(12.))
                                .child(option(
                                    Format::Html,
                                    "HTML + CSS",
                                    glyph!("file"),
                                    "index.html",
                                ))
                                .child(option(
                                    Format::Wgsl,
                                    "Shader",
                                    glyph!("braces"),
                                    "shader.wgsl",
                                )),
                        )
                        .child(
                            button()
                                .test_id("Cancel sheet")
                                .px(px(14.))
                                .h(px(28.))
                                .on_press(move || ed.dismiss_popup())
                                .child(label("Cancel")),
                        )
                }))
        }
        CanvasSheet::Code(source) => editing(ed, i, id, l.name, Format::Html, source),
        CanvasSheet::Wgsl(source) => editing(ed, i, id, l.name, Format::Wgsl, source),
        CanvasSheet::Spec(source) => editing(ed, i, id, l.name, Format::Markdown, source),
    }
}

fn editing(ed: Editor, i: usize, id: u64, name: String, format: Format, source: String) -> View {
    let code = format != Format::Markdown;
    let buffer = signal(SharedString::from(source));
    let project = ed.archive_id.get_untracked();
    let show_preview = signal(false);
    let reload = signal(0_u64);
    let show_chat = signal(code && untracked(|| window().width.0) >= 960.);
    let close = move || ed.dismiss_popup();
    let save_close = move || {
        if ed.archive_id.get() == project {
            save(ed, i, id, format.wrap(buffer.get().to_string()));
        }
        close()
    };
    let open_file = move || {
        import(ed, format, move |s| {
            if ed.popup.get() == "Sheet editor"
                && ed.archive_id.get() == project
                && ed.selected.get() == Some(i)
                && ed.get(i).archive_id == id
            {
                buffer.set(s.into());
                show_preview.set(false);
            }
        });
    };
    let bar = row()
        .h(px(48.))
        .flex_shrink_0()
        .px(px(16.))
        .gap(px(8.))
        .border_b_1()
        .border_color(rgb(tone(LINE)));
    let controls = bar
        .child(
            button()
                .test_id("Back to canvas")
                .tooltip(tip("Back"))
                .w(px(24.))
                .h(px(28.))
                .on_press(save_close)
                .child(icon(glyph!("chevron-right"), 14., INK).rotate(deg(180.))),
        )
        .child(
            text(name)
                .max_w(move || px((window().width.0 - 630.).clamp(0., 160.)))
                .number_of_lines(1)
                .text_size(px(13.))
                .text_color(rgb(tone(INK))),
        )
        .child(
            action("Agents", glyph!("layout-sidebar"), move || {
                show_chat.set(!show_chat.get())
            })
            .test_id("Toggle sheet agent"),
        )
        .when(code, |v| {
            v.child(tab(
                "Browser",
                glyph!("player-play"),
                move || show_preview.get(),
                move || show_preview.set(true),
            ))
            .child(tab(
                "Files",
                glyph!("folder"),
                move || !show_preview.get(),
                move || show_preview.set(false),
            ))
            .child(when(
                move || show_preview.get(),
                move || {
                    button()
                        .test_id("Reload")
                        .tooltip(tip("Reload"))
                        .w(px(28.))
                        .h(px(28.))
                        .flex_shrink_0()
                        .on_press(move || reload.update(|n| *n += 1))
                        .child(icon(glyph!("rotate-clockwise"), 14., INK))
                },
            ))
        })
        .when(!code, |v| {
            v.child(tab(
                "Edit",
                glyph!("tool-spec"),
                move || !show_preview.get(),
                move || show_preview.set(false),
            ))
            .child(tab(
                "Preview",
                glyph!("file"),
                move || show_preview.get(),
                move || show_preview.set(true),
            ))
        })
        .child(spacer())
        .child(
            button()
                .test_id("Open source")
                .border_1()
                .border_color(rgb(tone(LINE)))
                .flex_row()
                .flex_shrink_0()
                .gap(px(6.))
                .px(px(10.))
                .h(px(28.))
                .tooltip(tip(format.open_label()))
                .on_press(open_file)
                .child(icon(glyph!("folder"), 14., INK))
                .child(when(
                    move || window().width.0 >= 800.,
                    move || label(format.open_label()),
                )),
        )
        .child(
            button()
                .test_id("Cancel sheet")
                .h(px(28.))
                .flex_shrink_0()
                .px(px(10.))
                .on_press(close)
                .child(label("Cancel")),
        )
        .child(
            primary_button()
                .test_id("Save sheet")
                .px(px(12.))
                .h(px(28.))
                .flex_shrink_0()
                .on_press(save_close)
                .child(bold("Save").text_color(rgb(PAPER))),
        );
    let content = when(
        move || show_preview.get(),
        move || {
            if code {
                // Remount the sandbox on reload, even when the source has not changed.
                view()
                    .flex_1()
                    .test_id("Browser view")
                    .child(dynamic(move || {
                        let revision = reload.get();
                        let source = buffer.get();
                        if source.trim().is_empty() {
                            center()
                                .flex_1()
                                .gap(px(12.))
                                .child(bold("Build with code"))
                                .child(
                                    outline()
                                        .p(px(8.))
                                        .on_press(open_file)
                                        .child(label(format.open_label())),
                                )
                        } else {
                            preview(ed, &source, format == Format::Wgsl, revision)
                        }
                    }))
            } else {
                view().flex_1().child(reading_page(&buffer.get()))
            }
        },
    )
    .otherwise(move || {
        view()
            .flex_1()
            .when(code, |v| {
                v.child(
                    row()
                        .h(px(36.))
                        .flex_shrink_0()
                        .px(px(16.))
                        .gap(px(8.))
                        .border_b_1()
                        .border_color(rgb(tone(LINE)))
                        .child(icon(
                            if format == Format::Wgsl {
                                glyph!("braces")
                            } else {
                                glyph!("file")
                            },
                            14.,
                            MUTED,
                        ))
                        .child(label(if format == Format::Wgsl {
                            "shader.wgsl"
                        } else {
                            "index.html"
                        })),
                )
            })
            .child(if code {
                let wgsl = format == Format::Wgsl;
                view()
                    .test_id("Code editor")
                    .flex_1()
                    .w_full()
                    .overflow_hidden()
                    .child(
                        nsh_base::editor()
                            .language(if wgsl { "wgsl" } else { "html" })
                            .font_family("JetBrains Mono")
                            .font_size(px(13.))
                            .line_height(px(21.))
                            .auto_focus(true)
                            .line_numbers(true)
                            .indent_guides(true)
                            .tab_size(if wgsl { 4u32 } else { 2u32 })
                            .auto_indent(true)
                            .folding(true)
                            .active_line(true)
                            .value(move || buffer.get())
                            .on_change(move |s: &SharedString| buffer.set(s.clone()))
                            .size_full(),
                    )
            } else {
                view().items_center().flex_1().child(
                    view().w_full().max_w(px(816.)).flex_1().p(px(46.)).child(
                        input()
                            .test_id("Spec editor")
                            .multiline(true)
                            .auto_focus(true)
                            .value(move || buffer.get().to_string())
                            .on_change(move |s: &str| buffer.set(s.to_owned().into()))
                            .font_family("Inter")
                            .text_size(px(16.))
                            .text_color(rgb(tone(INK)))
                            .flex_1()
                            .placeholder(tr("Untitled").to_owned()),
                    ),
                )
            })
    });
    view()
        .absolute()
        .w_full()
        .h_full()
        .bg(rgb(tone(PAPER)))
        .test_id("Expanded sheet")
        .child(controls)
        .child(
            view()
                .flex_row()
                .flex_1()
                .child(when(
                    move || show_chat.get(),
                    move || {
                        view()
                            .w(move || px((window().width.0 * 0.34).min(340.)))
                            .border_r_1()
                            .border_color(rgb(tone(LINE)))
                            .child(panels::sheet_agents(ed, format))
                    },
                ))
                .child(content),
        )
}
