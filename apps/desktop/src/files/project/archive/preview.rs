use super::*;
use std::{collections::HashMap, io::Cursor, sync::Arc};
fn invalid() -> io::Error {
    io::ErrorKind::InvalidData.into()
}
pub(super) fn render_preview(doc: &Document) -> io::Result<Vec<u8>> {
    let mut pix = resvg::tiny_skia::Pixmap::new(368, 220).ok_or_else(invalid)?;
    let bg = &doc.backgrounds[doc.page];
    if bg.visible {
        pix.fill(resvg::tiny_skia::Color::from_rgba8(
            (bg.color >> 16) as u8,
            (bg.color >> 8) as u8,
            bg.color as u8,
            (bg.opacity as u32 * 255 / 100) as u8,
        ));
    }
    let mut layers = workspace::thumbnail_layers(doc);
    let mut images = HashMap::new();
    // Never expand repeated full-resolution data URIs into the preview SVG.
    for layer in &mut layers {
        if let Some(b) = &mut layer.style.bitmap {
            let name = format!("asset-{:p}", b.uri.as_ptr());
            if !images.contains_key(&name) {
                let step = b.w.max(b.h).div_ceil(256).max(1);
                let mut small = ::image::RgbaImage::new(b.w.div_ceil(step), b.h.div_ceil(step));
                for (x, y, p) in small.enumerate_pixels_mut() {
                    let i = ((y * step * b.w + x * step) * 4) as usize;
                    p.0.copy_from_slice(b.pixels.get(i..i + 4).ok_or_else(invalid)?);
                }
                let mut buf = Cursor::new(Vec::new());
                small
                    .write_to(&mut buf, ::image::ImageFormat::Png)
                    .map_err(|_| invalid())?;
                images.insert(name.clone(), Arc::new(buf.into_inner()));
            }
            b.uri = name.into();
        }
    }
    if let Some(xml) = export::archive_thumbnail(&layers)
        && let Ok(tree) = resvg::usvg::Tree::from_str(&xml, &{
            let mut options = export::raster_options(xml.contains("<text "));
            options.image_href_resolver.resolve_string =
                Box::new(move |name, _| images.get(name).cloned().map(resvg::usvg::ImageKind::PNG));
            options
        })
    {
        let size = tree.size();
        let z = (368. / size.width()).min(220. / size.height());
        resvg::render(
            &tree,
            resvg::tiny_skia::Transform::from_row(
                z,
                0.,
                0.,
                z,
                (368. - size.width() * z) / 2.,
                (220. - size.height() * z) / 2.,
            ),
            &mut pix.as_mut(),
        );
    }
    pix.encode_png().map_err(|_| invalid())
}
