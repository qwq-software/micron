pub use crate::document::Paint;
use crate::*;
pub fn stack(l: &Layer, id: usize, shadow: bool, shape: &str) -> String {
    let mut s = String::new();
    for (n, p) in l.style.paints.iter().enumerate() {
        if p.hidden || p.kind == 1 || (p.kind == 2) != shadow {
            continue;
        }
        let color = format!("#{:06x}", p.color);
        let mut filter = String::new();
        if shadow && p.blur > 0 {
            s += &format!(
                r#"<defs><filter id="extra{id}_{n}" x="-100%" y="-100%" width="300%" height="300%"><feGaussianBlur stdDeviation="{}"/></filter></defs>"#,
                p.blur as f32 / 2.
            );
            filter = format!(r#"filter="url(#extra{id}_{n})""#);
        }
        s += &format!(
            r#"<g {filter} transform="translate({} {})" fill="{color}" stroke="none" fill-opacity="1" opacity="{}">{shape}</g>"#,
            if shadow { p.x } else { 0 },
            if shadow { p.y } else { 0 },
            p.alpha as f32 / 100.
        )
    }
    s
}
pub fn styled(l: &Layer) -> bool {
    let s = &l.style;
    (l.filled && s.bitmap.is_some() && (l.kind == 7 || l.has_vector_path()))
        || micron_export::shape::aligned_outline(l)
        || (l.stroke
            && (s.trim_start != 0
                || s.trim_end != 100
                || s.stroke_side != 0
                || s.stroke_join != 0
                || s.stroke_dash.is_some()
                || (s.width_profile != 0 && l.supports_profile())))
        || s.corner_smoothing > 0 && l.radii().iter().any(|&r| r > 0)
        || !s.face_fills.is_empty()
        || !s.regions.is_empty()
        || s.contours.is_some()
        || !l.content.is_empty()
        || !s.runs.is_empty()
        || !s.paints.is_empty()
        || (l.filled && s.gradient == 2)
        || !s.stops.is_empty()
        || !s.stop_alpha.is_empty()
        || s.gradient_angle != 0
        || s.text_align != [1, 1]
        || s.decoration != 0
        || s.image_mode == 4
}
pub fn render(l: &Layer, ed: Editor) -> View {
    let mut copy = l.clone();
    copy.x = 0;
    copy.y = 0;
    copy.parent = None;
    copy.angle = 0;
    copy.opacity = 100;
    copy.shadow = false;
    copy.flip_x = false;
    copy.flip_y = false;
    copy.style.subpixels[0] = (0, 0);
    copy.style.subpixels[1] = (0, 0);
    let mut v = center()
        .flex_1()
        .scale_x(if l.flip_x { -1. } else { 1. })
        .scale_y(if l.flip_y { -1. } else { 1. });
    if let Ok((xml, w, h, (x, y))) = export::document_in(&[copy], 1, None, None) {
        v = v.child(
            svg(ImageSrc::svg_markup(&export::preview_markup(xml)))
                .when(!l.style.face_fills.is_empty(), |v| {
                    v.test_id(&format!("painted-faces-{}", l.style.face_fills.len()))
                })
                .absolute()
                .left(move || px(x as f32 * ed.zoom_factor()))
                .top(move || px(y as f32 * ed.zoom_factor()))
                .w(move || px(w as f32 * ed.zoom_factor()))
                .h(move || px(h as f32 * ed.zoom_factor()))
                .pointer_events(PointerEvents::None),
        )
    }
    v
}
#[test]
fn export_tracks_layer_order_text_and_gradient() {
    let mut l = Layer::new("Sample", 0);
    l.filled = true;
    l.style.gradient = 1;
    l.style.stops = vec![(80, 0x112233), (30, 0xabcdef)];
    l.style.gradient_angle = 42;
    l.content = "First\nSecond".into();
    l.style.max_lines = 1;
    l.style.text_align = [0, 0];
    l.style.decoration = 1;
    l.style.paints.push(Paint {
        kind: 1,
        color: 0x442211,
        alpha: 75,
        width: 5,
        x: 0,
        y: 0,
        blur: 0,
        hidden: false,
    });
    let (s, _, _) = export::document(&[l], 1, None).unwrap();
    assert!(s.find("30%").unwrap() < s.find("80%").unwrap());
    assert!(
        s.contains("rotate(42 ")
            && s.contains("#442211")
            && s.contains("underline")
            && s.contains("First")
            && !s.contains("Second")
    );
}

pub use crate::document::Run;
pub fn selection(ed: Editor, i: usize, s: &ui::element::Selection) {
    if s.start >= s.end {
        return;
    }
    let l = ed.get(i);
    let mut unit = 0;
    let mut range = [0, l.content.len()];
    for (n, c) in l.content.char_indices() {
        if unit == s.start {
            range[0] = n
        }
        if unit == s.end {
            range[1] = n;
            break;
        }
        unit += c.len_utf16() as u32;
    }
    if unit >= s.end {
        ed.ui.range.set(Some((i, range[0], range[1])))
    }
}
pub fn segments<'a>(l: &'a Layer, line: &'a str) -> Vec<(&'a str, Option<&'a Run>)> {
    if l.style.runs.is_empty() {
        return vec![(line, None)];
    }
    let offset = (line.as_ptr() as usize).wrapping_sub(l.content.as_ptr() as usize);
    if offset > l.content.len() {
        return vec![(line, None)];
    }
    let end = offset + line.len();
    let mut cuts = Vec::new();
    let mut covering = None;
    for r in &l.style.runs {
        if r.end <= offset || r.start >= end {
            continue;
        }
        if r.start <= offset && r.end >= end {
            covering = Some(r);
            continue;
        }
        for n in [r.start, r.end] {
            if n > offset && n < end && line.is_char_boundary(n - offset) {
                cuts.push(n - offset)
            }
        }
    }
    if cuts.is_empty() && !line.is_empty() {
        return vec![(line, covering)];
    }
    cuts.extend([0, line.len()]);
    cuts.sort_unstable();
    cuts.dedup();
    cuts.windows(2)
        .map(|pair| {
            let at = offset + pair[0];
            (
                &line[pair[0]..pair[1]],
                l.style
                    .runs
                    .iter()
                    .rev()
                    .find(|r| r.start <= at && at < r.end),
            )
        })
        .collect()
}
#[test]
fn range_with_unicode() {
    let mut l = Layer::new("T", 0);
    l.content = "a设计b".into();
    l.style.runs.push(Run {
        start: 1,
        end: 7,
        color: 0xaa0011,
        family: 1,
        weight: 700,
    });
    let parts = segments(&l, &l.content);
    assert_eq!(parts[1].0, "设计");
    let (svg, _, _) = export::document(&[l], 1, None).unwrap();
    assert!(svg.contains("#AA0011") && svg.contains(">设计</tspan>"))
}

