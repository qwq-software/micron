pub use crate::document::Layer;
pub use crate::document::TOOLS;
use crate::*;
use commands::Document;
pub(crate) mod find;
mod objects;
pub(crate) mod sheets;
use objects::clipped_object;
mod scene;
pub use crate::document::Background;
pub use scene::canvas;

pub(crate) type BranchPreview = (usize, std::collections::HashMap<usize, Layer>);
type Hierarchy = ui::element::Memo<Vec<(usize, Option<usize>)>>;
type Viewport = ((f32, f32), f32, Vec<usize>);

#[derive(Clone, Copy, PartialEq)]
struct CameraPose {
    page: usize,
    center: (f32, f32),
    zoom: f32,
}

#[derive(Clone, Copy)]
struct CameraFrame {
    source: CameraPose,
    target: CameraPose,
}

#[derive(Clone, Copy)]
pub struct Editor {
    owner: ui::element::Owner,
    pub project_open: Signal<bool>,
    pub control: Signal<bool>,

    pub control_status: Signal<&'static str>,
    pub ui: interaction::State,
    pub layers: Signal<Vec<Layer>>,
    pub selected: Signal<Option<usize>>,
    pub page: Signal<usize>,
    pub pages: Signal<Vec<String>>,
    pub order: Signal<Vec<usize>>,
    pub(crate) set_defaults: ui::element::Memo<std::collections::HashMap<usize, usize>>,
    pub(crate) hierarchy: Hierarchy,
    ancestor_revision: ui::element::Memo<u64>,
    pub(crate) changes: ui::element::Memo<micron_document::document::MutationImpact>,
    pub(crate) page_index: ui::element::Memo<tree::PageIndex>,
    scene: ui::element::Memo<scene::SceneView>,
    pub stacking: ui::element::Memo<Vec<usize>>,
    images: ui::element::Stored<media::ImageCache>,
    pub(crate) dragging: ui::element::Memo<bool>,
    // Paint may inherit the translation from the retained scene. Pointer
    // handlers and selection overlays still observe the actual drag.
    pub(crate) layer_dragging: ui::element::Memo<bool>,
    pub unclipped: ui::element::Memo<Option<usize>>,
    pub others: Signal<Vec<usize>>,
    pub selection_index: ui::element::Memo<std::collections::HashSet<usize>>,
    pub past: Signal<Vec<Document>>,
    pub future: Signal<Vec<Document>>,
    pub(crate) clipboard_origins: Signal<commands::placement::Origins>,
    pub clipboard: Signal<Vec<(usize, Layer)>>,
    pub properties_clipboard: Signal<Option<Layer>>,
    pub views: Signal<std::collections::HashMap<usize, Viewport>>,
    pub renaming: Signal<Option<usize>>,
    pub(crate) path_preview: Signal<Option<(usize, micron_vector::Operation)>>,
    pub vector: Signal<Option<usize>>,
    pub width_selection: Signal<Vec<u16>>,
    pub(crate) replacement_source: Signal<String>,
    pub(crate) font_library: Signal<properties::font_panel::Library>,
    pub vertices: Signal<Vec<usize>>,
    pub mirror: Signal<std::collections::BTreeMap<(usize, usize), micron_vector::Mirror>>,
    pub vector_tool: Signal<usize>,
    pub drag: Signal<gestures::Drag>,
    pub paint_preview_active: ui::element::Memo<bool>,
    pub paint_preview: Signal<Option<paint::Preview>>,
    pub shape_preview: Signal<Option<(usize, Layer)>>,
    pub multi_preview_active: ui::element::Memo<bool>,
    pub multi_preview: Signal<Option<(commands::Bounds, commands::Bounds)>>,
    pub(crate) branch_preview: Signal<Option<BranchPreview>>,
    pub(crate) preview_root: ui::element::Memo<Option<usize>>,
    pub resize_preview: Signal<Option<(usize, commands::Bounds)>>,
    pub backgrounds: Signal<Vec<Background>>,
    pub embedded_fonts: Signal<Vec<std::sync::Arc<Vec<u8>>>>,
    pub fig_source: Signal<Option<std::sync::Arc<[u8]>>>,
    pub archive_id: Signal<u64>,
    pub title: Signal<String>,
    pub naming: Signal<bool>,
    pub panels: split::Panels,
    pub minimized: Signal<bool>,
    pub expanded: Signal<bool>,
    pub(crate) find: find::Search,
    pub layer_search: Signal<bool>,
    pub layer_replace: Signal<bool>,
    pub tab: Signal<usize>,
    pub format: Signal<usize>,
    pub export_added: Signal<u64>,
    pub export_suffix: Signal<String>,
    pub export_outline: Signal<bool>,
    pub export_ids: Signal<bool>,
    pub export_profile: Signal<export::Profile>,
    pub pixelated: Signal<bool>,
    pub include_overlaps: Signal<bool>,
    pub scale: Signal<usize>,
    pub statuses: Signal<Vec<document::DevelopmentStatus>>,
    pub collections: Signal<Vec<String>>,
    pub var_collection: Signal<Option<String>>,
    pub var_group: Signal<Option<String>>,
    pub vars: Signal<Vec<variables::Variable>>,
    pub reply_to: Signal<Option<usize>>,
    pub cursor: Signal<(f32, f32)>,
    pub editing: Signal<Option<usize>>,
    pub page_target: Signal<usize>,

