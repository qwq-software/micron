use super::*;
use micron_vector::{Mirror, compound, screen};

fn positions(l: &Layer) -> Vec<[f32; 2]> {
    compound::nodes(l)
        .unwrap_or_default()
        .into_iter()
        .map(|p| {
            let (x, y) = screen(l, p, 1.);
            [l.exact(0) as f32 + x, l.exact(1) as f32 + y]
        })
        .collect()
}

fn move_nodes(ed: Editor, i: usize, axis: usize, value: Option<f32>, align: usize) {
    let l = ed.get(i);
    let ids = ed.vertices.get();
    if ids.is_empty() || !gestures::vector::writable(ed, i) {
        return;
    }
    let points = positions(&l);
    let mut low = f32::INFINITY;
    let mut high = f32::NEG_INFINITY;
    for &n in &ids {
        let Some(p) = points.get(n) else {
            return;
        };
        low = low.min(p[axis]);
        high = high.max(p[axis]);
    }
    let target = value.unwrap_or_else(|| [low, (low + high) * 0.5, high][align]);
    if !target.is_finite() || target.abs() > 1_000_000. {
        return;
    }
    apply_positions(ed, i, &l, &points, ids, axis, |_| target)
}

fn distribute(ed: Editor, i: usize, axis: usize) {
    if !gestures::vector::writable(ed, i) {
        return;
    }
    let l = ed.get(i);
    let p = positions(&l);
    let mut ids = ed.vertices.get();
    if ids.len() < 3 || ids.iter().any(|&n| n >= p.len()) {
        return;
    }
    ids.sort_by(|&a, &b| p[a][axis].total_cmp(&p[b][axis]));
    let start = p[ids[0]][axis];
    let step = (p[ids[ids.len() - 1]][axis] - start) / (ids.len() - 1) as f32;
    apply_positions(ed, i, &l, &p, ids, axis, |k| start + k as f32 * step)
}

fn apply_positions(
    ed: Editor,
    i: usize,
    l: &Layer,
    points: &[[f32; 2]],
    ids: Vec<usize>,
    axis: usize,
    target: impl Fn(usize) -> f32,
) {
    let mut offsets = vec![None; points.len()];
    for (k, n) in ids.into_iter().enumerate() {
        let d = target(k) - points[n][axis];
        if d.abs() > 0.0001 {
            offsets[n] = Some(if axis == 0 { (d, 0.) } else { (0., d) })
        }
    }
    if offsets.iter().any(Option::is_some)
        && let Some(next) = micron_vector::translate_nodes(l, |n| offsets.get(n).copied().flatten())
    {
        ed.edit(i, |l| *l = next);
    }
}

// Rounded rectangles may expose two tangent points per corner.
fn corners(l: &Layer, ids: &[usize]) -> Vec<usize> {
    if l.kind != 2 || !l.points.is_empty() || l.style.contours.is_some() {
        return vec![];
    }
    let r = l.radii();
    let mut result = vec![];
    let Some(points) = compound::nodes(l) else {
        return result;
    };
    for &n in ids {
        let Some(&(x, y)) = points.get(n) else {
            continue;
        };
        for (k, &radius) in r.iter().enumerate() {
            let dx = if k % 2 == 0 { x } else { 1. - x } * l.exact(2) as f32;
            let dy = if k < 2 { y } else { 1. - y } * l.exact(3) as f32;
            if (dx + dy - radius as f32).abs() < 0.001 && !result.contains(&k) {
                result.push(k);
            }
        }
    }
    result
}

