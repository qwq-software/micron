//! Resolve canvas clicks independently of the native mount budget.
use super::*;

// Container and clipping geometry stays solid even without a fill.
pub(crate) fn body_hit(l: &Layer, x: f64, y: f64, zoom: f32) -> bool {
    let outlined = l.stroke && (l.has_vector_path() || matches!(l.kind, 2 | 7));
    if !outlined {
        return marquee::drop_hit(l, x, y);
    }
    if l.filled && marquee::drop_hit(l, x, y) {
        return true;
    }
    (!l.filled || l.stroke_outset() > 0.) && drawing::stroke_hit(l, x, y, zoom)
}

impl Editor {
    // Moving within one native view can cross painted edges and reveal a
    // different layer without a corresponding enter/leave event.
    pub(crate) fn canvas_hover(self, native: Option<usize>, e: &MouseEvent) {
        if self.preview.get()
            || e.pressed_button.is_some()
            || self.dragging.get()
            || self.marquee.with(Option::is_some)
            || self.ui.resizing.with(Option::is_some)
        {
            return;
        }
        let hit = self.pointer_layer(native, e.page_position.x.0, e.page_position.y.0);
        if self.ui.hover.get() != hit {
            self.ui.hover.set(hit);
        }
    }

    // A context menu may originate on a mounted view or the canvas beneath
    // unmounted layers. Keyboard anchors are not pointer coordinates.
    pub(crate) fn canvas_context(self, native: Option<usize>, e: &ContextMenuEvent) {
        let hit = if e.pointer_type.is_some() {
            self.pointer_layer(native, e.page_position.x.0, e.page_position.y.0)
        } else {
            native
        };
        let deep = e.modifiers.cmd || e.modifiers.ctrl;
        self.context(hit.map(|i| self.canvas_target(i, deep, false)), e);
    }

    pub(crate) fn pointer_layer(self, native: Option<usize>, sx: f32, sy: f32) -> Option<usize> {
        self.resolve_pointer(native, sx, sy, DragSource::Body)
    }

    pub(super) fn resolve_pointer(
        self,
        native: Option<usize>,
        sx: f32,
        sy: f32,
        source: DragSource,
    ) -> Option<usize> {
        if self.preview.get()
            || self.motion.sampling()
            || self.motion.mode.get() == 3
            || self.ui.hand.get()
            || !matches!(self.tool.get(), 0 | 19)
            || self.vector.get().is_some()
            || self.editing.get().is_some()
        {
            return native;
        }
        let (x, y) = self.world_precise(sx, sy);
        let z = self.zoom_factor();
        let pad = 4. / z;
        let ids = self.nearby([x - pad, y - pad, x + pad, y + pad]);
        let (x, y) = (f64::from(x), f64::from(y));
        let visibility = self.canvas_visibility();
        self.layers.with_untracked(|ls| {
            let blocked = |i| {
                self.ancestors_match(i, |_, parent| {
                    parent.locked
                        || (!parent.visible && !visibility.include_hidden)
                        || (parent.clip
                            && !visibility.ignore_clips
                            && !marquee::drop_hit(parent, x, y))
                })
            };
            // Captions and sheet grips intentionally sit outside the painted body.
            let available = |l: &Layer| !l.locked && (l.visible || visibility.include_hidden);
            if matches!(source, DragSource::Handle) {
                return native.filter(|&i| ls.get(i).is_some_and(available) && !blocked(i));
            }
            // A native view only proves a bounding-box hit. Test the painted
            // shape in the same order as unmounted layers, including those below it.
            for i in ids.into_iter().rev() {
                let l = &ls[i];
                if !available(l)
                    || (Some(i) != native
                        && (l.kind == document::SLICE_KIND
                            || (l.is_group && !l.filled && !l.stroke)))
                {
                    continue;
                }
                if !body_hit(l, x, y, z) || blocked(i) {
                    continue;
                }
                return Some(i);
            }
            None
        })
    }
}