    pub import_generation: Signal<u64>,
    pub import_phase: Signal<&'static str>,
    pub import_pulse: Signal<f32>,
    pub workspace_path: Signal<Option<std::path::PathBuf>>,
    pub recovery: Signal<Option<std::path::PathBuf>>,
    pub open_layers: Signal<Vec<usize>>,
    pub page_rename: Signal<Option<usize>>,
    pub draft: Signal<Option<commands::Bounds>>,
    pub canvas_rect: Signal<[f32; 4]>,
    pub slide_scroll: Signal<prototype::SlideScroll>,
    pub marquee: Signal<Option<std::collections::HashSet<usize>>>,
    pub tool: Signal<usize>,
    // A completed gesture can activate Move without changing the palette.
    pub tool_choices: Signal<[Option<usize>; 7]>,
    last_frame: Signal<Option<(u64, i32, i32)>>,
    pub pressure: Signal<Vec<f32>>,
    pub presets: Signal<Vec<drawing::Brush>>,
    pub brushes: [Signal<drawing::Brush>; 3],
    pub path: Signal<Vec<(i32, i32)>>,
    pub pen_tangents: Signal<Vec<(i32, i32)>>,
    pub zoom: ui::element::Memo<i32>,
    magnification: Signal<f32>,
    // Geometry scale for retained scene nodes. Input and overlays always use magnification.
    pub(super) paint_zoom: Signal<f32>,
    camera_frame: ui::element::Stored<Option<CameraFrame>>,
    camera_active: Signal<bool>,
    camera_deadline: ui::element::Stored<std::time::Instant>,
    pub camera: Signal<(f32, f32)>,

    pub catalog: catalog::Catalog,
    pub settings: settings::Settings,
    pub epoch: Signal<u64>,
    pub plan: Signal<serde_json::Value>,
    pub preview: Signal<bool>,
    pub(crate) parent_samples: ui::element::Memo<std::collections::HashMap<usize, motion::Key>>,
    pub motion: motion::State,
    pub options: options::Options,
    pub(crate) selection_paint: Signal<(u32, i32)>,
    pub popup: Signal<&'static str>,
    pub notice: Signal<(u64, &'static str)>,
}
impl Editor {
    // Menu entries unmount on press. File requests and their replies must outlive
    // the popup, but should still be cancelled when this editor session ends.
    pub fn spawn(self, task: impl std::future::Future<Output = ()> + 'static) {
        self.owner.run(|| {
            spawn(task);
        });
    }

