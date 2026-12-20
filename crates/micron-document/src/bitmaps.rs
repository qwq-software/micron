//! One decoded allocation per asset and import. Keys belong to the file format.
use crate::document::Bitmap;
use base64::{Engine, engine::general_purpose::STANDARD};
use std::{collections::HashMap, hash::Hash};

pub struct BitmapCache<K, const BYTES: usize> {
    entries: HashMap<K, Bitmap>,
    remaining: usize,
}

impl<K, const BYTES: usize> Default for BitmapCache<K, BYTES> {
    fn default() -> Self {
        Self {
            entries: HashMap::new(),
            remaining: BYTES,
        }
    }
}

impl<K: Eq + Hash, const BYTES: usize> BitmapCache<K, BYTES> {
    pub fn get(&self, key: &K) -> Option<&Bitmap> {
        self.entries.get(key)
    }

    pub fn count(&self) -> usize {
        self.entries.len()
    }

    pub fn get_or_decode(
        &mut self,
        key: K,
        overflow: &'static str,
        decode: impl FnOnce(PixelBudget) -> Result<Bitmap, &'static str>,
    ) -> Result<Bitmap, &'static str> {
        use std::collections::hash_map::Entry;
        match self.entries.entry(key) {
            Entry::Occupied(hit) => Ok(hit.get().clone()),
            Entry::Vacant(slot) => {
                if self.remaining == 0 {
                    return Err(overflow);
                }
                let image = decode(PixelBudget {
                    remaining: self.remaining,
                    overflow,
                })?;
                self.remaining = self
                    .remaining
                    .checked_sub(image.pixels.len())
                    .ok_or(overflow)?;
                slot.insert(image.clone());
                Ok(image)
            }
        }
    }
}

#[derive(Clone, Copy)]
pub struct PixelBudget {
    remaining: usize,
    overflow: &'static str,
}

impl PixelBudget {
    pub fn check(self, w: u32, h: u32) -> Result<(), &'static str> {
        let pixels = u64::from(w) * u64::from(h);
        if pixels > 16_777_216 {
            return Err("Image exceeds 16 megapixels");
        }
        if pixels > (self.remaining / 4) as u64 {
            return Err(self.overflow);
        }
        Ok(())
    }

    pub(crate) fn single() -> Self {
        Self {
            remaining: 16_777_216 * 4,
            overflow: "Image exceeds 16 megapixels",
        }
    }
    pub fn load(self, bytes: &[u8]) -> Result<Bitmap, &'static str> {
        let format = ::image::guess_format(bytes).map_err(|_| "Choose a PNG or JPEG")?;
        self.original(bytes, format)
    }

    fn original(self, bytes: &[u8], format: image::ImageFormat) -> Result<Bitmap, &'static str> {
        let mime = match format {
            image::ImageFormat::Png => "png",
            image::ImageFormat::Jpeg => "jpeg",
            _ => return Err("Choose a PNG or JPEG"),
        };
        if bytes.len() > 24 * 1024 * 1024 {
            return Err("Image exceeds 24 MB");
        }
        Self::from_decoded(bytes, mime, self.decode_rgba(bytes, format)?)
    }

    /// Decode a recognized format once, or let the importer try SVG.
    pub fn try_raster(self, bytes: &[u8]) -> Option<Result<Bitmap, &'static str>> {
        use image::ImageFormat;
        let format = image::guess_format(bytes).ok()?;
        Some(match format {
            ImageFormat::WebP | ImageFormat::Gif => self
                .decode_rgba(bytes, format)
                .and_then(|rgba| self.png(rgba)),
            _ => self.original(bytes, format),
        })
    }

    pub fn png(self, rgba: image::RgbaImage) -> Result<Bitmap, &'static str> {
        self.check(rgba.width(), rgba.height())?;
        let mut png = std::io::Cursor::new(Vec::new());
        rgba.write_to(&mut png, image::ImageFormat::Png)
            .map_err(|_| "Invalid image")?;
        Self::from_decoded(png.get_ref(), "png", rgba)
    }

    fn decode_rgba(
        self,
        bytes: &[u8],
        format: ::image::ImageFormat,
    ) -> Result<::image::RgbaImage, &'static str> {
        use ::image::ImageDecoder;
        let decoder = ::image::ImageReader::with_format(std::io::Cursor::new(bytes), format)
            .into_decoder()
            .map_err(|_| "Invalid image")?;
        let (w, h) = decoder.dimensions();
        self.check(w, h)?;
        ::image::DynamicImage::from_decoder(decoder)
            .map(|img| img.into_rgba8())
            .map_err(|_| "Invalid image")
    }

    fn from_decoded(
        bytes: &[u8],
        mime: &str,
        rgba: ::image::RgbaImage,
    ) -> Result<Bitmap, &'static str> {
        if bytes.len() > 24 * 1024 * 1024 {
            return Err("Image exceeds 24 MB");
        }
        let (w, h) = rgba.dimensions();
        let pixels = rgba.into_raw();
        Ok(Bitmap {
            video: None,
            uri: format!("data:image/{mime};base64,{}", STANDARD.encode(bytes)).into(),
            pixels: pixels.into(),
            w,
            h,
        })
    }
}

use std::sync::{Arc, Weak};

