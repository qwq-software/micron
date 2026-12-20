//! Limit new native subtrees per update. A newer camera query replaces all
//! outstanding work. Never retain off-page nodes or reorder the paint stack.
use super::*;
use std::collections::{HashMap, HashSet};

#[derive(Default)]
struct Mounts {
    page: Option<usize>,
    focus: Option<usize>,
    resident: HashSet<usize>,
    pending: bool,
    last_tick: u64,
    motion: MotionBudget,
    last_batch: Option<std::time::Instant>,
    idle_budget: usize,
    was_moving: bool,
    last_ids: Vec<usize>,
    paint_revision: u64,
    covered: Option<u64>,
    priority_sample: Option<u64>,
    fringe: Vec<usize>,
    topology: Option<u64>,
    generation: Option<u64>,
    hidden: bool,
    seen: HashMap<usize, u64>,
    missing: Vec<usize>,
    exits: Vec<usize>,
    onscreen: usize,
    previewing: bool,
    capacity: usize,
    sparse_samples: u8,
}

// A floor for small views, never an upper limit on dense pages.
const WARM_FLOOR: usize = 2304;

#[derive(PartialEq)]
enum Coverage {
    Visible,
    Fringe,
    Outside,
}

fn coverage([x, y, right, bottom]: [f32; 4], viewport: [f32; 4], prefetch: [f32; 4]) -> Coverage {
    let hits = |r: [f32; 4]| x < r[2] && right > r[0] && y < r[3] && bottom > r[1];
    if hits(viewport) {
        Coverage::Visible
    } else if hits(prefetch) {
        Coverage::Fringe
    } else {
        Coverage::Outside
    }
}

// Measure motion in viewport fractions, not wheel deltas. A fast pinch
// can change both edges without moving its centre. Avoid committing a
// different native tree at every transient position, but never starve it.
#[derive(Default)]
struct MotionBudget {
    previous: Option<[f32; 4]>,
    deferred: bool,
    last: Option<std::time::Instant>,
    batch: usize,
}

impl MotionBudget {
    fn admission(&mut self, rect: [f32; 4], needed: usize) -> usize {
        let seed = self.limit(rect);
        if seed == 0 || needed == 0 {
            self.last = None;
            return seed;
        }
        let now = std::time::Instant::now();
        self.batch = self
            .last
            .replace(now)
            .map_or(seed, |t| tune(self.batch, now - t, 1))
            .min(needed);
        self.batch
    }

    fn limit(&mut self, rect: [f32; 4]) -> usize {
        let Some(old) = self.previous.replace(rect) else {
            return 6;
        };
        let rapid = (0..2).any(|i| {
            let span = (old[i + 2] - old[i]).min(rect[i + 2] - rect[i]);
            (rect[i] - old[i])
                .abs()
                .max((rect[i + 2] - old[i + 2]).abs())
                > span * 0.22
        });
        self.deferred = rapid && !self.deferred;
        if self.deferred {
            0
        } else if rapid {
            2
        } else {
            6
        }
    }
}

// Charge the entire native presentation interval, including layout and
// compositing. Grow with measured throughput, not a fixed layer ceiling.
fn tune(previous: usize, elapsed: std::time::Duration, floor: usize) -> usize {
    match elapsed.as_millis() {
        0..=18 => previous.saturating_add((previous / 4).max(1)),
        19..=22 => previous,
        23..=32 => (previous - previous / 4).max(floor),
        _ => (previous / 2).max(floor),
    }
}

impl Mounts {
    fn idle_limit(&mut self, now: std::time::Instant) -> usize {
        self.idle_budget = self.last_batch.replace(now).map_or(12, |t| {
            tune(self.idle_budget, now.saturating_duration_since(t), 4)
        });
        self.idle_budget
    }

    // Do not flash a cached viewport for a single entering edge or
    // prefetch. Once shown, uncover the live scene in one step.
    fn replace_ids(&mut self, ids: Vec<usize>) {
        self.covered = None;
        if self.last_ids != ids {
            self.last_ids = ids;
            self.paint_revision = self.paint_revision.wrapping_add(1);
        }
    }

    fn fully_loaded(&self, window: u64) -> bool {
        self.covered == Some(window) && !self.pending && self.generation.is_some()
    }

    fn show_preview(&mut self) -> bool {
        self.previewing = self.onscreen > 0 && (self.previewing || self.onscreen >= RUN);
        self.previewing
    }

    // Within a guarded window only the unfinished requests can change
    // priority. Preserve the residency generation and its eviction order.
    fn plan_window(
        &mut self,
        window: u64,
        sample: u64,
        ids: &[usize],
        classify: impl Fn(usize) -> Coverage,
    ) {
        if self.covered != Some(window) || self.generation.is_none() {
            self.plan(sample, ids, classify);
            self.covered = Some(window);
        } else if self.priority_sample != Some(sample) && !self.missing.is_empty() {
            self.fringe.clear();
            self.missing.retain(|&id| {
                if classify(id) == Coverage::Visible {
                    true
                } else {
                    self.fringe.push(id);
                    false
                }
            });
            self.onscreen = self.missing.len();
            self.fringe.append(&mut self.missing);
            std::mem::swap(&mut self.missing, &mut self.fringe);
        }
        self.priority_sample = Some(sample);
    }

