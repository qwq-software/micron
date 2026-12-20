use crate::commands::Document;
use crate::*;

use ui::file_dialog::OpenDialog;
use ui::file_dialog::{FileFilter, SaveDialog};

fn filter() -> FileFilter {
    FileFilter::new("Micron", ["micron"])
}
pub use crate::document::VERSION;
pub(crate) mod archive;

#[cfg(test)]
fn decode(bytes: &[u8]) -> Option<Document> {
    checked_json(bytes).ok()
}
#[cfg(test)]
fn checked_json(bytes: &[u8]) -> Result<Document, &'static str> {
    let doc: Document = serde_json::from_slice(bytes).map_err(|_| {
        #[derive(serde::Deserialize)]
        struct Header {
            version: u32,
        }
        match serde_json::from_slice::<Header>(bytes) {
            Ok(h) if h.version != VERSION => "Unsupported Micron format version",
            Ok(_) => "Missing or invalid project fields",
            Err(_) => "Damaged file or missing format version",
        }
    })?;
    if doc.version != VERSION {
        return Err("Unsupported Micron format version");
    }
    crate::document::validate(&doc).map_err(|_| "Project data failed validation")?;
    Ok(doc)
}
// Verify a backup against the last successful atomic write, even if the file's
// timestamps are unchanged. Never trust a metadata-only cache after external edits.
type Writes = std::collections::HashMap<std::path::PathBuf, [u8; 32]>;
static WRITES: std::sync::LazyLock<std::sync::Mutex<Writes>> =
    std::sync::LazyLock::new(Default::default);
use micron_project::digest;
fn remember(path: &Path, data: &[u8]) {
    let key = digest(data);
    let mut writes = WRITES.lock().unwrap_or_else(|e| e.into_inner());
    if writes.len() >= 64 {
        writes.clear();
    }
    writes.insert(path.into(), key);
}
fn known_good(path: &Path, data: &[u8]) -> bool {
    let key = WRITES
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .get(path)
        .copied();
    key.is_some_and(|k| k == digest(data))
}
pub(crate) fn local_snapshot(ed: Editor) -> Document {
    let mut doc = ed.snapshot();
    archive::prepare(&mut doc);
    {
        if ed.archive_id.get() != doc.archive_id {
            ed.archive_id.set(doc.archive_id)
        }
        if ed.layers.with(|ls| {
            ls.iter()
                .zip(&doc.layers)
                .any(|(a, b)| a.archive_id != b.archive_id)
        }) {
            ed.layers.update(|ls| {
                for (a, b) in ls.iter_mut().zip(&doc.layers) {
                    if a.archive_id != b.archive_id {
                        *a = b.clone();
                    }
                }
            });
        }
        if ed.backgrounds.with(|bs| {
            bs.iter()
                .zip(&doc.backgrounds)
                .any(|(a, b)| a.archive_id != b.archive_id)
        }) {
            ed.backgrounds.update(|bs| {
                for (a, b) in bs.iter_mut().zip(&doc.backgrounds) {
                    a.archive_id = b.archive_id
                }
            });
        }
    }
    compact(doc)
}
// Retain just the last validated local document. Never use a path or mtime
// as proof that an archive, including its embedded history, is unchanged.
const REOPEN_LIMIT: u64 = 64 * 1024 * 1024;
type Decoded = ([u8; 32], Document);
static REOPEN: std::sync::Mutex<Option<Decoded>> = std::sync::Mutex::new(None);

pub(crate) fn decode_copy(bytes: &[u8]) -> Result<Document, &'static str> {
    if bytes.len() as u64 > REOPEN_LIMIT {
        return archive::read(io::Cursor::new(bytes));
    }
    let key = digest(bytes);
    if let Ok(cache) = REOPEN.try_lock()
        && let Some((saved, doc)) = cache.as_ref()
        && *saved == key
    {
        return Ok(doc.clone());
    }
    let doc = archive::read(io::Cursor::new(bytes))?;
    if doc.layers.len() <= 65536
        && let Ok(mut cache) = REOPEN.try_lock()
    {
        *cache = Some((key, doc.clone()));
    }
    Ok(doc)
}

#[test]
fn reopening_rechecks_bytes_and_isolates_edits() {
    let mut doc = Document::blank();
    doc.layers.push(Layer::new("Original", 0));
    doc.order.push(0);
    let mut bytes = archive::encode(&doc).unwrap();
    let mut copy = decode_copy(&bytes).unwrap();
    copy.layers[0].name = "Changed".into();
    assert_eq!(decode_copy(&bytes).unwrap().layers[0].name, "Original");
    bytes[0] ^= 1;
    assert!(decode_copy(&bytes).is_err());
}

