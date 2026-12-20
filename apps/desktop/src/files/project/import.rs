//! Native project imports always edit a personal copy, never the source file.
use super::*;
use std::io::Read;
use std::path::PathBuf;

const OPENING: &str = "Opening project…";
const EXPECTED: &str = "Drop one .micron, .fig, .svg, .html, .json or .lottie file";
const UNREADABLE: &str = "Cannot read project file";

enum Source {
    Draft(PathBuf),
    Path(PathBuf),
    Contents(String, ui::ImageData),
}

fn local_path(uri: &str) -> Result<PathBuf, &'static str> {
    let url = url::Url::parse(uri).map_err(|_| EXPECTED)?;
    if url.scheme() != "file"
        || url.host().is_some()
        || url.query().is_some()
        || url.fragment().is_some()
    {
        return Err(EXPECTED);
    }
    url.to_file_path().map_err(|_| EXPECTED)
}

fn dropped(event: &FileDropEvent) -> Result<Source, &'static str> {
    match (event.uris.as_slice(), event.files.as_slice()) {
        ([uri], []) => local_path(uri).map(Source::Path),
        ([], [file]) if file.status == ui::picker::PickedStatus::Read => {
            Ok(Source::Contents(file.name.clone(), file.data.clone()))
        }
        _ => Err(EXPECTED),
    }
}

enum Format {
    Micron,
    Fig,
    Html,
    Svg,
    Lottie,
}
fn format(path: &Path) -> Result<Format, &'static str> {
    match path
        .extension()
        .and_then(|ext| ext.to_str())
        .map(str::to_ascii_lowercase)
        .as_deref()
    {
        Some("micron") => Ok(Format::Micron),
        Some("fig") => Ok(Format::Fig),
        Some("lottie" | "json") => Ok(Format::Lottie),
        Some("svg") => Ok(Format::Svg),
        Some("html" | "htm") => Ok(Format::Html),
        _ => Err(EXPECTED),
    }
}
type Imported = (Document, usize, Option<Vec<u8>>);
fn decode_import(
    kind: Format,
    bytes: Vec<u8>,
    path: Option<&Path>,
) -> Result<Imported, &'static str> {
    match kind {
        Format::Micron => archive::read(io::Cursor::new(&bytes)).map(|d| (d, 0, Some(bytes))),
        Format::Lottie => crate::export::lottie::decode(&bytes).map(|d| (d, 0, None)),
        Format::Fig => micron_fig::import(&bytes).map(|d| (d, 0, None)),
        Format::Svg => html::read_svg(&bytes, crate::export::raster_options).map(|d| (d, 0, None)),
        Format::Html => html::read_with_fonts(&bytes, path, Some(crate::export::raster_options))
            .map(|(d, n)| (d, n, None)),
    }
}
fn read_import(path: &Path) -> Result<Imported, &'static str> {
    let kind = format(path)?;
    if !path.is_file() {
        return Err(UNREADABLE);
    }
    let limit = match kind {
        Format::Micron => return read_copy(path).map(|(d, b)| (d, 0, Some(b))),
        Format::Fig => micron_fig::LIMIT,
        Format::Lottie => crate::export::lottie::LIMIT,
        Format::Html => html::LIMIT,
        Format::Svg => html::SVG_LIMIT,
    };
    let mut bytes = Vec::new();
    fs::File::open(path)
        .and_then(|file| file.take(limit as u64 + 1).read_to_end(&mut bytes))
        .map_err(|_| UNREADABLE)?;
    decode_import(kind, bytes, Some(path))
}

fn can_drop(ed: Editor) -> bool {
    !ed.settings.open.get()
        && !ed.preview.get()
        && matches!(ed.popup.get(), "" | "Projects")
        && ed.drag.get() == Default::default()
        && ed.draft.get().is_none()
        && ed.ui.resizing.with(Option::is_none)
        && ed.ui.adjusting.with(Option::is_none)
        && ed.ui.crop.with(Option::is_none)
        && ed.editing.get().is_none()
}

