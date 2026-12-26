//! Resolve canvas clicks independently of the native mount budget.
use super::*;

impl Editor {
    pub(crate) fn pointer_layer(self, native: Option<usize>, sx: f32, sy: f32) -> Option<usize> {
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
            // Native hit boxes can extend past a rounded or transformed parent clip.
            // An inaccessible native target must not mask selectable layers below.
            let native = native.filter(|&i| {
                ls.get(i)
                    .is_some_and(|l| !l.locked && (l.visible || visibility.include_hidden))
                    && !blocked(i)
            });
            // Native containers may cover a child or its clipped wrapper. Search
            // front to back, stopping at the native target in paint order.
            for i in ids.into_iter().rev() {
                if Some(i) == native {
                    break;
                }
                let l = &ls[i];
                if l.locked
                    || (!l.visible && !visibility.include_hidden)
                    || l.kind == document::SLICE_KIND
                    || (l.is_group && !l.filled && !l.stroke)
                {
                    continue;
                }
                let hit = if !l.filled && l.stroke && l.has_vector_path() {
                    drawing::stroke_hit(l, x, y, z)
                } else {
                    marquee::drop_hit(l, x, y)
                };
                if !hit || blocked(i) {
                    continue;
                }
                return Some(i);
            }
            native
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
            for expected in [1, 2, 3] {
                press_layer(ed, hit().unwrap(), 1, false, false);
                assert_eq!(ed.ids(), [expected]);
            }
            ed.select(vec![0]);
            press_layer(ed, hit().unwrap(), 1, true, false);
            assert_eq!(ed.ids(), [3]);
            ed.layers.update(|ls| ls[1].locked = true);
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