    pub fn new(start: Option<Startup>) -> Self {
        let (doc, catalog) = match start {
            Some(make) => {
                let (mut doc, data) = make();
                // Allocate identities before reactive inspectors subscribe to the document.
                project::archive::prepare(&mut doc);
                crate::fonts::activate(&doc.embedded_fonts);
                (doc, Some(data))
            }
            None => (Document::blank(), None),
        };
        let camera = doc
            .selection
            .last()
            .map(|&i| {
                let l = &doc.layers[i];
                ((l.x + l.w / 2) as f32, (l.y + l.h / 2) as f32)
            })
            .unwrap_or_default();
        let others = signal(Vec::<usize>::new());
        let magnification = signal(1.0_f32);
        let layer_search = signal(false);
        let layers = signal(doc.layers);
        let order = signal(doc.order);
        let page = signal(doc.page);
        let selected = signal(doc.selection.last().copied());
        let paint_preview = signal(None);
        let multi_preview = signal(None);
        let branch_preview = signal(None::<BranchPreview>);
        let drag = signal(gestures::Drag::default());
        let dragging = computed(move || drag.with(|d| d.x != 0 || d.y != 0));
        let tracker = ui::element::stored(micron_document::document::IndexTracker::default());
        let tick = std::cell::Cell::new(0u64);
        let order_stamp = computed(move || {
            order.with(|_| ());
            tick.set(tick.get().wrapping_add(1));
            tick.get()
        });
        let changes = computed(move || {
            let stamp = order_stamp.get();
            layers
                .with(|ls| order.with_untracked(|ids| tracker.with(|t| t.changes(ls, ids, stamp))))
        });
        let revisions = computed(move || changes.with(|c| c.revisions));
        let [tree_revision, paint_revision, variants_revision] =
            [0, 1, 2].map(|i| computed(move || revisions.get()[i]));
        let schema = computed(move || changes.with(|m| m.variant_schema_revision));
        let groups = computed(move || {
            schema.get();
            layers
                .with_untracked(|ls| order.with_untracked(|ids| variants::variant_groups(ls, ids)))
        });
        let hierarchy = computed(move || {
            tree_revision.get();
            layers.with_untracked(|ls| ls.iter().map(|l| (l.page, l.parent)).collect::<Vec<_>>())
        });
        let paint_ranks = computed(move || {
            paint_revision.get();
            layers.with_untracked(|ls| tree::paint_ranks(ls))
        });
        let page_index = computed(move || {
            hierarchy.with(|parents| {
                order.with(|o| paint_ranks.with(|ranks| tree::index_pages(parents, o, ranks)))
            })
        });
        let stacking = computed(move || {
            page_index.with(|idx| idx.pages.get(&page.get()).cloned().unwrap_or_default())
        });
        let unclipped = computed(move || {
            if !dragging.get() || !others.with(Vec::is_empty) {
                return None;
            }
            let i = selected.get()?;
            layers.with(|ls| {
                let l = ls.get(i)?;
                (!l.locked && l.master_part.is_none() && !l.parent.is_some_and(|p| ls[p].is_group))
                    .then_some(i)
            })
        });
        let motion = motion::State::new();
        Self {
            owner: ui::element::Owner::current(),
            project_open: signal(start.is_some()),
            control: signal(true),

            control_status: signal("Connecting…"),
            ui: interaction::State::new(),
            layers,
            selected,
            page,
            dragging,
            layer_dragging: dragging,
            unclipped,
            hierarchy,
            ancestor_revision: computed(move || changes.with(|m| m.ancestor_revision)),
            changes,
            page_index,
            scene: scene::page_scene(page, changes, page_index, layers),
            stacking,
            set_defaults: computed(move || {
                variants_revision.get();
                layers.with_untracked(|ls| {
                    groups.with(|sets| variants::defaults_for_groups(ls, sets))
                })
            }),
            images: ui::element::stored(media::ImageCache::default()),
            pages: signal(doc.pages),
            order,
            others,
            selection_index: computed(move || others.with(|ids| ids.iter().copied().collect())),
            past: signal(vec![]),
            future: signal(vec![]),
            clipboard: signal(vec![]),
            clipboard_origins: signal(Default::default()),
            properties_clipboard: signal(None),
            views: signal(Default::default()),
            renaming: signal(None),
            path_preview: signal(None),
            vector: signal(None),
            width_selection: signal(vec![]),
            replacement_source: signal(String::new()),
            font_library: signal(properties::font_panel::Library::load()),
            vertices: signal(vec![]),
            mirror: signal(Default::default()),
            vector_tool: signal(0),
            drag,
            paint_preview,
            paint_preview_active: computed(move || paint_preview.with(Option::is_some)),
            shape_preview: signal(None),
            multi_preview,
            multi_preview_active: computed(move || multi_preview.with(Option::is_some)),
            branch_preview,
            preview_root: computed(move || branch_preview.with(|p| p.as_ref().map(|v| v.0))),
            resize_preview: signal(None),
            statuses: signal(doc.statuses),
            collections: signal(doc.collections),
            var_collection: signal(None),
            var_group: signal(None),
            backgrounds: signal(doc.backgrounds),
            embedded_fonts: signal(doc.embedded_fonts),
            fig_source: signal(doc.fig_source.clone()),
            archive_id: signal(doc.archive_id),
            title: signal(doc.title),
            naming: signal(false),
            panels: split::Panels::new(),
            minimized: signal(false),
            expanded: signal(true),
            layer_search,
            find: find::Search::new(layer_search, page, layers, order),
            layer_replace: signal(false),
            tab: signal(0),
            format: signal(0),
            export_added: signal(0),
            export_suffix: signal(String::new()),
            export_outline: signal(false),
            export_ids: signal(false),
            export_profile: signal(export::Profile::File),
            pixelated: signal(false),
            include_overlaps: signal(false),
            scale: signal(1),
            vars: signal(doc.variables),
            reply_to: signal(None),
            cursor: signal((0., 0.)),
            editing: signal(None),
            page_target: signal(0),

            import_generation: signal(0),
            import_phase: signal("Loading…"),
            import_pulse: signal(0.),
            workspace_path: signal(None),
            recovery: signal(None),
            open_layers: signal(vec![]),
            page_rename: signal(None),
            draft: signal(None),
            marquee: signal(None),
            canvas_rect: signal([0.; 4]),
            slide_scroll: signal(Default::default()),
            tool: signal(0),
            tool_choices: signal([None; 7]),
            last_frame: signal(None),
            pressure: signal(vec![]),
            presets: signal(drawing::library()),
            brushes: drawing::BRUSH_DEFAULTS.map(signal),
            path: signal(vec![]),
            pen_tangents: signal(vec![]),
            zoom: computed(move || (magnification.get() * 100.).round() as i32),
            magnification,
            paint_zoom: signal(1.),
            camera_frame: ui::element::stored(None),
            camera_active: signal(false),
            camera_deadline: ui::element::stored(std::time::Instant::now()),
            camera: signal(camera),

            catalog: catalog::Catalog::new(catalog),
            settings: settings::Settings::new(),
            epoch: signal(0),
            plan: signal(serde_json::Value::Null),
            preview: signal(false),
            motion,
            parent_samples: motion::parent_samples(layers, motion, page),
            options: options::Options::new(),
            selection_paint: signal((0, 100)),
            popup: signal(""),
            notice: signal((0, "")),
        }
    }
    pub(crate) fn selection_preview(self, i: usize) -> bool {
        self.marquee.with(|hits| {
            hits.as_ref()
                .map_or_else(|| self.contains(i), |ids| ids.contains(&i))
        })
    }
    // Membership is fixed for the gesture. Only members subscribe to samples.
    pub(crate) fn branch_layer(self, i: usize) -> Option<Layer> {
        self.preview_root.get()?;
        if !self
            .branch_preview
            .with_untracked(|p| p.as_ref().is_some_and(|(_, map)| map.contains_key(&i)))
        {
            return None;
        }
        self.branch_preview.with(|p| p.as_ref()?.1.get(&i).cloned())
    }

