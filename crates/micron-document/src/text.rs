//! Shared Unicode boundaries, run editing and measurement. The caller
//! supplies native font metrics so this module has no window dependency.
use crate::document::{Layer, Run, TextMetric};
use unicode_segmentation::UnicodeSegmentation;

impl Layer {
    pub fn text_measurer(&self, measure: impl Fn(&str, &str) -> f32) -> impl Fn(&str) -> i32 {
        let advance = self.text_advance(measure);
        move |s| advance(s).ceil() as i32
    }

    pub fn text_advance(&self, measure: impl Fn(&str, &str) -> f32) -> impl Fn(&str) -> f32 {
        let spacing = self.text_px(TextMetric::Tracking);
        let font = format!(
            "{} {}px {}",
            self.weight(),
            self.font_px(),
            self.font_name()
        );
        // Wrapping probes many overlapping prefixes. Resolve overlapping styles
        // once and keep UTF-8 byte boundaries for binary searches in this pass.
        let spans: Vec<_> = if self.style.runs.is_empty() {
            vec![]
        } else {
            let mut end = 0;
            segments(self, &self.content)
                .into_iter()
                .map(|(part, run)| {
                    end += part.len();
                    (
                        end,
                        run.map(|r| format!("{} {}px {}", r.weight, self.font_px(), r.font_name())),
                    )
                })
                .collect()
        };
        // Only memoize slices of this immutable layer. Identical text at
        // different offsets can have different style runs.
        let widths = std::cell::RefCell::new(std::collections::HashMap::new());
        move |s: &str| {
            let offset = (s.as_ptr() as usize).wrapping_sub(self.content.as_ptr() as usize);
            let local = offset.saturating_add(s.len()) <= self.content.len();
            let key = (offset, s.len());
            if local && let Some(&width) = widths.borrow().get(&key) {
                return width;
            }
            let tracking = if spacing == 0. {
                0.
            } else {
                s.graphemes(true).count().saturating_sub(1) as f32 * spacing
            };
            let width = if spans.is_empty() || !local {
                measure(&font, s)
            } else {
                let mut start = 0;
                let mut width = 0.;
                for (end, style) in &spans[spans.partition_point(|(end, _)| *end <= offset)..] {
                    let stop = (*end - offset).min(s.len());
                    width += measure(style.as_ref().unwrap_or(&font), &s[start..stop]);
                    if stop == s.len() {
                        break;
                    }
                    start = stop;
                }
                width
            };
            let width = (width + tracking).max(1.);
            if local && widths.borrow().len() < 512 {
                widths.borrow_mut().insert(key, width);
            }
            width
        }
    }
}
// Prefer Unicode line breaks. An overlong token may break only between
// grapheme clusters, keeping combining marks and emoji sequences together.
pub fn wrap(s: &str, width: i32, limit: usize, measure: impl Fn(&str) -> i32) -> Vec<&str> {
    wrap_indented(s, width, 0, limit, measure)
}
pub fn wrap_indented(
    s: &str,
    width: i32,
    indent: i32,
    limit: usize,
    measure: impl Fn(&str) -> i32,
) -> Vec<&str> {
    let first = width.saturating_sub(indent).max(1);
    if limit == 0 {
        return vec![];
    }
    let probe_full = limit == usize::MAX || s.len() <= 256;
    if s.is_empty() || (probe_full && measure(s) <= first) {
        return vec![s];
    }
    // Grow boundaries with the visible lines. A two-line preview should not
    // measure or allocate every grapheme of a pasted paragraph.
    let mut breaks = unicode_linebreak::linebreaks(s).map(|(i, _)| i).peekable();
    let mut boundaries = s
        .grapheme_indices(true)
        .skip(1)
        .map(|(i, _)| i)
        .chain(std::iter::once(s.len()));
    let mut ends = vec![0];
    let mut rows = Vec::new();
    let mut start = 0;
    while ends[start] < s.len() && rows.len() < limit {
        let width = if start == 0 { first } else { width };
        let fits = |ends: &[usize], n: usize| measure(s[ends[start]..ends[n]].trim_end()) <= width;
        let mut low = start + 1;
        let mut high = start + 2;
        loop {
            if ends.len() <= high {
                ends.extend(boundaries.by_ref().take(high + 1 - ends.len()));
            }
            high = high.min(ends.len() - 1);
            if high == low || !fits(&ends, high) {
                break;
            }
            low = high;
            if ends[high] == s.len() {
                break;
            }
            high = start + 2 * (high - start);
        }
        while low + 1 < high {
            let mid = (low + high) / 2;
            if fits(&ends, mid) {
                low = mid;
            } else {
                high = mid;
            }
        }
        if !probe_full && start == 0 && ends[low] == s.len() && measure(s) <= width {
            return vec![s];
        }
        let mut preferred = None;
        while let Some(at) = breaks.next_if(|&at| at <= ends[low]) {
            if at > ends[start] {
                preferred = Some(at);
            }
        }
        if let Some(at) = preferred
            && let Ok(n) = ends.binary_search(&at)
        {
            low = n;
        }
        // During emergency grapheme breaks keep a closing CJK mark with
        // the preceding cluster and an opening mark with the next one.
        if preferred.is_none() && ends[low] < s.len() {
            while low > start + 1
                && (s[ends[low]..].starts_with([
                    '，', '。', '、', '；', '：', '！', '？', '）', '】', '》', '」', '』', '”',
                    '’',
                ]) || s[..ends[low]].ends_with(['（', '【', '《', '「', '『', '“', '‘']))
            {
                low -= 1;
            }
        }
        rows.push(s[ends[start]..ends[low]].trim_end());
        start = low;
    }
    rows
}

