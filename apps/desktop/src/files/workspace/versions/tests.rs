use super::*;

#[test]
fn manual_versions_survive_reopen_and_reject_corruption() {
    let scratch = tempfile::tempdir().unwrap();
    let dir = scratch.path().join("project");
    let store = Store(dir.clone(), None);
    assert!(store.list().unwrap().is_empty());
    assert!(!dir.exists());
    let mut doc = Document::blank();
    doc.title = "First".into();
    store.append(&doc).unwrap();
    let original = fs::read(dir.join("1.micron")).unwrap();
    doc.title = "Later".into();
    let reopened = Store(dir.clone(), None);
    reopened.append(&doc).unwrap();
    assert_eq!(reopened.list().unwrap(), [2, 1]);
    assert_eq!(reopened.read(1).unwrap().title, "First");
    assert_eq!(reopened.read(2).unwrap().title, "Later");
    fs::write(dir.join("2.micron"), b"incomplete").unwrap();
    assert!(reopened.read(2).is_none());
    reopened.append(&doc).unwrap();
    assert_eq!(store.list().unwrap(), [3, 2, 1]);
    assert_eq!(fs::read(dir.join("1.micron")).unwrap(), original);
}
#[test]
fn standalone_copy_keeps_manual_history_and_shares_images() {
    use project::{archive::history, read_checked, save_copy, save_draft};
    let scratch = tempfile::tempdir().unwrap();
    let root = scratch.path().join("project");
    let src = root.join("source");
    let dest = root.join("isolated");
    fs::create_dir_all(&src).unwrap();
    fs::create_dir(&dest).unwrap();
    let draft = src.join("work.micron");
    let copy = dest.join("design.micron");
    let store = Store(src.join("external"), Some(draft.clone()));
    let mut doc = Document::blank();
    let mut image = Layer::new("Photo", 0);
    let mut pix = resvg::tiny_skia::Pixmap::new(6, 6).unwrap();
    pix.fill(resvg::tiny_skia::Color::from_rgba8(240, 10, 10, 255));
    image.style.bitmap = Some(document::Bitmap::load(&pix.encode_png().unwrap()).unwrap());
    doc.layers.push(image);
    doc.order.push(0);
    doc.title = "First".into();
    doc.backgrounds[0].comments.push(document::Thread {
        point: (10, 20),
        message: document::Message {
            author: "Ada".into(),
            time: 1234,
            body: "Review".into(),
        },
        resolved: false,
        replies: vec![],
    });
    save_draft(&draft, &doc).unwrap();
    store
        .append_entry(
            &doc,
            Entry {
                time: 1234,
                author: "Ada".into(),
                automatic: true,
                ..Default::default()
            },
        )
        .unwrap();
    doc.title = "Second".into();
    store.append(&doc).unwrap();
    doc.title = "Current".into();
    save_draft(&draft, &doc).unwrap();
    save_copy(&copy, &doc, Some(&store)).unwrap();
    assert_eq!(
        read_checked(&copy).unwrap().backgrounds[0].comments,
        doc.backgrounds[0].comments
    );
    assert!(!store.0.exists());
    fs::remove_dir_all(src).unwrap();
    assert_eq!(fs::read_dir(&dest).unwrap().count(), 1);
    let reopened = Store(dest.join("empty"), Some(copy.clone()));
    assert_eq!(reopened.list().unwrap(), [2, 1]);
    let entries = reopened.timeline().unwrap();
    assert!(entries[1].1.automatic && !entries[0].1.automatic);
    assert_eq!(entries[1].1.time, 1234);
    assert_eq!(entries[1].1.author, "Ada");
    reopened
        .annotate(1, &entries[1].1, " Launch ".into(), "Reviewed".into())
        .unwrap();
    assert!(
        reopened
            .annotate(1, &entries[1].1, "Stale".into(), String::new())
            .is_err()
    );
    let updated = reopened.timeline().unwrap();
    assert_eq!(updated[1].1.title, "Launch");
    assert_eq!(updated[1].1.description, "Reviewed");
    assert!(updated[1].1.automatic);
    assert_eq!(updated[1].1.time, 1234);
    use base64::Engine;
    let (current, rows) = history::browser_import(&fs::read(&copy).unwrap()).unwrap();
    assert_eq!(current.title, "Current");
    assert_eq!(rows.len(), 4);
    assert_eq!(rows[0].0, "1.json");
    assert_eq!(
        serde_json::from_str::<Entry>(&rows[0].1)
            .unwrap()
            .description,
        "Reviewed"
    );
    let data = base64::engine::general_purpose::STANDARD
        .decode(&rows[1].1)
        .unwrap();
    let first = project::archive::read(std::io::Cursor::new(data)).unwrap();
    assert_eq!(first.title, "First");
    assert!(first.layers[0].style.bitmap.is_some());
    assert_eq!(read_checked(&copy).unwrap().title, "Current");
    assert_eq!(reopened.read(2).unwrap().title, "Second");
    let archive = zip::ZipArchive::new(fs::File::open(&copy).unwrap()).unwrap();
    assert_eq!(
        archive
            .file_names()
            .filter(|s| s.starts_with("assets/"))
            .count(),
        1
    );
    assert!(!archive.file_names().any(|s| s.contains("/versions/")));
    drop(archive);
    save_draft(&copy, &Document::blank()).unwrap();
    let first = reopened.read(1).unwrap();
    assert!(first.layers[0].style.bitmap.is_some());
    save_draft(&copy, &first).unwrap();
    assert_eq!(read_checked(&copy).unwrap().title, "First");
    assert_eq!(history::list(&copy).unwrap(), [1, 2]);
    reopened.append(&first).unwrap();
    assert_eq!(reopened.list().unwrap(), [3, 2, 1]);
    let mut bad = fs::read(&copy).unwrap();
    let mut archive = zip::ZipArchive::new(std::io::Cursor::new(&bad)).unwrap();
    let pos = archive
        .by_name("versions/1/document.json")
        .unwrap()
        .data_start() as usize;
    drop(archive);
    bad[pos] ^= 0xff;
    fs::write(&copy, &bad).unwrap();
    assert!(read_checked(&copy).is_err());
    assert!(save_draft(&copy, &first).is_err());
    assert_eq!(fs::read(&copy).unwrap(), bad);
}
#[test]
fn draft_save_absorbs_old_snapshots_without_renumbering() {
    let scratch = tempfile::tempdir().unwrap();
    let dir = scratch.path().join("project");
    let draft = dir.join("work.micron");
    let store = Store::local(&draft).unwrap();
    fs::create_dir_all(&store.0).unwrap();
    let mut doc = Document::blank();
    doc.title = "Before".into();
    project::write_project(&store.0.join("7.micron"), &doc).unwrap();
    project::write_project(&draft, &doc).unwrap();
    doc.title = "Now".into();
    project::save_draft(&draft, &doc).unwrap();
    fs::remove_dir_all(&store.0).unwrap();
    assert_eq!(store.read(7).unwrap().title, "Before");
    assert_eq!(project::read_checked(&draft).unwrap().title, "Now");
    store.append(&doc).unwrap();
    assert_eq!(store.list().unwrap(), [8, 7]);
}