    // Plan once per camera sample, never once per batch. A new sample
    // replaces the queue, so stale work cannot catch up after a reversal.
    fn plan(&mut self, generation: u64, ids: &[usize], coverage: impl Fn(usize) -> Coverage) {
        if self.generation == Some(generation) {
            return;
        }
        self.generation = Some(generation);
        self.missing.clear();
        self.exits.clear();
        self.fringe.clear();
        let mut visible = 0;
        for &id in ids {
            let band = coverage(id);
            if band == Coverage::Outside {
                continue;
            }
            visible += usize::from(band == Coverage::Visible);
            if self.resident.contains(&id) {
                self.seen.insert(id, generation);
            } else if band == Coverage::Visible {
                self.missing.push(id);
            } else {
                self.fringe.push(id);
            }
        }
        // A dense viewport may already exceed the normal reserve. Size
        // the return window for a round trip. Do not immediately shrink
        // it when the pan crosses a sparse gutter between components.
        let target = visible.saturating_mul(3).max(WARM_FLOOR);
        if target >= self.capacity {
            self.capacity = target;
            self.sparse_samples = 0;
        } else {
            self.sparse_samples += 1;
            if self.sparse_samples >= 12 {
                self.capacity = target.max(self.capacity * 3 / 4);
                self.sparse_samples = 0;
            }
        }
        self.onscreen = self.missing.len();
        self.missing.append(&mut self.fringe);
        self.missing.reverse();

        // Missing layers are *requests*, not allocations. A wide pinch can
        // ask for the whole page and reverse after admitting just two views.
        // Keep the return viewport until real mounts need the space.
        let pressure = (self.resident.len() + self.missing.len()).saturating_sub(self.capacity);
        if pressure == 0 {
            return;
        }
        self.exits.extend(
            self.last_ids
                .iter()
                .copied()
                .filter(|id| self.seen.get(id) != Some(&generation)),
        );
        // Sort only the candidates we could actually replace. Pop oldest first.
        if pressure < self.exits.len() {
            self.exits
                .select_nth_unstable_by_key(pressure, |id| self.seen.get(id).copied());
            self.exits.truncate(pressure);
        }
        self.exits
            .sort_unstable_by_key(|id| std::cmp::Reverse(self.seen.get(id).copied()));
    }

    fn insert(&mut self, id: usize, rank: impl Fn(usize) -> usize) {
        if self.resident.insert(id) {
            self.paint_revision = self.paint_revision.wrapping_add(1);
            let pos = rank(id);
            let at = self.last_ids.partition_point(|&other| rank(other) < pos);
            self.last_ids.insert(at, id);
        }
    }

    // Keep the paint-order array stable while adding a batch. Each old
    // slice is moved at most once even for a large marquee selection.
    fn merge_fringe(&mut self, rank: impl Fn(usize) -> usize) {
        if self.fringe.is_empty() {
            return;
        }
        let mut end = self.last_ids.len();
        self.fringe.sort_unstable_by_key(|&id| rank(id));
        self.last_ids.resize(end + self.fringe.len(), 0);
        let mut dst = self.last_ids.len();
        for id in self.fringe.drain(..).rev() {
            let key = rank(id);
            if end > 0 && rank(self.last_ids[end - 1]) > key {
                let start = self.last_ids[..end].partition_point(|&old| rank(old) < key);
                dst -= end - start;
                self.last_ids.copy_within(start..end, dst);
                end = start;
            }
            dst -= 1;
            self.last_ids[dst] = id;
        }
        self.paint_revision = self.paint_revision.wrapping_add(1);
    }

    fn pin_requested(&mut self, ids: &[usize], priority: &[usize], rank: impl Fn(usize) -> usize) {
        self.fringe.clear();
        for &id in priority {
            if self.resident.contains(&id) {
                continue;
            }
            let Ok(at) = ids.binary_search_by_key(&rank(id), |&other| rank(other)) else {
                continue;
            };
            if ids[at] == id && self.resident.insert(id) {
                self.fringe.push(id);
            }
        }
        if !self.fringe.is_empty() {
            self.generation = None;
            self.merge_fringe(rank);
        }
    }

    fn advance(&mut self, budget: usize, moving: bool, rank: impl Fn(usize) -> usize) {
        // Never build speculative siblings while panning. Let an idle
        // presentation finish visible work before starting any overscan.
        let count = if self.onscreen > 0 || moving {
            self.onscreen.min(budget)
        } else {
            self.missing.len().min(budget)
        };
        if count >= RUN && self.last_ids.len() >= RUN {
            // Merge a full batch backwards in place. Inserting each object
            // at the front otherwise moves the same resident tail N times.
            self.fringe.clear();
            for id in self.missing.drain(self.missing.len() - count..) {
                if self.resident.insert(id) {
                    self.seen.insert(id, self.generation.unwrap());
                    self.fringe.push(id);
                }
            }
            self.merge_fringe(&rank);
        } else {
            for _ in 0..count {
                let id = self.missing.pop().unwrap();
                self.insert(id, &rank);
                self.seen.insert(id, self.generation.unwrap());
            }
        }
        self.onscreen = self.onscreen.saturating_sub(count);
        let release = if moving {
            budget.saturating_add(2)
        } else if count != 0 {
            (budget / 4).max(1)
        } else {
            budget
        };
        let release = release
            .min(self.resident.len().saturating_sub(self.capacity))
            .min(self.exits.len());
        if release != 0 {
            self.paint_revision = self.paint_revision.wrapping_add(1);
            for _ in 0..release {
                let id = self.exits.pop().unwrap();
                self.resident.remove(&id);
                self.seen.remove(&id);
            }
            self.last_ids.retain(|id| self.resident.contains(id));
        }
        self.pending = !self.missing.is_empty()
            || (self.resident.len() > self.capacity && !self.exits.is_empty());
    }