pub(crate) fn read_copy(path: &Path) -> Result<(Document, Vec<u8>), &'static str> {
    use std::io::Read;
    let mut bytes = Vec::new();
    fs::File::open(path)
        .and_then(|f| f.take(archive::MAX + 1).read_to_end(&mut bytes))
        .map_err(|_| "Cannot read project file")?;
    let doc = decode_copy(&bytes)?;
    remember(path, &bytes);
    Ok((doc, bytes))
}
pub fn read_checked(path: &Path) -> Result<Document, &'static str> {
    if path.metadata().is_ok_and(|m| m.len() <= REOPEN_LIMIT) {
        return read_copy(path).map(|(doc, _)| doc);
    }
    archive::read(io::BufReader::with_capacity(
        128 * 1024,
        fs::File::open(path).map_err(|_| "Cannot read project file")?,
    ))
}

// Only workspace-managed drafts rotate their last good save. An invalid file
// may be the only copy of an external edit, so never replace it on autosave.
pub fn save_draft(path: &Path, doc: &Document) -> io::Result<()> {
    update_draft(path, doc, None)
}
// Serialize the version worker with autosave and restore, including backup rotation.
static DRAFT_WRITE: std::sync::Mutex<()> = std::sync::Mutex::new(());

pub(crate) fn restore_draft(
    path: &Path,
    store: &workspace::versions::Store,
    before: &Document,
    after: &Document,
    first: archive::history::Entry,
    last: archive::history::Entry,
) -> io::Result<()> {
    let _guard = DRAFT_WRITE.lock().unwrap_or_else(|e| e.into_inner());
    let old = verified_bytes(path)?;
    let data = archive::history::assemble(
        archive::encode(after)?,
        Some(&old),
        || store.files(),
        Some((archive::encode(before)?, first)),
        Some(last),
    )?;
    write_atomic(&path.with_extension("previous"), &old)?;
    publish(path, &data)
}
pub(crate) fn update_draft(
    path: &Path,
    doc: &Document,
    append: Option<(&workspace::versions::Store, archive::history::Entry)>,
) -> io::Result<()> {
    let _guard = DRAFT_WRITE.lock().unwrap_or_else(|e| e.into_inner());
    commit_draft(path, archive::encode(doc)?, append)
}
fn commit_draft(
    path: &Path,
    mut data: Vec<u8>,
    append: Option<(&workspace::versions::Store, archive::history::Entry)>,
) -> io::Result<()> {
    match verified_bytes(path) {
        Ok(old) => {
            let store = append.as_ref().map(|x| x.0);
            data = archive::history::carry(
                data,
                Some(&old),
                || match store {
                    Some(store) => store.files(),
                    None => workspace::versions::Store::local(path)
                        .map(|s| s.files())
                        .unwrap_or_else(|| Ok(vec![])),
                },
                append.map(|x| x.1),
            )?;
            if old == data {
                return Ok(());
            }
            write_atomic(&path.with_extension("previous"), &old)?
        }
        Err(e) if append.is_none() && e.kind() == io::ErrorKind::NotFound => {}
        Err(e) => return Err(e),
    }
    publish(path, &data)
}
pub(crate) fn verified_bytes(path: impl AsRef<Path>) -> io::Result<Vec<u8>> {
    let path = path.as_ref();
    if fs::metadata(path)?.len() > archive::MAX {
        return Err(io::ErrorKind::InvalidData.into());
    }
    let bytes = fs::read(path)?;
    if !known_good(path, &bytes) && archive::read(io::Cursor::new(&bytes)).is_err() {
        return Err(io::ErrorKind::InvalidData.into());
    }
    Ok(bytes)
}
pub(crate) fn publish(path: &Path, data: &[u8]) -> io::Result<()> {
    write_atomic(path, data)?;
    remember(path, data);
    Ok(())
}
pub fn compact(mut doc: Document) -> Document {
    // Active slots are unique. Without tombstones every reference is already dense.
    if doc.order.len() == doc.layers.len() {
        return doc;
    }
    let mut map = vec![None; doc.layers.len()];
    for &i in &doc.order {
        map[i] = Some(0);
    }
    let mut next = 0;
    doc.layers = doc
        .layers
        .into_iter()
        .enumerate()
        .filter_map(|(i, l)| {
            map[i].as_mut().map(|id| {
                *id = next;
                next += 1;
                l
            })
        })
        .collect();
    for l in &mut doc.layers {
        let remap = |slot: Option<usize>| slot.and_then(|id| map[id]);
        let refs = (l.parent, l.source, l.master_part, l.target);
        let next = (
            remap(l.parent),
            remap(l.source),
            remap(l.master_part),
            remap(l.target),
        );
        if refs != next {
            (l.parent, l.source, l.master_part, l.target) = next;
        }
    }
    for id in doc.order.iter_mut().chain(doc.selection.iter_mut()) {
        *id = map[*id].unwrap();
    }
    doc
}
use std::fs;
use std::io::{self, Write};
use std::path::Path;

