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

impl Names {
    pub fn collect<'a>(names: impl Iterator<Item = &'a str>) -> Self {
        let mut result = Self::default();
        for name in names {
            let (base, n) = split(name);
            if n > 0 {
                let max = result.0.entry(base.to_owned()).or_default();
                *max = (*max).max(n);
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
