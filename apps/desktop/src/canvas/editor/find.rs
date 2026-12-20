//! One query per document. The sidebar walks paint IDs in panel order and
//! visible canvas objects use a compact membership mask, never a regex per object.
use crate::*;
mod occurrences;
use occurrences::{Hit, Results};
fn search_pattern(query: &str, case: bool, whole: bool) -> Option<regex::Regex> {
    if query.is_empty() || query.len() > 1024 {
        return None;
    }
    let mut pattern = regex::escape(query);
    if whole {
        pattern = format!(r"\b{pattern}\b");
    }
    regex::RegexBuilder::new(&pattern)
        .case_insensitive(!case)
        .build()
        .ok()
}
fn category(l: &Layer) -> usize {
    if l.instance {
        4
    } else if l.component {
        3
    } else if l.style.bitmap.is_some() {
        5
    } else if l.kind == 4 {
        1
    } else if l.is_group || matches!(l.kind, 1 | 5) {
        2
    } else if matches!(l.kind, 2 | 3 | 7 | 9..=15) {
        6
    } else {
        7
    }
}
#[test]
fn find_literals_preserve_case_and_words() {
    let re = search_pattern("A.b", false, true).unwrap();
    assert!(re.is_match("a.B!"));
    assert!(!re.is_match("aa.b"));
    assert!(!re.is_match("axb"));
    assert!(
        !search_pattern("Hello", true, false)
            .unwrap()
            .is_match("hello")
    );
}
use std::collections::HashSet;

#[derive(Clone, Copy, PartialEq, Default)]
pub(crate) enum Scope {
    #[default]
    Both,
    Names,
    Text,
}
// Small result lists are cheap to scan. Index larger lists once, independently
// of the canvas membership mask, so cursor movement never rebuilds either.
#[derive(PartialEq)]
pub(crate) struct Positions(std::collections::HashMap<usize, usize>);
impl Positions {
    pub fn new(ids: &[usize]) -> Self {
        Self(if ids.len() > 128 {
            ids.iter().enumerate().map(|(pos, &id)| (id, pos)).collect()
        } else {
            Default::default()
        })
    }
    pub fn position(&self, ids: &[usize], current: Option<usize>) -> Option<usize> {
        let id = current?;
        if self.0.is_empty() {
            ids.iter().position(|&i| i == id)
        } else {
            self.0.get(&id).copied()
        }
    }
    pub fn step(&self, ids: &[usize], current: Option<usize>, forward: bool) -> Option<usize> {
        let n = ids.len();
        if n == 0 {
            return None;
        }
        let i = self.position(ids, current);
        Some(
            ids[match (i, forward) {
                (None, true) => 0,
                (None, false) => n - 1,
                (Some(i), true) => (i + 1) % n,
                (Some(i), false) => (i + n - 1) % n,
            }],
        )
    }
}

struct Change {
    value: String,
    runs: Vec<document::Run>,
}

// Map each original run boundary once. A replacement inherits its first
// character's style, including when the original range crossed style runs.
fn rewrite(
    old: &str,
    runs: &[document::Run],
    re: &regex::Regex,
    value: &str,
    at: Option<Hit>,
    limit: usize,
) -> Result<Option<Change>, &'static str> {
    let mut output = String::new();
    let mut edits = Vec::new();
    let mut cursor = 0;
    let single = if let Some(h) = at {
        if !old.is_char_boundary(h.start) {
            return Err("No results");
        }
        Some(
            re.find_at(old, h.start)
                .filter(|m| m.start() == h.start && m.end() == h.end)
                .ok_or("No results")?,
        )
    } else {
        None
    };
    let batch = at.is_none().then(|| re.find_iter(old));
    for hit in single.into_iter().chain(batch.into_iter().flatten()) {
        output.push_str(&old[cursor..hit.start()]);
        if value.len() > limit.saturating_sub(output.len()) {
            return Err("Replacement exceeds the length limit");
        }
        output.push_str(value);
        if !runs.is_empty() {
            edits.push((hit.start(), hit.end(), output.len()));
        }
        cursor = hit.end();
    }
    if cursor == 0 {
        return Ok(None);
    }
    output.push_str(&old[cursor..]);
    if output.len() > limit {
        return Err("Replacement exceeds the length limit");
    }
    if output == old {
        return Ok(None);
    }
    let boundary = |at: usize| {
        let count = edits.partition_point(|&(start, _, _)| start < at);
        if count == 0 {
            at
        } else {
            let (_, end, new_end) = edits[count - 1];
            new_end + at.saturating_sub(end)
        }
    };
    let mut runs = runs.to_vec();
    runs.retain_mut(|r| {
        r.start = boundary(r.start);
        r.end = boundary(r.end);
        r.start < r.end
    });
    Ok(Some(Change {
        value: output,
        runs,
    }))
}

pub(crate) fn writable(ed: Editor) -> bool {
    ed.motion.mode.get() != 3 && !ed.preview.get() && ed.project_open.get()
}

