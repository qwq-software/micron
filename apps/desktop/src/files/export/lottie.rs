//! Editable Bodymovin shape layers. Archive members are read in memory only.
use super::*;
use crate::document::{Document, Key};
use serde_json::{Value as V, json};
use std::io::{Cursor, Read, Write};
pub(crate) const LIMIT: usize = 16 * 1024 * 1024;
const BAD: &str = "Invalid or unsupported Lottie animation";
const UNSUPPORTED: &str = "Unsupported Lottie layer";
const MAX_SAMPLES: usize = 60000;
fn member(zip: &mut zip::ZipArchive<Cursor<&[u8]>>, name: &str) -> Option<V> {
    let mut f = zip.by_name(name).ok()?;
    if f.size() > LIMIT as u64 {
        return None;
    }
    let mut data = Vec::new();
    (&mut f)
        .take(LIMIT as u64 + 1)
        .read_to_end(&mut data)
        .ok()?;
    if data.len() > LIMIT {
        return None;
    }
    serde_json::from_slice(&data).ok()
}
fn payload(bytes: &[u8]) -> Option<V> {
    if bytes.len() > LIMIT {
        return None;
    }
    if !bytes.starts_with(b"PK") {
        return serde_json::from_slice(bytes).ok();
    }
    let mut z = zip::ZipArchive::new(Cursor::new(bytes)).ok()?;
    if z.len() > 1024 {
        return None;
    }
    let manifest = member(&mut z, "manifest.json")?;
    let id = manifest["initial"]["animation"]
        .as_str()
        .or_else(|| manifest["animations"][0]["id"].as_str())?;
    if id.len() > 256 {
        return None;
    }
    member(&mut z, &format!("a/{id}.json"))
        .or_else(|| member(&mut z, &format!("animations/{id}.json")))
}
fn num(v: &V, idx: usize, default: f64) -> f64 {
    v.as_f64()
        .or_else(|| v[idx].as_f64())
        .unwrap_or(default)
        .clamp(-1e6, 1e6)
}
fn channel(p: &V, i: usize, t: f64, d: f64) -> f64 {
    let k = &p["k"];
    let Some(keys) = k
        .as_array()
        .filter(|a| a.first().is_some_and(|x| x.get("t").is_some()))
    else {
        return num(k, i, d);
    };
    let n = keys
        .partition_point(|v| num(&v["t"], 0, 0.) <= t)
        .saturating_sub(1);
    let a = &keys[n];
    let from = num(
        &a["s"],
        i,
        if n > 0 {
            num(&keys[n - 1]["e"], i, num(&keys[n - 1]["s"], i, d))
        } else {
            d
        },
    );
    let Some(b) = keys.get(n + 1) else {
        return from;
    };
    if a["h"] == 1 {
        return from;
    }
    let start = num(&a["t"], 0, 0.);
    let mut u = ((t - start) / (num(&b["t"], 0, start) - start).max(1e-6)).clamp(0., 1.);
    if a["o"].is_object() && a["i"].is_object() {
        let ctrl = |v: &V| num(v, i, num(v, 0, 0.));
        let bez = |s: f64, x: f64, y: f64| s * (3. * (1. - s) * ((1. - s) * x + s * y) + s * s);
        let (mut lo, mut hi) = (0., 1.);
        for _ in 0..16 {
            let m = (lo + hi) / 2.;
            if bez(m, ctrl(&a["o"]["x"]), ctrl(&a["i"]["x"])) < u {
                lo = m
            } else {
                hi = m
            }
        }
        u = bez((lo + hi) / 2., ctrl(&a["o"]["y"]), ctrl(&a["i"]["y"]));
    }
    from + (num(&b["s"], i, num(&a["e"], i, from)) - from) * u
}
fn rgb_at(v: &V, t: f64) -> u32 {
    (0..3).fold(0, |c, i| {
        c * 256 + (channel(v, i, t, 0.).clamp(0., 1.) * 255.).round() as u32
    })
}
fn path(l: &mut Layer, v: &V) -> Option<[f64; 4]> {
    let vertices = v["v"].as_array()?;
    if !(2..=4095).contains(&vertices.len()) {
        return None;
    }
    let bounds = |j| {
        vertices
            .iter()
            .map(|p| num(p, j, 0.))
            .fold((1e6_f64, -1e6_f64), |(a, b), q| (a.min(q), b.max(q)))
    };
    let ((x, x2), (y, y2)) = (bounds(0), bounds(1));
    let (w, h) = ((x2 - x).max(1.), (y2 - y).max(1.));
    let pt = |n: usize, side: &str| {
        let a = &vertices[n];
        let b = &v[side][n];
        (
            ((num(a, 0, 0.) + num(b, 0, 0.) - x) / w).clamp(0., 1.) as f32,
            ((num(a, 1, 0.) + num(b, 1, 0.) - y) / h).clamp(0., 1.) as f32,
        )
    };
    l.kind = 3;
    for j in 0..vertices.len() + usize::from(v["c"] == true) {
        let n = j % vertices.len();
        let q = pt(n, "");
        if j > 0 {
            let a = pt(j - 1, "o");
            let b = pt(n, "i");
            if a != l.points[j - 1] || b != q {
                l.style
                    .curves
                    .get_or_insert_with(Default::default)
                    .insert(j - 1, [a.0, a.1, b.0, b.1]);
            }
        }
        l.points.push(q)
    }
    Some([x + w / 2., y + h / 2., w, h])
}
struct Scene {
    doc: Document,
    ip: f64,
    op: f64,
    rate: f64,
    samples: usize,
}
impl Scene {
    fn layers<'a>(
        &mut self,
        layers: &'a [V],
        assets: &std::collections::HashMap<&str, &'a Vec<V>>,
        parents: &[&'a V],
        depth: usize,
        budget: &mut usize,
    ) -> Result<(), &'static str> {
        if depth > 12 {
            return Err(BAD);
        }
        *budget = budget.checked_sub(layers.len()).ok_or(BAD)?;
        let ids: std::collections::HashMap<_, _> = layers
            .iter()
            .filter_map(|l| Some((l["ind"].as_i64()?, l)))
            .collect();
        for layer in layers.iter().rev() {
            if layer["hd"] == true || layer["ty"] == 3 {
                continue;
            }
            if layer["hasMask"] == true || layer.get("tt").is_some_and(|tt| tt != 0) {
                return Err(BAD);
            }
            let mut stack = parents.to_vec();
            let mut ancestor = layer;
            while let Some(id) = ancestor["parent"].as_i64() {
                if stack.len() >= 64 {
                    return Err(BAD);
                }
                ancestor = ids.get(&id).copied().ok_or(BAD)?;
                stack.push(&ancestor["ks"])
            }
            stack[parents.len()..].reverse();
            stack.push(&layer["ks"]);
            match layer["ty"].as_i64() {
                Some(4) => self.shapes(layer, layer["shapes"].as_array().ok_or(BAD)?, &stack)?,
                Some(0) => {
                    if num(&layer["st"], 0, 0.) != 0.
                        || num(&layer["sr"], 0, 1.) != 1.
                        || layer.get("tm").is_some()
                    {
                        return Err(BAD);
                    }
                    let comp = assets.get(layer["refId"].as_str().ok_or(BAD)?).ok_or(BAD)?;
                    self.layers(comp, assets, &stack, depth + 1, budget)?
                }
                Some(1) => {
                    let w = num(&layer["sw"], 0, 0.);
                    let h = num(&layer["sh"], 0, 0.);
                    let c = u32::from_str_radix(
                        layer["sc"].as_str().ok_or(BAD)?.trim_start_matches('#'),
                        16,
                    )
                    .map_err(|_| BAD)?;
                    let solid = [
                        json!({"ty":"rc","p":fixed(json!([w/2.,h/2.])),"s":fixed(json!([w,h]))}),
                        json!({"ty":"fl","c":fixed(color(c))}),
                    ];
                    self.shapes(layer, &solid, &stack)?
                }
                _ => return Err(BAD),
            }
        }
        Ok(())
    }

    fn shapes<'a>(
        &mut self,
        layer: &V,
        items: &'a [V],
        stack: &[&'a V],
    ) -> Result<(), &'static str> {
        let fill = items.iter().find(|s| s["ty"] == "fl" && s["hd"] != true);
        let stroke = items.iter().find(|s| s["ty"] == "st" && s["hd"] != true);
        for sh in items.iter().filter(|v| v["hd"] != true) {
            let name = sh["nm"]
                .as_str()
                .or_else(|| layer["nm"].as_str())
                .unwrap_or("Shape");
            if name.len() > 1024 {
                return Err(BAD);
            }
            let mut l = Layer::new(name, 0);
            let mut geometry = None;
            match sh["ty"].as_str() {
                Some("gr") => {
                    let children = sh["it"].as_array().ok_or(BAD)?;
                    let mut sub = stack.to_vec();
                    if let Some(tr) = children.iter().find(|s| s["ty"] == "tr") {
                        sub.push(tr)
                    }
                    self.shapes(layer, children, &mut sub)?;
                    continue;
                }
                Some("rc") => {}
                Some("el") => l.kind = 7,
                Some("sh") => geometry = Some(path(&mut l, &sh["ks"]["k"]).ok_or(BAD)?),
                Some("tr" | "fl" | "st") => continue,
                _ => return Err(BAD),
            }
            if self.doc.layers.len() > 1024 || fill.is_none() && stroke.is_none() {
                return Err(BAD);
            }
            l.filled = fill.is_some();
            l.stroke = stroke.is_some();
            l.parent = Some(0);
            let total = (self.op - self.ip).ceil() as usize;
            self.samples += total + 1;
            if self.samples > MAX_SAMPLES {
                return Err(BAD);
            }
            let mut poses = Vec::with_capacity(total + 1);
            for j in 0..=total {
                let t = (self.ip + j as f64).min(self.op);
                let [mut x, mut y, mut w, mut h] = geometry.unwrap_or_else(|| {
                    [
                        channel(&sh["p"], 0, t, 0.),
                        channel(&sh["p"], 1, t, 0.),
                        channel(&sh["s"], 0, t, 1.),
                        channel(&sh["s"], 1, t, 1.),
                    ]
                });
                let (mut angle, mut opacity) = (0., 100.);
                for tr in stack.iter().rev() {
                    let sx = channel(&tr["s"], 0, t, 100.) / 100.;
                    let sy = channel(&tr["s"], 1, t, 100.) / 100.;
                    let a = channel(&tr["r"], 0, t, 0.);
                    let (sn, cs) = a.to_radians().sin_cos();
                    let dx = (x - channel(&tr["a"], 0, t, 0.)) * sx;
                    let dy = (y - channel(&tr["a"], 1, t, 0.)) * sy;
                    let pos = |i| {
                        if tr["p"]["s"] == true {
                            channel(&tr["p"][if i == 0 { "x" } else { "y" }], 0, t, 0.)
                        } else {
                            channel(&tr["p"], i, t, 0.)
                        }
                    };
                    x = pos(0) + dx * cs - dy * sn;
                    y = pos(1) + dx * sn + dy * cs;
                    w *= sx.abs();
                    h *= sy.abs();
                    angle += a;
                    opacity *= channel(&tr["o"], 0, t, 100.) / 100.;
                }
                if t < num(&layer["ip"], 0, self.ip)
                    || t >= num(&layer["op"], 0, self.op) && num(&layer["op"], 0, self.op) < self.op
                {
                    opacity = 0.
                }
                if !x.is_finite()
                    || !y.is_finite()
                    || w > 100000.
                    || h > 100000.
                    || angle.abs() > 100000.
                {
                    return Err(BAD);
                }
                let ms = ((t - self.ip) * 1000. / self.rate).round() as i32;
                let mut k = Key::from_layer(&l, ms);
                k.w = (w.round() as i32).max(1);
                k.h = (h.round() as i32).max(1);
                k.x = (x - w / 2.).round() as i32;
                k.y = (y - h / 2.).round() as i32;
                k.angle = angle.round() as i32;
                k.opacity = opacity.clamp(0., 100.).round() as i32;
                k.radius = channel(&sh["r"], 0, t, 0.).round().clamp(0., 100000.) as i32;
                if let Some(f) = fill {
                    k.fill = rgb_at(&f["c"], t);
                    k.fill_alpha = channel(&f["o"], 0, t, 100.).round().clamp(0., 100.) as i32
                }
                if let Some(s) = stroke {
                    k.stroke_color = rgb_at(&s["c"], t);
                    k.stroke_alpha = channel(&s["o"], 0, t, 100.).round().clamp(0., 100.) as i32;
                    k.weight = channel(&s["w"], 0, t, 1.).round().clamp(1., 200.) as i32
                }
                poses.push(k);
            }
            let first = poses[0];
            l.x = first.x;
            l.y = first.y;
            l.w = first.w;
            l.h = first.h;
            l.opacity = first.opacity;
            l.angle = first.angle;
            l.fill = first.fill;
            l.style.alpha = first.fill_alpha;
            l.radius = first.radius;
            l.style.stroke_color = first.stroke_color;
            l.style.stroke_alpha = first.stroke_alpha;
            l.style.weight = first.weight;
            if let Some(st) = stroke {
                l.style.cap = match st["lc"].as_u64() {
                    Some(2) => 1,
                    Some(3) => 2,
                    _ => 0,
                };
                l.style.stroke_join = match st["lj"].as_u64() {
                    Some(2) => 0,
                    Some(3) => 2,
                    _ => 1,
                };
                l.style.stroke_position = 1;
                if st["w"]["a"] != 1 {
                    l.style
                        .set_stroke_width(channel(&st["w"], 0, self.ip, 1.) as f32);
                }
            }
            for track in 1..=8 {
                let value = |k: &Key| match track {
                    1 => (k.x, k.y),
                    2 => (k.w, k.h),
                    3 => (k.angle, 0),
                    4 => (k.opacity, 0),
                    5 => (k.fill as i32, k.fill_alpha),
                    6 => (k.stroke_color as i32, k.stroke_alpha),
                    7 => (k.weight, 0),
                    _ => (k.radius, 0),
                };
                if poses.iter().all(|k| value(k) == value(&first)) {
                    continue;
                }
                for (j, &k) in poses.iter().enumerate() {
                    if j > 0
                        && j + 1 < poses.len()
                        && value(&k) == value(&poses[j - 1])
                        && value(&k) == value(&poses[j + 1])
                    {
                        continue;
                    }
                    l.style.keys.push(Key { track, ..k })
                }
            }
            l.style.keys.sort_by_key(|k| (k.ms, k.track));
            self.doc.layers.push(l)
        }
        Ok(())
    }
}
pub(crate) fn decode(bytes: &[u8]) -> Result<Document, &'static str> {
    let data = payload(bytes).ok_or(BAD)?;
    let rate = data["fr"].as_f64().ok_or(BAD)?;
    let ip = num(&data["ip"], 0, 0.);
    let op = data["op"].as_f64().ok_or(BAD)?;
    if !(1.0..=240.).contains(&rate) || op <= ip {
        return Err(BAD);
    }
    if op - ip > rate * 20. {
        return Err("Animation exceeds 20 seconds");
    }
    let mut scene = Scene {
        doc: Document::blank(),
        rate,
        ip,
        op,
        samples: 0,
    };
    let mut frame = Layer::new(data["nm"].as_str().unwrap_or("Lottie"), 0);
    frame.kind = 1;
    frame.filled = false;
    frame.w = data["w"]
        .as_i64()
        .and_then(|n| i32::try_from(n).ok())
        .ok_or(BAD)?;
    frame.h = data["h"]
        .as_i64()
        .and_then(|n| i32::try_from(n).ok())
        .ok_or(BAD)?;
    scene.doc.backgrounds[0].duration_ms = ((op - ip) / rate).ceil() as i32 * 1000;
    scene.doc.layers.push(frame);
    let assets: std::collections::HashMap<_, _> = data["assets"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|v| Some((v["id"].as_str()?, v["layers"].as_array()?)))
        .collect();
    scene.layers(
        data["layers"].as_array().ok_or(BAD)?,
        &assets,
        &[],
        0,
        &mut 4096,
    )?;
    if scene.doc.layers.len() < 2 {
        return Err(BAD);
    }
    scene.doc.order = (0..scene.doc.layers.len()).collect();
    scene.doc.selection = vec![0];
    document::validate(&scene.doc)?;
    Ok(scene.doc)
}

