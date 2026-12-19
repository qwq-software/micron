use crate::*;
use chrome::{dark, entry};
#[derive(Clone, Copy)]
pub struct Options {
    pub recent: Signal<Vec<&'static str>>,
    pub inline: Signal<bool>,
    pub preview_frame: Signal<Option<usize>>,
    pub play_focus: Signal<Option<bool>>,
    pub guides: Signal<bool>,
    pub shortcuts: Signal<bool>,
    pub shortcut_tab: Signal<usize>,
    pub shortcut_used: Signal<Vec<String>>,
    pub pixel_snap: Signal<bool>,
    pub snap: Signal<bool>,
    pub rulers: Signal<bool>,
    pub grid: Signal<bool>,
    pub outlines: Signal<bool>,
    pub outline_hidden: Signal<bool>,
    pub outline_bounds: Signal<bool>,
    pub labels: Signal<bool>,
    pub comments: Signal<bool>,
}
type Toggle = (&'static str, Signal<bool>, &'static str);
impl Editor {
    pub(crate) fn canvas_flags(self) -> Vec<Toggle> {
        let o = self.options;
        vec![
            ("Pixel grid", o.grid, "⇧'"),
            ("Snap to objects", o.snap, ""),
            ("Snap to pixel grid", o.pixel_snap, "⇧⌘'"),
            ("Layout guides", o.guides, "⇧G"),
            ("Rulers", o.rulers, "⇧R"),
            ("Additional labels", o.labels, ""),
            ("Comments", o.comments, "⇧C"),
            ("Show outlines", o.outlines, "⇧⌘O"),
            ("Include hidden layers", o.outline_hidden, ""),
            ("Include object bounds", o.outline_bounds, ""),
        ]
    }
}
impl Options {
    pub fn new() -> Self {
        Self {
            recent: signal(vec![]),
            inline: signal(false),
            preview_frame: signal(None),
            play_focus: signal(None),
            guides: signal(true),
            shortcuts: signal(false),
            shortcut_tab: signal(0),
            shortcut_used: signal(vec![]),
            pixel_snap: signal(true),
            snap: signal(true),
            rulers: signal(false),
            grid: signal(true),
            outlines: signal(false),
            outline_hidden: signal(true),
            outline_bounds: signal(false),
            labels: signal(true),
            comments: signal(true),
        }
    }
}
fn tick(active: bool) -> View {
    center()
        .w(px(14.))
        .when(active, |v| v.child(icon(glyph!("check"), 14., PAPER)))
}
fn line() -> View {
    view().h(px(1.)).mx(px(-8.)).my(px(7.5)).bg(rgb(0x414141))
}
pub fn play(ed: Editor, inline: bool) {
    if ed.preview.get() || !matches!(ed.popup.get(), "" | "Prototype view" | "Quick preview") {
        return;
    }
    if ed.popup.get() == "Quick preview" {
        if inline {
            ed.dismiss_popup()
        } else {
            ed.present_from(ed.options.preview_frame.get())
        }
        return;
    }
    ed.options.inline.set(inline);
    ed.popup.set("");
    if inline {
        ed.options
            .preview_frame
            .set(motion::start_frame(ed, ed.selected.get()));
        ed.popup.set("Quick preview")
    } else {
        ed.present()
    }
}
pub fn play_menu(ed: Editor) -> View {
    let focus = ed.options.play_focus;
    dark(214.).absolute().top(px(44.)).right(px(70.)).children(
        [("Present", "⌥⌘↩"), ("Preview", "⇧Space")]
            .into_iter()
            .enumerate()
            .map(move |(n, (s, k))| {
                let active = ed.options.inline.get() == (n == 1);
                row()
                    .h(px(24.))
                    .gap(px(6.))
                    .px(px(4.))
                    .rounded(px(5.))
                    .test_id(&format!("play-{n}"))
                    .bg(move || {
                        rgb(if focus.get() == Some(n == 1) {
                            MENU_ACTIVE
                        } else {
                            MENU_BG
                        })
                    })
                    .on_mouse_enter(move |_: &MouseEvent| focus.set(Some(n == 1)))
                    .on_press(move || play(ed, n == 1))
                    .child(tick(active))
                    .child(icon(
                        if n == 0 {
                            glyph!("player-play")
                        } else {
                            glyph!("layout-sidebar")
                        },
                        16.,
                        PAPER,
                    ))
                    .child(label(s).text_color(rgb(PAPER)))
                    .child(spacer())
                    .child(menu_shortcut(k))
            }),
    )
}
pub fn step_preview(ed: Editor, delta: i32) {
    let current = ed.options.preview_frame;
    if let Some(i) = motion::neighbor(ed, current.get(), delta) {
        current.set(Some(i))
    }
}
pub fn preview(ed: Editor) -> View {
    let current = ed.options.preview_frame;
    let origin = motion::start_frame(ed, ed.selected.get());
    view()
        .absolute()
        .top(px(56.))
        .right(move || px(ed.right_width() + 12.))
        .w(px(342.))
        .p(px(12.))
        .rounded(px(12.))
        .shadow_xs()
        .bg(rgb(tone(PAPER)))
        .child(
            row()
                .h(px(30.))
                .child(bold("Preview"))
                .child(spacer())
                .child(dynamic(move || {
                    let ids = motion::slides(ed);
                    let n = motion::slide_index(ed, &ids, current.get()).map_or(0, |i| i + 1);
                    row()
                        .gap(px(4.))
                        .child(motion::navigation(
                            "Previous frame",
                            glyph!("prev"),
                            n > 1,
                            move || step_preview(ed, -1),
                        ))
                        .child(
                            text(format!("{n} / {}", ids.len()))
                                .text_size(px(11.))
                                .text_color(rgb(tone(MUTED))),
                        )
                        .child(motion::navigation(
                            "Next frame",
                            glyph!("chevron-right"),
                            n > 0 && n < ids.len(),
                            move || step_preview(ed, 1),
                        ))
                }))
                .child(spacer())
                .child(
                    button()
                        .test_id("Restart")
                        .tooltip(tip("Restart"))
                        .w(px(26.))
                        .h(px(26.))
                        .on_press(move || current.set(origin))
                        .child(icon(glyph!("rotate-clockwise"), 16., INK)),
                )
                .child(
                    button()
                        .test_id("Open in presentation view")
                        .tooltip(tip("Open in presentation view"))
                        .w(px(26.))
                        .h(px(26.))
                        .on_press(move || ed.present_from(current.get()))
                        .child(icon(glyph!("player-play"), 16., INK)),
                )
                .child(
                    button()
                        .w(px(26.))
                        .h(px(26.))
                        .test_id("Close preview")
                        .tooltip(tip("Close preview"))
                        .on_press(move || ed.popup.set(""))
                        .child(icon(glyph!("x"), 18., INK)),
                ),
        )
        .child(dynamic(move || {
            let ids = current
                .get()
                .map(|i| {
                    ed.branch_of(vec![i])
                        .into_iter()
                        .filter(|&j| ed.visible(j))
                        .collect::<Vec<_>>()
                })
                .unwrap_or_default();
            let ls = export::compact_selection(ed, &ids);
            let body = center()
                .h(px(300.))
                .bg(rgb(tone(GRAY)))
                .test_id("preview-stage");
            if let Ok((xml, w, h, (ox, oy))) = export::document_in(&ls, 1, None, None) {
                let scale = (290. / w as f32).min(260. / h as f32);
                let bounds = ls
                    .iter()
                    .rev()
                    .filter_map(|l| {
                        l.target
                            .filter(|&j| {
                                ed.visible(j) && ed.layers.with(|ls| ls[j].page == ed.page.get())
                            })
                            .map(|j| (l.x, l.y, l.w, l.h, j))
                    })
                    .collect::<Vec<_>>();
                let stage = view()
                    .test_id("preview-artwork")
                    .w(px(w as f32 * scale))
                    .h(px(h as f32 * scale))
                    .on_press(move |e: &PressEvent| {
                        let x = e.position.x.0 / scale + ox as f32;
                        let y = e.position.y.0 / scale + oy as f32;
                        if let Some(&(_, _, _, _, j)) = bounds.iter().find(|&&(a, b, w, h, _)| {
                            x >= a as f32
                                && y >= b as f32
                                && x <= (a + w) as f32
                                && y <= (b + h) as f32
                        }) {
                            current.set(Some(j))
                        }
                    })
                    .child(
                        svg(ImageSrc::svg_markup(&export::preview_markup(xml)))
                            .w_full()
                            .h_full(),
                    );
                body.child(stage).child(
                    text(ls[0].name.clone())
                        .text_size(px(11.))
                        .text_color(rgb(tone(INK))),
                )
            } else {
                body.child(label("No visible layers"))
            }
        }))
}
fn menu_shortcut(key: &str) -> Text {
    text(context::shortcut(
        key,
        ui::element::os() == ui::platform::Os::MacOs,
    ))
    .text_size(px(10.))
    .text_color(rgb(0xcccccc))
}
impl Editor {
    pub(crate) fn outline_view(self) -> bool {
        self.options.outlines.get() && !self.preview.get()
    }
    pub(crate) fn canvas_visibility(self) -> layout::CanvasVisibility {
        layout::CanvasVisibility {
            ignore_clips: self.outline_view(),
            include_hidden: self.reveal_hidden(),
        }
    }
    pub(crate) fn reveal_hidden(self) -> bool {
        self.outline_view() && self.options.outline_hidden.get()
    }
}

