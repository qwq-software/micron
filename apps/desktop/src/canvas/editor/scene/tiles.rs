//! A single transparent GPU surface for all cached canvas tiles.
//! Only immutable pixels cross the UI/render boundary.
use super::*;
use nsh_gpu::{GpuFrame, GpuRenderer, GpuViewExt, wgpu as g};
use std::sync::{Arc, Mutex};

pub(super) const SIDE: usize = 256;
pub(super) const LIMIT: usize = 128; // 32 MiB each of CPU pixels and GPU textures.
pub(super) type Rect = [i32; 4];

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub(super) struct Key {
    x: i32,
    y: i32,
    span: i32,
}
impl Key {
    fn bounds(self) -> Rect {
        [self.x, self.y, self.x + self.span, self.y + self.span]
    }
}

pub(super) type Footprints = std::collections::HashMap<usize, [f32; 4]>;
#[derive(Clone)]
struct Tile {
    page: usize,
    slot: usize,
    last_used: u64,
    generation: u64,
    background: u32,
    sources: Arc<Footprints>,
    key: Key,
    pixels: Arc<[u8]>,
}
#[derive(Default, Clone)]
pub(super) struct Cache(Arc<Mutex<Store>>, Arc<std::sync::atomic::AtomicBool>);
#[derive(Default)]
struct Store {
    generation: u64,
    background: u32,
    page: usize,
    tiles: Vec<Tile>,
    draw_list: Option<(Grid, Arc<[Tile]>)>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Grid {
    span: i32,
    bounds: Rect,
}

impl Store {
    // Planning and presentation must agree on which resolution owns each cell.
    // Only the chosen tiles receive this tick, including complete child quartets.
    fn coverage(&mut self, grid: Grid) -> [bool; LIMIT] {
        let Grid {
            span,
            bounds: [left, top, right, bottom],
        } = grid;
        let page = self.page;
        let cols = (right - left) as usize;
        let rows = (bottom - top) as usize;
        let cells = cols * rows;
        let mut exact = [false; LIMIT];
        let mut children = [0u8; LIMIT];
        let mut positions = [None; LIMIT];
        self.generation += 1;
        let tick = self.generation;
        for (tile, pos) in self.tiles.iter_mut().zip(&mut positions) {
            let key = tile.key;
            if tile.page != page || (key.span != span && key.span != span / 2) {
                continue;
            }
            let x = key.x.div_euclid(span);
            let y = key.y.div_euclid(span);
            if !(left..right).contains(&x) || !(top..bottom).contains(&y) {
                continue;
            }
            let i = (y - top) as usize * cols + (x - left) as usize;
            if key.span == span {
                exact[i] = true;
                tile.last_used = tick;
            } else {
                children[i] += 1;
                *pos = Some(i);
            }
        }
        // Four existing children replace one requested cell. Reserve only
        // the extra slots actually needed, so large views still reuse detail.
        let mut spare = LIMIT - cells;
        for i in 0..cells {
            if !exact[i] && children[i] == 4 && spare >= 3 {
                spare -= 3;
                exact[i] = true;
            } else {
                children[i] = 0;
            }
        }
        for (tile, pos) in self.tiles.iter_mut().zip(positions) {
            if pos.is_some_and(|i| children[i] == 4) {
                tile.last_used = tick;
            }
        }
        exact
    }

