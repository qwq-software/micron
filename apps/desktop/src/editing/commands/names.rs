use std::collections::HashMap;

/// Reserve numbers as we go so a multi-root paste needs only one page scan.
#[derive(Default)]
pub(crate) struct Names(HashMap<String, u128>);

fn split(name: &str) -> (&str, u128) {
    let name = name.trim_end().trim_end_matches(" copy");
    if let Some((base, tail)) = name.rsplit_once(' ')
        && !base.is_empty()
        && !base.ends_with('/')
        && tail.bytes().all(|b| b.is_ascii_digit())
        && let Ok(n) = tail.parse::<u64>()
    {
        (base.trim_end_matches(" copy"), n.into())
    } else {
        (name, 0)
    }
}

/// A single insertion needs one maximum, not a map of every prefix on the page.
pub(crate) fn next_for<'a>(source: &str, names: impl Iterator<Item = &'a str>) -> String {
    let (base, initial) = split(source);
    let highest = names
        .filter(|name| name.starts_with(base))
        .map(split)
        .filter_map(|(candidate, n)| (candidate == base).then_some(n))
        .fold(initial, u128::max);
    format!("{base} {}", highest + 1)
}

impl Names {
    pub fn collect<'a>(names: impl Iterator<Item = &'a str>) -> Self {
        let mut result = Self::default();
        for name in names {
            let (base, n) = split(name);
            if n > 0 {
                if let Some(max) = result.0.get_mut(base) {
                    *max = (*max).max(n);
                } else {
                    result.0.insert(base.to_owned(), n);
                }
            }
        }
        result
    }

    pub fn next(&mut self, source: &str) -> String {
        let (base, n) = split(source);
        let max = self.0.entry(base.to_owned()).or_default();
        *max = (*max).max(n) + 1;
        format!("{base} {max}")
    }
}

#[test]
fn reserves_paste_batch_numbers_and_preserves_component_paths() {
    let mut names = Names::collect(["矩形 9", "矩形 2", "矩形 8 copy", "Logo"].into_iter());
    assert_eq!(names.next("矩形 2"), "矩形 10");
    assert_eq!(names.next("矩形 9 copy copy"), "矩形 11");
    assert_eq!(names.next("矩形 11"), "矩形 12");
    assert_eq!(names.next("Logo"), "Logo 1");
    assert_eq!(
        names.next("Symbol / Compass / 24"),
        "Symbol / Compass / 24 1"
    );
    assert_eq!(names.next("Icon 47"), "Icon 48");
}

#[test]
fn single_insertion_matches_batch_reservations() {
    let names = [
        "Card 04",
        "Card 22 copy",
        "Card title 98",
        "Icon / 24",
        "卡片 1",
        "Icon / 24 3",
        "Card 18446744073709551615",
    ];
    for base in [
        "Card",
        "Card 5 copy",
        "Icon / 24",
        "卡片",
        "Note",
        "Card title 100",
    ] {
        assert_eq!(
            next_for(base, names.into_iter()),
            Names::collect(names.into_iter()).next(base)
        );
    }
}