// Write beside the destination so rename never crosses filesystems. A failed
// write, invalid snapshot or full disk leaves the last valid project intact.
pub fn write_project(path: &Path, doc: &Document) -> io::Result<()> {
    let data = archive::encode(doc)?;
    publish(path, &data)
}

pub(crate) fn save_copy(
    path: &Path,
    doc: &Document,
    store: Option<&workspace::versions::Store>,
) -> io::Result<()> {
    let _guard = DRAFT_WRITE.lock().unwrap_or_else(|e| e.into_inner());
    let mut data = archive::encode(doc)?;
    if let Some(store) = store {
        data = store.include(data)?;
    }
    publish(path, &data)
}
// Only explicit Save As can create an interchange file. Recovery and autosave
// always retain the native archive, including comments and revision history.
#[cfg(not(target_arch = "wasm32"))]
fn save_as(
    path: &Path,
    doc: &Document,
    store: Option<&workspace::versions::Store>,
) -> Result<&'static str, &'static str> {
    if path
        .extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("fig"))
    {
        let data = archive::encode_fig(doc)?;
        write_atomic(path, &data).map_err(|_| "Save failed")?;
        Ok("FIG copy saved")
    } else {
        save_copy(path, doc, store).map_err(|_| "Save failed")?;
        Ok("Project saved")
    }
}

pub fn write_atomic(path: &Path, data: &[u8]) -> io::Result<()> {
    let tmp = path.with_file_name(format!(
        ".micron-{}-{}.tmp",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos()
    ));
    let mut options = fs::OpenOptions::new();
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let file = options.create_new(true).write(true).open(&tmp)?;
    // Close before rename or cleanup, including on write and sync failures.
    let write = |mut file: fs::File| {
        file.write_all(data)?;
        file.sync_all()
    };
    let result = write(file).and_then(|()| fs::rename(&tmp, path));
    if result.is_err() {
        let _ = fs::remove_file(&tmp);
    }
    result
}
pub fn toggle_recovery(ed: Editor) {
    if ed.recovery.get().is_some() {
        ed.recovery.set(None);
        return;
    }
    ed.spawn(async move {
        let dialog = SaveDialog::new()
            .file_name(filename(ed, "recovery.micron"))
            .filter(filter());
        match pick_save_path(dialog).await {
            Ok(Some(path)) if path.exists() => ed.popup.set("Choose a new recovery file"),
            Ok(Some(path)) => {
                let doc = local_snapshot(ed);
                let store = workspace::versions::Store::current(ed);
                let epoch = ed.epoch.get();
                let target = path.clone();
                let job = std::thread::spawn(move || save_copy(&target, &doc, store.as_ref()));
                while !job.is_finished() {
                    timer(std::time::Duration::from_millis(32)).await;
                }
                if ed.epoch.get() != epoch {
                    return;
                }
                if matches!(job.join(), Ok(Ok(()))) {
                    ed.recovery.set(Some(path));
                    ed.popup.set("Recovery copies every 30 seconds")
                } else {
                    ed.popup.set("Recovery copy failed")
                }
            }
            Ok(None) => (),
            Err(_) => ed.popup.set("Save dialog unavailable"),
        }
    });
}
fn editing_in_progress(ed: Editor) -> bool {
    ed.ui.resizing.with(Option::is_some)
        || ed.ui.adjusting.with(Option::is_some)
        || ed.ui.crop.with(Option::is_some)
        || ed.drag.get() != Default::default()
        || ed.draft.with(Option::is_some)
        || !ed.path.with(Vec::is_empty)
}
fn skip_draft(ed: Editor) -> bool {
    !ed.project_open.get()
        || ed.popup.get() == "Projects"
        || editing_in_progress(ed)
        || ed.ui.versions.busy.get()
        || !ed.ui.versions.draft_changed(ed)
}
#[cfg(not(target_arch = "wasm32"))]
pub(crate) struct DraftCommit {
    initial: bool,
    path: std::path::PathBuf,
    epoch: u64,
    snapshot: Document,
    job: std::thread::JoinHandle<io::Result<()>>,
}

