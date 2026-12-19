use super::*;

pub(super) fn page_export(ed: Editor) -> View {
    row()
        .h(px(24.))
        .test_id("Page export background")
        .gap(px(8.))
        .on_press(move || ed.set_background(|b| b.export = !b.export))
        .child(
            center()
                .border_1()
                .w(px(16.))
                .h(px(16.))
                .rounded(px(2.))
                .bg(rgb(tone(GRAY)))
                .border_color(rgb(if theme::is_dark() { MUTED } else { 0xcccccc }))
                .hover(|v| v.border_color(rgb(tone(MUTED))))
                .child(when(
                    move || ed.background().export,
                    || icon(glyph!("check"), 14., INK),
                )),
        )
        .child(label("Show in exports"))
}
fn parse_hex(s: &str) -> Option<u32> {
    if !s.bytes().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    let n = u32::from_str_radix(s, 16).ok()?;
    match s.len() {
        3 => Some(((n & 0xf00) << 8 | (n & 0xf0) << 4 | (n & 15)) * 17),
        6 => Some(n),
        _ => None,
    }
}
fn page_field(ed: Editor, color: bool) -> View {
    let read = move || {
        let b = ed.background();
        if color {
            format!("{:06X}", b.color)
        } else {
            b.opacity.to_string()
        }
    };
    let draft = signal(None::<String>);
    let save = move || {
        if let Some(s) = draft.get() {
            let s = s.trim().trim_start_matches('#');
            if color && let Some(c) = parse_hex(s) {
                ed.set_background(|b| b.color = c)
            }
            if !color && let Ok(a) = s.trim_end_matches('%').trim().parse::<i32>() {
                ed.set_background(|b| b.opacity = a.clamp(0, 100) as u8)
            }
            draft.set(None)
        }
    };
    view()
        .when(color, |v| v.flex_1())
        .when(!color, |v| v.w(px(26.)))
        .child(
            input()
                .font_family("Inter")
                .text_color(rgb(tone(INK)))
                .text_size(px(11.))
                .test_id(if color { "Page color" } else { "Page opacity" })
                .selection_color(rgb(0x008cff))
                .select_text_on_focus(true)
                .value(move || draft.get().unwrap_or_else(read))
                .on_change(move |s: &str| draft.set(Some(s.into())))
                .on_submit(move |_: &str| save())
                .on_blur(save),
        )
}
pub(crate) fn mode_menu(ed: Editor) -> View {
    let modes = ed
        .vars
        .with(|vs| {
            vs.first().and_then(|v| v.modes.as_ref()).map(|m| {
                std::iter::once(m.active.clone())
                    .chain(m.other.keys().cloned())
                    .collect::<Vec<_>>()
            })
        })
        .unwrap_or_default();
    let current = ed.background().variable_mode;
    chrome::dark(200.)
        .absolute()
        .right(px(8.))
        .top(px(ed.cursor.get().1 + 16.))
        .child(
            scroll()
                .h(px(((modes.len() + 1) as f32 * 24.).min(288.)))
                .child(
                    view().children(
                        std::iter::once(None)
                            .chain(modes.into_iter().map(Some))
                            .map(move |key| {
                                let title = key.clone().unwrap_or_else(|| tr("Inherit").into());
                                row()
                                    .test_id(&format!("page-mode-{title}"))
                                    .h(px(24.))
                                    .gap(px(8.))
                                    .px(px(6.))
                                    .rounded(px(5.))
                                    .hover(|v| v.bg(rgb(MENU_ACTIVE)))
                                    .child(
                                        icon(glyph!("check"), 14., PAPER)
                                            .opacity(if key == current { 1. } else { 0. }),
                                    )
                                    .child(
                                        text(title)
                                            .flex_1()
                                            .number_of_lines(1)
                                            .text_size(px(11.))
                                            .text_color(rgb(PAPER)),
                                    )
                                    .on_press(move || {
                                        ed.popup.set("");
                                        if ed.background().variable_mode != key {
                                            ed.set_background(|b| b.variable_mode = key.clone());
                                            ed.relayout(None);
                                        }
                                    })
                            }),
                    ),
                ),
        )
}
pub(super) fn page(ed: Editor) -> View {
    view()
        .pb(px(16.))
        .child(section("Page").test_id("Page section").child(when(
            move || {
                ed.vars
                    .with(|vs| vs.first().is_some_and(|v| v.modes.is_some()))
            },
            move || {
                button()
                    .test_id("Page variable mode")
                    .tooltip(tip("Apply variable mode"))
                    .w(px(24.))
                    .h(px(24.))
                    .bg(move || {
                        rgb(tone(if ed.popup.get() == "Page variable mode" {
                            SELECT
                        } else {
                            PAPER
                        }))
                    })
                    .on_press(move |e: &PressEvent| paint::open(ed, e, "Page variable mode"))
                    .child(dynamic(move || {
                        icon(
                            glyph!("page-mode"),
                            16.,
                            if ed.popup.get() == "Page variable mode" {
                                BLUE
                            } else {
                                INK
                            },
                        )
                    }))
            },
        )))
        .child(
            row()
                .ml(px(16.))
                .mr(px(8.))
                .h(px(32.))
                .gap(px(8.))
                .child(
                    row()
                        .flex_1()
                        .h(px(24.))
                        .bg(rgb(tone(GRAY)))
                        .rounded(px(5.))
                        .px(px(5.))
                        .gap(px(5.))
                        .child(
                            row()
                                .w(px(14.))
                                .h(px(14.))
                                .rounded(px(3.))
                                .overflow_hidden()
                                .test_id("Page swatch")
                                .tooltip(tip("Page color"))
                                .on_press(move |e: &PressEvent| paint::open(ed, e, "Page paint"))
                                .child(
                                    view()
                                        .flex_1()
                                        .h_full()
                                        .bg(move || rgb(ed.background().color)),
                                )
                                .child(
                                    view()
                                        .flex_1()
                                        .h_full()
                                        .child(properties::checker(7))
                                        .child(view().absolute().w_full().h_full().bg(move || {
                                            let bg = ed.background();
                                            paint::ink(bg.color, i32::from(bg.opacity))
                                        })),
                                )
                                .child(
                                    view()
                                        .absolute()
                                        .w_full()
                                        .h_full()
                                        .rounded(px(3.))
                                        .border_1()
                                        .border_color(rgba(0x0000001a))
                                        .pointer_events(PointerEvents::None),
                                ),
                        )
                        .child(page_field(ed, true))
                        .child(view().h(px(24.)).w(px(1.)).bg(rgb(tone(PAPER))))
                        .child(page_field(ed, false))
                        .child(label("%").text_color(rgb(tone(MUTED)))),
                )
                .child(
                    button()
                        .w(px(24.))
                        .h(px(24.))
                        .test_id("Page visibility")
                        .tooltip(tip("Toggle visibility"))
                        .on_press(move || ed.set_background(|b| b.visible = !b.visible))
                        .child(dynamic(move || {
                            icon(
                                if ed.background().visible {
                                    glyph!("eye")
                                } else {
                                    glyph!("eye-off")
                                },
                                16.,
                                INK,
                            )
                        })),
                ),
        )
        .child(page_export(ed).ml(px(16.)))
}
