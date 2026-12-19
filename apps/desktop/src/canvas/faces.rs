//! Planar faces are derived, never inserted into the editable path. Rebuild
//! only on a paint click or when rendering a layer with painted faces.
use crate::*;
use std::collections::{HashMap, HashSet};
type P = [f64; 2];
fn sub(a: P, b: P) -> P {
    [a[0] - b[0], a[1] - b[1]]
}
fn cross(a: P, b: P) -> f64 {
    a[0] * b[1] - a[1] * b[0]
}
fn lerp(a: P, b: P, t: f64) -> P {
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]
}
fn edges(l: &Layer) -> Option<Vec<(P, P)>> {
    if !(3..=513).contains(&l.points.len())
        || l.style.contours.is_some()
        || l.style.bitmap.is_some()
    {
        return None;
    }
    let point = |(x, y): (f32, f32)| [x as f64, y as f64];
    let mut lines = vec![];
    for (i, pair) in l.points.windows(2).enumerate() {
        let (a, b) = (point(pair[0]), point(pair[1]));
        if let Some(&[x, y, u, v]) = l.style.curves.as_ref().and_then(|m| m.get(&i)) {
            let (c, d) = (point((x, y)), point((u, v)));
            let mut last = a;
            for k in 1..=16 {
                let t = k as f64 / 16.;
                let mid = lerp(c, d, t);
                let next = lerp(lerp(lerp(a, c, t), mid, t), lerp(mid, lerp(d, b, t), t), t);
                lines.push((last, next));
                last = next;
            }
        } else {
            lines.push((a, b))
        }
    }
    if l.filled {
        lines.push((point(*l.points.last()?), point(l.points[0])))
    }
    for &(a, b, _) in &l.style.regions {
        lines.push((point(*l.points.get(a)?), point(*l.points.get(b)?)))
    }
    lines.retain(|(a, b)| a != b);
    (lines.len() <= 512).then_some(lines)
}
// Geometry is normalized, so moving, resizing and recoloring copies of an
// asset must not repeat intersection splitting. Compare actual edges rather
// than relying on layer identity or a hash that could survive an undo.
use std::rc::Rc;
type Rings = Rc<Vec<Vec<P>>>;
struct Mesh {
    lines: Vec<(P, P)>,
    rings: Rings,
}
thread_local! {static RECENT:std::cell::RefCell<Vec<Mesh>>=const{std::cell::RefCell::new(Vec::new())};}
fn faces(l: &Layer) -> Option<Rings> {
    let lines = edges(l)?;
    RECENT.with_borrow_mut(|cache| {
        if let Some(pos) = cache.iter().rposition(|m| m.lines == lines) {
            let hit = cache.remove(pos);
            let rings = Rc::clone(&hit.rings);
            cache.push(hit);
            return Some(rings);
        }
        let rings = Rc::new(split(&lines)?);
        if rings.iter().map(Vec::len).sum::<usize>() <= 4096 {
            if cache.len() >= 8 {
                cache.remove(0);
            }
            cache.push(Mesh {
                lines,
                rings: Rc::clone(&rings),
            });
        }
        Some(rings)
    })
}
fn split(lines: &[(P, P)]) -> Option<Vec<Vec<P>>> {
    let mut cuts = vec![vec![0., 1.]; lines.len()];
    let mut count = 0;
    for (i, &(a, b)) in lines.iter().enumerate() {
        let r = sub(b, a);
        for (j, &(c, d)) in lines.iter().enumerate().skip(i + 1) {
            if a[0].max(b[0]) < c[0].min(d[0])
                || c[0].max(d[0]) < a[0].min(b[0])
                || a[1].max(b[1]) < c[1].min(d[1])
                || c[1].max(d[1]) < a[1].min(b[1])
            {
                continue;
            }
            let s = sub(d, c);
            let den = cross(r, s);
            let delta = sub(c, a);
            if den.abs() < 1e-14 {
                if cross(delta, r).abs() > 1e-14 {
                    continue;
                }
                for (idx, origin, v, ends) in [(i, a, r, [c, d]), (j, c, s, [a, b])] {
                    let axis = usize::from(v[1].abs() > v[0].abs());
                    for p in ends {
                        let t = (p[axis] - origin[axis]) / v[axis];
                        if t > 0. && t < 1. {
                            cuts[idx].push(t);
                            count += 1;
                        }
                    }
                }
            } else {
                let t = cross(delta, s) / den;
                let u = cross(delta, r) / den;
                if (-1e-9..=1.000000001).contains(&t) && (-1e-9..=1.000000001).contains(&u) {
                    cuts[i].push(t.clamp(0., 1.));
                    cuts[j].push(u.clamp(0., 1.));
                    count += 2;
                }
            }
            if count > 16384 {
                return None;
            }
        }
    }
    let mut points = vec![];
    let mut ids = HashMap::new();
    let mut adj: Vec<Vec<usize>> = vec![];
    for ((a, b), mut ts) in lines.iter().copied().zip(cuts) {
        ts.sort_by(f64::total_cmp);
        let mut prev = None;
        for t in ts {
            let p = lerp(a, b, t);
            let key = p.map(|v| (v * 1e7).round() as i64);
            let k = *ids.entry(key).or_insert_with(|| {
                points.push(p);
                adj.push(vec![]);
                points.len() - 1
            });
            if let Some(j) = prev
                && j != k
            {
                adj[k].push(j);
                adj[j].push(k)
            }
            prev = Some(k);
        }
    }
    // At every vertex, take the preceding angular neighbour of the incoming
    // twin. This visits each directed edge once, including dangling branches.
    let mut next = HashMap::new();
    for (i, ns) in adj.iter_mut().enumerate() {
        let angle = |j: usize| {
            let [x, y] = sub(points[j], points[i]);
            y.atan2(x)
        };
        ns.sort_by(|&j, &k| angle(j).total_cmp(&angle(k)).then(j.cmp(&k)));
        ns.dedup();
        for (k, &j) in ns.iter().enumerate() {
            next.insert((j, i), ns[(k + ns.len() - 1) % ns.len()]);
        }
    }
    let mut seen = HashSet::new();
    let mut out = vec![];
    for (i, ns) in adj.iter().enumerate() {
        for &j in ns {
            let mut ring = vec![];
            let mut area = 0.;
            let mut edge = (i, j);
            while seen.insert(edge) {
                let (a, b) = edge;
                ring.push(points[a]);
                area += cross(points[a], points[b]);
                edge = (b, next[&edge]);
            }
            if area > 1e-12 {
                out.push(ring)
            }
        }
    }
    Some(out)
}
pub(crate) fn contains(ring: &[P], [x, y]: P) -> bool {
    let mut inside = false;
    let Some(mut a) = ring.last().copied() else {
        return false;
    };

    for &b in ring {
        if (a[1] > y) != (b[1] > y) && x < (b[0] - a[0]) * (y - a[1]) / (b[1] - a[1]) + a[0] {
            inside = !inside
        }
        a = b;
    }
    inside
}
pub(crate) fn paint(ed: Editor, i: usize, x: f32, y: f32) {
    let l = ed.get(i);
    if l.locked || ed.ancestors_match(i, |_, p| p.locked) {
        return;
    }
    let z = ed.zoom_factor() as f64;
    let (w, h) = (l.exact(2), l.exact(3));
    let (dx, dy) = (x as f64 / z - w / 2., y as f64 / z - h / 2.);
    let (s, c) = (l.angle as f64).to_radians().sin_cos();
    let seed = [
        0.5 + (c * dx + s * dy) / w * if l.flip_x { -1. } else { 1. },
        0.5 + (c * dy - s * dx) / h * if l.flip_y { -1. } else { 1. },
    ];
    if !seed.iter().all(|v| (0.0..=1.0).contains(v)) {
        return;
    }
    let mut l = l;
    if ed.vector.get() == Some(i)
        && l.points.is_empty()
        && let Some(points) = micron_vector::editable_points(&l)
    {
        micron_vector::set_path(&mut l, points);
    }
    match toggle(&mut l, seed) {
        Ok(()) => ed.edit(i, |layer| *layer = l),
        Err(msg) => ed.notify(msg),
    }
}
pub(crate) fn toggle(l: &mut Layer, seed: P) -> Result<(), &'static str> {
    let rings = faces(l).ok_or("No closed region")?;
    let ring = rings
        .iter()
        .find(|r| contains(r, seed))
        .ok_or("No closed region")?;
    let existing = l.style.face_fills.iter().any(|(p, _)| contains(ring, *p));
    if !existing && l.style.face_fills.len() >= 128 {
        return Err("Too many painted regions");
    }
    l.style.face_fills.retain(|(p, _)| !contains(ring, *p));
    if !existing {
        l.style.face_fills.push((seed, BLUE))
    }
    Ok(())
}
pub(crate) fn markup(l: &Layer, out: &mut String) {
    use std::fmt::Write;
    if l.style.face_fills.is_empty() {
        return;
    }
    let Some(rings) = faces(l) else { return };
    for ring in rings.iter() {
        if let Some((_, color)) = l
            .style
            .face_fills
            .iter()
            .rev()
            .find(|(p, _)| contains(ring, *p))
        {
            let _ = write!(
                out,
                r##"<polygon stroke="none" fill="#{color:06X}" points=""##
            );
            for [x, y] in ring {
                let _ = write!(out, "{},{} ", x * l.w as f64, y * l.h as f64);
            }
            out.push_str("\"/>");
        }
    }
}
#[test]
fn crossing_edges_split_into_independent_faces() {
    let mut l = Layer::new("mesh", 0);
    l.filled = false;
    l.points = vec![(0., 0.), (1., 0.), (1., 1.), (0., 1.)];
    assert!(faces(&l).unwrap().is_empty());
    l.style.regions = vec![(0, 3, None), (0, 2, None), (1, 3, None)];
    let rings = faces(&l).unwrap();
    assert_eq!(rings.len(), 4);
    assert!(rings.iter().all(|r| r.contains(&[0.5, 0.5])));
    l.style.face_fills = vec![([0.5, 0.1], 0x112233), ([0.9, 0.5], 0x334455)];
    let mut svg = String::new();
    markup(&l, &mut svg);
    assert_eq!(svg.matches("polygon").count(), 2);
    assert!(svg.contains("#112233") && svg.contains("#334455"));
}

