use super::*;

// Keep the fields mounted while dragging the crop controls.
pub(super) fn section(ed: Editor, i: usize) -> View {
    let media_kind = computed(move || {
        ed.layers
            .with(|ls| ls.get(i)?.style.bitmap.as_ref().map(|b| b.video.is_some()))
    });
    view().child(dynamic(move || controls(ed, i, media_kind.get())))
}

fn controls(ed: Editor, i: usize, media_kind: Option<bool>) -> View {
    let Some(movie) = media_kind else {
        return view();
    };
    let replace = if movie {
        "Replace video"
    } else {
        "Replace image"
    };
    let modes = [
        ("Fill", r#"M2 5V2h3m6 0h3v3m0 6v3h-3m-6 0H2v-3M4 4h8v8H4z"#),
        ("Fit", r#"M1.5 1.5h13v13h-13zM4 5.5h8v5H4z"#),
        ("Crop", r#"M4 1v11h11M1 4h11v11M6 10l8-8"#),
        (
            "Stretch",
            r#"M1 8h14M4 5L1 8l3 3m8-6 3 3-3 3M8 2v12M6 4l2-2 2 2M6 12l2 2 2-2"#,
        ),
        ("Tile", r#"M2 2h5v5H2zM9 2h5v5H9zM2 9h5v5H2zM9 9h5v5H9z"#),
    ];
    let count = if movie { 4 } else { 5 };
    let modes = modes.into_iter().take(count).enumerate().map(move |(n, (name, path))| {
        let active = move || ed.get(i).style.image_mode == n;
        let svg = format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-linecap="round" stroke-linejoin="round"><path d="{path}"/></svg>"#
        );
        segment(active)
            .test_id(&format!("image-{name}"))
            .tooltip(tip(name))
            .on_press(move || {
                if !active() {
                    ed.edit(i, |l| l.style.image_mode = n);
                }
            })
            .child(dynamic(move || icon(&svg, 16., if active() { INK } else { MUTED })))
    });
    let strip = segmented().children(modes);
    block()
        .pr(px(16.))
        .child(
            title(if movie { "Video" } else { "Image" }).child(
                outline()
                    .test_id(replace)
                    .tooltip(tip(replace))
                    .px(px(7.))
                    .h(px(24.))
                    .gap(px(5.))
                    .hover(|v| v.bg(rgb(tone(GRAY))))
                    .on_press(move || media::choose_fill(ed, Some(i), None, Some(movie)))
                    .child(icon(glyph!("swap-tips"), 14., INK))
                    .child(label("Replace")),
            ),
        )
        .child(strip)
        .child(when(
            move || ed.get(i).style.image_mode == 2,
            move || {
                view()
                    .pt(px(8.))
                    .gap(px(8.))
                    .child(
                        row()
                            .gap(px(8.))
                            .child(
                                number(
                                    ed,
                                    i,
                                    "Crop zoom",
                                    glyph!("sheet-expand"),
                                    |l| l.style.crop_zoom,
                                    |l, n| l.style.crop_zoom = n.clamp(100, 800),
                                )
                                .child(caption("%")),
                            )
                            .child(
                                outline()
                                    .h(px(24.))
                                    .px(px(8.))
                                    .test_id("Reset crop")
                                    .hover(|v| v.bg(rgb(tone(GRAY))))
                                    .on_press(move || {
                                        ed.edit(i, |l| {
                                            l.style.crop_zoom = 100;
                                            l.style.crop_position = [50; 2]
                                        })
                                    })
                                    .child(label("Reset")),
                            ),
                    )
                    .child(row().gap(px(8.)).children([0, 1].map(move |a| {
                        number(
                            ed,
                            i,
                            ["Crop X", "Crop Y"][a],
                            ["X", "Y"][a],
                            move |l| l.style.crop_position[a],
                            move |l, n| l.style.crop_position[a] = n.clamp(0, 100),
                        )
                        .child(caption("%"))
                    })))
            },
        ))
        .when(movie, |v| {
            v.child(
                view()
                    .pt(px(8.))
                    .child(option(
                        "Autoplay",
                        move || ed.get(i).style.playback.autoplay,
                        move || ed.edit(i, |l| l.style.playback.autoplay ^= true),
                    ))
                    .child(option(
                        "Loop",
                        move || ed.get(i).style.playback.looping,
                        move || ed.edit(i, |l| l.style.playback.looping ^= true),
                    ))
                    .child(option(
                        "Sound",
                        move || ed.get(i).style.playback.sound,
                        move || ed.edit(i, |l| l.style.playback.sound ^= true),
                    )),
            )
        })
}