fn zoom_toggle(ed: Editor, title: &'static str, flag: Signal<bool>, key: &'static str) -> View {
    feedback(row())
        .h(px(24.))
        .gap(px(6.))
        .px(px(4.))
        .rounded(px(5.))
        .hover(|v| v.bg(rgb(MENU_ACTIVE)))
        .on_press(move || {
            flag.update(|v| *v = !*v);
            ed.popup.set("")
        })
        .child(tick(flag.get()))
        .child(label(title).text_color(rgb(PAPER)))
        .child(spacer())
        .child(menu_shortcut(key))
}

pub fn zoom(ed: Editor) -> View {
    let anchor = signal(None::<f32>);
    let hide = move |_: &MouseEvent| anchor.set(None);
    let show = move |e: &MouseEvent| anchor.set(Some(e.page_position.y.0 - e.position.y.0));
    let flags = ed.canvas_flags();
    let [main @ .., comments, outlines, hidden, bounds] = flags.as_slice() else {
        unreachable!()
    };
    let (grid, labels) = main.split_at(5);
    let toggle = move |(title, flag, key): Toggle| zoom_toggle(ed, title, flag, key);
    let (outlines, hidden, bounds) = (*outlines, *hidden, *bounds);
    let percent = (ed.zoom_factor() * 10000.).round() / 100.;
    let selection = ed.selected.get().is_some();
    let height = (window().height.0 - 88.).clamp(
        110.,
        62. + 24. * (14. + if selection { 1. } else { 0. }) + 32.,
    );
    dark(200.)
        .absolute()
        .right(px(8.))
        .top(px(79.))
        .child(
            input()
                .text_color(rgb(tone(INK)))
                .mx(px(16.))
                .h(px(30.))
                .p(px(6.))
                .border_2()
                .border_color(rgb(BLUE))
                .rounded(px(4.))
                .text_color(rgb(PAPER))
                .text_size(px(11.))
                .selection_color(rgb(0x275382))
                .auto_focus(true)
                .test_id("Zoom value")
                .select_text_on_focus(true)
                .default_value(format!("{percent}%"))
                .on_submit(move |s: &str| {
                    if let Ok(z) = s.trim().trim_end_matches('%').parse::<f32>()
                        && z.is_finite()
                    {
                        ed.set_magnification(z / 100.);
                        ed.popup.set("")
                    }
                }),
        )
        .child(line())
        .child(
            scroll().h(px(height - 62.)).child(
                view()
                    .children(
                        [
                            ("Zoom in", "⌘+"),
                            ("Zoom out", "⌘−"),
                            ("Zoom to fit", "⇧1"),
                            ("Zoom to selection", "⇧2"),
                        ]
                        .into_iter()
                        .filter(move |(s, _)| selection || *s != "Zoom to selection")
                        .map(move |(s, k)| {
                            entry(s)
                                .on_mouse_enter(hide)
                                .pl(px(24.))
                                .on_press(move || chrome::run(ed, s))
                                .child(menu_shortcut(k))
                        }),
                    )
                    .children(
                        [
                            (50, "Zoom to 50%"),
                            (100, "Zoom to 100%"),
                            (200, "Zoom to 200%"),
                        ]
                        .into_iter()
                        .map(move |(z, s)| {
                            row()
                                .on_mouse_enter(hide)
                                .h(px(24.))
                                .gap(px(6.))
                                .pl(px(4.))
                                .rounded(px(5.))
                                .hover(|v| v.bg(rgb(MENU_ACTIVE)))
                                .on_press(move || {
                                    ed.set_zoom(z);
                                    ed.popup.set("")
                                })
                                .child(tick((ed.zoom_factor() - z as f32 / 100.).abs() < 0.00001))
                                .child(label(s).text_color(rgb(PAPER)))
                                .when(z == 100, |v| {
                                    v.child(spacer()).pr(px(8.)).child(menu_shortcut("⇧0"))
                                })
                        }),
                    )
                    .child(line())
                    .children(
                        grid.iter().copied().map(move |(s, flag, k)| {
                            zoom_toggle(ed, s, flag, k).on_mouse_enter(hide)
                        }),
                    )
                    .child(
                        entry("Outlines")
                            .pl(px(24.))
                            .test_id("outline-options")
                            .bg(move || {
                                rgb(if anchor.get().is_some() {
                                    MENU_ACTIVE
                                } else {
                                    MENU_BG
                                })
                            })
                            .on_mouse_enter(show)
                            .on_press(move || {
                                if anchor.get().is_none() {
                                    anchor.set(Some(360.))
                                }
                            })
                            .child(icon(glyph!("chevron-right"), 12., PAPER)),
                    )
                    .children(
                        labels
                            .iter()
                            .copied()
                            .map(move |item| toggle(item).on_mouse_enter(hide)),
                    )
                    .child(line())
                    .child(toggle(*comments).on_mouse_enter(hide)),
            ),
        )
        .child(dynamic(move || {
            let Some(y) = anchor.get() else { return view() };
            let offset = (window().width.0 - 196.).clamp(0., 198.);
            dark(184.)
                .absolute()
                .right(px(offset))
                .top(px(
                    (y - 87.).clamp(-71., (window().height.0 - 191.).max(-71.))
                ))
                .child(toggle(outlines))
                .child(line())
                .child(toggle(hidden))
                .child(toggle(bounds))
        }))
}
pub fn grid(ed: Editor) -> AnyElement {
    dynamic(move || {
        let z = ed.zoom_factor();
        let rules = ed.options.rulers.get();
        let pixels = z >= 8. && ed.options.grid.get();
        let mut body = view()
            .absolute()
            .w_full()
            .h_full()
            .pointer_events(PointerEvents::None);
        if ed.preview.get() || (!rules && !pixels) {
            return body;
        }
        let cam = if rules { ed.camera.get() } else { (0., 0.) };
        let w = ed.canvas_width();
        let h = ed.canvas_height();
        for vertical in [false, true] {
            let (len, c) = if vertical { (h, cam.1) } else { (w, cam.0) };
            if pixels {
                let offset = move || {
                    let (x, y) = ed.camera.get();
                    px((len / 2. - if vertical { y * z } else { x * z }).rem_euclid(z))
                };
                let mut lines = view().absolute().w_full().h_full();
                lines = if vertical {
                    lines.top(offset)
                } else {
                    lines.left(offset)
                };
                body = body.child(lines.children((0..(len / z).ceil() as i32).map(move |k| {
                    let p = px(k as f32 * z);
                    let v = view().absolute().bg(rgba(0x0000000a));
                    if vertical {
                        v.top(p).h(px(1.)).w_full()
                    } else {
                        v.left(p).w(px(1.)).h_full()
                    }
                })))
            }
            if rules {
                let step = 10f32.powf((48. / z).log10().ceil());
                let first = ((c - len / 2. / z) / step).ceil();
                let bar = view().absolute().bg(rgb(tone(PAPER)));
                let bar = if vertical {
                    bar.w(px(19.)).h_full()
                } else {
                    bar.h(px(19.)).w_full()
                };
                body = body.child(
                    bar.children((0..=(len / (step * z)) as usize).map(move |i| {
                        let value = (first + i as f32) * step;
                        let p = px(len / 2. + (value - c) * z);
                        let t = text(format!("{value:.0}"))
                            .text_size(px(9.))
                            .text_color(rgb(tone(MUTED)))
                            .absolute();
                        if vertical {
                            t.top(p).rotate(deg(-90.))
                        } else {
                            t.left(p).top(px(4.))
                        }
                    })),
                )
            }
        }
        body
    })
}
pub fn share(ed: Editor) -> View {
    let close = move || ed.popup.set("");
    let (scope, target) = match ed.selected.get() {
        None => (
            "Share page",
            ed.pages.with(|pages| pages[ed.page.get()].clone()),
        ),
        Some(i) if ed.others.with(Vec::is_empty) => ("Share selection", ed.get(i).name),
        Some(_) => {
            let n = ed.others.with(Vec::len) + 1;
            ("Share selection", locale::with_value("{} layers", n))
        }
    };
    let copied = signal("Copy SVG link");
    let copy_link = move || {
        let Ok((doc, _, _)) = export::document(&export::selection(ed), 1, ed.export_background())
        else {
            ed.notify("No visible layers");
            return;
        };
        use std::fmt::Write;
        let mut url = String::with_capacity(20 + doc.len() * 3);
        url.push_str("data:image/svg+xml,");
        for byte in doc.bytes() {
            let _ = write!(url, "%{byte:02X}");
        }
        menu::copy_feedback(url, copied);
    };
    let header = row()
        .h(px(56.))
        .px(px(16.))
        .gap(px(8.))
        .child(bold(scope).text_size(px(14.)).flex_1())
        .child(
            primary_button()
                .test_id("Copy SVG link")
                .h(px(32.))
                .px(px(12.))
                .on_press(copy_link)
                .child(
                    text(move || tr(copied.get()))
                        .text_size(px(12.))
                        .text_color(rgb(PAPER)),
                ),
        )
        .child(
            button()
                .test_id("Close share")
                .tooltip(tip("Close share"))
                .w(px(28.))
                .h(px(28.))
                .on_press(close)
                .child(icon(glyph!("x"), 16., INK)),
        );
    let target_row = row()
        .px(px(16.))
        .py(px(12.))
        .gap(px(10.))
        .child(
            center()
                .w(px(32.))
                .h(px(32.))
                .rounded(px(8.))
                .bg(rgb(tone(GRAY)))
                .child(icon(
                    if ed.selected.get().is_some() {
                        glyph!("squares-selected")
                    } else {
                        glyph!("file")
                    },
                    18.,
                    INK,
                )),
        )
        .child(
            view()
                .flex_1()
                .gap(px(3.))
                .child(
                    text(target)
                        .test_id("Share target")
                        .number_of_lines(1)
                        .text_size(px(12.))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(rgb(tone(INK))),
                )
                .child(
                    label("The SVG link is a snapshot. It does not grant project access.")
                        .text_color(rgb(tone(MUTED))),
                ),
        );
    let body = view().child(target_row);
    let action = move |name: &'static str, command: &'static str, symbol: &'static str| {
        button()
            .test_id(name)
            .flex_row()
            .flex_1()
            .justify_start()
            .gap(px(8.))
            .px(px(8.))
            .h(px(34.))
            .on_press(move || chrome::run(ed, command))
            .child(icon(symbol, 16., MUTED))
            .child(label(name).text_size(px(12.)))
    };
    let actions = view()
        .p(px(8.))
        .child(
            row()
                .child(action("Save PNG…", "Export PNG", glyph!("arrow-down")))
                .child(action("Save SVG…", "Export SVG", glyph!("arrow-down"))),
        )
        .child(
            row()
                .child(action("Save HTML…", "Export HTML", glyph!("braces")))
                .child(action("Copy as SVG", "Copy as SVG", glyph!("code"))),
        )
        .child(row().child(action(
            "Save project as…",
            "Save project as…",
            glyph!("file"),
        )));
    let size = window();
    view()
        .absolute()
        .w_full()
        .h_full()
        .items_center()
        .justify_center()
        .child(
            view()
                .absolute()
                .w_full()
                .h_full()
                .bg(rgba(0x00000059))
                .on_press(close),
        )
        .child(
            view()
                .test_id("Share dialog")
                .w(px((size.width.0 - 24.).clamp(0., 468.)))
                .rounded(px(14.))
                .bg(rgb(tone(PAPER)))
                .shadow_xs()
                .child(header)
                .child(divider())
                .child(
                    scroll()
                        .max_h(px((size.height.0 - 84.).max(1.)))
                        .child(body.child(divider()).child(actions)),
                ),
        )
}