    // A pointer sample is paint state, never a source for copy, save or undo.
    pub fn display_layer(self, i: usize) -> Layer {
        if let Some(layer) = self.branch_layer(i) {
            return layer;
        }
        if (self.selected.get() == Some(i) || self.vector.get() == Some(i))
            && let Some(layer) = self.shape_preview.with(|draft| {
                draft
                    .as_ref()
                    .filter(|(id, _)| *id == i)
                    .map(|(_, l)| l.clone())
            })
        {
            return layer;
        }
        self.get(i)
    }

    // Only the active object observes the transient bounds. Keep fractional
    // origins and untouched dimensions identical to the committed geometry.
    pub fn display_axis(self, i: usize, axis: usize) -> f64 {
        if let Some(layer) = self.branch_layer(i) {
            return layer.exact(axis);
        }
        let preview = if self.selected.get() == Some(i) || self.vector.get() == Some(i) {
            if let Some(value) = self.shape_preview.with(|draft| {
                draft
                    .as_ref()
                    .filter(|(id, _)| *id == i)
                    .map(|(_, l)| l.exact(axis))
            }) {
                return value;
            }
            self.resize_preview.get().filter(|(id, _)| *id == i)
        } else {
            None
        };
        self.layers.with(|ls| {
            let Some(l) = ls.get(i) else { return 0. };
            if self.multi_preview_active.get()
                && !self.others.with(Vec::is_empty)
                && self.moves_with_selection(i)
                && !l.locked
                && let Some((from, to)) = self.multi_preview.get()
            {
                return gestures::transformed(l, from, to, axis);
            }
            if let Some((_, b)) = preview {
                let n = [b.x, b.y, b.w, b.h][axis];
                let old = [l.x, l.y, l.w, l.h][axis];
                if n != old {
                    return if axis < 2 {
                        l.exact(axis) + f64::from(n - old)
                    } else {
                        f64::from(n)
                    };
                }
            }
            l.exact(axis)
        })
    }
    pub fn get(self, i: usize) -> Layer {
        self.layers
            .with(|ls| ls.get(i).cloned().unwrap_or_else(|| Layer::new("", 0)))
    }
    pub fn edit(self, i: usize, f: impl FnOnce(&mut Layer)) {
        if self.layers.with(|ls| ls.get(i).is_none_or(|l| l.locked)) {
            return;
        }
        let before = self.get(i);
        let mut after = before.clone();
        after.override_fields(f);
        if before == after {
            return;
        }
        batch(|| {
            self.checkpoint();
            self.motion.stop();
            self.layers.update(|ls| ls[i] = after);
            self.sync_component(i, &before);
            let after = self.get(i);
            self.shift_precise(
                i,
                after.exact(0) - before.exact(0),
                after.exact(1) - before.exact(1),
            );
            // Moving a standalone top-level object translates its descendants
            // above. No parent allocation, constraint or text metric changed.
            if before.parent.is_none()
                && !before.component
                && !before.instance
                && (before.x, before.y) != (after.x, after.y)
            {
                let mut translated = before.clone();
                translated.x = after.x;
                translated.y = after.y;
                if translated == after {
                    return;
                }
            }
            if before.style != after.style
                || before.content != after.content
                || before.font_size != after.font_size
                || before.visible != after.visible
                || before.bold != after.bold
                || (before.x, before.y, before.w, before.h, before.gap)
                    != (after.x, after.y, after.w, after.h, after.gap)
            {
                let previous = (i, before.exact(2), before.exact(3));
                if before.kind == 1
                    && after.kind == 1
                    && before.parent == after.parent
                    && before.page == after.page
                    && before.style.keys == after.style.keys
                    && before.bindings == after.bindings
                    && !before.component
                    && !before.instance
                    && (before.exact(2) != after.exact(2)
                        || before.exact(3) != after.exact(3)
                        || before.gap != after.gap
                        || before.style.padding_edges() != after.style.padding_edges())
                {
                    self.relayout_local(i, Some(previous))
                } else {
                    self.relayout_many([previous])
                }
            }
        });
    }
    pub(crate) fn bitmap_source(self, bitmap: &media::Bitmap) -> ImageSrc {
        self.images.with(|cache| cache.source(bitmap))
    }
    pub fn focus(self, i: usize) {
        self.select(vec![i]);
        self.center_layer(i);
    }
    pub(crate) fn center_layer(self, i: usize) {
        if let Some(center) = self.layers.with(|ls| {
            ls.get(i)
                .map(|l| ((l.x + l.w / 2) as f32, (l.y + l.h / 2) as f32))
        }) {
            self.camera.set(center);
        }
    }
    pub fn fit_selection(self) {
        self.fit(false)
    }
    pub fn notify(self, message: &'static str) {
        let serial = self.notice.get_untracked().0.wrapping_add(1);
        self.notice.set((serial, message));
        self.spawn(async move {
            timer(std::time::Duration::from_secs(4)).await;
            if self.notice.get_untracked().0 == serial {
                self.notice.set((serial, ""));
            }
        });
    }
    pub fn dismiss_popup(self) {
        self.ui.versions.close();
        self.popup.set(if self.project_open.get() {
            ""
        } else {
            "Projects"
        });
    }
    pub fn present(self) {
        self.present_from(self.selected.get())
    }
    pub fn present_from(self, selected: Option<usize>) {
        if self.preview.get() || self.popup.get() == "Projects" {
            return;
        }
        let Some(first) = motion::start_frame(self, selected) else {
            self.notify("No visible layers");
            return;
        };
        batch(|| {
            self.motion.saved_selection.set(self.ids());
            self.motion
                .saved
                .set((self.camera.get(), self.zoom_factor()));
            self.popup.set("");
            self.preview.set(true);
            self.motion.origin.set(Some(first));
            motion::restart(self, first);
        });
    }
    pub fn zoom_factor(self) -> f32 {
        self.magnification.get()
    }
    pub fn set_magnification(self, z: f32) {
        if z.is_finite() {
            self.camera_frame.with(|f| *f = None);
            let z = z.clamp(0.01, 64.);
            batch(|| {
                self.magnification.set(z);
                self.paint_zoom.set(z);
            })
        }
    }
    pub fn set_zoom(self, percent: i32) {
        self.set_magnification(percent as f32 / 100.)
    }
    fn current_pose(self) -> CameraPose {
        CameraPose {
            page: self.page.get_untracked(),
            center: self.camera.get_untracked(),
            zoom: self.magnification.get_untracked(),
        }
    }