pub fn segments<'a>(l: &'a Layer, line: &'a str) -> Vec<(&'a str, Option<&'a Run>)> {
    if l.style.runs.is_empty() {
        return vec![(line, None)];
    }
    let offset = (line.as_ptr() as usize).wrapping_sub(l.content.as_ptr() as usize);
    if offset > l.content.len() {
        return vec![(line, None)];
    }
    let end = offset + line.len();
    let mut cuts = Vec::new();
    let mut covering = None;
    for r in &l.style.runs {
        if r.end <= offset || r.start >= end {
            continue;
        }
        if r.start <= offset && r.end >= end {
            covering = Some(r);
            continue;
        }
        for n in [r.start, r.end] {
            if n > offset && n < end && line.is_char_boundary(n - offset) {
                cuts.push(n - offset)
            }
        }
    }
    if cuts.is_empty() && !line.is_empty() {
        return vec![(line, covering)];
    }
    cuts.extend([0, line.len()]);
    cuts.sort_unstable();
    cuts.dedup();
    cuts.windows(2)
        .map(|pair| {
            let at = offset + pair[0];
            (
                &line[pair[0]..pair[1]],
                l.style
                    .runs
                    .iter()
                    .rev()
                    .find(|r| r.start <= at && at < r.end),
            )
        })
        .collect()
}
// Map the single contiguous edit made by the native input to UTF-8 spans.
pub fn adjust_runs(runs: &mut Vec<Run>, old: &str, new: &str) {
    if old == new {
        return;
    }
    let prefix = old
        .chars()
        .zip(new.chars())
        .take_while(|(a, b)| a == b)
        .map(|(a, _)| a.len_utf8())
        .sum::<usize>();
    let suffix = old[prefix..]
        .chars()
        .rev()
        .zip(new[prefix..].chars().rev())
        .take_while(|(a, b)| a == b)
        .map(|(a, _)| a.len_utf8())
        .sum::<usize>();
    let old_end = old.len() - suffix;
    let new_end = new.len() - suffix;
    runs.retain_mut(|r| {
        if r.start >= old_end {
            r.start = r.start - old_end + new_end
        } else if r.start > prefix {
            r.start = prefix
        }
        if r.end > old_end {
            r.end = r.end - old_end + new_end
        } else if r.end > prefix {
            r.end = new_end
        }
        r.start < r.end && new.is_char_boundary(r.start) && new.is_char_boundary(r.end)
    })
}
#[test]
fn run_offsets_follow_insert_and_delete() {
    let mut runs = vec![Run {
        custom_family: None,
        start: 1,
        end: 7,
        color: 0,
        family: 0,
        weight: 600,
    }];
    adjust_runs(&mut runs, "a设计b", "⭐a设计b");
    assert_eq!((runs[0].start, runs[0].end), (4, 10));
    adjust_runs(&mut runs, "⭐a设计b", "⭐ab");
    assert!(runs.is_empty())
}