    fn next(
        &mut self,
        page: usize,
        ids: &[usize],
        budget: usize,
        priority: &[usize], // sorted selected roots and active edit targets
    ) -> Vec<usize> {
        self.generation = None;
        self.sparse_samples = 0;
        self.capacity = WARM_FLOOR;
        self.seen.clear();
        self.missing.clear();
        self.exits.clear();
        self.onscreen = 0;
        self.previewing = false;
        if self.page != Some(page) {
            self.resident.clear();
        }
        self.page = Some(page);
        if budget >= ids.len() {
            self.pending = false;
            self.resident.clear();
            self.resident.extend(ids.iter().copied());
            return ids.to_vec();
        }
        let mut left = budget;
        let mut next = Vec::with_capacity(ids.len().min(self.resident.len() + budget));
        for &id in ids {
            if !self.resident.contains(&id) && priority.binary_search(&id).is_err() {
                if left == 0 {
                    continue;
                }
                left -= 1;
            }
            next.push(id);
        }
        self.pending = next.len() < ids.len();
        self.resident.clear();
        self.resident.extend(next.iter().copied());
        next
    }
}

pub(super) fn scheduled(
    ed: Editor,
    requested: ui::element::Memo<Vec<usize>>,
    scene: ui::element::Memo<SceneView>,
    sample: ui::element::Memo<((f32, f32), f32)>,
    moving: Signal<bool>,
    pulse: Signal<u64>,
    covered: Signal<bool>,
) -> (ui::element::Memo<Vec<usize>>, ui::element::Memo<bool>) {
    let state = ui::element::stored(Mounts::default());
    // Broad phase retains already-mounted neighbours for reversals.
    // Admission uses a narrower window. A zoom that reverses direction
    // should never construct native views just to fill a speculative ring.
    // Scale both dimensions and zoom to preserve the viewport but prefetch
    // only 35 screen pixels. A small page can also have a very dense view.
    let admission = std::cell::Cell::new(camera::Window::default());
    let demand = computed(move || {
        let [_, _, w, h] = ed.canvas_viewport();
        let mut window = admission.get();
        let (center, zoom) = sample.get();
        let rect = window.query(center, zoom * 6., [w * 6., h * 6.]);
        admission.set(window);
        rect
    });
    // Geometry, text and paint edits update the live scene, but leave
    // retained view identities valid. Only a changed hierarchy, stacking
    // order or inherited state requires rebuilding the resident set.
    let topology_revision = std::cell::Cell::new(0u64);
    let topology = computed(move || {
        ed.page_index.with(|_| ());
        ed.ancestor_revision.get();
        let n = topology_revision.get().wrapping_add(1);
        topology_revision.set(n);
        n
    });
    let priority_ids = computed(move || {
        let mut ids = ed.ids();
        ids.extend(ed.editing.get());
        ids.extend(ed.vector.get());
        ids.sort_unstable();
        ids.dedup();
        Rc::<[usize]>::from(ids)
    });
    // A whole subtree occupies a continuous paint interval. Build its
    // membership bits once per drag, not once per layer and pointer event.
    let moving_ids = computed(move || {
        if !ed.layer_dragging.get() {
            return Rc::<[u64]>::from([]);
        }
        let page = ed.page.get();
        ed.page_index.with(|idx| {
            let len = idx.pages.get(&page).map_or(0, Vec::len);
            ed.layers.with(|ls| {
                let spans = ed
                    .ids()
                    .into_iter()
                    .filter(|&i| ls.get(i).is_some_and(|l| !l.locked))
                    .filter_map(|i| idx.span(page, i));
                Rc::from(super::pin_bits(len, spans))
            })
        })
    });
    let revision = std::cell::Cell::new(0u64);
    let window_key = computed(move || {
        priority_ids.with(|_| ());
        moving_ids.with(|_| ());
        topology.get();
        requested.with(|_| ());
        scene.with(|_| ());
        demand.get();
        let key = revision.get().wrapping_add(1);
        revision.set(key);
        key
    });
    let generation = std::cell::Cell::new(0u64);
    let plan_key = computed(move || {
        let window = window_key.get();
        let ((x, y), z) = sample.get();
        let [_, _, w, h] = ed.canvas_viewport();
        let (dx, dy) = (w * 0.5 / z, h * 0.5 / z);
        let version = generation.get().wrapping_add(1);
        generation.set(version);
        (
            window,
            version,
            [x - dx, y - dy, x + dx, y + dy],
            demand.get(),
        )
    });
    let mounted = computed(move || {
        let tick = pulse.get();
        let page = ed.page.get();
        let focus = ed.ui.inspect.focus.get();
        let camera = moving.get();
        // While the GPU has full coverage, retain the previous hit-test views.
        // On release the ordinary path reconciles with the final camera.
        if camera
            && covered.get()
            && state.with(|s| {
                s.page == Some(page) && s.focus == focus && s.topology == Some(topology.get())
            })
        {
            return state.with(|s| {
                s.was_moving = true;
                s.pending = true;
                s.last_batch = None;
                s.last_tick = tick;
                (s.paint_revision, true, tick, true)
            });
        }
        requested.with(|ids| {
            state.with(|s| {
                // A zoomed-in view of a dense page can have few layers.
                // Keep batching across that threshold during the gesture.
                let settling = s.was_moving && !camera;
                let in_flight = camera || settling || s.pending;
                let dense = ed.stacking.with(Vec::len) > 512;
                let bypass = (ids.len() <= 256
                    && s.resident.len() <= 256
                    && !dense)
                    || ed.preview.get()
                    // An open timeline or inspector alone must not flush
                    // the entire native queue. Only live poses need it.
                    || ed.motion.sampling()
                    // Only a live resize needs descendants outside the viewport.
                    // A plain multi-selection pins roots, just like single selection.
                    || ed.multi_preview_active.get();
                // Input only changes the transform and the desired set.
                // Admit new native subtrees on a presentation tick. A pinch
                // that reverses before the tick pays no construction cost.
                let present = tick != s.last_tick;
                s.last_tick = tick;
                let layout = topology.get();
                s.was_moving = camera;
                if !camera {
                    s.motion = MotionBudget::default();
                }
                let hidden = ed.reveal_hidden();
                let drain = (in_flight || dense)
                    && hidden == s.hidden
                    && focus == s.focus
                    && !bypass
                    && s.page == Some(page)
                    && s.topology == Some(layout);
                // Entering or leaving focus must evict unrelated warm views.
                s.focus = focus;
                s.hidden = hidden;
                s.topology = Some(layout);
                // Coalesce both admissions and removals. A fast reversal
                // before the next presentation tick costs no native churn.
                if camera || settling || !drain {
                    s.last_batch = None;
                }
                // The final camera frame may already be rebasing the scene.
                // Begin catch-up on the following presentation, never on top
                // of the gesture flush.
                if drain && (settling || camera && !present) {
                    s.pending = true;
                    return (s.paint_revision, true, tick, s.show_preview());
                }
                let limit = if bypass {
                    ids.len()
                } else if s.page != Some(page) {
                    32
                } else if camera {
                    if !present { 0 } else { 6 }
                } else if drain && present {
                    s.idle_limit(std::time::Instant::now())
                } else if drain {
                    20
                } else {
                    // Also bound the first measured viewport after an empty
                    // canvas, a direct Fit command and edits during warmup.
                    48
                };
                if !bypass {
                    // Stay unsubscribed from the precise camera pose once
                    // every requested layer inside the guard band is ready.
                    if drain && s.fully_loaded(window_key.get()) {
                        return (s.paint_revision, false, tick, false);
                    }
                    let (window, version, viewport, prefetch) = plan_key.get();
                    let priority = priority_ids.get();
                    let moving_mask = moving_ids.get();
                    let filtered = scene.with(|view| {
                        let data = view.data.borrow();
                        ed.page_index.with(|idx| {
                            let rank = idx.paint_rank(page);
                            let classify = |id| {
                                let pos = rank(id);
                                if priority.binary_search(&id).is_ok()
                                    || moving_mask.get(pos / super::RUN).is_some_and(|bits| {
                                        bits & (1u64 << (pos % super::RUN)) != 0
                                    })
                                {
                                    return Coverage::Visible;
                                }
                                data.boxes
                                    .get(pos)
                                    .filter(|v| v.id == id)
                                    .map_or(Coverage::Visible, |v| {
                                        coverage(v.coverage, viewport, prefetch)
                                    })
                            };
                            if drain {
                                // Pin a newly selected offscreen target without
                                // flushing every previously visited neighbourhood.
                                if s.covered != Some(window) || s.generation.is_none() {
                                    s.pin_requested(ids, &priority, &rank);
                                }
                                let limit = if camera {
                                    let n = s.motion.admission(viewport, s.onscreen);
                                    if n == 0 {
                                        s.pending = true;
                                        return None;
                                    }
                                    n
                                } else {
                                    limit
                                };
                                s.plan_window(window, version, ids, classify);
                                if !camera && s.missing.len() < limit {
                                    // A nearly empty queue cannot predict the cost of a full batch.
                                    s.last_batch = None;
                                }
                                s.advance(limit, camera, rank);
                                return None;
                            }
                            Some(
                                ids.iter()
                                    .copied()
                                    .filter(|&id| classify(id) != Coverage::Outside)
                                    .collect::<Vec<_>>(),
                            )
                        })
                    });
                    if let Some(filtered) = filtered {
                        let visible = s.next(page, &filtered, limit, &priority);
                        s.replace_ids(visible);
                        return (s.paint_revision, s.pending, tick, s.pending);
                    }
                    return (s.paint_revision, s.pending, tick, s.show_preview());
                }
                let visible = s.next(page, ids, limit, &[]);
                s.replace_ids(visible);
                (s.paint_revision, s.pending, tick, s.pending)
            })
        })
    });
    // This task belongs to the effect. Replacing a request or unmounting
    // the canvas cancels its timer, including during rapid page switches.
    let next_tick = computed(move || {
        mounted.with(|(_, pending, tick, _)| (*pending || moving.get()).then_some(*tick))
    });
    ui::element::effect(move || {
        if let Some(tick) = next_tick.get() {
            // Transform every sample. Coalesce construction across adjacent
            // samples, then drain the latest request promptly once idle.
            let active = moving.get();
            spawn(async move {
                if active {
                    timer(std::time::Duration::from_millis(72)).await;
                }
                // Backpressure from the display prevents several expensive
                // mount batches from queueing while AppKit is still drawing.
                ui::element::next_frame().await;
                pulse.set(tick.wrapping_add(1));
            });
        }
    });
    (
        {
            let revision = computed(move || mounted.with(|v| v.0));
            computed(move || {
                revision.get();
                state.with(|s| s.last_ids.clone())
            })
        },
        computed(move || mounted.with(|v| v.3)),
    )
}

