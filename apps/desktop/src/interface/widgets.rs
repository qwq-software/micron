use crate::*;

pub(crate) const PURPLE: u32 = 0x8638e5;
pub(crate) const INK: u32 = 0x202020;
pub(crate) const MUTED: u32 = 0x696969;
pub(crate) const LINE: u32 = 0xe6e6e6;
pub(crate) const PAPER: u32 = 0xffffff;
pub(crate) const GRAY: u32 = 0xf5f5f5;
pub(crate) const BLUE: u32 = 0x0d99ff;
pub(crate) const SELECT: u32 = 0xe5f4ff;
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
pub(crate) fn spacer() -> View {
    view().flex_1()
}
pub(crate) fn label(s: &'static str) -> Text {
    text(tr(s))
        .font_family("Inter")
        .text_size(px(11.))
        .text_color(rgb(tone(INK)))
}
pub(crate) fn bold(s: &'static str) -> Text {
    label(s).font_weight(FontWeight::MEDIUM)
}
pub(crate) fn divider() -> View {
    view().h(px(1.)).bg(rgb(tone(LINE))).flex_shrink_0()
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
        .rounded(px(5.))
        .hover(|s| s.bg(rgb(tone(0xeeeeee))))
        .active(|s| s.opacity(0.65))
}
// Filled actions keep white text and icons throughout pointer interaction.
pub(crate) fn primary_surface(v: View) -> View {
    feedback(v)
        .bg(rgb(BLUE))
        .hover(|s| s.bg(rgb(0x0085e5)))
        .active(|s| s.bg(rgb(0x0075cc)))
}
pub(crate) fn primary_button() -> View {
    primary_surface(center().rounded(px(5.)))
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
