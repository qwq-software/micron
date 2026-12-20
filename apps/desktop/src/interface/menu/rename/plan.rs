//! Frozen selection, reusable match ranges, and lazy name expansion.
use super::Layer;
use std::ops::Range;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Target {
    pub id: usize,
    archive: u64,
    pub name: String,
    x: i32,
    y: i32,
    parent: Option<usize>,
}

#[derive(Debug, PartialEq, Eq)]
pub(super) struct Selection {
    pub page: usize,
    pub items: Vec<Target>,
    pub skipped: usize,
}

pub(super) fn snapshot(ls: &[Layer], order: &[usize], ids: &[usize], page: usize) -> Selection {
    // The canvas supplies a parent-first order. Resolve locked branches once.
    let mut editable = vec![false; ls.len()];
    for &i in order {
        let Some(l) = ls.get(i) else { continue };
        editable[i] =
            l.page == page && !l.locked && l.parent.is_none_or(|p| editable.get(p) == Some(&true));
    }
    let mut items = Vec::new();
    for &id in ids {
        if editable.get(id) != Some(&true) {
            continue;
        }
        editable[id] = false;
        let l = &ls[id];
        items.push(Target {
            id,
            archive: l.archive_id,
            name: l.name.clone(),
            x: l.x,
            y: l.y,
            parent: l.parent,
        });
    }
    Selection {
        page,
        skipped: ids.len() - items.len(),
        items,
    }
}

#[derive(Debug, PartialEq, Eq)]
pub(super) struct Hit {
    pub index: usize,
    ranges: Vec<Option<Range<usize>>>,
}

pub(super) fn matches(
    selection: &Selection,
    query: &str,
    regex: bool,
    case: bool,
    spatial: bool,
) -> Result<Vec<Hit>, &'static str> {
    let mut result = Vec::new();
    if query.is_empty() {
        result.extend(selection.items.iter().enumerate().map(|(index, _)| Hit {
            index,
            ranges: vec![],
        }));
    } else {
        let pattern = if regex {
            query.to_owned()
        } else {
            regex::escape(query)
        };
        let re = regex::RegexBuilder::new(&pattern)
            .case_insensitive(!case)
            .build()
            .map_err(|_| "Invalid regular expression")?;
        // Only $1 through $9 are referenced. Reuse capture storage across names.
        let mut loc = re.capture_locations();
        for (index, l) in selection.items.iter().enumerate() {
            if re.captures_read(&mut loc, &l.name).is_some() {
                let ranges = (0..loc.len().min(10))
                    .map(|i| loc.get(i).map(|(a, b)| a..b))
                    .collect();
                result.push(Hit { index, ranges });
            }
        }
    }
    if spatial {
        result.sort_unstable_by_key(|h| {
            let l = &selection.items[h.index];
            (l.y, l.x, h.index)
        })
    }
    Ok(result)
}

const LIMIT: &str = "Replacement exceeds the length limit";
pub(super) fn expand(
    name: &str,
    hit: &Hit,
    template: &str,
    first: u64,
    index: usize,
    total: usize,
    limit: usize,
) -> Result<String, &'static str> {
    let range = hit
        .ranges
        .first()
        .and_then(|r| r.clone())
        .unwrap_or(0..name.len());
    let mut out = String::new();
    let mut append = |s: &str| -> Result<(), &'static str> {
        if s.len() > limit.saturating_sub(out.len()) {
            return Err(LIMIT);
        }
        out.push_str(s);
        Ok(())
    };
    append(&name[..range.start])?;
    let mut rest = template;
    while let Some((before, after)) = rest.split_once('$') {
        append(before)?;
        rest = after;
        let Some(ch) = after.as_bytes().first().copied() else {
            append("$")?;
            break;
        };
        match ch {
            b'n' | b'N' => {
                let width = after.bytes().take_while(|&b| b == ch).count();
                let offset = if ch == b'n' { index } else { total - index - 1 };
                let number = first
                    .checked_add(offset as u64)
                    .ok_or("Invalid start number")?;
                if width > limit {
                    return Err(LIMIT);
                }
                append(&format!("{number:0width$}"))?;
                rest = &after[width..];
            }
            b'&' | b'0'..=b'9' => {
                let n = if ch == b'&' { 0 } else { (ch - b'0') as usize };
                if n == 0 {
                    append(&name[range.clone()])?
                } else if let Some(group) = hit.ranges.get(n) {
                    if let Some(r) = group {
                        append(&name[r.clone()])?
                    }
                } else {
                    return Err("Unknown capture group");
                }
                rest = &after[1..];
            }
            b'$' => {
                append("$")?;
                rest = &after[1..];
            }
            _ => append("$")?,
        }
    }
    append(rest)?;
    append(&name[range.end..])?;
    let trimmed = out.trim();
    if trimmed.is_empty() {
        return Err("Layer names cannot be empty");
    }
    if trimmed.len() == out.len() {
        Ok(out)
    } else {
        Ok(trimmed.to_owned())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn spatial_numbering_and_unicode_captures_skip_locked_branches() {
        let mut ls = vec![Layer::new("卡片-甲", 0); 5];
        ls[0].locked = true;
        ls[1].parent = Some(0);
        ls[2].y = 30;
        ls[3].y = 10;
        ls[4].name = "Title".into();
        let s = snapshot(&ls, &[0, 1, 2, 3, 4], &[0, 1, 2, 3, 4], 0);
        assert_eq!(s.skipped, 2);
        let hits = matches(&s, "卡片-(.)", true, true, true).unwrap();
        assert_eq!(hits.len(), 2);
        assert_eq!(s.items[hits[0].index].id, 3);
        assert_eq!(
            expand("卡片-甲", &hits[0], "$1/$nn/$NN/$$", 7, 0, 2, 128).unwrap(),
            "甲/07/08/$"
        );
        assert!(matches(&s, "[", true, false, false).is_err());
    }
    #[test]
    fn literal_keeps_suffix_and_rejects_empty_or_overflow() {
        let s = snapshot(&[Layer::new("A.1", 0)], &[0], &[0], 0);
        let h = &matches(&s, "a.", false, false, false).unwrap()[0];
        assert_eq!(expand("A.1", h, "$&$n-", 1, 0, 1, 20).unwrap(), "A.1-1");
        let h = &matches(&s, "", false, false, false).unwrap()[0];
        for t in ["", "$2", "$&$&"] {
            assert!(expand("A.1", h, t, 1, 0, 1, 4).is_err())
        }
        assert!(expand("A.1", h, "$n", u64::MAX, 1, 2, 20).is_err());
    }
}