pub(crate) fn replace(
    ed: Editor,
    ids: &[usize],
    scope: Scope,
    re: &regex::Regex,
    value: &str,
    at: Option<Hit>,
) -> Result<(), &'static str> {
    if !writable(ed) {
        return Err("Read-only preview");
    }
    let all = at.is_none();
    let targets = if let Some(ref h) = at {
        std::slice::from_ref(&h.id)
    } else {
        ids
    };
    if targets.is_empty() {
        return Err("No results");
    }
    let mut skipped = false;
    let mut changes = Vec::new();
    ed.layers.with(|ls| -> Result<(), &'static str> {
        let editable: HashSet<_> = targets
            .iter()
            .copied()
            .filter(|&id| {
                ls.get(id)
                    .is_some_and(|l| l.page == ed.page.get() && !l.locked)
                    && !ed.ancestors_match(id, |_, p| p.locked)
            })
            .collect();
        skipped = editable.len() != targets.len();
        // Bound the whole batch, including expansion of repeated short matches.
        let mut remaining = document::MAX_PROJECT_BYTES;
        for &id in targets {
            if !editable.contains(&id) {
                continue;
            }
            let l = &ls[id];
            let content = scope != Scope::Names && l.kind == 4 && at.is_none_or(|h| h.text);
            // Let unmodified copies follow a master being edited in this batch.
            let follows = all
                && l.master_part.or(l.source).is_some_and(|parent| {
                    editable.contains(&parent)
                        && ls[parent].kind == 4
                        && !l.overrides.contains("content")
                        && ls[parent].content == l.content
                        && ls[parent].style.runs == l.style.runs
                        && !l.overrides.contains("style.runs")
                });
            let text = if content && !follows {
                rewrite(&l.content, &l.style.runs, re, value, at, remaining)?
            } else {
                None
            };
            if let Some(t) = &text {
                remaining -= t.value.len();
            }
            let name = if scope != Scope::Text && at.is_none_or(|h| !h.text) {
                rewrite(&l.name, &[], re, value, at, remaining)?.map(|c| c.value)
            } else {
                None
            };
            if name.as_ref().is_some_and(|n| n.trim().is_empty()) {
                return Err("Layer names cannot be empty");
            }
            if let Some(n) = &name {
                remaining -= n.len();
            }
            if text.is_some() || name.is_some() {
                changes.push((id, name, text));
            }
        }
        Ok(())
    })?;
    if changes.is_empty() {
        return if skipped { Err("Locked layer") } else { Ok(()) };
    }

    let before = ed.snapshot();
    ed.motion.stop();
    ed.layer_transaction(before, || {
        ed.layers.update(|ls| {
            let mut sources = Vec::new();
            for (id, name, text) in changes {
                let l = &mut ls[id];
                if text.is_some() && (l.parent.is_some() || l.component) {
                    sources.push((id, l.clone()));
                }
                let (content, runs) = text.map(|t| (t.value, t.runs)).unzip();
                l.override_with_runs(runs, |l| {
                    if let Some(name) = name {
                        l.name = name;
                    }
                    if let Some(t) = content {
                        l.content = t;
                    }
                });
            }
            library::propagate_many(ls, sources.iter().map(|(i, l)| (*i, l)));
        });
    })?;
    if skipped {
        ed.notify("Skipped locked layers");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn names_and_text_are_independent() {
        let mut layer = Layer::new("Button", 0);
        layer.kind = 4;
        layer.content = "Save".into();
        let name = search_pattern("button", false, true).unwrap();
        let text = search_pattern("Save", true, true).unwrap();
        let count = |l: &Layer, scope: Scope, re: &regex::Regex| {
            let mut r = Results::default();
            r.add(0, l, scope, Some(re));
            r.len
        };
        assert_eq!(count(&layer, Scope::Both, &text), 1);
        assert_eq!(count(&layer, Scope::Names, &name), 1);
        assert_eq!(count(&layer, Scope::Names, &text), 0);
        assert_eq!(count(&layer, Scope::Text, &text), 1);
        assert_eq!(count(&layer, Scope::Text, &name), 0);
        layer.kind = 1;
        assert_eq!(count(&layer, Scope::Both, &text), 0);
    }

    #[test]
    fn literal_replacements_keep_utf8_styles() {
        let re = search_pattern("你好", false, false).unwrap();
        let runs = vec![
            document::Run {
                custom_family: None,
                start: 0,
                end: 3,
                color: 0,
                family: 0,
                weight: 400,
            },
            document::Run {
                custom_family: None,
                start: 3,
                end: 13,
                color: 1,
                family: 0,
                weight: 500,
            },
        ];
        let change = rewrite("你好x你好", &runs, &re, "$1", None, 64)
            .unwrap()
            .unwrap();
        assert_eq!(change.value, "$1x$1");
        assert_eq!((change.runs[0].start, change.runs[0].end), (0, 2));
        assert_eq!((change.runs[1].start, change.runs[1].end), (2, 5));
        assert!(rewrite("你好x你好", &runs, &re, "abc", None, 6).is_err());
    }
    #[test]
    fn single_replacement_uses_the_chosen_utf8_range() {
        let re = search_pattern("猫", false, false).unwrap();
        let hit = Hit {
            id: 0,
            text: true,
            start: 4,
            end: 7,
        };
        let runs = [document::Run {
            custom_family: None,
            start: 4,
            end: 7,
            color: 1,
            family: 0,
            weight: 500,
        }];
        let out = rewrite("猫 猫", &runs, &re, "cat!", Some(hit), 64)
            .unwrap()
            .unwrap();
        assert_eq!(out.value, "猫 cat!");
        assert_eq!(out.runs[0].start, 4);
        assert_eq!(out.runs[0].end, 8);
        assert!(rewrite("猫 狗", &runs, &re, "cat!", Some(hit), 64).is_err());
    }
    #[test]
    fn navigation_wraps_and_keeps_document_order() {
        assert_eq!(
            Positions::new(&[7, 2, 4]).step(&[7, 2, 4], Some(7), false),
            Some(4)
        );
        assert_eq!(
            Positions::new(&[7, 2, 4]).step(&[7, 2, 4], Some(4), true),
            Some(7)
        );
        assert_eq!(Positions::new(&[]).step(&[], None, true), None);
        let ids = (0..86_000).rev().map(|i| i * 3).collect::<Vec<_>>();
        let index = Positions::new(&ids);
        assert_eq!(index.position(&ids, Some(3)), Some(85998));
        assert_eq!(index.step(&ids, Some(0), true), ids.first().copied());
        assert_eq!(index.step(&ids, Some(1), false), Some(0));
    }
}

