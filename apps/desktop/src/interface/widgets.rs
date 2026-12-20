use crate::*;

pub(crate) const PURPLE: u32 = 0x8638e5;
pub(crate) const INK: u32 = 0x202020;
pub(crate) const MUTED: u32 = 0x696969;
pub(crate) const LINE: u32 = 0xe6e6e6;
pub(crate) const PAPER: u32 = 0xffffff;
pub(crate) const GRAY: u32 = 0xf5f5f5;
pub(crate) const BLUE: u32 = 0x0d99ff;
pub(crate) const SELECT: u32 = 0xe4f2ff;
// Floating menus use light labels in both themes.
pub(crate) const MENU_BG: u32 = 0x1f1f21;
pub(crate) const MENU_ACTIVE: u32 = 0x124977;

pub(crate) fn brand_mark() -> Svg {
    svg(ImageSrc::svg_markup(glyph!("brand-micron")))
        .w(px(20.))
        .h(px(20.))
}

pub(crate) fn icon(markup: &str, side: f32, color: u32) -> Svg {
    let color = if matches!(color, INK | MUTED | PURPLE | 0x007aff) {
        tone(color)
    } else {
        color
    };
    let source = markup
        .replace("currentColor", &format!("#{color:06x}"))
        .replace(
            "stroke-width=\"2\"",
            &format!("stroke-width=\"{}\"", (24. / side).max(1.25)),
        );
    svg(ImageSrc::svg_markup(&source)).w(px(side)).h(px(side))
}
pub(crate) fn row() -> View {
    view().flex_row().items_center()
}
pub(crate) fn center() -> View {
    view().items_center().justify_center()
}
// Keep the entire heading clickable, with hover feedback at the trailing edge.
pub(crate) fn inspector_fold_parts(open: impl Fn() -> bool + 'static) -> (View, View) {
    let hovered = signal(false);
    let header = row()
        .h(px(theme::SECTION))
        .flex_shrink_0()
        .on_mouse_enter(move |_: &MouseEvent| hovered.set(true))
        .on_mouse_leave(move |_: &MouseEvent| hovered.set(false));
    let caret = feedback(center())
        .w(px(16.))
        .h(px(16.))
        .flex_shrink_0()
        .rounded(px(theme::RADIUS))
        .bg(move || rgb(tone(if hovered.get() { theme::HOVER } else { PAPER })))
        .child(dynamic(move || {
            icon(
                glyph!("chevron-down"),
                10.,
                if hovered.get() { INK } else { MUTED },
            )
            .rotate(deg(if open() { 180. } else { 0. }))
        }));
    (header, caret)
}

pub(crate) fn trailing_fold(open: bool) -> (View, View) {
    inspector_fold_parts(move || open)
}

pub(crate) fn inspector_fold(
    name: &'static str,
    open: impl Fn() -> bool + 'static,
    title: Text,
) -> View {
    let (header, caret) = inspector_fold_parts(open);
    header
        .child(title.number_of_lines(1).flex_1())
        .child(caret.test_id(&format!("fold-{name}")))
}

pub(crate) fn inspector_heading(name: &'static str, open: Signal<bool>) -> View {
    inspector_fold(name, move || open.get(), bold(name)).on_press(move || open.update(|v| *v = !*v))
}

pub(crate) fn list_more(
    expanded: bool,
    remaining: Option<usize>,
    click: impl Fn() + 'static,
) -> View {
    let mut item = button()
        .flex_row()
        .h(px(theme::CONTROL))
        .gap(px(6.))
        .px(px(6.))
        .on_press(click)
        .child(
            icon(glyph!("chevron-down"), 14., MUTED).rotate(deg(if expanded { 180. } else { 0. })),
        )
        .child(
            label(if expanded { "Show less" } else { "Show more" }).text_color(rgb(tone(MUTED))),
        );
    if let Some(n) = remaining.filter(|_| !expanded) {
        item = item.child(
            text(n.to_string())
                .text_size(px(11.))
                .text_color(rgb(tone(MUTED))),
        );
    }
    item.child(spacer())
}