const RUN: usize = 32;

fn repaint_end(sizes: &[usize], start: usize, budget: usize) -> usize {
    let mut left = budget;
    for (i, &size) in sizes.iter().enumerate().skip(start) {
        if i != start && size > left {
            return i;
        }
        left = left.saturating_sub(size);
    }
    sizes.len()
}

type PaintGroup = (usize, Rc<[usize]>);

// IDs arrive in page order. Compare contiguous ranges before allocating
// groups. A boundary insertion can extend the last group, so check both ends.
fn paint_groups(
    ids: &[usize],
    active: Option<usize>,
    key: impl Fn(usize) -> usize,
    old: &[PaintGroup],
) -> Vec<PaintGroup> {
    let mut out = Vec::with_capacity(old.len());
    let mut prior = old.iter().peekable();
    let mut at = 0;
    while at < ids.len() {
        let k = key(ids[at]);
        while prior.peek().is_some_and(|r| r.0 < k) {
            prior.next();
        }
        if let Some(r) = prior.peek().filter(|r| r.0 == k) {
            let end = at + r.1.len();
            if end <= ids.len()
                && &ids[at..end] == r.1.as_ref()
                && key(ids[end - 1]) == k
                && (end == ids.len() || key(ids[end]) != k)
                && active.is_none_or(|id| !r.1.contains(&id))
            {
                out.push((k, r.1.clone()));
                at = end;
                continue;
            }
        }
        let start = at;
        at += 1;
        while at < ids.len() && key(ids[at]) == k {
            at += 1;
        }
        let slice = &ids[start..at];
        let group: Rc<[usize]> = match active {
            Some(id) if slice.contains(&id) => slice.iter().copied().filter(|v| *v != id).collect(),
            _ => Rc::from(slice),
        };
        if !group.is_empty() {
            out.push((k, group));
        }
    }
    out
}

