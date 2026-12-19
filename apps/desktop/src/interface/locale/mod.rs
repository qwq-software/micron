//! Editor translations. User document content bypasses this catalog.
use crate::*;
use serde::{Deserialize, Serialize};
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Deserialize, Serialize)]
pub enum Language {
    #[default]
    English,
    Chinese,
    TraditionalChinese,
    Japanese,
    German,
    Russian,
    French,
}
impl Language {
    pub const OPTIONS: [(Self, &'static str, &'static str); 7] = [
        (Self::English, "English", "English"),
        (Self::Chinese, "Chinese", "简体中文"),
        (Self::TraditionalChinese, "TraditionalChinese", "繁體中文"),
        (Self::Japanese, "Japanese", "日本語"),
        (Self::German, "German", "Deutsch"),
        (Self::Russian, "Russian", "Русский"),
        (Self::French, "French", "Français"),
    ];
}

// English is the stable UI key. Keep the catalog local and immutable so labels,
// tooltips and menus share one lookup without translating document contents.
type Row = [&'static str; Language::OPTIONS.len()];
static CATALOG: std::sync::LazyLock<std::collections::HashMap<&'static str, Row>> =
    std::sync::LazyLock::new(|| {
        include_str!("messages.tsv")
            .lines()
            .map(|line| {
                let mut fields = line.split('\t');
                let row: Row = std::array::from_fn(|_| fields.next().expect("missing translation"));
                (row[0], row)
            })
            .collect()
    });

/// Insert a value after translation so language-specific word order is preserved.
pub fn with_value(key: &'static str, value: impl std::fmt::Display) -> String {
    translate(key).replacen("{}", &value.to_string(), 1)
}

pub fn components(count: usize) -> String {
    if count == 1 {
        translate("1 component").into()
    } else {
        with_value("{} components", count)
    }
}
pub fn translate(s: &str) -> &str {
    let language = use_context::<settings::Appearance>()
        .map(|a| a.language)
        .unwrap_or_default();
    language.translate(s)
}

impl Language {
    // The declaration order is the column order in messages.tsv, including English.
    fn translate(self, key: &str) -> &str {
        match (self, key) {
            (Self::English, "Line weight") => "Weight",
            (Self::English, "Light weight") => "Light",
            (Self::English, _) => key,
            _ => CATALOG.get(key).map_or(key, |row| row[self as usize]),
        }
    }
}

#[test]
fn translations_have_all_columns_and_preserve_placeholders() {
    let lines = include_str!("messages.tsv").lines();
    assert_eq!(lines.clone().count(), CATALOG.len(), "duplicate key");
    for line in lines {
        let fields: Vec<_> = line.split('\t').collect();
        assert_eq!(fields.len(), Language::OPTIONS.len(), "{line}");
        for field in &fields {
            assert!(!field.trim().is_empty() && !field.contains('▁'), "{line}");
            assert_eq!(
                field.matches("{}").count(),
                fields[0].matches("{}").count(),
                "{line}"
            );
        }
    }
}

#[test]
fn toolbar_strings_are_available_in_every_language() {
    for (key, expected) in [
        ("Rectangle", "矩形"),
        ("Line", "直线"),
        ("Arrow", "箭头"),
        ("Ellipse", "椭圆"),
        ("Polygon", "多边形"),
        ("Star", "星形"),
        ("Image/video…", "图片/视频…"),
    ] {
        assert_eq!(Language::Chinese.translate(key), expected);
        assert_eq!(Language::English.translate(key), key);
    }
    for menu in [
        "Shape tools",
        "Region tools",
        "Creation tools",
        "Type tools",
        "Code tools",
        "Comment tools",
        "Move tools",
    ] {
        for motion in [false, true] {
            for &(_, key, _) in super::toolbar::picker_items(menu, motion) {
                assert!(CATALOG.contains_key(key), "missing tool {key}");
            }
        }
    }
}
#[test]
fn language_ids_and_native_labels_are_stable() {
    for (column, (language, id, _)) in Language::OPTIONS.into_iter().enumerate() {
        assert_eq!(language as usize, column);
        assert_eq!(
            serde_json::from_value::<Language>(id.into()).unwrap(),
            language
        );
        assert_eq!(serde_json::to_value(language).unwrap(), id);
        assert_eq!(language.translate("My custom label"), "My custom label");
    }
    assert_eq!(Language::TraditionalChinese.translate("Settings"), "設定");
    assert_eq!(Language::TraditionalChinese.translate("Layers"), "圖層");
    assert_eq!(
        Language::TraditionalChinese.translate("Save settings"),
        "儲存設定"
    );
    assert_eq!(Language::Japanese.translate("Settings"), "設定");
    assert_eq!(Language::German.translate("Language"), "Sprache");
    assert_eq!(Language::Russian.translate("Layers"), "Слои");
}