pub(crate) fn spacer() -> View {
    view().flex_1()
}
fn label_style(value: Text) -> Text {
    value
        .font_family("Inter")
        .text_size(px(11.))
        .text_color(rgb(tone(INK)))
}
pub(crate) fn label(s: &'static str) -> Text {
    label_style(text(tr(s)))
}
pub(crate) fn heading_text(value: Text) -> Text {
    label_style(value).font_weight(FontWeight::MEDIUM)
}
pub(crate) fn bold(s: &'static str) -> Text {
    heading_text(text(tr(s)))
}
pub(crate) fn divider() -> View {
    view().h(px(1.)).bg(rgb(tone(LINE))).flex_shrink_0()
}
/// Shared two-way switch for the inspector scope and property display.
pub(crate) fn inspector_switch(
    value: Signal<bool>,
    choices: [(&'static str, &'static str); 2],
    prefix: &'static str,
    stretch: bool,
) -> View {
    row()
        .rounded(px(6.))
        .bg(rgb(tone(GRAY)))
        .p(px(2.))
        .children(
            choices
                .into_iter()
                .enumerate()
                .map(move |(i, (title, hint))| {
                    let selected = i == 1;
                    center()
                        .test_id(&format!("{prefix}{title}"))
                        .tooltip(tip(hint))
                        .when(stretch, |b| b.flex_1())
                        .h(px(22.))
                        .rounded(px(4.))
                        .on_press(move || value.set(selected))
                        .child(dynamic(move || {
                            let on = value.get() == selected;
                            center()
                                .h(px(22.))
                                .px(px(7.))
                                .when(stretch, |b| b.w_full())
                                .rounded(px(4.))
                                .when(on, |v| v.bg(rgb(tone(PAPER))).shadow_xs())
                                .child(
                                    label(title).number_of_lines(1).text_color(rgb(tone(if on {
                                        INK
                                    } else {
                                        MUTED
                                    }))),
                                )
                        }))
                }),
        )
}
pub(crate) fn outline() -> View {
    row()
        .border_1()
        .border_color(rgb(tone(LINE)))
        .rounded(px(5.))
}
// Only paint changes animate. Dimensions, pointer targets and canvas feedback stay immediate.
pub(crate) fn feedback(v: View) -> View {
    v.transition().duration(90_f32).ease_out()
}
pub(crate) fn button() -> View {
    feedback(center())
        .rounded(px(6.))
        .hover(|s| s.bg(rgb(tone(theme::HOVER))))
        .active(|s| s.bg(rgb(tone(theme::FIELD_HOVER))))
}
// Filled actions keep white text and icons throughout pointer interaction.
pub(crate) fn primary_surface(v: View) -> View {
    feedback(v)
        .bg(rgb(theme::PRIMARY))
        .hover(|s| s.bg(rgb(theme::PRIMARY_HOVER)))
        .active(|s| s.bg(rgb(theme::PRIMARY_PRESSED)))
}
pub(crate) fn primary_button() -> View {
    primary_surface(center().rounded(px(6.)))
}
pub(crate) fn down() -> Svg {
    icon(glyph!("chevron-down"), 10., INK)
}

/// Desktop controls share the native hover delay and pointer dismissal.
pub(crate) fn tip(name: &'static str) -> View {
    view()
        .items_center()
        .child(
            view()
                .bg(rgb(MENU_BG))
                .rounded(px(5.))
                .px(px(8.))
                .py(px(6.))
                .shadow_xs()
                .child(label(name).text_color(rgb(PAPER))),
        )
        .child(
            svg(ImageSrc::svg_markup(glyph!("tooltip-tail")))
                .w(px(12.))
                .h(px(6.)),
        )
}

pub(crate) fn segmented() -> View {
    row()
        .h(px(theme::CONTROL + 2.))
        .p(px(2.))
        .gap(px(2.))
        .rounded(px(6.))
        .bg(rgb(tone(GRAY)))
}
pub(crate) fn segment(active: impl Fn() -> bool + Copy + 'static) -> View {
    feedback(row())
        .h(px(theme::CONTROL - 2.))
        .flex_1()
        .justify_center()
        .rounded(px(4.))
        .bg(move || rgb(tone(if active() { PAPER } else { GRAY })))
        .hover(|v| v.bg(rgb(tone(theme::FIELD_HOVER))))
        .active(|v| v.bg(rgb(tone(theme::HOVER))))
}

