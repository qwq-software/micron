//! Current document format and invariants.

use serde::{Deserialize, Serialize};

use std::sync::Arc;

use base64::{Engine, engine::general_purpose::STANDARD};

#[derive(Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Document {
    /// Original design for lossless exchange. Shared between undo snapshots,
    /// kept outside JSON and stored as a bounded binary project member.
    #[serde(skip)]
    pub fig_source: Option<Arc<[u8]>>,
    /// Local container identity.
    #[serde(skip)]
    pub archive_id: u64,
    pub version: u32,
    pub backgrounds: Vec<Background>,
    pub title: String,
    /// Explicit collections persist even before the first variable is added.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub collections: Vec<String>,
    pub variables: Vec<Variable>,
    pub layers: Vec<Layer>,
    pub order: Vec<usize>,
    pub selection: Vec<usize>,
    pub page: usize,
    pub pages: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LibraryLink {
    pub project: String,
    pub revision: i64,
    pub layer: usize,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct DevUpdate {
    pub completed: bool,
    pub note: String,
    pub time: u64,
    pub revision: [u8; 32],
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Layer {
    /// Imported snapshots also include this ID in the properties. The project
    /// reader always replaces it with the authoritative ZIP node ID.
    #[serde(default, skip_serializing)]
    pub archive_id: u64,
    pub library_link: Option<LibraryLink>,
    pub name: String,
    pub overrides: std::collections::BTreeSet<String>,
    /// None inherits the closest ancestor override, then the page and document modes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub variable_mode: Option<String>,
    pub bindings: std::collections::BTreeMap<String, u64>,
    pub is_group: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub repeat: Option<Repeat>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub slice_export: Option<SliceExport>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub ready_for_dev: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub dev_updates: Vec<DevUpdate>,
    pub locked: bool,
    pub kind: usize,
    pub points: Vec<(f32, f32)>,
    pub interaction: Option<Interaction>,
    pub target: Option<usize>,
    pub page: usize,
    pub component: bool,
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
    pub angle: i32,
    pub opacity: i32,
    pub radius: i32,
    pub fill: u32,
    pub accent: u32,
    pub filled: bool,
    pub visible: bool,
    pub clip: bool,
    pub flip_x: bool,
    pub flip_y: bool,
    pub flow: usize,
    pub gap: i32,
    pub font_size: i32,
    pub bold: bool,
    pub style: Style,
    pub instance: bool,
    pub source: Option<usize>,
    pub parent: Option<usize>,
    pub master_part: Option<usize>,
    pub stroke: bool,
    pub shadow: bool,
    pub guide: bool,
    pub content: String,
}

#[derive(Clone, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Background {
    /// Fallback for layers without a nearer variable mode override.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub variable_mode: Option<String>,
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub effect_styles: std::collections::BTreeMap<String, Vec<Effect>>,
    /// Local container identity.
    #[serde(skip)]
    pub archive_id: u64,
    pub duration_ms: i32,
    pub comments: Vec<Thread>,
    pub color: u32,
    pub opacity: u8,
    pub visible: bool,
    pub export: bool,
}

#[derive(Clone, PartialEq, Debug, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Message {
    pub author: String,
    pub time: u64,
    pub body: String,
}

#[derive(Clone, PartialEq, Debug, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Thread {
    pub point: (i32, i32),
    pub message: Message,
    pub replies: Vec<Message>,
    pub resolved: bool,
}

#[derive(Default, Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Size {
    #[default]
    Fixed,
    Hug,
    Fill,
}

#[derive(Clone, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Modes {
    pub active: String,
    pub other: std::collections::BTreeMap<String, (String, Option<u64>)>,
}

#[derive(Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Variable {
    #[serde(default = "default_collection")]
    pub collection: String,
    pub modes: Option<Modes>,
    pub id: u64,
    pub alias: Option<u64>,
    pub group: String,
    pub name: String,
    pub value: String,
}

#[derive(Clone, PartialEq, Debug, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Exposure {
    pub name: String,
    pub visible: bool,
    pub text: bool,
    pub fill: bool,
    #[serde(default)]
    pub slot: bool,
    /// Zero leaves the number of direct local children unrestricted.
    #[serde(default)]
    pub slot_limit: u16,
}
impl Default for Exposure {
    fn default() -> Self {
        Self {
            name: String::new(),
            visible: true,
            text: true,
            fill: false,
            slot: false,
            slot_limit: 0,
        }
    }
}

