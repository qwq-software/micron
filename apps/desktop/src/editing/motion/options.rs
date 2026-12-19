use super::*;

pub(super) const INTERVALS: [i32; 6] = [0, 10, 25, 50, 100, 250];
const GRID: [&str; 6] = ["Off", "10 ms", "25 ms", "50 ms", "100 ms", "250 ms"];
pub(super) const RATES: [i32; 4] = [0, 24, 30, 60];
const UNITS: [&str; 2] = ["Milliseconds", "Frames"];
const FPS: [&str; 3] = ["24 fps", "30 fps", "60 fps"];
const MODES: [Playback; 3] = [Playback::Once, Playback::Loop, Playback::PingPong];

pub(super) fn frame(ms: i32, rate: i32) -> i32 {
    (ms * rate + 500) / 1000
}
pub(super) fn seek_input(value: &str, rate: i32) -> Option<i32> {
    if rate == 0 {
        return parse_time(value);
    }
    let n = value.trim().parse::<i32>().ok()?;
    (0..=20 * rate)
        .contains(&n)
        .then(|| (n * 1000 + rate / 2) / rate)
}
pub(super) fn tick_label(ms: i32, rate: i32) -> String {
    if rate != 0 {
        format!("{}f", frame(ms, rate))
    } else if ms % 1000 == 0 {
        format!("{}s", ms / 1000)
    } else {
        format!("{ms}ms")
    }
}

pub(crate) fn options_menu(ed: Editor) -> View {
    let m = ed.motion;
    match ed.popup.get() {
        "Loop motion" => menu::choices(
            ed,
            &["Play once", "Loop", "Ping-pong"],
            MODES.iter().position(|v| *v == m.playback.get()),
            move |index| {
                m.playback.set(MODES[index]);
                m.reverse.set(false);
            },
        ),
        "Playback speed" => menu::choices(ed, &SPEEDS, Some(m.speed.get()), move |index| {
            m.speed.set(index)
        }),
        "Snap interval" => menu::choices(
            ed,
            &GRID,
            INTERVALS.iter().position(|v| *v == m.strip.grid.get()),
            move |index| m.strip.grid.set(INTERVALS[index]),
        ),
        "Easing" => {
            let selected = match current_easing(ed) {
                Some((_, Some(_))) => None,
                Some((ease, None)) => Some(ease),
                None => Some(m.ease.get()),
            };
            menu::choices(ed, &EASINGS, selected, move |index| {
                m.ease.set(index);
                strip::set_easing(ed, Some(index), None);
            })
        }
        "Timeline properties" => properties(ed),
        _ => view(),
    }
}

