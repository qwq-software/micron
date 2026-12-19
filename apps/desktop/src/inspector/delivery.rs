use super::*;

pub(crate) fn export(initial: bool, ed: Editor) -> View {
    // A format choice opens the current section, even when reselecting PNG.
    // Dismissing the popup leaves this panel's local disclosure unchanged.
    let closed_at = signal((!initial).then(|| ed.export_added.get_untracked()));
    let enabled = computed(move || closed_at.get() != Some(ed.export_added.get()));
    let expand = move |open: bool| closed_at.set((!open).then(|| ed.export_added.get_untracked()));
    let format = computed(move || ed.export_settings().format);
    let preview = signal(false);
    let scale = computed(move || ed.export_settings().scale);
    view()
        .child(
            section_row(
                bold("Export")
                    .text_color(move || rgb(tone(if enabled.get() { INK } else { MUTED }))),
            )
            .test_id("Export section")
            .on_press(move || expand(!enabled.get()))
            .child(when(
                move || !enabled.get(),
                move || add_button("Add export", || false).on_press(move || expand(true)),
            ))
            .when(ed.motion.mode.get() == 0, |v| {
                v.child(properties::format_disclosure(ed))
            }),
        )
        .child(when(
            move || enabled.get(),
            move || {
                view()
                    .px(px(16.))
                    .py(px(4.))
                    .gap(px(8.))
                    .child(when(
                        move || ed.motion.mode.get() == 3 && ed.selected.get().is_none(),
                        move || page::page_export(ed),
                    ))
                    .child(
                        row()
                            .h(px(24.))
                            .gap(px(8.))
                            .child(
                                row()
                                    .flex_1()
                                    .h(px(24.))
                                    .px(px(8.))
                                    .bg(rgb(tone(GRAY)))
                                    .rounded(px(5.))
                                    .tooltip(tip("Export scale"))
                                    .on_press(move |e: &PressEvent| {
                                        ed.cursor.set((e.page_position.x.0, e.page_position.y.0));
                                        ed.popup.set("Scale")
                                    })
                                    .child(
                                        text(move || format!("{}x", scale.get()))
                                            .text_size(px(12.))
                                            .text_color(rgb(tone(INK))),
                                    )
                                    .child(spacer())
                                    .child(down()),
                            )
                            .child(
                                outline()
                                    .flex_1()
                                    .h(px(24.))
                                    .px(px(8.))
                                    .test_id("Export format")
                                    .tooltip(tip("Export format"))
                                    .on_press(move |e: &PressEvent| {
                                        ed.cursor.set((e.page_position.x.0, e.page_position.y.0));
                                        ed.popup.set("Format")
                                    })
                                    .child(dynamic(move || label(export::FORMATS[format.get()])))
                                    .child(spacer())
                                    .child(down()),
                            )
                            .child(
                                button()
                                    .test_id("Export options")
                                    .tooltip(tip("Export options"))
                                    .on_press(move |e: &PressEvent| {
                                        ed.cursor.set((e.page_position.x.0, e.page_position.y.0));
                                        ed.popup.set("Export options")
                                    })
                                    .child(icon(glyph!("dots"), 18., INK)),
                            )
                            .child(
                                button()
                                    .tooltip(tip("Remove export"))
                                    .on_press(move || expand(false))
                                    .child(icon(glyph!("minus"), 16., INK)),
                            ),
                    )
                    .child(
                        outline()
                            .h(px(24.))
                            .justify_center()
                            .on_press(move || {
                                crate::export::save(ed, scale.get(), export::FORMATS[format.get()])
                            })
                            .child(
                                text(move || {
                                    format!("{} {}", tr("Export"), export::target_name(ed))
                                })
                                .text_size(px(11.))
                                .text_color(rgb(tone(INK)))
                                .number_of_lines(1),
                            ),
                    )
                    .child(
                        row()
                            .h(px(24.))
                            .gap(px(4.))
                            .mb(px(16.))
                            .test_id("Export preview")
                            .tooltip(tip("Export preview"))
                            .on_press(move || preview.update(|v| *v = !*v))
                            .child(dynamic(move || {
                                icon(
                                    if preview.get() {
                                        glyph!("chevron-down")
                                    } else {
                                        glyph!("chevron-right")
                                    },
                                    10.,
                                    MUTED,
                                )
                            }))
                            .child(label("Preview").text_color(rgb(tone(MUTED)))),
                    )
                    .child(when(
                        move || preview.get(),
                        move || {
                            dynamic(move || {
                                let preview = crate::export::preview_region(ed, scale.get());
                                if let Ok((xml, w, h)) = preview {
                                    center()
                                        .gap(px(6.))
                                        .child(
                                            svg(ImageSrc::svg_markup(&xml)).w(px(184.)).h(px(110.)),
                                        )
                                        .child(
                                            text(format!("{w} × {h}"))
                                                .text_size(px(11.))
                                                .text_color(rgb(tone(INK))),
                                        )
                                } else {
                                    center().child(label("No visible layers"))
                                }
                            })
                        },
                    ))
            },
        ))
}