#[cfg(all(test, not(target_arch = "wasm32")))]
#[test]
fn initial_commit_only_attaches_to_the_original_untitled_document() {
    let runtime = ui::element::Runtime::default();
    let _guard = runtime.enter();
    let (owner, ()) = ui::element::create_root(|| {
        let ed = Editor::new(None);
        let path = std::path::PathBuf::from("first.micron");
        let queue = || {
            let snapshot = local_snapshot(ed);
            ed.ui.versions.commit.with(|slot| {
                *slot = Some(DraftCommit {
                    initial: true,
                    path: path.clone(),
                    epoch: ed.epoch.get(),
                    snapshot,
                    job: std::thread::spawn(|| Ok(())),
                });
            });
        };
        queue();
        let other = std::path::PathBuf::from("other.micron");
        ed.workspace_path.set(Some(other.clone()));
        finish_commit(ed);
        assert_eq!(ed.workspace_path.get(), Some(other));
        ed.workspace_path.set(None);
        queue();
        finish_commit(ed);
        assert_eq!(ed.workspace_path.get(), Some(path));
    });
    owner.dispose();
}

#[cfg(all(test, not(target_arch = "wasm32")))]
#[test]
fn committing_an_edit_after_undo_keeps_the_undo_dirty() {
    let runtime = ui::element::Runtime::default();
    let _guard = runtime.enter();
    let (owner, ()) = ui::element::create_root(|| {
        let ed = Editor::new(None);
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("edited.micron");
        let mut doc = Document::blank();
        doc.layers.push(Layer::new("First", 0));
        doc.order.push(0);
        archive::prepare(&mut doc);
        ed.restore(doc);
        ed.workspace_path.set(Some(path.clone()));
        ed.ui.versions.baseline(ed);
        ed.checkpoint();
        ed.layers.update(|ls| ls[0].name = "Second".into());
        let snapshot = local_snapshot(ed);
        let target = path.clone();
        let data = snapshot.clone();
        let job = std::thread::spawn(move || save_draft(&target, &data));
        ed.ui.versions.commit.with(|slot| {
            *slot = Some(DraftCommit {
                initial: false,
                path: path.clone(),
                snapshot,
                epoch: ed.epoch.get(),
                job,
            })
        });
        ed.history(false);
        finish_commit(ed);
        assert_eq!(read_checked(&path).unwrap().layers[0].name, "Second");
        assert_eq!(ed.get(0).name, "First");
        assert!(ed.ui.versions.draft_changed(ed));
        ed.history(true);
        assert!(!ed.ui.versions.draft_changed(ed));
    });
    owner.dispose();
}