fn fixed(v: V) -> V {
    json!({"a":0,"k":v})
}
fn property(keys: &[Key], f: impl Fn(&Key) -> V) -> V {
    let a = f(&keys[0]);
    if keys.iter().all(|k| f(k) == a) {
        return fixed(a);
    }
    let mut values = Vec::with_capacity(keys.len());
    for (n, k) in keys.iter().enumerate() {
        let mut s = f(k);
        if !s.is_array() {
            s = json!([s])
        }
        values.push(json!({"t":n,"s":s,"i":{"x":[1],"y":[1]},"o":{"x":[0],"y":[0]}}))
    }
    json!({"a":1,"k":values})
}
fn color(c: u32) -> V {
    json!([
        ((c >> 16) & 255) as f64 / 255.,
        ((c >> 8) & 255) as f64 / 255.,
        (c & 255) as f64 / 255.,
        1
    ])
}
fn vector(l: &Layer) -> V {
    let mut in_handles = vec![[0., 0.]; l.points.len()];
    let mut out_handles = in_handles.clone();
    let pts: Vec<_> = l
        .points
        .iter()
        .map(|&(x, y)| [(x - 0.5) * l.w as f32, (y - 0.5) * l.h as f32])
        .collect();
    if let Some(cs) = &l.style.curves {
        for (&j, &[a, b, c, d]) in cs {
            out_handles[j] = [
                (a - l.points[j].0) * l.w as f32,
                (b - l.points[j].1) * l.h as f32,
            ];
            in_handles[j + 1] = [
                (c - l.points[j + 1].0) * l.w as f32,
                (d - l.points[j + 1].1) * l.h as f32,
            ];
        }
    }
    json!({"ty":"sh","ks":{"a":0,"k":{"c":l.filled,"v":pts,"i":in_handles,"o":out_handles}}})
}
pub(super) fn encode(
    layers: &[Layer],
    duration: i32,
    rate: i32,
    playback: motion::Playback,
    archive: bool,
) -> Result<Vec<u8>, String> {
    let frames = (duration * rate / 1000).max(1);
    let end = if playback == motion::Playback::PingPong {
        frames * 2
    } else {
        frames
    };
    if end > 20 * rate {
        return Err("Animation exceeds 20 seconds".into());
    }
    if layers.is_empty() || layers.len() * (end as usize + 1) > MAX_SAMPLES {
        return Err(UNSUPPORTED.into());
    }
    let mut tracks = vec![Vec::new(); layers.len()];
    let mut bounds = [i32::MAX, i32::MAX, i32::MIN, i32::MIN];
    for n in 0..=end {
        let ms = n.min(2 * frames - n) * duration / frames;
        for (track, p) in tracks.iter_mut().zip(motion::poses(layers, ms)) {
            include_pose(&mut bounds, p);
            track.push(p)
        }
    }
    let [x, y, r, b] = bounds;
    let mut out = Vec::new();
    for (i, (l, keys)) in layers.iter().zip(&tracks).enumerate().rev() {
        if l.kind == 4 || l.style.sheet.is_some() {
            return Err(UNSUPPORTED.into());
        }
        if !l.filled && !l.stroke {
            continue;
        }
        if l.style.bitmap.is_some() || l.style.gradient != 0 || !matches!(l.kind, 1 | 2 | 3 | 7) {
            return Err(UNSUPPORTED.into());
        }
        let mut shapes = vec![match l.kind {
            3 => vector(l),
            7 => json!({"ty":"el","p":fixed(json!([0,0])),"s":fixed(json!([l.w,l.h]))}),
            _ => {
                json!({"ty":"rc","p":fixed(json!([0,0])),"s":fixed(json!([l.w,l.h])),"r":property(keys,|k|json!(k.radius))})
            }
        }];
        if l.filled {
            shapes.push(json!({"ty":"fl","c":property(keys,|k|color(k.fill)),"o":property(keys,|k|json!(k.fill_alpha)),"r":1}))
        }
        if l.stroke {
            let width = property(keys, |k| {
                if k.weight == l.style.weight {
                    json!(l.style.stroke_width())
                } else {
                    json!(k.weight)
                }
            });
            let join = match l.style.stroke_join {
                0 => 2,
                2 => 3,
                _ => 1,
            };
            shapes.push(json!({
                "ty":"st","c":property(keys,|k|color(k.stroke_color)),
                "o":property(keys,|k|json!(k.stroke_alpha)),
                "w":width,"lc":l.style.cap.min(2)+1,"lj":join
            }))
        }
        let ks = json!({"a":fixed(json!([0,0,0])),"p":property(keys,|k|json!([(k.x-x)as f64+k.w as f64/2.,(k.y-y)as f64+k.h as f64/2.,0])),
 "s":property(keys,|k|json!([100.*k.w as f64/l.w as f64,100.*k.h as f64/l.h as f64,100])),
 "r":property(keys,|k|json!(k.angle)),"o":property(keys,|k|json!(k.opacity))});
        out.push(json!({"ty":4,"ind":i+1,"nm":l.name,"ks":ks,"shapes":shapes,"ip":0,"op":end,"st":0,"sr":1,"ao":0,"ddd":0}))
    }
    if out.is_empty() || r - x > 100000 || b - y > 100000 {
        return Err(UNSUPPORTED.into());
    }
    let data=serde_json::to_vec(&json!({"v":"5.12.2","nm":"Micron","fr":rate,"ip":0,"op":end,"w":r-x,"h":b-y,"assets":[],"layers":out})).map_err(|e|e.to_string())?;
    if data.len() > LIMIT {
        return Err(BAD.into());
    }
    if !archive {
        return Ok(data);
    }
    let mut z = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for(name,bytes)in [("manifest.json",br#"{"version":"2","generator":"Micron","animations":[{"id":"main"}],"initial":{"animation":"main"}}"#.as_slice()),("a/main.json",data.as_slice())]{
 z.start_file(name,zip::write::SimpleFileOptions::default()).map_err(|e|e.to_string())?;
 z.write_all(bytes).map_err(|e|e.to_string())?;
 }
    Ok(z.finish().map_err(|e| e.to_string())?.into_inner())
}
#[test]
fn motion_lottie_roundtrip() {
    let mut l = Layer::new("Ball", 0);
    l.kind = 7;
    l.fill = 0x229966;
    l.stroke = true;
    l.style.cap = 1;
    l.style.stroke_join = 2;
    l.style.set_stroke_width(0.75);
    let a = Key::from_layer(&l, 0);
    l.style.keys = vec![
        a,
        Key {
            x: 120,
            opacity: 40,
            ms: 1000,
            ..a
        },
    ];
    for archive in [false, true] {
        let bytes = encode(&[l.clone()], 1000, 30, motion::Playback::Once, archive).unwrap();
        let d = decode(&bytes).unwrap();
        let t = &d.layers[1];
        assert_eq!((t.kind, t.fill), (7, 0x229966));
        assert_eq!(
            (t.style.stroke_width(), t.style.cap, t.style.stroke_join),
            (0.75, 1, 2)
        );
        let k = motion::pose_at(&d.layers, t, 500);
        assert_eq!((k.x, k.opacity), (60, 70));
    }
    assert!(decode(b"{}").is_err());
    assert!(decode(b"PKbroken").is_err());
}

#[test]
fn motion_bodymovin_parent_and_composition() {
    let mut fixture = json!({"w":100,"h":100,"fr":25,"ip":0,"op":25,
 "assets":[{"id":"a","layers":[{"ty":1,"sw":20,"sh":10,"sc":"#00eeff"}]}],
 "layers":[{"ind":1,"ty":3,"ks":{"p":{"k":[11,13]}}},{"ty":0,"refId":"a","parent":1,"ks":{"p":{"a":1,"k":[{"t":0,"s":[4,5]},{"t":25,"s":[54,5]}]}}}]});
    let d = decode(&serde_json::to_vec(&fixture).unwrap()).unwrap();
    assert_eq!(
        (d.layers[1].x, d.layers[1].y, d.layers[1].fill),
        (15, 18, 0x00eeff)
    );
    assert_eq!(motion::pose_at(&d.layers, &d.layers[1], 1000).x, 65);
    fixture["layers"][0]["parent"] = json!(1);
    assert!(decode(&serde_json::to_vec(&fixture).unwrap()).is_err());
    fixture["op"] = json!(501);
    assert_eq!(
        decode(&serde_json::to_vec(&fixture).unwrap()).err(),
        Some("Animation exceeds 20 seconds")
    );
}
