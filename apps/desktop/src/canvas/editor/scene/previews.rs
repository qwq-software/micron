//! Keep a bounded picture of recently visited dense viewports. A picture
//! covers the native children only until the visible admission queue drains.
//! It is never used for hit testing, selection, edits or file export.
use super::*;
// Raster jobs share PNGs, but never lock one another during SVG generation.
type Caches = [std::sync::Mutex<micron_document::bitmaps::PreviewCache>; 3];
fn parallelism() -> usize {
    static CORES: std::sync::OnceLock<usize> = std::sync::OnceLock::new();
    *CORES.get_or_init(|| std::thread::available_parallelism().map_or(1, usize::from))
}
// Amortize Skia parsing on small scenes while scaling up for dense pages.
fn raster_lanes(layers: usize) -> usize {
    layers.div_ceil(512).clamp(1, parallelism())
}
type Rect = [i32; 4];

fn dimensions([x, y, r, b]: Rect, zoom: f32) -> Option<(u32, u32)> {
    let (w, h) = (r.checked_sub(x)? as f32, b.checked_sub(y)? as f32);
    if w <= 0. || h <= 0. || !zoom.is_finite() || zoom <= 0. {
        return None;
    }
    let pixels = (tiles::LIMIT * tiles::SIDE * tiles::SIDE) as f32;
    let scale = zoom.min((pixels / (w * h)).sqrt());
    Some((
        (w * scale).round().max(1.) as u32,
        (h * scale).round().max(1.) as u32,
    ))
}

struct Assets(
    std::collections::HashMap<String, std::sync::Arc<Vec<u8>>>,
    bool,
);
impl skia_safe::resources::ResourceProvider for Assets {
    fn load(&self, _: &str, name: &str) -> Option<skia_safe::Data> {
        self.0
            .get(name)
            .map(|bytes| skia_safe::Data::new_copy(bytes))
    }
    fn load_typeface(&self, _: &str, _: &str) -> Option<skia_safe::Typeface> {
        None
    }
    fn font_mgr(&self) -> skia_safe::FontMgr {
        if !self.1 {
            return skia_safe::FontMgr::empty();
        }
        thread_local! { static FONTS: skia_safe::FontMgr = skia_safe::FontMgr::new(); }
        FONTS.with(Clone::clone)
    }
}

// Candidates arrive in paint order across multiple UI frames. Keep the compact
// indices across chunks. A culled group can still have visible overflow, but a
// culled clipping frame must never let its children escape into another tile.
#[derive(Default)]
struct TileParents {
    indices: std::collections::HashMap<usize, usize>,
}

impl TileParents {
    fn collect(&mut self, layers: &[Layer], ids: &[usize]) -> Vec<(usize, Layer)> {
        ids.iter()
            .filter_map(|&id| {
                let layer = layers.get(id).filter(|l| l.kind != document::SLICE_KIND)?;
                let mut next = layer.parent;
                let mut parent = None;
                while let Some(p) = next {
                    if let Some(&index) = self.indices.get(&p) {
                        parent = Some(index);
                        break;
                    }
                    let ancestor = layers.get(p)?;
                    if ancestor.clip || !ancestor.visible {
                        return None;
                    }
                    next = ancestor.parent;
                }
                let mut copy = layer.clone();
                copy.parent = parent;
                self.indices.insert(id, self.indices.len());
                Some((id, copy))
            })
            .collect()
    }
}