// Runs are in depth-first page order. If both endpoints belong to
// the same selected top-level subtree, every clip in the run moves too.
pub(super) fn moving_run(ed: Editor, ids: &[usize]) -> bool {
    let (Some(&first), Some(&last)) = (ids.first(), ids.last()) else {
        return false;
    };
    let page = ed.page.get();
    ed.page_index.with(|idx| {
        ed.layers.with(|ls| {
            let mut root = first;
            for _ in 0..ls.len() {
                let Some(layer) = ls.get(root) else {
                    return false;
                };
                if let Some(parent) = layer.parent {
                    root = parent;
                    continue;
                }
                return !layer.locked && ed.contains(root) && idx.contains(page, root, last);
            }
            false
        })
    })
}

// Keep the scene in paint order. Each run owns one transform and paint
// scale so the final sharp redraw never resizes the whole scene at once.
pub(super) fn paint(
    ed: Editor,
    ids: ui::element::Memo<Vec<usize>>,
    editing: ui::element::Memo<Option<usize>>,
) -> AnyElement {
    let previous = ui::element::stored(Vec::<PaintGroup>::new());
    let groups = computed(move || {
        let page = ed.page.get();
        let active = editing.get();
        ids.with(|ids| {
            ed.page_index.with(|idx| {
                let dense = idx.pages.get(&page).is_some_and(|v| v.len() > 512);
                let rank = idx.paint_rank(page);
                previous.with(|old| {
                    let runs = paint_groups(
                        ids,
                        active,
                        |id| if dense { rank(id) / RUN } else { 0 },
                        old,
                    );
                    old.clone_from(&runs);
                    runs
                })
            })
        })
    });
    let moving = ed.camera_active;
    let inputs = objects::signals::Signals::new(ed);
    // A shared progress signal notified every group on every frame.
    // Instead, snapshot live handles once and write only the advancing slice.
    // New groups start at the current scale; disposed handles are skipped.
    let scales = ui::element::stored(HashMap::<usize, Signal<f32>>::new());
    ui::element::effect(move || {
        let target = ed.paint_zoom.get();
        if moving.get() {
            return;
        }
        let mut handles = Vec::new();
        let mut sizes = Vec::new();
        groups.with_untracked(|runs| {
            scales.with(|map| {
                for (key, ids) in runs {
                    if let Some(&scale) = map.get(key)
                        && scale.get_untracked() != target
                    {
                        handles.push(scale);
                        sizes.push(ids.len());
                    }
                }
            })
        });
        if handles.is_empty() {
            return;
        }
        let apply = move |range: std::ops::Range<usize>| {
            batch(|| {
                for scale in &handles[range] {
                    scale.try_set(target);
                }
            })
        };
        if sizes.iter().sum::<usize>() <= RUN {
            apply(0..sizes.len());
            return;
        }
        spawn(async move {
            let mut budget = RUN;
            let mut start = 0;
            ui::element::next_frame().await;
            loop {
                let end = repaint_end(&sizes, start, budget);
                let t = std::time::Instant::now();
                apply(start..end);
                if end == sizes.len() {
                    break;
                }
                ui::element::next_frame().await;
                budget = tune(budget, t.elapsed(), RUN);
                start = end;
            }
        });
    });
    each(
        move || groups.get(),
        |run| run.0,
        move |run, _| {
            let scale = signal(ed.paint_zoom.get_untracked());
            let key = run.with_untracked(|r| r.0);
            scales.with(|map| map.insert(key, scale));
            ui::element::cleanup(move || {
                scales.try_with(|map| {
                    if map.get(&key) == Some(&scale) {
                        map.remove(&key);
                    }
                });
            });
            let inherit =
                computed(move || ed.layer_dragging.get() && run.with(|r| moving_run(ed, &r.1)));
            let delta = computed(move || {
                if inherit.get() {
                    let z = scale.get();
                    ed.drag
                        .with(|d| (gestures::pixels(d.x) * z, gestures::pixels(d.y) * z))
                } else {
                    (0., 0.)
                }
            });
            let local = Editor {
                layer_dragging: computed(move || ed.layer_dragging.get() && !inherit.get()),
                paint_zoom: scale,
                ..ed
            };
            view()
                .absolute()
                .w(px(0.))
                .h(px(0.))
                .pointer_events(PointerEvents::BoxNone)
                .test_id("micron-retained-camera")
                .scale(move || ed.paint_zoom.get() / scale.get())
                .child(
                    view()
                        .absolute()
                        .w(px(0.))
                        .h(px(0.))
                        .pointer_events(PointerEvents::BoxNone)
                        .test_id("micron-retained-camera")
                        .translate_x(move || px(delta.get().0))
                        .translate_y(move || px(delta.get().1))
                        .child(each(
                            move || run.with(|r| r.1.to_vec()),
                            |i| *i,
                            move |id, _| clipped_object(local, id.get_untracked(), inputs),
                        )),
                )
        },
    )
}