#[test]
#[ignore = "manual timing of repeated vector assets"]
fn vector_asset_timing() {
    let mut l = Layer::new("dial", 0);
    l.filled = true;
    l.w = 320;
    l.h = 320;
    l.points = (0..480)
        .map(|i| {
            let a = i as f32 * std::f32::consts::TAU / 480.;
            (0.5 + 0.49 * a.cos(), 0.5 + 0.49 * a.sin())
        })
        .collect();
    l.style.regions = (1..32).map(|i| (0, i * 15, None)).collect();
    l.style.face_fills = vec![([0.45, 0.42], 0x334455)];
    for _ in 0..3 {
        let t = std::time::Instant::now();
        for n in 0..32 {
            l.w = 300 + n;
            l.style.face_fills[0].1 = n as u32;
            let mut output = String::new();
            markup(&l, &mut output);
            assert!(output.contains("polygon"));
        }
        eprintln!("vector 32x={:?}", t.elapsed());
    }
}

#[test]
fn mesh_reuse_tracks_geometry_not_paint_or_size() {
    let mut l = Layer::new("tile", 0);
    l.filled = true;
    l.points = vec![(0., 0.), (1., 0.), (1., 1.), (0., 1.)];
    let prev = faces(&l).unwrap();
    l.w += 30;
    l.fill = 0xabcdef;
    assert!(Rc::ptr_eq(&prev, &faces(&l).unwrap()));
    l.style.regions.push((0, 2, None));
    assert_eq!(faces(&l).unwrap().len(), 2);
    l.style.regions.clear();
    assert!(Rc::ptr_eq(&prev, &faces(&l).unwrap()));
    l.points[1].0 = 0.75;
    assert!(!Rc::ptr_eq(&prev, &faces(&l).unwrap()));
}