// Normally polled to completion. Explicit save, version restore and close are
// ordering barriers: join an already-started write before inspecting dirty state.
// The snapshot is the committed revision, even if the user edited or undid meanwhile.
#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn finish_commit(ed: Editor) {
    let Some(commit) = ed.ui.versions.commit.with(Option::take) else {
        return;
    };
    let result = commit
        .job
        .join()
        .unwrap_or_else(|_| Err(io::Error::other("Draft worker failed")));
    if ed.epoch.get() == commit.epoch
        && ed
            .workspace_path
            .with(|path| path.as_ref() == (!commit.initial).then_some(&commit.path))
    {
        match result {
            Ok(()) => {
                if commit.initial {
                    ed.workspace_path.set(Some(commit.path));
                }
                ed.ui.versions.accept_draft(commit.snapshot)
            }
            Err(e) if e.kind() == io::ErrorKind::InvalidData => {
                workspace::stash(ed);
            }
            Err(_) => ed.notify("Could not save local draft"),
        }
    }
}
#[cfg(not(target_arch = "wasm32"))]
fn autosave(ed: Editor, pending: Signal<bool>, allow_follow_up: bool) {
    if pending.get() || skip_draft(ed) {
        return;
    }
    // A compacted snapshot can renumber deleted slots. Keep the live baseline
    // in editor order and compact only the worker copy in that case.
    let original = ed.workspace_path.get();
    let initial = original.is_none();
    let path = if let Some(path) = original.as_ref() {
        path.clone()
    } else {
        if workspace::is_blank(ed) {
            return;
        }
        let Some(dir) = workspace::root(ed) else {
            ed.notify("Home folder unavailable");
            return;
        };
        workspace::fresh_path(&dir)
    };
    let epoch = ed.epoch.get();
    let doc = local_snapshot(ed);
    let baseline = if ed.layers.with(Vec::len) != doc.layers.len() {
        Some(history::snapshot(ed))
    } else {
        None
    };
    pending.set(true);
    ed.spawn(async move {
        let job = std::thread::spawn(move || {
            let bytes = archive::encode(&doc);
            (baseline.unwrap_or(doc), bytes)
        });
        while !job.is_finished() {
            timer(std::time::Duration::from_millis(32)).await;
        }
        let current =
            || ed.epoch.get() == epoch && ed.workspace_path.with(|path| path == &original);
        if !current() || skip_draft(ed) {
            pending.set(false);
            return;
        }
        let Ok((snapshot, bytes)) = job.join() else {
            pending.set(false);
            ed.notify("Could not save local draft");
            return;
        };
        if history::differs(ed, &snapshot) {
            // Coalesce edits made during encoding. Never publish stale bytes.
            // Limit the trailing save so continuous typing cannot spin up workers.
            drop((snapshot, bytes));
            if allow_follow_up {
                timer(std::time::Duration::from_millis(250)).await;
            }
            pending.set(false);
            if allow_follow_up && current() {
                autosave(ed, pending, false);
            }
            return;
        }
        let target = path.clone();
        let job = std::thread::spawn(move || {
            if initial && let Some(dir) = target.parent() {
                fs::create_dir_all(dir)?;
            }
            let data = bytes?;
            let _guard = DRAFT_WRITE.lock().unwrap_or_else(|e| e.into_inner());
            commit_draft(&target, data, None)
        });
        let slot = ed.ui.versions.commit;
        slot.with(|v| {
            *v = Some(DraftCommit {
                initial,
                path: path.clone(),
                epoch,
                snapshot,
                job,
            })
        });
        while slot.with(|v| v.as_ref().is_some_and(|c| !c.job.is_finished())) {
            timer(std::time::Duration::from_millis(16)).await;
        }
        finish_commit(ed);
        pending.set(false);
    });
}
#[cfg(not(target_arch = "wasm32"))]
pub(crate) async fn save_before_navigation(ed: Editor) -> bool {
    let state = ed.ui.versions;
    let epoch = ed.epoch.get();
    let generation = ed.import_generation.get();
    let popup = ed.popup.get();
    let started = std::time::Instant::now();
    // Join the existing autosave asynchronously. Never change documents if
    // the user cancelled, edited again, or a write did not reach disk.
    autosave(ed, state.pending, true);
    while state.pending.get() {
        if ed.epoch.get() != epoch
            || ed.import_generation.get() != generation
            || ed.popup.get() != popup
        {
            return false;
        }
        let angle = started.elapsed().as_secs_f32() * std::f32::consts::TAU / 1.15;
        ed.import_pulse.set(0.5 - 0.5 * angle.cos());
        timer(std::time::Duration::from_millis(16)).await;
    }
    if ed.epoch.get() != epoch
        || ed.import_generation.get() != generation
        || ed.popup.get() != popup
    {
        return false;
    }
    if state.draft_changed(ed) || state.busy.get() || editing_in_progress(ed) {
        ed.popup.set("");
        ed.notify("Could not save local draft");
        return false;
    }
    if !ed
        .workspace_path
        .with(|p| p.as_ref().is_some_and(|p| p.is_file()))
    {
        return workspace::stash(ed);
    }
    true
}

#[cfg(not(target_arch = "wasm32"))]
fn flush_draft(ed: Editor) {
    finish_commit(ed);
    if skip_draft(ed) {
        return;
    }
    // Only a successful atomic write advances the draft baseline. Failed writes retry.
    workspace::stash(ed);
}
pub fn watch_recovery(ed: Editor) {
    #[cfg(not(target_arch = "wasm32"))]
    let pending = ed.ui.versions.pending;
    #[cfg(not(target_arch = "wasm32"))]
    let _autosave = set_interval(std::time::Duration::from_secs(3), move || {
        autosave(ed, pending, true)
    });
    #[cfg(not(target_arch = "wasm32"))]
    {
        let win = ui::element::desktop::current_window();
        win.on_focus_change(move |focused| {
            if !focused {
                autosave(ed, pending, true)
            }
        });
        win.on_close_press(move |_| flush_draft(ed));
    }
    let previous = ui::element::stored(None);
    let copying = signal(false);
    let _timer = set_interval(std::time::Duration::from_secs(30), move || {
        if editing_in_progress(ed) {
            return;
        }
        let Some(path) = ed.recovery.get() else {
            previous.with(|p| *p = None);
            return;
        };
        if copying.get() {
            return;
        }
        let refresh = ed.ui.versions.refresh.get();
        let epoch = ed.epoch.get();
        let doc = local_snapshot(ed);
        let entry = (path.clone(), doc, refresh, epoch);
        if previous.with(|p| p.as_ref() == Some(&entry)) {
            return;
        }
        let store = workspace::versions::Store::current(ed);
        copying.set(true);
        ed.spawn(async move {
            let job = std::thread::spawn(move || {
                save_copy(&entry.0, &entry.1, store.as_ref()).map(|_| entry)
            });
            while !job.is_finished() {
                timer(std::time::Duration::from_millis(32)).await;
            }
            copying.set(false);
            if ed.epoch.get() != epoch || ed.recovery.get().as_ref() != Some(&path) {
                return;
            }
            if let Ok(Ok(saved)) = job.join() {
                previous.with(|p| *p = Some(saved));
            } else {
                ed.recovery.set(None);
                ed.popup.set("Recovery stopped — write failed")
            }
        });
    });
}

