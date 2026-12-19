use super::*;

// Paint order guarantees parents precede their children. Propagate visibility and
// animation once, rather than walking the same ancestor chains for every bar/tile.
#[derive(PartialEq)]
struct SceneBox {
    id: usize,
    bounds: commands::Bounds,
    visible: bool,
    animated: bool,
}
fn scene_boxes(layers: &[Layer], order: &[usize]) -> Vec<SceneBox> {
    let mut inherited = vec![(true, false); layers.len()];
    order
        .iter()
        .filter_map(|&id| {
            let l = layers.get(id)?;
            let (visible, animated) = l
                .parent
                .and_then(|p| inherited.get(p))
                .copied()
                .unwrap_or((true, false));
            let visible = visible && l.visible;
            let animated = animated || !l.style.keys.is_empty();
            inherited[id] = (visible, animated);
            Some(SceneBox {
                id,
                bounds: commands::Bounds {
                    x: l.x,
                    y: l.y,
                    w: l.w,
                    h: l.h,
                },
                visible,
                animated: animated || l.repeat.is_some(),
            })
        })
        .collect()
}
fn scene_extent(scene: &[SceneBox], include_hidden: bool) -> Option<commands::Bounds> {
    scene
        .iter()
        .filter(|v| include_hidden || v.visible)
        .map(|v| v.bounds)
        .reduce(|a, b| {
            let x = a.x.min(b.x);
            let y = a.y.min(b.y);
            commands::Bounds {
                x,
                y,
                w: (a.x + a.w).max(b.x + b.w) - x,
                h: (a.y + a.h).max(b.y + b.h) - y,
            }
        })
}
#[test]
fn scene_ignores_paint_but_inherits_animation_and_visibility() {
    let mut ls = vec![
        Layer::new("child", 0),
        Layer::new("frame", 0),
        Layer::new("sibling", 0),
    ];
    ls[0].parent = Some(1);
    ls[0].x = 2000;
    ls[1].visible = false;
    let order = [1, 0, 2];
    let scene = scene_boxes(&ls, &order);
    assert_eq!(scene_extent(&scene, false).unwrap().w, 120);
    assert_eq!(scene_extent(&scene, true).unwrap().w, 2120);
    ls[0].opacity = 30;
    ls[1].name.clear();
    ls[2].fill = 42;
    assert!(scene == scene_boxes(&ls, &order));
    ls[1].visible = true;
    let k = <motion::Key as motion::Keyframe>::capture(&ls[1], 0);
    ls[1].style.keys.push(k);
    let scene = scene_boxes(&ls, &order);
    assert_eq!(scene_extent(&scene, false).unwrap().w, 2120);
    assert!(scene[1].animated && !scene[2].animated);
}

