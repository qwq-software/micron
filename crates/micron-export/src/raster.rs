use super::tiny_skia;
use image::ImageEncoder;
use moxcms::{ColorProfile, Layout};

#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub enum Profile {
    #[default]
    File,
    Srgb,
    DisplayP3,
}

impl Profile {
    pub fn label(self) -> &'static str {
        match self {
            Self::File => "sRGB (same as file)",
            Self::Srgb => "sRGB",
            Self::DisplayP3 => "Display P3",
        }
    }

    // The compositor uses sRGB. Convert straight color channels before attaching
    // the destination profile. Work in tiles to avoid a second full raster.
    pub(super) fn convert(self, pixels: &mut [u8], layout: Layout) -> Result<Vec<u8>, String> {
        // Encoding writes the current time into the ICC header. Reuse the two
        // immutable profiles so equivalent exports within a session stay identical.
        use std::sync::OnceLock;
        static SRGB: OnceLock<Result<Vec<u8>, String>> = OnceLock::new();
        static P3: OnceLock<Result<Vec<u8>, String>> = OnceLock::new();
        let src = ColorProfile::new_srgb();
        if self != Self::DisplayP3 {
            return SRGB
                .get_or_init(|| src.encode().map_err(|e| e.to_string()))
                .clone();
        }
        let mut dst = ColorProfile::new_display_p3();
        dst.cicp = None;
        let transform = src
            .create_transform_8bit(layout, &dst, layout, Default::default())
            .map_err(|e| e.to_string())?;
        const TILE: usize = 12 * 4096;
        let mut scratch = vec![0u8; TILE.min(pixels.len())];
        for chunk in pixels.chunks_mut(TILE) {
            let out = &mut scratch[..chunk.len()];
            transform.transform(chunk, out).map_err(|e| e.to_string())?;
            chunk.copy_from_slice(out);
        }
        P3.get_or_init(|| dst.encode().map_err(|e| e.to_string()))
            .clone()
    }
}

pub fn png(buffer: tiny_skia::Pixmap, profile: Profile) -> Result<Vec<u8>, String> {
    let (w, h) = (buffer.width(), buffer.height());
    let mut pixels = buffer.take_demultiplied();
    let icc = profile.convert(&mut pixels, Layout::Rgba)?;
    let mut bytes = vec![];
    let mut encoder = image::codecs::png::PngEncoder::new(&mut bytes);
    encoder.set_icc_profile(icc).map_err(|e| e.to_string())?;
    encoder
        .write_image(&pixels, w, h, image::ExtendedColorType::Rgba8)
        .map_err(|e| e.to_string())?;
    Ok(bytes)
}
