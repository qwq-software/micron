use super::*;

pub fn tracks(ed: Editor) -> View {
    let tick_ms = duration(ed) / 20;
    let m = ed.motion;
    // Only membership changes should add/remove rows, not a layer's geometry or paint.
    let ids = computed(move || {
        ed.stacking.with(|order| {
            ed.layers.with(|layers| {
                order
                    .iter()
                    .copied()
                    .filter(|&i| {
                        layers
                            .get(i)
                            .is_some_and(|l| !l.style.keys.is_empty() || ed.contains(i))
                    })
                    .collect::<Vec<_>>()
            })
        })
    });
    let active_tick = computed(move || tick_index(m.time.get(), tick_ms));
    let has_key = computed(move || {
        ed.selected.get().is_some_and(|i| {
            ed.layers.with(|ls| {
                ls.get(i).is_some_and(|l| {
                    !l.locked
                        && l.style
                            .keys
                            .iter()
                            .any(|k| k.track == m.track.get() && k.ms == m.time.get())
                })
            })
        })
    });
    view()
        .gap(px(8.))
        .px(px(16.))
        .py(px(12.))
        .border_b_1()
        .border_color(rgb(tone(LINE)))
        .child(
            row().child(bold("Timeline")).child(spacer()).child(
                button()
                    .p(px(4.))
                    .on_press(move || export::animation(ed))
                    .child(label("Export GIF…").text_color(rgb(tone(BLUE)))),
            ),
        )
        .child(duration_control(ed, "Duration seconds"))
        .child(when(move || has_key.get(), move || strip::curve_field(ed)))
        .child(
            row().child(label("Current time")).child(spacer()).child(
                text(move || match m.strip.rate.get() {
                    0 => format!("{} ms", m.time.get()),
                    rate => format!("{} f", options::frame(m.time.get(), rate)),
                })
                .test_id("Timeline readout")
                .text_size(px(11.))
                .text_color(rgb(tone(INK))),
            ),
        )
        .child(
            row().child(label("Keyframe track")).child(spacer()).child(
                button()
                    .test_id("Keyframe track")
                    .tooltip(tip("Keyframe track"))
                    .p(px(5.))
                    .rounded(px(5.))
                    .bg(rgb(tone(GRAY)))
                    .on_press(move || ed.popup.set("Keyframe track"))
                    .child(
                        row()
                            .gap(px(6.))
                            .child(
                                text(move || tr(TRACKS[m.track.get()]))
                                    .text_size(px(11.))
                                    .text_color(rgb(tone(INK))),
                            )
                            .child(down()),
                    ),
            ),
        )
        .child(when(
            move || ids.with(|v| !v.is_empty()),
            move || {
                scroll()
                    .h(move || px((ids.with(Vec::len).min(4) * 44) as f32))
                    .child(view().child(each(
                        move || ids.get(),
                        |i| *i,
                        move |id, _| {
                            let i = id.get_untracked();
                            let ticks = computed(move || {
                                ed.layers.with(|ls| {
                                    ls.get(i).map_or([None; 21], |l| {
                                        key_ticks(&l.style.keys, m.track.get(), tick_ms)
                                    })
                                })
                            });
                            view()
                                .h(px(44.))
                                .child(
                                    button()
                                        .items_start()
                                        .on_press(move || ed.select(vec![i]))
                                        .child(
                                            text(move || {
                                                ed.layers.with(|ls| {
                                                    ls.get(i)
                                                        .map(|l| l.name.clone())
                                                        .unwrap_or_default()
                                                })
                                            })
                                            .number_of_lines(1)
                                            .text_size(px(11.))
                                            .text_color(move || {
                                                rgb(tone(if ed.contains(i) { BLUE } else { INK }))
                                            }),
                                        ),
                                )
                                .child(dynamic(move || {
                                    let ticks = ticks.get();
                                    row()
                                        .h(px(22.))
                                        .rounded(px(4.))
                                        .bg(rgb(tone(GRAY)))
                                        .children((0..=20).map(move |n| {
                                            let key = ticks[n as usize];
                                            let t = key.unwrap_or(n * tick_ms);
                                            button()
                                                .flex_1()
                                                .h(px(20.))
                                                .test_id(&format!("track-{i}-{t}"))
                                                .on_press(move || {
                                                    ed.select(vec![i]);
                                                    seek_to(ed, t);
                                                })
                                                .bg(move || {
                                                    rgb(tone(if active_tick.get() == n {
                                                        SELECT
                                                    } else {
                                                        GRAY
                                                    }))
                                                })
                                                .child(if key.is_some() {
                                                    center().child(icon(
                                                        glyph!("diamond"),
                                                        9.,
                                                        BLUE,
                                                    ))
                                                } else {
                                                    view().w(px(1.)).h(px(3.)).bg(rgb(tone(MUTED)))
                                                })
                                        }))
                                }))
                        },
                    )))
            },
        ))
        .child(when(
            move || has_key.get(),
            move || {
                row().gap(px(8.)).children(
                    [(-tick_ms, "Earlier"), (tick_ms, "Later")].into_iter().map(
                        move |(d, name)| {
                            button()
                                .p(px(5.))
                                .on_press(move || {
                                    strip::shift(ed, m.time.get(), d);
                                })
                                .child(label(name))
                        },
                    ),
                )
            },
        ))
}