fn properties(ed: Editor) -> View {
    let m = ed.motion;
    let (x, _) = ed.cursor.get();
    let open = signal("");
    let field = move |title: &'static str,
                      values: &'static [i32],
                      labels: &'static [&'static str],
                      value: Signal<i32>| {
        let current = if title == "Units" {
            usize::from(value.get() != 0)
        } else {
            values.iter().position(|v| *v == value.get()).unwrap_or(0)
        };
        row()
            .child(label(title).text_color(rgb(tone(MUTED))))
            .child(spacer())
            .child(
                outline()
                    .test_id(&format!("Timeline {title}"))
                    .h(px(24.))
                    .px(px(8.))
                    .w(px(136.))
                    .when(title == "Grid", |v| {
                        v.bg(rgb(tone(GRAY))).border_color(rgb(tone(GRAY)))
                    })
                    .on_press(move || open.set(title))
                    .child(label(labels[current]).flex_1())
                    .child(down()),
            )
    };
    view()
        .test_id("Timeline panel")
        .absolute()
        .rounded(px(10.))
        .shadow_xl()
        .bg(rgb(tone(PAPER)))
        .w(px(240.))
        .left(px((x - 100.).clamp(4., (window().width.0 - 244.).max(4.))))
        .bottom(px(m.strip.height().clamp(
            4.,
            (window().height.0 - if m.strip.rate.get() == 0 { 208. } else { 240. }).max(4.),
        )))
        .child(
            row()
                .px(px(12.))
                .h(px(40.))
                .child(bold("Timeline properties"))
                .child(spacer())
                .child(
                    button()
                        .test_id("Close timeline properties")
                        .w(px(24.))
                        .h(px(24.))
                        .on_press(move || ed.dismiss_popup())
                        .child(icon(glyph!("x"), 14., INK)),
                ),
        )
        .child(divider())
        .child(
            view()
                .px(px(16.))
                .py(px(12.))
                .gap(px(8.))
                .child(field("Units", &[0, 30], &UNITS, m.strip.rate))
                .when(m.strip.rate.get() != 0, |v| {
                    v.child(field("Frame rate", &RATES[1..], &FPS, m.strip.rate))
                })
                .child(field("Grid", &INTERVALS, &GRID, m.strip.grid))
                .child(duration_control(ed, "Panel duration seconds")),
        )
        .child(divider())
        .child(
            row()
                .h(px(48.))
                .px(px(16.))
                .child(label("Loop").text_color(rgb(tone(MUTED))))
                .child(spacer())
                .child(
                    row()
                        .rounded(px(5.))
                        .bg(rgb(tone(GRAY)))
                        .w(px(136.))
                        .children(MODES.into_iter().enumerate().map(move |(n, mode)| {
                            let svg = [
                                glyph!("loop-off"),
                                glyph!("loop-repeat"),
                                glyph!("loop-alternate"),
                            ][n];
                            button()
                                .test_id(mode.label())
                                .h(px(24.))
                                .flex_1()
                                .rounded(px(5.))
                                .tooltip(
                                    view()
                                        .p(px(6.))
                                        .rounded(px(5.))
                                        .bg(rgb(MENU_BG))
                                        .child(label(mode.label()).text_color(rgb(PAPER))),
                                )
                                .style_when(
                                    move || m.playback.get() == mode,
                                    |s| {
                                        s.bg(rgb(tone(PAPER)))
                                            .border_1()
                                            .border_color(rgb(tone(LINE)))
                                    },
                                )
                                .on_press(move || {
                                    m.playback.set(mode);
                                    m.reverse.set(false)
                                })
                                .child(dynamic(move || {
                                    icon(
                                        svg,
                                        16.,
                                        if m.playback.get() == mode { INK } else { MUTED },
                                    )
                                }))
                        })),
                ),
        )
        .child(when(
            move || !open.get().is_empty(),
            move || {
                let (values, labels, value): (&[i32], &'static [&str], _) = if open.get() == "Units"
                {
                    (&[0, 30], &UNITS, m.strip.rate)
                } else if open.get() == "Frame rate" {
                    (&RATES[1..], &FPS, m.strip.rate)
                } else {
                    (&INTERVALS, &GRID, m.strip.grid)
                };
                let selected = if open.get() == "Units" {
                    Some(usize::from(value.get() != 0))
                } else {
                    values.iter().position(|n| *n == value.get())
                };
                view()
                    .absolute()
                    .w_full()
                    .h_full()
                    .child(
                        view()
                            .absolute()
                            .w_full()
                            .h_full()
                            .on_press(move || open.set("")),
                    )
                    .child(
                        chrome::dark(180.)
                            .absolute()
                            .right(px(10.))
                            .top(px(if open.get() == "Units" { 48. } else { 22. }))
                            .child(menu::choice_rows(open, labels, selected, move |n| {
                                value.set(values[n])
                            })),
                    )
            },
        ))
}

#[test]
fn ruler_and_frame_input_do_not_lose_elapsed_seconds() {
    assert_eq!(tick_label(1200, 0), "1200ms");
    for rate in [24, 30, 60] {
        for n in 0..=rate * 20 {
            let t = seek_input(&n.to_string(), rate).unwrap();
            assert_eq!(frame(t, rate), n);
        }
        assert_eq!(seek_input("-1", rate), None);
        assert_eq!(seek_input("999999999", rate), None);
    }
}