// Check the offer without reading the file. Decoding starts only on release.
fn offers_project(event: &FileDragEvent) -> bool {
    matches!(event.uris.as_slice(), [uri] if event.links.is_empty()
        && local_path(uri).is_ok_and(|path| format(&path).is_ok()))
}

pub(crate) fn drop_target(shell: View, ed: Editor) -> View {
    let hovered = signal(false);
    shell
        .on_file_drag_enter(move |event: &FileDragEvent| {
            hovered.set(offers_project(event) && can_drop(ed));
        })
        .on_file_drag_leave(move || hovered.set(false))
        .on_file_drop(move |event: &FileDropEvent| {
            hovered.set(false);
            drop_file(ed, event)
        })
        .child(
            view()
                .absolute()
                .left(px(5.))
                .right(px(5.))
                .top(px(5.))
                .bottom(px(5.))
                .pointer_events(PointerEvents::None)
                .rounded(px(10.))
                .border(px(2.))
                .border_color(paint::ink(BLUE, 72))
                .bg(paint::ink(BLUE, 4))
                .transition_opacity()
                .duration(140_f32)
                .ease_out()
                .opacity(move || {
                    if hovered.get() && can_drop(ed) {
                        1_f32
                    } else {
                        0.
                    }
                }),
        )
}

fn drop_file(ed: Editor, event: &FileDropEvent) {
    if !can_drop(ed) {
        return;
    }
    if chat::files::drop_file(ed, event) {
        return;
    }
    match dropped(event) {
        #[cfg(not(target_arch = "wasm32"))]
        Ok(Source::Path(path))
            if ed.project_open.get()
                && path.extension().and_then(|s| s.to_str()).is_some_and(|s| {
                    matches!(s.to_ascii_lowercase().as_str(), "mp4" | "mov" | "webm")
                }) =>
        {
            media::place_path(ed, path, None, None)
        }
        Ok(source) => start(ed, source, false),
        Err(reason) => ed.popup.set(reason),
    }
}

pub fn open(ed: Editor) {
    pick(ed, false)
}

pub(crate) fn insert_html(ed: Editor) {
    pick(ed, true)
}

fn pick(ed: Editor, insert: bool) {
    ed.spawn(async move {
        let filter = if insert {
            FileFilter::new("HTML", ["html", "htm"])
        } else {
            FileFilter::new(
                "Micron / FIG / SVG / HTML / Lottie",
                ["micron", "fig", "svg", "html", "htm", "lottie", "json"],
            )
        };
        let dialog = OpenDialog::files().filter(filter);
        match pick_paths(dialog).await {
            Ok(Some(paths)) => {
                if let Some(path) = paths.into_iter().next() {
                    if insert && !matches!(format(&path), Ok(Format::Html)) {
                        ed.notify(EXPECTED);
                        return;
                    }
                    start(ed, Source::Path(path), insert)
                }
            }
            Ok(None) => (),
            Err(_) => ed.popup.set("Open dialog unavailable"),
        }
    });
}

