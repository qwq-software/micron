use super::*;
#[test]
fn gradient_and_corner_channels_override_only_their_own_values() {
    let mut l = Layer::new("Gradient", 0);
    l.style.corners = Some([1, 2, 3, 4]);
    for ms in [0, 1000] {
        for track in [12, 13, 14, 17] {
            let mut k = Key::capture(&l, ms);
            k.track = track;
            k.end_color = if ms == 0 { 0 } else { 0xffffff };
            k.gradient_angle = ms * 180 / 1000;
            k.corners = [ms / 25, 88, 99, ms / 10];
            l.style.keys.push(k);
        }
    }
    let p = sample_layer(&l, 500);
    assert_eq!(
        (p.end_color, p.gradient_angle, p.corners),
        (0x808080, 90, [20, 2, 3, 50])
    );
    apply_paint(&mut l, p);
    assert_eq!(l.style.corners, Some([20, 2, 3, 50]));
}
#[test]
fn independent_tracks_share_times_and_export_without_cross_talk() {
    let mut layer = Layer::new("Animation", 0);
    let start = Key::capture(&layer, 0);
    layer.style.keys = vec![
        Key {
            track: 1,
            x: 0,
            ..start
        },
        Key {
            track: 4,
            opacity: 100,
            ease: 1,
            ..start
        },
        Key {
            track: 4,
            ms: 500,
            opacity: 0,
            x: 999,
            ..start
        },
        Key {
            track: 1,
            ms: 1000,
            x: 80,
            ..start
        },
    ];
    let frame = frame(&[layer.clone()], 250);
    assert_eq!((frame[0].x, frame[0].opacity), (20, 75));
    assert_eq!(sample_layer(&layer, 750).opacity, 0);
    let mut doc = commands::Document::blank();
    doc.layers.push(layer);
    doc.order.push(0);
    assert!(document::validate(&doc).is_ok());
    doc.layers[0].style.keys[1].track = 1;
    assert!(document::validate(&doc).is_err());
}

#[test]
fn playback_handles_turnarounds_and_long_frames() {
    use Playback::*;
    assert_eq!(Once.advance(900, false, 2150, 1000), (1000, false));
    assert_eq!(Loop.advance(900, false, 2150, 1000), (50, false));
    assert_eq!(PingPong.advance(900, false, 100, 1000), (1000, true));
    assert_eq!(PingPong.advance(1000, true, 100, 1000), (900, true));
    assert_eq!(PingPong.advance(900, true, 900, 1000), (0, false));
    assert_eq!(PingPong.advance(900, false, 2150, 1000), (950, true));
    let remainder = std::cell::Cell::new(0);
    assert_eq!(
        (0..60)
            .map(|_| elapsed_ms(&remainder, 16_666_667))
            .sum::<i64>(),
        1000
    );
}

#[test]
fn timeline_preserves_exact_times_between_ticks() {
    assert_eq!(parse_time("00:03:427"), Some(3427));
    assert_eq!(parse_time("3427 ms"), Some(3427));
    for bad in [
        "1:60:001",
        "00:00:1000",
        "99:20",
        "1:2:3:4",
        "4294967295:00:000",
    ] {
        assert_eq!(parse_time(bad), None);
    }
    for seconds in 1..=20 {
        let tick = seconds * 50;
        assert_eq!(tick_index(seconds * 1000, tick), 20);
        assert_eq!(tick_index(seconds * 500 - 1, tick), 10);
    }
    let l = Layer::new("Box", 0);
    let mut keys = [937, 1030, 1999].map(|ms| Key::capture(&l, ms));
    keys[2].track = 1;
    assert_eq!(key_ticks(&keys, 0, 200)[5], Some(1030));
    assert_eq!(key_ticks(&keys, 0, 200)[10], None);
    assert_eq!(key_ticks(&keys, 1, 200)[10], Some(1999));
}