// Map the single contiguous edit made by the native input to UTF-8 spans.
pub fn adjust_runs(runs: &mut Vec<Run>, old: &str, new: &str) {
    if old == new {
        return;
    }
    let prefix = old
        .chars()
        .zip(new.chars())
        .take_while(|(a, b)| a == b)
        .map(|(a, _)| a.len_utf8())
        .sum::<usize>();
    let suffix = old[prefix..]
        .chars()
        .rev()
        .zip(new[prefix..].chars().rev())
        .take_while(|(a, b)| a == b)
        .map(|(a, _)| a.len_utf8())
        .sum::<usize>();
    let old_end = old.len() - suffix;
    let new_end = new.len() - suffix;
    runs.retain_mut(|r| {
        if r.start >= old_end {
            r.start = r.start - old_end + new_end
        } else if r.start > prefix {
            r.start = prefix
        }
        if r.end > old_end {
            r.end = r.end - old_end + new_end
        } else if r.end > prefix {
            r.end = new_end
        }
        r.start < r.end && new.is_char_boundary(r.start) && new.is_char_boundary(r.end)
    })
}
#[test]
fn run_offsets_follow_insert_and_delete() {
    let mut runs = vec![Run {
        start: 1,
        end: 7,
        color: 0,
        family: 0,
        weight: 600,
    }];
    adjust_runs(&mut runs, "a设计b", "⭐a设计b");
    assert_eq!((runs[0].start, runs[0].end), (4, 10));
    adjust_runs(&mut runs, "⭐a设计b", "⭐ab");
    assert!(runs.is_empty())
}