pub(crate) fn press_layer(ed: Editor, hit: usize, clicks: u32, deep: bool, shift: bool) {
    let target = if shift && !deep {
        ed.matching_target(hit)
            .unwrap_or_else(|| ed.canvas_target(hit, false, false))
    } else {
        // A click inside the sole selected container advances one level.
        // Dragging and Shift selection still operate on the selected group.
        let advance = !shift && clicks > 0 && ed.others.with(Vec::is_empty);
        ed.canvas_target(hit, deep, advance)
    };
    // Capture selection before the first click changes it. A double-click
    // that drills into a container must not also edit the newly selected leaf.
    let selected = ed.selected.get() == Some(hit) && ed.others.with(Vec::is_empty);
    let armed = ed.ui.edit_candidate.get() == Some(hit);
    ed.ui
        .edit_candidate
        .set((clicks == 1 && !shift && !deep && selected && target == hit).then_some(hit));
    ed.reveal_layer(target);
    let edit = clicks == 2
        && !shift
        && !deep
        && target == hit
        && ((armed && selected) || ed.layers.with(|ls| ls[hit].parent.is_none()));
    if !edit || !ed.edit_leaf(target) {
        ed.pick(target, shift);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn context_pointer_respects_ancestors_and_keyboard_keeps_focus() {
        let runtime = ui::element::Runtime::default();
        let _guard = runtime.enter();
        let (owner, ()) = ui::element::create_root(|| {
            let ed = Editor::new(None);
            let mut ls = vec![Layer::new("Shape", 0); 3];
            for l in &mut ls {
                l.kind = 2;
                l.w = 100;
                l.h = 100;
            }
            ls[1].kind = 1;
            ls[1].is_group = true;
            ls[1].locked = true;
            ls[2].parent = Some(1);
            ed.layers.set(ls);
            ed.order.set(vec![0, 1, 2]);
            ed.canvas_rect.set([10., 20., 400., 300.]);
            ed.camera.set((5., 5.));
            ed.set_magnification(1.375);
            ed.select(vec![]);
            let mut e = ContextMenuEvent::default();
            e.pointer_type = Some(ui::PointerType::Mouse);
            e.page_position.x = px(210.);
            e.page_position.y = px(170.);
            ed.canvas_context(Some(2), &e);
            assert_eq!(ed.ids(), [0]);
            ed.layers.update(|ls| {
                ls[1].locked = false;
                ls[1].clip = true;
                ls[1].radius = 40;
            });
            ed.canvas_context(Some(2), &e);
            assert_eq!(ed.ids(), [0]);
            ed.camera.set((50., 50.));
            ed.canvas_context(None, &e);
            assert_eq!(ed.ids(), [1]);
            e.modifiers.ctrl = true;
            ed.canvas_context(None, &e);
            assert_eq!(ed.ids(), [2]);
            ed.select(vec![0, 2]);
            ed.canvas_context(Some(2), &e);
            assert_eq!(ed.ids().len(), 2);
            ed.camera.set((-100., -100.));
            ed.canvas_context(Some(2), &e);
            assert!(ed.ids().is_empty());
            e.pointer_type = None;
            ed.canvas_context(Some(2), &e);
            assert_eq!(ed.ids(), [2]);
        });
        owner.dispose();
    }

    #[test]
    fn hover_crosses_paint_without_changing_selection() {
        let runtime = ui::element::Runtime::default();
        let _guard = runtime.enter();
        let (owner, ()) = ui::element::create_root(|| {
            let ed = Editor::new(None);
            let mut ls = vec![Layer::new("Shape", 0); 3];
            for l in &mut ls {
                l.kind = 2;
                l.w = 100;
                l.h = 100;
            }
            ls[1].is_group = true;
            ls[1].filled = false;
            ls[1].stroke = false;
            ls[2].parent = Some(1);
            ls[2].kind = 7;
            ed.layers.set(ls);
            ed.order.set(vec![0, 1, 2]);
            ed.canvas_rect.set([10., 20., 400., 300.]);
            ed.camera.set((50., 50.));
            ed.set_magnification(1.5);
            ed.select(vec![0]);
            let mut e = MouseEvent::default();
            e.page_position.x = px(210.);
            e.page_position.y = px(170.);
            ed.canvas_hover(Some(2), &e);
            assert_eq!(ed.ui.hover.get(), Some(2));
            e.page_position.x = px(141.);
            e.page_position.y = px(101.);
            ed.canvas_hover(Some(2), &e);
            assert_eq!(ed.ui.hover.get(), Some(0));
            ed.layers.update(|ls| ls[1].locked = true);
            e.page_position.x = px(210.);
            e.page_position.y = px(170.);
            ed.canvas_hover(Some(2), &e);
            assert_eq!(ed.ui.hover.get(), Some(0));
            ed.layers.update(|ls| ls[0].visible = false);
            ed.canvas_hover(None, &e);
            assert_eq!(ed.ui.hover.get(), None);
            assert_eq!(ed.ids(), [0]);
        });
        owner.dispose();
    }

    fn check_native_hit(mut top: Layer, outside: (f32, f32), inside: (f32, f32)) {
        let runtime = ui::element::Runtime::default();
        let _guard = runtime.enter();
        let (owner, ()) = ui::element::create_root(move || {
            let ed = Editor::new(None);
            let mut back = Layer::new("Behind", 0);
            back.kind = 2;
            back.w = 100;
            back.h = 100;
            top.w = 100;
            top.h = 100;
            ed.layers.set(vec![back, top]);
            ed.order.set(vec![0, 1]);
            ed.canvas_rect.set([10., 20., 400., 300.]);
            ed.select(vec![]);
            for z in [0.5, 1.375, 4.25] {
                ed.set_magnification(z);
                for (point, expected) in [(inside, 1), (outside, 0)] {
                    ed.camera.set(point);
                    for native in [None, Some(0), Some(1)] {
                        assert_eq!(
                            ed.pointer_layer(native, 210., 170.),
                            Some(expected),
                            "point={point:?} native={native:?} zoom={z}"
                        );
                    }
                }
            }
            ed.layers.update(|ls| ls[0].locked = true);
            assert_eq!(ed.pointer_layer(Some(1), 210., 170.), None);
        });
        owner.dispose();
    }

    #[test]
    fn native_hit_filled_outer_stroke() {
        let mut top = Layer::new("Outlined", 0);
        top.kind = 2;
        top.filled = true;
        top.stroke = true;
        top.style.weight = 12;
        top.style.stroke_position = 2;
        top.radius = 50;
        check_native_hit(top, (1., 1.), (50., -10.));
    }

    #[test]
    fn native_hit_hollow_rect() {
        let mut top = Layer::new("Border", 0);
        top.kind = 2;
        top.filled = false;
        top.stroke = true;
        top.style.weight = 12;
        check_native_hit(top, (50., 50.), (50., 10.));
    }

    #[test]
    fn native_hit_hollow_ellipse() {
        let mut top = Layer::new("Ring", 0);
        top.kind = 7;
        top.filled = false;
        top.stroke = true;
        top.style.weight = 8;
        top.style.stroke_position = 2;
        check_native_hit(top, (50., 50.), (50., -6.));
    }

    #[test]
    fn native_hit_rotated_single_side() {
        let mut top = Layer::new("Top only", 0);
        top.kind = 2;
        top.filled = false;
        top.stroke = true;
        top.style.stroke_side = 1;
        top.angle = 90;
        check_native_hit(top, (50., 1.), (99.5, 50.));
    }

    #[test]
    fn native_hit_ellipse_corner() {
        let mut top = Layer::new("Ellipse", 0);
        top.kind = 7;
        check_native_hit(top, (5., 5.), (50., 50.));
    }

    #[test]
    fn native_hit_rounded_frame() {
        let mut top = Layer::new("Frame", 0);
        top.kind = 1;
        top.radius = 40;
        check_native_hit(top, (2., 2.), (50., 5.));
    }

    #[test]
    fn native_hit_rotated_rectangle() {
        let mut top = Layer::new("Diamond", 0);
        top.kind = 2;
        top.angle = 45;
        check_native_hit(top, (3., 3.), (50., 3.));
    }

    #[test]
    fn native_hit_open_stroke() {
        let mut top = Layer::new("Diagonal", 0);
        top.kind = 3;
        top.points = vec![(0., 0.), (1., 1.)];
        top.stroke = true;
        top.filled = false;
        check_native_hit(top, (10., 85.), (50., 50.));
    }

    #[test]
    fn nested_auto_layout_picks_unmounted_children_and_respects_clips() {
        let runtime = ui::element::Runtime::default();
        let _guard = runtime.enter();
        let (owner, ()) = ui::element::create_root(|| {
            let ed = Editor::new(None);
            let mut ls = vec![Layer::new("row", 0); 5];
            for (i, l) in ls.iter_mut().enumerate() {
                l.parent = i.checked_sub(1);
                l.kind = 1;
                l.w = 100;
                l.h = 80;
            }
            ls[0].clip = true;
            ls[1].is_group = true;
            ls[2].style.container = true;
            ls[3].kind = 4;
            ls[3].x = 70;
            ls[4].parent = Some(2);
            ls[4].locked = true;
            ed.order.set((0..5).collect());
            ed.layers.set(ls);
            ed.camera.set((80., 40.));
            ed.canvas_rect.set([10., 20., 400., 300.]);
            ed.set_magnification(1.375);
            ed.select(vec![]);
            let hit = || ed.pointer_layer(None, 210., 170.);
            assert_eq!(hit(), Some(3));
            assert_eq!(ed.pointer_layer(Some(0), 210., 170.), Some(3));
            assert_eq!(ed.pointer_layer(None, 250., 170.), None);
            assert_eq!(
                ed.pointer_layer(Some(3), 250., 170.),
                None,
                "native target beyond clip"
            );
            // Left of the text body but within its parent clip.
            let handle = || ed.resolve_pointer(Some(3), 170., 170., DragSource::Handle);
            assert_eq!(handle(), Some(3));
            assert_eq!(
                ed.resolve_pointer(Some(3), 250., 170., DragSource::Handle),
                None
            );
            for expected in [1, 2, 3] {
                press_layer(ed, hit().unwrap(), 1, false, false);
                assert_eq!(ed.ids(), [expected]);
            }
            ed.select(vec![0]);
            press_layer(ed, hit().unwrap(), 1, true, false);
            assert_eq!(ed.ids(), [3]);
            ed.layers.update(|ls| ls[1].locked = true);
            assert_eq!(handle(), None);
            assert_eq!(hit(), Some(0));
            assert_eq!(ed.pointer_layer(Some(3), 210., 170.), Some(0));
            ed.layers.update(|ls| ls[0].visible = false);
            assert_eq!(hit(), None);
            assert_eq!(ed.pointer_layer(Some(3), 210., 170.), None);
        });
        owner.dispose();
    }

    #[test]
    #[ignore = "set MICRON_TILE_FIG to the Cinema4d FIG fixture"]
    fn fig_design_tokens_pointer_hits() {
        let doc = micron_fig::import(
            &std::fs::read(std::env::var_os("MICRON_TILE_FIG").unwrap()).unwrap(),
        )
        .unwrap();
        let runtime = ui::element::Runtime::default();
        let _guard = runtime.enter();
        let (owner, ()) = ui::element::create_root(move || {
            let ed = Editor::new(None);
            let row = doc
                .layers
                .iter()
                .position(|l| l.name == "Surface / Canvas")
                .unwrap();
            ed.restore(doc);
            ed.switch(ed.get(row).page);
            ed.canvas_rect.set([48., 52., 904., 696.]);
            for z in [0.375, 0.85, 1.375, 4.25] {
                ed.set_magnification(z);
                for i in row..row + 5 {
                    let l = ed.get(i);
                    ed.camera.set((l.x as f32, l.y as f32));
                    let x = 500. + (l.exact(2) as f32 * 0.5 + (l.exact(0) as f32 - l.x as f32)) * z;
                    let y = 400. + (l.exact(3) as f32 * 0.5 + (l.exact(1) as f32 - l.y as f32)) * z;
                    for native in [None, l.parent, Some(row - 7)] {
                        let hit = ed.pointer_layer(native, x, y);
                        assert_eq!(hit, Some(i), "{} at {z}, native={native:?}", l.name);
                        press_layer(ed, hit.unwrap(), 1, true, false);
                        assert_eq!(ed.ids(), vec![i]);
                    }
                }
            }
        });
        owner.dispose();
    }
}