#[test]
fn reversals_keep_residents_and_discard_stale_work() {
    let mut s = Mounts::default();
    assert_eq!(s.next(1, &[0, 1, 2, 3], 2, &[3]), [0, 1, 3]);
    assert!(s.pending);
    assert_eq!(s.next(1, &[4, 5, 1, 3], 1, &[]), [4, 1, 3]);
    assert_eq!(s.next(1, &[4, 5, 1, 3], 1, &[]), [4, 5, 1, 3]);
    assert!(!s.pending);
    assert_eq!(s.next(0, &[5, 3, 6], 1, &[]), [5]);
    assert!(s.next(0, &[], 1, &[]).is_empty());
    assert!(s.resident.is_empty());
    assert_eq!(s.next(1, &[7, 8], 2, &[]), [7, 8]);
    assert_eq!(s.next(1, &[7, 8, 9, 10], 0, &[]), [7, 8]);
    assert!(s.pending);
    assert_eq!(s.next(1, &[7, 8], 0, &[]), [7, 8]);
    assert!(!s.pending);
}

#[test]
fn dense_zoom_finishes_in_order_and_preserves_edit_target() {
    let mut s = Mounts::default();
    let ids: Vec<_> = (0..1000).rev().collect();
    for n in 1..=50 {
        let visible = s.next(1, &ids, 20, &[0]);
        assert_eq!(visible.last(), Some(&0));
        assert_eq!(visible.len(), (n * 20 + 1).min(1000));
        assert_eq!(s.pending, n != 50);
        if !s.pending {
            assert_eq!(visible, ids);
        }
    }
}

#[test]
fn camera_reversal_keeps_warm_views_in_paint_order_until_page_change() {
    let mut s = Mounts::default();
    let rank = |i| 20 - i;
    s.last_ids = s.next(0, &[10, 8, 6, 4, 2], 5, &[]);
    s.plan(1, &[9, 8, 3], |_| Coverage::Visible);
    s.advance(2, true, rank);
    assert_eq!(s.last_ids, [10, 9, 8, 6, 4, 3, 2]);
    s.plan(2, &[8, 6, 4], |_| Coverage::Visible);
    assert!(s.missing.is_empty());
    s.advance(12, false, rank);
    assert!(!s.pending);
    assert_eq!(s.next(1, &[1], 12, &[]), [1]);
    assert_eq!(s.resident.len(), 1);
}

#[test]
fn sparse_multi_selection_pins_targets_across_camera_batches() {
    let mut s = Mounts::default();
    let ids: Vec<_> = (0..1024).rev().collect();
    let selected = [12, 401, 990];
    assert_eq!(s.next(0, &ids, 2, &selected), [1023, 1022, 990, 401, 12]);
    assert_eq!(s.next(0, &ids, 0, &selected), [1023, 1022, 990, 401, 12]);
    assert!(s.pending);
}

#[test]
fn idle_batches_back_off_after_a_slow_present_and_recover() {
    use std::time::{Duration, Instant};
    let mut s = Mounts::default();
    let mut t = Instant::now();
    assert_eq!(s.idle_limit(t), 12);
    t += Duration::from_millis(45);
    assert_eq!(s.idle_limit(t), 6);
    for _ in 0..12 {
        t += Duration::from_millis(16);
        s.idle_limit(t);
    }
    let fast = s.idle_budget;
    assert!(fast > 48);
    t += Duration::from_millis(50);
    assert_eq!(s.idle_limit(t), fast / 2);
}

#[test]
fn motion_stops_at_budget_and_recovers_in_paint_order() {
    let mut s = Mounts::default();
    s.last_ids = s.next(0, &[12, 4], 2, &[]);
    let rank = |id| 20 - id;
    s.plan(1, &[15, 14, 12, 10, 5, 1], |id| {
        if id == 14 {
            Coverage::Outside
        } else {
            Coverage::Visible
        }
    });
    s.advance(2, true, rank);
    assert_eq!(s.last_ids, [15, 12, 10, 4]);
    s.plan(2, &[18, 12, 4, 2], |_| Coverage::Visible);
    s.advance(2, true, rank);
    assert_eq!(s.last_ids, [18, 15, 12, 10, 4, 2]);
    assert_eq!(s.resident.len(), 6);
    assert!(!s.pending);
    assert_eq!(s.next(0, &[18, 12, 4, 2], 2, &[]), [18, 12, 4, 2]);
    assert!(!s.pending);
}

#[test]
fn sharpening_batches_count_objects_instead_of_runs() {
    assert_eq!(repaint_end(&[1, 8, 3, 20], 0, RUN), 4);
    let sizes = [32, 32, 1, 31, 7];
    assert_eq!(repaint_end(&sizes, 0, RUN), 1);
    assert_eq!(repaint_end(&sizes, 1, RUN * 2), 4);
    assert_eq!(repaint_end(&sizes, 4, RUN), 5);
}

#[test]
fn screen_before_prefetch_and_no_replanning_between_presentations() {
    let mut s = Mounts::default();
    s.plan(1, &[0, 1, 2, 3], |id| match id {
        0 => Coverage::Fringe,
        1 => Coverage::Outside,
        _ => Coverage::Visible,
    });
    s.advance(1, true, |id| id);
    assert_eq!(s.last_ids, [2]);
    s.plan(1, &[0, 1, 2, 3], |_| {
        panic!("replanned an unchanged sample")
    });
    s.advance(6, true, |id| id);
    assert_eq!(s.last_ids, [2, 3]);
    assert!(s.pending);
    s.advance(12, false, |id| id);
    assert_eq!(s.last_ids, [0, 2, 3]);
    assert!(!s.pending);
}

