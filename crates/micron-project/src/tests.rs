use super::*;
pub(super) fn preview(_: &Document) -> io::Result<Vec<u8>> {
    let mut bytes = Cursor::new(Vec::new());
    image::RgbaImage::from_pixel(6, 6, image::Rgba([240, 10, 10, 255]))
        .write_to(&mut bytes, image::ImageFormat::Png)
        .unwrap();
    Ok(bytes.into_inner())
}
#[test]
fn canvas_sheets_preserve_source_and_separate_annotations() {
    use document::CanvasSheet;
    let mut doc = Document::blank();
    doc.layers = vec![Layer::new("Demo", 0), Layer::new("Notes", 0)];
    doc.order = vec![0, 1];
    doc.layers[0].style.sheet = Some(CanvasSheet::Code("<button>OK</button>".into()));
    doc.layers[1].style.sheet = Some(CanvasSheet::Spec("# Title\n正文".into()));
    doc.layers[1].style.annotation = "Review".into();
    prepare(&mut doc);
    let restored = read(Cursor::new(Encoder::new(preview).encode(&doc).unwrap())).unwrap();
    assert!(doc == restored);
}

#[test]
fn history_edits_keep_snapshot_and_reject_stale_or_unreadable_metadata() {
    use history::{Entry, annotated, carry};
    let mut doc = Document::blank();
    prepare(&mut doc);
    let bytes = Encoder::new(preview).encode(&doc).unwrap();
    let original = Entry::default();
    let saved = carry(bytes, None, || Ok(vec![]), Some(original.clone())).unwrap();
    let mut renamed = Entry {
        title: "Review".into(),
        ..original.clone()
    };
    let edited = annotated(&saved, 1, &original, renamed.clone())
        .unwrap()
        .unwrap();
    assert!(annotated(&edited, 1, &original, renamed.clone()).is_err());
    let mut seen = vec![];
    let current = read_with_history(Cursor::new(&edited), |id, entry, snapshot| {
        assert!(snapshot == doc);
        seen.push((id, entry.title));
        Ok(())
    })
    .unwrap();
    assert!(current == doc);
    assert_eq!(seen, [(1, "Review".to_owned())]);
    let expected = renamed.clone();
    renamed.title = "X".repeat(513);
    assert!(annotated(&edited, 1, &expected, renamed).is_err());
}

#[test]
fn reads_deflated_v2_and_upgrades_to_kiwi() {
    let mut d = Document::blank();
    d.layers = vec![Layer::new("X", 0), Layer::new("Y", 0)];
    d.order = vec![1, 0];
    d.selection = vec![1];
    prepare(&mut d);
    let encoder = Encoder::new(preview);
    let mut src = ZipArchive::new(Cursor::new(encoder.encode(&d).unwrap())).unwrap();
    let mut out = Writer::new(Cursor::new(Vec::new()));
    let ids: Vec<_> = d
        .layers
        .iter()
        .map(|l| format!("node_{:016x}", l.archive_id))
        .collect();
    for i in 0..src.len() {
        let mut file = src.by_index(i).unwrap();
        if file.name() == "tree.kiwi" {
            continue;
        }
        out.start_file(
            file.name(),
            SimpleFileOptions::default().compression_method(CompressionMethod::Deflated),
        )
        .unwrap();
        match file.name() {
            "manifest.json" => {
                let mut m: Manifest = serde_json::from_reader(file).unwrap();
                m.version = 2;
                serde_json::to_writer(&mut out, &m).unwrap();
            }
            "document.json" => {
                let mut index: Index = serde_json::from_reader(file).unwrap();
                index.nodes = ids.clone();
                index.order = vec![ids[1].clone(), ids[0].clone()];
                index.selection = vec![ids[1].clone()];
                serde_json::to_writer(&mut out, &index).unwrap();
            }
            _ => {
                io::copy(&mut file, &mut out).unwrap();
            }
        }
    }
    let legacy = read(Cursor::new(out.finish().unwrap().into_inner())).unwrap();
    assert!(legacy == d);
    assert!(read(Cursor::new(encoder.encode(&legacy).unwrap())).unwrap() == d);
}
