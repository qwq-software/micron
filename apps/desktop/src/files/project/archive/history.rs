use super::*;
pub(crate) use micron_project::history::{Entry, carry, list};
#[cfg(not(target_arch = "wasm32"))]
pub(crate) use micron_project::history::{assemble, timeline, version};
// Edit only the index of the latest verified draft, never a preview or an
// editor snapshot captured before the background job acquired the write lock.

pub(crate) fn annotate(path: &Path, id: u64, expected: &Entry, entry: Entry) -> io::Result<bool> {
    use crate::project;
    let _guard = project::DRAFT_WRITE
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    let bytes = project::verified_bytes(path)?;
    let Some(data) = micron_project::history::annotated(&bytes, id, expected, entry)? else {
        return Ok(false);
    };
    project::write_atomic(&path.with_extension("previous"), &bytes)?;
    project::publish(path, &data)?;
    Ok(true)
}

// Browser snapshots are standalone archives. Bound expansion when many revisions
// reference a single large root image, and retain the original, possibly sparse IDs.
#[cfg(test)]
pub(crate) type BrowserHistory = Vec<(String, String)>;
#[cfg(test)]
pub(crate) fn browser_import(bytes: &[u8]) -> Result<(Document, BrowserHistory), &'static str> {
    use base64::Engine;
    let mut remaining = 16 * 1024 * 1024u64;
    let mut rows = Vec::new();
    let doc =
        micron_project::read_with_history(std::io::Cursor::new(bytes), |id, entry, snapshot| {
            let data = encode(&snapshot).map_err(|_| micron_project::INVALID_PROJECT)?;
            let meta =
                serde_json::to_string(&entry).map_err(|_| micron_project::INVALID_PROJECT)?;
            remaining = remaining
                .checked_sub((data.len().div_ceil(3) * 4 + meta.len()) as u64)
                .ok_or("Not enough browser storage for version history")?;
            rows.push((format!("{id}.json"), meta));
            rows.push((
                format!("{id}.micron"),
                base64::engine::general_purpose::STANDARD.encode(data),
            ));
            Ok(())
        })?;
    Ok((doc, rows))
}
