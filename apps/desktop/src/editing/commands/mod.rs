mod frames;
pub(crate) mod names;
mod order;
pub(crate) mod repeat;
mod selection;
mod shortcuts;
use crate::*;
mod appearance;

pub use crate::document::Document;
mod arrangement;
pub(crate) use arrangement::SmartSpacing;
pub use micron_document::resize::Bounds;
impl Editor {
    pub fn ids(self) -> Vec<usize> {
        let mut ids = self.others.get();
        ids.extend(self.selected.get());
        ids
    }
    pub fn contains(self, i: usize) -> bool {
        self.selected.get() == Some(i) || self.selection_index.with(|v| v.contains(&i))
    }
    pub fn select(self, mut ids: Vec<usize>) {
        if let Some(root) = self.ui.inspect.focus.get()
            && ids
                .iter()
                .any(|&id| id != root && !self.ancestors_match(id, |p, _| p == root))
        {
            self.ui.inspect.focus.set(None);
        }
        if paint::is_picker(self.popup.get()) && ids != self.ids() {
            self.popup.set("");
            self.paint_preview.set(None);
        }
        self.ui.inspect.running.set(None);
        if self.multi_preview.get().is_some() {
            self.ui.cancelled.set(true);
            self.multi_preview.set(None);
        }
        self.ui.repeat.set(None);
        self.ui.smart_marks.set(vec![]);
        self.ui.spacing_input.set(None);
        self.end_vector();
        self.motion.strip.clear();
        if self.ui.crop.get().is_some() {
            self.finish_crop(false)
        }
        batch(|| {
            self.ui.range.set(None);
            self.selected.set(ids.pop());
            self.others.set(ids);
            self.renaming.set(None);
        });
    }
    pub fn pick(self, i: usize, shift: bool) {
        let mut ids = if shift { self.ids() } else { vec![] };
        if ids.contains(&i) {
            ids.retain(|&j| j != i)
        } else {
            ids.push(i)
        }
        self.select(ids);
    }
    pub fn page_ids(self) -> Vec<usize> {
        self.stacking.get()
    }
    pub fn switch(self, page: usize) {
        if page == self.page.get() {
            return;
        }
        self.finish_crop(false);
        self.ui.inspect.focus.set(None);
        let old = self.page.get();
        let state = (self.camera.get(), self.zoom_factor(), self.ids());
        self.views.update(|v| {
            v.insert(old, state);
        });
        let (pos, z, ids) =
            self.views
                .with(|v| v.get(&page).cloned())
                .unwrap_or(((0., 0.), 1., vec![]));
        batch(|| {
            motion::reset_time(self);

            self.motion.stop();
            self.page.set(page);
            self.camera.set(pos);
            self.set_magnification(z);
            let mut ids = ids;
            if !ids.is_empty() {
                self.page_index
                    .with(|index| ids.retain(|&id| !index.branch(page, id).is_empty()));
            }
            self.select(ids);
            self.choose(0);
        });
    }
    pub fn snapshot(self) -> Document {
        Document {
            embedded_fonts: self.embedded_fonts.get(),
            fig_source: self.fig_source.get(),
            archive_id: self.archive_id.get(),
            version: project::VERSION,
            backgrounds: self.backgrounds.get(),
            title: self.title.get(),
            statuses: self.statuses.get(),
            collections: self.collections.get(),
            variables: self.vars.get(),
            layers: self.layers.get(),
            order: self.order.get(),
            selection: self.ids(),
            page: self.page.get(),
            pages: self.pages.get(),
        }
    }
    // Layer operations must finish layout before validation. Keep the existing
    // undo/redo stacks untouched until the complete change has been accepted.
    pub(crate) fn layer_transaction(
        self,
        before: Document,
        change: impl FnOnce(),
    ) -> Result<(), &'static str> {
        let mut result = Ok(());
        batch(|| {
            let clipboard = self.clipboard.get();
            change();
            self.relayout(None);
            let after = self.snapshot();
            if let Err(reason) = document::validate(&after) {
                self.layers.set(before.layers);
                self.order.set(before.order);
                self.statuses.set(before.statuses);
                self.collections.set(before.collections);
                self.vars.set(before.variables);
                self.backgrounds.set(before.backgrounds);
                self.clipboard.set(clipboard);
                self.select(before.selection);
                result = Err(reason);
            } else if before != after {
                self.record_before(before);
            }
        });
        result
    }
    pub fn checkpoint(self) {
        self.record_before(self.snapshot())
    }
    fn record_before(self, doc: Document) {
        self.ui.nudge.set(None);
        self.past.update(|v| {
            if v.last() != Some(&doc) {
                if v.len() >= 80 {
                    v.remove(0);
                }
                v.push(doc)
            }
        });
        self.future.set(Vec::new());
    }
    pub fn finish_resize(self, cancel: bool) {
        self.shape_preview.set(None);
        self.resize_preview.set(None);
        self.branch_preview.set(None);
        self.multi_preview.set(None);
        self.drag.set(Default::default());
        let mut original = None;
        self.ui.resizing.update(|value| original = value.take());
        if let Some(doc) = original {
            if cancel {
                self.ui.cancelled.set(true);
                self.layers.set(doc.layers);
                self.order.set(doc.order);
                self.backgrounds.set(doc.backgrounds);
            } else if self.layers.with(|ls| ls != &doc.layers) {
                self.record_before(doc);
            }
        }
    }
    pub fn restore(self, doc: Document) {
        self.shape_preview.set(None);
        self.resize_preview.set(None);
        self.branch_preview.set(None);
        self.multi_preview.set(None);
        self.end_vector();
        self.ui.range.set(None);
        self.ui.adjusting.set(None);
        self.ui.repeat.set(None);
        self.ui.nudge.set(None);
        self.ui.crop.set(None);
        self.ui.trail.set(vec![]);
        self.motion.stop();
        batch(|| {
            self.switch(doc.page);
            if self.pages.get() != doc.pages {
                self.views.update(|v| v.clear());
            }
            self.backgrounds.set(doc.backgrounds);
            motion::clamp_time(self);
            if !self.embedded_fonts.with(|current| {
                current.len() == doc.embedded_fonts.len()
                    && current
                        .iter()
                        .zip(&doc.embedded_fonts)
                        .all(|(a, b)| std::sync::Arc::ptr_eq(a, b))
            }) {
                crate::fonts::activate(&doc.embedded_fonts);
                self.embedded_fonts.set(doc.embedded_fonts);
            }
            self.fig_source.set(doc.fig_source);
            self.archive_id.set(doc.archive_id);
            self.title.set(doc.title);
            self.statuses.set(doc.statuses);
            self.collections.set(doc.collections);
            self.vars.set(doc.variables);
            self.pages.set(doc.pages);
            self.layers.set(doc.layers);
            self.order.set(doc.order);
            self.select(doc.selection);
            self.popup.set("");
            self.choose(0);
        });
    }
    pub fn history(self, redo: bool) {
        let (from, to) = if redo {
            (self.future, self.past)
        } else {
            (self.past, self.future)
        };
        let mut next = None;
        from.update(|v| next = v.pop());
        if let Some(mut doc) = next {
            let current = self.snapshot();
            // Local IDs may have been allocated by the first save after this checkpoint.
            if doc.archive_id == 0 {
                doc.archive_id = current.archive_id;
            }
            for (old, now) in doc.layers.iter_mut().zip(&current.layers) {
                if old.archive_id == 0 && now.archive_id != 0 {
                    old.archive_id = now.archive_id;
                }
            }
            if doc.pages == current.pages {
                for (old, now) in doc.backgrounds.iter_mut().zip(&current.backgrounds) {
                    if old.archive_id == 0 {
                        old.archive_id = now.archive_id;
                    }
                }
            }
            self.settings.chat.sync_history(&current, &doc, redo);
            to.update(|v| v.push(current));
            self.restore(doc)
        }
    }
    pub fn bounds(self, ids: &[usize]) -> Option<Bounds> {
        self.layers.with(|ls| {
            let mut layers = ids.iter().filter_map(|&i| ls.get(i));
            let first = layers.next()?;
            let (mut x, mut y, mut right, mut bottom) =
                (first.x, first.y, first.x + first.w, first.y + first.h);
            for l in layers {
                x = x.min(l.x);
                y = y.min(l.y);
                right = right.max(l.x + l.w);
                bottom = bottom.max(l.y + l.h)
            }
            Some(Bounds {
                x,
                y,
                w: right - x,
                h: bottom - y,
            })
        })
    }
    pub fn mutate(self, f: impl Fn(&mut Layer)) {
        let ids = self.ids();
        if ids.is_empty() {
            return;
        }
        self.checkpoint();
        self.modify_layers(ids, f)
    }
    pub(crate) fn selected_text_bold(self) -> bool {
        self.layers.with(|layers| {
            let ids = self.ids();
            let mut text = ids
                .into_iter()
                .filter_map(|i| layers.get(i))
                .filter(|l| l.kind == 4 && !l.locked);
            text.next().is_some_and(|l| l.weight() >= 600) && text.all(|l| l.weight() >= 600)
        })
    }

    pub(crate) fn toggle_text_bold(self) {
        let weight = if self.selected_text_bold() { 400 } else { 700 };
        self.edit_matching(
            |l| l.kind == 4 && l.weight() != weight,
            |l| l.set_weight(weight),
        );
    }

    // A no-op must not discard redo or create instance overrides.
    pub(crate) fn edit_matching(
        self,
        changes: impl Fn(&Layer) -> bool,
        apply: impl Fn(&mut Layer),
    ) {
        let ids = self.layers.with_untracked(|ls| {
            self.ids()
                .into_iter()
                .filter(|&i| ls.get(i).is_some_and(|l| !l.locked && changes(l)))
                .collect::<Vec<_>>()
        });
        if !ids.is_empty() {
            self.checkpoint();
            self.modify_layers(ids, apply);
        }
    }
    pub fn modify_layers(self, ids: Vec<usize>, f: impl Fn(&mut Layer)) {
        self.modify_indexed(ids, |_, l| f(l))
    }
    pub(crate) fn modify_indexed(self, ids: Vec<usize>, f: impl Fn(usize, &mut Layer)) {
        self.modify_with_sources(ids, None, f);
    }

    // Resizing preserves source links. Only materialize old layers that
    // actually feed instances instead of cloning every nested decoration.
    pub(crate) fn resize_selection_layers(self, ids: Vec<usize>, f: impl Fn(usize, &mut Layer)) {
        let linked = self.layers.with(|ls| {
            ls.iter()
                .filter_map(|l| l.master_part.or(l.source))
                .collect::<std::collections::HashSet<_>>()
        });
        self.modify_with_sources(ids, Some(&linked), f);
    }

    fn modify_with_sources(
        self,
        ids: Vec<usize>,
        linked: Option<&std::collections::HashSet<usize>>,
        f: impl Fn(usize, &mut Layer),
    ) {
        let (previous, sources) = self.layers.with(|ls| {
            let mut previous = Vec::with_capacity(ids.len());
            let mut sources = Vec::new();
            for &i in &ids {
                let l = &ls[i];
                previous.push((i, l.exact(2), l.exact(3)));
                if (l.component && !l.instance || l.parent.is_some())
                    && linked.is_none_or(|set| set.contains(&i))
                {
                    sources.push((i, l.clone()));
                }
            }
            (previous, sources)
        });
        self.layers.update(|ls| {
            for i in ids {
                if !ls[i].locked {
                    ls[i].override_fields(|l| f(i, l))
                }
            }
            library::propagate_many(ls, sources.iter().map(|(i, l)| (*i, l)));
        });
        self.relayout_many(previous);
    }
    pub fn translate_precise(self, dx: f64, dy: f64, save: bool) -> Result<(), &'static str> {
        if dx != 0. || dy != 0. {
            let moving = self.movable_selection();
            if moving.is_empty() {
                return Ok(());
            }
            if self.motion.recording() {
                self.record_pose(moving, save, |l| l.translate_precise(dx, dy));
                return Ok(());
            }
            let regroup = moving
                .iter()
                .any(|&i| self.ancestors_match(i, |_, p| p.is_group));
            let ids = self.branch_of(moving);
            if !self.layers.with(|ls| {
                ids.iter()
                    .all(|&i| placement::can_translate(&ls[i], [dx, dy]))
            }) {
                return Err("Position outside document limits");
            }
            self.motion.stop();
            if save {
                self.checkpoint()
            }
            self.layers.update(|ls| {
                for i in ids {
                    placement::translate(&mut ls[i], [dx, dy]);
                }
            });
            if regroup {
                self.relayout(None)
            }
        }
        Ok(())
    }
    pub fn remove(self) {
        if self.edit_marked(false) {
            return;
        }
        let ids = self.editable_branch();
        if ids.is_empty() {
            return;
        }
        if let Err(reason) = self.layer_transaction(self.snapshot(), || {
            self.delete_branch(ids);
            self.select(vec![]);
        }) {
            self.notify(reason)
        }
    }
    pub fn delete_branch(self, ids: Vec<usize>) {
        let mut removed: std::collections::HashSet<_> = ids.into_iter().collect();
        self.layers.with(|ls| {
            self.order.with(|order| {
                for &j in order {
                    if ls[j].master_part.is_some_and(|s| removed.contains(&s)) {
                        removed.insert(j);
                    }
                }
            })
        });
        let descendants = self.branch_of(removed.iter().copied().collect());
        removed.extend(descendants);
        self.remove_layers(&removed, None)
    }
    fn remove_layers(
        self,
        removed: &std::collections::HashSet<usize>,
        deleted_page: Option<usize>,
    ) {
        self.order.update(|o| o.retain(|i| !removed.contains(i)));
        // A later allocation may reuse a vacant slot. Never keep a clipboard
        // reference to a deleted external object, or a stale parent on a tombstone.
        self.clipboard.update(|items| {
            let copied: std::collections::HashSet<_> = items.iter().map(|(i, _)| *i).collect();
            for (_, l) in items {
                let l = &mut **l;
                for field in [
                    &mut l.parent,
                    &mut l.source,
                    &mut l.master_part,
                    &mut l.target,
                ] {
                    if field.is_some_and(|j| removed.contains(&j) && !copied.contains(&j)) {
                        *field = None
                    }
                }
            }
        });
        self.layers.update(|layers| {
            let archived: std::collections::HashSet<_> = removed
                .iter()
                .filter_map(|&i| layers.get(i).map(|l| l.archive_id))
                .filter(|id| *id != 0)
                .collect();
            for (id, l) in layers.iter_mut().enumerate() {
                l.style.preferred_swaps.retain(|id| !archived.contains(id));
                if removed.contains(&id) {
                    l.parent = None;
                    l.source = None;
                    l.master_part = None;
                    l.target = None;
                }
                if let Some(page) = deleted_page {
                    // Inactive slots keep stable IDs until compaction. They must
                    // still have a valid page, even when removing the last one.
                    if l.page == page {
                        l.page = 0
                    } else if l.page > page {
                        l.page -= 1
                    }
                }
                if l.master_part.is_some_and(|id| removed.contains(&id)) {
                    l.master_part = None;
                    if l.source.is_none() {
                        l.overrides.clear()
                    }
                }
                if l.source.is_some_and(|id| removed.contains(&id)) {
                    l.source = None;
                    l.instance = false;
                    l.component = false;
                    l.overrides.clear();
                }
                if l.target.is_some_and(|id| removed.contains(&id)) {
                    l.interaction = None;
                    l.target = None;
                }
            }
        })
    }
    pub fn move_page(self, from: usize, to: usize) {
        if from == to {
            return;
        }
        self.checkpoint();
        let map = |i| {
            if i == from {
                to
            } else if from < i && i <= to {
                i - 1
            } else if to <= i && i < from {
                i + 1
            } else {
                i
            }
        };
        batch(|| {
            self.pages.update(|v| {
                let value = v.remove(from);
                v.insert(to, value)
            });
            self.backgrounds.update(|v| {
                let value = v.remove(from);
                v.insert(to, value)
            });
            self.layers.update(|ls| {
                for l in ls {
                    l.page = map(l.page)
                }
            });
            self.views.update(|v| {
                *v = std::mem::take(v)
                    .into_iter()
                    .map(|(i, x)| (map(i), x))
                    .collect()
            });
            self.page.set(map(self.page.get()));
        });
    }
    pub fn duplicate_page(self, old: usize) {
        let page = self.pages.with(Vec::len);
        if old >= page || page >= 500 {
            self.notify("Page limit reached");
            return;
        }
        let base = self.layers.with(Vec::len);
        let ids: Vec<_> = self
            .order
            .get()
            .into_iter()
            .filter(|&j| self.get(j).page == old)
            .collect();
        let Some(slots) = self
            .order
            .with(|o| document::insertion_slots(base, o, ids.len()))
        else {
            self.notify("Too many layers");
            return;
        };
        self.checkpoint();
        let mapping: std::collections::HashMap<_, _> =
            ids.iter().copied().zip(slots.iter().copied()).collect();
        let identities: std::collections::HashMap<_, _> = ids
            .iter()
            .filter_map(|&i| {
                let id = self.get(i).archive_id;
                (id != 0).then(|| (id, project::archive::fresh()))
            })
            .collect();
        let copies = ids
            .iter()
            .map(|&i| {
                let mut l = self.get(i);
                l.archive_id = identities
                    .get(&l.archive_id)
                    .copied()
                    .unwrap_or_else(project::archive::fresh);
                for id in &mut l.style.preferred_swaps {
                    if let Some(new) = identities.get(id) {
                        *id = *new;
                    }
                }
                l.page = page;
                l.parent = l.parent.and_then(|p| mapping.get(&p).copied());
                l.source = l.source.map(|j| mapping.get(&j).copied().unwrap_or(j));
                l.master_part = l.master_part.map(|j| mapping.get(&j).copied().unwrap_or(j));
                l.target = l.target.and_then(|j| mapping.get(&j).copied());
                l
            })
            .collect::<Vec<_>>();
        let selection = self
            .ids()
            .into_iter()
            .filter_map(|j| mapping.get(&j).copied())
            .collect();
        let state = if old == self.page.get() {
            (self.camera.get(), self.zoom_factor(), selection)
        } else {
            self.views.with(|v| {
                v.get(&old)
                    .map(|s| (s.0, s.1, vec![]))
                    .unwrap_or(((0., 0.), 1., vec![]))
            })
        };
        self.views.update(|v| {
            v.insert(page, state);
        });
        let mut bg = self.backgrounds.with(|v| v[old].clone());
        bg.archive_id = 0;
        self.backgrounds.update(|v| v.push(bg));
        self.pages.update(|v| {
            let mut names = names::Names::collect(v.iter().map(String::as_str));
            v.push(names.next(&v[old]));
        });
        self.layers.update(|v| {
            for (&i, l) in slots.iter().zip(copies) {
                if i < base { v[i] = l } else { v.push(l) }
            }
        });
        self.order.update(|o| o.extend(slots));
        self.switch(page);
    }
    pub fn delete_page(self, page: usize) {
        if self
            .pages
            .with(|pages| pages.len() < 2 || page >= pages.len())
        {
            return;
        }
        self.checkpoint();
        let active = self.page.get();
        let removed = self.layers.with(|ls| {
            ls.iter()
                .enumerate()
                .filter_map(|(id, l)| (l.page == page).then_some(id))
                .collect()
        });
        self.remove_layers(&removed, Some(page));
        self.backgrounds.update(|v| {
            v.remove(page);
        });
        self.pages.update(|v| {
            v.remove(page);
        });
        self.views.update(|v| {
            *v = std::mem::take(v)
                .into_iter()
                .filter(|(j, _)| *j != page)
                .map(|(j, s)| (j - usize::from(j > page), s))
                .collect()
        });
        if active != page {
            self.page.set(active - usize::from(active > page));
            return;
        }
        self.page.set(page.min(self.pages.with(Vec::len) - 1));
        self.select(vec![]);
        self.choose(0);
        self.camera.set((0., 0.));
        self.set_zoom(100);
        self.fit(true);
    }
}
mod clipboard;
pub(crate) mod placement;
impl Editor {
    pub fn fit(self, all: bool) {
        let ids = if all { self.page_ids() } else { self.ids() };
        if let Some([x, y, w, h]) = self
            .layers
            .with(|ls| layout::view_bounds(ls, &ids, all, self.canvas_visibility()))
        {
            let factor = ((self.canvas_width() - 93.).max(1.) / w as f32)
                .min((self.canvas_height() - 160.).max(1.) / h as f32);
            batch(|| {
                self.camera
                    .set(((x + w * 0.5) as f32, (y + h * 0.5) as f32));
                self.set_magnification(factor);
            })
        }
    }
    pub fn zoom_step(self, up: bool) {
        // Fit and wheel zoom can leave us between presets. Use the exact
        // scale, not the rounded percentage shown in the toolbar.
        let level = self.zoom_factor().log2();
        let next = if up {
            level.floor() as i32 + 1
        } else {
            level.ceil() as i32 - 1
        };
        self.set_magnification(2_f32.powi(next))
    }
    pub fn finish_crop(self, cancel: bool) {
        if let Some((i, before)) = self.ui.crop.get() {
            self.ui.crop.set(None);
            if !self.page_ids().contains(&i) {
                return;
            }
            if cancel {
                self.layers.update(|ls| ls[i] = before)
            } else {
                let style = self.get(i).style.clone();
                self.layers.update(|ls| ls[i] = before.clone());
                self.edit(i, |l| l.style = style)
            }
            self.relayout(None)
        }
    }
    pub fn escape(self) {
        if self.preview.get() && self.motion.controls.dismiss() {
            return;
        }
        if self.multi_preview.get().is_some() {
            self.ui.cancelled.set(true);
            self.multi_preview.set(None);
            return;
        }
        if self.ui.spacing_input.get().is_some() {
            self.ui.spacing_input.set(None);
            return;
        }
        if self.options.shortcuts.get()
            && self.popup.get().is_empty()
            && self.editing.get().is_none()
            && !self.preview.get()
            && self.drag.get() == Default::default()
        {
            self.options.shortcuts.set(false);
            return;
        }
        if self.popup.get().is_empty()
            && self.ui.versions.visible(self)
            && !self.settings.open.get()
            && self.drag.get() == Default::default()
        {
            self.ui.versions.hide();
            return;
        }
        if self.settings.chat.floating.get() {
            self.settings.chat.floating.set(false);
            return;
        }
        if self.ui.resizing.with(Option::is_some) {
            self.finish_resize(true);
            return;
        }
        if self.path_preview.get().is_some() && self.popup.get().is_empty() {
            self.path_preview.set(None);
            return;
        }
        if self.vector.get().is_some() && self.popup.get().is_empty() {
            if self.vector_tool.get() != 0 {
                gestures::vector::tool(self, 0)
            } else if !self.vertices.with(Vec::is_empty) {
                self.vertices.set(vec![]);
            } else {
                self.end_vector();
            }
            return;
        }
        if self.ui.deleting.get().is_some() {
            self.ui.deleting.set(None);
            return;
        }
        if self.popup.get() == "Projects"
            && !self.settings.open.get()
            && self.ui.selected_projects.with(|v| !v.is_empty())
        {
            self.ui.selected_projects.set(vec![]);
            return;
        }
        if self.ui.adjusting.get().is_some() {
            self.cancel_adjustment();
            return;
        }
        if self.settings.open.get() {
            self.settings.close(self);
            return;
        }
        if self.popup.get().is_empty() && self.tab.get() == 3 && self.catalog.detail.get().is_some()
        {
            self.catalog.detail.set(None);
            return;
        }
        if self.ui.crop.get().is_some() {
            self.finish_crop(true);
            return;
        }
        self.ui.hand.set(false);
        self.ui.hover.set(None);
        if self.ui.wire.get().is_some()
            || self.ui.drop.get().is_some()
            || self.drag.get() != Default::default()
            || self.draft.get().is_some()
        {
            self.ui.cancelled.set(true);
            self.ui.wire.set(None);
            self.ui.drop.set(None);
            self.drag.set(Default::default());
            self.marquee.set(None);
            self.draft.set(None);
            return;
        }

        if self.naming.get() {
            self.naming.set(false);
            return;
        }
        if self.tab.get() == 4 && self.popup.get().is_empty() {
            self.tab.set(0);
            return;
        }
        if self.renaming.get().is_some() || self.page_rename.get().is_some() {
            self.renaming.set(None);
            self.page_rename.set(None)
        } else if self.editing.get().is_some() {
            self.editing.set(None)
        } else if !self.popup.get().is_empty() {
            self.dismiss_popup()
        } else if self.preview.get() && self.motion.overlay.get().is_some() {
            self.motion.overlay.set(None)
        } else if self.preview.get() {
            motion::exit(self)
        } else if !self.notice.get().1.is_empty() {
            self.notice.update(|notice| notice.1 = "")
        } else if !self.ui.smart_marks.with(Vec::is_empty) {
            self.ui.smart_marks.set(vec![]);
        } else if self.tool.get() != 0 {
            self.choose(0)
        } else {
            self.select(vec![])
        }
    }
}

impl Editor {
    pub fn layout(self, flow: usize, gap: i32) {
        let Some(i) = self.selected.get() else { return };
        if flow == 0 {
            let frames: Vec<_> = self
                .ids()
                .into_iter()
                .filter(|&j| {
                    let l = self.get(j);
                    l.style.container && !l.locked
                })
                .collect();
            if !frames.is_empty() {
                self.checkpoint();
                for frame in frames {
                    self.apply_layout(frame, 0, self.get(frame).gap, None);
                }
            }
        } else if self.ids().len() == 1 && self.get(i).kind == 1 {
            if !self.get(i).locked {
                self.frame_layout(i, flow, gap)
            }
        } else {
            self.wrap_selection(false, false, Some((flow, gap)))
        }
    }
}
