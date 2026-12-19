use super::*;

pub fn timeline(ed: Editor) -> View {
    let (start, tick_ms) = ed.motion.strip.window(duration(ed));
    let m = ed.motion;
    // Selection and undo may change the key without moving the playhead.
    let key_ease = computed(move || current_easing(ed));
    let keyed = move || key_ease.get().is_some();
    let easing = move || key_ease.get().map_or_else(|| m.ease.get(), |k| k.0);

    let advanced = m.strip.advanced;

    view()
        .absolute()
        .bottom(px(0.))
        .w_full()
        .bg(rgb(tone(PAPER)))
        .h(move || px(m.strip.height()))
        .test_id("Motion timeline")
        .child(
            view()
                .absolute()
                .top(px(0.))
                .w_full()
                .h(px(1.))
                .bg(rgb(tone(LINE))),
        )
        .child(
            view()
                .absolute()
                .top(px(47.))
                .w_full()
                .h(px(1.))
                .bg(rgb(tone(LINE))),
        )
        .child(
            row()
                .flex_1()
                .items_start()
                .child(transport(ed))
                .child(when(move || m.strip.folded.get(), spacer))
                .child(when(
                    move || !m.strip.folded.get(),
                    move || time_ruler(ed, start, tick_ms, keyed),
                ))
                .child(
                    row()
                        .h(px(48.))
                        .gap(px(4.))
                        .px(px(6.))
                        .flex_shrink_0()
                        .border_l_1()
                        .border_color(rgb(tone(LINE)))
                        .child(
                            button()
                                .w(px(24.))
                                .h(px(24.))
                                .test_id("Toggle keyframe")
                                .tooltip(tip("Toggle keyframe"))
                                .on_press(move || toggle_key(ed))
                                .child(dynamic(move || {
                                    icon(glyph!("keyframe"), 16., if keyed() { BLUE } else { INK })
                                })),
                        )
                        .child(
                            button()
                                .test_id("Timeline tracks")
                                .tooltip(tip("Timeline tracks"))
                                .w(px(24.))
                                .h(px(24.))
                                .rounded(px(5.))
                                .bg(move || {
                                    rgb(tone(if m.strip.details.get() { SELECT } else { PAPER }))
                                })
                                .on_press(move || m.strip.details.update(|on| *on = !*on))
                                .child(icon(glyph!("list"), 16., INK)),
                        )
                        .child(
                            button()
                                .test_id("Timeline controls")
                                .tooltip(tip("Timeline controls"))
                                .w(px(24.))
                                .h(px(24.))
                                .bg(move || rgb(tone(if advanced.get() { SELECT } else { PAPER })))
                                .on_press(move || {
                                    m.strip.folded.set(false);
                                    advanced.update(|v| *v = !*v)
                                })
                                .child(icon(glyph!("dots"), 16., INK)),
                        )
                        .child(strip::fold(m.strip)),
                ),
        )
        .child(when(
            move || m.strip.auto.get(),
            || {
                view()
                    .absolute()
                    .top(px(0.))
                    .h(px(2.))
                    .w_full()
                    .test_id("Recording bar")
                    .pointer_events(PointerEvents::None)
                    .bg(rgb(RECORD))
            },
        ))
        .child(strip::handle(m.strip))
        .child(when(
            move || !m.strip.folded.get() && advanced.get(),
            move || {
                row()
                    .absolute()
                    .bottom(px(0.))
                    .w_full()
                    .h(px(36.))
                    .px(px(8.))
                    .gap(px(4.))
                    .bg(rgb(tone(PAPER)))
                    .border_t_1()
                    .border_color(rgb(tone(LINE)))
                    .child(player::playback_options(ed))
                    .child(step(ed, false))
                    .child(step(ed, true))
                    .child(
                        button()
                            .test_id("Easing")
                            .tooltip(tip("Easing"))
                            .flex_row()
                            .flex_shrink_0()
                            .h(px(24.))
                            .w(px(104.))
                            .px(px(8.))
                            .gap(px(6.))
                            .bg(rgb(tone(GRAY)))
                            .child(icon(glyph!("easing"), 14., MUTED))
                            .on_press(move |e: &PressEvent| paint::open(ed, e, "Easing"))
                            .child(
                                text(move || {
                                    if key_ease.get().is_some_and(|k| k.1.is_some()) {
                                        tr("Custom")
                                    } else {
                                        tr(EASINGS[easing()])
                                    }
                                })
                                .text_size(px(11.))
                                .font_family("Inter")
                                .text_color(rgb(tone(INK)))
                                .flex_1(),
                            )
                            .child(down()),
                    )
                    .child(spacer())
                    .child(strip::tools(ed))
                    .child(strip::zoom_tools(ed, true))
                    .child(
                        button()
                            .test_id("Exit motion")
                            .tooltip(tip("Exit motion"))
                            .w(px(24.))
                            .h(px(24.))
                            .on_press(move || {
                                m.stop();
                                m.mode.set(1)
                            })
                            .child(icon(glyph!("x"), 16., INK)),
                    )
            },
        ))
        .child(when(
            move || !m.strip.folded.get() && !advanced.get(),
            move || {
                row()
                    .absolute()
                    .right(px(24.))
                    .bottom(px(14.))
                    .rounded(px(16.))
                    .bg(rgb(tone(PAPER)))
                    .shadow_xs()
                    .p(px(4.))
                    .child(strip::zoom_tools(ed, false))
            },
        ))
        .child(when(
            move || m.strip.details.get(),
            move || {
                view()
                    .absolute()
                    .left(px(10.))
                    .bottom(move || px(m.strip.height() + 6.))
                    .w(px(260.))
                    .rounded(px(12.))
                    .bg(rgb(tone(PAPER)))
                    .shadow_xs()
                    .child(
                        scroll()
                            .h(move || {
                                px((window().height.0 - m.strip.height() - 14.).clamp(64., 410.))
                            })
                            .child(dynamic(move || tracks(ed))),
                    )
            },
        ))
}

