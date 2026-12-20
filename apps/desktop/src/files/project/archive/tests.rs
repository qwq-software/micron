use super::*;
use std::{io::Cursor, sync::Arc};
#[cfg(not(target_arch = "wasm32"))]
fn sample_fig() -> Vec<u8> {
    let mut doc = Document::blank();
    for page in 0..3 {
        if page > 0 {
            doc.pages.push(format!("Page {}", page + 1));
            doc.backgrounds.push(Default::default());
        }
        let root = doc.layers.len();
        for (name, x, y, w, h) in [
            ("Frame", 0, 0, 320, 180),
            ("Left", 32, 24, 96, 72),
            ("Right", 160, 48, 128, 96),
        ] {
            let mut layer = Layer::new(name, page);
            layer.kind = if name == "Frame" { 1 } else { 2 };
            layer.parent = (layer.kind == 2).then_some(root);
            (layer.x, layer.y, layer.w, layer.h) = (x, y, w, h);
            layer.filled = true;
            layer.fill = if layer.kind == 1 { 0xffffff } else { 0xd9d9d9 };
            layer.stroke = false;
            doc.order.push(doc.layers.len());
            doc.layers.push(layer);
        }
    }
    micron_fig::export(&doc).unwrap()
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn fig_source_survives_project_reopen_and_repeated_exchange() {
    let mut bytes = sample_fig();
    for pass in 0..2 {
        let imported = micron_fig::import(&bytes).unwrap();
        assert_eq!(imported.pages.len(), 3);
        assert_eq!(imported.layers.len(), 9);
        let mut reopened = read(Cursor::new(encode(&imported).unwrap())).unwrap();
        assert!(micron_fig::export(&reopened).unwrap() == bytes);
        for page in 0..3 {
            let item = reopened
                .layers
                .iter()
                .find(|l| l.name == "Left" && l.page == page)
                .unwrap();
            let changed = pass == 1 && item.page == 0;
            assert_eq!(item.fill, if changed { 0x2375df } else { 0xd9d9d9 });
        }
        if pass == 0 {
            reopened
                .layers
                .iter_mut()
                .find(|l| l.name == "Left" && l.page == 0)
                .unwrap()
                .fill = 0x2375df;
            bytes = micron_fig::export(&reopened).unwrap();
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn generated_page_previews_and_editable_frame_pixels() {
    let mut doc = micron_fig::import(&sample_fig()).unwrap();
    for page in 0..doc.pages.len() {
        doc.page = page;
        let bytes = preview::render_preview(&doc).unwrap();
        let pix = resvg::tiny_skia::Pixmap::decode_png(&bytes).unwrap();
        assert!(pix.pixels().iter().any(|p| *p != pix.pixels()[0]));
    }
    let mut frame: Vec<_> = doc.layers.into_iter().filter(|l| l.page == 0).collect();
    assert_eq!(frame.len(), 3);
    for rgb in [[217, 217, 217, 255], [35, 117, 223, 255]] {
        let bytes = crate::export::encode(&frame, 1, "PNG", None).unwrap();
        let pix = resvg::tiny_skia::Pixmap::decode_png(&bytes).unwrap();
        assert_eq!((pix.width(), pix.height()), (320, 180));
        for (x, y, expected) in [
            (31, 24, [255; 4]),
            (32, 24, rgb),
            (127, 95, rgb),
            (128, 96, [255; 4]),
            (159, 48, [255; 4]),
            (160, 48, [217, 217, 217, 255]),
            (287, 143, [217, 217, 217, 255]),
            (288, 144, [255; 4]),
        ] {
            let pos = 4 * (y * 320 + x);
            assert_eq!(&pix.data()[pos..pos + 4], &expected, "pixel {x},{y}");
        }
        frame.iter_mut().find(|l| l.name == "Left").unwrap().fill = 0x2375df;
    }
}
#[test]
fn movie_source_and_poster_survive_project_and_export() {
    let mut doc = Document::blank();
    let mut layer = Layer::new("Movie", 0);
    let mut bitmap = document::Bitmap::load(
        &resvg::tiny_skia::Pixmap::new(4, 4)
            .unwrap()
            .encode_png()
            .unwrap(),
    )
    .unwrap();
    let bytes = include_bytes!("../../../../tests/fixtures/clip.mp4");
    bitmap.attach_video(bytes.to_vec()).unwrap();
    layer.style.bitmap = Some(bitmap);
    layer.filled = true;
    doc.layers = vec![layer; 2];
    doc.order = vec![0, 1];
    doc.layers[1].style.playback.autoplay = false;
    doc.layers[1].style.playback.looping = false;
    doc.layers[1].style.playback.sound = true;
    prepare(&mut doc);
    let restored = read(Cursor::new(encode(&doc).unwrap())).unwrap();
    assert!(doc == restored);
    let movie = |i: usize| {
        restored.layers[i]
            .style
            .bitmap
            .as_ref()
            .unwrap()
            .video
            .as_ref()
            .unwrap()
    };
    assert!(Arc::ptr_eq(movie(0), movie(1)));
    assert_eq!(movie(0).as_ref(), bytes);
    #[cfg(not(target_arch = "wasm32"))]
    {
        let copy = micron_fig::import(&micron_fig::export(&doc).unwrap()).unwrap();
        for (l, original) in copy.layers.iter().zip(&doc.layers) {
            assert_eq!(l.style.bitmap, original.style.bitmap);
            assert_eq!(l.style.playback, original.style.playback);
        }
    }
    let html =
        String::from_utf8(crate::export::encode(&doc.layers, 1, "HTML", None).unwrap()).unwrap();
    assert!(html.contains("<video ") && html.contains("data:video/mp4;base64,"));
    assert!(
        html.contains(" autoplay muted loop playsinline") && html.contains(" controls playsinline")
    );
    let svg =
        String::from_utf8(crate::export::encode(&doc.layers, 1, "SVG", None).unwrap()).unwrap();
    assert!(!svg.contains("<video ") && svg.contains("data:image/png"));
}
#[test]
fn stable_ids_survive_slot_compaction_and_rename() {
    let mut d = Document::blank();
    d.pages.push("Second".into());
    d.backgrounds.push(Default::default());
    d.layers = vec![
        Layer::new("Discard", 0),
        Layer::new("Button", 0),
        Layer::new("Next", 1),
    ];
    d.layers[2].page = 1;
    d.layers[1].component = true;
    d.layers[1].target = Some(2);
    d.order = vec![0, 1, 2];
    prepare(&mut d);
    let id = d.layers[1].archive_id;
    d.order.remove(0);
    d = compact(d);
    d.layers[0].name = "Save".into();
    let bytes = encode(&d).unwrap();
    let loaded = read(Cursor::new(bytes)).unwrap();
    assert!(loaded == d);
    assert_eq!(loaded.layers[0].archive_id, id);
    assert_eq!(loaded.layers[0].target, Some(1));
}

#[test]
#[ignore = "manual project round trip benchmark"]
fn project_io_timing() {
    let mut d = Document::blank();
    d.layers = vec![Layer::new("Product", 0); 2000];
    d.order = (0..2000).collect();
    for (i, l) in d.layers.iter_mut().enumerate() {
        l.x = (i % 50) as i32 * 20;
        l.y = (i / 50) as i32 * 20;
        l.w = 16;
        l.h = 16;
        l.filled = true;
    }
    prepare(&mut d);
    let t = std::time::Instant::now();
    let bytes = encode(&d).unwrap();
    eprintln!("zip save {:?}", t.elapsed());
    let t = std::time::Instant::now();
    let copy = read(Cursor::new(bytes)).unwrap();
    eprintln!("zip open {:?}", t.elapsed());
    assert!(copy == d);
    for kind in ["HTML", "SVG", "PNG", "PDF"] {
        let t = std::time::Instant::now();
        let out = crate::export::encode(&d.layers, 1, kind, None).unwrap();
        eprintln!("{kind} {:?}", t.elapsed());
        if kind == "HTML" {
            let t = std::time::Instant::now();
            let (page, missed) = micron_html::import::read(&out, None).unwrap();
            eprintln!("HTML open {:?}", t.elapsed());
            assert_eq!(missed, 0);
            assert_eq!(page.order, d.order);
            for (layer, original) in page.layers.iter().zip(&d.layers) {
                assert_eq!(
                    (layer.x, layer.y, layer.w, layer.h),
                    (original.x, original.y, original.w, original.h)
                );
            }
        }
        assert!(!out.is_empty());
    }
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
#[ignore = "set MICRON_PERF_FIG to a local FIG file"]
fn archive_profile_fig() {
    use std::time::Instant;
    let mut d =
        micron_fig::import(&std::fs::read(std::env::var_os("MICRON_PERF_FIG").unwrap()).unwrap())
            .unwrap();
    prepare(&mut d);
    for _ in 0..4 {
        let start = Instant::now();
        let b = encode(&d).unwrap();
        let save = start.elapsed();
        let start = Instant::now();
        let copy = read(std::io::Cursor::new(&b)).unwrap();
        let open = start.elapsed();
        assert_eq!(copy.order, d.order);
        eprintln!(
            "profile {} layers {} bytes save {:?} open {:?} fonts {} raw {}",
            d.layers.len(),
            b.len(),
            save,
            open,
            copy.embedded_fonts.len(),
            copy.embedded_fonts.iter().map(|b| b.len()).sum::<usize>()
        );
    }
}

#[test]
fn project_fonts_are_automatic_and_shared_by_versions() {
    let mut doc = Document::blank();
    let mut label = Layer::new("Label", 0);
    label.kind = 4;
    label.content = "Hello".into();
    label.set_font_name("Inter");
    label.style.font_weight = 400;
    doc.layers = vec![label.clone(), label];
    doc.order = vec![0, 1];
    prepare(&mut doc);
    let bytes = encode(&doc).unwrap();
    let reopened = read(Cursor::new(&bytes)).unwrap();
    assert_eq!(reopened.embedded_fonts.len(), 1);
    let next = encode(&reopened).unwrap();
    let archive =
        micron_project::history::carry(next, None, || Ok(vec![]), Some(Default::default()))
            .unwrap();
    let mut old = None;
    let head = micron_project::read_with_history(Cursor::new(archive), |_, _, d| {
        old = Some(d);
        Ok(())
    })
    .unwrap();
    assert!(Arc::ptr_eq(
        &head.embedded_fonts[0],
        &old.unwrap().embedded_fonts[0]
    ));
    assert_eq!(head.embedded_fonts, reopened.embedded_fonts);
}