#[test]
#[ignore = "manual rich text timing"]
fn rich_text_timing() {
    let mut l = Layer::new("Text", 0);
    for n in 0..256 {
        let start = l.content.len();
        l.content.push_str("设计👩‍💻 Cafe\u{301} 2026 ");
        let end = l.content.len();
        l.style.runs.push(Run {
            custom_family: None,
            end,
            start,
            color: n,
            family: 0,
            weight: 500,
        });
    }
    let t = std::time::Instant::now();
    for _ in 0..20 {
        for run in &l.style.runs {
            let parts = segments(&l, &l.content[run.start..run.end]);
            assert_eq!(parts.len(), 1);
            assert_eq!(parts[0].1.unwrap().color, run.color);
        }
    }
    eprintln!("rich segments {:?}", t.elapsed());
}

#[test]
fn overlapping_runs_keep_last_style_at_utf8_boundaries() {
    let mut l = Layer::new("Text", 0);
    l.content = "A设计B".into();
    let base = Run {
        custom_family: None,
        start: 0,
        end: 8,
        color: 1,
        family: 0,
        weight: 400,
    };
    l.style.runs = vec![
        base.clone(),
        Run {
            start: 1,
            end: 7,
            color: 2,
            ..base
        },
    ];
    let parts = segments(&l, &l.content);
    assert_eq!(
        parts
            .iter()
            .map(|(s, r)| (*s, r.unwrap().color))
            .collect::<Vec<_>>(),
        [("A", 1), ("设计", 2), ("B", 1)]
    );
    assert_eq!(segments(&l, &l.content[1..4])[0].1.unwrap().color, 2);
    l.style.runs.reverse();
    assert_eq!(segments(&l, &l.content[1..4])[0].1.unwrap().color, 1);
}
#[test]
fn wrap_words_cjk_and_graphemes() {
    let count = |s: &str| s.graphemes(true).count() as i32;
    assert_eq!(
        wrap("one two three", 6, usize::MAX, count),
        ["one", "two", "three"]
    );
    assert_eq!(wrap("设计UI", 2, usize::MAX, count), ["设计", "UI"]);
    assert_eq!(wrap("a👩‍💻bc", 2, usize::MAX, count), ["a👩‍💻", "bc"]);
    assert_eq!(wrap("", 2, usize::MAX, count), [""]);
    let calls = std::cell::Cell::new(0);
    let text = "设计👩‍💻 ".repeat(200);
    let limited = wrap(&text, 3, 2, |s| {
        calls.set(calls.get() + 1);
        count(s)
    });
    assert_eq!(limited, ["设计👩‍💻", "设计👩‍💻"]);
    assert!(calls.get() < 20);
}

#[test]
fn capped_wrap_does_not_measure_the_hidden_tail() {
    let content = "abc ".repeat(10000);
    assert_eq!(
        wrap(&content, 3, 2, |s| {
            assert!(s.len() < 64);
            s.len() as i32
        }),
        ["abc", "abc"]
    );
    assert!(wrap(&content, 3, 0, |_| panic!()).is_empty());
    let full = "abc ".repeat(70);
    assert_eq!(wrap(&full, 300, 1, |s| s.len() as i32), [full.as_str()]);
}