pub(crate) fn export_options(ed: Editor) -> View {
    use export::Profile;
    let menu = signal("");
    // Snapshot the format on open so typing a suffix does not remount the input.
    let format = export::FORMATS[untracked(|| ed.export_settings().format)];
    let raster = export::raster_format(format);
    let profiles = [Profile::File, Profile::Srgb, Profile::DisplayP3];
    let profile = "Color profile";
    let sampling = "Image resampling";
    let dropdown = move |id: &'static str| {
        row()
            .child(
                label(id)
                    .number_of_lines(1)
                    .text_color(rgb(tone(MUTED)))
                    .w(px(108.)),
            )
            .child(
                outline()
                    .h(px(24.))
                    .px(px(7.))
                    .flex_1()
                    .test_id(id)
                    .on_press(move || menu.update(|open| *open = if *open == id { "" } else { id }))
                    .child(dynamic(move || {
                        let title = if id == profile {
                            ed.export_profile.get().label()
                        } else if ed.pixelated.get() {
                            "Pixelated"
                        } else {
                            "Detailed"
                        };
                        label(title).number_of_lines(1).flex_1().tooltip(tip(title))
                    }))
                    .child(down()),
            )
    };
    let (_, y) = ed.cursor.get();
    let size = window();
    let selected =
        ed.selected.get().is_some() && untracked(|| ed.active_slice().is_none()) && format != "PDF";
    let svg = format == "SVG";
    let height = 89. + if raster || svg { 64. } else { 0. } + if selected { 32. } else { 0. };
    let top = (y - 68.).clamp(6., (size.height.0 - height).max(6.));
    let label_cell = |s| label(s).text_color(rgb(tone(MUTED))).w(px(108.));
    view()
        .absolute()
        .w(px(240.))
        .top(px(top))
        .right(px(
            (ed.right_width() + 1.).min((size.width.0 - 246.).max(4.))
        ))
        .rounded(px(12.))
        .shadow_md()
        .bg(rgb(tone(PAPER)))
        .test_id("Export settings")
        .child(
            row()
                .h(px(40.))
                .px(px(12.))
                .child(bold("Export"))
                .child(spacer())
                .child(
                    button()
                        .w(px(24.))
                        .h(px(24.))
                        .test_id("Close export settings")
                        .tooltip(tip("Close"))
                        .on_press(move || ed.popup.set(""))
                        .child(icon(glyph!("x"), 16., INK)),
                ),
        )
        .child(divider())
        .child(
            view()
                .px(px(16.))
                .py(px(12.))
                .gap(px(8.))
                .child(
                    row().child(label_cell("Suffix")).child(
                        properties::field().flex_1().child(
                            input()
                                .flex_1()
                                .test_id("Export suffix")
                                .placeholder(tr("None"))
                                .text_size(px(11.))
                                .text_color(rgb(tone(INK)))
                                .value(move || ed.export_settings().suffix)
                                .on_change(move |s: &str| {
                                    ed.update_export(|config| {
                                        config.suffix = s
                                            .chars()
                                            .filter(|c| {
                                                !c.is_control() && !r#"\/:*?"<>|"#.contains(*c)
                                            })
                                            .take(32)
                                            .collect()
                                    })
                                }),
                        ),
                    ),
                )
                .when(raster, |v| {
                    v.child(dropdown(profile)).child(dropdown(sampling))
                })
                .when(selected, |v| {
                    v.child(export_check(
                        "Ignore overlapping layers",
                        ed.include_overlaps,
                        true,
                    ))
                })
                .when(svg, |v| {
                    v.child(export_check("Include id attribute", ed.export_ids, false))
                        .child(export_check("Outline text", ed.export_outline, false))
                }),
        )
        .child(when(
            move || !menu.get().is_empty(),
            move || {
                let color = menu.get() == profile;
                let entries = if color {
                    profiles.map(Profile::label).to_vec()
                } else {
                    vec!["Detailed", "Pixelated"]
                };
                let y = if color { 112. } else { 144. };
                let h = 8. + entries.len() as f32 * 24.;
                view()
                    .absolute()
                    .right(px(16.))
                    .top(px(if top + y + h > size.height.0 - 4. {
                        y - h - 28.
                    } else {
                        y
                    }))
                    .w(px(186.))
                    .p(px(4.))
                    .rounded(px(8.))
                    .shadow_md()
                    .bg(rgb(0x1e1e1e))
                    .children(entries.into_iter().enumerate().map(move |(index, title)| {
                        let active = if color {
                            ed.export_profile.get() == profiles[index]
                        } else {
                            ed.pixelated.get() == (index == 1)
                        };
                        row()
                            .h(px(24.))
                            .px(px(6.))
                            .gap(px(6.))
                            .rounded(px(4.))
                            .test_id(title)
                            .hover(|v| v.bg(rgb(BLUE)))
                            .child(
                                center()
                                    .w(px(14.))
                                    .when(active, |v| v.child(icon(glyph!("check"), 14., PAPER))),
                            )
                            .child(label(title).text_color(rgb(PAPER)).number_of_lines(1))
                            .on_press(move || {
                                menu.set("");
                                if color {
                                    ed.export_profile.set(profiles[index])
                                } else {
                                    ed.pixelated.set(index == 1)
                                }
                            })
                    }))
            },
        ))
}

fn export_check(title: &'static str, value: Signal<bool>, invert: bool) -> View {
    row()
        .h(px(24.))
        .gap(px(8.))
        .test_id(title)
        .on_press(move || value.update(|v| *v = !*v))
        .child(dynamic(move || {
            center()
                .w(px(16.))
                .h(px(16.))
                .rounded(px(4.))
                .border_1()
                .border_color(rgb(tone(LINE)))
                .when(value.get() != invert, |b| {
                    b.bg(rgb(BLUE)).child(icon(glyph!("check"), 14., PAPER))
                })
        }))
        .child(label(title))
}
