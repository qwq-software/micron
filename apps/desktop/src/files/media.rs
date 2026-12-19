use crate::*;

use ui::file_dialog::{FileFilter, OpenDialog};

pub use crate::document::Bitmap;
pub(crate) trait BitmapView {
    fn placement(&self, l: &Layer) -> [f32; 4] {
        self.placement_at(l, l.w, l.h)
    }
    fn placement_at(&self, l: &Layer, width: i32, height: i32) -> [f32; 4];
}
impl BitmapView for Bitmap {
    // Crop position is a percentage of the excess image on each axis.
    fn placement_at(&self, l: &Layer, width: i32, height: i32) -> [f32; 4] {
        let (w, h) = (width as f32, height as f32);
        if l.style.image_mode == 3 {
            return [0., 0., w, h];
        }
        let (sx, sy) = (w / self.w as f32, h / self.h as f32);
        let (scale, pos) = match l.style.image_mode {
            1 => (sx.min(sy), [50, 50]),
            2 => (
                sx.max(sy) * l.style.crop_zoom as f32 / 100.,
                l.style.crop_position,
            ),
            _ => (sx.max(sy), [50, 50]),
        };
        let (iw, ih) = (scale * self.w as f32, scale * self.h as f32);
        [
            (w - iw) * pos[0] as f32 / 100.,
            (h - ih) * pos[1] as f32 / 100.,
            iw,
            ih,
        ]
    }
}

// ImageSrc::rgba allocates a new renderer key on every call. Retain the same
// source across culling, restyling and reparenting, without hashing image bytes.
// The source owns the Arc, so the allocator cannot recycle a live key.
#[derive(Default)]
pub struct ImageCache {
    entries: std::collections::HashMap<(usize, u32, u32), (ImageSrc, usize, u64)>,
    bytes: usize,
    tick: u64,
}
impl ImageCache {
    pub fn source(&mut self, bitmap: &Bitmap) -> ImageSrc {
        const BUDGET: usize = 128 * 1024 * 1024;
        let key = (bitmap.pixels.as_ptr() as usize, bitmap.w, bitmap.h);
        self.tick += 1;
        if let Some((src, _, used)) = self.entries.get_mut(&key) {
            *used = self.tick;
            return src.clone();
        }
        let src = ImageSrc::rgba(bitmap.w, bitmap.h, bitmap.pixels.clone());
        let len = bitmap.pixels.len();
        if len <= BUDGET {
            while self.bytes + len > BUDGET || self.entries.len() >= 512 {
                let oldest = *self.entries.iter().min_by_key(|(_, v)| v.2).unwrap().0;
                self.bytes -= self.entries.remove(&oldest).unwrap().1;
            }
            self.bytes += len;
            self.entries.insert(key, (src.clone(), len, self.tick));
        }
        src
    }
}
#[test]
fn bitmap_cache_reuses_shared_pixels_and_bounds_retention() {
    let mut cache = ImageCache::default();
    let mut b = Bitmap {
        video: None,
        uri: "test".into(),
        pixels: vec![255; 4].into(),
        w: 1,
        h: 1,
    };
    let first = cache.source(&b);
    for _ in 0..600 {
        let mut other = b.clone();
        other.pixels = vec![0; 4].into();
        cache.source(&other);
        assert_eq!(cache.source(&b.clone()), first);
    }
    assert_eq!((cache.entries.len(), cache.bytes), (512, 2048));
    b.pixels = vec![1; 4].into();
    assert_ne!(first, cache.source(&b));
}
mod video;
pub(crate) use video::player;

#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn place_path(
    ed: Editor,
    path: std::path::PathBuf,
    replace: Option<usize>,
    mode: Option<usize>,
) {
    let name = path
        .file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned();
    let page = ed.page.get();
    let project = ed.workspace_path.get();
    let target = replace.map(|i| ed.get(i).archive_id);
    ed.spawn(async move {
        let result = tokio::task::spawn_blocking(move || video::read(&path))
            .await
            .unwrap_or(Err("Cannot read media"));
        if ed.project_open.get()
            && ed.workspace_path.get() == project
            && ed.page.get() == page
            && replace.is_none_or(|i| {
                ed.layers
                    .with(|ls| ls.get(i).is_some_and(|l| Some(l.archive_id) == target))
            })
        {
            insert(ed, replace, &name, result, mode);
        }
    });
}
pub fn place(ed: Editor) {
    choose(ed, None)
}
pub fn choose(ed: Editor, replace: Option<usize>) {
    choose_fill(ed, replace, None, None)
}

pub fn choose_fill(ed: Editor, replace: Option<usize>, mode: Option<usize>, movie: Option<bool>) {
    ed.popup.set("");

    ed.spawn(async move {
        let filter = match movie {
            Some(true) => FileFilter::new(tr("Video"), ["mp4", "mov", "webm"]),
            Some(false) => FileFilter::new(tr("Image"), ["png", "jpg", "jpeg"]),
            None => FileFilter::new(
                tr("Image/video…"),
                ["png", "jpg", "jpeg", "mp4", "mov", "webm"],
            ),
        };
        let paths = pick_paths(OpenDialog::files().filter(filter)).await;
        let path = match paths {
            Ok(Some(files)) => files.into_iter().next(),
            Ok(None) => return,
            Err(_) => {
                ed.popup.set("Open dialog unavailable");
                return;
            }
        };
        let Some(path) = path else { return };
        place_path(ed, path, replace, mode);
    });
}
pub(crate) fn insert(
    ed: Editor,
    replace: Option<usize>,
    name: &str,
    result: Result<Bitmap, &'static str>,
    mode: Option<usize>,
) {
    match result {
        Err(msg) => ed.notify(msg),
        Ok(bitmap) => {
            if let Some(i) = replace {
                if ed.page_ids().contains(&i) {
                    ed.edit(i, |l| {
                        if let Some(mode) = mode.or_else(|| bitmap.video.is_some().then_some(0)) {
                            l.style.image_mode = mode;
                            l.style.gradient = 0;
                            l.style.stops.clear();
                            l.bindings.remove("Fill");
                        }
                        l.style.bitmap = Some(bitmap);
                        l.filled = true
                    })
                }
                return;
            }
            let mut l = Layer::new(name, ed.page.get());
            let (x, y) = ed.camera.get();
            l.w = bitmap.w as i32;
            l.h = bitmap.h as i32;
            l.x = x as i32 - l.w / 2;
            l.y = y as i32 - l.h / 2;
            l.component = false;
            l.style.bitmap = Some(bitmap);
            l.filled = true;
            l.clip = true;
            ed.add(l);
            ed.fit_selection()
        }
    }
}
#[test]
fn embedded_image_roundtrip() {
    let bytes = resvg::tiny_skia::Pixmap::new(3, 4)
        .unwrap()
        .encode_png()
        .unwrap();
    let b = Bitmap::load(&bytes).unwrap();
    let saved = serde_json::to_string(&b).unwrap();
    assert_eq!(serde_json::from_str::<Bitmap>(&saved).unwrap(), b);
    assert!(Bitmap::load(b"invalid").is_err());
}