fn raster(
    items: Vec<(usize, Layer)>,
    rect: Rect,
    zoom: f32,
    bg: u32,
    alive: &std::sync::Weak<()>,
    caches: &Caches,
) -> Option<(u32, u32, Vec<u8>)> {
    let check = || (alive.strong_count() != 0).then_some(());
    check()?;
    let (w, h) = dimensions(rect, zoom)?;
    if items.is_empty() {
        // Empty strips are real cache coverage. Without them panning over
        // gutters repeatedly schedules the same missing tiles.
        let color = [(bg >> 16) as u8, (bg >> 8) as u8, bg as u8, 255];
        return Some((w, h, color.repeat(w as usize * h as usize)));
    }
    let mut layers: Vec<_> = items.into_iter().map(|(_, layer)| layer).collect();
    // Avoid expanding each copy of a shared full-size image into the SVG.
    let mut keys = std::collections::HashMap::new();
    let mut assets = Vec::new();
    for l in &mut layers {
        if let Some(b) = &mut l.style.bitmap {
            let identity = (b.pixels.as_ptr() as usize, b.w, b.h);
            let name = keys.entry(identity).or_insert_with(|| {
                let name = format!("asset-{}", assets.len());
                assets.push((name.clone(), b.clone()));
                name
            });
            b.uri = name.as_str().into();
        }
    }
    // Encode images while the blocking worker emits SVG. Workers never
    // touch live UI state. Keep equal pixel allocations on the same lane.
    let [x, y, r, b] = rect;
    let mut images = std::collections::HashMap::with_capacity(assets.len());
    let svg = std::thread::scope(|scope| {
        let mut jobs = Vec::new();
        if !assets.is_empty() {
            let workers = std::thread::available_parallelism().map_or(1, |n| {
                (n.get() / 2).saturating_sub(1).clamp(1, caches.len())
            });
            let mut lanes: [Vec<_>; 3] = Default::default();
            for asset in assets {
                let address = asset.1.pixels.as_ptr() as usize;
                lanes[(address >> 5) % workers].push(asset);
            }
            for (cache, lane) in caches.iter().zip(lanes) {
                if lane.is_empty() {
                    continue;
                }
                jobs.push(scope.spawn(move || {
                    let mut cache = cache.lock().ok()?;
                    lane.into_iter()
                        .map(|(name, bitmap)| {
                            check()?;
                            Some((name, cache.png(&bitmap)?))
                        })
                        .collect::<Option<Vec<_>>>()
                }));
            }
        }
        check()?;
        let (svg, _, _, _) = export::document_in(&layers, 1, None, Some((x, y, r, b))).ok()?;
        for job in jobs {
            images.extend(job.join().ok()??);
        }
        Some(svg)
    })?;
    check()?;
    // Skia SVG expects xlink image references. Never load arbitrary external assets.
    let svg = svg
        .replace(" href=\"asset-", " xlink:href=\"asset-")
        .replacen(
            "<svg ",
            "<svg xmlns:xlink=\"http://www.w3.org/1999/xlink\" ",
            1,
        );
    let fonts = svg.contains("<text");
    let dom = skia_safe::svg::Dom::from_str(svg, Assets(images, fonts)).ok()?;
    check()?;
    let info = skia_safe::ImageInfo::new(
        (w as i32, h as i32),
        skia_safe::ColorType::RGBA8888,
        skia_safe::AlphaType::Premul,
        None,
    );
    let mut pixels = vec![0; w as usize * h as usize * 4];
    {
        let mut surface = skia_safe::surfaces::wrap_pixels(&info, &mut pixels, None, None)?;
        let canvas = surface.canvas();
        canvas.clear(skia_safe::Color::from_rgb(
            (bg >> 16) as u8,
            (bg >> 8) as u8,
            bg as u8,
        ));
        canvas.scale((w as f32 / (r - x) as f32, h as f32 / (b - y) as f32));
        dom.render(canvas);
    }
    Some((w, h, pixels))
}

