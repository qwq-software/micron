use super::*;

const SIZE: f32 = 19.;

// Match the canvas transform, including uncommitted resize and drag samples.
pub(super) fn selection(ed: Editor) -> Option<[f32; 4]> {
    let mut range = [
        f32::INFINITY,
        f32::INFINITY,
        f32::NEG_INFINITY,
        f32::NEG_INFINITY,
    ];
    ed.layers.with(|ls| {
        for i in ed.ids() {
            let Some(l) = ls.get(i) else { continue };
            if !l.visible || l.page != ed.page.get() {
                continue;
            }
            let edges =
                layout::frame_edges(std::array::from_fn(|a| ed.display_axis(i, a)), l.angle);
            let (x, y) = ed.offset(i);
            for (a, delta) in [x, y].into_iter().enumerate() {
                range[a] = range[a].min(edges[a] as f32 + delta);
                range[a + 2] = range[a + 2].max(edges[a + 2] as f32 + delta);
            }
        }
    });
    range[0].is_finite().then_some(range)
}

// Steps follow 1, 2, 5 so label spacing stays bounded at intermediate zooms.
fn interval(z: f32) -> f32 {
    let target = 60. / z;
    let base = 10_f32.powf(target.log10().floor());
    [1., 2., 5., 10.]
        .into_iter()
        .map(|n| n * base)
        .find(|&n| n >= target)
        .unwrap_or(10. * base)
}
fn stripe(vertical: bool, start: f32, width: f32, depth: f32) -> View {
    let v = view().absolute();
    if vertical {
        v.top(px(start)).h(px(width)).right(px(0.)).w(px(depth))
    } else {
        v.left(px(start)).w(px(width)).bottom(px(0.)).h(px(depth))
    }
}
fn coordinate(vertical: bool, p: f32, n: f32, color: u32) -> View {
    let label = text(format!("{}", (n * 100.).round() / 100.))
        .text_size(px(9.))
        .text_color(rgb(tone(color)));
    let v = center().absolute();
    if vertical {
        v.top(px(p - 24.))
            .w(px(SIZE))
            .h(px(48.))
            .child(label.absolute().rotate(deg(-90.)))
    } else {
        v.left(px(p - 24.)).w(px(48.)).h(px(SIZE)).child(label)
    }
}
pub(super) fn bar(
    range: ui::element::Memo<Option<[f32; 4]>>,
    vertical: bool,
    len: f32,
    c: f32,
    z: f32,
) -> View {
    let step = interval(z);
    let minor = step / 5.;
    let first = ((c - len / 2. / z) / minor).ceil();
    let locate = move |n: f32| len / 2. + (n - c) * z;
    let v = view().absolute().bg(rgb(tone(PAPER))).overflow_hidden();
    let v = if vertical {
        v.w(px(SIZE)).h_full()
    } else {
        v.h(px(SIZE)).w_full()
    };
    let mut bar = v.child(stripe(vertical, 0., len, 1.).bg(rgb(tone(LINE))));
    for i in 0..=(len / (minor * z)).ceil() as usize {
        let k = first + i as f32;
        let n = k * minor;
        let p = locate(n).round();
        let major = k.rem_euclid(5.) == 0.;
        if p < SIZE || p > len {
            continue;
        }
        bar = bar.child(stripe(vertical, p, 1., if major { 5. } else { 3. }).bg(rgb(tone(LINE))));
        if major && p > SIZE + 24. && p < len - 24. {
            bar = bar.child(coordinate(vertical, p, n, MUTED));
        }
    }
    // Only replace the highlight on a pointer sample, never the ticks or pixel grid.
    bar.child(dynamic(move || {
        let overlay = view().absolute().w_full().h_full();
        let Some(edges) = range.get() else {
            return overlay;
        };
        let a = vertical as usize;
        let values = [edges[a], edges[a + 2]];
        let points = values.map(locate);
        let start = points[0].max(SIZE);
        let end = points[1].min(len);
        if start > end {
            return overlay;
        }
        let mut v = overlay.child(
            stripe(vertical, start, (end - start).max(1.), SIZE)
                .test_id(if vertical { "ruler-y" } else { "ruler-x" })
                .bg(rgba((tone(BLUE) << 8) | 0x30)),
        );
        let mut previous = None;
        for (p, n) in points.into_iter().zip(values) {
            if !(SIZE..=len).contains(&p) {
                continue;
            }
            if len > SIZE + 48. {
                let mid = p.clamp(SIZE + 24., len - 24.);
                if previous.is_none_or(|prev: f32| mid - prev >= 48.) {
                    v = v
                        .child(stripe(vertical, mid - 24., 48., SIZE).bg(rgb(tone(SELECT))))
                        .child(coordinate(vertical, mid, n, theme::focus()));
                    previous = Some(mid);
                }
            }
        }
        for p in points {
            if (SIZE..=len).contains(&p) {
                v = v.child(stripe(vertical, p.round().min(len - 1.), 1., 5.).bg(rgb(tone(BLUE))));
            }
        }
        v
    }))
}
#[test]
fn ruler_interval_scales_without_crowding() {
    for z in [0.01, 0.125, 0.5, 1., 2., 4., 8., 16., 64., 128.] {
        assert!((59.99..=150.).contains(&(interval(z) * z)));
    }
}
