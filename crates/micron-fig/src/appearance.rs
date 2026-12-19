//! Paint and effect conversions. Shared image references decode only once per file.
use super::write::{matrix, obj};
use super::*;
use base64::{Engine, engine::general_purpose::STANDARD};
use kiwi::Value::{Bool, Enum, Float};
use micron_document::document::{Bitmap, Effect};
use sha1::{Digest, Sha1};

const EFFECTS: [&str; 7] = [
    "INNER_SHADOW",
    "DROP_SHADOW",
    "FOREGROUND_BLUR",
    "BACKGROUND_BLUR",
    "NOISE",
    "GRAIN",
    "GLASS",
];
const CAPS: [&str; 3] = ["NONE", "ROUND", "SQUARE"];
const JOINS: [&str; 3] = ["ROUND", "MITER", "BEVEL"];
const POSITIONS: [&str; 3] = ["INSIDE", "CENTER", "OUTSIDE"];
const MODES: [&str; 5] = ["FILL", "FIT", "", "STRETCH", "TILE"];

pub(super) fn rgba(c: u32, alpha: i32) -> V {
    let channel = |shift: u32| Float(((c >> shift) & 255) as f32 / 255.);
    obj([
        ("r", channel(16)),
        ("g", channel(8)),
        ("b", channel(0)),
        ("a", Float(alpha as f32 / 100.)),
    ])
}
fn solid(c: u32, alpha: i32, visible: bool) -> V {
    obj([
        ("type", Enum("SOLID")),
        ("color", rgba(c, 100)),
        ("opacity", Float(alpha as f32 / 100.)),
        ("visible", Bool(visible)),
        ("blendMode", Enum("NORMAL")),
    ])
}
fn hex(hash: &[u8]) -> String {
    use std::fmt::Write;
    let mut key = String::with_capacity(hash.len() * 2);
    for b in hash {
        write!(key, "{b:02x}").unwrap();
    }
    key
}
#[derive(Default)]
pub(super) struct Images {
    hashes: HashMap<*const u8, Vec<u8>>,
    seen: HashSet<String>,
    size: usize,
}
impl Images {
    fn asset(
        &mut self,
        key: *const u8,
        bytes: impl FnOnce() -> Result<Vec<u8>>,
        images: &mut Vec<(String, Vec<u8>)>,
    ) -> Result<V> {
        if let std::collections::hash_map::Entry::Vacant(slot) = self.hashes.entry(key) {
            let data = bytes()?;
            let digest = Sha1::digest(&data).to_vec();
            let name = hex(&digest);
            if self.seen.insert(name.clone()) {
                self.size += data.len();
                if self.size > LIMIT {
                    return Err("FIG file exceeds 512 MiB");
                }
                images.push((name, data));
            }
            slot.insert(digest);
        }
        Ok(obj([("hash", V::Bytes(self.hashes[&key].clone()))]))
    }
    pub(super) fn paint(
        &mut self,
        n: &mut kiwi::Fields,
        l: &Layer,
        images: &mut Vec<(String, Vec<u8>)>,
    ) -> Result<()> {
        let s = &l.style;
        if let Some(blend) = &s.blend {
            n.insert(
                "blendMode",
                Enum(kiwi::intern(&blend.to_ascii_uppercase().replace('-', "_"))),
            );
        }
        n.insert("strokeCap", Enum(CAPS[s.cap]));
        n.insert("cornerSmoothing", Float(s.corner_smoothing as f32 / 100.));
        if s.paints.iter().any(|p| p.kind > 1) {
            return Err(UNSUPPORTED);
        }
        let mut fills = Vec::new();
        if let Some(bitmap) = &s.bitmap {
            if s.image_mode == 2 {
                return Err(UNSUPPORTED);
            }
            let poster = self.asset(
                bitmap.uri.as_ptr(),
                || {
                    STANDARD
                        .decode(bitmap.uri.split_once(',').ok_or(INVALID)?.1)
                        .map_err(|_| INVALID)
                },
                images,
            )?;
            let mut paint = kiwi::Fields::new();
            paint.insert("image", poster);
            paint.insert("imageScaleMode", Enum(MODES[s.image_mode]));
            paint.insert("opacity", Float(s.alpha as f32 / 100.));
            paint.insert("visible", Bool(l.filled));
            if let Some(movie) = &bitmap.video {
                paint.insert("type", Enum("VIDEO"));
                paint.insert(
                    "video",
                    self.asset(movie.as_ptr(), || Ok(movie.to_vec()), images)?,
                );
                n.insert(
                    "videoPlayback",
                    obj([
                        ("autoplay", Bool(s.playback.autoplay)),
                        ("mediaLoop", Bool(s.playback.looping)),
                        ("muted", Bool(!s.playback.sound)),
                    ]),
                );
            } else {
                paint.insert("type", Enum("IMAGE"));
            }
            fills.push(V::Object(paint));
        } else if (l.filled || s.paints.iter().any(|p| p.kind == 0)) && s.gradient != 0 {
            let kind = match s.gradient {
                1 => "GRADIENT_LINEAR",
                2 => "GRADIENT_RADIAL",
                _ => return Err(UNSUPPORTED),
            };
            let stops = s
                .gradient_stops(l.fill)
                .into_iter()
                .map(|(p, c, a)| {
                    obj([
                        ("position", Float(p as f32 / 100.)),
                        ("color", rgba(c, i32::from(a))),
                    ])
                })
                .collect();
            let (sin, cos) = (s.gradient_angle as f32).to_radians().sin_cos();
            let (w, h) = (l.exact(2) as f32, l.exact(3) as f32);
            let span = if s.gradient == 1 {
                w * cos.abs() + h * sin.abs()
            } else {
                w.hypot(h)
            };
            let (a, b, c, d) = (
                cos * w / span,
                sin * h / span,
                -sin * w / span,
                cos * h / span,
            );
            let transform = matrix([a, b, (1. - a - b) / 2., c, d, (1. - c - d) / 2.]);
            fills.push(obj([
                ("type", Enum(kind)),
                ("stops", V::Array(stops)),
                ("transform", transform),
                ("opacity", Float(s.alpha as f32 / 100.)),
                ("visible", Bool(l.filled)),
            ]));
        } else if l.filled || s.paints.iter().any(|p| p.kind == 0) {
            fills.push(solid(l.fill, s.alpha, l.filled));
        }
        let mut strokes = Vec::new();
        if l.stroke || s.paints.iter().any(|p| p.kind == 1) {
            strokes.push(solid(s.stroke_color, s.stroke_alpha, l.stroke));
        }
        // Base paint first, then successive overlays in drawing order.
        for p in &s.paints {
            let stack = if p.kind == 0 {
                &mut fills
            } else {
                &mut strokes
            };
            stack.push(solid(p.color, p.alpha, !p.hidden));
        }
        n.insert("fillPaints", V::Array(fills));
        n.insert("strokePaints", V::Array(strokes));
        n.insert("strokeWeight", Float(s.weight as f32));
        n.insert("strokeAlign", Enum(POSITIONS[s.stroke_position]));
        n.insert("strokeJoin", Enum(JOINS[s.stroke_join]));
        let mut effects = vec![];
        for e in l.effect_stack() {
            let V::Object(mut fx) = obj([
                ("type", Enum(EFFECTS.get(e.effect).ok_or(UNSUPPORTED)?)),
                ("visible", Bool(!e.muted)),
                (
                    "offset",
                    obj([
                        ("x", Float(e.offset_x as f32)),
                        ("y", Float(e.offset_y as f32)),
                    ]),
                ),
                ("color", rgba(e.tint, e.strength)),
                ("radius", Float(e.blur as f32)),
                ("spread", Float(e.spread as f32)),
                ("blendMode", Enum("NORMAL")),
            ]) else {
                unreachable!()
            };
            let options = &e.effect_options;
            if matches!(e.effect, 4 | 5) {
                let size = Float(options.grain as f32);
                fx.insert("noiseSize", obj([("x", size.clone()), ("y", size)]));
                fx.insert("density", Float(options.density as f32 / 100.));
                fx.insert("opacity", Float(e.strength as f32 / 100.));
                if e.effect == 4 {
                    fx.insert("noiseType", Enum("MONOTONE"));
                }
            } else if e.effect == 6 {
                fx.insert("refractionRadius", Float(options.frost as f32));
                fx.insert("specularIntensity", Float(e.strength as f32 / 100.));
            }
            effects.push(V::Object(fx));
        }
        n.insert("effects", V::Array(effects));
        Ok(())
    }
}

