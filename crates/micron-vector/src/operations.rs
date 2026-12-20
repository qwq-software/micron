use crate::{Layer, closed, compound, geometry, path_copy, sample};
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Operation {
    Offset(f64, bool),
    Simplify(u8),
    Bend(usize, Option<[f32; 4]>),
}
pub fn tolerance(w: f64, h: f64, detail: u8) -> f64 {
    w.hypot(h) * 0.05 * (1. - detail.min(100) as f64 / 100.).powi(2)
}
impl Operation {
    pub fn apply(self, source: &Layer) -> Result<Layer, &'static str> {
        if source.locked || source.instance || source.style.bitmap.is_some() {
            return Err("Select an editable shape or path");
        }
        if let Some(paths) = &source.style.contours
            && !matches!(self, Self::Bend(..))
        {
            return compound::apply(source, self, paths.clone());
        }
        let mut l = path_copy(source.clone()).ok_or("Select an editable shape or path")?;
        if !(2..=1025).contains(&l.points.len()) {
            return Err("Unsupported path size");
        }
        if l.style
            .curves
            .as_ref()
            .is_some_and(|m| m.keys().any(|&k| k >= l.points.len() - 1))
        {
            return Err("Invalid curve segment");
        }
        match self {
            Self::Bend(n, controls) => {
                if n >= l.points.len() - 1 {
                    return Err("Invalid segment");
                }
                let ((x, y), (a, b)) = (l.points[n], l.points[n + 1]);
                let c = controls.unwrap_or_else(|| {
                    let u = a - x;
                    let v = b - y;
                    let sign = if (0.5 - x) * (-v) + (0.5 - y) * u < 0. {
                        -1.
                    } else {
                        1.
                    };
                    let dx = -v * 0.25 * sign;
                    let dy = u * 0.25 * sign;
                    [
                        x + u / 3. + dx,
                        y + v / 3. + dy,
                        a - u / 3. + dx,
                        b - v / 3. + dy,
                    ]
                });
                if c.iter().any(|v| !v.is_finite() || v.abs() > 100.) {
                    return Err("Invalid handles");
                }
                l.style
                    .curves
                    .get_or_insert_with(Default::default)
                    .insert(n, c);
            }
            Self::Offset(amount, round) => {
                if !amount.is_finite() || amount.abs() > 10000. {
                    return Err("Invalid offset");
                }
                if !closed(&l.points)
                    || !l.style.regions.is_empty()
                    || !l.style.face_fills.is_empty()
                {
                    return Err("Select a simple closed path");
                }
                if amount == 0. {
                    return Ok(source.clone());
                }
                let mut ring = Vec::new();
                for n in 0..l.points.len() - 1 {
                    let steps = if l.style.curves.as_ref().is_some_and(|m| m.contains_key(&n)) {
                        32
                    } else {
                        1
                    };
                    for j in 0..steps {
                        let (x, y) = sample(&l, n, j as f32 / steps as f32);
                        ring.push([x as f64, y as f64]);
                    }
                    if ring.len() > 8192 {
                        return Err("Unsupported path size");
                    }
                }
                return compound::apply(&l, Self::Offset(amount, round), vec![ring]);
            }
            Self::Simplify(detail) => {
                if detail > 100 || !l.style.regions.is_empty() || !l.style.face_fills.is_empty() {
                    return Err("Unsupported simplification");
                }
                if detail == 100 {
                    return Ok(source.clone());
                }
                let (w, h) = (l.exact(2) as f32, l.exact(3) as f32);
                let tol = tolerance(w as f64, h as f64, detail);
                let xy = |i: usize| {
                    let p = l.points[i];
                    (p.0 * w, p.1 * h)
                };
                let last = l.points.len() - 1;
                let indices = simplify_indices(
                    l.points.len(),
                    tol,
                    |i| {
                        let (x, y) = xy(i);
                        (x as f64, y as f64)
                    },
                    l.style.curves.as_ref(),
                );
                if indices.len() == last + 1 || closed(&l.points) && indices.len() < 4 {
                    return Ok(source.clone());
                }
                if let Some(map) = l.style.curves.take() {
                    l.style.curves = Some(
                        indices
                            .iter()
                            .enumerate()
                            .filter_map(|(n, k)| map.get(k).map(|v| (n, *v)))
                            .collect(),
                    )
                }
                l.points = indices.iter().map(|&j| l.points[j]).collect();
            }
        }
        geometry::rebox(&mut l).ok_or("Invalid path bounds")?;
        if l.w > 100000 || l.h > 100000 {
            return Err("Invalid path bounds");
        }
        Ok(l)
    }
}
pub(super) fn simplify_indices(
    len: usize,
    tol: f64,
    xy: impl Fn(usize) -> (f64, f64),
    curves: Option<&std::collections::BTreeMap<usize, [f32; 4]>>,
) -> Vec<usize> {
    let last = len - 1;
    let mut keep = vec![false; last + 1];
    keep[0] = true;
    keep[last] = true;
    // Never simplify across a cubic endpoint. Segment indices are rebuilt below.
    if let Some(map) = curves {
        for &k in map.keys() {
            keep[k] = true;
            keep[k + 1] = true
        }
    }
    let fixed: Vec<_> = (0..=last).filter(|&i| keep[i]).collect();
    let mut todo: Vec<_> = fixed.windows(2).map(|p| (p[0], p[1])).collect();
    while let Some((a, b)) = todo.pop() {
        let (x, y) = xy(a);
        let (u, v) = xy(b);
        let (dx, dy) = (u - x, v - y);
        let mut far = tol;
        let mut split = None;
        for j in a + 1..b {
            let (p, q) = xy(j);
            let t = (((p - x) * dx + (q - y) * dy) / (dx * dx + dy * dy).max(1e-10)).clamp(0., 1.);
            let d = (p - x - t * dx).hypot(q - y - t * dy);
            if d > far {
                far = d;
                split = Some(j)
            }
        }
        if let Some(j) = split {
            keep[j] = true;
            todo.extend([(a, j), (j, b)])
        }
    }
    (0..=last).filter(|&j| keep[j]).collect()
}
#[test]
fn offset_and_simplify_geometry() {
    let mut l = Layer::new("Box", 0);
    l.w = 230;
    l.h = 193;
    l.kind = 2;
    l.filled = true;
    let inset = Operation::Offset(-17., false).apply(&l).unwrap();
    assert_eq!(
        (inset.x - l.x, inset.y - l.y, inset.w, inset.h),
        (17, 17, 196, 159)
    );
    let outer = Operation::Offset(10., true).apply(&l).unwrap();
    assert_eq!((outer.w, outer.h), (250, 213));
    assert!(outer.points.len() > 5);
    assert!(Operation::Offset(-120., false).apply(&l).is_err());
    let mut dense = inset.clone();
    crate::split_segment(&mut dense, 0, 0.3);
    let simple = Operation::Simplify(50).apply(&dense).unwrap();
    assert_eq!(simple.points.len(), 5);
}
