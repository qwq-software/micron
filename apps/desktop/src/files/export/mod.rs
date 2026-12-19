mod render;
use crate::*;
use micron_export::{Format, shape::paint_bounds};
use render::render;

pub(crate) use micron_export::{ExportOptions, Profile};
use resvg::{tiny_skia, usvg};

use ui::file_dialog::{FileFilter, SaveDialog};

pub fn document(
    layers: &[Layer],
    scale: usize,
    background: Option<editor::Background>,
) -> Result<(String, u32, u32), String> {
    render(
        layers,
        scale,
        background,
        None,
        Output::File {
            html: false,
            animated: false,
            include_ids: false,
            lines: None,
        },
    )
    .map(|(xml, w, h, _)| (xml, w, h))
}
pub(crate) fn document_in(
    layers: &[Layer],
    scale: usize,
    background: Option<editor::Background>,
    viewport: Option<(i32, i32, i32, i32)>,
) -> Result<(String, u32, u32, (i32, i32)), String> {
    render(layers, scale, background, viewport, Output::Canvas)
}
type Lines = Vec<Vec<std::ops::Range<usize>>>;
// Font metrics belong to the UI runtime. Keep only byte ranges so a worker can
// render wrapped lines against the original strings, including their rich runs.
fn line_ranges(layer: &Layer) -> Lines {
    if layer.content.is_empty() {
        return vec![];
    }
    layer
        .paragraphs(&layer.content)
        .into_iter()
        .map(|lines| {
            lines
                .into_iter()
                .map(|line| {
                    let start = line.as_ptr() as usize - layer.content.as_ptr() as usize;
                    start..start + line.len()
                })
                .collect()
        })
        .collect()
}
enum Output<'a> {
    File {
        html: bool,
        animated: bool,
        include_ids: bool,
        lines: Option<&'a [Lines]>,
    },
    Canvas,
    Thumbnail,
    Archive,
}
// Keep the file dimensions for the inspector, but rasterize filters at most
// at twice the displayed size. The viewBox retains the original effect geometry.
pub(crate) fn thumbnail(
    layers: &[Layer],
    scale: usize,
    background: Option<editor::Background>,
) -> Result<(String, u32, u32), String> {
    render(layers, scale, background, None, Output::Thumbnail).map(|(xml, w, h, _)| (xml, w, h))
}
pub(crate) fn archive_thumbnail(layers: &[Layer]) -> Option<String> {
    render(layers, 1, None, None, Output::Archive)
        .ok()
        .map(|v| v.0)
}
pub(crate) fn preview_markup(xml: String) -> String {
    if !xml.contains("<text ") {
        return xml;
    }
    match usvg::Tree::from_str(&xml, &raster_options(true)) {
        Ok(tree) => tree.to_string(&usvg::WriteOptions::default()),
        Err(_) => xml,
    }
}
pub(crate) fn raster_options(has_text: bool) -> usvg::Options<'static> {
    use std::sync::{Arc, OnceLock};
    static FONTS: OnceLock<Arc<usvg::fontdb::Database>> = OnceLock::new();
    let mut opt = usvg::Options::default();
    if has_text {
        let fallback = usvg::FontResolver::default_fallback_selector();
        let resolve: usvg::FallbackSelectionFn = Box::new(move |ch, used, db| {
            use usvg::fontdb::{Family, Query};
            let weight = used
                .first()
                .and_then(|id| db.face(*id))
                .map(|f| f.weight)
                .unwrap_or_default();
            for family in [
                "Noto Sans SC",
                "PingFang SC",
                "Hiragino Sans GB",
                "Microsoft YaHei",
                "Noto Sans CJK SC",
                "Noto Sans",
            ] {
                let Some(id) = db.query(&Query {
                    families: &[Family::Name(family)],
                    weight,
                    ..Default::default()
                }) else {
                    continue;
                };
                if !used.contains(&id)
                    && db.with_face_data(id, |bytes, index| {
                        skrifa::FontRef::from_index(bytes, index)
                            .ok()
                            .and_then(|face| skrifa::charmap::Charmap::new(&face).map(ch))
                            .is_some()
                    }) == Some(true)
                {
                    return Some(id);
                }
            }
            fallback(ch, used, db)
        });
        // Missing glyphs can otherwise rescan every installed font for each line.
        // IDs are local to a database; never reuse hits after a caller forks it.
        opt.font_resolver.select_fallback = Box::new(move |ch, used, db| {
            use usvg::fontdb::ID;
            type Choices = std::collections::HashMap<(char, Vec<ID>), Option<ID>>;
            thread_local! {static CHOICES:std::cell::RefCell<Choices>=std::cell::RefCell::default();}
            if used.len() > 16 || !FONTS.get().is_some_and(|fonts| Arc::ptr_eq(fonts, db)) {
                return resolve(ch, used, db);
            }
            let key = (ch, used.to_vec());
            if let Some(hit) = CHOICES.with(|c| c.borrow().get(&key).copied()) {
                return hit;
            }
            let found = resolve(ch, used, db);
            CHOICES.with(|c| {
                let mut c = c.borrow_mut();
                if c.len() >= 2048 {
                    c.clear();
                }
                c.insert(key, found);
            });
            found
        });
        opt.fontdb = FONTS
            .get_or_init(|| {
                let mut db = usvg::fontdb::Database::new();
                for &(_, bytes) in fonts::BUNDLED {
                    db.load_font_data(bytes.to_vec());
                }

                db.load_system_fonts();
                db.set_sans_serif_family("Inter");
                Arc::new(db)
            })
            .clone();
    }
    opt
}

