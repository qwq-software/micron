use crate::{Layer, closed, compound, geometry, path_copy};
pub fn split_segment(layer: &mut Layer, n: usize, t: f32) {
    if n >= layer.points.len().saturating_sub(1) {
        return;
    }
    let (a, d) = (layer.points[n], layer.points[n + 1]);
    let mid = |(x, y): (f32, f32), (u, v): (f32, f32)| (x * (1. - t) + u * t, y * (1. - t) + v * t);
    let mut point = mid(a, d);
    if let Some(curves) = &mut layer.style.curves {
        for (key, handles) in curves.split_off(&(n + 1)) {
            curves.insert(key + 1, handles);
        }
        if let Some([x, y, u, v]) = curves.remove(&n) {
            let (ab, bc, cd) = (mid(a, (x, y)), mid((x, y), (u, v)), mid((u, v), d));
            let (left, right) = (mid(ab, bc), mid(bc, cd));
            point = mid(left, right);
            curves.insert(n, [ab.0, ab.1, left.0, left.1]);
            curves.insert(n + 1, [right.0, right.1, cd.0, cd.1]);
        }
    }
    for (a, b, _) in &mut layer.style.regions {
        *a += usize::from(*a > n);
        *b += usize::from(*b > n);
    }
    layer.points.insert(n + 1, point);
}
pub fn reverse_path(layer: &mut Layer) {
    if layer.points.len() < 2 {
        return;
    }
    layer.points.reverse();
    let end = layer.points.len() - 1;
    for (a, b, _) in &mut layer.style.regions {
        (*a, *b) = (end - *b, end - *a);
    }
    let last = layer.points.len() - 2;
    if let Some(curves) = layer.style.curves.take() {
        layer.style.curves = Some(
            curves
                .into_iter()
                .map(|(i, [x, y, u, v])| (last - i, [u, v, x, y]))
                .collect(),
        );
    }
}
pub fn erased(source: &Layer, ids: &[usize]) -> Option<Layer> {
    if compound::multiple(source) {
        return compound::edit(source, ids, None);
    }
    let mut l = path_copy(source.clone())?;
    let points = std::mem::take(&mut l.points);

    let looped = closed(&points);
    let count = points.len() - usize::from(looped);
    let mut keep: Vec<_> = (0..count).filter(|n| !ids.contains(n)).collect();
    if keep.len() == count
        || keep.len() < if looped || l.filled { 3 } else { 2 }
        || !l.style.regions.is_empty()
        || !l.style.face_fills.is_empty()
    {
        return None;
    }
    if looped {
        keep.push(if keep[0] == 0 { count } else { keep[0] });
    }
    l.points = keep.iter().map(|&n| points[n]).collect();

    if let Some(old) = l.style.curves.take() {
        let mut curves = std::collections::BTreeMap::new();
        for (k, pair) in keep.windows(2).enumerate() {
            if pair[1] == pair[0] + 1
                && let Some(a) = old.get(&pair[0])
            {
                curves.insert(k, *a);
            }
        }
        if !curves.is_empty() {
            l.style.curves = Some(curves)
        }
    }

    geometry::rebox(&mut l)?;
    Some(l)
}
pub fn cut(source: &Layer, n: usize) -> Option<Layer> {
    let mut l = path_copy(source.clone())?;
    if !closed(&l.points)
        || l.points.len() < 3
        || n >= l.points.len() - 1
        || !l.style.regions.is_empty()
        || !l.style.face_fills.is_empty()
    {
        return None;
    }
    l.points.pop();
    let len = l.points.len();
    l.points.rotate_left((n + 1) % len);
    if !l.stroke {
        l.style.stroke_color = l.fill;
        l.style.stroke_alpha = l.style.alpha;
        l.stroke = true
    }
    l.filled = false;
    if let Some(old) = l.style.curves.take() {
        let curves: std::collections::BTreeMap<_, _> = old
            .into_iter()
            .filter(|(k, _)| *k < len && *k != n)
            .map(|(k, v)| ((k + len - n - 1) % len, v))
            .collect();
        l.style.curves = (!curves.is_empty()).then_some(curves);
    }
    Some(l)
}
