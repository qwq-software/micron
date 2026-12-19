//! Theme colors and contrast checks for the editor chrome.
use crate::*;
pub fn is_dark() -> bool {
    use_context::<settings::Appearance>().is_some_and(|a| a.dark)
}
pub fn tone(value: u32) -> u32 {
    if !is_dark() {
        return value;
    }
    dark_color(value)
}
fn dark_color(value: u32) -> u32 {
    match value {
        INK => 0xf0f0f0,
        MUTED => 0xb5b5be,
        PURPLE => 0xcbb0ff,
        0x007aff | BLUE => 0x80cbff,
        0xb5deff => 0x244b63,
        LINE => 0x404045,
        PAPER => 0x242426,
        GRAY => 0x343437,
        SELECT => 0x173f59,
        0xeeeeee => 0x3b3b3f,
        0xf2f9ff => 0x193647,
        _ => value,
    }
}
#[test]
fn dark_panel_text_and_menu_shortcuts_remain_legible() {
    fn luminance(color: u32) -> f64 {
        let channel = |shift: u32| {
            let value = ((color >> shift) & 255) as f64 / 255.;
            if value <= 0.04045 {
                value / 12.92
            } else {
                ((value + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * channel(16) + 0.7152 * channel(8) + 0.0722 * channel(0)
    }
    for (fg, bg) in [
        (dark_color(INK), dark_color(PAPER)),
        (PAPER, MUTED),
        (GRAY, MUTED),
        (dark_color(MUTED), dark_color(GRAY)),
        (dark_color(PURPLE), dark_color(PAPER)),
        (dark_color(PURPLE), dark_color(SELECT)),
        (dark_color(0x007aff), dark_color(0xf2f9ff)),
        (PAPER, MENU_BG),
        (0xbbbbbb, MENU_ACTIVE),
    ] {
        let ratio = (luminance(fg) + 0.05) / (luminance(bg) + 0.05);
        assert!(ratio >= 4.5, "{fg:06x} over {bg:06x}: {ratio}");
    }
}