pub fn save(ed: Editor) {
    if ed.ui.versions.busy.get() {
        ed.popup.set("Version operation in progress");
        return;
    }
    let store = workspace::versions::Store::current(ed);
    let doc = local_snapshot(ed);
    let dialog = SaveDialog::new()
        .file_name(filename(ed, "micron"))
        .title(tr("Save as .micron or .fig"))
        .filter(filter())
        .filter(FileFilter::new("FIG", ["fig"]));
    ed.spawn(async move {
        match pick_save_path(dialog).await {
            Ok(Some(path)) => {
                if ed.recovery.get().as_ref() == Some(&path) {
                    ed.recovery.set(None)
                }
                let job = std::thread::spawn(move || save_as(&path, &doc, store.as_ref()));
                while !job.is_finished() {
                    timer(std::time::Duration::from_millis(32)).await;
                }
                ed.popup.set(match job.join() {
                    Ok(Ok(message) | Err(message)) => message,
                    Err(_) => "Save failed",
                })
            }
            Ok(None) => {}
            Err(_) => ed.popup.set("Save dialog unavailable"),
        }
    });
}

use micron_html::import as html;
#[cfg(test)]
mod html_roundtrip;

mod import;

pub(crate) use import::{drop_target, open};
#[cfg(not(target_arch = "wasm32"))]
pub(crate) use import::{insert_html, open_draft};
#[test]
fn project_roundtrip() {
    let mut doc = Document {
        embedded_fonts: vec![],
        fig_source: None,
        archive_id: 0,
        version: VERSION,
        backgrounds: vec![Default::default()],
        title: "Test".into(),
        statuses: document::statuses::defaults(),
        collections: vec![],
        variables: variables::defaults(),
        page: 0,
        pages: vec!["画布".into()],
        order: vec![0],
        layers: vec![Layer::new("组件", 0)],
        selection: vec![0],
    };
    assert!(decode(&serde_json::to_vec(&doc).unwrap()).unwrap() == doc);
    let mut grouped = doc.clone();
    let mut group = Layer::new("Group", 0);
    group.kind = 1;
    group.is_group = true;
    grouped.layers.push(group);
    grouped.layers[0].parent = Some(1);
    grouped.order = vec![1, 0];
    assert!(decode(&serde_json::to_vec(&grouped).unwrap()).unwrap() == grouped);
    grouped.layers[0].kind = 1;
    grouped.layers[1].parent = Some(0);
    assert!(decode(&serde_json::to_vec(&grouped).unwrap()).is_none());
    let mut old = serde_json::to_value(&doc).unwrap();
    old["layers"][0]["group"] = serde_json::json!(3);
    assert!(decode(&serde_json::to_vec(&old).unwrap()).is_none());
    old["layers"][0].as_object_mut().unwrap().remove("group");
    old["layers"][0].as_object_mut().unwrap().remove("is_group");
    assert!(decode(&serde_json::to_vec(&old).unwrap()).is_none());
    let mut incomplete = serde_json::to_value(&doc).unwrap();
    incomplete["backgrounds"][0]
        .as_object_mut()
        .unwrap()
        .remove("comments");
    assert!(decode(&serde_json::to_vec(&incomplete).unwrap()).is_none());
    doc.version = VERSION + 1;
    assert!(decode(&serde_json::to_vec(&doc).unwrap()).is_none());
    doc.version = VERSION;
    doc.backgrounds[0].comments.push(comments::Thread {
        point: (-32, 76),
        message: comments::Message {
            body: "检查间距".into(),
            author: "Fixture B".into(),
            time: 123,
        },
        replies: vec![comments::Message {
            body: "Updated".into(),
            author: "Fixture A".into(),
            time: 124,
        }],
        resolved: true,
    });
    assert!(decode(&serde_json::to_vec(&doc).unwrap()).unwrap() == doc);
    let scratch = tempfile::tempdir().unwrap();
    let path = scratch.path().join("sample.micron");
    assert!(!path.exists());
    doc.layers[0].style.gradient = 2;
    doc.layers[0].style.gradient_space = Some(document::GradientSpace {
        matrix: [0.6329114, 0., 0.29113925, 0., 0.6329114, 0.34810126],
        initial_angle: 0,
    });
    doc.layers[0].style.insets = Some([3, 4, 5, 6]);
    doc.layers[0].style.minimum = [14, 0];
    doc.layers[0].style.maximum = [200, 0];
    doc.layers[0].style.tracking = 2;
    doc.layers[0].style.crop_position = [10, 80];
    doc.layers[0].style.sizing = [layout::Size::Fixed, layout::Size::Hug];
    archive::prepare(&mut doc);
    write_project(&path, &doc).unwrap();
    let saved = std::fs::read(&path).unwrap();
    assert!(archive::read(io::Cursor::new(&saved)).unwrap() == doc);
    doc.layers[0].style.maximum[0] = 13;
    assert!(write_project(&path, &doc).is_err());
    assert_eq!(std::fs::read(&path).unwrap(), saved);
    doc.layers[0].style.maximum[0] = 200;
    doc.order.push(10);
    assert!(write_project(&path, &doc).is_err());
    assert_eq!(std::fs::read(&path).unwrap(), saved);
    std::fs::remove_file(path).unwrap();
    assert!(decode(&serde_json::to_vec(&doc).unwrap()).is_none());
}