fn value(ed: Editor, i: usize, axis: usize) -> String {
    let l = ed.display_layer(i);
    let ids = ed.vertices.get();
    let values: Vec<f32> = if axis == 2 {
        corners(&l, &ids)
            .iter()
            .map(|&k| l.radii()[k] as f32)
            .collect()
    } else {
        let p = compound::nodes(&l).unwrap_or_default();
        let origin = l.exact(axis) as f32;
        ids.iter()
            .filter_map(|&n| {
                p.get(n).map(|&node| {
                    let (x, y) = screen(&l, node, 1.);
                    origin + [x, y][axis]
                })
            })
            .collect()
    };
    match values.first() {
        None => String::new(),
        Some(first) if values.iter().any(|v| (v - first).abs() > 0.001) => tr("Mixed").into(),
        Some(first) => format!("{}", (first * 1000.).round() / 1000.),
    }
}
fn coordinate(ed: Editor, i: usize, axis: usize) -> View {
    let id = ["Vector X", "Vector Y", "Vector radius"][axis];
    let enabled = move || {
        if !gestures::vector::writable(ed, i) {
            return false;
        }
        if axis == 2 {
            !corners(&ed.get(i), &ed.vertices.get()).is_empty()
        } else {
            !ed.vertices.with(Vec::is_empty)
        }
    };
    let prefix = if axis == 2 {
        view().child(icon(glyph!("border-corners"), 16., MUTED))
    } else {
        view().child(label(["X", "Y"][axis]))
    };
    field()
        .w(move || px(ed.column()))
        .when(axis < 2, |v| {
            v.bg(move || rgb(tone(if enabled() { GRAY } else { PAPER })))
                .border_color(move || rgb(tone(if enabled() { GRAY } else { LINE })))
        })
        .child(prefix)
        .child(
            when(enabled, move || {
                input()
                    .test_id(id)
                    .flex_1()
                    .h(px(22.))
                    .text_size(px(11.))
                    .text_color(rgb(tone(INK)))
                    .value(move || value(ed, i, axis))
                    .on_submit(move |raw: &str| {
                        if !enabled() {
                            return;
                        }
                        let Ok(v) = raw.trim().parse::<f32>() else {
                            return;
                        };
                        if !v.is_finite() {
                            return;
                        }
                        if axis < 2 {
                            if raw.trim().starts_with('+') && v.abs() <= 1_000_000. {
                                let mut delta = [0., 0.];
                                delta[axis] = v;
                                gestures::vector::nudge(ed, i, delta[0], delta[1]);
                            } else {
                                move_nodes(ed, i, axis, Some(v), 0);
                            }
                            return;
                        }
                        let l = ed.get(i);
                        let mut r = l.radii();
                        let selected = corners(&l, &ed.vertices.get());
                        for &k in &selected {
                            r[k] = (v.round() as i32).clamp(0, l.w.min(l.h).max(0) / 2);
                        }
                        if r == l.radii() {
                            return;
                        }
                        ed.edit(i, |layer| layer.style.corners = Some(r));
                        let next = ed.get(i);
                        let count = compound::nodes(&next)
                            .unwrap_or_default()
                            .len()
                            .saturating_sub(1);
                        ed.vertices.set(
                            (0..count)
                                .filter(|&n| {
                                    corners(&next, &[n]).iter().any(|k| selected.contains(k))
                                })
                                .collect(),
                        );
                    })
            })
            .otherwise(move || {
                label(if axis == 2 { "0" } else { "" }).text_color(rgb(tone(MUTED)))
            }),
        )
}
pub(super) fn inspector(ed: Editor, i: usize) -> View {
    let align = move |n: usize, _: bool| move_nodes(ed, i, n / 3, None, n % 3);
    block()
        .test_id("Vector inspector")
        .child(title("Vector").h(px(44.)))
        .child(
            view()
                .gap(px(4.))
                .child(caption("Alignment"))
                .child(position::alignment(ed, align))
                .child(when(
                    move || ed.vertices.with(|v| v.len() >= 3),
                    move || {
                        row()
                            .gap(px(6.))
                            .child(caption("Distribute").flex_1())
                            .child(action(
                                "Distribute horizontally",
                                glyph!("spacing-x"),
                                move || distribute(ed, i, 0),
                            ))
                            .child(action(
                                "Distribute vertically",
                                glyph!("spacing-y"),
                                move || distribute(ed, i, 1),
                            ))
                    },
                ))
                .child(when(
                    move || compound::multiple(&ed.get(i)) && !ed.vertices.with(Vec::is_empty),
                    move || {
                        button()
                            .test_id("Select subpath")
                            .on_press(move || {
                                if let Some(&n) = ed.vertices.get().first()
                                    && let Some(range) = compound::contour_nodes(&ed.get(i), n)
                                {
                                    ed.vertices.set(range.collect())
                                }
                            })
                            .child(label("Select subpath"))
                    },
                ))
                .child(caption("Position").mt(px(4.)))
                .child(
                    row()
                        .gap(px(8.))
                        .child(coordinate(ed, i, 0))
                        .child(coordinate(ed, i, 1)),
                )
                .child(caption("Mirroring").mt(px(4.)))
                .child(
                    row()
                        .w(move || px(ed.column() * 2. + 8.))
                        .h(px(24.))
                        .bg(rgb(tone(GRAY)))
                        .rounded(px(5.))
                        .children(
                            [
                                (Mirror::None, "No mirroring", glyph!("mirror-none")),
                                (Mirror::Angle, "Mirror angle", glyph!("mirror-angle")),
                                (
                                    Mirror::Both,
                                    "Mirror angle and length",
                                    glyph!("mirror-both"),
                                ),
                            ]
                            .into_iter()
                            .map(move |(mode, id, svg)| {
                                let active = move || {
                                    ed.vertices.with(|ids| {
                                        if ids.is_empty() {
                                            return mode == Mirror::None;
                                        }
                                        ed.mirror.with(|map| {
                                            ids.iter().all(|&n| {
                                                map.get(&(i, n)).copied().unwrap_or_default()
                                                    == mode
                                            })
                                        })
                                    })
                                };
                                button()
                                    .test_id(id)
                                    .tooltip(tip(id))
                                    .flex_1()
                                    .h(px(24.))
                                    .rounded(px(5.))
                                    .border_1()
                                    .border_color(move || {
                                        rgb(tone(if active() { LINE } else { GRAY }))
                                    })
                                    .bg(move || rgb(tone(if active() { PAPER } else { GRAY })))
                                    .on_press(move || {
                                        let ids = ed.vertices.get();
                                        ed.mirror.update(|map| {
                                            for n in ids {
                                                map.insert((i, n), mode);
                                            }
                                        });
                                    })
                                    .child(dynamic(move || {
                                        icon(svg, 18., if active() { INK } else { MUTED })
                                    }))
                            }),
                        ),
                )
                .child(caption("Corner radius").mt(px(4.)))
                .child(coordinate(ed, i, 2)),
        )
}