    fn draw_list(&mut self, grid: Grid) -> Arc<[Tile]> {
        if let Some((cached, list)) = &self.draw_list
            && *cached == grid
        {
            return list.clone();
        }
        let [l, t, r, b] = grid.bounds;
        let cells = ((r - l) * (b - t)) as usize;
        let coverage = self.coverage(grid);
        // A partial overlay exposes native layers from a different camera sample.
        // Keep the entire frame native until every cell has a single owner.
        let list: Arc<[Tile]> = if coverage[..cells].contains(&false) {
            Arc::from([])
        } else {
            self.tiles
                .iter()
                .filter(|tile| tile.last_used == self.generation)
                .cloned()
                .collect()
        };
        self.draw_list = Some((grid, list.clone()));
        list
    }
}
fn overlaps(bounds: Rect, region: [f32; 4]) -> bool {
    (bounds[0] as f32) < region[2]
        && (bounds[1] as f32) < region[3]
        && (bounds[2] as f32) > region[0]
        && (bounds[3] as f32) > region[1]
}

#[derive(Clone, Copy, PartialEq)]
pub(super) struct Batch {
    pub rect: Rect,
    span: i32,
}
impl Batch {
    pub fn zoom(self) -> f32 {
        SIDE as f32 / self.span as f32
    }
    pub fn split(self, w: u32, h: u32, data: Vec<u8>) -> Option<Vec<(Key, Arc<[u8]>)>> {
        let [x, y, r, b] = self.rect;
        if (r - x) / self.span * SIDE as i32 != w as i32
            || (b - y) / self.span * SIDE as i32 != h as i32
            || data.len() != w as usize * h as usize * 4
        {
            return None;
        }
        let mut result = Vec::new();
        for j in 0..h as usize / SIDE {
            for i in 0..w as usize / SIDE {
                let key = Key {
                    x: x + i as i32 * self.span,
                    y: y + j as i32 * self.span,
                    span: self.span,
                };
                let mut pixels = Vec::with_capacity(SIDE * SIDE * 4);
                for row in j * SIDE..(j + 1) * SIDE {
                    let start = (row * w as usize + i * SIDE) * 4;
                    pixels.extend_from_slice(&data[start..start + SIDE * 4]);
                }
                result.push((key, Arc::from(pixels)));
            }
        }
        Some(result)
    }
}
impl Cache {
    pub fn active(&self) -> bool {
        self.1.load(std::sync::atomic::Ordering::Acquire)
    }
    pub fn clear(&self) {
        let mut store = self.0.lock().unwrap();
        store.draw_list = None;
        store.tiles.clear()
    }
    pub fn select(&self, page: usize, background: u32) -> bool {
        let mut store = self.0.lock().unwrap();
        if (page, background) != (store.page, store.background) {
            store.draw_list = None;
        }
        store.page = page;
        store.background = background;
        store
            .tiles
            .retain(|t| t.page != page || t.background == background);
        store.tiles.iter().any(|tile| tile.page == page)
    }
    // Each batch keeps its original document bounds. A move dirties both
    // the previous and the new location, including every cached resolution.
    pub fn invalidate(&self, changes: &[(usize, usize, [f32; 4])]) {
        if changes.is_empty() {
            return;
        }
        let mut store = self.0.lock().unwrap();
        let page = store.page;
        let mut dirty = false;
        store.tiles.retain(|tile| {
            let bounds = tile.key.bounds();
            let remove = changes.iter().any(|&(page, id, new)| {
                page == tile.page
                    && (overlaps(bounds, new)
                        || tile
                            .sources
                            .get(&id)
                            .is_some_and(|old| overlaps(bounds, *old)))
            });
            dirty |= remove && tile.page == page;
            !remove
        });
        if dirty {
            store.draw_list = None;
        }
    }
    #[cfg(test)]
    fn insert(&self, tiles: Vec<(Key, Arc<[u8]>)>) {
        self.commit(tiles, Footprints::new());
    }
    pub fn commit(&self, tiles: Vec<(Key, Arc<[u8]>)>, sources: Footprints) {
        let sources = Arc::new(sources);
        let mut store = self.0.lock().unwrap();
        let page = store.page;
        // Only keep a version per GPU slot. A weak pixel slice would keep
        // the whole allocation reserved even after CPU eviction.
        store.generation += 1;
        let generation = store.generation;
        let background = store.background;
        store.draw_list = None;
        let current = &mut store.tiles;
        // Slot numbers survive LRU reordering, zooming and switching pages.
        let mut occupied = [false; LIMIT];
        for tile in current.iter() {
            occupied[tile.slot] = true;
        }
        for (key, pixels) in tiles {
            if !current.iter().any(|t| t.page == page && t.key == key) {
                let slot = occupied.iter().position(|&v| !v).unwrap_or_else(|| {
                    let index = current
                        .iter()
                        .enumerate()
                        .min_by_key(|(_, t)| t.last_used)
                        .unwrap()
                        .0;
                    current.swap_remove(index).slot
                });
                occupied[slot] = true;
                current.push(Tile {
                    slot,
                    last_used: generation,
                    generation,
                    background,
                    page,
                    key,
                    pixels,
                    sources: sources.clone(),
                });
            }
        }
    }
    #[cfg(test)]
    pub fn missing(&self, rect: Rect, z: f32) -> Option<Batch> {
        self.plan(rect, z, 1)?.into_iter().next()
    }
    // Preserve native tile density on wide displays. Only coarsen when
    // the visible working set itself would exceed the texture budget.
    pub fn viewport((x, y): (f32, f32), z: f32, w: f32, h: f32) -> Option<Grid> {
        if w < 1. || h < 1. || !z.is_finite() || z <= 0. {
            return None;
        }
        let (dx, dy) = (w * 0.5 / z, h * 0.5 / z);
        Self::grid(
            [
                (x - dx).floor() as i32,
                (y - dy).floor() as i32,
                (x + dx).ceil() as i32,
                (y + dy).ceil() as i32,
            ],
            z,
        )
    }
    pub fn grid(rect: Rect, z: f32) -> Option<Grid> {
        let [x, y, r, b] = rect;
        if x >= r || y >= b || !z.is_finite() || z <= 0. {
            return None;
        }
        let mut span = 1i32 << ((SIDE as f32 / z).log2().round().clamp(0., 26.) as u32);
        let (left, top, right, bottom) = loop {
            let l = x.div_euclid(span);
            let t = y.div_euclid(span);
            let right = (r - 1).div_euclid(span) + 1;
            let bottom = (b - 1).div_euclid(span) + 1;
            if (right.abs_diff(l) as u64) * (bottom.abs_diff(t) as u64) <= LIMIT as u64 {
                break (l, t, right, bottom);
            }
            span = span.checked_mul(2)?;
        };
        Some(Grid {
            span,
            bounds: [left, top, right, bottom],
        })
    }
    #[cfg(test)]
    pub fn plan(&self, rect: Rect, z: f32, lanes: usize) -> Option<Vec<Batch>> {
        self.plan_grid(Self::grid(rect, z)?, lanes)
    }
    pub fn plan_grid(&self, grid: Grid, lanes: usize) -> Option<Vec<Batch>> {
        let Grid {
            span,
            bounds: [left, top, right, bottom],
        } = grid;
        let mut store = self.0.lock().unwrap();
        let cols = (right - left) as usize;
        let rows = (bottom - top) as usize;
        let cells = cols * rows;
        let mut exact = store.coverage(grid);
        drop(store);
        let mut groups = Vec::new();
        for i in 0..cells {
            if exact[i] {
                continue;
            }
            let (x, y) = (i % cols, i / cols);
            let mut r = x + 1;
            while r < cols && !exact[y * cols + r] {
                r += 1;
            }
            let mut b = y + 1;
            while b < rows && !exact[b * cols + x..b * cols + r].contains(&true) {
                b += 1;
            }
            for row in y..b {
                exact[row * cols + x..row * cols + r].fill(true);
            }
            groups.push([x, y, r, b]);
        }
        if groups.is_empty() {
            return None;
        }
        // Subdivide only on tile boundaries. Every output pixel belongs
        // to one worker and each strip retains the scene's paint order.
        while groups.len() < lanes {
            let Some(g) = groups
                .iter_mut()
                .max_by_key(|g| (g[2] - g[0]) * (g[3] - g[1]))
            else {
                break;
            };
            let axis = usize::from(g[3] - g[1] > g[2] - g[0]);
            if g[axis + 2] - g[axis] <= 1 {
                break;
            }
            let mut other = *g;
            let mid = (g[axis] + g[axis + 2]) / 2;
            g[axis + 2] = mid;
            other[axis] = mid;
            groups.push(other);
        }
        groups
            .sort_unstable_by_key(|g| (g[0] + g[2]).abs_diff(cols) + (g[1] + g[3]).abs_diff(rows));
        groups
            .into_iter()
            .map(|[x, y, r, b]| {
                Some(Batch {
                    span,
                    rect: [
                        (left + x as i32).checked_mul(span)?,
                        (top + y as i32).checked_mul(span)?,
                        (left + r as i32).checked_mul(span)?,
                        (top + b as i32).checked_mul(span)?,
                    ],
                })
            })
            .collect()
    }
}

// The GPU buffer already contains these quads. Weak identity avoids
// retaining evicted tiles or accepting a recycled allocation's address.
struct Prepared {
    list: std::sync::Weak<[Tile]>,
    transform: [f32; 4],
    count: u32,
}
impl Prepared {
    fn matches(&self, tiles: &Arc<[Tile]>, transform: [f32; 4]) -> bool {
        self.transform == transform && std::ptr::eq(self.list.as_ptr(), Arc::as_ptr(tiles))
    }
}

struct Pipeline {
    format: g::TextureFormat,
    pipeline: g::RenderPipeline,
    atlas: g::Texture,
    group: g::BindGroup,
    instances: g::Buffer,
    uploaded: [u64; LIMIT],
    prepared: Option<Prepared>,
}
impl Pipeline {
    fn new(device: &g::Device, format: g::TextureFormat) -> Self {
        let module = device.create_shader_module(g::ShaderModuleDescriptor {
            label: Some("Micron tile composite"),
            source: g::ShaderSource::Wgsl(
                r#"
struct Quad { @builtin(position) pos: vec4f, @location(0) uv: vec2f, @location(1) @interpolate(flat) slot:u32 }
@vertex fn vs(@location(0) rect:vec4f, @location(1) slot:u32, @builtin(vertex_index) i:u32)->Quad {
    let coords=array<vec2f,6>(vec2f(0,0),vec2f(0,1),vec2f(1,0),vec2f(1,0),vec2f(0,1),vec2f(1,1));
    let uv=coords[i];
    return Quad(vec4f(mix(rect.xy,rect.zw,uv),0,1),uv,slot);
}
@group(0) @binding(0) var page:texture_2d_array<f32>;
@group(0) @binding(1) var linear_sampler:sampler;
@fragment fn fs(q:Quad)->@location(0) vec4f {
    return textureSample(page,linear_sampler,q.uv,i32(q.slot));
}"#
                .into(),
            ),
        });
        let pipeline = device.create_render_pipeline(&g::RenderPipelineDescriptor {
            label: Some("Micron canvas"),
            layout: None,
            vertex: g::VertexState {
                module: &module,
                entry_point: Some("vs"),
                compilation_options: Default::default(),
                buffers: &[g::VertexBufferLayout {
                    array_stride: 20,
                    step_mode: g::VertexStepMode::Instance,
                    attributes: &g::vertex_attr_array![0=>Float32x4,1=>Uint32],
                }],
            },
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            fragment: Some(g::FragmentState {
                module: &module,
                entry_point: Some("fs"),
                compilation_options: Default::default(),
                targets: &[Some(format.into())],
            }),
            multiview_mask: None,
            cache: None,
        });
        let sampler = device.create_sampler(&g::SamplerDescriptor {
            mag_filter: g::FilterMode::Linear,
            min_filter: g::FilterMode::Linear,
            ..Default::default()
        });
        let size = g::Extent3d {
            width: SIDE as u32,
            height: SIDE as u32,
            depth_or_array_layers: LIMIT as u32,
        };
        let texture = device.create_texture(&g::TextureDescriptor {
            label: Some("canvas tile array"),
            size,
            mip_level_count: 1,
            sample_count: 1,
            dimension: g::TextureDimension::D2,
            format: g::TextureFormat::Rgba8Unorm,
            usage: g::TextureUsages::TEXTURE_BINDING | g::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let view = texture.create_view(&Default::default());
        let group = device.create_bind_group(&g::BindGroupDescriptor {
            label: None,
            layout: &pipeline.get_bind_group_layout(0),
            entries: &[
                g::BindGroupEntry {
                    binding: 0,
                    resource: g::BindingResource::TextureView(&view),
                },
                g::BindGroupEntry {
                    binding: 1,
                    resource: g::BindingResource::Sampler(&sampler),
                },
            ],
        });

        let instances = device.create_buffer(&g::BufferDescriptor {
            label: Some("canvas tile instances"),
            size: (LIMIT * 20) as u64,
            usage: g::BufferUsages::VERTEX | g::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        Self {
            pipeline,
            format,
            atlas: texture,
            group,
            instances,
            uploaded: [0; LIMIT],
            prepared: None,
        }
    }
    fn prepare(&mut self, frame: &GpuFrame<'_>, tiles: &Arc<[Tile]>, transform: [f32; 4]) -> u32 {
        if let Some(last) = &self.prepared
            && last.matches(tiles, transform)
        {
            return last.count;
        }
        let [x, y, sx, sy] = transform;
        let mut visible = 0usize;
        const STRIDE: usize = 20;
        let mut rects = [0u8; LIMIT * STRIDE];
        for tile in tiles.iter() {
            let [l, t, r, b] = tile.key.bounds();
            let bounds = [
                (l as f32 - x) * sx,
                (y - t as f32) * sy,
                (r as f32 - x) * sx,
                (y - b as f32) * sy,
            ];
            if bounds[0] >= 1. || bounds[1] <= -1. || bounds[2] <= -1. || bounds[3] >= 1. {
                continue;
            }
            self.upload(frame, tile);
            let start = visible * STRIDE;
            for (dst, bits) in rects[start..start + STRIDE]
                .as_chunks_mut::<4>()
                .0
                .iter_mut()
                .zip(
                    bounds
                        .map(f32::to_bits)
                        .into_iter()
                        .chain([tile.slot as u32]),
                )
            {
                dst.copy_from_slice(&bits.to_ne_bytes());
            }
            visible += 1;
        }
        if visible > 0 {
            frame
                .queue()
                .write_buffer(&self.instances, 0, &rects[..visible * STRIDE]);
        }
        let count = visible as u32;
        self.prepared = Some(Prepared {
            list: Arc::downgrade(tiles),
            transform,
            count,
        });
        count
    }
    fn upload(&mut self, frame: &GpuFrame<'_>, tile: &Tile) {
        let entry = &mut self.uploaded[tile.slot];
        if *entry == tile.generation {
            return;
        }
        let mut dst = self.atlas.as_image_copy();
        dst.origin.z = tile.slot as u32;
        let size = g::Extent3d {
            width: SIDE as u32,
            height: SIDE as u32,
            depth_or_array_layers: 1,
        };
        frame.queue().write_texture(
            dst,
            &tile.pixels,
            g::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some((SIDE * 4) as u32),
                rows_per_image: None,
            },
            size,
        );

        *entry = tile.generation;
    }
}
struct Canvas {
    cache: Cache,
    pose: [f32; 5],
    pipeline: Option<Pipeline>,
}
impl GpuRenderer for Canvas {
    fn set_prop(&mut self, name: &str, value: Option<&serde_json::Value>) {
        if name == "pose" {
            self.pose = [0.; 5];
            if let Some(v) = value.and_then(|v| v.as_array()) {
                for (dst, src) in self.pose.iter_mut().zip(v) {
                    *dst = src.as_f64().unwrap_or_default() as f32;
                }
            }
        }
    }
    fn render(&mut self, frame: &mut GpuFrame<'_>) {
        self.cache
            .1
            .store(true, std::sync::atomic::Ordering::Release);
        // Use the same logical viewport as the planner. Physical attachment sizes
        // can round up a fractional point and request a spurious extra row.
        let [x, y, z, w, h] = self.pose;
        let grid = Cache::viewport((x, y), z, w, h);
        let tiles = grid
            .map(|g| self.cache.0.lock().unwrap().draw_list(g))
            .unwrap_or_default();
        let mut visible = 0u32;
        if !tiles.is_empty() {
            if self
                .pipeline
                .as_ref()
                .is_none_or(|p| p.format != frame.format())
            {
                self.pipeline = Some(Pipeline::new(frame.device(), frame.format()));
            }
            let p = self.pipeline.as_mut().unwrap();
            visible = p.prepare(frame, &tiles, [x, y, 2. * z / w, 2. * z / h]);
        }
        let target = frame.target().clone();
        let mut pass = frame.encoder().begin_render_pass(&g::RenderPassDescriptor {
            label: None,
            color_attachments: &[Some(g::RenderPassColorAttachment {
                view: &target,
                resolve_target: None,
                depth_slice: None,
                ops: g::Operations {
                    load: g::LoadOp::Clear(g::Color::TRANSPARENT),
                    store: g::StoreOp::Store,
                },
            })],
            ..Default::default()
        });
        if visible > 0 {
            let p = self.pipeline.as_ref().unwrap();
            pass.set_pipeline(&p.pipeline);
            pass.set_vertex_buffer(0, p.instances.slice(..));
            pass.set_bind_group(0, &p.group, &[]);
            pass.draw(0..6, 0..visible);
        }
    }
}

pub(super) fn surface(
    ed: Editor,
    cache: Cache,
    revision: Signal<u64>,
    show: ui::element::Memo<bool>,
) -> View {
    view()
        .absolute()
        .left(move || px(-ed.canvas_viewport()[2] * 0.5))
        .top(move || px(-ed.canvas_viewport()[3] * 0.5))
        .w(move || px(ed.canvas_viewport()[2]))
        .h(move || px(ed.canvas_viewport()[3]))
        .pointer_events(PointerEvents::None)
        .opacity(move || if show.get() { 1_f32 } else { 0_f32 })
        .child(
            ui::element::gpu_view()
                .renderer(move || Canvas {
                    cache: cache.clone(),
                    pose: [0.; 5],
                    pipeline: None,
                })
                .prop("pose", move || {
                    if !show.get() {
                        return serde_json::Value::Null;
                    }
                    let (x, y) = ed.camera.get();
                    let [_, _, w, h] = ed.canvas_viewport();
                    serde_json::json!([x, y, ed.zoom_factor(), w, h, revision.get()])
                })
                .w(relative(1.))
                .h(relative(1.))
                .pointer_events(PointerEvents::None),
        )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn camera_reuses_grid_and_draw_list_until_coverage_changes() {
        let c = Cache::default();
        let list = || {
            c.0.lock()
                .unwrap()
                .draw_list(Cache::grid([0, 0, 512, 512], 0.5).unwrap())
        };
        let rect = [0, 0, 512, 512];
        assert_eq!(
            Cache::grid([1, 1, 509, 509], 1.),
            Cache::grid([2, 3, 510, 511], 1.1)
        );
        assert_ne!(Cache::grid(rect, 1.), Cache::grid([1, 0, 513, 512], 1.));
        let parent = Key {
            x: 0,
            y: 0,
            span: 512,
        };
        c.insert(vec![(parent, Arc::from([]))]);
        let fallback = list();
        let pose = [0., 0., 1., 1.];
        let prepared = Prepared {
            list: Arc::downgrade(&fallback),
            transform: pose,
            count: 1,
        };
        assert!(prepared.matches(&list(), pose));
        assert!(!prepared.matches(&list(), [1., 0., 1., 1.]));
        assert!(!prepared.matches(&list(), [0., 0., 0.5, 1.]));
        c.plan(rect, 1., 4);
        c.invalidate(&[(1, 0, [0., 0., 512., 512.])]);
        assert!(Arc::ptr_eq(&fallback, &list()));
        let children = c
            .missing(rect, 1.)
            .unwrap()
            .split(512, 512, vec![0; 512 * 512 * 4])
            .unwrap();
        c.insert(children);
        let fine =
            c.0.lock()
                .unwrap()
                .draw_list(Cache::grid(rect, 1.).unwrap());
        assert!(!prepared.matches(&fine, pose));
        assert_eq!(fine.len(), 4);
        assert!(fine.iter().all(|t| t.key.span == 256));
        c.select(1, 0);
        assert!(list().is_empty());
        c.select(0, 0);
        assert_eq!(list().len(), 1);
        c.invalidate(&[(0, 0, [1., 1., 2., 2.])]);
        assert!(list().is_empty());
        c.clear();
        assert!(list().is_empty());
    }

    #[test]
    fn zoom_reversal_never_composites_partial_or_overlapping_resolutions() {
        let c = Cache::default();
        let rect = [256, 192, 448, 256];
        let list = |z| c.0.lock().unwrap().draw_list(Cache::grid(rect, z).unwrap());
        let fill = |x, y, span| c.insert(vec![(Key { x, y, span }, Arc::from([]))]);
        for x in [256, 320, 384] {
            fill(x, 192, 64);
        }
        assert_eq!(list(4.).len(), 3);
        fill(256, 192, 32);
        assert!(list(8.).is_empty());
        assert_eq!(list(4.).len(), 3);
        for x in (256..448).step_by(32) {
            for y in [192, 224] {
                fill(x, y, 32);
            }
        }
        assert_eq!(list(8.).len(), 12);
        assert!(list(4.).iter().all(|t| t.key.span == 64));
        assert_eq!(list(4.).len(), 3);
        let shifted = Cache::viewport((353., 224.), 4., 768., 256.).unwrap();
        assert!(c.0.lock().unwrap().draw_list(shifted).is_empty());
        assert_eq!(list(8.).len(), 12);
    }

    #[test]
    fn pans_reuse_neighbours_and_zoom_keeps_fallback() {
        let cache = Cache::default();
        let viewport = [-256, -256, 256, 256];
        let batch = cache.missing(viewport, 1.).unwrap();
        assert_eq!(batch.rect, viewport);
        cache.insert(batch.split(512, 512, vec![0; 512 * 512 * 4]).unwrap());
        assert!(cache.missing(viewport, 1.).is_none());
        assert_eq!(
            cache.missing([0, -256, 512, 256], 1.).unwrap().rect,
            [256, -256, 512, 256]
        );
        assert_eq!(cache.missing(viewport, 2.).unwrap().span, 128);
        assert!(cache.missing(viewport, 1.).is_none());
        cache.clear();
        assert!(cache.missing(viewport, 1.).is_some());
    }
    #[test]
    fn zoom_out_reuses_complete_quadrants_and_backgrounds_are_local() {
        let cache = Cache::default();
        let rect = [-512, -512, 0, 0];
        let batch = cache.missing(rect, 1.).unwrap();
        cache.insert(batch.split(512, 512, vec![0; 512 * 512 * 4]).unwrap());
        assert!(cache.missing(rect, 0.5).is_none());
        assert!(!cache.select(1, 0xabc));
        cache.insert(vec![(
            Key {
                x: 0,
                y: 0,
                span: 256,
            },
            Arc::from([]),
        )]);
        assert!(cache.select(0, 0));
        assert!(cache.missing(rect, 0.5).is_none());
        cache.invalidate(&[(0, 3, [-10., -10., 0., 0.])]);
        assert!(cache.missing(rect, 0.5).is_some());
        assert!(!cache.select(1, 0xdef));
        assert!(cache.select(0, 0));
    }
    #[test]
    fn wide_viewport_plans_disjoint_jobs_at_native_density() {
        let c = Cache::default();
        let view = [-2048, -1024, 2048, 1024];
        let plan = c.plan(view, 1., 10).unwrap();
        assert_eq!(plan.len(), 10);
        let mut keys = std::collections::HashSet::new();
        for b in plan {
            assert_eq!(b.zoom(), 1.);
            let [x, y, r, t] = b.rect;
            for j in (y..t).step_by(SIDE) {
                for i in (x..r).step_by(SIDE) {
                    assert!(keys.insert(Key {
                        x: i,
                        y: j,
                        span: 256
                    }));
                }
            }
        }
        assert_eq!(keys.len(), LIMIT);
        c.insert(keys.into_iter().map(|k| (k, Arc::from([]))).collect());
        assert!(c.plan(view, 1., 10).is_none());
        c.invalidate(&[(0, 3, [-4., -4., 4., 4.])]);
        let patch = c.plan(view, 1., 10).unwrap();
        assert_eq!(patch.len(), 4);
        assert!(patch.iter().all(|b| b.rect.iter().all(|v| v.abs() <= 256)));
    }

    #[test]
    fn bounded_cache_keeps_recent_tiles() {
        let cache = Cache::default();
        for i in 0..=LIMIT {
            cache.insert(vec![(
                Key {
                    x: i as i32 * 256,
                    y: 0,
                    span: 256,
                },
                Arc::from([]),
            )]);
        }
        assert_eq!(cache.0.lock().unwrap().tiles.len(), LIMIT);
        assert!(cache.missing([0, 0, 256, 256], 1.).is_some());
        assert!(cache.missing([256, 0, 512, 256], 1.).is_none());
    }

    #[test]
    fn diagonal_pan_skips_cached_interior() {
        let c = Cache::default();
        let viewport = [0, 0, 1536, 1536];
        let fill = |b: Batch| {
            let [x, y, r, t] = b.rect;
            let (w, h) = ((r - x) as u32, (t - y) as u32);
            c.insert(b.split(w, h, vec![0; (w * h * 4) as usize]).unwrap());
        };
        fill(c.missing(viewport, 1.).unwrap());
        let shifted = [256, 256, 1792, 1792];
        let mut cells = 0;
        for _ in 0..2 {
            let b = c.missing(shifted, 1.).unwrap();
            let [x, y, r, t] = b.rect;
            cells += (r - x) * (t - y) / (256 * 256);
            fill(b);
        }
        assert_eq!(cells, 11);
        assert!(c.missing(shifted, 1.).is_none());
        assert!(c.missing(viewport, 1.).is_none());
    }
    #[test]
    fn moved_leaf_invalidates_old_new_and_zoom_levels_only_on_its_page() {
        let c = Cache::default();
        let key = |x: i32, span: i32| Key { x, y: 0, span };
        c.commit(
            vec![
                (key(0, 256), Arc::from([])),
                (key(256, 256), Arc::from([])),
                (key(512, 256), Arc::from([])),
                (key(0, 512), Arc::from([])),
            ],
            [(7, [20., 20., 30., 30.])].into(),
        );
        assert!(!c.select(1, 0));
        c.insert(vec![(key(0, 256), Arc::from([]))]);
        c.invalidate(&[(0, 7, [540., 20., 550., 30.])]);
        assert!(c.missing([0, 0, 256, 256], 1.).is_none());
        assert!(c.select(0, 0));
        assert!(c.missing([0, 0, 256, 256], 1.).is_some());
        assert!(c.missing([256, 0, 512, 256], 1.).is_none());
        assert!(c.missing([512, 0, 768, 256], 1.).is_some());
        assert!(c.missing([0, 0, 512, 512], 0.5).is_some());
    }
    #[test]
    #[ignore = "requires a native graphics adapter"]
    fn render_cached_tile_on_gpu() {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .build()
            .unwrap();
        let instance = g::Instance::default();
        let adapter = runtime
            .block_on(instance.request_adapter(&Default::default()))
            .unwrap();
        eprintln!("adapter {:?}", adapter.get_info().backend);
        let (device, queue) = runtime
            .block_on(adapter.request_device(&Default::default()))
            .unwrap();
        let cache = Cache::default();
        // Slot zero belongs to a different page with identical coordinates.
        cache.select(1, 0);
        cache.insert(vec![(
            Key {
                x: 0,
                y: 0,
                span: 256,
            },
            Arc::from(vec![0; 256 * 256 * 4]),
        )]);
        cache.select(0, 0);
        cache.insert(vec![(
            Key {
                x: 0,
                y: 0,
                span: 256,
            },
            Arc::from(vec![255; 256 * 256 * 4]),
        )]);
        let mut renderer = Canvas {
            cache,
            pose: [128., 128., 1., 256., 256.],
            pipeline: None,
        };
        renderer.set_prop("pose", None);
        assert_eq!(renderer.pose, [0.; 5]);
        renderer.set_prop(
            "pose",
            Some(&serde_json::json!([128., 128., 1., 255.75, 255.75, 22])),
        );
        let format = g::TextureFormat::Bgra8Unorm;
        let texture = device.create_texture(&g::TextureDescriptor {
            label: None,
            size: g::Extent3d {
                width: 256,
                height: 256,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: g::TextureDimension::D2,
            format,
            usage: g::TextureUsages::RENDER_ATTACHMENT | g::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let target = texture.create_view(&Default::default());
        let mut encoder = device.create_command_encoder(&Default::default());
        let mut events = Vec::new();
        let parts = nsh_gpu::GpuFrameParts::new(
            &device,
            &queue,
            &target,
            format,
            (256, 256),
            1.,
            Default::default(),
            &mut encoder,
            &mut events,
        );
        let mut frame = GpuFrame::new(parts);
        renderer.render(&mut frame);
        renderer.render(&mut frame);
        assert_eq!(
            renderer
                .pipeline
                .as_ref()
                .unwrap()
                .prepared
                .as_ref()
                .unwrap()
                .count,
            1
        );
        let readback = device.create_buffer(&g::BufferDescriptor {
            label: None,
            size: 256,
            usage: g::BufferUsages::COPY_DST | g::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        encoder.copy_texture_to_buffer(
            texture.as_image_copy(),
            g::TexelCopyBufferInfo {
                buffer: &readback,
                layout: g::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(256),
                    rows_per_image: None,
                },
            },
            g::Extent3d {
                width: 1,
                height: 1,
                depth_or_array_layers: 1,
            },
        );
        queue.submit([encoder.finish()]);
        readback
            .slice(..)
            .map_async(g::MapMode::Read, |res| res.unwrap());
        device.poll(g::PollType::wait_indefinitely()).unwrap();
        assert_eq!(&readback.slice(..).get_mapped_range()[..4], &[255; 4]);
    }
}