#[test]
fn omit_deleted_and_remap_links() {
    let mut a = Layer::new("source", 0);
    a.target = Some(2);
    a.source = Some(2);
    a.parent = Some(2);
    a.instance = true;
    let mut target = Layer::new("target", 0);
    target.component = true;
    target.kind = 1;
    let doc = compact(Document {
        embedded_fonts: vec![],
        fig_source: None,
        archive_id: 0,
        version: VERSION,
        backgrounds: vec![Default::default()],
        title: "Test".into(),
        statuses: document::statuses::defaults(),
        collections: vec![],
        variables: variables::defaults(),
        page: 0,
        pages: vec!["test".into()],
        order: vec![2, 1],
        layers: vec![Layer::new("deleted", 0), a, target],
        selection: vec![1],
    });
    assert_eq!(doc.layers.len(), 2);
    assert_eq!(doc.layers[0].target, Some(1));
    let doc = decode(&serde_json::to_vec(&doc).unwrap()).unwrap();
    assert_eq!(doc.layers[0].source, Some(1));
    assert_eq!(doc.layers[0].parent, Some(1));
    assert_eq!(doc.order, vec![1, 0]);
    assert_eq!(doc.selection, vec![0]);
}

pub fn filename(ed: Editor, ext: &str) -> String {
    suggested_name(&ed.title.get(), ext)
}

