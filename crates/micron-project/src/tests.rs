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
    let mut shader = Layer::new("Shader", 0);
    shader.style.sheet = Some(CanvasSheet::Wgsl(
        "fn shade(uv: vec2f) -> vec4f { return vec4f(uv, 0.8, 1.0); }".into(),
    ));
    doc.layers.push(shader);
    doc.order.push(2);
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
