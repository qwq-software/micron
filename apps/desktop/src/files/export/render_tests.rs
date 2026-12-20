use super::*;
#[test]
fn page_background_is_optional() {
    let layers = [Layer::new("Logo", 0)];
    let bg = editor::Background {
        color: 0x123456,
        opacity: 70,
        ..Default::default()
    };
    let mut ellipse = Layer::new("Ellipse", 0);
    ellipse.kind = 7;
    ellipse.component = false;
    ellipse.w = 100;
    ellipse.h = 100;
    ellipse.filled = true;
    let corner_alpha = |background| {
        let bytes = encode(std::slice::from_ref(&ellipse), 1, "PNG", background).unwrap();
        tiny_skia::Pixmap::decode_png(&bytes)
            .unwrap()
            .pixel(1, 1)
            .unwrap()
            .alpha()
    };
    assert!((178..=179).contains(&corner_alpha(Some(bg.clone()))));
    assert_eq!(corner_alpha(None), 0);
    let (xml, _, _) = document(&layers, 1, Some(bg)).unwrap();
    assert!(xml.contains(r##"fill="#123456" opacity="0.7""##));
    assert!(!document(&layers, 1, None).unwrap().0.contains("#123456"));
}

#[test]
fn bitmap_survives_raster_export() {
    let mut pixels = tiny_skia::Pixmap::new(2, 2).unwrap();
    pixels.fill(tiny_skia::Color::from_rgba8(21, 84, 173, 255));
    let mut l = Layer::new("Photo", 0);
    l.style.bitmap = Some(media::Bitmap::load(&pixels.encode_png().unwrap()).unwrap());
    l.w = 2;
    l.h = 2;
    l.filled = true;
    l.component = false;
    let png = encode(&[l], 1, "PNG", None).unwrap();
    assert_eq!(
        &tiny_skia::Pixmap::decode_png(&png).unwrap().data()[..4],
        &[21, 84, 173, 255]
    );
}

#[test]
fn gradient_fade_survives_rasterization() {
    let mut l = Layer::new("Fade", 0);
    l.w = 100;
    l.h = 20;
    l.style.gradient = 1;
    l.style.stop_alpha = vec![0, 100];
    l.style.alpha = 60;
    let pixels = image::load_from_memory(&encode(&[l], 1, "PNG", None).unwrap())
        .unwrap()
        .to_rgba8();
    assert!(pixels.get_pixel(0, 10)[3] < 4);
    assert!((149..=155).contains(&pixels.get_pixel(99, 10)[3]));
}
#[test]
fn fig_cobalt_highlight_is_above_and_left_of_center() {
    let mut l = Layer::new("Cobalt", 0);
    l.w = 82;
    l.h = 82;
    l.fill = 0xf0f4ff;
    l.style.gradient = 2;
    l.style.gradient_space = Some(document::GradientSpace {
        matrix: [0.6329114, 0., 0.29113925, 0., 0.6329114, 0.34810126],
        initial_angle: 0,
    });
    l.style.stops = vec![(29, 0x316cce), (66, 0x316cce)];
    l.style.end_color = 0x151922;
    let png = encode(&[l], 1, "PNG", None).unwrap();
    let image = image::load_from_memory(&png).unwrap().to_rgb8();
    assert!(image.get_pixel(27, 19)[0] > 225);
    assert!(image.get_pixel(41, 41)[0] < 60);
    assert!(image.get_pixel(65, 70)[2] < 70);
}

#[test]
fn gradient_pixels_and_svg_stops() {
    let mut l = Layer::new("Gradient", 0);
    l.w = 100;
    l.h = 100;
    l.fill = 0xff0000;
    l.style.end_color = 0x0000ff;
    for mode in [1, 2] {
        l.style.gradient = mode;
        let svg = encode(&[l.clone()], 1, "SVG", None).unwrap();
        assert!(String::from_utf8(svg).unwrap().contains(if mode == 1 {
            "linearGradient"
        } else {
            "radialGradient"
        }));
        let png = encode(&[l.clone()], 1, "PNG", None).unwrap();
        let image = image::load_from_memory(&png).unwrap().to_rgb8();
        assert!(image.get_pixel(if mode == 1 { 0 } else { 50 }, 50)[0] > 230);
        assert!(image.get_pixel(99, 99)[2] > 230);
    }
}

#[test]
fn clipped_children_do_not_enlarge_frame_export() {
    let mut f = Layer::new("Frame", 0);
    f.kind = 1;
    f.w = 100;
    f.h = 100;
    let mut c = f.clone();
    c.parent = Some(0);
    c.x += 70;
    c.kind = 2;
    let (xml, w, _) = document(&[f.clone(), c.clone()], 1, None).unwrap();
    assert_eq!(w, 100);
    assert!(xml.contains("clip-path="));
    f.clip = false;
    assert_eq!(document(&[f, c], 1, None).unwrap().1, 170);
}

#[test]
fn shadow_pixels_obey_frame_and_mute() {
    let mut l = Layer::new("Shadow", 0);
    l.x = 0;
    l.y = 0;
    l.w = 20;
    l.h = 20;
    l.shadow = true;
    l.style.tint = 0xff0000;
    l.style.offset_x = 8;
    l.style.offset_y = 0;
    l.style.strength = 100;
    let png = |layers: &[Layer]| {
        tiny_skia::Pixmap::decode_png(&encode(layers, 1, "PNG", None).unwrap()).unwrap()
    };
    let pixels = png(&[l.clone()]);
    let red = pixels.pixel(23, 10).unwrap();
    assert!(red.red() > 180 && red.green() == 0);
    let mut frame = l.clone();
    frame.shadow = false;
    frame.w = 24;
    frame.kind = 1;
    l.parent = Some(0);
    let clipped = png(&[frame, l.clone()]);
    assert_eq!(clipped.width(), 24);
    assert!(clipped.pixel(23, 10).unwrap().green() < 100);
    l.parent = None;
    l.style.muted = true;
    assert_eq!(png(&[l.clone()]).width(), 20);
    l.style.muted = false;
    l.style.effect = 0;
    let inner = png(&[l]);
    assert_eq!(inner.width(), 20);
    assert!(inner.pixel(2, 10).unwrap().green() < 60);
    assert!(inner.pixel(16, 10).unwrap().green() > 200);
}

#[test]
fn fit_leaves_transparent_bands_and_crop_moves_source() {
    let mut pixels = tiny_skia::Pixmap::new(40, 20).unwrap();
    for row in pixels.data_mut().as_chunks_mut::<160>().0 {
        for (i, px) in row.as_chunks_mut::<4>().0.iter_mut().enumerate() {
            px.copy_from_slice(if i < 20 {
                &[255, 0, 0, 255]
            } else {
                &[0, 0, 255, 255]
            });
        }
    }
    let mut l = Layer::new("Photo", 0);
    l.style.bitmap = Some(media::Bitmap::load(&pixels.encode_png().unwrap()).unwrap());
    l.w = 20;
    l.h = 20;
    let png = |l: &Layer| {
        tiny_skia::Pixmap::decode_png(&encode(std::slice::from_ref(l), 1, "PNG", None).unwrap())
            .unwrap()
    };
    l.style.image_mode = 1;
    assert_eq!(png(&l).pixel(6, 2).unwrap().alpha(), 0);
    l.style.image_mode = 2;
    l.style.crop_position[0] = 0;
    assert_eq!(png(&l).pixel(14, 2).unwrap().red(), 255);
    l.style.crop_position[0] = 100;
    assert_eq!(png(&l).pixel(6, 2).unwrap().blue(), 255);
}

#[test]
fn native_shape_alignment_and_transparency() {
    for kind in [1, 2, 7, 11, 12, 13] {
        let mut l = drawing::new_layer(kind, "Fixture", 0);
        drawing::default_polygon(&mut l);
        l.stroke = true;
        l.style.weight = 8;
        l.style.alpha = 40;
        l.style.stroke_alpha = 80;
        for position in 0..3 {
            l.style.stroke_position = position;
            for scale in [1, 2] {
                let png = encode(std::slice::from_ref(&l), scale, "PNG", None).unwrap();
                let pix = tiny_skia::Pixmap::decode_png(&png).unwrap();
                assert_eq!(
                    pix.width(),
                    ((100 + 16 * position / 2) * scale) as u32,
                    "kind {kind}"
                );
                let alpha = |x, y| pix.pixel(x, y).unwrap().alpha();
                let center = pix.width() / 2;
                assert!((101..=103).contains(&alpha(center, center)));
                if kind == 7 || kind == 2 || kind == 1 {
                    assert!(alpha(2 * scale as u32, center) >= 200, "{kind} {position}");
                    assert!(
                        (101..=103).contains(&alpha(11 * scale as u32, center)),
                        "{kind} {position}"
                    );
                }
            }
        }
    }
}

#[test]
fn native_shape_stroke_defaults() {
    for kind in [3, 10, 15] {
        let l = drawing::new_layer(kind, "Stroke", 0);
        assert_eq!(l.style.stroke_position, 1);
        assert!(l.stroke && !l.filled);
    }
    for kind in [1, 2, 7, 11, 12, 13] {
        let mut l = drawing::new_layer(kind, "Closed", 0);
        drawing::default_polygon(&mut l);
        assert_eq!(l.style.stroke_position, 0);
        assert!(l.closed_outline() && !l.stroke);
    }
}

#[test]
fn native_shape_outline_survives_removing_fill() {
    let mut l = drawing::new_layer(13, "Triangle", 0);
    drawing::default_polygon(&mut l);
    l.filled = false;
    l.stroke = true;
    l.style.weight = 4;
    let png = encode(&[l], 1, "PNG", None).unwrap();
    let pix = tiny_skia::Pixmap::decode_png(&png).unwrap();
    assert!(pix.pixel(30, 38).unwrap().alpha() > 200);
    assert_eq!(pix.pixel(50, 40).unwrap().alpha(), 0);
}

#[test]
fn frame_stroke_bounds_match_alignment() {
    let mut f = Layer::new("Frame", 0);
    f.kind = 1;
    f.stroke = true;
    f.style.weight = 4;
    f.w = 100;
    f.h = 100;
    for (position, size) in [100, 104, 108].into_iter().enumerate() {
        f.style.stroke_position = position;
        let png = encode(&[f.clone()], 1, "PNG", None).unwrap();
        let pix = tiny_skia::Pixmap::decode_png(&png).unwrap();
        assert_eq!(pix.width(), size);
        assert_eq!(pix.pixel(1, 50).unwrap().red(), 0);
        assert_eq!(pix.pixel(6, 50).unwrap().red(), 255);
    }
}

#[test]
fn hundred_pixel_frame_clips_eighty_to_one_forty_at_both_scales() {
    let mut frame = Layer::new("Frame", 0);
    frame.kind = 1;
    frame.w = 100;
    frame.h = 100;
    let mut child = frame.clone();
    child.kind = 2;
    child.parent = Some(0);
    child.x += 80;
    child.w = 60;
    child.fill = 0x0088cc;
    let mut layers = [frame, child];
    for (clip, w) in [(true, 100), (false, 140)] {
        layers[0].clip = clip;
        for scale in [1, 2] {
            let expected = (w * scale) as u32;
            assert_eq!(document(&layers, scale, None).unwrap().1, expected);
            let pix = tiny_skia::Pixmap::decode_png(&encode(&layers, scale, "PNG", None).unwrap())
                .unwrap();
            assert_eq!(pix.width(), expected);
            assert_eq!(pix.pixel(expected - 1, 50).unwrap().blue(), 204);
        }
    }
}

#[test]
fn gif_tracks_share_a_fixed_viewport() {
    let mut l = Layer::new("A", 0);
    l.x = 0;
    l.y = 0;
    l.w = 10;
    l.h = 10;
    let a = motion::Key {
        fill_alpha: 100,
        stroke_alpha: 100,
        trim_start: 0,
        trim_end: 100,
        fill: 0,
        stroke_color: 0,
        weight: 1,
        radius: 0,
        blur: 0,
        spread: 0,
        strength: 0,
        end_color: 0,
        gradient_angle: 0,
        corners: [0; 4],
        track: 0,
        ms: 0,
        ease: 0,
        curve: None,
        spring: None,
        x: 0,
        y: 0,
        w: 10,
        h: 10,
        opacity: 100,
        angle: 0,
    };
    l.style.keys = vec![
        a,
        motion::Key {
            ms: 4000,
            x: 20,
            ..a
        },
    ];
    let mut other = l.clone();
    other.style.keys.clear();
    other.y = 15;
    let layers = [l, other];
    for (mode, repeat, count) in [
        (motion::Playback::Once, gif::Repeat::Finite(0), 80),
        (motion::Playback::Loop, gif::Repeat::Infinite, 80),
        (motion::Playback::PingPong, gif::Repeat::Infinite, 160),
    ] {
        let data = gif_bytes(&layers, None, None, 4000, mode).unwrap();
        let mut dec = gif::DecodeOptions::new().read_info(&data[..]).unwrap();
        assert_eq!((dec.width(), dec.height()), (30, 25));
        assert_eq!(dec.repeat(), repeat);
        let mut n = 0;
        while let Some(frame) = dec.read_next_frame().unwrap() {
            assert_eq!(frame.delay, 5);
            n += 1
        }
        assert_eq!(n, count);
    }
}

#[test]
fn export_roundtrip_on_disk() {
    let scratch = tempfile::tempdir().unwrap();
    let dir = scratch.path().join("project");
    std::fs::create_dir(&dir).unwrap();
    let mut layer = Layer::new("Card", 0);
    layer.w = 120;
    layer.h = 60;
    layer.component = false;
    layer.filled = true;
    layer.fill = 0x0885ff;
    let layers = [layer];
    for format in ["PNG", "JPEG", "SVG", "PDF"] {
        let path = dir.join(format);
        let bytes = encode(&layers, 2, format, None).unwrap();
        project::write_atomic(&path, &bytes).unwrap();
        let saved = std::fs::read(&path).unwrap();
        match format {
            "PNG" | "JPEG" => {
                let image = image::load_from_memory(&saved).unwrap();
                assert_eq!((image.width(), image.height()), (240, 120));
                let [r, g, b] = image.to_rgb8().get_pixel(120, 60).0;
                assert!(r < 15 && g.abs_diff(133) < 5 && b > 250);
            }
            "SVG" => assert_eq!(
                usvg::Tree::from_data(&saved, &raster_options(false))
                    .unwrap()
                    .size()
                    .width(),
                240.
            ),
            "PDF" => assert!(String::from_utf8_lossy(&saved).contains("/MediaBox [0 0 240 120]")),
            _ => unreachable!(),
        }
        std::fs::remove_file(path).unwrap();
    }
    std::fs::remove_dir(dir).unwrap();
    assert!(encode(&layers, 0, "PNG", None).is_err());
    assert!(encode(&layers, 1, "BAD", None).is_err());
}

#[test]
fn nested_clip_rotation_and_asymmetric_corners_match_at_two_scales() {
    let mut outer = Layer::new("Frame", 0);
    outer.kind = 1;
    outer.w = 100;
    outer.h = 100;
    outer.clip = true;
    outer.filled = false;
    outer.style.corners = Some([36, 0, 0, 0]);
    let mut inner = outer.clone();
    inner.style.corners = None;
    inner.parent = Some(0);
    inner.h = 60;
    inner.y = 20;
    inner.angle = 90;
    let mut child = outer.clone();
    child.parent = Some(1);
    child.kind = 2;
    child.style.corners = None;
    child.filled = true;
    child.fill = 0xff0000;
    for scale in [1, 2] {
        let img = tiny_skia::Pixmap::decode_png(
            &encode(
                &[outer.clone(), inner.clone(), child.clone()],
                scale,
                "PNG",
                None,
            )
            .unwrap(),
        )
        .unwrap();
        let alpha = |x, y| {
            img.pixel(x * scale as u32, y * scale as u32)
                .unwrap()
                .alpha()
        };
        assert_eq!(alpha(4u32, 50u32), 0);
        assert_eq!(alpha(50u32, 4u32), 255);
        assert_eq!(alpha(21u32, 1u32), 0);
        assert_eq!(alpha(78u32, 1u32), 255);
    }
}

#[test]
fn image_mask_keeps_independent_corners_and_opacity() {
    let mut img = tiny_skia::Pixmap::new(32, 32).unwrap();
    img.fill(tiny_skia::Color::WHITE);
    let mut l = Layer::new("Photo", 0);
    l.style.bitmap = Some(media::Bitmap::load(&img.encode_png().unwrap()).unwrap());
    l.style.corners = Some([16, 0, 0, 0]);
    l.w = 32;
    l.h = 32;
    l.style.alpha = 50;
    for mode in 0..=4 {
        l.style.image_mode = mode;
        let result = tiny_skia::Pixmap::decode_png(
            &encode(std::slice::from_ref(&l), 1, "PNG", None).unwrap(),
        )
        .unwrap();
        assert_eq!(result.pixel(0, 0).unwrap().alpha(), 0);
        assert!(
            (126..=129).contains(&result.pixel(31, 0).unwrap().alpha()),
            "mode {mode}"
        );
    }
}

#[test]
fn portable_svg_outlines_mixed_text_and_keeps_dimensions() {
    let mut l = Layer::new("Title", 0);
    l.kind = 4;
    l.w = 220;
    l.h = 40;
    l.style.sizing[0] = layout::Size::Hug;
    l.content = "Micron 字体".to_owned();
    l.filled = true;
    l.fill = 0xef3344;
    let layers = [l];
    let xml = String::from_utf8(
        encode_region(
            &layers,
            2,
            "SVG",
            None,
            None,
            ExportOptions {
                outline_text: true,
                ..Default::default()
            },
        )
        .unwrap(),
    )
    .unwrap();
    assert!(!xml.contains("<text") && xml.contains("<path"));
    let tree = usvg::Tree::from_str(&xml, &usvg::Options::default()).unwrap();
    assert_eq!(tree.size().width(), 440.);
    let pixels = tiny_skia::Pixmap::decode_png(&encode(&layers, 2, "PNG", None).unwrap()).unwrap();
    assert_eq!(pixels.pixel(0, 0).unwrap().alpha(), 0);
    assert!(
        pixels
            .pixels()
            .iter()
            .any(|p| p.red() > p.green() && p.alpha() > 0)
    );
    assert!(
        String::from_utf8(encode(&layers, 2, "SVG", None).unwrap())
            .unwrap()
            .contains("<text")
    );
}

#[test]
fn export_rounds_extents_after_scaling_not_world_coordinates() {
    let mut layer = Layer::new("fraction", 0);
    layer.w = 84;
    layer.h = 24;
    layer.stroke = false;
    layer.shadow = false;
    layer.set_fraction(2, 83.5);
    for offset in [0., -10.375, 123.125] {
        let mut copy = layer.clone();
        copy.translate_precise(offset, offset);
        let (_, w, h) = document(&[copy], 2, None).unwrap();
        assert_eq!((w, h), (167, 48));
    }
}

#[test]
fn thumbnail_bounds_shadow_work_without_changing_file_dimensions() {
    let mut layer = Layer::new("Shadow", 0);
    layer.w = 3000;
    layer.h = 2000;
    layer.shadow = true;
    layer.style.effect = 1;
    layer.style.spread = -128;
    let layers = [layer];
    let (preview, w, h) = thumbnail(&layers, 4, None).unwrap();
    let (file, fw, fh) = document(&layers, 4, None).unwrap();
    assert_eq!((w, h), (fw, fh));
    assert!(file.contains(r#"operator="erode" radius="128""#));
    assert_eq!(
        preview.split_once("viewBox=").unwrap().1,
        file.split_once("viewBox=").unwrap().1
    );
    let tree = usvg::Tree::from_str(&preview, &usvg::Options::default()).unwrap();
    assert!(tree.size().width() <= 368. && tree.size().height() <= 220.);
}

#[test]
fn component_metadata_never_changes_artwork_or_text_baselines() {
    let mut layer = Layer::new("Button / Save", 0);
    layer.kind = 1;
    for width in [24, 100, 240] {
        layer.w = width;
        for content in ["", "Save PNG", "保存 PNG"] {
            layer.content = content.into();
            layer.component = false;
            let plain = document(std::slice::from_ref(&layer), 1, None).unwrap();
            let canvas = document_in(std::slice::from_ref(&layer), 1, None, None).unwrap();
            layer.component = true;
            for name in ["Button / Save", "Size=Mobile,Language=ZH,State=Disabled"] {
                layer.name = name.into();
                let layers = std::slice::from_ref(&layer);
                assert_eq!(document(layers, 1, None).unwrap(), plain);
                assert_eq!(thumbnail(layers, 1, None).unwrap(), plain);
                assert_eq!(document_in(layers, 1, None, None).unwrap(), canvas);
                assert!(!plain.0.contains(name));
                assert_eq!(plain.0.contains("<text "), !content.is_empty());
            }
        }
    }
}

#[test]
fn subpixel_text_is_simplified_only_in_project_cards() {
    let mut label = Layer::new("Label", 0);
    label.kind = 4;
    label.content = "Product".into();
    label.font_size = 12;
    label.style.sizing[0] = layout::Size::Hug;
    assert!(
        archive_thumbnail(std::slice::from_ref(&label))
            .unwrap()
            .contains("<text ")
    );
    let mut distant = Layer::new("Panel", 0);
    distant.x = 9000;
    let layers = [label, distant];
    let card = archive_thumbnail(&layers).unwrap();
    assert!(!card.contains("<text "));
    assert!(!card.contains("<clipPath"));
    let svg = String::from_utf8(encode(&layers, 1, "SVG", None).unwrap()).unwrap();
    assert!(svg.contains("Product"));
}

#[test]
#[ignore = "manual repeated image animation peak memory"]
fn animated_images_timing() {
    use crate::motion::Keyframe;
    let mut pix = tiny_skia::Pixmap::new(256, 256).unwrap();
    let mut state = 7u32;
    for pixel in pix.data_mut().as_chunks_mut::<4>().0 {
        state = state.wrapping_mul(1664525).wrapping_add(1013904223);
        pixel.copy_from_slice(&state.to_le_bytes());
        pixel[3] = 255;
    }
    let mut l = Layer::new("Image", 0);
    l.style.bitmap = Some(document::Bitmap::load(&pix.encode_png().unwrap()).unwrap());
    l.w = 24;
    l.h = 24;
    l.filled = true;
    let mut layers = vec![l; 64];
    for (i, l) in layers.iter_mut().enumerate() {
        l.x = (i % 8 * 25) as i32;
        l.y = (i / 8 * 25) as i32;
        let a = motion::Key::capture(l, 0);
        l.style.keys = vec![
            a,
            motion::Key {
                x: a.x + 5,
                ms: 200,
                ..a
            },
        ];
    }
    let t = std::time::Instant::now();
    let bytes = gif_bytes(&layers, None, None, 200, motion::Playback::Once).unwrap();
    eprintln!("image animation {:?} {} bytes", t.elapsed(), bytes.len());
    let mut dec = gif::DecodeOptions::new().read_info(&bytes[..]).unwrap();
    let mut n = 0;
    while dec.read_next_frame().unwrap().is_some() {
        n += 1;
    }
    assert_eq!(n, 4);
    assert!(bytes.len() > 10000);
}

#[test]
fn animation_assets_share_bytes_and_clear_previous_pixels() {
    let mut pix = tiny_skia::Pixmap::new(4, 4).unwrap();
    pix.fill(tiny_skia::Color::from_rgba8(220, 20, 40, 255));
    let mut l = Layer::new("Moving", 0);
    l.w = 4;
    l.h = 4;
    l.filled = true;
    l.style.bitmap = Some(document::Bitmap::load(&pix.encode_png().unwrap()).unwrap());
    use crate::motion::Keyframe;
    let start = motion::Key::capture(&l, 0);
    l.style.keys = vec![
        start,
        motion::Key {
            ms: 100,
            x: start.x + 8,
            ..start
        },
    ];
    let layers = [l.clone(), l];
    let mut opt = raster_options(false);
    let frame = animation_layers(&layers, &mut opt).unwrap();
    let uri = |i: usize| frame[i].style.bitmap.as_ref().unwrap().uri.clone();
    assert_eq!(uri(0), uri(1));
    assert!(!uri(0).starts_with("data:"));
    assert_eq!(frame[0].style.keys.capacity(), 0);
    let bytes = gif_bytes(&layers, None, None, 100, motion::Playback::Once).unwrap();
    let mut opts = gif::DecodeOptions::new();
    opts.set_color_output(gif::ColorOutput::RGBA);
    let mut dec = opts.read_info(&bytes[..]).unwrap();
    assert_eq!(dec.read_next_frame().unwrap().unwrap().buffer[3], 255);
    let last = dec.read_next_frame().unwrap().unwrap();
    assert_eq!(last.buffer[3], 0);
    assert_eq!(last.buffer[8 * 4 + 3], 255);
}

#[test]
fn multiply_blends_overlapping_layers_in_svg_and_png() {
    let mut back = Layer::new("Base", 0);
    back.fill = 0xff0000;
    back.filled = true;
    let mut front = back.clone();
    front.fill = 0x00ff00;
    front.style.blend = Some("multiply".into());
    let layers = [back, front];
    let svg = String::from_utf8(encode(&layers, 1, "SVG", None).unwrap()).unwrap();
    assert!(svg.contains("mix-blend-mode:multiply"));
    let png = encode(&layers, 1, "PNG", None).unwrap();
    assert_eq!(
        image::load_from_memory(&png)
            .unwrap()
            .to_rgba8()
            .get_pixel(5, 5)
            .0,
        [0, 0, 0, 255]
    );
}

#[test]
fn all_effects_export_and_muting_restores_original_pixels() {
    let mut l = Layer::new("Effects", 0);
    l.kind = 2;
    l.w = 72;
    l.h = 48;
    l.fill = 0x22aa77;
    l.filled = true;
    let png = |l: &Layer| {
        let bytes = encode(std::slice::from_ref(l), 1, "PNG", None).unwrap();
        image::load_from_memory(&bytes).unwrap().to_rgba8()
    };
    let plain = png(&l);
    for kind in 0..10 {
        l.add_effect(kind);
        l.style.effect_options.tilt_y = 48;
        let pixels = png(&l);
        if kind != 3 {
            assert_ne!(pixels, plain, "effect {kind}");
        }
        l.style.muted = true;
        assert_eq!(png(&l), plain);
        l.remove_effect(0);
    }
    l.add_effect(1);
    l.add_effect(4);
    l.add_effect(7);
    assert_ne!(png(&l), plain);
}

#[test]
fn background_blur_only_softens_the_covered_edge() {
    let mut base = Layer::new("Paper", 0);
    base.kind = 2;
    base.w = 80;
    base.h = 40;
    base.x = 0;
    base.y = 0;
    base.fill = 0xffffff;
    base.filled = true;
    let mut black = base.clone();
    black.w = 40;
    black.fill = 0;
    let mut glass = base.clone();
    glass.y = 10;
    glass.h = 20;
    glass.style.alpha = 0;
    glass.add_effect(3);
    glass.style.blur = 10;
    let png = encode(&[base, black, glass], 1, "PNG", None).unwrap();
    let px = tiny_skia::Pixmap::decode_png(&png).unwrap();
    assert_eq!(px.pixel(39, 4).unwrap().red(), 0);
    assert!((20..230).contains(&px.pixel(39, 20).unwrap().red()));
}

#[test]
fn overlap_export_preserves_crop_and_resampling_changes_pixels() {
    let mut base = Layer::new("Selected", 0);
    base.kind = 2;
    base.x = 20;
    base.y = 15;
    base.w = 12;
    base.h = 12;
    base.fill = 0xff0000;
    base.filled = true;
    let mut overlay = base.clone();
    overlay.x = 26;
    overlay.fill = 0x0000ff;
    let viewport = overlap_bounds(std::slice::from_ref(&base));
    let bytes = encode_region(
        &[base.clone(), overlay],
        1,
        "PNG",
        None,
        viewport,
        ExportOptions::default(),
    )
    .unwrap();
    let image = tiny_skia::Pixmap::decode_png(&bytes).unwrap();
    assert_eq!((image.width(), image.height()), (12, 12));
    assert_eq!(image.pixel(2, 4).unwrap().red(), 255);
    assert_eq!(image.pixel(9, 4).unwrap().blue(), 255);
    let mut src = tiny_skia::Pixmap::new(2, 2).unwrap();
    src.fill(tiny_skia::Color::WHITE);
    src.data_mut()[..4].copy_from_slice(&[0, 0, 0, 255]);
    base.style.bitmap = Some(media::Bitmap::load(&src.encode_png().unwrap()).unwrap());
    let render = |pixelated| {
        encode_region(
            std::slice::from_ref(&base),
            1,
            "PNG",
            None,
            None,
            ExportOptions {
                pixelated,
                ..Default::default()
            },
        )
        .unwrap()
    };
    assert!(render(true) != render(false));
    let mut distant = base.clone();
    distant.x = 500;
    base.style.bitmap = None;
    let svg = encode_region(
        &[base, distant],
        1,
        "SVG",
        None,
        viewport,
        ExportOptions::default(),
    )
    .unwrap();
    assert!(!String::from_utf8(svg).unwrap().contains("<image "));
}

#[test]
fn draw_profile_preserves_path_and_changes_exported_outline() {
    let mut l = Layer::new("Stroke", 0);
    l.kind = 9;
    l.filled = false;
    l.stroke = true;
    l.w = 100;
    l.h = 20;
    l.points = vec![(0., 0.5), (1., 0.5)];
    l.style.weight = 10;
    l.style.stroke_alpha = 25;
    assert!(micron_vector::profiled_stroke(&l).is_none());
    for (profile, start, end) in [
        (1, 5., 0.),
        (2, 5., 1.),
        (3, 2.25, 1.),
        (4, 0., 0.),
        (5, 2., 2.),
    ] {
        l.style.width_profile = profile;
        let path = micron_vector::profiled_stroke(&l).unwrap();
        assert!((path[0][1] - 10. - start).abs() < 0.001);
        assert!((path[path.len() / 2 - 1][1] - 10. - end).abs() < 0.001);
        let xml = document(std::slice::from_ref(&l), 1, None).unwrap().0;
        assert!(xml.contains("<polygon stroke=\"none\""));
        assert!(xml.contains("fill-opacity=\"0.25\""));
        assert_eq!(l.points.len(), 2);
    }
    l.style.width_profile = 6;
    l.style.width_points = [(1234, 300), (1235, 0)].into();
    for (reverse, x) in [(false, 12.34), (true, 87.66)] {
        l.style.width_reversed = reverse;
        let path = micron_vector::profiled_stroke(&l).unwrap();
        assert!(
            path.iter()
                .any(|p| (p[0] - x).abs() < 1e-6 && (p[1] - 25.).abs() < 1e-6)
        );
        let xml = document(std::slice::from_ref(&l), 1, None).unwrap().0;
        assert!(xml.contains(&x.to_string()));
    }
    l.filled = true;
    assert!(micron_vector::profiled_stroke(&l).is_none());
}

#[test]
fn stroke_sides_and_profiles_roundtrip() {
    let mut doc = commands::Document::blank();
    let mut rect = Layer::new("Border", 0);
    rect.kind = 2;
    rect.stroke = true;
    rect.style.stroke_side = 1;
    rect.style.width_profile = 6;
    rect.style.width_samples = [20, 90, 100, 50, 0];
    rect.style.width_reversed = true;
    rect.style.stroke_join = 2;
    let mut line = Layer::new("Line", 0);
    line.kind = 9;
    line.points = vec![(0., 0.), (1., 1.)];
    line.filled = false;
    line.stroke = true;
    line.style.width_profile = 3;
    doc.layers = vec![rect, line];
    doc.order = vec![0, 1];
    project::archive::prepare(&mut doc);
    let bytes = project::archive::encode(&doc).unwrap();
    let loaded = project::archive::read(std::io::Cursor::new(bytes)).unwrap();
    assert_eq!(loaded.layers[0].style.stroke_side, 1);
    assert_eq!(loaded.layers[0].style.width_at(0.25), 0.5);
    assert_eq!(loaded.layers[0].style.width_at(0.75), 0.9);
    assert_eq!(loaded.layers[0].style.stroke_join, 2);
    assert_eq!(loaded.layers[1].style.width_profile, 3);
    let xml = document(&loaded.layers, 1, None).unwrap().0;
    assert!(xml.contains("clip-path=\"url(#edge"));
    assert!(xml.contains("stroke-linejoin=\"bevel\""));
    usvg::Tree::from_str(&xml, &usvg::Options::default()).unwrap();
}

#[test]
fn path_trim_changes_pixels_without_changing_geometry() {
    let mut l = Layer::new("Line", 0);
    l.kind = 9;
    l.filled = false;
    l.stroke = true;
    l.w = 100;
    l.h = 20;
    l.style.weight = 4;
    l.points = vec![(0., 0.5), (1., 0.5)];
    l.style.stroke_dash = Some(vec![10, 10]);
    l.style.stroke_join = 1;
    l.style.miter_angle = Some(18000);
    let svg = document(std::slice::from_ref(&l), 1, None).unwrap().0;
    assert!(svg.contains(r#"stroke-miterlimit="1""#));
    let png = encode(std::slice::from_ref(&l), 1, "PNG", None).unwrap();
    let img = image::load_from_memory(&png).unwrap().to_rgba8();
    assert_eq!(
        [5, 15, 25].map(|x| img.get_pixel(x, img.height() / 2)[3]),
        [255, 0, 255]
    );
    l.style.stroke_dash = Some(vec![10, 20, 30, 40]);
    let mut doc = commands::Document::blank();
    doc.layers = vec![l.clone()];
    doc.order = vec![0];
    project::archive::prepare(&mut doc);
    let bytes = project::archive::encode(&doc).unwrap();
    let saved = project::archive::read(std::io::Cursor::new(bytes)).unwrap();
    assert_eq!(
        saved.layers[0].dash_pattern().as_deref(),
        Some("10 20 30 40")
    );
    assert_eq!(saved.layers[0].style.miter_angle, Some(18000));
    l.style.stroke_dash = None;
    for (start, end, expected) in [
        (0, 100, [255, 255, 255]),
        (25, 75, [0, 255, 0]),
        (80, 40, [0, 0, 0]),
    ] {
        l.style.trim_start = start;
        l.style.trim_end = end;
        let png = encode(std::slice::from_ref(&l), 1, "PNG", None).unwrap();
        let img = image::load_from_memory(&png).unwrap().to_rgba8();
        assert_eq!(
            [10, 50, 90].map(|x| img.get_pixel(x, img.height() / 2)[3]),
            expected
        );
    }
}

#[test]
fn smoothing_preserves_independent_radii_and_changes_rendered_corners() {
    let mut layer = Layer::new("Shape", 0);
    layer.kind = 2;
    layer.w = 100;
    layer.h = 80;
    layer.filled = true;
    layer.style.corners = Some([24, 0, 16, 8]);
    let render = |l: &Layer| encode(std::slice::from_ref(l), 1, "PNG", None).unwrap();
    let original = render(&layer);
    layer.style.corner_smoothing = 80;
    let mut doc = crate::commands::Document::blank();
    doc.layers.push(layer);
    doc.order.push(0);
    let data = project::archive::encode(&doc).unwrap();
    let read = project::archive::read(std::io::Cursor::new(data)).unwrap();
    let saved = &read.layers[0];
    assert_eq!(saved.style.corner_smoothing, 80);
    assert_eq!(saved.radii(), [24, 0, 16, 8]);
    let changed = render(saved);
    assert_ne!(original, changed);
    let img = image::load_from_memory(&changed).unwrap().to_rgba8();
    assert_eq!(img.get_pixel(99, 0)[3], 255);
    assert_eq!(img.get_pixel(0, 0)[3], 0);
}

#[test]
fn profile_reverses_on_closed_shapes_without_replacing_fill() {
    let mut l = Layer::new("Profile", 0);
    l.kind = 2;
    l.w = 100;
    l.h = 100;
    l.fill = 0xffffff;
    l.filled = true;
    l.stroke = true;
    l.style.stroke_color = 0;
    l.style.weight = 10;
    l.style.stroke_position = 0;
    l.style.width_profile = 1;
    let raster = |l: &Layer| {
        tiny_skia::Pixmap::decode_png(&encode(std::slice::from_ref(l), 1, "PNG", None).unwrap())
            .unwrap()
    };
    let forward = raster(&l);
    assert_eq!(forward.pixel(50, 50).unwrap().red(), 255);
    assert_eq!(forward.pixel(50, 5).unwrap().red(), 0);
    assert_eq!(forward.pixel(5, 50).unwrap().red(), 255);
    l.style.width_reversed = true;
    let reverse = raster(&l);
    assert_eq!(reverse.pixel(50, 5).unwrap().red(), 255);
    assert_eq!(reverse.pixel(5, 50).unwrap().red(), 0);
    for kind in [2, 7] {
        l.kind = kind;
        l.radius = 12;
        let mut images = std::collections::HashSet::new();
        for preset in 0..6 {
            l.style.width_profile = preset;
            assert!(
                images.insert(raster(&l).take()),
                "duplicate {kind} {preset}"
            );
        }
    }
}

#[test]
fn raster_exports_embed_the_destination_profile_and_convert_red() {
    use image::ImageDecoder;
    use std::io::Cursor;
    let mut layer = Layer::new("Red", 0);
    layer.filled = true;
    layer.fill = 0xff0000;
    layer.w = 20;
    layer.h = 20;
    let export = |format, profile| {
        encode_region(
            std::slice::from_ref(&layer),
            1,
            format,
            None,
            None,
            ExportOptions {
                profile,
                pixelated: false,
                ..Default::default()
            },
        )
        .unwrap()
    };
    let png = export("PNG", Profile::DisplayP3);
    let icc = image::codecs::png::PngDecoder::new(Cursor::new(&png))
        .unwrap()
        .icc_profile()
        .unwrap()
        .unwrap();
    moxcms::ColorProfile::new_from_slice(&icc).unwrap();
    let pixel = |bytes: &[u8]| {
        image::load_from_memory(bytes)
            .unwrap()
            .to_rgba8()
            .get_pixel(10, 10)
            .0
    };
    for profile in [Profile::File, Profile::Srgb] {
        assert_eq!(pixel(&export("PNG", profile)), [255, 0, 0, 255]);
    }
    let [r, g, b, a] = pixel(&png);
    assert!(
        (232..=236).contains(&r) && (49..=53).contains(&g) && (33..=38).contains(&b) && a == 255,
        "{r} {g} {b} {a}"
    );
    let jpeg = export("JPEG", Profile::DisplayP3);
    let jpeg_icc = image::codecs::jpeg::JpegDecoder::new(Cursor::new(&jpeg))
        .unwrap()
        .icc_profile()
        .unwrap()
        .unwrap();
    assert_eq!(jpeg_icc, icc);
    let pdf = export("PDF", Profile::DisplayP3);
    assert!(pdf.windows(9).any(|s| s == b"/ICCBased"));
    assert!(pdf.windows(icc.len()).any(|s| s == icc));
}

#[test]
fn display_p3_preserves_partial_alpha_across_tiles() {
    let mut pix = tiny_skia::Pixmap::new(128, 97).unwrap();
    pix.fill(tiny_skia::Color::from_rgba8(255, 0, 0, 128));
    let png = micron_export::png(pix, Profile::DisplayP3).unwrap();
    let decoded = image::load_from_memory(&png).unwrap().to_rgba8();
    assert!(decoded.pixels().all(|p| p[3] == 128 && p[0] > 230));
}

#[test]
fn pdf_preserves_geometry_instead_of_flattening_the_page() {
    let mut shape = Layer::new("Card", 0);
    shape.w = 180;
    shape.h = 90;
    shape.filled = true;
    shape.opacity = 50;
    let bytes = encode(&[shape], 2, "PDF", None).unwrap();
    let pdf = String::from_utf8_lossy(&bytes);
    assert!(pdf.contains("/MediaBox [0 0 360 180]"));
    assert!(!pdf.contains("/Subtype /Image"));
    assert!(pdf.contains("/ExtGState"));
}

#[test]
fn svg_layer_ids_are_opt_in_distinct_and_xml_safe() {
    let mut a = Layer::new("A\" <&", 0);
    a.filled = true;
    let mut b = a.clone();
    b.x += 100;
    for outline_text in [false, true] {
        let format = "SVG";
        let layers = [a.clone(), b.clone()];
        let plain = encode(&layers, 1, format, None).unwrap();
        assert!(!String::from_utf8(plain).unwrap().contains("id=\"layer-"));
        let bytes = encode_region(
            &layers,
            1,
            format,
            None,
            None,
            ExportOptions {
                include_ids: true,
                outline_text,
                ..Default::default()
            },
        )
        .unwrap();
        let xml = String::from_utf8(bytes).unwrap();
        usvg::Tree::from_str(&xml, &Default::default()).unwrap();
        for id in 0..2 {
            assert!(xml.contains(&format!("id=\"layer-{id}-A")), "{xml}");
        }
    }
}

#[test]
fn dynamic_svg_bounds_include_motion_without_resizing_static_outputs() {
    let mut l = Layer::new("Tile", 0);
    (l.x, l.y, l.w, l.h) = (20, 30, 40, 25);
    let start = document::Key::from_layer(&l, 0);
    l.style.keys = vec![
        start,
        document::Key {
            ms: 1000,
            x: 100,
            y: 10,
            ..start
        },
    ];
    for format in ["HTML", "SVG"] {
        let data = encode(std::slice::from_ref(&l), 1, format, None).unwrap();
        let xml = std::str::from_utf8(&data).unwrap();
        let bounds: Vec<f64> = xml
            .split_once("viewBox=\"")
            .unwrap()
            .1
            .split_once('"')
            .unwrap()
            .0
            .split_whitespace()
            .map(|n| n.parse().unwrap())
            .collect();
        assert_eq!(bounds.len(), 4);
        assert!((bounds[0] - 20.).abs() < 1e-6 && (bounds[1] - 10.).abs() < 1e-6);
        assert_eq!(&bounds[2..], &[120., 45.]);
    }
    let png = encode(&[l], 1, "PNG", None).unwrap();
    let image = resvg::tiny_skia::Pixmap::decode_png(&png).unwrap();
    assert_eq!((image.width(), image.height()), (40, 25));
}

#[test]
fn native_shape_line_inspector_precision() {
    use micron_vector::shapes::*;
    for kind in [9, 14] {
        for (fx, fy) in [(false, false), (true, false), (false, true), (true, true)] {
            let mut l = drawing::new_layer(kind, "Line", 0);
            let ends = l.style.endpoints;
            assert_eq!(l.style.stroke_position, usize::from(kind == 9));
            l.points = vec![(0., 0.5), (1., 0.5)];
            l.flip_x = fx;
            l.flip_y = fy;
            l.angle = 17;
            let start = |l: &Layer| {
                let (a, b) = micron_vector::screen(l, l.points[0], 1.);
                (l.exact(0) + a as f64, l.exact(1) + b as f64)
            };
            let center = |l: &Layer| (l.exact(0) + l.exact(2) / 2., l.exact(1) + l.exact(3) / 2.);
            let near =
                |(x, y): (f64, f64), (a, b): (f64, f64)| assert!((x - a).hypot(y - b) < 0.002);
            for angle in [26.47, -89.99, 0., 90., -143.23] {
                let c = center(&l);
                rotate_line(&mut l, angle);
                near(c, center(&l));
                let a = start(&l);
                resize_line(&mut l, 540.68);
                near(a, start(&l));
                near((length(&l).unwrap(), bearing(&l)), (540.68, angle));
                assert_eq!(l.style.endpoints, ends);
            }
        }
    }
}

#[test]
fn native_shape_bitmap_uses_path_and_keeps_center_stroke() {
    let mut src = tiny_skia::Pixmap::new(8, 8).unwrap();
    src.fill(tiny_skia::Color::WHITE);
    let bitmap = media::Bitmap::load(&src.encode_png().unwrap()).unwrap();
    for kind in [7, 12, 13] {
        let mut l = drawing::new_layer(kind, "Photo", 0);
        drawing::default_polygon(&mut l);
        if kind == 7 {
            micron_vector::shapes::arc(&mut l, 0, 100, 50);
        }
        l.style.bitmap = Some(bitmap.clone());
        l.stroke = true;
        l.style.weight = 4;
        l.style.stroke_position = 1;
        assert!(advanced::styled(&l));
        let png = encode(&[l], 1, "PNG", None).unwrap();
        let pix = tiny_skia::Pixmap::decode_png(&png).unwrap();
        assert_eq!(pix.pixel(8, 8).unwrap().alpha(), 0);
        let middle = pix.pixel(52, 52).unwrap();
        if kind == 7 {
            assert_eq!(middle.alpha(), 0);
            assert_eq!(pix.pixel(52, 14).unwrap().red(), 255);
            assert_eq!(pix.pixel(52, 2).unwrap().alpha(), 255);
            assert_eq!(pix.pixel(52, 2).unwrap().red(), 0);
        } else {
            assert_eq!(middle.red(), 255);
        }
    }
}

#[test]
fn stroke_paints_share_edges_and_ignore_stale_width() {
    for kind in [1, 2, 7, 9, 11, 12, 14] {
        let mut l = drawing::new_layer(kind, "Stack", 0);
        drawing::default_polygon(&mut l);
        l.stroke = true;
        l.style.weight = 8;
        l.style.stroke_color = 0xff0000;
        l.style.paints.push(advanced::Paint {
            kind: 1,
            color: 0x0000ff,
            alpha: 50,
            width: 19,
            x: 0,
            y: 0,
            blur: 0,
            hidden: false,
        });
        for position in 0..3 {
            l.style.stroke_position = position;
            for base in [true, false] {
                l.stroke = base;
                let mut expected = l.clone();
                expected.stroke = true;
                expected.style.paints.clear();
                expected.style.stroke_color = if base { 0x800080 } else { 0x0000ff };
                expected.style.stroke_alpha = if base { 100 } else { 50 };
                let png = |v: &Layer| encode(std::slice::from_ref(v), 1, "PNG", None).unwrap();
                assert!(
                    png(&l) == png(&expected),
                    "kind {kind}, position {position}, base {base}"
                );
            }
        }
    }
}

#[test]
fn stroke_on_independent_corners_respects_side_and_fill_order() {
    let mut l = drawing::new_layer(2, "Corners", 0);
    l.style.corners = Some([15, 2, 10, 0]);
    l.stroke = true;
    l.style.weight = 8;
    l.style.paints.push(advanced::Paint {
        kind: 0,
        color: 0xffffff,
        alpha: 100,
        width: 1,
        x: 0,
        y: 0,
        blur: 0,
        hidden: false,
    });
    for position in 0..3 {
        l.style.stroke_position = position;
        for side in 1..=4 {
            l.style.stroke_side = side;
            let png = encode(std::slice::from_ref(&l), 1, "PNG", None).unwrap();
            let image = tiny_skia::Pixmap::decode_png(&png).unwrap();
            let c = image.width() / 2;
            let far = image.width() - 3;
            for (i, (x, y)) in [(c, 2), (far, c), (c, far), (2, c)].into_iter().enumerate() {
                let p = image.pixel(x, y).unwrap();
                assert_eq!(
                    p.alpha() == 255 && p.red() == 0,
                    i + 1 == side,
                    "{side} {position} {i}"
                );
            }
        }
    }
}

#[test]
fn static_sheets_export_visible_text_without_executing_code() {
    use document::CanvasSheet;
    let mut l = Layer::new("Spec", 0);
    l.w = 816;
    l.h = 1056;
    l.style.sheet = Some(CanvasSheet::Spec(
        "# A & B\n## 标题\n**Body** ![image](https://example.org/asset)".into(),
    ));
    let svg = |layer| String::from_utf8(encode(&[layer], 1, "SVG", None).unwrap()).unwrap();
    let doc = svg(l.clone());
    assert!(doc.contains("A &amp; B") && doc.contains("标题") && doc.contains("Body"));
    assert!(!doc.contains("example.org"));
    assert!(usvg::Tree::from_str(&doc, &raster_options(true)).is_ok());
    l.style.sheet = Some(CanvasSheet::Code("<script>alert(1)</script>".into()));
    let doc = svg(l);
    assert!(doc.contains("url(#dots") && !doc.contains("alert(1)"));
}

#[test]
fn hidden_groups_do_not_add_ink_or_expand_export_bounds() {
    let mut base = Layer::new("Icon", 0);
    base.filled = true;
    base.w = 26;
    base.h = 26;
    base.stroke = false;
    let mut hidden = base.clone();
    hidden.visible = false;
    hidden.x = 400;
    let mut child = base.clone();
    child.parent = Some(1);
    child.fill = 0x123456;
    let (svg, w, h) = document(&[base, hidden, child], 1, None).unwrap();
    assert_eq!((w, h), (26, 26));
    assert!(!svg.contains("#123456"));
}

#[test]
fn capsule_keeps_half_pixel_ends_and_fractional_border() {
    let mut l = Layer::new("Pill", 0);
    l.w = 40;
    l.h = 11;
    l.radius = 20;
    l.filled = true;
    l.stroke = true;
    l.style.stroke_position = 0;
    l.style.set_stroke_width(0.75);
    let (svg, _, _) = document(&[l], 1, None).unwrap();
    assert!(
        svg.contains(r#"rx="5.5""#)
            && svg.contains(r#"stroke-width="0.75""#)
            && svg.contains(r#"rx="5.125""#),
        "{svg}"
    );
}

#[test]
#[ignore = "set MICRON_PERF_FIG to a local design archive"]
fn external_fig_component_rendering() {
    let bytes = std::fs::read(std::env::var_os("MICRON_PERF_FIG").unwrap()).unwrap();
    let d = micron_fig::import(&bytes).unwrap();
    let mut children = vec![vec![]; d.layers.len()];
    for &i in &d.order {
        if let Some(p) = d.layers[i].parent {
            children[p].push(i);
        }
    }
    let samples = std::env::var("MICRON_FIG_SAMPLES")
        .unwrap_or_default()
        .split(',')
        .filter_map(|s| s.parse::<usize>().ok())
        .collect::<std::collections::HashSet<_>>();
    let opts = raster_options(true);
    let mut counts = vec![(0, 0, 0); d.pages.len()];
    let mut errors = vec![];
    for &root in &d.order {
        let l = &d.layers[root];
        if !l.component && !l.instance {
            continue;
        }
        let count = &mut counts[l.page];
        if l.instance {
            count.1 += 1;
            if !l
                .source
                .and_then(|id| d.layers.get(id))
                .is_some_and(|v| v.component)
            {
                errors.push((root, "unresolved instance".to_owned()));
            }
        } else {
            count.0 += 1;
        }
        let mut stack = vec![(root, None)];
        let mut layers = Vec::new();
        while let Some((id, parent)) = stack.pop() {
            let mut item = d.layers[id].clone();
            if !item.visible && parent.is_some() {
                continue;
            }
            item.visible = true;
            item.parent = parent;
            stack.extend(
                children[id]
                    .iter()
                    .rev()
                    .map(|&child| (child, Some(layers.len()))),
            );
            layers.push(item);
        }
        let result = document_in(&layers, 1, None, None).and_then(|(xml, w, h, _)| {
            let tree = usvg::Tree::from_str(&xml, &opts).map_err(|e| e.to_string())?;
            if samples.contains(&root) {
                let scale = (1500. / w.max(h) as f32).min(2.);
                let mut image = tiny_skia::Pixmap::new(
                    (w as f32 * scale).ceil() as u32,
                    (h as f32 * scale).ceil() as u32,
                )
                .unwrap();
                resvg::render(
                    &tree,
                    tiny_skia::Transform::from_scale(scale, scale),
                    &mut image.as_mut(),
                );
                let file = std::env::temp_dir()
                    .join(format!("micron-fig-{}-{root}.png", std::process::id()));
                image.save_png(&file).unwrap();
                eprintln!("sample {}", file.display());
            }
            let scale = (160. / w.max(h) as f32).min(1.);
            let mut pixels = tiny_skia::Pixmap::new(160, 160).unwrap();
            resvg::render(
                &tree,
                tiny_skia::Transform::from_scale(scale, scale),
                &mut pixels.as_mut(),
            );
            if pixels.pixels().iter().all(|p| p.alpha() == 0) {
                count.2 += 1;
            }
            Ok(())
        });
        if let Err(error) = result {
            errors.push((root, error));
        }
    }
    eprintln!("per page (components, instances, transparent) {counts:?}");
    assert!(
        errors.is_empty(),
        "{} issues: {:?}",
        errors.len(),
        &errors[..errors.len().min(10)]
    );
}

#[test]
fn fractional_text_lines_and_spacing_survive_scale_and_export() {
    use micron_document::document::TextMetric::*;
    let mut label = Layer::new("Label", 0);
    label.kind = 4;
    label.content = "Cube1\nCube2\nCube3".into();
    label.style.text_align = [0, 0];
    label.style.sizing[0] = layout::Size::Hug;
    label.set_font_px(11.5);
    label.set_text_px(Line, 14.25);
    label.set_text_px(Paragraph, 1.125);
    label.set_text_px(Tracking, -0.25);
    label.set_text_px(Indent, 0.5);
    label.style.typography.baseline_em = Some(350000);
    label.scale_text_metrics(2.);
    assert_eq!(label.font_px(), 23.);
    assert_eq!(label.leading_px(), 28.5);
    assert_eq!(label.text_px(Tracking), -0.5);
    label.scale_text_metrics(0.5);
    let layers = [label];
    let (xml, _, _, _) = document_in(&layers, 1, None, None).unwrap();
    let ys: Vec<f32> = xml
        .split("<text ")
        .skip(1)
        .map(|s| {
            s.split_once(" y=\"")
                .unwrap()
                .1
                .split('"')
                .next()
                .unwrap()
                .parse()
                .unwrap()
        })
        .collect();
    assert_eq!(ys.len(), 3);
    for (i, y) in ys.into_iter().enumerate() {
        assert!((y - (11.15 + 15.375 * i as f32)).abs() < 0.001, "{xml}");
    }
    assert!(xml.contains(r#"letter-spacing="-0.25""#));
    assert!(xml.contains(r#"font-size="11.5""#));
}