const RECORD: u32 = 0xf24822;
const AUTO_KEY: &str = glyph!("motion-auto-key");
const SETTINGS: &str = glyph!("motion-settings");
const HEAD: &str = glyph!("motion-playhead");

fn transport(ed: Editor) -> View {
    let m = ed.motion;
    let draft = signal(None::<String>);
    let commit = move || {
        if let Some(raw) = draft.get() {
            draft.set(None);
            if let Some(ms) = options::seek_input(&raw, m.strip.rate.get()) {
                m.strip.clear();
                seek_to(ed, ms.clamp(0, duration(ed)));
            }
        }
    };
    view()
        .test_id("Timeline sidebar")
        .w(move || px(ed.left_width().clamp(200., window().width.0.max(400.) / 2.)))
        .flex_shrink_0()
        .h_full()
        .border_r_1()
        .border_color(rgb(tone(LINE)))
        .child(
            row()
                .h(px(48.))
                .px(px(8.))
                .gap(px(4.))
                .child(player::play_button(ed))
                .child(
                    button()
                        .rounded(px(5.))
                        .hover(|v| v.bg(rgb(tone(GRAY))))
                        .test_id("Auto key")
                        .tooltip(tip("Auto key"))
                        .w(px(24.))
                        .h(px(24.))
                        .on_press(move || {
                            m.strip.auto.update(|on| *on = !*on);
                            m.seek(m.time.get())
                        })
                        .child(dynamic(move || {
                            icon(AUTO_KEY, 16., if m.strip.auto.get() { RECORD } else { INK })
                        })),
                )
                .child(
                    row()
                        .test_id("Timeline clock")
                        .ml(px(4.))
                        .h(px(24.))
                        .w(px(116.))
                        .rounded(px(5.))
                        .bg(rgb(tone(GRAY)))
                        .child(
                            input()
                                .test_id("Current time")
                                .tooltip(tip("Current time"))
                                .w(px(68.))
                                .h(px(24.))
                                .pl(px(8.))
                                .pr(px(0.))
                                .text_size(px(11.))
                                .text_color(rgb(tone(INK)))
                                .select_text_on_focus(true)
                                .on_focus(move || m.playing.set(false))
                                .value(move || {
                                    draft.get().unwrap_or_else(|| match m.strip.rate.get() {
                                        0 => format!(
                                            "00:{:02}:{:03}",
                                            m.time.get() / 1000,
                                            m.time.get() % 1000
                                        ),
                                        rate => options::frame(m.time.get(), rate).to_string(),
                                    })
                                })
                                .on_change(move |s: &str| draft.set(Some(s.into())))
                                .on_submit(move |_: &str| commit())
                                .on_blur(commit),
                        )
                        .child(
                            text(move || if m.strip.rate.get() == 0 { "ms" } else { "f" })
                                .flex_1()
                                .text_size(px(11.))
                                .text_color(rgb(tone(MUTED))),
                        )
                        .child(view().w(px(1.)).h_full().bg(rgb(tone(PAPER))))
                        .child(
                            button()
                                .test_id("Timeline properties")
                                .tooltip(tip("Timeline properties"))
                                .w(px(24.))
                                .h(px(24.))
                                .on_press(move |e: &PressEvent| {
                                    paint::open(ed, e, "Timeline properties")
                                })
                                .child(icon(SETTINGS, 16., INK)),
                        ),
                ),
        )
}

