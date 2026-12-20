//! One checkpoint per 64 matches per field. The virtual list resolves only
//! visible excerpts, without retaining a copy of each layer's text.
use super::{Layer, Scope};
use regex::Regex;
const STRIDE: usize = 64;

#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) struct Hit {
    pub id: usize,
    pub text: bool,
    pub start: usize,
    pub end: usize,
}
impl Hit {
    pub fn source(self, layer: &Layer) -> &str {
        if self.text {
            &layer.content
        } else {
            &layer.name
        }
    }
    pub fn excerpt(self, layer: &Layer) -> Option<(String, String, String)> {
        let s = self.source(layer);
        let before = s.get(..self.start)?;
        let from = before.char_indices().rev().nth(7).map_or(0, |(i, _)| i);
        let clean = |s: &str, n| {
            s.chars()
                .take(n)
                .map(|c| if c.is_whitespace() { ' ' } else { c })
                .collect::<String>()
        };
        let prefix = if from > 0 { "…" } else { "" };
        Some((
            format!("{prefix}{}", clean(&before[from..], 8)),
            clean(s.get(self.start..self.end)?, 40),
            clean(s.get(self.end..)?, 48),
        ))
    }
}

#[derive(PartialEq)]
struct Block {
    row: usize,
    id: usize,
    text: bool,
    offset: usize,
}
#[derive(Default, PartialEq)]
pub(crate) struct Results {
    pub ids: Vec<usize>,
    pub len: usize,
    first: Vec<usize>,
    blocks: Vec<Block>,
}
impl Results {
    pub fn add(&mut self, id: usize, l: &Layer, scope: Scope, re: Option<&Regex>) {
        let first = self.len;
        if let Some(re) = re {
            for (text, s) in [(true, &l.content), (false, &l.name)] {
                if (text && (scope == Scope::Names || l.kind != 4))
                    || (!text && scope == Scope::Text)
                {
                    continue;
                }
                for (n, m) in re.find_iter(s).enumerate() {
                    if n % STRIDE == 0 {
                        self.blocks.push(Block {
                            row: self.len,
                            id,
                            text,
                            offset: m.start(),
                        });
                    }
                    self.len += 1;
                }
            }
        } else if scope != Scope::Text || l.kind == 4 {
            self.len += 1;
        }
        if self.len != first {
            self.first.push(first);
            self.ids.push(id);
        }
    }
    pub fn first_row(&self, layer_pos: usize) -> Option<usize> {
        self.first.get(layer_pos).copied()
    }
    fn block(&self, row: usize) -> Option<&Block> {
        if row >= self.len {
            return None;
        }
        let n = self.blocks.partition_point(|b| b.row <= row);
        self.blocks.get(n.checked_sub(1)?)
    }
    pub fn id(&self, row: usize) -> Option<usize> {
        self.block(row).map(|b| b.id)
    }
    // Jump past any number of new checkpoints, then scan the last partial
    // block once. A replacement can itself contain thousands of matches.
    pub fn resume(&self, pos: usize, old: Hit, inserted: usize, ls: &[Layer], re: &Regex) -> usize {
        if pos >= self.len || self.blocks.is_empty() {
            return 0;
        }
        let end = old.start + inserted;
        let mut i = self.blocks.partition_point(|b| b.row <= pos) - 1;
        let same = |b: &Block| b.id == old.id && b.text == old.text;
        if !same(&self.blocks[i]) {
            return pos;
        }
        while self
            .blocks
            .get(i + 1)
            .is_some_and(|b| same(b) && b.offset < end)
        {
            i += 1;
        }
        let b = &self.blocks[i];
        let mut row = b.row;
        let mut offset = b.offset;
        let s = old.source(&ls[old.id]);
        while let Some(m) = re.find_at(s, offset) {
            if m.start() >= end {
                break;
            }
            row += 1;
            offset = m.end();
        }
        if row < self.len { row } else { 0 }
    }
    pub fn hit(&self, row: usize, ls: &[Layer], re: &Regex) -> Option<Hit> {
        let b = self.block(row)?;
        let mut hit = Hit {
            id: b.id,
            text: b.text,
            start: 0,
            end: b.offset,
        };
        let s = hit.source(ls.get(b.id)?);
        for _ in b.row..=row {
            let m = re.find_at(s, hit.end)?;
            hit.start = m.start();
            hit.end = m.end();
        }
        Some(hit)
    }
}

#[test]
fn occurrences_cross_checkpoints_without_copying_text() {
    let mut l = Layer::new("猫猫", 0);
    l.kind = 4;
    l.content = "猫🐾".repeat(131);
    let ls = [l];
    let mut results = Results::default();
    let re = Regex::new("猫").unwrap();
    results.add(0, &ls[0], Scope::Both, Some(&re));
    assert_eq!(results.len, 133);
    assert_eq!(results.blocks.len(), 4);
    assert_eq!(results.ids, vec![0]);
    for n in [0, 63, 64, 129, 130, 131, 132] {
        let hit = results.hit(n, &ls, &re).unwrap();
        assert_eq!(hit.text, n < 131);
        assert_eq!(hit.start, if n < 131 { n * 7 } else { (n - 131) * 3 });
        assert_eq!(hit.excerpt(&ls[0]).unwrap().1, "猫");
    }
    assert!(results.hit(133, &ls, &re).is_none());
}

#[test]
fn resume_skips_inserted_matches_then_wraps() {
    let mut l = Layer::new("Title", 0);
    l.kind = 4;
    l.content = "aa".repeat(1000);
    let ls = [l];
    let re = Regex::new("a").unwrap();
    let mut r = Results::default();
    r.add(0, &ls[0], Scope::Text, Some(&re));
    let old = r.hit(1, &ls, &re).unwrap();
    assert_eq!(r.resume(1, old, 1800, &ls, &re), 1801);
    assert_eq!(r.resume(1, old, 1999, &ls, &re), 0);
    assert_eq!(r.resume(1, old, 0, &ls, &re), 1);
}