#[test]
fn width_cache_keys_include_style_offsets() {
    let mut l = Layer::new("Text", 0);
    l.content = "aa".into();
    l.style.runs.push(Run {
        custom_family: None,
        start: 1,
        end: 2,
        color: 0,
        family: 0,
        weight: 700,
    });
    l.style.font_weight = 400;
    let calls = std::cell::Cell::new(0);
    let measure = l.text_measurer(|font, _| {
        calls.set(calls.get() + 1);
        if font.starts_with("700 ") { 10. } else { 5. }
    });
    assert_eq!(measure(&l.content[..1]), 5);
    assert_eq!(measure(&l.content[1..]), 10);
    assert_eq!(measure(&l.content[1..]), 10);
    assert_eq!(calls.get(), 2);
}

fn list_marker(line: &str) -> (usize, bool) {
    if line.starts_with("• ") {
        return ("• ".len(), false);
    }
    let n = line.bytes().take_while(u8::is_ascii_digit).count();
    if n > 0 && line[n..].starts_with(". ") {
        return (n + 2, true);
    }
    (0, false)
}

impl Layer {
    /// Empty layers and blank lines do not decide a multi-selection's list mode.
    pub fn list_state(&self, numbered: bool) -> Option<bool> {
        if self.kind != 4 {
            return None;
        }
        let mut lines = self
            .content
            .split('\n')
            .filter(|line| !line.is_empty())
            .peekable();
        lines.peek()?;
        Some(lines.all(|line| {
            let (n, num) = list_marker(line);
            n > 0 && num == numbered
        }))
    }

    /// Use portable plain-text markers. Map byte ranges once after all edits,
    /// keeping the original rich text attached to the same graphemes.
    pub fn toggle_list(&mut self, numbered: bool) {
        let Some(remove) = self.list_state(numbered) else {
            return;
        };
        let mut text = String::new();
        let mut starts = vec![];
        let mut count = 0;
        let mut offset = 0;
        for line in self.content.split('\n') {
            if offset > 0 {
                text.push('\n')
            }
            let (skip, _) = list_marker(line);
            if !remove && !line.is_empty() {
                count += 1;
                if numbered {
                    text.push_str(&format!("{count}. "))
                } else {
                    text.push_str("• ")
                }
            }
            starts.push((
                offset,
                offset + skip,
                text.len(),
                text.len() + line.len() - skip,
            ));
            text.push_str(&line[skip..]);
            offset += line.len() + 1;
        }
        if text.len() > 1_000_000 {
            return;
        }
        let map = |pos: usize| {
            let (_, old, new, end) = starts[starts.partition_point(|r| r.0 <= pos) - 1];
            (new + pos.saturating_sub(old)).min(end)
        };
        self.style.runs.retain_mut(|r| {
            r.start = map(r.start);
            r.end = map(r.end);
            r.end > r.start
        });
        self.content = text;
    }
}
#[test]
fn lists_and_indent_preserve_unicode() {
    let mut l = Layer::new("Text", 0);
    l.kind = 4;
    l.content = "A\n设计".into();
    l.style.runs.push(Run {
        start: 2,
        end: 8,
        color: 0,
        weight: 400,
        family: 0,
        custom_family: None,
    });
    for numbered in [true, false, false] {
        l.toggle_list(numbered);
        let run = &l.style.runs[0];
        assert_eq!(&l.content[run.start..run.end], "设计");
    }
    assert_eq!(l.content, "A\n设计");
    assert_eq!(
        wrap_indented("文字混排测试", 4, 2, 8, |s| s.chars().count() as i32),
        ["文字", "混排测试"]
    );
}

#[test]
fn list_state_ignores_empty_lines_and_detects_mixed_markers() {
    let mut l = Layer::new("Text", 0);
    l.kind = 4;
    l.content = "\n\n".into();
    assert_eq!(l.list_state(true), None);
    l.content = "\n1. 字体\n\n• Type\n".into();
    assert_eq!(l.list_state(true), Some(false));
    assert_eq!(l.list_state(false), Some(false));
    l.toggle_list(true);
    assert_eq!(l.content, "\n1. 字体\n\n2. Type\n");
    assert_eq!(l.list_state(true), Some(true));
    l.toggle_list(true);
    assert_eq!(l.content, "\n字体\n\nType\n");
}
