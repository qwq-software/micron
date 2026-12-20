//! Desktop rendering and storage adapters for the shared project format.
use super::*;
pub use micron_project::read;
pub(crate) use micron_project::{MAX, fresh, prepare};
pub(crate) mod history;
mod preview;
#[cfg(test)]
mod tests;

pub fn encode(doc: &Document) -> io::Result<Vec<u8>> {
    static ENCODER: std::sync::LazyLock<micron_project::Encoder> =
        std::sync::LazyLock::new(|| micron_project::Encoder::new(preview::render_preview));
    ENCODER.encode_with_fonts(doc, crate::fonts::collect)
}
#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn card(path: &Path) -> Result<(String, ImageSrc), &'static str> {
    let (title, bitmap) = micron_project::card(path)?;
    Ok((title, ImageSrc::rgba(bitmap.w, bitmap.h, bitmap.pixels)))
}
#[cfg(not(target_arch = "wasm32"))]
pub fn encode_fig(doc: &Document) -> Result<Vec<u8>, &'static str> {
    micron_fig::export_with_preview(doc, || {
        preview::render_preview(doc)
            .map(Some)
            .map_err(|_| "Save failed")
    })
}
