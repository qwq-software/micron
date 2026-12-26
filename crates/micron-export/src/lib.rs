//! SVG serialization and file encoders. The caller supplies font resolution.
pub mod effects;
mod pdf;
mod raster;
pub mod shape;
pub mod sheets;
pub mod tokens;
pub use effects::grain_seed;
pub use raster::{Profile, png};
use resvg::{tiny_skia, usvg};
#[derive(Clone, Copy, Default)]
pub struct ExportOptions {
    pub profile: Profile,
    pub pixelated: bool,
    pub include_ids: bool,
    pub outline_text: bool,
}

/// Keep the inspector and bridge in the same format order.
pub const FORMATS: [&str; 5] = ["PNG", "JPEG", "SVG", "PDF", "HTML"];
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Format {
    Png,
    Jpeg,
    Svg,
    Pdf,
    Html,
}
impl TryFrom<&str> for Format {
    type Error = &'static str;
    fn try_from(value: &str) -> Result<Self, Self::Error> {
        value.parse()
    }
}
impl std::str::FromStr for Format {
    type Err = &'static str;
    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value {
            "PNG" => Ok(Self::Png),
            "JPEG" => Ok(Self::Jpeg),
            "SVG" => Ok(Self::Svg),
            "PDF" => Ok(Self::Pdf),
            "HTML" => Ok(Self::Html),
            _ => Err("Unknown export format"),
        }
    }
}
#[test]
fn supported_formats_have_distinct_encoders() {
    let encoders = FORMATS.map(|label| Format::try_from(label).unwrap());
    assert_eq!(
        encoders,
        [
            Format::Png,
            Format::Jpeg,
            Format::Svg,
            Format::Pdf,
            Format::Html
        ]
    );
    assert_eq!(
        FORMATS.map(|label| label.parse::<Format>().unwrap()),
        encoders
    );
    assert!(Format::try_from("unknown").is_err());
    assert!("unknown".parse::<Format>().is_err());
}
/// Encode one rendered document. The font resolver is called only for outputs that require it.
pub fn encode(
    doc: String,
    w: u32,
    h: u32,
    format: Format,
    options: ExportOptions,
    raster_options: impl Fn(bool) -> usvg::Options<'static>,
) -> Result<Vec<u8>, String> {
    if format == Format::Html {
        return Ok(micron_html::page(&doc));
    }
    let ExportOptions {
        profile, pixelated, ..
    } = options;
    // Preserve paths, clips and transparency. The PDF backend uses sRGB and
    // cannot force nearest-neighbor interpolation on placed bitmaps.
    let vector_pdf = format == Format::Pdf
        && profile != Profile::DisplayP3
        && !(pixelated && doc.contains("<image "));
    if (format == Format::Svg && options.outline_text) || vector_pdf {
        let tree = usvg::Tree::from_str(&doc, &raster_options(doc.contains("<text")))
            .map_err(|e| e.to_string())?;
        // Outline with the editor's own font fallback before crossing usvg versions.
        let paths = tree.to_string(&usvg::WriteOptions::default());
        if !vector_pdf {
            return Ok(paths.into_bytes());
        }
        return pdf::vector(&paths);
    }
    if format == Format::Svg {
        return Ok(doc.into_bytes());
    }
    if u64::from(w) * u64::from(h) > 32_000_000 {
        return Err("Image too large. Reduce scale or select one layer.".into());
    }
    let mut opt = raster_options(doc.contains("<text"));
    if pixelated {
        opt.image_rendering = usvg::ImageRendering::OptimizeSpeed;
    }
    let tree = usvg::Tree::from_str(&doc, &opt).map_err(|e| e.to_string())?;
    let mut buffer = tiny_skia::Pixmap::new(w, h).ok_or("Invalid size")?;
    resvg::render(
        &tree,
        tiny_skia::Transform::identity(),
        &mut buffer.as_mut(),
    );
    if format == Format::Png {
        return raster::png(buffer, profile);
    }
    let mut pixels = Vec::with_capacity((w * h * 3) as usize);
    for rgba in buffer.data().as_chunks::<4>().0 {
        let white = 255 - rgba[3];
        pixels.extend(rgba[..3].iter().map(|v| v.saturating_add(white)));
    }
    let icc = profile.convert(&mut pixels, moxcms::Layout::Rgb)?;
    if format == Format::Pdf {
        return pdf::raster(w, h, &pixels, &icc);
    }
    let (Ok(width), Ok(height)) = (u16::try_from(w), u16::try_from(h)) else {
        return Err("JPEG size limit exceeded".into());
    };
    let mut jpg = Vec::new();
    let mut encoder = jpeg_encoder::Encoder::new(&mut jpg, 95);
    encoder.add_icc_profile(&icc).map_err(|e| e.to_string())?;
    encoder
        .encode(&pixels, width, height, jpeg_encoder::ColorType::Rgb)
        .map_err(|e| e.to_string())?;
    Ok(jpg)
}