#[test]
fn local_copy_includes_autosave_labels_and_manual_names() {
    let scratch = tempfile::tempdir().unwrap();
    let dir = scratch.path().join("project");
    let store = Store(dir.clone(), None);
    let mut doc = Document::blank();
    doc.title = "Before".into();
    store
        .append_entry(
            &doc,
            Entry {
                time: 41,
                automatic: true,
                author: "Lin".into(),
                ..Default::default()
            },
        )
        .unwrap();
    doc.title = "After".into();
    store
        .append_entry(
            &doc,
            Entry {
                time: 42,
                title: "Review".into(),
                ..Default::default()
            },
        )
        .unwrap();
    let copy = dir.join("copy.micron");
    project::save_copy(&copy, &doc, Some(&store)).unwrap();
    let saved = Store::local(&copy).unwrap();
    let entries = saved.timeline().unwrap();
    assert_eq!(entries[0].1.title, "Review");
    assert!(entries[1].1.automatic);
    assert_eq!(entries[1].1.author, "Lin");
    assert_eq!(saved.read(1).unwrap().title, "Before");
}

#[test]
fn restore_keeps_unsaved_work_and_restored_state_on_disk() {
    let scratch = tempfile::tempdir().unwrap();
    let dir = scratch.path().join("project");
    fs::create_dir_all(&dir).unwrap();
    let path = dir.join("design.micron");
    let store = Store::local(&path).unwrap();
    let mut doc = Document::blank();
    doc.title = "Initial".into();
    project::save_draft(&path, &doc).unwrap();
    store.append(&doc).unwrap();
    let mut dirty = doc.clone();
    dirty.title = "Not yet saved".into();
    store
        .restore_pair(&dirty, &doc, [Entry::default(), Entry::default()])
        .unwrap();
    let reopened = Store::local(&path).unwrap();
    assert_eq!(reopened.list().unwrap(), [3, 2, 1]);
    assert_eq!(reopened.read(2).unwrap().title, "Not yet saved");
    assert_eq!(reopened.read(3).unwrap().title, "Initial");
    assert_eq!(project::read_checked(&path).unwrap().title, "Initial");
}