pub(super) struct Assets<'a> {
    files: HashMap<&'a str, &'a [u8]>,
    decoded: HashMap<String, Bitmap>,
    movies: HashMap<String, std::sync::Arc<[u8]>>,
    pixels: usize,
}
impl<'a> Assets<'a> {
    pub(super) fn new(files: &'a [(String, Vec<u8>)]) -> Self {
        Self {
            files: files
                .iter()
                .map(|(k, v)| (k.as_str(), v.as_slice()))
                .collect(),
            decoded: HashMap::new(),
            movies: HashMap::new(),
            pixels: 0,
        }
    }
    fn image(&mut self, p: &V) -> Result<Bitmap> {
        let V::Bytes(hash) = field(field(p, "image"), "hash") else {
            return Err(INVALID);
        };
        if hash.len() != 20 {
            return Err(INVALID);
        }
        let key = hex(hash);
        if let Some(b) = self.decoded.get(&key) {
            return Ok(b.clone());
        }
        let b = Bitmap::load(self.files.get(key.as_str()).ok_or(INVALID)?)?;
        self.pixels += b.pixels.len();
        if self.pixels > 256 << 20 {
            return Err("FIG document too complex");
        }
        self.decoded.insert(key, b.clone());
        Ok(b)
    }
    pub(super) fn apply(&mut self, n: &V, l: &mut Layer) -> Result<()> {
        let s = &mut l.style;
        let blend = str_at(n, "blendMode");
        if !matches!(blend, "" | "PASS_THROUGH") {
            let name = blend.to_ascii_lowercase().replace('_', "-");
            if !micron_document::document::BLENDS.contains(&name.as_str()) {
                return Err(UNSUPPORTED);
            }
            s.blend = Some(name);
        }
        s.cap = CAPS
            .iter()
            .position(|&v| v == str_at(n, "strokeCap"))
            .unwrap_or(0);
        s.corner_smoothing = (num(n, "cornerSmoothing", 0.) * 100.).round() as i32;
        l.filled = false;
        l.stroke = false;
        for key in ["fillPaints", "strokePaints"] {
            let Some((p, overlays)) = field(n, key).as_array().and_then(|v| v.split_first()) else {
                continue;
            };
            if overlays.len() + s.paints.len() > 32 {
                return Err(UNSUPPORTED);
            }
            let stroke = key == "strokePaints";
            for overlay in overlays {
                if str_at(overlay, "type") != "SOLID"
                    || !matches!(str_at(overlay, "blendMode"), "" | "NORMAL" | "PASS_THROUGH")
                {
                    return Err(UNSUPPORTED);
                }
                let c = field(overlay, "color");
                s.paints.push(micron_document::document::Paint {
                    kind: usize::from(stroke),
                    color: color(c)?,
                    alpha: (num(overlay, "opacity", 1.) * num(c, "a", 1.) * 100.).round() as i32,
                    hidden: !flag(overlay, "visible", true),
                    width: if stroke {
                        num(n, "strokeWeight", 1.).round() as i32
                    } else {
                        2
                    },
                    x: 0,
                    y: 4,
                    blur: 8,
                });
            }
            let visible = flag(p, "visible", true);
            if !visible && overlays.is_empty() {
                continue;
            }
            let opacity = num(p, "opacity", 1.);
            let kind = str_at(p, "type");
            if stroke {
                if kind != "SOLID" {
                    return Err(UNSUPPORTED);
                }
                let c = field(p, "color");
                l.stroke = visible;
                s.stroke_color = color(c)?;
                s.stroke_alpha = (opacity * num(c, "a", 1.) * 100.).round() as i32;
                s.weight = (num(n, "strokeWeight", 1.).round() as i32).clamp(1, 200);
                s.stroke_position = POSITIONS
                    .iter()
                    .position(|&x| x == str_at(n, "strokeAlign"))
                    .unwrap_or(0);
                s.stroke_join = JOINS
                    .iter()
                    .position(|&x| x == str_at(n, "strokeJoin"))
                    .unwrap_or(1);
                continue;
            }
            l.filled = visible;
            s.alpha = (opacity * 100.).round() as i32;
            match kind {
                "SOLID" => {
                    let c = field(p, "color");
                    l.fill = color(c)?;
                    s.alpha = (opacity * num(c, "a", 1.) * 100.).round() as i32;
                }
                "IMAGE" | "VIDEO" => {
                    let mut bitmap = self.image(p)?;
                    if kind == "VIDEO" {
                        let V::Bytes(hash) = field(field(p, "video"), "hash") else {
                            return Err(UNSUPPORTED);
                        };
                        if hash.len() != 20 {
                            return Err(INVALID);
                        }
                        let key = hex(hash);
                        if let Some(source) = self.movies.get(&key) {
                            bitmap.video = Some(source.clone());
                        } else {
                            let bytes = self.files.get(key.as_str()).ok_or(UNSUPPORTED)?;
                            bitmap.attach_video(bytes.to_vec())?;
                            self.movies
                                .insert(key, bitmap.video.clone().ok_or(INVALID)?);
                        }
                        let flags = field(n, "videoPlayback");
                        s.playback.autoplay = flag(flags, "autoplay", true);
                        s.playback.looping = flag(flags, "mediaLoop", true);
                        s.playback.sound = !flag(flags, "muted", true);
                    }
                    s.bitmap = Some(bitmap);
                    s.image_mode = MODES
                        .iter()
                        .position(|&x| !x.is_empty() && x == str_at(p, "imageScaleMode"))
                        .unwrap_or(0);
                }
                "GRADIENT_LINEAR" | "GRADIENT_RADIAL" => {
                    let stops = field(p, "stops").as_array().ok_or(INVALID)?;
                    let [first, middle @ .., last] = stops.as_slice() else {
                        return Err(INVALID);
                    };
                    if middle.len() > 32 {
                        return Err(UNSUPPORTED);
                    }
                    let alpha = num(field(first, "color"), "a", 1.);
                    if stops
                        .iter()
                        .any(|v| num(field(v, "color"), "a", 1.) != alpha)
                    {
                        s.stop_alpha = stops
                            .iter()
                            .map(|v| {
                                let a = num(field(v, "color"), "a", 1.);
                                if !(0.0..=1.0).contains(&a) {
                                    return Err(INVALID);
                                }
                                Ok((a * 100.).round() as u8)
                            })
                            .collect::<Result<Vec<_>>>()?;
                        s.alpha = (opacity * 100.).round() as i32;
                    } else {
                        s.alpha = (opacity * alpha * 100.).round() as i32;
                    }
                    l.fill = color(field(first, "color"))?;
                    s.end_color = color(field(last, "color"))?;
                    s.gradient = if kind == "GRADIENT_LINEAR" { 1 } else { 2 };
                    for stop in middle {
                        s.stops.push((
                            (100. * num(stop, "position", 0.)).round() as u8,
                            color(field(stop, "color"))?,
                        ));
                    }
                    let t = field(p, "transform");
                    s.gradient_angle = (num(t, "m01", 0.) / l.h as f32)
                        .atan2(num(t, "m00", 1.) / l.w as f32)
                        .to_degrees()
                        .round() as i32;
                }
                _ => return Err(UNSUPPORTED),
            }
        }
        let mut stack = Vec::new();
        for fx in field(n, "effects").as_array().into_iter().flatten() {
            let kind = EFFECTS
                .iter()
                .position(|&x| x == str_at(fx, "type"))
                .ok_or(UNSUPPORTED)?;
            let mut e = Effect::new(kind);
            let offset = field(fx, "offset");
            e.offset_x = num(offset, "x", 0.).round() as i32;
            e.offset_y = num(offset, "y", 0.).round() as i32;
            e.blur = num(fx, "radius", 0.).round() as i32;
            e.spread = num(fx, "spread", 0.).round() as i32;
            e.muted = !flag(fx, "visible", true);
            if let Some(c) = fx.get("color") {
                e.tint = color(c)?;
                e.strength = (num(c, "a", 1.) * 100.).round() as i32;
            }
            if matches!(kind, 4 | 5) {
                e.effect_options.grain =
                    (num(field(fx, "noiseSize"), "x", 1.).round() as i32).clamp(1, 64);
                e.effect_options.density = (100. * num(fx, "density", 1.)).round() as i32;
                e.strength = (100. * num(fx, "opacity", e.strength as f32 / 100.)).round() as i32;
            } else if kind == 6 {
                e.effect_options.frost =
                    (num(fx, "refractionRadius", 4.).round() as i32).clamp(0, 256);
                e.strength = (100. * num(fx, "specularIntensity", 0.8)).round() as i32;
            }
            stack.push(e);
        }
        l.apply_effect_style(&stack);
        Ok(())
    }
}
