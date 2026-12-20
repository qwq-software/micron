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
    let Some(sheet) = l.style.sheet.clone() else {
        return view();
    };
    let id = l.archive_id;
    match sheet {
        CanvasSheet::Code(source) => editing(ed, i, id, l.name.clone(), Format::Html, source),
        CanvasSheet::Spec(source) => editing(ed, i, id, l.name.clone(), Format::Markdown, source),
    }
}

fn editing(ed: Editor, i: usize, id: u64, name: String, format: Format, source: String) -> View {
    let code = format != Format::Markdown;
    let buffer = signal(SharedString::from(source));
    // Only splice the active buffer into the page on a tab change, preview or save.
    let page = signal(SharedString::from(""));
    let active = signal(CodeFile::Html);
    let combined = move || {
        active
            .get_untracked()
            .write(&page.get_untracked(), &buffer.get_untracked())
    };
    let switch = move |file: CodeFile| {
        if active.get_untracked() != file {
            let html = combined();
            buffer.set(SharedString::from(file.read(&html).to_owned()));
            page.set(html.into());
            active.set(file);
        }
    };
    let project = ed.archive_id.get_untracked();
    let show_preview = signal(false);
    let reload = signal(0_u64);
    let show_chat = signal(code && untracked(|| window().width.0) >= 960.);
    let close = move || ed.dismiss_popup();
    let save_close = move || {
        if ed.archive_id.get() == project {
            save(ed, i, id, format.wrap(combined()));
        }
        close()
    };
    let open_file = move || {
        import(ed, format, move |file, s| {
            if ed.popup.get() == "Sheet editor"
                && ed.archive_id.get() == project
                && ed.selected.get() == Some(i)
                && ed.get(i).archive_id == id
            {
                switch(file);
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
                        let source = combined();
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
                            preview(&source, revision)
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
                        .children(
                            [
                                (CodeFile::Html, "index.html"),
                                (CodeFile::Css, "style.css"),
                                (CodeFile::Js, "script.js"),
                            ]
                            .into_iter()
                            .map(move |(file, title)| {
                                button()
                                    .test_id(title)
                                    .h(px(26.))
                                    .px(px(8.))
                                    .flex_shrink_0()
                                    .bg(move || {
                                        rgb(tone(if active.get() == file { GRAY } else { PAPER }))
                                    })
                                    .on_press(move || switch(file))
                                    .child(label(title))
                            }),
                        ),
                )
            })
            .child(if code {
                view()
                    .test_id("Code editor")
                    .flex_1()
                    .w_full()
                    .overflow_hidden()
                    .child(dynamic(move || {
                        let file = active.get();
                        nsh_base::editor()
                            .language(match file {
                                CodeFile::Html => "html",
                                CodeFile::Css => "css",
                                CodeFile::Js => "js",
                            })
                            .font_family("JetBrains Mono")
                            .font_size(px(13.))
                            .line_height(px(21.))
                            .auto_focus(true)
                            .line_numbers(true)
                            .indent_guides(true)
                            .tab_size(2u32)
                            .auto_indent(true)
                            .folding(true)
                            .active_line(true)
                            .value(move || buffer.get())
                            .on_change(move |s: &SharedString| {
                                if active.get_untracked() == file {
                                    buffer.set(s.clone())
                                }
                            })
                            .size_full()
                    }))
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