pub use micron_export::FORMATS;
pub(crate) fn encode(
    layers: &[Layer],
    scale: usize,
    format: &'static str,
    background: Option<editor::Background>,
) -> Result<Vec<u8>, String> {
    encode_prepared(
        layers,
        scale,
        format,
        background,
        None,
        None,
        ExportOptions::default(),
    )
}
type Viewport = (i32, i32, i32, i32);
fn overlap_bounds(layers: &[Layer]) -> Option<Viewport> {
    selected_bounds(layers, |_| true)
}
pub(crate) fn selected_bounds(
    layers: &[Layer],
    selected: impl Fn(usize) -> bool,
) -> Option<Viewport> {
    let mut bounds = None;
    for (index, l) in layers.iter().enumerate() {
        if !selected(index) {
            continue;
        }
        let mut parent = l.parent;
        let mut clipped = false;
        for _ in 0..layers.len() {
            let Some(id) = parent else { break };
            let ancestor = layers.get(id)?;
            if !selected(id) {
                break;
            }
            if ancestor.clip {
                clipped = true;
                break;
            }
            parent = ancestor.parent;
        }
        if clipped {
            continue;
        }
        let (left, top, right, bottom) = paint_bounds(l);
        let (x, y, r, b) = (
            left.floor() as i32,
            top.floor() as i32,
            right.ceil() as i32,
            bottom.ceil() as i32,
        );
        let (left, top, right, bottom) = bounds.unwrap_or((x, y, r, b));
        bounds = Some((left.min(x), top.min(y), right.max(r), bottom.max(b)));
    }
    bounds
}
impl Editor {
    pub(crate) fn active_slice(self) -> Option<usize> {
        self.selected.get().filter(|&i| {
            self.others.with(Vec::is_empty)
                && self
                    .layers
                    .with(|ls| ls.get(i).is_some_and(|l| l.kind == document::SLICE_KIND))
        })
    }
    pub(crate) fn export_settings(self) -> document::SliceExport {
        if let Some(i) = self.active_slice() {
            return self
                .layers
                .with(|ls| ls[i].slice_export.clone().unwrap_or_default());
        }
        document::SliceExport {
            scale: self.scale.get(),
            format: self.format.get(),
            suffix: self.export_suffix.get(),
        }
    }
    pub(crate) fn update_export(self, edit: impl FnOnce(&mut document::SliceExport)) {
        let mut settings = self.export_settings();
        edit(&mut settings);
        if let Some(i) = self.active_slice() {
            self.edit(i, |l| l.slice_export = Some(settings));
        } else {
            self.scale.set(settings.scale);
            self.format.set(settings.format);
            self.export_suffix.set(settings.suffix);
        }
    }
}
pub(crate) fn region(ed: Editor, overlap: bool) -> (Vec<Layer>, Option<Viewport>) {
    // A slice is a persistent viewport, never part of the exported artwork.
    if let Some(i) = ed.active_slice() {
        let l = ed.get(i);
        let ids = ed
            .page_ids()
            .into_iter()
            .filter(|&j| ed.visible(j))
            .collect::<Vec<_>>();
        return (
            compact_selection(ed, &ids),
            Some((l.x, l.y, l.x + l.w, l.y + l.h)),
        );
    }
    let layers = selection(ed);
    if overlap && ed.selected.get().is_some() && !layers.is_empty() {
        let bounds = overlap_bounds(&layers);
        let ids: Vec<_> = ed
            .page_ids()
            .into_iter()
            .filter(|&id| ed.visible(id))
            .collect();
        (compact_selection(ed, &ids), bounds)
    } else {
        (layers, None)
    }
}

