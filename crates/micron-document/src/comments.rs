//! Paginate pins without losing the original page/thread indices used by writes.
use serde_json::{Value, json};
pub fn list(backgrounds: &Value, q: &Value) -> Result<Value, &'static str> {
    let index = |k: &str| {
        q.get(k)
            .map(|v| {
                v.as_u64()
                    .and_then(|n| usize::try_from(n).ok())
                    .ok_or("Invalid index")
            })
            .transpose()
    };
    let offset = index("offset")?.unwrap_or_default();
    let limit = index("limit")?.unwrap_or(50);
    if !(1..=100).contains(&limit) {
        return Err("Limit must be 1..100");
    }
    let pages = backgrounds.as_array().ok_or("Invalid pages")?;
    let page = index("page")?;
    let thread = index("thread")?;
    if page.is_some_and(|i| i >= pages.len()) || thread.is_some() && page.is_none() {
        return Err("Specify a valid page for a thread");
    }
    let resolved = q
        .get("resolved")
        .map(|v| v.as_bool().ok_or("Expected resolved boolean"))
        .transpose()?;
    let search = q
        .get("search")
        .map(|v| {
            v.as_str()
                .filter(|s| s.len() <= 256)
                .ok_or("Invalid search")
        })
        .transpose()?
        .unwrap_or("")
        .to_lowercase();
    let mut items = vec![];
    let mut skip = offset;
    for (p, bg) in pages.iter().enumerate() {
        if page.is_some_and(|n| n != p) {
            continue;
        }
        let pins = bg["comments"].as_array().ok_or("Invalid comments")?;
        if thread.is_some_and(|n| n >= pins.len()) {
            return Err("Invalid thread");
        }
        for (i, t) in pins.iter().enumerate() {
            if thread.is_some_and(|n| n != i) || resolved.is_some_and(|r| t["resolved"] != r) {
                continue;
            }
            if !search.is_empty()
                && !std::iter::once(&t["message"])
                    .chain(t["replies"].as_array().into_iter().flatten())
                    .any(|m| {
                        ["author", "body"].iter().any(|k| {
                            m[*k]
                                .as_str()
                                .unwrap_or("")
                                .to_lowercase()
                                .contains(&search)
                        })
                    })
            {
                continue;
            }
            if skip > 0 {
                skip -= 1;
                continue;
            }
            if items.len() == limit {
                return Ok(json!({"items":items,"next_offset":offset+limit}));
            }
            let mut item = t.clone();
            item["page"] = json!(p);
            item["thread"] = json!(i);
            items.push(item);
        }
    }
    Ok(json!({"items":items,"next_offset":null}))
}