pub fn suggested_name(title: &str, ext: &str) -> String {
    let mut clean = title.replace(|c: char| c.is_control() || r#"\/:*?"<>|"#.contains(c), "_");
    clean.truncate(clean.floor_char_boundary(160));
    let stem = clean.trim_matches(|c: char| c.is_whitespace() || c == '.');
    let base = stem
        .split('.')
        .next()
        .unwrap_or_default()
        .trim_end()
        .to_ascii_uppercase();
    let reserved = matches!(
        base.as_str(),
        "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$"
    ) || ["COM", "LPT"].iter().any(|p| {
        base.strip_prefix(p)
            .is_some_and(|s| s.len() == 1 && s.as_bytes()[0].is_ascii_digit())
    });
    match stem {
        "" => format!("Untitled.{ext}"),
        _ if reserved => format!("_{stem}.{ext}"),
        _ => format!("{stem}.{ext}"),
    }
}

#[test]
fn portable_dialog_names() {
    assert_eq!(
        suggested_name("OldRoll / Editor · 1:1", "png"),
        "OldRoll _ Editor · 1_1.png"
    );
    assert_eq!(suggested_name(" con.test. ", "pdf"), "_con.test.pdf");
    assert_eq!(suggested_name("...", "micron"), "Untitled.micron");
    assert!(suggested_name(&"图".repeat(180), "svg").len() <= 164);
}

#[cfg(test)]
mod reliability {
    use super::*;
    #[test]
    fn failed_rename_removes_temporary_file_and_retains_destination() {
        let scratch = tempfile::tempdir().unwrap();
        let root = scratch.path().join("project");
        fs::create_dir(&root).unwrap();
        let destination = root.join("project.micron");
        fs::create_dir(&destination).unwrap();
        fs::write(destination.join("existing"), b"preserve").unwrap();
        assert!(write_atomic(&destination, b"replacement").is_err());
        assert_eq!(fs::read_dir(&root).unwrap().count(), 1);
        assert_eq!(fs::read(destination.join("existing")).unwrap(), b"preserve");
    }
    #[test]
    fn blank_project_roundtrips_without_seed_data() {
        let doc = Document::blank();
        assert_eq!(doc.pages, ["Page 1"]);
        assert_eq!(doc.page, 0);
        assert!(doc.layers.is_empty() && doc.order.is_empty() && doc.selection.is_empty());
        assert!(doc.collections.is_empty() && doc.variables.is_empty());
        let mut doc = doc;
        archive::prepare(&mut doc);
        let saved = archive::encode(&doc).unwrap();
        assert!(archive::read(io::Cursor::new(saved)).unwrap() == doc);
        let layer = Layer::new("Rectangle 1", doc.page);
        assert!(!layer.component && !layer.instance && layer.source.is_none());
        assert!(layer.bindings.is_empty() && layer.library_link.is_none());
    }

    #[test]
    fn empty_and_populated_collections_roundtrip() {
        let mut doc = Document::blank();
        doc.collections = vec!["Empty".into(), "Components".into()];
        doc.variables = variables::defaults();
        for v in &mut doc.variables {
            v.collection = "Components".into()
        }
        archive::prepare(&mut doc);
        let bytes = archive::encode(&doc).unwrap();
        assert!(archive::read(io::Cursor::new(bytes)).unwrap() == doc);
        doc.collections.push("Empty".into());
        assert!(document::validate(&doc).is_err());
    }

    #[test]
    fn file_statuses_survive_archive_and_reject_broken_references() {
        let mut d = design();
        let state = document::DevelopmentStatus {
            id: 99,
            name: "验收".into(),
            color: 0xabc123,
            updated_at: 123,
            updated_by: Some("Ada".into()),
        };
        d.statuses.push(state.clone());
        d.layers[0].status_id = Some(99);
        archive::prepare(&mut d);
        let bytes = archive::encode(&d).unwrap();
        assert!(archive::read(io::Cursor::new(bytes)).unwrap() == d);
        d.statuses.push(state);
        assert!(document::validate(&d).is_err());
        d.statuses.truncate(7);
        assert!(document::validate(&d).is_err());
        assert_eq!(Document::blank().statuses.len(), 7);
    }

    fn design() -> Document {
        Document {
            embedded_fonts: vec![],
            fig_source: None,
            archive_id: 0,
            version: VERSION,
            pages: vec!["Page".into()],
            page: 0,
            title: "Draft".into(),
            statuses: document::statuses::defaults(),
            collections: vec![],
            variables: vec![],
            selection: vec![0],
            backgrounds: vec![Default::default()],
            order: vec![0],
            layers: vec![Layer::new("Row", 0)],
        }
    }
    #[test]
    fn local_slot_and_shared_vertex_geometry_roundtrip() {
        let mut doc = design();
        doc.layers[0].kind = 1;
        doc.layers[0].style.exposure = Some(document::Exposure {
            slot: true,
            slot_limit: 2,
            ..Default::default()
        });
        let mut vector = Layer::new("Network", 0);
        vector.kind = 3;
        vector.parent = Some(0);
        vector.points = vec![(0., 0.), (1., 0.), (1., 1.), (0., 1.)];
        vector.style.regions = vec![(0, 2, None), (0, 3, Some(0xabcdef))];
        vector.style.face_fills.push(([0.6, 0.2], 0x112233));
        doc.layers.push(vector);
        doc.order.push(1);
        archive::prepare(&mut doc);
        let id = doc.layers[1].archive_id;
        doc.layers[0].style.preferred_swaps.push(id);
        let saved = archive::encode(&doc).unwrap();
        assert!(archive::read(io::Cursor::new(saved)).unwrap() == doc);
    }
    #[test]
    fn overlap_and_canvas_stack_survive_portable_archive() {
        let mut doc = design();
        let row = &mut doc.layers[0];
        row.kind = 1;
        row.flow = 2;
        row.style.container = true;
        row.gap = -12;
        row.style.first_on_top = Some(true);
        row.style.lock_ratio = true;
        archive::prepare(&mut doc);
        let saved = archive::encode(&doc).unwrap();
        assert!(archive::read(io::Cursor::new(saved)).unwrap() == doc);
    }
    #[test]
    fn invalid_draft_never_overwrites_last_good_revision() {
        let scratch = tempfile::tempdir().unwrap();
        let dir = scratch.path().join("project");
        fs::create_dir(&dir).unwrap();
        let file = dir.join("draft.micron");
        let mut d = design();
        archive::prepare(&mut d);
        save_draft(&file, &d).unwrap();
        d.title = "Later".into();
        save_draft(&file, &d).unwrap();
        save_draft(&file, &d).unwrap();
        fs::write(&file, b"bad").unwrap();
        assert!(save_draft(&file, &d).is_err());
        assert_eq!(fs::read(&file).unwrap(), b"bad");
        assert_eq!(
            read_checked(&file.with_extension("previous"))
                .unwrap()
                .title,
            "Draft"
        );
        assert_eq!(
            archive::read(io::Cursor::new(br#"{"version":234}"#)).err(),
            Some("Unsupported Micron format version")
        );
    }
}