pub(crate) fn raster_format(format: &str) -> bool {
    matches!(format, "PNG" | "JPEG" | "PDF")
}
pub(crate) fn preview_region(ed: Editor, scale: usize) -> Result<(String, u32, u32), String> {
    let format = FORMATS[ed.export_settings().format];
    let (layers, bounds) = region(ed, format != "PDF" && ed.include_overlaps.get());
    render(
        &layers,
        scale,
        ed.export_background(),
        bounds,
        Output::Thumbnail,
    )
    .map(|(xml, w, h, _)| {
        (
            resampling(xml, raster_format(format) && ed.pixelated.get()),
            w,
            h,
        )
    })
}
fn resampling(xml: String, pixelated: bool) -> String {
    if pixelated {
        xml.replace("<image ", r#"<image image-rendering="pixelated" "#)
    } else {
        xml
    }
}
pub(crate) fn encode_region(
    layers: &[Layer],
    scale: usize,
    format: &'static str,
    bg: Option<editor::Background>,
    bounds: Option<Viewport>,
    options: ExportOptions,
) -> Result<Vec<u8>, String> {
    encode_prepared(layers, scale, format, bg, None, bounds, options)
}
fn encode_prepared(
    layers: &[Layer],
    scale: usize,
    format: &'static str,
    background: Option<editor::Background>,
    lines: Option<&[Lines]>,
    viewport: Option<Viewport>,
    options: ExportOptions,
) -> Result<Vec<u8>, String> {
    let format = Format::try_from(format)?;
    let (doc, w, h, _) = render(
        layers,
        scale,
        background,
        viewport,
        Output::File {
            html: format == Format::Html,
            animated: format == Format::Html || (format == Format::Svg && !options.outline_text),
            include_ids: options.include_ids && format == Format::Svg,
            lines,
        },
    )?;
    let doc = resampling(doc, options.pixelated);
    micron_export::encode(doc, w, h, format, options, raster_options)
}
pub fn selection(ed: Editor) -> Vec<Layer> {
    let ids = if ed.selected.get().is_some() {
        ed.branch()
    } else {
        ed.page_ids()
    };
    let live: Vec<_> = ids.into_iter().filter(|&i| ed.visible(i)).collect();
    compact_selection(ed, &live)
}
pub fn compact_selection(ed: Editor, live: &[usize]) -> Vec<Layer> {
    let live = ed.layers.with(|ls| {
        live.iter()
            .copied()
            .filter(|&j| ls[j].kind != document::SLICE_KIND)
            .collect::<Vec<_>>()
    });
    let map: std::collections::HashMap<_, _> =
        live.iter().enumerate().map(|(n, &i)| (i, n)).collect();
    let mut layers = live
        .iter()
        .map(|&i| {
            let mut l = ed.get(i);
            l.parent = l.parent.and_then(|p| map.get(&p).copied());
            l
        })
        .collect();
    commands::repeat::expand(&mut layers);
    layers
}
pub fn target_name(ed: Editor) -> String {
    if ed.others.with(Vec::is_empty)
        && let Some(i) = ed.selected.get()
        && let Some(name) = ed.layers.with(|ls| ls.get(i).map(|l| l.name.clone()))
        && !name.trim().is_empty()
    {
        return name;
    }
    ed.title.get()
}
pub fn save(ed: Editor, scale: usize, format: &'static str) {
    let (layers, viewport) = region(ed, format != "PDF" && ed.include_overlaps.get());
    save_region(
        ed,
        scale,
        format,
        layers,
        target_name(ed) + &ed.export_settings().suffix,
        viewport,
    )
}
fn save_region(
    ed: Editor,
    scale: usize,
    format: &'static str,
    layers: Vec<Layer>,
    name: String,
    viewport: Option<(i32, i32, i32, i32)>,
) {
    let options = ExportOptions {
        profile: ed.export_profile.get(),
        include_ids: ed.export_ids.get(),
        outline_text: ed.export_outline.get(),
        pixelated: raster_format(format) && ed.pixelated.get(),
    };
    let bg = ed.export_background();
    let ext = format.to_ascii_lowercase();
    if layers.is_empty() {
        ed.notify("No visible layers");
        return;
    }

    {
        let dialog = SaveDialog::new()
            .file_name(project::suggested_name(&name, &ext))
            .filter(FileFilter::new(ext.to_uppercase(), [ext]));
        ed.spawn(async move {
            match pick_save_path(dialog).await {
                Ok(Some(path)) => {
                    let lines: Vec<_> = layers.iter().map(line_ranges).collect();
                    let job = std::thread::spawn(move || {
                        encode_prepared(&layers, scale, format, bg, Some(&lines), viewport, options)
                            .and_then(|bytes| {
                                project::write_atomic(&path, &bytes).map_err(|e| e.to_string())
                            })
                    });
                    while !job.is_finished() {
                        timer(std::time::Duration::from_millis(32)).await
                    }
                    ed.notify(if matches!(job.join(), Ok(Ok(()))) {
                        "Export complete"
                    } else {
                        "Export failed. Check size or file permissions."
                    });
                }
                Ok(None) => {}
                Err(_) => ed.popup.set("Save dialog unavailable"),
            }
        });
    }
}
pub fn copy(ed: Editor) {
    if let Ok((doc, _, _)) = document(&selection(ed), 1, ed.export_background()) {
        menu::copy_text(ed, doc, "SVG copied")
    } else {
        ed.notify("No visible layers")
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn slice_clips_at_world_coordinates() {
        let mut l = Layer::new("Square", 0);
        l.kind = 2;
        l.filled = true;
        l.fill = 0xff0000;
        l.x = 100;
        l.y = 40;
        l.w = 30;
        l.h = 40;
        let bytes = encode_prepared(
            &[l],
            2,
            "PNG",
            None,
            None,
            Some((90, 50, 110, 60)),
            ExportOptions::default(),
        )
        .unwrap();
        let p = tiny_skia::Pixmap::decode_png(&bytes).unwrap();
        assert_eq!((p.width(), p.height()), (40, 20));
        assert_eq!(p.pixel(5, 5).unwrap().alpha(), 0);
        assert_eq!(p.pixel(30, 5).unwrap().red(), 255);
    }
    #[test]
    fn formats_and_scale() {
        let mut layer = Layer::new("Example", 1);
        (layer.w, layer.h) = (24, 24);
        layer.content = "A & B".into();
        let svg = encode(&[layer.clone()], 1, "SVG", None).unwrap();
        assert!(String::from_utf8(svg).unwrap().contains("A &amp; B"));
        let jpeg = encode(&[layer.clone()], 1, "JPEG", None).unwrap();
        assert!(jpeg.starts_with(&[255, 216]) && jpeg.ends_with(&[255, 217]));
        let pdf = encode(&[layer.clone()], 1, "PDF", None).unwrap();
        assert!(pdf.starts_with(b"%PDF") && pdf.windows(5).any(|p| p == b"%%EOF"));
        let png = encode(&[layer], 2, "PNG", None).unwrap();
        assert_eq!(&png[16..24], &[0, 0, 0, 48, 0, 0, 0, 48]);
    }
}

#[test]
fn export_vector_shapes() {
    let mut l = Layer::new("test", 0);
    (l.w, l.h) = (240, 96);
    l.angle = 90;
    l.kind = 7;
    let (xml, w, h) = document(&[l.clone()], 1, None).unwrap();
    assert_eq!((w, h), (96, 240));
    assert!(xml.contains("<ellipse"));
    l.kind = 3;
    l.points = vec![(0., 0.), (1., 1.)];
    l.style.curves = Some([(0, [0., 1., 1., 0.])].into());
    assert!(
        document(&[l.clone()], 1, None)
            .unwrap()
            .0
            .contains("M0 0 C0 96 240 0 240 96")
    );
    l.style.curves = None;
    l.stroke = true;
    l.filled = false;
    assert!(
        document(&[l.clone()], 1, None)
            .unwrap()
            .0
            .contains(r#"<polyline points="0,0 240,96""#)
    );
    assert!(encode(&[l], 1, "PNG", None).is_ok());
}

// Keep image payloads out of per-frame XML. Source Arcs remain alive throughout
// encoding; generated names resolve only to this export's in-memory resources.
fn animation_layers(layers: &[Layer], opt: &mut usvg::Options<'_>) -> Result<Vec<Layer>, String> {
    use base64::{Engine, engine::general_purpose::STANDARD};
    let mut assets = std::collections::HashMap::new();
    let mut frame = Vec::with_capacity(layers.len());
    for layer in layers {
        let mut l = layer.clone();
        l.style.keys = Vec::new();
        if l.filled
            && let Some(b) = &mut l.style.bitmap
        {
            let name = format!("image-{:p}", b.uri.as_ptr());
            if let std::collections::hash_map::Entry::Vacant(slot) = assets.entry(name.clone()) {
                let (mime, data) = b.uri.split_once(',').ok_or("Invalid image")?;
                let bytes =
                    std::sync::Arc::new(STANDARD.decode(data).map_err(|_| "Invalid image")?);
                slot.insert(match mime {
                    "data:image/png;base64" => usvg::ImageKind::PNG(bytes),
                    "data:image/jpeg;base64" => usvg::ImageKind::JPEG(bytes),
                    _ => return Err("Invalid image".into()),
                });
            }
            b.uri = name.into();
        }
        frame.push(l);
    }
    opt.image_href_resolver.resolve_string = Box::new(move |name, _| assets.get(name).cloned());
    Ok(frame)
}

fn gif_bytes(
    layers: &[Layer],
    lines: Option<&[Lines]>,
    bg: Option<editor::Background>,
    duration: i32,
    playback: motion::Playback,
) -> Result<Vec<u8>, String> {
    if layers.is_empty() {
        return Err("No layers".into());
    }
    let (mut x, mut y, mut r, mut b) = (i32::MAX, i32::MAX, i32::MIN, i32::MIN);
    // Measure exactly the encoded poses. A reverse pass visits the same
    // positions, without holding either endpoint for an extra frame.
    let frames = duration / 50;
    let ping_pong = playback == motion::Playback::PingPong;
    let last = if ping_pong { frames } else { frames - 1 };
    let at = |n: i32| n.min(2 * last - n) * duration / last;
    for n in 0..=last {
        for l in motion::poses(layers, at(n)) {
            let (sin, cos) = (l.angle as f64).to_radians().sin_cos();
            let dx =
                ((l.w as f64 * cos.abs() + l.h as f64 * sin.abs() - l.w as f64) / 2.).ceil() as i32;
            let dy =
                ((l.h as f64 * cos.abs() + l.w as f64 * sin.abs() - l.h as f64) / 2.).ceil() as i32;
            x = x.min(l.x - dx);
            y = y.min(l.y - dy);
            r = r.max(l.x + l.w + dx);
            b = b.max(l.y + l.h + dy);
        }
    }
    let (w, h) = ((r - x) as u32, (b - y) as u32);
    if w > 8192 || h > 8192 || w * h > 4000000 {
        return Err("Animation exceeds size limit".into());
    }
    let mut opt = raster_options(
        layers
            .iter()
            .any(|l| !l.content.is_empty() || l.style.sheet.is_some()),
    );
    let mut frame = animation_layers(layers, &mut opt)?;
    let mut pix = tiny_skia::Pixmap::new(w, h).ok_or("Invalid dimensions")?;
    let mut out = vec![];
    let mut enc =
        gif::Encoder::new(&mut out, w as u16, h as u16, &[]).map_err(|e| e.to_string())?;
    if playback != motion::Playback::Once {
        enc.set_repeat(gif::Repeat::Infinite)
            .map_err(|e| e.to_string())?;
    }
    let count = if ping_pong { 2 * frames } else { frames };
    for n in 0..count {
        motion::sample_into(layers, at(n), &mut frame);
        let (svg, _, _, _) = render(
            &frame,
            1,
            bg.clone(),
            Some((x, y, r, b)),
            Output::File {
                html: false,
                animated: false,
                include_ids: false,
                lines,
            },
        )?;
        let tree = usvg::Tree::from_str(&svg, &opt).map_err(|e| e.to_string())?;
        drop(svg);
        pix.fill(tiny_skia::Color::TRANSPARENT);
        resvg::render(&tree, tiny_skia::Transform::identity(), &mut pix.as_mut());
        drop(tree);
        for pixel in pix.data_mut().as_chunks_mut::<4>().0 {
            let alpha = pixel[3] as u32;
            for c in &mut pixel[..3] {
                *c = (*c as u32 * 255)
                    .checked_div(alpha)
                    .unwrap_or_default()
                    .min(255) as u8;
            }
        }
        let mut f = gif::Frame::from_rgba_speed(w as u16, h as u16, pix.data_mut(), 15);
        f.delay = 5;
        f.dispose = gif::DisposalMethod::Background;
        enc.write_frame(&f).map_err(|e| e.to_string())?;
    }
    drop(enc);
    Ok(out)
}
pub fn animation(ed: Editor) {
    let ids: Vec<_> = ed
        .page_ids()
        .into_iter()
        .filter(|&i| {
            ed.visible(i)
                && (!ed.get(i).style.keys.is_empty()
                    || ed.ancestors_match(i, |_, l| !l.style.keys.is_empty()))
        })
        .collect();
    if ids.is_empty() {
        ed.notify("Add a keyframe first");
        return;
    }
    let layers = compact_selection(ed, &ids);
    let duration = motion::duration(ed);
    let playback = ed.motion.playback.get();
    let bg = ed.export_background();

    {
        let dialog = SaveDialog::new()
            .file_name(project::filename(ed, "gif"))
            .filter(FileFilter::new("GIF", ["gif"]));
        ed.spawn(async move {
            let path = match pick_save_path(dialog).await {
                Ok(Some(path)) => path,
                Ok(None) => return,
                Err(_) => return ed.popup.set("Save dialog unavailable"),
            };
            {
                // Native font metrics require the UI runtime. Freeze the editor's
                // line breaks before encoding; do not shape the same text per frame.
                let lines: Vec<_> = layers.iter().map(line_ranges).collect();
                let job = std::thread::spawn(move || {
                    gif_bytes(&layers, Some(&lines), bg, duration, playback).and_then(|bytes| {
                        project::write_atomic(&path, &bytes).map_err(|e| e.to_string())
                    })
                });
                while !job.is_finished() {
                    timer(std::time::Duration::from_millis(100)).await
                }
                let ok = matches!(job.join(), Ok(Ok(())));
                ed.notify(if ok {
                    "GIF exported"
                } else {
                    "GIF export failed · check bounds or permissions"
                });
            }
        });
    }
}

#[cfg(test)]
mod render_tests;

#[test]
fn shape_export_keeps_decorations_arcs_and_rounding() {
    let mut l = Layer::new("Arrow", 0);
    l.kind = 14;
    l.w = 100;
    l.h = 1;
    l.stroke = true;
    l.filled = false;
    l.points = vec![(0., 0.), (1., 0.)];
    micron_vector::shapes::line_style(&mut l);
    let (svg, _, height) = document(&[l.clone()], 1, None).unwrap();
    assert!(height >= 14 && svg.contains("<polygon") && svg.contains("<polyline"));
    l.kind = 7;
    l.h = 100;
    l.style.endpoints = None;
    l.filled = true;
    micron_vector::shapes::arc(&mut l, 0, 100, 45);
    let ring = document(&[l.clone()], 1, None).unwrap().0;
    assert!(ring.contains(" Z M") && !ring.contains(" L"));
    micron_vector::shapes::arc(&mut l, 15, 65, 45);
    let (svg, _, _) = document(&[l.clone()], 1, None).unwrap();
    assert!(svg.contains(" C") && !svg.contains("<ellipse"));
    assert!(encode(&[l.clone()], 1, "PNG", None).is_ok());
    l.kind = 12;
    l.style.arc = None;
    micron_vector::shapes::radial(&mut l, 5, 382, 5);
    assert!(document(&[l], 1, None).unwrap().0.matches(" C").count() >= 10);
}