fn center_origin() -> [u8; 2] {
    [50, 50]
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GuideOptions {
    pub hidden: bool,
    pub size: i32,
    pub count: i32,
    pub margin: i32,
    pub gutter: i32,
}
impl Default for GuideOptions {
    fn default() -> Self {
        Self {
            hidden: false,
            size: 10,
            count: 5,
            margin: 0,
            gutter: 20,
        }
    }
}
impl GuideOptions {
    pub fn valid(&self) -> bool {
        (1..=10000).contains(&self.size)
            && (1..=256).contains(&self.count)
            && (0..=10000).contains(&self.margin)
            && (0..=10000).contains(&self.gutter)
    }
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct EffectOptions {
    pub density: i32,
    pub grain: i32,
    pub frost: i32,
    pub depth: i32,
    pub tilt_x: i32,
    pub tilt_y: i32,
    pub tilt_z: i32,
    pub hue: i32,
    pub saturation: i32,
    pub distance: i32,
    pub yaw: i32,
}
impl Default for EffectOptions {
    fn default() -> Self {
        Self {
            density: 100,
            grain: 1,
            frost: 4,
            depth: 0,
            tilt_x: 0,
            tilt_y: 0,
            tilt_z: 0,
            hue: 55,
            saturation: 180,
            distance: 480,
            yaw: 35,
        }
    }
}
impl EffectOptions {
    fn is_default(&self) -> bool {
        *self == Self::default()
    }
    fn valid(&self) -> bool {
        (0..=100).contains(&self.density)
            && (1..=64).contains(&self.grain)
            && (0..=256).contains(&self.frost)
            && (0..=2000).contains(&self.depth)
            && (-360..=360).contains(&self.hue)
            && (0..=400).contains(&self.saturation)
            && (10..=10000).contains(&self.distance)
            && (-89..=89).contains(&self.yaw)
            && [self.tilt_x, self.tilt_y, self.tilt_z]
                .iter()
                .all(|v| (-360..=360).contains(v))
    }
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Style {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub extra_effects: Vec<Effect>,
    /// Stable IDs of preferred replacement masters or sets, in author order.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub preferred_swaps: Vec<u64>,
    /// Normalized interior samples and RGB colors. Crossings are derived from the path.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub face_fills: Vec<([f64; 2], u32)>,
    pub exposure: Option<Exposure>,
    pub contours: Option<Vec<Vec<[f64; 2]>>>,
    pub subpixels: [(i32, i16); 4],
    pub span: [usize; 2],
    // Positive entries are pixels, negative entries are fr weights.
    pub tracks: Option<[Vec<i32>; 2]>,
    /// Chords share path vertices. None draws only the edge; a color fills its forward boundary.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub regions: Vec<(usize, usize, Option<u32>)>,
    // Control points indexed by segment start, in normalized layer coordinates.
    pub curves: Option<std::collections::BTreeMap<usize, [f32; 4]>>,
    pub runs: Vec<Run>,
    pub text_align: [usize; 2],
    pub max_lines: usize,
    pub decoration: usize,
    pub stops: Vec<(u8, u32)>,
    /// Opacity percentages in endpoint, interior, endpoint order. Empty means opaque.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub stop_alpha: Vec<u8>,
    pub gradient_angle: i32,
    pub paints: Vec<Paint>,

    pub bitmap: Option<Bitmap>,
    #[serde(default, skip_serializing_if = "Playback::is_default")]
    pub playback: Playback,
    pub image_mode: usize,
    pub crop_zoom: i32,
    pub crop_position: [i32; 2],
    pub keys: Vec<Key>,
    pub corners: Option<[i32; 4]>,
    #[serde(default)]
    pub corner_smoothing: i32,
    pub offset_x: i32,
    pub offset_y: i32,
    pub blur: i32,
    pub spread: i32,
    pub tint: u32,
    pub strength: i32,
    pub muted: bool,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub annotation: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sheet: Option<CanvasSheet>,
    pub description: String,
    pub link: String,
    pub rank: usize,
    pub container: bool,
    pub padding: i32,
    /// Top, right, bottom, left. None uses the shared padding.
    pub insets: Option<[i32; 4]>,
    pub minimum: [i32; 2],
    pub maximum: [i32; 2],
    pub distribute: bool,
    #[serde(default)]
    pub text_baseline: bool,
    #[serde(default)]
    pub include_strokes: bool,
    #[serde(default)]
    pub lock_ratio: bool,
    /// Defaults to last on top. Only flow children participate.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub first_on_top: Option<bool>,
    pub absolute: bool,
    /// Pinned to the slide viewport in presentation, independent of auto layout.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub prototype_fixed: bool,
    /// Scroll vertically until the layer reaches the presentation viewport's top edge.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub prototype_sticky: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub blend: Option<String>,
    /// Pivot in percent of the layer bounds, relative to the unanimated layer.
    #[serde(default = "center_origin")]
    pub motion_origin: [u8; 2],

    pub sizing: [Size; 2],
    pub constraints: [usize; 2],
    pub line_height: i32,
    pub family: usize,
    pub font_weight: i32,
    pub tracking: i32,
    pub paragraph: i32,
    pub gradient: usize,
    pub end_color: u32,
    pub stroke_color: u32,
    pub stroke_alpha: i32,
    pub cap: usize,
    /// Independent start and end decorations on open paths.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub endpoints: Option<[usize; 2]>,
    /// Outer vertex count and inner radius in thousandths.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub radial: Option<[i32; 2]>,
    /// Start angle in degrees, signed sweep and inner radius in percent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub arc: Option<[i32; 3]>,
    pub weight: i32,
    pub stroke_position: usize,
    #[serde(default)]
    pub stroke_join: usize,
    /// Dash and gap lengths in local pixels. None keeps a continuous stroke.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stroke_dash: Option<Vec<i32>>,
    /// Minimum miter angle in hundredths of a degree. SVG defaults to a limit of four.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub miter_angle: Option<u16>,
    #[serde(default)]
    pub width_profile: usize,
    #[serde(default)]
    pub width_reversed: bool,
    #[serde(default)]
    pub width_samples: [i32; 5],
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub width_points: std::collections::BTreeMap<u16, u16>,
    #[serde(default)]
    pub trim_start: i32,
    #[serde(default = "full_percent")]
    pub trim_end: i32,
    #[serde(default)]
    pub stroke_side: usize,
    pub effect: usize,
    #[serde(default, skip_serializing_if = "EffectOptions::is_default")]
    pub effect_options: EffectOptions,
    pub guide: usize,
    #[serde(default)]
    pub guide_options: GuideOptions,
    pub gap_y: i32,
    pub columns: i32,
    pub alignment: usize,
    pub wrap: bool,
    pub alpha: i32,
}

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Paint {
    pub kind: usize,
    pub color: u32,
    pub alpha: i32,
    pub width: i32,
    pub x: i32,
    pub y: i32,
    pub blur: i32,
    pub hidden: bool,
}

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Run {
    pub start: usize,
    pub end: usize,
    pub color: u32,
    pub family: usize,
    pub weight: i32,
}

#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Key {
    /// 0 transform pose, 1 position, 2 size, 3 rotation, 4 opacity,
    /// 5 fill, 6 stroke color, 7 stroke weight, 8 uniform corner radius,
    /// 9 blur, 10 spread, 11 shadow opacity,
    /// 12 gradient end, 13 gradient angle, 14–17 TL, TR, BL, BR, 18–19 path trim start and end.
    #[serde(default)]
    pub fill: u32,
    #[serde(default)]
    pub stroke_color: u32,
    #[serde(default)]
    pub weight: i32,
    #[serde(default)]
    pub radius: i32,
    #[serde(default)]
    pub blur: i32,
    #[serde(default)]
    pub spread: i32,
    #[serde(default)]
    pub strength: i32,
    #[serde(default)]
    pub end_color: u32,
    #[serde(default)]
    pub gradient_angle: i32,
    #[serde(default)]
    pub corners: [i32; 4],
    #[serde(default)]
    pub trim_start: i32,
    #[serde(default = "full_percent")]
    pub trim_end: i32,
    #[serde(default = "full_percent")]
    pub fill_alpha: i32,
    #[serde(default = "full_percent")]
    pub stroke_alpha: i32,
    pub track: usize,
    pub ms: i32,
    pub ease: usize,
    /// Outgoing cubic control points (x1,y1,x2,y2), in thousandths.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub curve: Option<[u16; 4]>,
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
    pub angle: i32,
    pub opacity: i32,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Repeat {
    pub radial: bool,
    pub count: i32,
    pub dx: i32,
    pub dy: i32,
    pub angle: i32,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SliceExport {
    pub scale: usize,
    pub format: usize,
    pub suffix: String,
}
impl Default for SliceExport {
    fn default() -> Self {
        Self {
            scale: 1,
            format: 0,
            suffix: String::new(),
        }
    }
}
pub const SLICE_KIND: usize = 16;
pub const TOOLS: [&str; 17] = [
    "Move",
    "Frame",
    "Rectangle",
    "Vector",
    "Text",
    "Section",
    "Comment",
    "Ellipse",
    "Hand",
    "Line",
    "Pencil",
    "Triangle",
    "Star",
    "Polygon",
    "Arrow",
    "Brush",
    "Slice",
];

// Documents and rich text runs persist these indices. Append new families.
pub const FONTS: [&str; 14] = [
    "Inter",
    "Arial",
    "Georgia",
    "Menlo",
    "PingFang SC",
    "Noto Sans SC",
    "Noto Serif SC",
    "Lato",
    "Montserrat",
    "Nunito",
    "Space Grotesk",
    "Playfair Display",
    "Source Serif 4",
    "JetBrains Mono",
];

/// Source lives with the layer, independent of its editable display name.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum CanvasSheet {
    Code(String),
    Spec(String),
    Wgsl(String),
}
impl CanvasSheet {
    pub fn source(&self) -> &str {
        match self {
            Self::Code(s) | Self::Wgsl(s) | Self::Spec(s) => s,
        }
    }
    pub fn code(&self) -> bool {
        matches!(self, Self::Code(_) | Self::Wgsl(_))
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Playback {
    pub autoplay: bool,
    pub looping: bool,
    pub sound: bool,
}
impl Default for Playback {
    fn default() -> Self {
        Self {
            autoplay: true,
            looping: true,
            sound: false,
        }
    }
}
impl Playback {
    fn is_default(&self) -> bool {
        *self == Self::default()
    }
}

#[derive(Clone, Debug, serde::Deserialize)]
#[serde(try_from = "String")]
pub struct Bitmap {
    /// Source movie, shared across instances. URI and pixels always describe the still poster.
    pub video: Option<Arc<[u8]>>,
    pub uri: Arc<str>,
    pub pixels: Arc<[u8]>,
    pub w: u32,
    pub h: u32,
}
impl PartialEq for Bitmap {
    fn eq(&self, other: &Self) -> bool {
        (Arc::ptr_eq(&self.uri, &other.uri) || self.uri == other.uri)
            && match (&self.video, &other.video) {
                (Some(a), Some(b)) => Arc::ptr_eq(a, b) || a == b,
                (None, None) => true,
                _ => false,
            }
    }
}
impl Serialize for Bitmap {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        if let Some(movie) = &self.video {
            return serializer.serialize_str(&format!(
                "{};movie,{}",
                self.uri,
                STANDARD.encode(movie)
            ));
        }
        serializer.serialize_str(&self.uri)
    }
}
impl TryFrom<String> for Bitmap {
    type Error = &'static str;
    fn try_from(s: String) -> Result<Self, Self::Error> {
        if let Some((poster, movie)) = s.split_once(";movie,") {
            if movie.len() > Self::VIDEO_LIMIT * 4 / 3 {
                return Err("Video too large");
            }
            let mut b = Self::try_from(poster.to_owned())?;
            b.attach_video(STANDARD.decode(movie).map_err(|_| "Invalid video")?)?;
            return Ok(b);
        }
        let (_, data) = s.split_once(',').ok_or("Missing image")?;
        if data.len() > 32 * 1024 * 1024 {
            return Err("Image too large");
        }
        Self::load(&STANDARD.decode(data).map_err(|_| "Invalid bitmap")?)
    }
}
impl Bitmap {
    pub const VIDEO_LIMIT: usize = 300 * 1024 * 1024;
    pub fn movie_type(bytes: &[u8]) -> Option<(&'static str, &'static str)> {
        if bytes.starts_with(&[0x1a, 0x45, 0xdf, 0xa3])
            && bytes.windows(4).take(256).any(|v| v == b"webm")
        {
            Some(("video/webm", "webm"))
        } else if bytes.len() >= 12 && &bytes[4..8] == b"ftyp" {
            match &bytes[8..12] {
                b"qt  " => Some(("video/quicktime", "mov")),
                b"avif" | b"heic" | b"mif1" => None,
                _ => Some(("video/mp4", "mp4")),
            }
        } else {
            None
        }
    }
    pub fn attach_video(&mut self, bytes: Vec<u8>) -> Result<(), &'static str> {
        if bytes.len() > Self::VIDEO_LIMIT {
            return Err("Video too large");
        }
        Self::movie_type(&bytes).ok_or("Invalid video")?;
        self.video = Some(bytes.into());
        Ok(())
    }
    pub fn load(bytes: &[u8]) -> Result<Self, &'static str> {
        if bytes.len() > 24 * 1024 * 1024 {
            return Err("Image exceeds 24 MB");
        }
        let mime = match ::image::guess_format(bytes) {
            Ok(::image::ImageFormat::Png) => "png",
            Ok(::image::ImageFormat::Jpeg) => "jpeg",
            _ => return Err("Choose a PNG or JPEG"),
        };
        let (w, h) = ::image::ImageReader::new(std::io::Cursor::new(bytes))
            .with_guessed_format()
            .map_err(|_| "Invalid format")?
            .into_dimensions()
            .map_err(|_| "Invalid image")?;
        if u64::from(w) * u64::from(h) > 16777216 {
            return Err("Image exceeds 16 megapixels");
        }
        let pixels = ::image::load_from_memory(bytes)
            .map_err(|_| "Invalid image")?
            .into_rgba8()
            .into_raw();
        Ok(Self {
            video: None,
            uri: format!("data:image/{mime};base64,{}", STANDARD.encode(bytes)).into(),
            pixels: pixels.into(),
            w,
            h,
        })
    }
}

impl Paint {
    pub fn valid(&self) -> bool {
        self.kind < 3
            && self.color <= 0xffffff
            && (0..=100).contains(&self.alpha)
            && (0..=200).contains(&self.width)
            && (0..=500).contains(&self.blur)
            && self.x.unsigned_abs() < 10000
            && self.y.unsigned_abs() < 10000
    }
}

impl Run {
    pub fn valid(&self) -> bool {
        self.start < self.end
            && self.family < FONTS.len()
            && self.color <= 0xffffff
            && (1..=1000).contains(&self.weight)
    }
}

fn full_percent() -> i32 {
    100
}
impl Key {
    pub fn from_layer(l: &Layer, ms: i32) -> Self {
        Self {
            ms,
            track: 0,
            ease: 0,
            curve: None,
            x: l.x,
            y: l.y,
            w: l.w,
            h: l.h,
            angle: l.angle,
            opacity: l.opacity,
            fill: l.fill,
            stroke_color: l.style.stroke_color,
            fill_alpha: l.style.alpha,
            stroke_alpha: l.style.stroke_alpha,
            trim_start: l.style.trim_start,
            trim_end: l.style.trim_end,
            weight: l.style.weight,
            radius: l.radius,
            blur: l.style.blur,
            spread: l.style.spread,
            strength: l.style.strength,
            end_color: l.style.end_color,
            gradient_angle: l.style.gradient_angle,
            corners: l.style.corners.unwrap_or([l.radius; 4]),
        }
    }
    pub fn valid(&self) -> bool {
        self.track <= 19
            && [
                self.trim_start,
                self.trim_end,
                self.fill_alpha,
                self.stroke_alpha,
            ]
            .iter()
            .all(|v| (0..=100).contains(v))
            && self.end_color <= 0xffffff
            && self.corners.iter().all(|r| (0..=100000).contains(r))
            && (0..=256).contains(&self.blur)
            && (-256..=256).contains(&self.spread)
            && (0..=100).contains(&self.strength)
            && self.fill <= 0xffffff
            && self.stroke_color <= 0xffffff
            && (self.track != 7 || (1..=200).contains(&self.weight))
            && (self.track != 8 || (0..=100000).contains(&self.radius))
            && self.ease < 4
            && self.curve.is_none_or(|c| c.into_iter().all(|v| v <= 1000))
            && (0..=20000).contains(&self.ms)
            && (1..=100000).contains(&self.w)
            && (1..=100000).contains(&self.h)
            && (0..=100).contains(&self.opacity)
            && self.x.unsigned_abs() < 10000000
            && self.y.unsigned_abs() < 10000000
    }
}

pub fn default_collection() -> String {
    "Collection 1".into()
}

impl Variable {
    pub fn property(&self) -> &str {
        match self.group.as_str() {
            "Dark" | "Light" => "Fill",

            g => g,
        }
    }
}

pub fn resolve(vs: &mut [Variable]) -> bool {
    use std::collections::{HashMap, VecDeque};
    let mut by_id = HashMap::new();
    let mut next = vec![vec![]; vs.len()];
    let mut ready = VecDeque::new();
    for (n, v) in vs.iter().enumerate() {
        if by_id.insert(v.id, n).is_some() {
            return false;
        }
    }
    for (n, v) in vs.iter().enumerate() {
        if let Some(id) = v.alias {
            let Some(&j) = by_id.get(&id) else {
                return false;
            };
            if (vs[j].property() == "Fill") != (v.property() == "Fill") {
                return false;
            }
            next[j].push(n)
        } else {
            ready.push_back(n)
        }
    }
    let mut count = 0;
    while let Some(j) = ready.pop_front() {
        count += 1;
        for &n in &next[j] {
            vs[n].value = vs[j].value.clone();
            ready.push_back(n)
        }
    }
    count == vs.len()
}
pub fn valid_variables(vs: &[Variable]) -> bool {
    let mut copy = vs.to_vec();
    if !resolve(&mut copy) || copy != vs {
        return false;
    }
    let Some(first) = vs.first().and_then(|v| v.modes.as_ref()) else {
        return vs.iter().all(|v| v.modes.is_none());
    };
    let valid_name = |name: &str| !name.trim().is_empty() && name.len() <= 64;
    if !valid_name(&first.active)
        || first.other.contains_key(&first.active)
        || first.other.len() > 15
        || first.other.is_empty()
        || !first.other.keys().all(|name| valid_name(name))
    {
        return false;
    }
    if vs.iter().any(|v| {
        v.modes
            .as_ref()
            .is_none_or(|m| m.active != first.active || m.other.keys().ne(first.other.keys()))
    }) {
        return false;
    }
    for name in first.other.keys() {
        for (dst, src) in copy.iter_mut().zip(vs) {
            (dst.value, dst.alias) = src.modes.as_ref().unwrap().other[name].clone();
        }
        if !resolve(&mut copy)
            || copy
                .iter()
                .zip(vs)
                .any(|(a, b)| a.value != b.modes.as_ref().unwrap().other[name].0)
        {
            return false;
        }
    }
    true
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Trigger {
    Click,
    Hover,
    Press,
    Drag,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Interaction {
    pub smart_ms: Option<u16>,
    pub events: std::collections::BTreeSet<Trigger>,
    pub overlay: bool,
    pub condition: Option<(u64, String)>,
    /// Additional clauses: true starts a new OR group; false joins with AND.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub clauses: Vec<(bool, u64, String)>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub else_actions: Vec<(u64, String)>,
    /// Preview-only assignments run in order before navigation. Operands are
    /// stable variable IDs, never evaluated as code or document paths.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub actions: Vec<(u64, String)>,
}
impl Default for Interaction {
    fn default() -> Self {
        Self {
            smart_ms: None,
            events: [Trigger::Click].into(),
            overlay: false,
            condition: None,
            clauses: vec![],
            else_actions: vec![],
            actions: vec![],
        }
    }
}
pub const VERSION: u32 = 1;

/// Report the failing JSON field without echoing arbitrary document values.
pub fn decode_at<'a, T: Deserialize<'a>>(value: &'a serde_json::Value) -> Result<T, String> {
    serde_path_to_error::deserialize(value).map_err(|e| {
        let path = e.path().to_string();
        let reason = e.inner().to_string();
        let detail = reason
            .split_once(", expected ")
            .map(|(_, want)| format!("expected {want}"))
            .unwrap_or_else(|| "invalid value".into());
        format!(
            "{}: {}",
            path.chars().take(180).collect::<String>(),
            detail.chars().take(180).collect::<String>()
        )
    })
}
#[test]
fn nested_field_diagnostic() {
    let mut doc = Document::blank();
    doc.layers.push(Layer::new("a", 0));
    let mut v = serde_json::json!(doc);
    v["layers"][0]["overrides"] = serde_json::json!({});
    assert!(
        decode_at::<Document>(&v)
            .err()
            .unwrap()
            .contains("layers[0].overrides")
    );
}
pub const MAX_LAYERS: usize = 131_072;
/// Shared byte budget for the desktop project and interchange readers.
pub const MAX_PROJECT_BYTES: usize = 512 << 20;

/// Preserve live indices. Reclaim tombstones only under slot pressure, so normal
/// append operations stay constant-time and existing selections remain stable.
pub fn insertion_slots(len: usize, order: &[usize], count: usize) -> Option<Vec<usize>> {
    if len > MAX_LAYERS || order.len().checked_add(count)? > MAX_LAYERS {
        return None;
    }
    if len + count <= MAX_LAYERS {
        return Some((len..len + count).collect());
    }
    let mut used = vec![false; len];
    for &i in order {
        *used.get_mut(i)? = true;
    }
    Some(
        (0..len)
            .filter(|&i| !used[i])
            .chain(len..MAX_LAYERS)
            .take(count)
            .collect(),
    )
}

#[test]
fn pressure_reuses_only_vacant_slots() {
    assert_eq!(
        insertion_slots(MAX_LAYERS - 1, &[0, 2], 3),
        Some(vec![1, 3, 4])
    );
    assert_eq!(insertion_slots(5, &[0, 2], 2), Some(vec![5, 6]));
    assert!(insertion_slots(MAX_LAYERS, &(0..MAX_LAYERS).collect::<Vec<_>>(), 1).is_none());
    assert!(insertion_slots(1, &[0], usize::MAX).is_none());
}
pub fn validate(doc: &Document) -> Result<(), &'static str> {
    let valid_mode = |mode: &Option<String>| {
        mode.as_ref().is_none_or(|name| {
            doc.variables
                .first()
                .and_then(|v| v.modes.as_ref())
                .is_some_and(|m| m.active == *name || m.other.contains_key(name))
        })
    };
    if doc.version != VERSION || doc.pages.len() != doc.backgrounds.len() || doc.pages.len() > 500 {
        return Err("Unsupported document version or page count");
    }

    let mut names = std::collections::HashSet::new();
    let valid = |s: &str| {
        !s.trim().is_empty() && s.trim() == s && s.len() <= 128 && !s.chars().any(char::is_control)
    };
    if doc
        .collections
        .iter()
        .any(|s| !valid(s) || !names.insert(s))
        || doc.variables.iter().any(|v| !valid(&v.collection))
    {
        return Err("Invalid variable collection");
    }
    if doc.backgrounds.iter().any(|b| b.opacity > 100) {
        return Err("backgrounds.opacity must be 0–100");
    }
    if doc.layers.len() > MAX_LAYERS
        || doc.order.len() > doc.layers.len()
        || doc.selection.len() > doc.order.len()
    {
        return Err("Invalid layer or selection count");
    }
    // Layer IDs index the backing array. Only entries in order are live.
    let mut live = vec![false; doc.layers.len()];
    for &i in &doc.order {
        if i >= live.len() || std::mem::replace(&mut live[i], true) {
            return Err("Invalid layer order");
        }
    }
    for &i in &doc.order {
        let l = &doc.layers[i];
        if [l.source, l.master_part, l.target]
            .into_iter()
            .flatten()
            .any(|j| !live.get(j).copied().unwrap_or(false))
            || l.source == Some(i)
            || l.master_part == Some(i)
        {
            return Err("Dangling or recursive layer reference");
        }
    }
    let mut selected = vec![false; live.len()];
    for &i in &doc.selection {
        if !live.get(i).copied().unwrap_or(false)
            || doc.layers[i].page != doc.page
            || std::mem::replace(&mut selected[i], true)
        {
            return Err("Invalid selection");
        }
    }
    let valid = doc.backgrounds.iter().all(|bg| {
        bg.effect_styles.len() <= 128
            && bg.effect_styles.iter().all(|(name, stack)| {
                !name.trim().is_empty()
                    && name.len() <= 128
                    && (1..=32).contains(&stack.len())
                    && stack.iter().all(Effect::valid)
            })
            && bg.opacity <= 100
            && bg.color <= 0xffffff
            && (1000..=20000).contains(&bg.duration_ms)
            && bg.duration_ms % 1000 == 0
    }) && doc.page < doc.pages.len()
        && doc.backgrounds.iter().all(|b| valid_mode(&b.variable_mode))
        && doc.layers.iter().all(|l| {
            l.page < doc.pages.len()
                && valid_mode(&l.variable_mode)
                && l.library_link.as_ref().is_none_or(|link| {
                    !link.project.trim().is_empty()
                        && link.project.len() <= 120
                        && link.revision > 0
                        && link.layer < MAX_LAYERS
                })
                && (1..=100000).contains(&l.w)
                && (1..=100000).contains(&l.h)
                && l.x.unsigned_abs() < 10000000
                && l.y.unsigned_abs() < 10000000
                && l.parent.is_none_or(|j| {
                    j < doc.layers.len()
                        && doc.layers[j].page == l.page
                        && matches!(doc.layers[j].kind, 1 | 5)
                })
                && l.source.is_none_or(|j| {
                    j < doc.layers.len() && doc.layers[j].component && !doc.layers[j].instance
                })
                && l.master_part.is_none_or(|j| j < doc.layers.len())
                && l.interaction.as_ref().is_none_or(|r| {
                    r.smart_ms.is_none_or(|t| (1..=10000).contains(&t))
                        && !r.events.is_empty()
                        && r.clauses.len() < 16
                        && (r.condition.is_some()
                            || (r.clauses.is_empty() && r.else_actions.is_empty()))
                        && r.clauses
                            .iter()
                            .all(|(_, _, v)| !v.is_empty() && v.len() <= 128)
                        && r.actions.len() <= 16
                        && r.else_actions.len() <= 16
                        && r.actions
                            .iter()
                            .chain(&r.else_actions)
                            .all(|(_, v)| !v.is_empty() && v.len() <= 128)
                        && r.condition
                            .as_ref()
                            .is_none_or(|(_, v)| !v.is_empty() && v.len() <= 128)
                })
                && l.target.is_none_or(|i| i < doc.layers.len())
                && l.slice_export.as_ref().is_none_or(|s| {
                    l.kind == SLICE_KIND
                        && (1..=4).contains(&s.scale)
                        && s.format < 5
                        && s.suffix.chars().count() <= 32
                        && !s
                            .suffix
                            .chars()
                            .any(|c| c.is_control() || r#"\/:*?"<>|"#.contains(c))
                })
                && l.repeat.is_none_or(|r| {
                    l.is_group
                        && (1..=100).contains(&r.count)
                        && (-100000..=100000).contains(&r.dx)
                        && (-100000..=100000).contains(&r.dy)
                        && (-360..=360).contains(&r.angle)
                })
                && (!l.is_group || (l.kind == 1 && !l.style.container))
                && (l.style.container == (l.flow != 0))
                && (l.flow == 0 || l.kind == 1)
                && (-10000..=10000).contains(&l.gap)
                && (l.flow != 3 || l.gap >= 0)
                && (1..=512).contains(&l.font_size)
                && (0..=100).contains(&l.opacity)
                && l.points
                    .iter()
                    .all(|&(x, y)| (0.0..=1.0).contains(&x) && (0.0..=1.0).contains(&y))
                && l.flow <= 3
                && l.style.constraints.iter().all(|&c| c < 5)
                && (0..=10000).contains(&l.style.line_height)
                && l.style.image_mode < 5
                && l.style
                    .subpixels
                    .iter()
                    .all(|(_, n)| n.unsigned_abs() <= 500)
                && l.style.preferred_swaps.len() <= 128
                && !l.style.preferred_swaps.contains(&0)
                && l.style.span.iter().all(|n| (1..=64).contains(n))
                && l.style.tracks.as_ref().is_none_or(|axes| {
                    axes.iter().all(|ts| {
                        ts.len() <= 128 && ts.iter().all(|&t| (-100..=10000).contains(&t) && t != 0)
                    })
                })
                && l.style
                    .exposure
                    .as_ref()
                    .is_none_or(|e| e.name.chars().count() <= 100 && e.slot_limit <= 10000)
                && l.style.contours.as_ref().is_none_or(|paths| {
                    matches!(l.kind, 1 | 3)
                        && l.points.is_empty()
                        && !paths.is_empty()
                        && paths.iter().map(Vec::len).sum::<usize>() <= 16384
                        && paths.iter().all(|p| {
                            p.len() >= 3 && p.iter().flatten().all(|v| (0.0..=1.0).contains(v))
                        })
                })
                && l.style.face_fills.len() <= 128
                && l.style
                    .face_fills
                    .iter()
                    .all(|(p, c)| *c <= 0xffffff && p.iter().all(|v| (0.0..=1.0).contains(v)))
                && l.style.regions.len() <= 128
                && l.style.regions.iter().all(|&(a, b, color)| {
                    b < l.points.len()
                        && b.saturating_sub(a) >= 2
                        && color.is_none_or(|c| c <= 0xffffff)
                })
                && l.style
                    .regions
                    .iter()
                    .map(|&(a, b, _)| b - a)
                    .sum::<usize>()
                    <= 16384
                && l.style.curves.as_ref().is_none_or(|c| {
                    c.iter().all(|(&i, pts)| {
                        i < l.points.len().saturating_sub(1)
                            && pts.iter().all(|p| (0.0..=1.0).contains(p))
                    })
                })
                && l.style.runs.len() <= 256
                && l.style.runs.iter().all(Run::valid)
                && l.style.text_align.iter().all(|&n| n < 3)
                && l.style.max_lines <= 10000
                && l.style.decoration < 3
                && l.style.stops.len() <= 32
                && (l.style.stop_alpha.is_empty()
                    || (l.style.stop_alpha.len() == l.style.stops.len() + 2
                        && l.style.stop_alpha.iter().all(|&a| a <= 100)))
                && l.style
                    .stops
                    .iter()
                    .all(|&(p, c)| p <= 100 && c <= 0xffffff)
                && l.style.paints.len() <= 32
                && l.style.paints.iter().all(|p| p.valid())
                && (100..=800).contains(&l.style.crop_zoom)
                && l.style.crop_position.iter().all(|v| (0..=100).contains(v))
                && l.style.family < FONTS.len()
                && (l.style.font_weight == 0 || (1..=1000).contains(&l.style.font_weight))
                && (-100..=500).contains(&l.style.tracking)
                && (0..=10000).contains(&l.style.paragraph)
                && (0..=100).contains(&l.style.alpha)
                && (0..=100).contains(&l.style.stroke_alpha)
                && l.fill <= 0xffffff
                && l.accent <= 0xffffff
                && l.style.stroke_color <= 0xffffff
                && l.style.tint <= 0xffffff
                && l.style.gradient < 3
                && l.style.end_color <= 0xffffff
                && l.style.guide < 3
                && l.style.guide_options.valid()
                && l.style.alignment < 9
                && (0..=10000).contains(&l.style.gap_y)
                && (0..=10000).contains(&l.style.padding)
                && l.style
                    .insets
                    .is_none_or(|s| s.iter().all(|n| (0..=10000).contains(n)))
                && (0..2).all(|a| {
                    let (lo, hi) = (l.style.minimum[a], l.style.maximum[a]);
                    (0..=100000).contains(&lo)
                        && (0..=100000).contains(&hi)
                        && (hi == 0 || lo <= hi)
                })
                && l.style.offset_x.unsigned_abs() <= 99999
                && l.style.offset_y.unsigned_abs() <= 99999
                && (-256..=256).contains(&l.style.spread)
                && l.style
                    .keys
                    .iter()
                    .all(|k| k.valid() && k.ms <= doc.backgrounds[l.page].duration_ms)
                && l.style
                    .keys
                    .windows(2)
                    .all(|p| (p[0].ms, p[0].track) < (p[1].ms, p[1].track))
                && (0..=256).contains(&l.style.blur)
                && (0..=100).contains(&l.style.strength)
                && l.style.cap < 3
                && l.style
                    .endpoints
                    .is_none_or(|ends| ends.iter().all(|v| *v < 8))
                && l.style.radial.is_none_or(|[n, r]| {
                    (3..=if l.kind == 12 { 60 } else { 100 }).contains(&n)
                        && (1..=1000).contains(&r)
                })
                && l.style.arc.is_none_or(|[a, s, r]| {
                    (0..360).contains(&a) && (-100..=100).contains(&s) && (0..=100).contains(&r)
                })
                && l.style.stroke_join < 3
                && l.style.stroke_dash.as_deref().is_none_or(Layer::valid_dash)
                && l.style
                    .miter_angle
                    .is_none_or(|v| (100..=18000).contains(&v))
                && (0..=100).contains(&l.style.corner_smoothing)
                && l.style.valid_width_profile()
                && l.style.stroke_side < 5
                && (0..=100).contains(&l.style.trim_start)
                && (0..=100).contains(&l.style.trim_end)
                && l.style.effect < 10
                && l.style.effect_options.valid()
                && l.style.extra_effects.len() <= 31
                && (l.shadow || l.style.extra_effects.is_empty())
                && l.style.extra_effects.iter().all(Effect::valid)
                && l.style.stroke_position < 3
                && (1..=200).contains(&l.style.weight)
                && l.style.motion_origin.iter().all(|&n| n <= 100)
                && l.style.blend.as_deref().is_none_or(|s| BLENDS.contains(&s))
                && !(l.style.prototype_fixed && l.style.prototype_sticky)
                && (0..=128).contains(&l.style.columns)
                && l.kind != 6
                && l.kind < TOOLS.len()
        });
    if !valid || !valid_variables(&doc.variables) {
        return Err("Invalid layer, variable, page or selection");
    }
    // Cache parent depth so validating a wide nested frame visits each edge once.
    let mut depths = vec![None; live.len()];
    let mut path = Vec::new();
    for &i in &doc.order {
        let mut cursor = Some(i);
        let mut depth = 0;
        while let Some(j) = cursor {
            if !live.get(j).copied().unwrap_or(false) || path.len() > 128 {
                return Err("Invalid layer hierarchy");
            }
            if let Some(known) = depths[j] {
                depth = known;
                break;
            }
            path.push(j);
            cursor = doc.layers[j].parent;
        }
        if depth + path.len() > 129 {
            return Err("Invalid layer hierarchy");
        }
        while let Some(j) = path.pop() {
            depth += 1;
            depths[j] = Some(depth);
        }
    }
    Ok(())
}

use serde_json::Value;
pub fn steps(plan: &Value) -> Result<&Vec<Value>, String> {
    let list = plan["steps"].as_array().ok_or("Expected steps")?;
    if list.is_empty() || list.len() > 32 {
        return Err("Expected 1–32 steps".into());
    }
    for step in list {
        let value = &step["value"];
        let range = match step["field"].as_str() {
            Some("name")
                if value
                    .as_str()
                    .is_some_and(|s| !s.trim().is_empty() && s.len() <= 128) =>
            {
                continue;
            }
            Some("fill") => 0..=0xffffff,
            Some("x" | "y") => -9999999..=9999999,
            Some("w" | "h") => 1..=100000,
            Some("opacity") => 0..=100,
            Some("angle") => -360..=360,
            Some("font_size") => 1..=512,
            _ => return Err("Unsupported plugin field".into()),
        };
        if matches!(step["field"].as_str(), Some("x" | "y" | "w" | "h"))
            && value
                .as_f64()
                .is_some_and(|n| (*range.start() as f64..=*range.end() as f64).contains(&n))
        {
            continue;
        }
        if !value.as_i64().is_some_and(|n| range.contains(&n)) {
            return Err("Invalid plugin value".into());
        }
    }
    Ok(list)
}

pub const BLENDS: [&str; 16] = [
    "normal",
    "darken",
    "multiply",
    "color-burn",
    "lighten",
    "screen",
    "color-dodge",
    "overlay",
    "soft-light",
    "hard-light",
    "difference",
    "exclusion",
    "hue",
    "saturation",
    "color",
    "luminosity",
];

#[test]
fn rejects_references_to_inactive_layers() {
    let mut d = Document::blank();
    d.layers = vec![Layer::new("a", 0), Layer::new("b", 0)];
    d.order = vec![0];
    d.layers[1].component = true;
    assert!(validate(&d).is_ok());
    for field in 0..3 {
        let mut copy = d.clone();
        let l = &mut copy.layers[0];
        match field {
            0 => l.target = Some(1),
            1 => l.source = Some(1),
            _ => l.master_part = Some(1),
        }
        assert!(validate(&copy).is_err());
    }
    d.layers[0].style.effect_options.density = 101;
    assert!(validate(&d).is_err());
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Effect {
    pub effect: usize,
    pub effect_options: EffectOptions,
    pub offset_x: i32,
    pub offset_y: i32,
    pub blur: i32,
    pub spread: i32,
    pub tint: u32,
    pub strength: i32,
    pub muted: bool,
}

impl Effect {
    pub fn new(effect: usize) -> Self {
        Self {
            effect,
            effect_options: EffectOptions::default(),
            offset_x: 0,
            offset_y: 4,
            blur: 4,
            spread: 0,
            tint: 0,
            strength: if effect == 6 { 80 } else { 25 },
            muted: false,
        }
    }
    fn valid(&self) -> bool {
        self.effect < 10
            && self.effect_options.valid()
            && self.tint <= 0xffffff
            && self.offset_x.unsigned_abs() <= 99999
            && self.offset_y.unsigned_abs() <= 99999
            && (-256..=256).contains(&self.spread)
            && (0..=256).contains(&self.blur)
            && (0..=100).contains(&self.strength)
    }
}

impl Style {
    pub fn gradient_stops(&self, fill: u32) -> Vec<(u8, u32, u8)> {
        let mut stops: Vec<_> = std::iter::once((0, fill))
            .chain(self.stops.iter().copied())
            .chain([(100, self.end_color)])
            .enumerate()
            .map(|(i, (p, c))| (p, c, self.stop_alpha.get(i).copied().unwrap_or(100)))
            .collect();
        stops.sort_by_key(|s| s.0);
        stops
    }

    pub fn clear_stops(&mut self) {
        self.stops.clear();
        self.stop_alpha.clear();
    }

    pub fn sort_stops(&mut self) {
        let sorted = self.gradient_stops(0);
        for (i, &(p, c, a)) in sorted[1..sorted.len() - 1].iter().enumerate() {
            self.stops[i] = (p, c);
            if let Some(alpha) = self.stop_alpha.get_mut(i + 1) {
                *alpha = a;
            }
        }
    }

    pub const MAX_WIDTH_POINTS: usize = 128;

    /// Used for both saved documents and intermediate editor transactions.
    pub fn valid_width_profile(&self) -> bool {
        self.width_profile <= 6
            && self.width_points.len() <= Self::MAX_WIDTH_POINTS
            && self
                .width_points
                .iter()
                .all(|(&p, &w)| p <= 10000 && w <= 400)
            && self.width_samples.iter().all(|n| (0..=100).contains(n))
    }

    pub fn effect_at(&self, index: usize) -> Option<Effect> {
        if index != 0 {
            return self.extra_effects.get(index - 1).cloned();
        }
        Some(Effect {
            effect: self.effect,
            effect_options: self.effect_options.clone(),
            offset_x: self.offset_x,
            offset_y: self.offset_y,
            blur: self.blur,
            spread: self.spread,
            tint: self.tint,
            strength: self.strength,
            muted: self.muted,
        })
    }
    pub fn edit_effect(&mut self, index: usize, change: impl FnOnce(&mut Effect)) {
        if index != 0 {
            if let Some(item) = self.extra_effects.get_mut(index - 1) {
                change(item)
            }
            return;
        }
        let mut item = self.effect_at(0).unwrap();
        change(&mut item);
        self.effect = item.effect;
        self.effect_options = item.effect_options;
        self.offset_x = item.offset_x;
        self.offset_y = item.offset_y;
        self.blur = item.blur;
        self.spread = item.spread;
        self.tint = item.tint;
        self.strength = item.strength;
        self.muted = item.muted;
    }
}
impl Layer {
    pub fn valid_dash(pattern: &[i32]) -> bool {
        (2..=64).contains(&pattern.len())
            && pattern.len().is_multiple_of(2)
            && pattern.iter().all(|v| (1..=10000).contains(v))
    }
    pub fn dash_pattern(&self) -> Option<String> {
        self.style.stroke_dash.as_ref().map(|values| {
            values
                .iter()
                .map(i32::to_string)
                .collect::<Vec<_>>()
                .join(" ")
        })
    }
    pub fn miter_limit(&self) -> f64 {
        self.style.miter_angle.map_or(4., |angle| {
            (f64::from(angle) / 200.).to_radians().sin().recip()
        })
    }
    pub fn supports_trim(&self) -> bool {
        self.kind != 4
            && self.style.contours.is_none()
            && self.style.stroke_side == 0
            && self.style.width_profile == 0
    }
    pub fn effect_stack(&self) -> Vec<Effect> {
        if !self.shadow {
            return Vec::new();
        }
        self.style
            .effect_at(0)
            .into_iter()
            .chain(self.style.extra_effects.iter().cloned())
            .collect()
    }
    pub fn apply_effect_style(&mut self, stack: &[Effect]) {
        if let Some((head, tail)) = stack.split_first() {
            self.shadow = true;
            self.style.edit_effect(0, |fx| *fx = head.clone());
            self.style.extra_effects = tail.to_vec();
        }
    }
    pub fn add_effect(&mut self, kind: usize) {
        if self.shadow {
            if self.style.extra_effects.len() >= 31 {
                return;
            }
            let old = self.style.effect_at(0).unwrap();
            self.style.extra_effects.insert(0, old);
        }
        self.shadow = true;
        self.style.edit_effect(0, |e| *e = Effect::new(kind));
    }
    pub fn remove_effect(&mut self, index: usize) {
        if index > 0 {
            if index <= self.style.extra_effects.len() {
                self.style.extra_effects.remove(index - 1);
            }
        } else if self.style.extra_effects.is_empty() {
            self.shadow = false;
        } else {
            let next = self.style.extra_effects.remove(0);
            self.style.edit_effect(0, |e| *e = next);
        }
    }
}
#[test]
fn effect_stack_round_trip_and_validation() {
    let mut d = Document::blank();
    let mut l = Layer::new("Effects", 0);
    l.kind = 2;
    for kind in 0..10 {
        l.add_effect(kind);
    }
    l.style.edit_effect(2, |e| e.effect_options.hue = 122);
    d.layers.push(l);
    d.order.push(0);
    assert!(validate(&d).is_ok());
    let mut copy: Document = serde_json::from_value(serde_json::to_value(&d).unwrap()).unwrap();
    assert_eq!(
        copy.layers[0].style.extra_effects,
        d.layers[0].style.extra_effects
    );
    copy.layers[0].style.extra_effects[1].effect_options.hue = 361;
    assert!(validate(&copy).is_err());
    for kind in (0..10).rev() {
        assert_eq!(d.layers[0].style.effect, kind);
        d.layers[0].remove_effect(0);
    }
    assert!(!d.layers[0].shadow);
}

#[test]
fn imported_layer_identity_is_accepted_without_duplicating_it_on_disk() {
    let mut value = serde_json::to_value(Layer::new("Component", 0)).unwrap();
    value["archive_id"] = serde_json::json!(123);
    let layer: Layer = serde_json::from_value(value).unwrap();
    assert_eq!(layer.archive_id, 123);
    assert!(
        serde_json::to_value(layer)
            .unwrap()
            .get("archive_id")
            .is_none()
    );
}
