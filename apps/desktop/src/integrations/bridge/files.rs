// Project names are workspace entries, never host paths. Opening a file loads a
// detached working copy so a later autosave cannot overwrite the named snapshot.
use super::*;
use std::{
    fs, io,
    path::{Path, PathBuf},
};

pub(super) fn filename(stem: &str, ext: &str) -> Result<String, String> {
    let base = stem
        .split('.')
        .next()
        .unwrap_or("")
        .trim_end()
        .to_ascii_uppercase();
    if stem.is_empty()
        || stem.len() > 160
        || stem.trim() != stem
        || stem.starts_with('.')
        || stem.ends_with('.')
        || stem
            .chars()
            .any(|c| c.is_control() || r#"\/:*?"<>|"#.contains(c))
        || matches!(
            base.as_str(),
            "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$"
        )
        || ["COM", "LPT"].iter().any(|p| {
            base.strip_prefix(p)
                .is_some_and(|s| s.len() == 1 && s.as_bytes()[0].is_ascii_digit())
        })
    {
        return Err("Use a plain workspace name without directories".into());
    }
    Ok(format!("{stem}.{ext}"))
}
fn regular(path: &Path) -> Result<bool, String> {
    match fs::symlink_metadata(path) {
        Ok(m) if m.is_file() => Ok(true),
        Ok(_) => Err("Expected a regular workspace file".into()),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(false),
        Err(_) => Err("Cannot inspect workspace file".into()),
    }
}
fn root(ed: Editor) -> Result<PathBuf, String> {
    let root = workspace::root(ed).ok_or("No local workspace")?;
    fs::create_dir_all(&root).map_err(|_| "Cannot create workspace")?;
    Ok(root)
}
fn lock(root: &Path) -> Result<fs::File, String> {
    let path = root.join(".workspace.lock");
    regular(&path)?;
    let file = fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(path)
        .map_err(|_| "Cannot lock workspace")?;
    file.try_lock().map_err(|_| "Workspace busy, retry")?;
    Ok(file)
}
pub(super) fn export_file(
    ed: Editor,
    stem: &str,
    format: &str,
    bytes: &[u8],
) -> Result<String, String> {
    let root = root(ed)?;
    let _guard = lock(&root)?;
    let dir = root.join("exports");
    if let Err(e) = fs::create_dir(&dir)
        && e.kind() != io::ErrorKind::AlreadyExists
    {
        return Err("Cannot create exports directory".into());
    }
    if !fs::symlink_metadata(&dir).is_ok_and(|m| m.is_dir()) {
        return Err("Invalid exports directory".into());
    }
    let ext = format.to_ascii_lowercase();
    let name = filename(stem, &ext)?;
    let path = dir.join(&name);
    if regular(&path)? {
        return Err("Export exists, choose another name".into());
    }
    project::write_atomic(&path, bytes).map_err(|_| "Could not write export")?;
    Ok(format!("exports/{name}"))
}

pub(super) fn run(ed: Editor, q: &V, current: &commands::Document, rev: &str) -> ResultV {
    let dir = root(ed)?;
    let action = q["action"].as_str().unwrap_or("");
    if action == "list" {
        let mut names: Vec<_> = fs::read_dir(dir)
            .map_err(|_| "Cannot list workspace")?
            .flatten()
            .filter(|e| e.file_type().is_ok_and(|m| m.is_file()))
            .filter_map(|e| {
                e.file_name()
                    .into_string()
                    .ok()?
                    .strip_suffix(".micron")
                    .map(str::to_owned)
            })
            .collect();
        names.sort();
        let total = names.len();
        let offset = q["offset"].as_u64().unwrap_or_default() as usize;
        return Ok(
            json!({"revision":rev,"total":total,"names":names.into_iter().skip(offset).take(100).collect::<Vec<_>>() }),
        );
    }
    if q["revision"] != rev {
        return Err("Supply the current editor revision".into());
    }
    if ed.editing.get().is_some()
        || ed.ui.crop.with(Option::is_some)
        || ed.ui.resizing.with(Option::is_some)
        || ed.ui.adjusting.with(Option::is_some)
        || ed.drag.get() != Default::default()
        || ed.preview.get()
    {
        return Err("Finish editing or exit preview first".into());
    }
    let _guard = lock(&dir)?;
    let mut file_revision = None;
    let mut detached = None;
    let next = match action {
        "new" => crate::workspace::blank(ed),
        "open" | "save" => {
            let stem = q["name"].as_str().ok_or("Expected project name")?;
            let path = dir.join(filename(stem, "micron")?);
            let existing = if regular(&path)? {
                let d = if action == "open" {
                    let (doc, bytes) = project::read_copy(&path)?;
                    if !project::archive::history::list(&path)
                        .map_err(|_| "Cannot read versions")?
                        .is_empty()
                    {
                        detached = Some(bytes);
                    }
                    doc
                } else {
                    project::read_checked(&path)?
                };
                file_revision = Some(revision(&d)?);
                Some(d)
            } else {
                None
            };
            if let Some(expected) = q.get("file_revision")
                && expected.as_str() != file_revision.as_deref()
            {
                return Err("File changed on disk".into());
            }
            if action == "save" {
                document::validate(current)?;
                let saved = project::local_snapshot(ed);
                let digest = revision(&saved)?;
                if file_revision.as_ref() != Some(&digest) {
                    if existing.is_some() && q.get("file_revision").is_none() {
                        return Err("File exists, supply file_revision or a new name".into());
                    }
                    regular(&path.with_extension("previous"))?;
                    if existing.is_some() {
                        project::save_draft(&path, &saved)
                    } else {
                        project::save_copy(
                            &path,
                            &saved,
                            workspace::versions::Store::current(ed).as_ref(),
                        )
                    }
                    .map_err(|_| "Cannot save project")?;
                }
                if revision(&project::read_checked(&path)?)? != digest {
                    return Err("Saved project failed read-back".into());
                }
                return Ok(
                    json!({"revision":rev,"file_revision":digest,"name":stem,"layers":saved.order.len(),"pages":saved.pages.len()}),
                );
            }
            existing.ok_or("Project not found")?
        }
        _ => return Err("Unknown project operation".into()),
    };
    if current != &next && !workspace::stash(ed) {
        return Err("Cannot preserve current draft".into());
    }
    let draft = detached
        .map(|bytes| workspace::save_import(&dir, &next, Some(&bytes)))
        .transpose()
        .map_err(|_| "Cannot preserve versions")?;
    workspace::load(ed, next, draft);
    Ok(
        json!({"revision":revision(&ed.snapshot())?,"file_revision":file_revision,"page":ed.page.get(),"selection":ed.ids()}),
    )
}

#[test]
fn workspace_names_are_portable() {
    for name in [
        "../bad", "..", "/x", "a:b", "C:\\x", "NUL", "con.txt", "lpt1", "file.", "a\nb", "",
    ] {
        assert!(filename(name, "micron").is_err(), "{name}");
    }
    assert_eq!(filename("设计 v1.2", "micron").unwrap(), "设计 v1.2.micron");
}