// Render only the subject through its vector clip chain. Each sibling retains
// its own hit target and selection handles. Rectangular ancestors clip natively.
fn mask_layers(ed: Editor, i: usize, mut subject: Layer) -> Vec<Layer> {
    let animated = ed.motion.sampling();
    let origin = if animated {
        let k = motion::world_pose(ed, i);
        [k.x as f64, k.y as f64]
    } else {
        let l = ed.get(i);
        [l.exact(0), l.exact(1)]
    };
    subject.style.subpixels[0] = (0, 0);
    subject.style.subpixels[1] = (0, 0);
    let mut next = subject.parent.take();
    let mut layers = vec![subject];
    let unclipped = ed.in_unclipped_branch(i);
    while let Some(id) = next {
        if unclipped && !ed.in_unclipped_branch(id) {
            break;
        }
        let mut m = ed.motion.preview_layer(id).unwrap_or_else(|| ed.get(id));
        next = m.parent.take();
        if !m.clip || m.style.contours.is_none() {
            continue;
        }
        if animated {
            let k = motion::world_pose(ed, id);
            (m.x, m.y, m.w, m.h, m.angle) = (k.x, k.y, k.w, k.h, k.angle);
            m.style.subpixels = Default::default();
        }
        m.translate_precise(-origin[0], -origin[1]);
        m.opacity = 0;
        m.shadow = false;
        m.style.paints.clear();
        m.content.clear();
        let n = layers.len();
        layers[n - 1].parent = Some(n);
        layers.push(m);
    }
    layers
}
// Compare the resolved mask stack before generating SVG. Unrelated edits must
// not replace the native SVG node or discard its rasterized backing image.
pub fn masked(ed: Editor, i: usize, subject: Layer) -> View {
    let stack = computed(move || mask_layers(ed, i, subject.clone()));
    view().flex_1().child(dynamic(move || {
        stack.with(|layers| {
            let mut v = view().flex_1();
            if let Ok((xml, w, h, (x, y))) = export::document_in(layers, 1, None, None) {
                v = v.child(
                    svg(ImageSrc::svg_markup(&export::preview_markup(xml)))
                        .absolute()
                        .left(move || px(x as f32 * ed.zoom_factor()))
                        .top(move || px(y as f32 * ed.zoom_factor()))
                        .w(move || px(w as f32 * ed.zoom_factor()))
                        .h(move || px(h as f32 * ed.zoom_factor()))
                        .pointer_events(PointerEvents::None),
                );
            }
            v
        })
    }))
}

#[test]
#[ignore = "manual rich text timing"]
fn rich_text_timing() {
    let mut l = Layer::new("Text", 0);
    for n in 0..256 {
        let start = l.content.len();
        l.content.push_str("设计👩‍💻 Cafe\u{301} 2026 ");
        l.style.runs.push(Run {
            start,
            end: l.content.len(),
            color: n,
            family: 0,
            weight: 500,
        });
    }
    let t = std::time::Instant::now();
    for _ in 0..20 {
        for run in &l.style.runs {
            let parts = segments(&l, &l.content[run.start..run.end]);
            assert_eq!(parts.len(), 1);
            assert_eq!(parts[0].1.unwrap().color, run.color);
        }
    }
    eprintln!("rich segments {:?}", t.elapsed());
}

#[test]
fn overlapping_runs_keep_last_style_at_utf8_boundaries() {
    let mut l = Layer::new("Text", 0);
    l.content = "A设计B".into();
    let base = Run {
        start: 0,
        end: 8,
        color: 1,
        family: 0,
        weight: 400,
    };
    l.style.runs = vec![
        base.clone(),
        Run {
            start: 1,
            end: 7,
            color: 2,
            ..base
        },
    ];
    let parts = segments(&l, &l.content);
    assert_eq!(
        parts
            .iter()
            .map(|(s, r)| (*s, r.unwrap().color))
            .collect::<Vec<_>>(),
        [("A", 1), ("设计", 2), ("B", 1)]
    );
    assert_eq!(segments(&l, &l.content[1..4])[0].1.unwrap().color, 2);
    l.style.runs.reverse();
    assert_eq!(segments(&l, &l.content[1..4])[0].1.unwrap().color, 1);
}
