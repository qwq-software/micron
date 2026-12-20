//! Theme colors and contrast checks for the editor chrome.
use crate::*;

// Filled actions always carry white text. Keep them independent of selection blue.
pub const PRIMARY: u32 = 0x0670d8;
pub const PRIMARY_HOVER: u32 = 0x075fb8;
pub const PRIMARY_PRESSED: u32 = 0x084f98;
pub const HOVER: u32 = 0xeef0f3;
pub const FIELD: u32 = 0xf2f3f5;
pub const FIELD_HOVER: u32 = 0xe8ebef;
pub const FOCUS: u32 = PRIMARY;
pub const DISABLED: f32 = 0.4;
pub const CONTROL: f32 = 24.;
pub const SECTION: f32 = 40.;
pub const RADIUS: f32 = 5.;
pub const GAP: f32 = 8.;
pub fn focus() -> u32 {
    if is_dark() { dark_color(BLUE) } else { FOCUS }
}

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
        GRAY | FIELD => 0x343437,
        FIELD_HOVER => 0x44444a,
        HOVER => 0x3b3b3f,
        SELECT => 0x173f59,
        0xeeeeee => 0x3b3b3f,
        0xf2f9ff => 0x193647,
        _ => value,
    }
}
#[test]
fn dark_panel_text_and_menu_shortcuts_remain_legible() {
    for (fg, bg) in [
        (dark_color(INK), dark_color(PAPER)),
        (PAPER, MUTED),
        (GRAY, MUTED),
        (dark_color(MUTED), dark_color(GRAY)),
        (dark_color(PURPLE), dark_color(PAPER)),
        (dark_color(PURPLE), dark_color(SELECT)),
        (dark_color(0x007aff), dark_color(0xf2f9ff)),
        (PAPER, MENU_BG),
        (PAPER, PRIMARY),
        (PAPER, PRIMARY_HOVER),
        (PAPER, PRIMARY_PRESSED),
        (MUTED, FIELD_HOVER),
        (dark_color(MUTED), dark_color(FIELD_HOVER)),
        (dark_color(INK), dark_color(HOVER)),
        (0xbbbbbb, MENU_ACTIVE),
    ] {
        let ratio = micron_document::checks::contrast_ratio(fg, bg);
        assert!(ratio >= 4.5, "{fg:06x} over {bg:06x}: {ratio}");
    }
}