pub(crate) fn inspector_choices<const N: usize>(
    value: Signal<usize>,
    names: [&'static str; N],
    prefix: &'static str,
) -> View {
    row()
        .rounded(px(6.))
        .bg(rgb(tone(GRAY)))
        .p(px(2.))
        .children(names.into_iter().enumerate().map(move |(n, title)| {
            button()
                .flex_1()
                .h(px(22.))
                .rounded(px(4.))
                .test_id(&format!("{prefix}{title}"))
                .tooltip(tip(title))
                .bg(move || rgb(tone(if value.get() == n { PAPER } else { GRAY })))
                .on_press(move || value.set(n))
                .child(
                    label(title)
                        .number_of_lines(1)
                        .text_color(move || rgb(tone(if value.get() == n { INK } else { MUTED }))),
                )
        }))
}

pub(crate) fn check_color(rank: u8) -> u32 {
    match rank {
        1 => 0xd92d20,
        2 => 0xe08a13,
        _ => 0x2684ff,
    }
}

pub(crate) fn result_pager(page: Signal<usize>, pages: usize) -> View {
    if pages <= 1 {
        return view();
    }
    let current = move || page.get().min(pages - 1);
    let arrow = move |previous: bool| {
        button()
            .w(px(24.))
            .h(px(24.))
            .rounded(px(5.))
            .hover(|s| s.bg(rgb(tone(GRAY))))
            .tooltip(tip(if previous {
                "Previous result"
            } else {
                "Next result"
            }))
            .on_press(move || page.set((current() + if previous { pages - 1 } else { 1 }) % pages))
            .child(
                icon(glyph!("chevron-right"), 14., INK).rotate(deg(if previous {
                    180.
                } else {
                    0.
                })),
            )
    };
    row()
        .gap(px(4.))
        .child(arrow(true))
        .child(
            text(move || format!("{} / {pages}", current() + 1))
                .text_size(px(11.))
                .text_color(rgb(tone(MUTED))),
        )
        .child(arrow(false))
}

#[cfg(test)]
mod inspector_icons {
    use resvg::{tiny_skia, usvg};

    #[test]
    fn bundled_icons_parse_and_draw() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("icons");
        for entry in std::fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.extension().is_none_or(|ext| ext != "svg") {
                continue;
            }
            let markup = std::fs::read_to_string(&path)
                .unwrap()
                .replace("currentColor", "#202020");
            let tree = usvg::Tree::from_str(&markup, &Default::default())
                .unwrap_or_else(|err| panic!("{}: {err}", path.display()));
            let mut image = tiny_skia::Pixmap::new(64, 64).unwrap();
            let scale = tiny_skia::Transform::from_scale(
                64. / tree.size().width(),
                64. / tree.size().height(),
            );
            resvg::render(&tree, scale, &mut image.as_mut());
            assert!(
                image.pixels().iter().any(|p| p.alpha() > 0),
                "empty icon: {}",
                path.display()
            );
        }
    }
    fn raster(markup: &str, scale: u32) -> tiny_skia::Pixmap {
        let tree = usvg::Tree::from_str(
            &markup.replace("currentColor", "#202020"),
            &Default::default(),
        )
        .unwrap();
        let side = tree.size().width() as u32 * scale;
        let mut pixels = tiny_skia::Pixmap::new(side, side).unwrap();
        resvg::render(
            &tree,
            tiny_skia::Transform::from_scale(scale as f32, scale as f32),
            &mut pixels.as_mut(),
        );
        pixels
    }

    #[test]
    fn keyframe_and_style_rings_stay_hollow() {
        for scale in [1, 2] {
            let key = raster(glyph!("keyframe"), scale);
            let center = 8 * scale;
            assert_eq!(key.pixel(center, center).unwrap().alpha(), 0);
            let span = (0..key.width())
                .filter(|&x| key.pixel(x, center).unwrap().alpha() > 50)
                .collect::<Vec<_>>();
            assert!(span[0] >= 3 * scale && span[0] <= 4 * scale);
            assert_eq!(span[0] + span.last().unwrap(), key.width() - 1);
            let styles = raster(glyph!("paint-styles"), scale);
            for a in [4, 11] {
                for b in [4, 11] {
                    assert_eq!(styles.pixel(a * scale, b * scale).unwrap().alpha(), 0);
                    assert!(styles.pixel((a - 2) * scale, b * scale).unwrap().alpha() > 100);
                }
            }
        }
    }

    #[test]
    fn weight_has_one_rule_and_two_open_bars() {
        for scale in [1, 2] {
            let image = raster(glyph!("weight"), scale);
            for y in 0..image.height() {
                let ink = image.pixel(7 * scale, y).unwrap().alpha() > 128;
                assert_eq!(ink, matches!(y / scale, 1 | 4 | 6 | 9 | 12));
            }
        }
    }
}