#[test]
fn style_channels_sample_and_survive_archive_without_mutating_base() {
    let mut doc = commands::Document::blank();
    let mut l = Layer::new("Paint", 0);
    l.fill = 0x112233;
    l.stroke = true;
    l.style.corners = Some([1, 2, 3, 4]);
    for ms in [0, 1000] {
        for track in 5..=11 {
            let mut k = Key::capture(&l, ms);
            k.track = track;
            k.fill = if ms == 0 { 0xff0000 } else { 0x0000ff };
            k.stroke_color = if ms == 0 { 0 } else { 0xffffff };
            k.weight = if ms == 0 { 2 } else { 10 };
            k.blur = ms / 10;
            k.spread = ms / 20 - 40;
            k.strength = ms / 10;
            k.radius = if ms == 0 { 4 } else { 16 };
            l.style.keys.push(k)
        }
    }
    doc.layers.push(l);
    doc.order.push(0);
    let bytes = project::archive::encode(&doc).unwrap();
    let read = project::archive::read(std::io::Cursor::new(bytes)).unwrap();
    let out = frame(&read.layers, 500);
    let p = &out[0];
    assert_eq!(
        (p.fill, p.style.stroke_color, p.style.weight, p.radius),
        (0x800080, 0x808080, 6, 10)
    );
    assert_eq!(
        (p.style.blur, p.style.spread, p.style.strength),
        (50, -15, 50)
    );
    assert!(p.style.corners.is_none());
    assert_eq!(read.layers[0].fill, 0x112233);
    assert!(read.layers[0].style.corners.is_some());
}

#[cfg(test)]
fn shared_timeline(count: usize) -> Vec<Layer> {
    let mut layers = vec![Layer::new("Card", 0); count];
    for (i, l) in layers.iter_mut().enumerate() {
        l.parent = i.min(3).checked_sub(1);
        if i < 3 {
            for n in 0..50 {
                for track in 0..TRACKS.len() {
                    let key = Key::capture(l, n * 100);
                    l.style.keys.push(Key {
                        track,
                        x: n * 3,
                        angle: n,
                        opacity: 100 - n,
                        ..key
                    });
                }
            }
        }
    }
    layers[0].parent = Some(count - 1);
    layers[count - 1].parent = None;
    layers
}
#[test]
fn nested_timeline_samples_match_single_layer_seeks() {
    let layers = shared_timeline(8);
    for ms in [0, 1234, 2400, 5000] {
        for (l, p) in layers.iter().zip(poses(&layers, ms)) {
            assert_eq!(p, pose_at(&layers, l, ms));
        }
    }
}
#[test]
#[ignore = "manual shared timeline benchmark"]
fn shared_motion_timing() {
    let layers = shared_timeline(1000);
    let start = std::time::Instant::now();
    for ms in (0..5000).step_by(250) {
        for p in poses(&layers, ms) {
            std::hint::black_box(p);
        }
    }
    eprintln!("motion 20 frames {:?}", start.elapsed());
}

#[test]
fn stroke_trim_and_paint_alpha_survive_archive_and_export() {
    let mut doc = commands::Document::blank();
    let mut l = Layer::new("Trim", 0);
    l.kind = 2;
    l.w = 100;
    l.h = 50;
    l.filled = true;
    l.stroke = true;
    l.style.stroke_position = 1;
    for ms in [0, 1000] {
        for track in [5, 6, 18, 19] {
            let mut k = Key::capture(&l, ms);
            k.track = track;
            k.fill_alpha = ms / 10;
            k.stroke_alpha = 100 - ms / 10;
            k.trim_start = ms / 25;
            k.trim_end = 100 - ms / 25;
            l.style.keys.push(k);
        }
    }
    doc.layers.push(l);
    doc.order.push(0);
    let bytes = project::archive::encode(&doc).unwrap();
    let read = project::archive::read(std::io::Cursor::new(bytes)).unwrap();
    assert_eq!(frame(&read.layers, 0)[0].style.alpha, 0);
    let out = frame(&read.layers, 500);
    let s = &out[0].style;
    assert_eq!(
        (s.alpha, s.stroke_alpha, s.trim_start, s.trim_end),
        (50, 50, 20, 80)
    );
    assert!(s.corners.is_none());
    let svg = crate::export::document(&out, 1, None).unwrap().0;
    assert!(
        svg.contains(r#"stroke-dasharray="180 300" stroke-dashoffset="-60""#),
        "{svg}"
    );
    assert!(svg.contains(r#"stroke-opacity="0.5""#));
}