pub(crate) fn open_draft(ed: Editor, path: PathBuf) {
    start(ed, Source::Draft(path), false)
}
fn start(ed: Editor, source: Source, insert: bool) {
    // A workspace card reopens its existing file. External drops always
    // publish a separate copy, even when the source has a .micron extension.
    let draft = match &source {
        Source::Draft(path) => Some(path.clone()),
        _ => None,
    };
    let importing = draft.is_none() && !insert;
    let destination = (ed.archive_id.get(), ed.page.get());
    let home = ed.popup.get() == "Projects" || !ed.project_open.get();
    // A canceled decode can finish after a second drop has reopened the same popup.
    let generation = ed.import_generation.get() + 1;
    ed.import_generation.set(generation);
    ed.import_phase.set("Loading…");
    ed.import_pulse.set(0.);
    ed.popup.set(OPENING);
    ed.spawn(async move {
        let started = std::time::Instant::now();
        let current = || ed.popup.get() == OPENING && ed.import_generation.get() == generation;
        let (tx, rx) = std::sync::mpsc::channel();
        let job = std::thread::spawn(move || {
            let (mut doc, missed, mut original) = source.read()?;
            if importing {
                archive::prepare(&mut doc);
                if original.is_none() {
                    tx.send("Saving…").map_err(|_| UNREADABLE)?;
                    original =
                        Some(archive::encode(&doc).map_err(|_| "Could not save local draft")?);
                }
            }
            let baseline = (!insert).then(|| {
                let mut snapshot = doc.clone();
                snapshot.page = 0;
                snapshot.selection.clear();
                snapshot
            });
            Ok(((doc, missed, original), baseline))
        });
        while current() && !job.is_finished() {
            if let Ok(phase) = rx.try_recv() {
                ed.import_phase.set(phase);
            }
            let angle = started.elapsed().as_secs_f32() * std::f32::consts::TAU / 1.15;
            ed.import_pulse.set(0.5 - 0.5 * angle.cos());
            timer(std::time::Duration::from_millis(16)).await;
        }
        if !current() {
            return;
        }
        match job.join().unwrap_or(Err(UNREADABLE)) {
            Ok(((doc, missed, _), None)) => {
                ed.popup.set("");
                if destination != (ed.archive_id.get(), ed.page.get())
                    || ed.tool.get() != toolbar::CODE
                {
                    return;
                }
                match place_html(ed, doc) {
                    Err(reason) => ed.notify(reason),
                    Ok(()) => {
                        ed.choose(0);
                        if missed > 0 {
                            ed.popup.set("Imported with missing HTML resources");
                        }
                    }
                }
            }
            Ok((doc, Some(baseline))) => {
                if started.elapsed().as_millis() > 250 {
                    ed.import_phase.set("Rendering canvas…");
                    timer(std::time::Duration::from_millis(32)).await;
                }
                // Publish only after the final cancellation check, including during encoding.
                if current() {
                    if let Some(path) = draft {
                        workspace::load_prepared(ed, doc.0, Some(path), Some(baseline));
                    } else {
                        if !home {
                            ed.import_phase.set("Saving…");
                            if !save_before_navigation(ed).await || !current() {
                                return;
                            }
                        }
                        finish(ed, doc, baseline);
                    }
                }
            }
            Err(reason) => ed.popup.set(reason),
        }
    });
}

// Keep the original project, clipboard and selection history. The normal paste
// transaction remaps nested parent IDs and commits the import as one undo step.
fn place_html(ed: Editor, mut doc: Document) -> Result<(), &'static str> {
    archive::prepare(&mut doc);
    let mut layers = Vec::with_capacity(doc.order.len());
    let mut source = doc.layers.into_iter().map(Some).collect::<Vec<_>>();
    for id in doc.order {
        let layer = source
            .get_mut(id)
            .and_then(Option::take)
            .ok_or(UNREADABLE)?;
        layers.push((id, layer));
    }
    let root = layers
        .iter()
        .find(|(_, l)| l.parent.is_none())
        .ok_or(UNREADABLE)?;
    let (cx, cy) = ed.camera.get();
    let pos = (
        cx.round() as i32 - root.1.w / 2,
        cy.round() as i32 - root.1.h / 2,
    );
    ed.commit_copies(layers, (0, 0), Some(pos), false, None, None)
}

#[test]
fn code_html_insertion_is_one_undo_step() {
    let runtime = ui::element::Runtime::default();
    let _guard = runtime.enter();
    let (owner, ()) = ui::element::create_root(|| {
        let ed = Editor::new(None);
        let before = ed.snapshot();
        let (doc, _, _) = decode_import(
            Format::Html,
            b"<main><div>Spec example</div></main>".to_vec(),
            None,
        )
        .unwrap();
        place_html(ed, doc).unwrap();
        assert!(ed.order.with(Vec::len) > before.order.len());
        assert_eq!(ed.past.with(Vec::len), 1);
        ed.history(false);
        assert!(ed.snapshot() == before);
    });
    owner.dispose();
}

