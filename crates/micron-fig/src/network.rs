//! Vector network coordinates are local pixels. Segments store tangent deltas,
//! while the editor stores normalized, absolute cubic controls.
use super::*;

fn word(input: &mut &[u8]) -> Result<u32> {
    let (bytes, rest) = input.split_first_chunk::<4>().ok_or(INVALID)?;
    *input = rest;
    Ok(u32::from_le_bytes(*bytes))
}
fn number(input: &mut &[u8]) -> Result<f32> {
    let f = f32::from_bits(word(input)?);
    if !f.is_finite() {
        return Err(INVALID);
    }
    Ok(f)
}
pub(super) fn read(n: &V, l: &mut Layer, blobs: &[Vec<u8>]) -> Result<()> {
    let data = field(n, "vectorData");
    let index = field(data, "vectorNetworkBlob").as_u32().ok_or(INVALID)? as usize;
    let mut input = blobs.get(index).ok_or(INVALID)?.as_slice();
    let size = field(data, "normalizedSize");
    let w = num(size, "x", l.exact(2) as f32);
    let h = num(size, "y", l.exact(3) as f32);
    let (nv, ns, nr) = (
        word(&mut input)? as usize,
        word(&mut input)? as usize,
        word(&mut input)?,
    );
    if !(1..=16384).contains(&nv) || ns > 16384 || nr > 16384 || w < 0. || h < 0. {
        return Err(UNSUPPORTED);
    }
    let (w, h) = (if w == 0. { 1. } else { w }, if h == 0. { 1. } else { h });
    let mut vertices = Vec::with_capacity(nv);
    let mut styles = Vec::with_capacity(nv);
    for _ in 0..nv {
        styles.push(word(&mut input)?);
        vertices.push((number(&mut input)? / w, number(&mut input)? / h));
    }
    let mut edges = Vec::with_capacity(ns);
    let mut adjacent = vec![vec![]; nv];
    for i in 0..ns {
        word(&mut input)?;
        let mut end = || -> Result<_> {
            let id = word(&mut input)? as usize;
            let &(x, y) = vertices.get(id).ok_or(INVALID)?;
            adjacent[id].push(i);
            Ok((
                id,
                (x + number(&mut input)? / w, y + number(&mut input)? / h),
            ))
        };
        edges.push([end()?, end()?]);
    }
    for _ in 0..nr {
        word(&mut input)?;
        for _ in 0..word(&mut input)? {
            for _ in 0..word(&mut input)? {
                if word(&mut input)? as usize >= ns {
                    return Err(INVALID);
                }
            }
        }
    }
    if !input.is_empty() {
        return Err(INVALID);
    }
    // Segment storage order and direction are independent of path order.
    // Start open trails at endpoints, then consume the remaining cycles.
    for list in &mut adjacent {
        list.reverse()
    }
    let mut used = vec![false; ns];
    let mut paths = vec![];
    let starts: Vec<_> = (0..nv)
        .filter(|&i| adjacent[i].len() == 1)
        .chain(0..nv)
        .collect();
    for start in starts {
        while !adjacent[start].is_empty() {
            let mut at = start;
            let mut path = vec![];
            while let Some(i) = adjacent[at].pop() {
                if std::mem::replace(&mut used[i], true) {
                    continue;
                }
                let side = usize::from(edges[i][0].0 != at);
                let (_, u) = edges[i][side];
                let (next, v) = edges[i][1 - side];
                path.push((vertices[at], u, v, vertices[next]));
                at = next;
                if at == start {
                    break;
                }
            }
            if start != at && (styles[start] != 0 || styles[at] != 0) {
                l.style.endpoints = Some(shape::read_ends(
                    data,
                    [styles[start], styles[at]],
                    l.style.cap,
                )?);
            }
            if !path.is_empty() {
                paths.push(path)
            }
        }
    }
    let unit = |(x, y): (f32, f32)| (x.clamp(0., 1.), y.clamp(0., 1.));
    if paths.is_empty() {
        l.points = vertices.into_iter().map(unit).collect()
    } else if paths.len() == 1 {
        let mut curves = std::collections::BTreeMap::new();
        l.points.push(unit(paths[0][0].0));
        for (i, &(p, u, v, q)) in paths[0].iter().enumerate() {
            if p != u || q != v {
                let (a, b) = unit(u);
                let (c, d) = unit(v);
                curves.insert(i, [a, b, c, d]);
            }
            l.points.push(unit(q));
        }
        if !curves.is_empty() {
            l.style.curves = Some(curves)
        }
    } else {
        // The editor's compound contours are polylines. Bound subdivision
        // across the whole network, including tiny and disconnected strokes.
        let mut rings = vec![];
        let steps = (16384usize.saturating_sub(paths.len() * 2) / ns).clamp(1, 12);
        let point = |p| {
            let (x, y) = unit(p);
            [x as f64, y as f64]
        };
        for path in paths {
            let mut ring = vec![point(path[0].0)];
            for (p, u, v, q) in path {
                if p != u || q != v {
                    for k in 1..steps {
                        let t = k as f32 / steps as f32;
                        let s = 1. - t;
                        let cubic = |a, b, c, d| {
                            s * s * s * a + 3. * s * s * t * b + 3. * s * t * t * c + t * t * t * d
                        };
                        ring.push(point((
                            cubic(p.0, u.0, v.0, q.0),
                            cubic(p.1, u.1, v.1, q.1),
                        )));
                    }
                }
                ring.push(point(q));
            }
            if ring.len() == 2 {
                ring.push(ring[0])
            }
            rings.push(ring);
        }
        l.style.contours = Some(rings);
    }
    Ok(())
}