#[test]
fn warm_budget_evicts_oldest_and_never_discards_current_content() {
    let mut s = Mounts::default();
    let ids = (0..WARM_FLOOR).collect::<Vec<_>>();
    s.plan(1, &ids, |_| Coverage::Fringe);
    s.advance(WARM_FLOOR, false, |id| id);
    s.plan(2, &[0], |_| Coverage::Visible);
    s.advance(8, false, |id| id);
    s.plan(3, &[WARM_FLOOR], |_| Coverage::Visible);
    for _ in 0..WARM_FLOOR {
        s.advance(24, false, |id| id);
        if !s.pending {
            break;
        }
    }
    assert!(!s.pending);
    assert!(s.resident.contains(&0));
    assert!(s.resident.contains(&WARM_FLOOR));
    assert_eq!(s.resident.len(), WARM_FLOOR);
    assert_eq!(s.last_ids.len(), s.seen.len());
    s.next(0, &[], 0, &[]);
    assert!(s.seen.is_empty());
    assert!(s.generation.is_none());
}

#[test]
fn transient_zoom_only_replaces_real_admissions() {
    let mut s = Mounts::default();
    let home = (0..WARM_FLOOR - 4).collect::<Vec<_>>();
    let far = (WARM_FLOOR..WARM_FLOOR * 4).collect::<Vec<_>>();
    s.plan(1, &home, |_| Coverage::Visible);
    s.advance(WARM_FLOOR, false, |i| i);
    s.plan(2, &far, |_| Coverage::Visible);
    s.advance(2, true, |i| i);
    s.plan(3, &home, |_| Coverage::Visible);
    assert!(s.missing.is_empty());
    s.advance(12, false, |i| i);
    assert!(!s.pending);
    assert_eq!(s.resident.len(), home.len() + 2);
    s.insert(WARM_FLOOR - 1, |i| i);
    assert!(s.last_ids.windows(2).all(|p| p[0] < p[1]));
}

#[test]
fn fast_motion_never_starves_and_resumes_at_full_budget() {
    let mut m = MotionBudget::default();
    let a = [0., 0., 100., 100.];
    let b = [-100., -100., 200., 200.];
    assert_eq!(m.limit(a), 6);
    assert_eq!(m.limit(b), 0);
    assert_eq!(m.limit(a), 2);
    assert_eq!(m.limit(a), 6);
}

#[test]
fn small_edge_loads_do_not_replace_the_viewport() {
    let mut s = Mounts {
        onscreen: 3,
        ..Default::default()
    };
    assert!(!s.show_preview());
    s.onscreen = 128;
    assert!(s.show_preview());
    s.onscreen = 2;
    assert!(s.show_preview());
    s.onscreen = 0;
    assert!(!s.show_preview());
}

#[test]
fn dense_viewports_survive_a_round_trip_then_release_excess_capacity() {
    let mut s = Mounts::default();
    let ids = (0..9600).collect::<Vec<_>>();
    for (t, range) in [(1, 0..4800), (2, 4800..9600), (3, 0..4800)] {
        s.plan(t, &ids[range], |_| Coverage::Visible);
        if t == 3 {
            assert!(s.missing.is_empty());
        }
        s.advance(4800, false, |id| id);
    }
    for i in 4..100 {
        s.plan(i, &ids[..1], |_| Coverage::Visible);
        s.advance(32, false, |id| id);
    }
    while s.pending {
        s.advance(32, false, |id| id);
    }
    assert_eq!(s.resident.len(), WARM_FLOOR);
    assert!(s.resident.contains(&0));
}

#[test]
fn covered_window_only_reuses_complete_plans_and_unchanged_paint_order() {
    let mut s = Mounts::default();
    s.plan(1, &[0, 1], |_| Coverage::Visible);
    s.covered = Some(5);
    s.advance(1, false, |i| i);
    assert!(!s.fully_loaded(5));
    s.advance(1, false, |i| i);
    assert!(s.fully_loaded(5));
    assert!(!s.fully_loaded(6));
    let revision = s.paint_revision;
    s.advance(1, false, |i| i);
    assert_eq!(s.paint_revision, revision);
    s.replace_ids(vec![1, 0]);
    assert_ne!(s.paint_revision, revision);
    assert!(!s.fully_loaded(5));
}

#[test]
fn warm_pan_reclassifies_only_outstanding_layers_and_keeps_paint_order() {
    let mut s = Mounts::default();
    let ids: Vec<_> = (0..8000).collect();
    s.plan_window(1, 1, &ids, |id| {
        if id % 100 == 0 {
            Coverage::Fringe
        } else {
            Coverage::Visible
        }
    });
    s.advance(ids.len(), false, |id| id);
    let visits = std::cell::Cell::new(0);
    s.plan_window(1, 2, &ids, |id| {
        visits.set(visits.get() + 1);
        if id % 200 == 0 {
            Coverage::Visible
        } else {
            Coverage::Fringe
        }
    });
    assert_eq!(visits.get(), 80);
    assert_eq!(s.onscreen, 40);
    s.advance(80, true, |id| id);
    assert!(s.resident.contains(&200) && !s.resident.contains(&100));
    s.plan_window(1, 2, &ids, |_| panic!("same sample"));
    s.advance(80, false, |id| id);
    assert_eq!(s.last_ids, ids);
    assert!(s.fully_loaded(1));
}

#[test]
fn untouched_paint_groups_survive_insertions_and_text_editing() {
    let key = |id| id / 32;
    let old = paint_groups(&[0, 1, 32, 64, 65], None, key, &[]);
    let groups = paint_groups(&[0, 1, 32, 33, 64, 65], None, key, &old);
    assert!(Rc::ptr_eq(&old[0].1, &groups[0].1));
    assert!(Rc::ptr_eq(&old[2].1, &groups[2].1));
    assert_eq!(&*groups[1].1, &[32, 33]);
    let editing = paint_groups(&[0, 1, 32, 33, 64, 65], Some(33), key, &groups);
    assert_eq!(&*editing[1].1, &[32]);
    let restored = paint_groups(&[0, 1, 32, 33, 64, 65], None, key, &editing);
    assert_eq!(restored, groups);
}