    // Compose every input in document coordinates, including changes of
    // zoom focus between wheel events. Publish only the final pose per frame.
    pub(crate) fn gesture_pose(self) -> ((f32, f32), f32) {
        let now = self.current_pose();
        let pose = self
            .camera_frame
            .with(|f| f.filter(|v| v.source == now).map_or(now, |v| v.target));
        (pose.center, pose.zoom)
    }

    fn present_pose(self, target: CameraPose) {
        batch(|| {
            if self.camera.get_untracked() != target.center {
                self.camera.set(target.center);
            }
            if self.magnification.get_untracked() != target.zoom {
                self.magnification.set(target.zoom);
            }
        });
    }

    pub(crate) fn flush_camera(self) {
        if let Some(frame) = self.camera_frame.with(Option::take)
            && frame.source == self.current_pose()
        {
            self.present_pose(frame.target);
        }
    }

    pub(crate) fn move_camera(self, center: (f32, f32), zoom: f32) {
        let source = self.current_pose();
        let target = CameraPose {
            center,
            zoom,
            ..source
        };
        let immediate = !self.camera_active.get_untracked()
            || self.stacking.with_untracked(Vec::len) <= 512
            || self.editing.get_untracked().is_some()
            || self.preview.get_untracked();
        if immediate {
            self.camera_frame.with(|f| *f = None);
            batch(|| {
                self.camera_gesture();
                self.present_pose(target);
            });
            return;
        }
        self.camera_gesture();
        if self
            .camera_frame
            .with(|f| f.replace(CameraFrame { source, target }).is_none())
        {
            self.spawn(async move {
                ui::element::next_frame().await;
                self.flush_camera();
            });
        }
    }