pub(super) fn overlay(
    ed: Editor,
    waiting: ui::element::Memo<bool>,
    sample: ui::element::Memo<((f32, f32), f32)>,
    covered: Signal<bool>,
) -> View {
    let caches = std::sync::Arc::new(Caches::default());
    let cache = tiles::Cache::default();
    let revision = signal(0u64);
    let clear = cache.clone();
    let worker = cache.clone();
    let ready = signal(false);
    // Cancelling a reactive owner cannot interrupt a raster already in flight.
    static WORKER: tokio::sync::Semaphore = tokio::sync::Semaphore::const_new(1);
    let available = computed(move || {
        ed.stacking.with(Vec::len) > 512
            && !ed.preview.get()
            && !ed.reveal_hidden()
            && !ed.motion.sampling()
            // Focus isolates one branch. Never composite page-wide tiles over it.
            && ed.ui.inspect.focus.get().is_none()
            && !ed.dragging.get()
            && ed.editing.get().is_none()
            && ed.vector.get().is_none()
            && !ed.multi_preview_active.get()
            && !ed.paint_preview_active.get()
    });
    let version = computed(move || {
        (
            ed.epoch.get(),
            ed.page.get(),
            ed.changes.with(|m| m.serial),
            ed.background().on_white(),
        )
    });
    let previous = std::cell::RefCell::new(None);
    ui::element::effect(move || {
        let key = version.get();
        let prior = previous.replace(Some(key.clone()));
        let safe = prior.is_some_and(|(project, _, serial, _)| {
            if project != key.0 {
                return false;
            }
            if serial == key.2 {
                return true;
            }
            if serial.wrapping_add(1) != key.2 {
                return false;
            }
            ed.changes.with_untracked(|impact| {
                if impact.order_changed || impact.nodes.len() > 128 {
                    return false;
                }
                let mut regions = Vec::new();
                let local = ed.page_index.with_untracked(|index| {
                    ed.layers.with_untracked(|layers| {
                        for node in &impact.nodes {
                            if node.flags == DirtyFlags::NAME {
                                continue;
                            }
                            let Some((page, _)) = node.new else {
                                return false;
                            };
                            if node.old != node.new
                                || node.flags.intersects(
                                    DirtyFlags::STRUCTURE
                                        | DirtyFlags::INHERITED
                                        | DirtyFlags::VARIABLE,
                                )
                                || index.branch(page, node.id).len() != 1
                            {
                                return false;
                            }
                            let Some(layer) = layers.get(node.id) else {
                                return false;
                            };
                            regions.push((page, node.id, paint_coverage(layer)));
                        }
                        true
                    })
                });
                if local {
                    clear.invalidate(&regions);
                }
                local
            })
        });
        if !safe {
            clear.clear();
        }
        ready.set(clear.select(key.1, key.3));
        revision.update(|n| *n += 1);
    });
    // Only a grid boundary or a density change warrants another cache scan.
    // The surface still receives the exact camera pose on every frame.
    let viewport = computed(move || {
        if !available.get() {
            return None;
        }
        let (center, z) = sample.get();
        let [_, _, w, h] = ed.canvas_viewport();
        tiles::Cache::viewport(center, z, w, h)
    });
    // The sampled camera can lag a wheel event. Never suspend native admission
    // or present its replacement based on coverage of the previous grid.
    let live = computed(move || {
        let [_, _, w, h] = ed.canvas_viewport();
        tiles::Cache::viewport(ed.camera.get(), ed.zoom_factor(), w, h)
    });
    let planning = worker.clone();
    let lanes = computed(move || raster_lanes(ed.stacking.with(Vec::len)));
    let request = computed(move || {
        let key = version.get();
        revision.get();
        let Some(grid) = viewport.get() else {
            return (key, None, false);
        };
        let plan = planning.plan_grid(grid, lanes.get());
        let complete = plan.is_none() && ready.get();
        (key, plan, complete)
    });
    let planning_active = worker.clone();
    let complete = computed(move || request.with(|v| v.2) && live.get() == viewport.get());
    ui::element::effect(move || covered.set(complete.get() && planning_active.active()));
    ui::element::effect(move || {
        let (key, Some(plan), _) = request.get() else {
            return;
        };
        let worker = worker.clone();
        let caches = caches.clone();
        spawn(async move {
            if ed.camera_active.get_untracked() {
                ui::element::next_frame().await;
            }
            let Ok(permit) = WORKER.acquire().await else {
                return;
            };
            let permit = std::sync::Arc::new(permit);
            let current = || {
                key == version.get_untracked()
                    && request.with_untracked(|v| v.1.as_ref() == Some(&plan))
            };
            if !current() {
                return;
            }
            let owner = std::sync::Arc::new(());
            let lanes = std::sync::Arc::new(tokio::sync::Semaphore::new(parallelism()));
            let mut jobs = tokio::task::JoinSet::new();
            let mut slice = std::time::Instant::now();
            for &batch in &plan {
                let Ok(lane) = lanes.clone().acquire_owned().await else {
                    return;
                };
                if !current() {
                    return;
                }
                let ids = ed.scene.with_untracked(|view| {
                    let s = view.data.borrow();
                    in_view(
                        &s.boxes,
                        &s.index,
                        batch.rect.map(|n| n as f32),
                        &[],
                        false,
                        false,
                    )
                });
                let alive = std::sync::Arc::downgrade(&owner);
                let (tx, mut rx) = tokio::sync::mpsc::channel::<Vec<(usize, Layer)>>(4);
                let count = ids.len();
                let caches = caches.clone();
                let permit = permit.clone();
                jobs.spawn_blocking(move || {
                    let _permits = (lane, permit);
                    let mut items = Vec::with_capacity(count);
                    while let Some(mut chunk) = rx.blocking_recv() {
                        if alive.strong_count() == 0 {
                            return None;
                        }
                        items.append(&mut chunk);
                    }
                    let footprints = items
                        .iter()
                        .map(|(id, layer)| (*id, paint_coverage(layer)))
                        .collect();
                    let (w, h, data) =
                        raster(items, batch.rect, batch.zoom(), key.3, &alive, &caches)?;
                    Some((batch.split(w, h, data)?, footprints))
                });
                // Share the frame budget across all strips, not per worker.
                let mut parents = TileParents::default();
                for chunk in ids.chunks(64) {
                    if slice.elapsed() >= std::time::Duration::from_micros(1200) {
                        ui::element::next_frame().await;
                        slice = std::time::Instant::now();
                        if !current() {
                            return;
                        }
                    }
                    if key != version.get_untracked() {
                        return;
                    }
                    let layers = ed.layers.with_untracked(|ls| parents.collect(ls, chunk));
                    if tx.send(layers).await.is_err() {
                        return;
                    }
                }
            }
            // Cache finished strips for reversals, but publish only one frame.
            while let Some(result) = jobs.join_next().await {
                if key != version.get_untracked() {
                    return;
                }
                let Ok(Some((tiles, sources))) = result else {
                    return;
                };
                worker.commit(tiles, sources);
            }
            ready.set(true);
            revision.update(|n| *n += 1);
        });
    });
    let show = computed(move || complete.get() && (waiting.get() || ed.camera_active.get()));
    tiles::surface(ed, cache, revision, show)
}