#[cfg(test)]
fn exercise_mode_switch(ed: Editor, requested: Vec<usize>) {
    let count = requested.len();
    let requested = computed(move || requested.clone());
    let sample = computed(move || (ed.camera.get(), ed.zoom_factor()));
    let pulse = signal(0u64);
    let (mounted, _) = scheduled(
        ed,
        requested,
        ed.scene,
        sample,
        ed.camera_active,
        pulse,
        signal(false),
    );
    let first = mounted.with(Vec::len);
    assert!(first > 0 && first <= 32);
    for mode in [3, 1, 2, 0, 1, 3] {
        let t = std::time::Instant::now();
        toolbar::mode(ed, mode);
        let n = mounted.with(Vec::len);
        eprintln!(
            "MODE {mode} requested={count} before={first} after={n} {:?}",
            t.elapsed()
        );
        assert_eq!(n, first, "mode switch drained the native render queue");
    }
    pulse.set(1);
    assert!(mounted.with(Vec::len) > first);
}

#[test]
fn switching_modes_preserves_the_dense_admission_queue() {
    let runtime = ui::element::Runtime::default();
    let _guard = runtime.enter();
    let (owner, ()) = ui::element::create_root(move || {
        let ed = Editor::new(None);
        ed.canvas_rect.set([0., 0., 2048., 1040.]);
        ed.layers.set(vec![Layer::new("tile", 0); 2048]);
        ed.order.set((0..2048).collect());
        ed.select(vec![]);
        exercise_mode_switch(ed, (0..2048).collect());
    });
    owner.dispose();
}

#[test]
#[ignore = "Set MICRON_TILE_FIG to replay the densest page at 9%"]
fn fig_mode_switch() {
    let Ok(path) = std::env::var("MICRON_TILE_FIG") else {
        return;
    };
    let doc = micron_fig::import(&std::fs::read(path).unwrap()).unwrap();
    let runtime = ui::element::Runtime::default();
    let _guard = runtime.enter();
    let (owner, ()) = ui::element::create_root(move || {
        let ed = Editor::new(None);
        ed.restore(doc);
        let page = ed
            .page_index
            .with(|idx| *idx.pages.iter().max_by_key(|(_, ids)| ids.len()).unwrap().0);
        ed.switch(page);
        ed.select(vec![]);
        ed.canvas_rect.set([0., 0., 2048., 1040.]);
        ed.set_magnification(0.09);
        let ids = ed.scene.with(|view| {
            let s = view.data.borrow();
            let mut xs = s
                .boxes
                .iter()
                .filter(|b| b.visible)
                .map(|b| b.bounds.x)
                .collect::<Vec<_>>();
            let mut ys = s
                .boxes
                .iter()
                .filter(|b| b.visible)
                .map(|b| b.bounds.y)
                .collect::<Vec<_>>();
            xs.sort_unstable();
            ys.sort_unstable();
            let center = (xs[xs.len() / 2] as f32, ys[ys.len() / 2] as f32);
            ed.camera.set(center);
            let rect = camera::Window::default().query(center, 0.09, [2048., 1040.]);
            in_view(&s.boxes, &s.index, rect, &[], false, false)
        });
        assert!(ids.len() > 512);
        exercise_mode_switch(ed, ids);
    });
    owner.dispose();
}

#[test]
fn local_edits_retain_return_views_until_structure_changes() {
    let runtime = ui::element::Runtime::default();
    let _guard = runtime.enter();
    let (owner, ()) = ui::element::create_root(|| {
        let ed = Editor::new(None);
        ed.canvas_rect.set([0., 0., 1024., 768.]);
        ed.layers.set(vec![Layer::new("item", 0); 1024]);
        ed.order.set((0..1024).collect());
        ed.select(vec![]);
        let range = signal((0usize, 16usize));
        let requested = computed(move || {
            let (a, b) = range.get();
            (a..b).collect::<Vec<_>>()
        });
        let sample = computed(move || ((0., 0.), 1.));
        let pulse = signal(0u64);
        let (mounted, _) = scheduled(
            ed,
            requested,
            ed.scene,
            sample,
            ed.camera_active,
            pulse,
            signal(false),
        );
        assert_eq!(mounted.get(), (0..16).collect::<Vec<_>>());
        range.set((16, 32));
        assert_eq!(mounted.with(Vec::len), 32);
        ed.layers.update(|ls| {
            ls[17].x += 1;
            ls[17].fill ^= 1;
        });
        range.set((32, 48));
        assert_eq!(mounted.get(), (0..48).collect::<Vec<_>>());
        range.set((0, 16));
        assert_eq!(mounted.with(Vec::len), 48);
        ed.layers.update(|ls| ls[17].visible = false);
        assert_eq!(mounted.get(), (0..16).collect::<Vec<_>>());
        ed.order.update(|ids| ids.swap(0, 1));
        assert!(!mounted.get().contains(&17));
    });
    owner.dispose();
}

#[test]
fn large_selection_merges_once_and_ignores_unrequested_targets() {
    let mut mounts = Mounts::default();
    let order: Vec<_> = (0..8192).rev().collect();
    let rank = |id: usize| 8192usize.saturating_sub(id);
    let warm: Vec<_> = order.iter().copied().step_by(2).collect();
    mounts.last_ids = mounts.next(0, &warm, warm.len(), &[]);
    let mut priority: Vec<_> = (0..8192).step_by(2).collect();
    priority.extend([8192, 8193]);
    mounts.pin_requested(&order, &priority, rank);
    assert_eq!(mounts.paint_revision, 1);
    assert_eq!(mounts.last_ids, order);
    mounts.generation = Some(42);
    mounts.pin_requested(&order, &priority, rank);
    assert_eq!(mounts.generation, Some(42));
    assert_eq!(mounts.paint_revision, 1);
}