pub(super) fn encode(l: &Layer, ends: [u32; 2]) -> Result<Vec<u8>> {
    if !l.style.regions.is_empty()
        || !l.style.face_fills.is_empty()
        || !l.style.width_points.is_empty()
        || l.style.width_profile != 0
    {
        return Err(UNSUPPORTED);
    }
    let mut vertices = Vec::<u32>::new();
    let mut segments = Vec::<u32>::new();
    let mut loops = vec![];
    let (w, h) = (l.exact(2) as f32, l.exact(3) as f32);
    let mut add = |points: &[(f32, f32)], closed: bool| -> Result<()> {
        let count = points.len()
            - usize::from(closed && points.len() > 2 && points.first() == points.last());
        if count < 2 || vertices.len() / 3 + count > 16384 {
            return Err(UNSUPPORTED);
        }
        let base = (vertices.len() / 3) as u32;
        let first = (segments.len() / 7) as u32;
        for (i, &(x, y)) in points[..count].iter().enumerate() {
            let id = if closed {
                0
            } else if i == 0 {
                ends[0]
            } else if i + 1 == count {
                ends[1]
            } else {
                0
            };
            vertices.extend([id, (x * w).to_bits(), (y * h).to_bits()]);
        }
        for i in 0..count - usize::from(!closed) {
            let j = (i + 1) % count;
            let (x, y) = points[i];
            let (r, s) = points[j];
            let [a, b, c, d] = l
                .style
                .curves
                .as_ref()
                .and_then(|m| m.get(&i))
                .copied()
                .unwrap_or([x, y, r, s]);
            segments.extend([
                0,
                base + i as u32,
                ((a - x) * w).to_bits(),
                ((b - y) * h).to_bits(),
                base + j as u32,
                ((c - r) * w).to_bits(),
                ((d - s) * h).to_bits(),
            ]);
        }
        if closed && l.filled {
            loops.push(first..(segments.len() / 7) as u32);
        }
        Ok(())
    };
    if let Some(contours) = &l.style.contours {
        for ring in contours {
            add(
                &ring
                    .iter()
                    .map(|&[x, y]| (x as f32, y as f32))
                    .collect::<Vec<_>>(),
                true,
            )?;
        }
    } else {
        add(
            &l.points,
            l.points.len() > 2 && l.points.first() == l.points.last(),
        )?;
    }
    let mut words = vec![
        (vertices.len() / 3) as u32,
        (segments.len() / 7) as u32,
        u32::from(!loops.is_empty()),
    ];
    words.extend(vertices);
    words.extend(segments);
    if !loops.is_empty() {
        words.extend([0, loops.len() as u32]);
        for range in loops {
            words.push(range.len() as u32);
            words.extend(range);
        }
    }
    Ok(words.into_iter().flat_map(u32::to_le_bytes).collect())
}