#[test]
fn bounded_opaque_preview_preserves_document_coordinates() {
    assert_eq!(dimensions([0, 0, 24000, 12000], 1.), Some((4096, 2048)));
    assert_eq!(dimensions([1, 0, 1, 5], 1.), None);
    let mut l = Layer::new("test", 0);
    l.x = 10;
    l.y = 12;
    l.w = 8;
    l.h = 8;
    l.filled = true;
    l.fill = 0xff0000;
    let owner = std::sync::Arc::new(());
    let alive = std::sync::Arc::downgrade(&owner);
    let (w, h, data) = raster(
        vec![(19, l)],
        [8, 10, 20, 22],
        1.,
        0xffffff,
        &alive,
        &Caches::default(),
    )
    .unwrap();
    let (_, _, empty) = raster(
        vec![],
        [0, 0, 1, 1],
        1.,
        0x123456,
        &alive,
        &Caches::default(),
    )
    .unwrap();
    assert_eq!(empty, [0x12, 0x34, 0x56, 255]);
    drop(owner);
    assert!(raster(vec![], [0, 0, 10, 10], 1., 0, &alive, &Caches::default()).is_none());
    assert_eq!((w, h), (12, 12));
    assert_eq!(&data[..4], &[255, 255, 255, 255]);
    assert_eq!(&data[312..316], &[255, 0, 0, 255]);
}

#[test]
fn parallel_images_preserve_order_and_reuse_shared_pixels() {
    let owner = std::sync::Arc::new(());
    let mut items = Vec::new();
    for i in 0..4 {
        let mut pix = resvg::tiny_skia::Pixmap::new(4, 4).unwrap();
        pix.fill(resvg::tiny_skia::Color::from_rgba8(40 * i, 20, 10, 255));
        let mut l = Layer::new("Image", 0);
        l.x = i32::from(i) * 8;
        l.y = 0;
        l.w = 8;
        l.h = 8;
        l.filled = true;
        l.style.bitmap = Some(document::Bitmap::load(&pix.encode_png().unwrap()).unwrap());
        items.push((usize::from(i), l));
    }
    let mut last = items[0].1.clone();
    last.x = 32;
    items.push((4, last));
    let (_, _, rgba) = raster(
        items,
        [0, 0, 40, 8],
        1.,
        0xffffff,
        &std::sync::Arc::downgrade(&owner),
        &Caches::default(),
    )
    .unwrap();
    let red = [0, 1, 2, 3, 4].map(|i| rgba[(4 * 40 + i * 8 + 4) * 4]);
    assert_eq!(red, [0, 40, 80, 120, 0]);
}