    fn zoom_at(self, x: f32, y: f32, factor: f32) {
        let (center, old) = self.gesture_pose();
        // An inverse pinch can land a few ULPs away from the retained
        // scale. Avoid laying out the entire scene for that rounding error.
        let base = self.paint_zoom.get_untracked();
        let mut z = (old * factor).clamp(0.01, 64.);
        if (z - base).abs() <= base * 8. * f32::EPSILON {
            z = base;
        }
        if z == old || !z.is_finite() {
            return;
        }
        let [left, top, w, h] = self.canvas_viewport();
        let focus = (x - left - w * 0.5, y - top - h * 0.5);
        let cam = anchored(center, focus, old, z);
        // Do not rebase thousands of paths mid-gesture.
        self.move_camera(cam, z);
    }
    pub(crate) fn camera_gesture(self) {
        // One task per gesture, even on high-frequency trackpads. Read the
        // current scale on completion so a fit/page change cannot be undone.
        use std::time::{Duration, Instant};
        // The deadline is bookkeeping, not a reactive dependency. Only
        // entering/leaving a gesture should invalidate the scene scheduler.
        let delay = if self.stacking.with_untracked(Vec::len) > 512 {
            190
        } else {
            110
        };
        self.camera_deadline
            .with(|d| *d = Instant::now() + Duration::from_millis(delay));
        if !self.camera_active.get_untracked() {
            self.camera_active.set(true);
            self.spawn(async move {
                loop {
                    let wait = self
                        .camera_deadline
                        .with(|d| d.saturating_duration_since(Instant::now()));
                    if wait.is_zero() {
                        batch(|| {
                            self.flush_camera();
                            self.camera_active.set(false);
                            let z = self.magnification.get_untracked();
                            let base = self.paint_zoom.get_untracked();
                            let dense = self.stacking.with_untracked(|v| v.len() > 512);
                            let target = retained_zoom(
                                base,
                                z,
                                dense && self.editing.get_untracked().is_none(),
                            );
                            if base != target {
                                self.paint_zoom.set(target);
                            }
                        });
                        break;
                    }
                    timer(wait).await;
                }
            });
        }
    }
    pub fn add(self, l: Layer) {
        self.add_with(l, |_| {});
    }
    // Attach prepared component parts inside the same validated undo transaction.
    pub(crate) fn add_with(self, l: Layer, attach: impl FnOnce(usize)) -> bool {
        let parent = self.parent_for(&l);
        self.add_to(l, parent, attach)
    }
    fn add_to(self, mut l: Layer, parent: Option<usize>, attach: impl FnOnce(usize)) -> bool {
        l.archive_id = project::archive::fresh();
        l.parent = parent.filter(|&p| {
            l.source
                .is_none_or(|src| src != p && !self.ancestors_match(p, |a, _| a == src))
        });
        if l.kind == document::SLICE_KIND {
            l.style.absolute = true;
        }
        if let Some(p) = l.parent {
            l.style.rank = self
                .children_of(p)
                .iter()
                .map(|&j| self.get(j).style.rank)
                .max()
                .unwrap_or(0)
                .saturating_add(1);
        }
        let capture = if matches!(l.kind, 1 | 5)
            && !l.component
            && !l.instance
            && !l.is_group
            && l.angle == 0
            && self.tool.get() == l.kind
        {
            self.enclosed_siblings(&l, None)
        } else {
            Vec::new()
        };
        let len = self.layers.with(Vec::len);
        let Some(i) = self
            .order
            .with(|order| document::insertion_slots(len, order, 1))
            .and_then(|ids| ids.first().copied())
        else {
            self.notify("Too many layers");
            return false;
        };
        if let Err(reason) = self.layer_transaction(self.snapshot(), || {
            self.layers.update(|ls| {
                for j in capture {
                    ls[j].parent = Some(i);
                }
                if i == len { ls.push(l) } else { ls[i] = l }
            });
            self.order.update(|o| o.push(i));
            self.select(vec![i]);
            attach(i);
        }) {
            self.notify(reason);
            return false;
        }
        if self.tool.get() == 1 {
            let added = self.get(i);
            if added.kind == 1 && added.parent.is_none_or(|p| self.get(p).kind == 5) {
                self.last_frame
                    .set(Some((self.archive_id.get(), added.w, added.h)));
            }
        }
        self.tool.set(0);
        true
    }
    pub(crate) fn next_layer_name(self, base: &str) -> String {
        self.stacking.with(|order| {
            self.layers.with(|layers| {
                commands::names::next_for(base, order.iter().map(|&i| layers[i].name.as_str()))
            })
        })
    }
    // Keep the note editable and portable as a frame and text in one undo step.
    fn sticky_note(self, x: f32, y: f32, bounds: Option<commands::Bounds>) {
        let page = self.page.get();
        let mut note = Layer::new(&self.next_layer_name(tr("Sticky note")), page);
        note.kind = 1;
        note.fill = drawing::NOTE_FILL;
        note.filled = true;
        note.clip = true;
        (note.x, note.y, note.w, note.h) = bounds
            .map_or((x.round() as i32, y.round() as i32, 200, 200), |b| {
                (b.x, b.y, b.w.max(48), b.h.max(48))
            });
        note.parent = self.parent_for(&note);
        let mut body = Layer::new("Text", page);
        body.kind = 4;
        body.fill = INK;
        body.content = tr("Sticky note").into();
        (body.x, body.y, body.w, body.h) = (note.x + 12, note.y + 12, note.w - 24, note.h - 24);
        let len = self.layers.with(Vec::len);
        let Some(ids) = self.order.with(|o| document::insertion_slots(len, o, 2)) else {
            self.notify("Too many layers");
            return;
        };
        body.parent = Some(ids[0]);
        if let Err(reason) = self.layer_transaction(self.snapshot(), || {
            self.layers.update(|layers| {
                for (i, mut layer) in ids.iter().copied().zip([note, body]) {
                    layer.archive_id = project::archive::fresh();
                    if i == layers.len() {
                        layers.push(layer)
                    } else {
                        layers[i] = layer
                    }
                }
            });
            self.order.update(|o| o.extend_from_slice(&ids));
            self.select(vec![ids[1]]);
        }) {
            self.notify(reason);
            return;
        }
        self.tool.set(0);
        self.editing.set(Some(ids[1]));
    }
    pub fn draw(self, x: f32, y: f32, bounds: Option<commands::Bounds>) {
        let tool = self.tool.get();
        if matches!(tool, toolbar::CODE | toolbar::SPEC) {
            sheets::create(self, tool == toolbar::CODE, x, y, bounds);
            return;
        }
        if tool == toolbar::COPY_COLORS {
            return;
        }
        if tool == toolbar::STICKY {
            self.sticky_note(x, y, bounds);
            return;
        }
        if matches!(tool, 0 | 6 | 8 | 19) {
            self.select(vec![]);
            return;
        }
        // Toolbar actions and persisted layer kinds use different indices.
        let tool = if tool == toolbar::SLICE {
            document::SLICE_KIND
        } else {
            tool
        };
        let page = self.page.get();
        let name = self.next_layer_name(TOOLS[tool]);
        let mut l = drawing::new_layer(tool, &name, page);
        l.x = x.round() as i32;
        l.y = y.round() as i32;
        if tool == 1
            && bounds.is_none()
            && !self
                .frame_at(l.x, l.y)
                .is_some_and(|p| self.get(p).kind == 1)
            && let Some((id, w, h)) = self.last_frame.get()
            && id == self.archive_id.get()
        {
            l.w = w;
            l.h = h;
        }
        if let Some(b) = bounds {
            l.x = b.x;
            l.y = b.y;
            l.style.sizing = Default::default();
            l.w = b.w;
            l.h = b.h;
        }
        drawing::default_polygon(&mut l);
        if tool == 1 {
            // A click near the edge may create a child extending beyond its frame.
            let parent = if bounds.is_none() {
                self.frame_at(l.x, l.y)
            } else {
                self.parent_for(&l)
            };
            l.filled = !parent.is_some_and(|p| self.get(p).kind == 1);
            self.add_to(l, parent, |_| {});
        } else {
            self.add(l);
        }
        if tool == 4 && self.tool.get() == 0 {
            self.editing.set(self.selected.get())
        }
    }
}
fn anchored(cam: (f32, f32), focus: (f32, f32), old: f32, new: f32) -> (f32, f32) {
    let change = old.recip() - new.recip();
    (cam.0 + focus.0 * change, cam.1 + focus.1 * change)
}
#[test]
fn zoom_keeps_pointer_world_position() {
    let p = (-171.25, 345.75);
    let cam = (124., -85.);
    let new = anchored(cam, p, 0.25, 16.);
    assert_eq!(
        (new.0 + p.0 / 16., new.1 + p.1 / 16.),
        (cam.0 + p.0 / 0.25, cam.1 + p.1 / 0.25)
    );
}

pub(crate) trait BackgroundView {
    fn on_white(self) -> u32;
}
impl BackgroundView for Background {
    fn on_white(self) -> u32 {
        if !self.visible {
            return PAPER;
        }
        let a = self.opacity.min(100) as u32;
        [0, 8, 16]
            .into_iter()
            .map(|shift| ((((self.color >> shift) & 255) * a + 255 * (100 - a)) / 100) << shift)
            .sum()
    }
}
impl Editor {
    pub fn background(self) -> Background {
        self.backgrounds
            .with(|v| v.get(self.page.get()).cloned().unwrap_or_default())
    }
    pub fn set_background(self, change: impl FnOnce(&mut Background)) {
        let mut b = self.background();
        change(&mut b);
        if b != self.background() {
            self.checkpoint();
            self.backgrounds.update(|v| v[self.page.get()] = b)
        }
    }
    pub fn export_background(self) -> Option<Background> {
        let b = self.background();
        (self.selected.get().is_none() && b.visible && b.export).then_some(b)
    }
}

// Reuse a resolution band rather than re-rasterizing every layer after
// each small wheel step. Camera coordinates and live editing stay exact.
fn retained_zoom(base: f32, z: f32, dense: bool) -> f32 {
    if !dense {
        return z;
    }
    let min_ratio = if base <= 1. { 0.375 } else { 0.5 };
    if (min_ratio..=1.).contains(&(z / base)) {
        return base;
    }
    // Round up to a quarter octave, bounded to avoid oversized backings.
    if z > 2. {
        return z;
    }
    ((z.log2() * 4.).ceil() * 0.25).exp2().max(z)
}

#[test]
fn wheel_steps_reuse_resolution_without_rounding_the_live_camera() {
    let mut base = 1.;
    let mut changes = 0;
    for z in [1.01, 1.05, 1.1, 1.15, 1.09, 1., 0.95, 1.15] {
        let next = retained_zoom(base, z, true);
        assert!(next >= z && next <= 1.2);
        changes += usize::from(next != base);
        base = next;
        assert_eq!(retained_zoom(base, z, false), z);
    }
    assert_eq!(changes, 1);
    assert_eq!(retained_zoom(1., 64., true), 64.);
}