impl Source {
    fn read(self) -> Result<Imported, &'static str> {
        match self {
            Self::Draft(path) => read_checked(&path).map(|d| (d, 0, None)),
            Self::Path(path) => read_import(&path),
            Self::Contents(name, data) => {
                decode_import(format(Path::new(&name))?, data.as_ref().to_vec(), None)
            }
        }
    }
}

fn finish(ed: Editor, (doc, missed, original): Imported, baseline: Document) {
    let Some(dir) = workspace::root(ed) else {
        ed.popup.set("Home folder unavailable");
        return;
    };
    match workspace::save_import(&dir, &doc, original.as_deref()) {
        Ok(path) => {
            workspace::load_prepared(ed, doc, Some(path), Some(baseline));
            if missed > 0 {
                ed.popup.set("Imported with missing HTML resources")
            }
        }
        Err(_) => ed.popup.set("Could not save local draft"),
    }
}

#[test]
fn malformed_fig_is_never_opened_as_micron() {
    let scratch = tempfile::tempdir().unwrap();
    let path = scratch.path().join("sample.FIG");
    let mut f = fs::File::create_new(&path).unwrap();
    serde_json::to_writer(&mut f, &Document::blank()).unwrap();
    drop(f);
    let result = read_import(&path);
    fs::remove_file(path).unwrap();
    assert_eq!(result.err(), Some("Invalid FIG archive"));
}

#[test]
fn drop_decodes_local_paths_and_edits_only_the_personal_copy() {
    let scratch = tempfile::tempdir().unwrap();
    let dir = scratch.path().join("project");
    fs::create_dir(&dir).unwrap();
    let path = dir.join("设计 #1 %.MICRON");
    let mut original = Document::blank();
    original.title = "Imported".into();
    write_project(&path, &original).unwrap();
    let mut event = FileDropEvent::default();
    event
        .uris
        .push(url::Url::from_file_path(&path).unwrap().into());
    let (mut doc, _, original_bytes) = dropped(&event).unwrap().read().unwrap();
    let personal = dir.join("personal");
    let copy = workspace::save_import(&personal, &doc, original_bytes.as_deref()).unwrap();
    assert_eq!(copy.parent(), Some(personal.as_path()));
    assert_eq!(copy.extension().unwrap(), "micron");
    assert_eq!(read_checked(&copy).unwrap().title, original.title);
    doc.title = "Edited".into();
    save_draft(&copy, &doc).unwrap();
    assert_eq!(read_checked(&path).unwrap().title, original.title);
    assert_eq!(read_checked(&copy).unwrap().title, "Edited");
    assert!(workspace::save_import(&path, &doc, None).is_err());
}

#[test]
fn rejects_remote_ambiguous_or_unsupported_drops() {
    let mut event = FileDropEvent::default();
    for uri in [
        "https://example.invalid/x.micron",
        "file://example.invalid/x.fig",
        "file:///C:/test.micron?query",
    ] {
        event.uris = vec![uri.into()];
        assert!(dropped(&event).is_err());
    }
    event.uris = vec!["file:///C:/a.fig".into(), "file:///C:/b.fig".into()];
    assert!(dropped(&event).is_err());
    let data = ui::ImageData::new(archive::encode(&Document::blank()).unwrap());
    assert!(
        Source::Contents("test.micron".into(), data.clone())
            .read()
            .is_ok()
    );
    assert_eq!(
        Source::Contents("test.txt".into(), data).read().err(),
        Some(EXPECTED)
    );
}