// Keep the first and last playhead centers inside the ruler at every window width.
pub(super) fn pitch(width: f32) -> f32 {
    ((width - 36.) / 20.).max(1.)
}
pub(super) fn position(width: f32, tick: f32) -> f32 {
    18. + tick * pitch(width)
}

// The 21 ruler cells are hit areas, not the time resolution.
pub(super) fn ruler_time(width: f32, x: f32, start: i32, tick: i32) -> i32 {
    start + (((x - 18.) / pitch(width)).clamp(0., 20.) * tick as f32).round() as i32
}
fn label_stride(width: f32, tick: i32, rate: i32) -> i32 {
    [1, 2, 4, 5, 10, 20]
        .into_iter()
        .find(|&n| n as f32 * pitch(width) >= 48. && (rate == 0 || n * tick * rate >= 1000))
        .unwrap_or(20)
}

fn time_ruler(
    ed: Editor,
    start: i32,
    tick_ms: i32,
    keyed: impl Fn() -> bool + Copy + 'static,
) -> View {
    let ruler = signal(0_f32);
    let scrub_origin = signal(None::<(f32, i32)>);
    let head_origin = signal(None::<(f32, i32)>);
    let head_x = move || {
        position(
            ruler.get(),
            (ed.motion.time.get() - start) as f32 / tick_ms as f32,
        )
    };

    let m = ed.motion;
    let seek = move |t| seek_to(ed, t);
    let resolve = move |x: f32, center: bool| {
        let width = ruler.get();
        let at = ruler_time(width, x, start, tick_ms);
        let end = duration(ed);
        let nearest = ed.layers.with(|layers| {
            let layer = layers.get(ed.selected.get()?)?;
            let track = m.track.get();
            layer
                .style
                .keys
                .iter()
                .filter(|k| k.track == track && (start..=start + 20 * tick_ms).contains(&k.ms))
                .map(|k| k.ms)
                .min_by_key(|ms| ms.abs_diff(at))
        });
        // A deliberate tick-center click selects the closest key in that cell.
        // Between ticks, use only the visible marker hit radius.
        nearest
            .filter(|ms| {
                (center && ms.abs_diff(at) * 2 <= tick_ms as u32)
                    || ms.abs_diff(at) as f32 * pitch(width) <= 8. * tick_ms as f32
            })
            .unwrap_or_else(|| m.strip.snap(at, end))
            .clamp(start, (start + 20 * tick_ms).min(end))
    };
    view().flex_1().h_full().child(
        row()
            .w_full()
            .items_start()
            .flex_1()
            .overflow_hidden()
            .test_id("Motion ruler")
            .on_wheel(move |e: &WheelEvent| m.strip.wheel(e, duration(ed), ruler.get()))
            .on_layout(move |b: &ui::geometry::Bounds<ui::geometry::Points>| {
                ruler.set(b.size.width.0);
            })
            .child(
                view()
                    .absolute()
                    .top(px(13.))
                    .w_full()
                    .h(px(1.))
                    .bg(rgb(tone(LINE))),
            )
            .children((0..=20).map(move |n| {
                let t = start + n * tick_ms;
                button()
                    .test_id(&format!("time-{t}"))
                    .on_touch(move |e: &ui::TouchEvent| match e.phase {
                        ui::TouchPhase::Start => {
                            scrub_origin.set(e.points.first().map(|p| {
                                let x = position(ruler.get(), n as f32) - pitch(ruler.get()) / 2.
                                    + p.location.x.0;
                                (p.page.x.0 - x, m.time.get())
                            }));
                            m.playing.set(false);
                        }
                        ui::TouchPhase::Move => {
                            if let (Some((left, _)), Some(p)) =
                                (scrub_origin.get(), e.points.first())
                            {
                                m.strip.clear();
                                seek(resolve(p.page.x.0 - left, false));
                            }
                        }
                        ui::TouchPhase::Cancel => {
                            if let Some((_, old)) = scrub_origin.get() {
                                seek(old);
                            }
                            scrub_origin.set(None)
                        }
                        ui::TouchPhase::End => scrub_origin.set(None),
                    })
                    .absolute()
                    .left(move || px(position(ruler.get(), n as f32) - pitch(ruler.get()) / 2.))
                    .w(move || px(pitch(ruler.get())))
                    .h(px(47.))
                    .on_press(move |e: &PressEvent| {
                        m.strip.clear();
                        let width = ruler.get();
                        let offset = if e.clicks == 0 {
                            0.
                        } else {
                            e.position.x.0 - pitch(width) / 2.
                        };
                        let offset = if offset.abs() <= 1. { 0. } else { offset };
                        seek(resolve(position(width, n as f32) + offset, offset == 0.));
                        if e.clicks == 2 && !keyed() {
                            toggle_key(ed)
                        }
                    })
                    .hover(|v| v.bg(rgba(0x00000000)))
                    .child(
                        view()
                            .absolute()
                            .top(px(4.))
                            .h(px(6.))
                            .w(px(1.))
                            .bg(rgb(tone(LINE)))
                            .pointer_events(PointerEvents::None),
                    )
                    .child(
                        text(move || {
                            let width = ruler.get();
                            let stride = label_stride(width, tick_ms, m.strip.rate.get());
                            if n % stride != 0 {
                                return String::new();
                            }
                            let rate = m.strip.rate.get();
                            // Only shorten labels when every second has a visible anchor.
                            if rate == 0
                                && m.strip.grid.get() == 0
                                && stride == 1
                                && start % 1000 == 0
                                && 1000 % tick_ms == 0
                                && t % 1000 != 0
                            {
                                options::tick_label(t % 1000, rate)
                            } else {
                                options::tick_label(t, rate)
                            }
                        })
                        .absolute()
                        .top(px(22.))
                        .text_size(px(11.))
                        .number_of_lines(1)
                        .text_color(rgb(tone(MUTED))),
                    )
            }))
            .child(dynamic(move || strip::grid(m.strip, ruler, start, tick_ms)))
            .child(strip::markers(ed, ruler, start, tick_ms))
            .child(
                view()
                    .absolute()
                    .pointer_events(PointerEvents::None)
                    .test_id("Playhead")
                    .w(px(1.))
                    .h_full()
                    .bg(move || rgb(if m.strip.auto.get() { RECORD } else { BLUE }))
                    .left(move || px(head_x() - 0.5)),
            )
            .child(
                view()
                    .absolute()
                    .test_id("Playhead handle")
                    .cursor(ui::Cursor::EwResize)
                    .w(px(17.))
                    .h(px(17.))
                    .left(move || px(head_x() - 8.5))
                    .on_touch(move |e: &ui::TouchEvent| {
                        if e.phase == ui::TouchPhase::Cancel {
                            if let Some((_, ms)) = head_origin.get() {
                                seek_to(ed, ms)
                            }
                            head_origin.set(None);
                            return;
                        }
                        if let Some(p) = e.points.first() {
                            let x = p.page.x.0;
                            if e.phase == ui::TouchPhase::Start {
                                m.playing.set(false);
                                m.strip.clear();
                                head_origin.set(Some((x, m.time.get())));
                            } else if let Some((origin, ms)) = head_origin.get() {
                                // Drag from the actual playhead time, including the sub-tick remainder.
                                let delta = ((x - origin) * tick_ms as f32 / pitch(ruler.get()))
                                    .round() as i32;
                                let t = (ms + delta).clamp(start, start + 20 * tick_ms);
                                seek(if delta == 0 {
                                    ms
                                } else {
                                    m.strip.snap(t, duration(ed))
                                });
                            }
                        }
                        if e.phase == ui::TouchPhase::End {
                            head_origin.set(None)
                        }
                    })
                    .child(dynamic(move || {
                        icon(HEAD, 17., if m.strip.auto.get() { RECORD } else { BLUE })
                    })),
            ),
    )
}

#[test]
fn ruler_precision_and_density() {
    assert_eq!(ruler_time(2036., 1043., 0, 100), 1025);
    assert_eq!(ruler_time(2036., -10., 300, 50), 300);
    assert_eq!(ruler_time(2036., 2050., 300, 50), 1300);
    assert_eq!(label_stride(2200., 100, 0), 1);
    assert_eq!(label_stride(600., 100, 0), 2);
    assert_eq!(label_stride(2200., 10, 24), 5);
}