pub fn canvas(ed: Editor) -> View {
    // Overscan by at least half a tile so ordinary panning only moves the scene.
    let tile = computed(move || {
        let z = ed.zoom_factor();
        let (x, y) = ed.camera.get();
        ((x * z / 256.).round() as i32, (y * z / 256.).round() as i32)
    });
    let scene = computed(move || {
        ed.stacking
            .with(|ids| ed.layers.with(|ls| scene_boxes(ls, ids)))
    });
    let extent = computed(move || scene.with(|boxes| scene_extent(boxes, ed.reveal_hidden())));
    // Keep selection and text-edit pins independent of camera changes. A tile
    // transition must not allocate a document-sized subtree mask.
    let pins = computed(move || {
        if ed.stacking.with(Vec::len) < 128 || ed.preview.get() {
            return Vec::new();
        }
        let mut ids = ed.ids();
        ids.extend(ed.editing.get());
        if ids.is_empty() {
            return Vec::new();
        }
        ed.branch_mask(ids)
    });
    let visible_ids = computed(move || {
        if ed.preview.get() {
            let Some(root) = ed.selected.get() else {
                return ed.page_ids();
            };
            return ed.branch_of(vec![root]);
        }
        if ed.motion.mode.get() == 3
            && let Some(root) = ed.ui.inspect.focus.get()
            && ed.layers.with(|ls| {
                ls.get(root)
                    .is_some_and(|l| l.page == ed.page.get() && l.ready_for_dev)
            })
        {
            return ed.branch_of(vec![root]);
        }
        // Variants and prototype tweens may move any object into view.
        if ed.stacking.with(Vec::len) < 128
            || ed.motion.tween_end.get() > 0
            || ed.motion.variants.with(|v| !v.is_empty())
        {
            return ed.page_ids();
        }
        let sampling = ed.motion.sampling();
        let z = ed.zoom_factor();
        let (tx, ty) = tile.get();
        let (cx, cy) = (tx as f32 * 256. / z, ty as f32 * 256. / z);
        let w = (ed.canvas_width() * 0.5 + 256.) / z;
        let h = (ed.canvas_height() * 0.5 + 256.) / z;
        scene.with(|boxes| {
            pins.with(|mask| {
                boxes
                    .iter()
                    .filter(|v| {
                        if sampling && v.animated || mask.get(v.id) == Some(&Some(true)) {
                            return true;
                        }
                        let l = v.bounds;
                        let r = (l.w as f32).hypot(l.h as f32) * 0.5 + 64.;
                        (l.x as f32 + l.w as f32 * 0.5 - cx).abs() < w + r
                            && (l.y as f32 + l.h as f32 * 0.5 - cy).abs() < h + r
                    })
                    .map(|v| v.id)
                    .collect()
            })
        })
    });

    let pointer = signal(None);
    let hint = computed(move || {
        if ed.ui.hand.get() || ed.preview.get() || !ed.popup.get().is_empty() {
            return None;
        }
        if let Some((_, op)) = ed.path_preview.get() {
            return Some(match op {
                micron_vector::Operation::Simplify(_) => glyph!("path-simplify"),
                _ => glyph!("path-offset"),
            });
        }
        if ed.vector.get().is_some() {
            return gestures::vector::tool_icon(ed.vector_tool.get());
        }
        None
    });
    let pen_cursor = signal(None);
    let tip_position = signal(None::<(f32, f32)>);
    let viewport = signal((0f32, 0f32));
    view()
        .flex_1()
        .overflow_hidden()
        .on_layout(move |b: &ui::geometry::Bounds<ui::geometry::Points>| {
            ed.canvas_rect
                .set([b.origin.x.0, b.origin.y.0, b.size.width.0, b.size.height.0]);
            viewport.set((b.size.width.0, b.size.height.0))
        })
        .on_mouse_move(move |e: &MouseEvent| {
            if hint.get().is_some() {
                let [x, y, _, _] = ed.canvas_viewport();
                tip_position.set(Some((e.page_position.x.0 - x, e.page_position.y.0 - y)));
            }
            if !ed.others.with(Vec::is_empty)
                && !ed.dragging.get()
                && ed.marquee.with(Option::is_none)
                && ed.ui.resizing.with(Option::is_none)
            {
                let [x, y, w, h] = ed.canvas_viewport();
                pointer.set(Some((
                    e.page_position.x.0 - x - w / 2.,
                    e.page_position.y.0 - y - h / 2.,
                )));
            }
            if ed.ui.measure.get() != e.modifiers.alt {
                ed.ui.measure.set(e.modifiers.alt)
            }
        })
        .on_mouse_leave(move |_: &MouseEvent| {
            pen_cursor.set(None);
            tip_position.set(None);
            pointer.set(None);
            ed.ui.measure.set(false);
            ed.ui.hover.set(None);
        })
        .bg(move || {
            let mut b = ed.background();
            if let Some(preview) = ed.paint_preview.get()
                && let Some((color, opacity)) = preview.page_color()
                && ed.popup.get() == preview.popup
            {
                b.color = color;
                b.opacity = opacity;
            }
            rgb(b.on_white())
        })
        .on_pinch(move |e: &ui::element::PinchEvent| {
            ed.zoom_at(e.page_position.x.0, e.page_position.y.0, 1. + e.delta.0)
        })
        .on_wheel(move |e: &WheelEvent| {
            let d = e.delta.points(px(32.));
            if let Some(i) = ed.ui.crop.with(|crop| crop.as_ref().map(|c| c.0)) {
                let old = ed.layers.with(|ls| ls[i].style.crop_zoom);
                let zoom = (old as f32 * (-d.y.0 * 0.005).exp())
                    .round()
                    .clamp(100., 800.) as i32;
                if zoom != old {
                    ed.layers.update(|ls| ls[i].style.crop_zoom = zoom);
                }
                return;
            }
            let z = ed.zoom_factor();
            if e.modifiers.ctrl || e.modifiers.cmd {
                ed.zoom_at(
                    e.page_position.x.0,
                    e.page_position.y.0,
                    (-d.y.0 * 0.0045).clamp(-0.5, 0.5).exp(),
                );
                return;
            }
            if ed.preview.get() && ed.slide_scroll.with(|s| s.enabled()) {
                let delta = if e.modifiers.shift && d.x.0.abs() < 0.01 {
                    [d.y.0 / z, 0.]
                } else {
                    [d.x.0 / z, d.y.0 / z]
                };
                ed.slide_scroll.update(|s| s.pan(delta));
                return;
            }
            ed.camera.update(|c| {
                if e.modifiers.shift && d.x.0.abs() < 0.01 {
                    c.0 += d.y.0 / z
                } else {
                    c.0 += d.x.0 / z;
                    c.1 += d.y.0 / z
                }
            })
        })
        .child(gestures::background(ed, pen_cursor))
        .child(
            view()
                .absolute()
                .left(relative(0.5))
                .top(relative(0.5))
                .child(
                    view()
                        .absolute()
                        .left(move || px(-ed.camera.get().0 * ed.zoom_factor()))
                        .top(move || px(-ed.camera.get().1 * ed.zoom_factor()))
                        // Culling changes the set, not the identity of surviving layers.
                        .child(each(
                            move || visible_ids.get(),
                            |i| *i,
                            move |i, _| clipped_object(ed, i.get_untracked()),
                        )),
                )
                .child(gestures::selection_box(ed))
                .child(gestures::guides(ed))
                .child(interaction::smart_handles(ed, pointer))
                .child(gestures::rubber_band(ed))
                .child(interaction::feedback(ed))
                .child(interaction::wires(ed))
                .child(drawing::pen_preview(ed, pen_cursor))
                .child(drawing::path_preview(ed)),
        )
        .child(options::grid(ed))
        .child(comments::pins(ed))
        .child(when(
            move || ed.path_preview.with(Option::is_some) && !ed.ui.hand.get(),
            move || gestures::vector::preview::surface(ed),
        ))
        .child(gestures::scrollbars(ed, extent))
        .child(when(
            move || hint.get().is_some() && tip_position.with(Option::is_some),
            move || {
                center()
                    .absolute()
                    .pointer_events(PointerEvents::None)
                    .test_id("Tool indicator")
                    .left(move || px(tip_position.get().unwrap_or_default().0 + 11.))
                    .top(move || px(tip_position.get().unwrap_or_default().1 + 11.))
                    .w(px(18.))
                    .h(px(18.))
                    .rounded(px(4.))
                    .bg(rgb(PAPER))
                    .shadow_xs()
                    .child(dynamic(move || {
                        icon(hint.get().unwrap_or(glyph!("pointer")), 14., INK)
                    }))
            },
        ))
        .child(when(
            move || {
                ed.settings.chat.floating.get() && !ed.preview.get() && ed.popup.get().is_empty()
            },
            move || chat::floating(ed, viewport),
        ))
}
