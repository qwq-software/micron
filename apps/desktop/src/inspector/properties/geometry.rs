use super::*;
#[cfg(test)]
use micron_vector::{reverse_path, split_segment};
fn parse_tracks(s: &str) -> Option<Vec<i32>> {
    let tokens = s.split_whitespace().take(129).collect::<Vec<_>>();
    if tokens.len() > 128 {
        return None;
    }
    tokens
        .into_iter()
        .map(|v| {
            if v.eq_ignore_ascii_case("auto") || v.eq_ignore_ascii_case("a") {
                Some(-1)
            } else if let Some(fr) = v.strip_suffix("fr") {
                fr.parse::<i32>()
                    .ok()
                    .filter(|n| (1..=100).contains(n))
                    .map(|n| -n)
            } else {
                v.strip_suffix("px")
                    .unwrap_or(v)
                    .parse::<i32>()
                    .ok()
                    .filter(|n| (1..=10000).contains(n))
            }
        })
        .collect()
}
pub(super) fn grid_tracks(ed: Editor, i: usize) -> View {
    let mut v = view().gap(px(5.));
    for (a, id) in ["Column tracks", "Row tracks"].into_iter().enumerate() {
        let invalid = signal(false);
        let value = move || {
            let layer = ed.get(i);
            let Some(tracks) = &layer.style.tracks else {
                return String::new();
            };
            // Match the solver's column count and implicit 1fr tracks without
            // discarding explicit sizes during a temporary column reduction.
            let axis = &tracks[a];
            let count = if a == 0 && !axis.is_empty() {
                layer.style.columns.clamp(1, 128) as usize
            } else {
                axis.len()
            };
            (0..count)
                .map(|k| {
                    let t = axis.get(k).copied().unwrap_or(-1);
                    if t < 0 {
                        format!("{}fr", -t)
                    } else {
                        format!("{t}px")
                    }
                })
                .collect::<Vec<_>>()
                .join(" ")
        };
        v = v
            .child(caption(id))
            .child(
                field()
                    .child(
                        icon(glyph!("grid-columns"), 14., MUTED).rotate(deg(if a == 1 {
                            90.
                        } else {
                            0.
                        })),
                    )
                    .child(
                        input()
                            .test_id(id)
                            .flex_1()
                            .text_size(px(11.))
                            .text_color(rgb(tone(INK)))
                            .placeholder("80px 1fr 2fr")
                            .value(value)
                            .on_submit(move |s: &str| {
                                let Some(ts) = parse_tracks(s) else {
                                    invalid.set(true);
                                    return;
                                };
                                invalid.set(false);
                                ed.edit(i, |l| {
                                    let mut tracks = l.style.tracks.take().unwrap_or_default();
                                    if a == 0 && !ts.is_empty() {
                                        l.style.columns = ts.len() as i32
                                    }
                                    tracks[a] = ts;
                                    l.style.tracks =
                                        tracks.iter().any(|v| !v.is_empty()).then_some(tracks)
                                })
                            }),
                    ),
            )
            .child(when(
                move || invalid.get(),
                || label(tr("Use 80px Auto 2fr")).text_color(rgb(0xe04842)),
            ));
    }
    v
}
// de Casteljau at t=1/2 keeps the two new cubics on the original path.
#[cfg(test)]
fn insert_midpoint(layer: &mut Layer, n: usize) {
    split_segment(layer, n, 0.5)
}
#[test]
fn shared_region_edges_follow_split_and_reverse() {
    let mut l = Layer::new("Vector", 0);
    l.kind = 3;
    l.stroke = true;
    l.points = vec![(0., 0.), (1., 0.), (1., 1.), (0., 1.)];
    l.style.regions = vec![(0, 2, Some(0xff1122)), (0, 3, Some(0x334455))];
    insert_midpoint(&mut l, 1);
    reverse_path(&mut l);
    assert_eq!(
        l.style.regions,
        [(1, 4, Some(0xff1122)), (0, 4, Some(0x334455))]
    );
    let xml = export::document_in(&[l], 1, None, None).unwrap().0;
    assert!(xml.contains("#FF1122") && xml.contains("#334455"));
}
#[test]
fn grid_track_input() {
    assert_eq!(parse_tracks("80px 1fr 2fr"), Some(vec![80, -1, -2]));
    assert_eq!(parse_tracks("A Auto auto a"), Some(vec![-1; 4]));
    assert!(parse_tracks(&"1fr ".repeat(129)).is_none());
    for bad in ["80 0fr", "-2", "auto1", "3rem"] {
        assert!(parse_tracks(bad).is_none())
    }
}

#[test]
fn split_and_reverse_mixed_path_preserves_cubic_geometry() {
    let mut layer = Layer::new("Path", 0);
    layer.points = vec![(0., 0.), (1., 0.), (1., 1.), (0., 1.)];
    let end = [0.75, 0.5, 0.25, 0.5];
    layer.style.curves = Some([(0, [0., 1., 1., 1.]), (2, end)].into());
    insert_midpoint(&mut layer, 0);
    assert_eq!(layer.points[1], (0.5, 0.75));
    let curves = layer.style.curves.as_ref().unwrap();
    assert_eq!(curves[&0], [0., 0.5, 0.25, 0.75]);
    assert_eq!(curves[&1], [0.75, 0.75, 1., 0.5]);
    assert_eq!(curves[&3], end);
    insert_midpoint(&mut layer, 2);
    assert_eq!(layer.points[3], (1., 0.5));
    let original = layer.clone();
    reverse_path(&mut layer);
    assert_eq!(
        layer.style.curves.as_ref().unwrap()[&0],
        [0.25, 0.5, 0.75, 0.5]
    );
    reverse_path(&mut layer);
    assert!(layer == original);
}