#[test]
#[ignore = "set MICRON_TILE_FIG to replay a local FIG"]
fn replay_tile_navigation() {
    let Ok(file) = std::env::var("MICRON_TILE_FIG") else {
        return;
    };
    let d = micron_fig::import(&std::fs::read(file).unwrap()).unwrap();
    let parents = d
        .layers
        .iter()
        .map(|l| (l.page, l.parent))
        .collect::<Vec<_>>();
    let idx = tree::index_pages(&parents, &d.order, &tree::paint_ranks(&d.layers));
    let c = tiles::Cache::default();
    let owner = std::sync::Arc::new(());
    let caches = std::sync::Arc::new(Caches::default());
    let rt = tokio::runtime::Builder::new_current_thread()
        .max_blocking_threads(parallelism())
        .build()
        .unwrap();
    let mut visits = Vec::new();
    for (page, name) in d.pages.iter().enumerate() {
        let Some(order) = idx.pages.get(&page) else {
            continue;
        };
        let boxes = scene_boxes(&d.layers, order);
        if boxes.len() < 500 {
            continue;
        }
        let index = runs(&boxes);
        let mut xs = boxes
            .iter()
            .filter(|b| b.visible)
            .map(|b| b.bounds.x)
            .collect::<Vec<_>>();
        if xs.is_empty() {
            continue;
        }
        xs.sort_unstable();
        let mut ys = boxes
            .iter()
            .filter(|b| b.visible)
            .map(|b| b.bounds.y)
            .collect::<Vec<_>>();
        ys.sort_unstable();
        c.select(page, 0xffffff);
        let lanes = raster_lanes(boxes.len());
        let (cx, cy) = (xs[xs.len() / 2], ys[ys.len() / 2]);
        visits.push((page, [cx - 1920, cy - 1440, cx + 1920, cy + 1440]));
        for (offset, zoom) in [(0, 0.25), (1024, 0.25), (0, 0.25), (0, 0.125), (0, 0.25)] {
            let x = xs[xs.len() / 2] + offset;
            let y = ys[ys.len() / 2] + offset;
            let start = std::time::Instant::now();
            let mut count = 0;
            let (w, h) = if zoom == 0.25 {
                (1920, 1440)
            } else {
                (3840, 2880)
            };
            let rect = [x - w, y - h, x + w, y + h];
            if let Some(plan) = c.plan(rect, zoom, lanes) {
                {
                    let mut jobs = Vec::new();
                    for b in plan {
                        let ids =
                            in_view(&boxes, &index, b.rect.map(|v| v as f32), &[], false, false);
                        let items = TileParents::default().collect(&d.layers, &ids);
                        let caches = caches.clone();
                        let alive = std::sync::Arc::downgrade(&owner);
                        jobs.push(rt.spawn_blocking(move || {
                            let stamps = items
                                .iter()
                                .map(|(id, l)| (*id, paint_coverage(l)))
                                .collect();
                            let (w, h, data) =
                                raster(items, b.rect, b.zoom(), 0xffffff, &alive, &caches).unwrap();
                            (b.split(w, h, data).unwrap(), stamps)
                        }));
                    }
                    for job in jobs {
                        let (tiles, stamps) = rt.block_on(job).unwrap();
                        count += tiles.len();
                        c.commit(tiles, stamps);
                    }
                }
                assert!(c.missing(rect, zoom).is_none());
            }
            eprintln!(
                "REPLAY {name} lanes={lanes} z={zoom} offset={offset} tiles={count} {:?}",
                start.elapsed()
            );
        }
    }

    for (page, rect) in visits.into_iter().rev() {
        let start = std::time::Instant::now();
        c.select(page, 0xffffff);
        let hit = c.missing(rect, 0.25).is_none();
        eprintln!("REPLAY return page={page} hit={hit} {:?}", start.elapsed());
    }
}

#[test]
fn clipped_tiles_match_whole_scene_across_pan_and_zoom() {
    let mut frame = Layer::new("Preview", 0);
    frame.x = -80;
    frame.y = 10;
    frame.w = 64;
    frame.h = 32;
    frame.clip = true;
    frame.filled = false;
    let mut group = frame.clone();
    group.clip = false;
    group.x = -600;
    group.parent = Some(0);
    let mut paint = group.clone();
    paint.x = -144;
    paint.w = 320;
    paint.parent = Some(1);
    paint.filled = true;
    paint.fill = 0x0077ff;
    let layers = [frame, group, paint];
    let scene = scene_boxes(&layers, &[0, 1, 2]);
    let index = runs(&scene);
    let owner = std::sync::Arc::new(());
    let alive = std::sync::Arc::downgrade(&owner);
    let draw = |rect: Rect, z| {
        let ids = in_view(&scene, &index, rect.map(|v| v as f32), &[], false, false);
        let mut parents = TileParents::default();
        let items = ids
            .chunks(1)
            .flat_map(|chunk| parents.collect(&layers, chunk))
            .collect();
        raster(items, rect, z, 0xffffff, &alive, &Caches::default())
            .unwrap()
            .2
    };
    for z in [0.5, 1., 2.] {
        let whole = draw([-128, 0, 192, 64], z);
        let stride = (320. * z) as usize * 4;
        assert!(whole.chunks_exact(4).any(|p| p == [0, 119, 255, 255]));
        for x in [-128, -64, 0, 64, 128] {
            let tile = draw([x, 0, x + 64, 64], z);
            let offset = ((x + 128) as f32 * z) as usize * 4;
            for (row, full) in tile
                .chunks_exact((64. * z) as usize * 4)
                .zip(whole.chunks_exact(stride))
            {
                assert!(row == &full[offset..offset + row.len()], "tile {x} at {z}");
            }
        }
    }
}