#[test]
fn svg_project_and_inline_text_remain_editable() {
    let source=br##"<svg xmlns="http://www.w3.org/2000/svg" width="220" height="60"><text x="110" y="35" text-anchor="middle" font-family="Inter" font-size="20" letter-spacing="2" fill="#123456">Hello <tspan font-weight="700" fill="#ff0000">World</tspan></text></svg>"##;
    for kind in [format(Path::new("sample.SVG")).unwrap(), Format::Html] {
        let (doc, missing, raw) = decode_import(kind, source.to_vec(), None).unwrap();
        assert_eq!(missing, 0);
        assert!(raw.is_none());
        let page = crate::export::encode(&doc.layers, 1, "HTML", None).unwrap();
        let reopened = html::read(&page, None).unwrap().0;
        for d in [&doc, &reopened] {
            let l = d.layers.iter().find(|l| l.kind == 4).unwrap();
            assert_eq!(l.content, "Hello World");
            assert_eq!(
                (l.fill, l.font_size, l.style.tracking, l.style.text_align[0]),
                (0x123456, 20, 2, 1)
            );
            let run = l.style.runs.last().unwrap();
            assert_eq!(
                (&l.content[run.start..run.end], run.weight, run.color),
                ("World", 700, 0xff0000)
            );
        }
    }
    assert!(decode_import(Format::Svg, b"<html/>".to_vec(), None).is_err());
}

#[test]
fn svg_import_gradient_pixels_follow_vertical_axis_and_middle_stop() {
    let doc = html::read_svg(
        br##"<svg xmlns="http://www.w3.org/2000/svg" width="100" height="80">
        <defs><linearGradient id="g" x2="0" y2="1">
        <stop stop-color="#ff0000"/><stop offset=".5" stop-color="#00ff00"/>
        <stop offset="1" stop-color="#0000ff"/></linearGradient></defs>
        <rect width="100" height="80" fill="url(#g)"/></svg>"##,
        crate::export::raster_options,
    )
    .unwrap();
    assert_eq!(doc.layers[1].style.gradient, 1);
    let png = crate::export::encode(&doc.layers, 1, "PNG", None).unwrap();
    let rgb = image::load_from_memory(&png).unwrap().to_rgb8();
    assert_eq!(rgb.dimensions(), (100, 80));
    for x in [10, 90] {
        for (channel, y) in [1, 40, 78].into_iter().enumerate() {
            assert!(rgb.get_pixel(x, y)[channel] > 235);
        }
    }
}

#[test]
fn fig_save_as_deduplicates_images_and_preserves_last_copy_on_failure() {
    let scratch = tempfile::tempdir().unwrap();
    let path = scratch.path().join("sample.FIG");
    let mut doc = Document::blank();
    let mut l = crate::document::Layer::new("Photo", 0);
    let pixels = resvg::tiny_skia::Pixmap::new(4, 5)
        .unwrap()
        .encode_png()
        .unwrap();
    l.style.bitmap = Some(crate::document::Bitmap::load(&pixels).unwrap());
    l.style.image_mode = 1;
    doc.layers = vec![l.clone(), l];
    doc.order = vec![0, 1];
    save_as(&path, &doc, None).unwrap();
    let (reopened, _, _) = read_import(&path).unwrap();
    let photo = |i: usize| reopened.layers[i].style.bitmap.as_ref().unwrap();
    assert_eq!((photo(0).w, photo(0).h), (4, 5));
    assert_eq!(reopened.layers[0].style.image_mode, 1);
    assert!(std::sync::Arc::ptr_eq(&photo(0).pixels, &photo(1).pixels));
    let original = fs::read(&path).unwrap();
    doc.layers[0].style.image_mode = 2;
    assert!(save_as(&path, &doc, None).is_err());
    assert_eq!(fs::read(&path).unwrap(), original);
    fs::remove_file(path).unwrap();
}

#[test]
fn drag_highlight_only_accepts_one_local_project() {
    let mut event = FileDragEvent::default();
    for name in [
        "Design%201.FIG",
        "demo.micron",
        "icon.svg",
        "page.html",
        "page.htm",
        "motion.json",
        "clip.LOTTIE",
    ] {
        event.uris = vec![format!("file:///C:/tmp/{name}")];
        assert!(offers_project(&event));
    }
    event.uris.push("file:///tmp/b.fig".into());
    assert!(!offers_project(&event));
    for uri in [
        "file:///tmp/attachment.png",
        "https://example.org/demo.fig",
        "file:///tmp/demo.fig?x",
    ] {
        event.uris = vec![uri.into()];
        assert!(!offers_project(&event));
    }
}