#[derive(Clone)]
pub(crate) struct Pattern(pub(crate) Option<regex::Regex>, bool);
impl PartialEq for Pattern {
    fn eq(&self, other: &Self) -> bool {
        self.1 == other.1
            && self.0.as_ref().map(regex::Regex::as_str)
                == other.0.as_ref().map(regex::Regex::as_str)
    }
}

#[derive(Clone, Copy)]
pub(crate) struct Search {
    pub query: Signal<String>,
    pub case: Signal<bool>,
    pub whole: Signal<bool>,
    pub kind: Signal<usize>,
    pub scope: Signal<Scope>,
    pub pattern: ui::element::Memo<Pattern>,
    pub ids: ui::element::Memo<Vec<usize>>,
    pub results: ui::element::Memo<Results>,
    hits: ui::element::Memo<HitMask>,
}

#[derive(PartialEq)]
struct HitMask(Vec<u64>);
impl HitMask {
    fn new(ids: &[usize]) -> Self {
        let mut words = vec![0; ids.iter().max().map_or(0, |i| i / 64 + 1)];
        for &i in ids {
            words[i / 64] |= 1_u64 << (i % 64);
        }
        Self(words)
    }
    fn contains(&self, id: usize) -> bool {
        self.0
            .get(id / 64)
            .is_some_and(|&word| word & (1_u64 << (id % 64)) != 0)
    }
}

#[test]
fn search_mask_tracks_document_ids_across_word_boundaries() {
    let mask = HitMask::new(&[64, 0, 63, 85_999]);
    for id in [0, 63, 64, 85_999] {
        assert!(mask.contains(id));
    }
    for id in [1, 62, 65, 86_000, usize::MAX] {
        assert!(!mask.contains(id));
    }
    assert!(!HitMask::new(&[]).contains(0));
}

impl Search {
    pub fn contains(self, i: usize) -> bool {
        self.hits.with(|hits| hits.contains(i))
    }

    pub fn active(self) -> bool {
        !self.query.with(String::is_empty)
            || self.kind.get() != 0
            || self.scope.get() == Scope::Text
    }

    pub fn new(
        open: Signal<bool>,
        page: Signal<usize>,
        layers: Signal<Vec<Layer>>,
        order: Signal<Vec<usize>>,
    ) -> Self {
        let case = signal(false);
        let whole = signal(false);
        let kind = signal(0usize);
        let scope = signal(Scope::Both);
        let query = signal(String::new());
        let pattern = computed(move || {
            Pattern(
                search_pattern(&query.get(), case.get(), whole.get()),
                case.get(),
            )
        });

        let results = computed(move || {
            let mut out = Results::default();
            if !open.get() {
                return out;
            }
            let scope = scope.get();
            let filter = kind.get();
            let empty = query.with(String::is_empty);
            if empty && filter == 0 && scope != Scope::Text {
                return out;
            }
            let page = page.get();
            pattern.with(|p| {
                if !empty && p.0.is_none() {
                    return;
                }
                order.with(|o| {
                    layers.with(|ls| {
                        for &i in o.iter().rev() {
                            if let Some(l) = ls.get(i)
                                && l.page == page
                                && (filter == 0 || category(l) == filter)
                            {
                                out.add(i, l, scope, p.0.as_ref());
                            }
                        }
                    })
                });
            });
            out
        });
        let ids = computed(move || results.with(|r| r.ids.clone()));
        let hits = computed(move || ids.with(|v| HitMask::new(v)));
        Self {
            case,
            whole,
            kind,
            scope,
            query,
            pattern,
            ids,
            results,
            hits,
        }
    }
}
