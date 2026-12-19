//! Width stops in visible path order, shared by pointer gestures and transactions.
use crate::Layer;
use micron_document::document::Style;
use std::collections::BTreeMap;

// Keys are arc lengths in ten-thousandths, widths are percentages of the base stroke.
// Always edit in visible path order, even when the stored preset was reversed.
pub type WidthPoints = BTreeMap<u16, u16>;
/// Editable strokes require one unbranched centerline.
pub fn editable(l: &Layer) -> bool {
    !l.instance
        && !l.locked
        && l.style.bitmap.is_none()
        && l.stroke
        && l.style.regions.is_empty()
        && l.supports_profile()
}

pub fn points(l: &Layer) -> WidthPoints {
    let s = &l.style;
    if s.width_profile == 0 {
        return WidthPoints::new();
    }
    if s.width_profile == 6 && !s.width_points.is_empty() {
        return s
            .width_points
            .iter()
            .map(|(&k, &v)| {
                (
                    if s.width_reversed {
                        10000u16.saturating_sub(k)
                    } else {
                        k
                    },
                    v,
                )
            })
            .collect();
    }
    (0..=4)
        .map(|j| (j * 2500, (100. * s.width_at(j as f64 / 4.)).round() as u16))
        .collect()
}
pub fn apply(l: &mut Layer, map: WidthPoints) {
    l.style.width_profile = if map.is_empty() { 0 } else { 6 };
    l.style.width_points = map;
    l.style.width_reversed = false;
}
pub fn base(l: &Layer) -> f32 {
    l.style.weight.max(1) as f32
}
pub fn set_width(
    map: &mut WidthPoints,
    keys: &[u16],
    pixels: f32,
    base: f32,
) -> Result<(), &'static str> {
    if !base.is_finite()
        || base <= 0.
        || keys.iter().any(|&k| k > 10000)
        || !(0.0..=4. * base).contains(&pixels)
        || map.len() + keys.iter().filter(|k| !map.contains_key(k)).count()
            > Style::MAX_WIDTH_POINTS
    {
        return Err("Invalid width or point limit");
    }
    for &k in keys {
        map.insert(k, (pixels * 100. / base).round() as u16);
    }
    Ok(())
}
/// A single translation for the entire selection keeps relative spacing intact.
/// Stop the group at the first unselected neighbour, including between selected points.
pub fn shift(map: &WidthPoints, keys: &[u16], delta: i32) -> (WidthPoints, Vec<u16>) {
    if keys.iter().any(|k| !map.contains_key(k))
        || map.last_key_value().is_some_and(|(&key, _)| key > 10000)
    {
        return (map.clone(), keys.to_vec());
    }
    let mut rest = map.clone();
    for k in keys {
        rest.remove(k);
    }
    let mut d = delta;
    for &k in keys {
        let lo = rest.range(..k).next_back().map_or(0, |(&t, _)| t + 1);
        let hi = rest.range(k..).next().map_or(10000, |(&t, _)| t - 1);
        d = d.clamp(lo as i32 - k as i32, hi as i32 - k as i32);
    }
    let moved = keys
        .iter()
        .map(|&k| {
            let t = (k as i32 + d) as u16;
            rest.insert(t, map[&k]);
            t
        })
        .collect();
    (rest, moved)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn invalid_width_edits_leave_the_profile_unchanged() {
        let original = WidthPoints::from([(100, 50)]);
        for (key, px, weight) in [
            (10001, 2., 1.),
            (250, 1., 0.),
            (500, 5., 1.),
            (750, f32::NAN, 1.),
        ] {
            let mut map = original.clone();
            assert!(set_width(&mut map, &[100, key], px, weight).is_err());
            assert_eq!(map, original);
        }
    }
    #[test]
    fn moving_a_selection_does_not_cross_a_middle_stop() {
        let map = WidthPoints::from([(1000, 10), (2000, 20), (3000, 30)]);
        for (d, expected) in [(-3000, [1, 2001]), (3000, [1999, 3999])] {
            let (next, keys) = shift(&map, &[1000, 3000], d);
            assert_eq!(keys, expected);
            assert_eq!(next[&2000], 20);
        }
    }
}