struct Preview {
    pixels: Weak<[u8]>,
    size: (u32, u32),
    png: Arc<Vec<u8>>,
}

/// Retain only small encoded previews. Weak references prevent accidental
/// cache hits when a released pixel buffer's address is reused.
#[derive(Default)]
pub struct PreviewCache(std::collections::VecDeque<Preview>);

impl PreviewCache {
    pub fn png(&mut self, image: &Bitmap) -> Option<Arc<Vec<u8>>> {
        let size = (image.w, image.h);
        let pixels = Arc::downgrade(&image.pixels);
        self.0.retain(|entry| entry.pixels.strong_count() != 0);
        if let Some(index) = self
            .0
            .iter()
            .position(|entry| entry.size == size && Weak::ptr_eq(&entry.pixels, &pixels))
        {
            let hit = self.0.remove(index)?;
            let png = hit.png.clone();
            self.0.push_front(hit);
            return Some(png);
        }
        let small = preview(image)?;
        let mut out = std::io::Cursor::new(Vec::new());
        small.write_to(&mut out, image::ImageFormat::Png).ok()?;
        let png = Arc::new(out.into_inner());
        // Weak<[u8]> also keeps the allocation reserved until it is dropped.
        // Include the pixel buffers in the per-worker retention limit.
        const LIMIT: usize = 32 << 20;
        let cost = image.pixels.len() + png.capacity();
        if cost > LIMIT {
            return Some(png);
        }
        let mut total = cost;
        self.0.retain(|entry| {
            total += entry.size.0 as usize * entry.size.1 as usize * 4 + entry.png.capacity();
            total <= LIMIT
        });
        self.0.push_front(Preview {
            pixels,
            size,
            png: png.clone(),
        });
        self.0.truncate(32);
        Some(png)
    }
}

fn preview(image: &Bitmap) -> Option<image::RgbaImage> {
    let (w, h) = (image.w, image.h);
    if w == 0
        || h == 0
        || u64::from(w) * u64::from(h) != (image.pixels.len() / 4) as u64
        || !image.pixels.len().is_multiple_of(4)
    {
        return None;
    }
    let edge = w.max(h);
    if edge <= 256 {
        return image::RgbaImage::from_raw(w, h, image.pixels.to_vec());
    }
    // Four samples per destination pixel bound work even for large photos.
    // Weight RGB by alpha so invisible colors never bleed into edges.
    let scale =
        |v: u32| ((u64::from(v) * 256 + u64::from(edge) / 2) / u64::from(edge)).max(1) as u32;
    let (tw, th) = (scale(w), scale(h));
    let samples = |i: u32, src: u32, dst: u32| {
        [1, 3].map(|offset| {
            ((4 * u64::from(i) + offset) * u64::from(src) / (4 * u64::from(dst))) as usize
        })
    };
    Some(image::RgbaImage::from_fn(tw, th, |x, y| {
        let mut rgb = [0_u32; 3];
        let mut alpha = 0;
        for sy in samples(y, h, th) {
            for sx in samples(x, w, tw) {
                let i = (sy * w as usize + sx) * 4;
                let p = &image.pixels[i..i + 4];
                let a = u32::from(p[3]);
                alpha += a;
                for (sum, c) in rgb.iter_mut().zip(p) {
                    *sum += u32::from(*c) * a;
                }
            }
        }
        let [r, g, b] = rgb.map(|sum| ((sum + alpha / 2) / alpha.max(1)) as u8);
        image::Rgba([r, g, b, ((alpha + 2) / 4) as u8])
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bitmap(w: u32, h: u32, pixels: Vec<u8>) -> Bitmap {
        Bitmap {
            w,
            h,
            pixels: pixels.into(),
            video: None,
            uri: "".into(),
        }
    }

    #[test]
    fn hits_are_free_and_failed_decodes_do_not_consume_budget() {
        let mut cache = BitmapCache::<u8, 4>::default();
        assert_eq!(
            cache
                .get_or_decode(1, "full", |limit| {
                    limit.check(2, 1)?;
                    unreachable!()
                })
                .unwrap_err(),
            "full"
        );
        let b = cache
            .get_or_decode(1, "full", |_| Ok(bitmap(1, 1, vec![0; 4])))
            .unwrap();
        let again = cache.get_or_decode(1, "full", |_| panic!()).unwrap();
        assert!(Arc::ptr_eq(&b.pixels, &again.pixels));
        assert_eq!(
            cache.get_or_decode(2, "full", |_| panic!()).unwrap_err(),
            "full"
        );
        assert_eq!(cache.count(), 1);
    }

    #[test]
    fn preview_preserves_aspect_and_transparency_and_invalidates_on_edit() {
        let mut b = bitmap(512, 2, [255, 0, 0, 0, 0, 0, 255, 255].repeat(512));
        let small = preview(&b).unwrap();
        assert_eq!(small.dimensions(), (256, 1));
        assert_eq!(small.get_pixel(0, 0).0, [0, 0, 255, 128]);
        let mut cache = PreviewCache::default();
        let first = cache.png(&b).unwrap();
        assert!(Arc::ptr_eq(&first, &cache.png(&b.clone()).unwrap()));
        Arc::make_mut(&mut b.pixels).fill(0);
        assert_ne!(first, cache.png(&b).unwrap());
        assert_eq!(cache.0.len(), 1);
    }
}
