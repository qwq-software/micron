use super::*;
pub(super) mod signals;

fn rounded_layer(ed: Editor, layer: &Layer, v: View, inset: f32) -> View {
    let radius = |n: f32| {
        move || {
            px(if n == 0. {
                0.
            } else {
                (n + inset).max(0.) * ed.paint_zoom.get()
            })
        }
    };
    let [a, b, c, d] = layer.paint_radii();
    v.rounded_tl(radius(a))
        .rounded_tr(radius(b))
        .rounded_bl(radius(c))
        .rounded_br(radius(d))
}
pub(super) fn clipped_object(ed: Editor, i: usize, signals: signals::Signals) -> AnyElement {
    let unclipped = computed(move || ed.in_unclipped_branch(i));
    let stamp = signals.layer(i);
    let input = signals.input(ed, i);
    let picked = signals.selected(ed, i);
    let committed = computed(move || {
        stamp.get();
        ed.branch_layer(i)
            .or_else(|| ed.layers.with_untracked(|ls| ls.get(i).cloned()))
    });
    let clips = computed(move || {
        ed.ancestor_revision.get();
        ed.layers.with_untracked(|ls| {
            let mut clips = vec![];
            let mut next = ls.get(i).and_then(|l| l.parent);
            while let Some(p) = next {
                if ls[p].clip && ls[p].style.contours.is_none() {
                    clips.push((p, ls[p].paint_radii(), ls[p].flip_x, ls[p].flip_y))
                }
                next = ls[p].parent;
            }
            clips
        })
    });
    dynamic(move || {
        let mut node = object(ed, i, committed, input, picked);
        let repeated = computed(move || {
            committed.with(|item| item.as_ref().is_some_and(|l| l.repeat.is_some()))
        });
        node = node.child(when(
            move || repeated.get(),
            move || {
                let stack = computed(move || ed.repeat_layers(i, true).unwrap_or_default());
                dynamic(move || {
                    stack.with(|layers| {
                        let mut v = view().absolute().pointer_events(PointerEvents::None);
                        if !layers.is_empty()
                            && let Ok((xml, w, h, (x, y))) =
                                export::document_in(layers, 1, None, None)
                        {
                            v = v.child(
                                svg(ImageSrc::svg_markup(&export::preview_markup(xml)))
                                    .absolute()
                                    .left(move || {
                                        px((x as f32 - ed.get(i).exact(0) as f32)
                                            * ed.paint_zoom.get())
                                    })
                                    .top(move || {
                                        px((y as f32 - ed.get(i).exact(1) as f32)
                                            * ed.paint_zoom.get())
                                    })
                                    .w(move || px(w as f32 * ed.paint_zoom.get()))
                                    .h(move || px(h as f32 * ed.paint_zoom.get()))
                                    .pointer_events(PointerEvents::None),
                            );
                        }
                        v
                    })
                })
            },
        ));
        for (p, mut radii, fx, fy) in clips.get() {
            if fx {
                radii.swap(0, 1);
                radii.swap(2, 3)
            }
            if fy {
                radii.swap(0, 2);
                radii.swap(1, 3)
            }
            // One geometry subscription per clip instead of six independent
            // reads of the document and a full key capture on ordinary edits.
            let clip_stamp = signals.layer(p);
            let clip = computed(move || {
                if ed.motion.sampling() {
                    let k = motion::world_pose(ed, p);
                    ([k.x as f32, k.y as f32, k.w as f32, k.h as f32], k.angle)
                } else {
                    clip_stamp.get();
                    if let Some(layer) = ed.branch_layer(p) {
                        return (
                            std::array::from_fn(|axis| layer.exact(axis) as f32),
                            layer.angle,
                        );
                    }
                    ed.layers.with_untracked(|ls| {
                        ls.get(p).map_or(([0.; 4], 0), |l| {
                            (std::array::from_fn(|axis| l.exact(axis) as f32), l.angle)
                        })
                    })
                }
            });
            // A rotated mask has a local origin. Preserve layout coordinates
            // there, and use inverse translations for axis-aligned clips.
            let layout_pos = move |axis: usize| {
                let (rect, angle) = clip.get();
                let shift = if angle == 0 {
                    0.
                } else {
                    let (x, y) = ed.offset(p);
                    [x, y][axis]
                };
                px((rect[axis] + shift) * ed.paint_zoom.get())
            };
            let delta = computed(move || {
                if clip.get().1 != 0 {
                    return [0.; 2];
                }
                let (x, y) = ed.offset(p);
                let z = ed.paint_zoom.get();
                [x * z, y * z]
            });
            let inner = view()
                .absolute()
                .pointer_events(PointerEvents::BoxNone)
                .left(move || px(-layout_pos(0).0))
                .top(move || px(-layout_pos(1).0))
                .translate_x(move || px(-delta.get()[0]))
                .translate_y(move || px(-delta.get()[1]))
                .child(node);
            node = view()
                .absolute()
                .pointer_events(PointerEvents::BoxNone)
                .left(move || layout_pos(0))
                .top(move || layout_pos(1))
                .translate_x(move || px(delta.get()[0]))
                .translate_y(move || px(delta.get()[1]))
                .w(move || px(clip.get().0[2] * ed.paint_zoom.get()))
                .h(move || px(clip.get().0[3] * ed.paint_zoom.get()))
                .rounded_tl(move || px(radii[0] * ed.paint_zoom.get()))
                .rounded_tr(move || px(radii[1] * ed.paint_zoom.get()))
                .rounded_bl(move || px(radii[2] * ed.paint_zoom.get()))
                .rounded_br(move || px(radii[3] * ed.paint_zoom.get()))
                .rotate(move || deg(clip.get().1 as f32))
                // Never unmount the pointer target while it owns a drag. Only
                // clips inside the moving subtree should travel with it.
                .style_when(
                    move || !ed.outline_view() && (!unclipped.get() || ed.in_unclipped_branch(p)),
                    |s| s.overflow_hidden(),
                )
                .child(
                    view()
                        .absolute()
                        .w_full()
                        .h_full()
                        .pointer_events(PointerEvents::BoxNone)
                        .rotate(move || deg(-clip.get().1 as f32))
                        .child(inner),
                );
        }
        // Dragging relaxes ancestor clips, never the document's paint order.
        node
    })
}
fn show_canvas_label(l: &Layer) -> bool {
    if l.component {
        !l.instance && l.parent.is_none() && !variants::is_variant_name(&l.name)
    } else {
        matches!(l.kind, 1 | 5 | document::SLICE_KIND) && !l.is_group && !l.instance
    }
}

// A section can contain tightly packed rows of frames. Keep the available
// clearance in document units so zooming never has to walk the siblings.
fn label_clearance([left, top, right, _]: [f64; 4], above: &Layer) -> f32 {
    if !above.visible {
        return f32::INFINITY;
    }
    let [x, y, end, bottom] = layout::world_edges(above);
    if y >= top || end <= left || x >= right {
        return f32::INFINITY;
    }
    (top - bottom) as f32
}

fn label_scale(paint: f32, zoom: f32) -> f32 {
    paint / zoom
}

#[test]
fn labels_keep_screen_size_across_retained_paint_runs() {
    for paint in [0.08, 0.2, 0.5, 1., 4.] {
        for zoom in [0.01, 0.19, 1., 8., 64.] {
            let screen = zoom / paint * label_scale(paint, zoom);
            assert!((screen * 18. - 18.).abs() < 0.001);
        }
    }
}

#[test]
fn rotated_caption_clearance_uses_visible_edges() {
    let mut frame = Layer::new("Frame", 0);
    frame.x = 0;
    frame.y = 100;
    frame.w = 160;
    frame.h = 80;
    frame.angle = 90;
    let mut above = frame.clone();
    above.angle = 0;
    above.y = 0;
    above.h = 55;
    above.set_fraction(3, 55.25);
    assert_eq!(label_clearance(layout::world_edges(&frame), &above), 4.75);
    above.w = 40;
    assert!(label_clearance(layout::world_edges(&frame), &above).is_infinite());
}

#[test]
fn section_labels_ignore_other_columns_and_hidden_rows() {
    let mut frame = Layer::new("UV Transform", 0);
    frame.x = 21540;
    frame.y = -3300;
    frame.w = 1084;
    let mut above = frame.clone();
    above.y = -3492;
    above.h = 135;
    assert_eq!(label_clearance(layout::world_edges(&frame), &above), 57.);
    above.x += frame.w;
    assert!(label_clearance(layout::world_edges(&frame), &above).is_infinite());
    above.x = frame.x;
    above.visible = false;
    assert!(label_clearance(layout::world_edges(&frame), &above).is_infinite());
}

#[test]
fn component_labels_are_only_for_top_level_masters() {
    let mut l = Layer::new("Button / Save", 0);
    l.kind = 1;
    l.component = true;
    assert!(show_canvas_label(&l));
    l.instance = true;
    assert!(!show_canvas_label(&l));
    l.instance = false;
    l.parent = Some(0);
    assert!(!show_canvas_label(&l));
    l.parent = None;
    l.name = "Size=Mobile,Language=ZH,State=Disabled".into();
    assert!(!show_canvas_label(&l));
}

use gestures::press_layer;

#[test]
fn nested_double_click_selects_before_editing() {
    let runtime = ui::element::Runtime::default();
    let _guard = runtime.enter();
    let (owner, ()) = ui::element::create_root(|| {
        let ed = Editor::new(None);
        let mut container = Layer::new("Section", 0);
        container.kind = 5;
        let mut shape = Layer::new("Shape", 0);
        shape.kind = 7;
        shape.parent = Some(0);
        ed.layers.set(vec![container, shape]);
        ed.order.set(vec![0, 1]);
        let double_click = |deep| {
            press_layer(ed, 1, 1, deep, false);
            press_layer(ed, 1, 2, deep, false);
        };
        for (kind, group, component) in [
            (5, false, false),
            (1, false, false),
            (1, true, false),
            (1, false, true),
        ] {
            ed.layers.update(|ls| {
                ls[0].kind = kind;
                ls[0].is_group = group;
                ls[0].component = component;
            });
            for initial in [vec![], vec![0]] {
                ed.select(initial);
                double_click(false);
                assert_eq!(ed.ids(), vec![1]);
                assert_eq!(ed.vector.get(), None);
                double_click(false);
                assert_eq!(ed.vector.get(), Some(1));
            }
        }
        ed.select(vec![]);
        double_click(true);
        assert_eq!(ed.ids(), vec![1]);
        assert_eq!(ed.vector.get(), None);
        ed.layers.update(|ls| ls[1].parent = None);
        ed.select(vec![]);
        double_click(false);
        assert_eq!(ed.vector.get(), Some(1));
    });
    owner.dispose();
}

// Selection chrome belongs to the canvas, outside ancestor masks and the
// document paint stack. Keep the primary mount stable when hover changes.
pub(super) fn focus_overlay(
    ed: Editor,
    mounted: ui::element::Memo<Vec<usize>>,
    primary: bool,
) -> AnyElement {
    let target = computed(move || {
        let i = if primary {
            ed.selected.get()?
        } else {
            ed.ui.hover.get()?
        };
        if ed.preview.get()
            || ed.motion.sampling()
            || gestures::vector::editing(ed, i)
            || !mounted.with(|ids| ids.contains(&i))
            || !ed
                .layers
                .with(|ls| ls.get(i).is_some_and(|l| !primary || !l.locked))
            || !(ed.visible(i) || ed.reveal_hidden())
        {
            return None;
        }
        if primary {
            if ed.marquee.with(Option::is_some) || !ed.others.with(Vec::is_empty) {
                return None;
            }
        } else if ed.selection_preview(i)
            || ed.ui.hand.get()
            || !matches!(ed.tool.get(), 0 | toolbar::COPY_COLORS)
        {
            return None;
        }
        Some(i)
    });
    dynamic(move || {
        let Some(i) = target.get() else {
            return view().absolute().pointer_events(PointerEvents::None);
        };
        let pos = move |axis: usize| {
            let camera = ed.camera.get();
            let offset = ed.offset(i);
            px(
                (ed.display_axis(i, axis) as f32 - [camera.0, camera.1][axis]
                    + [offset.0, offset.1][axis])
                    * ed.zoom_factor(),
            )
        };
        view()
            .absolute()
            .test_id(if primary {
                "Canvas selection"
            } else {
                "Canvas hover"
            })
            .pointer_events(PointerEvents::BoxNone)
            .left(move || pos(0))
            .top(move || pos(1))
            .w(move || px(ed.display_axis(i, 2) as f32 * ed.zoom_factor()))
            .h(move || px(ed.display_axis(i, 3) as f32 * ed.zoom_factor()))
            .child(when(
                move || {
                    !simplifying(ed, i)
                        && !(primary
                            && ed.tool.get() == 0
                            && ed.layers.with(|ls| {
                                ls.get(i).and_then(micron_vector::shapes::length).is_some()
                            }))
                },
                move || layer_outline(ed, i),
            ))
            .child(when(
                move || primary && show_handles(ed, i),
                move || gestures::handles(ed, i),
            ))
    })
}

fn simplifying(ed: Editor, i: usize) -> bool {
    ed.path_preview
        .get()
        .is_some_and(|(id, op)| id == i && matches!(op, micron_vector::Operation::Simplify(_)))
}
fn show_handles(ed: Editor, i: usize) -> bool {
    ed.path_preview.get().is_none()
        && ed.motion.mode.get() != 3
        && matches!(ed.tool.get(), 0 | 19)
        && ed.editing.get() != Some(i)
}
fn layer_outline(ed: Editor, i: usize) -> View {
    let dashed = ed.layers.with(|ls| {
        ls.get(i).is_some_and(|l| {
            l.kind == document::SLICE_KIND
                || (!l.instance && variants::default_member(ed, i).is_some())
        })
    });
    view()
        .absolute()
        .w_full()
        .h_full()
        .pointer_events(PointerEvents::None)
        .border_1()
        .test_id("Layer outline")
        .rotate(move || deg(ed.layers.with(|ls| ls.get(i).map_or(0, |l| l.angle)) as f32))
        .border_color(move || {
            rgb(ed
                .layers
                .with(|ls| ls.get(i).map_or(BLUE, gestures::selection_color)))
        })
        .when(dashed, |v| v.border_dashed())
}

fn object(
    ed: Editor,
    i: usize,
    committed: ui::element::Memo<Option<Layer>>,
    input: Signal<signals::Input>,
    picked: Signal<bool>,
) -> View {
    let path_hover = signal(gestures::vector::Hover::default());
    let primary = computed(move || input.get().primary);
    let multi_target = computed(move || {
        ed.multi_preview_active.get()
            && !ed.others.with(Vec::is_empty)
            && ed.moves_with_selection(i)
    });
    // Subscribe once for all four layout fields. Static siblings only need
    // committed geometry. Only preview targets consult interactive overrides.
    #[derive(Clone, Copy, PartialEq)]
    struct Placement {
        rect: [f64; 4],
        angle: i32,
        opacity: i32,
    }
    let sampled = computed(move || {
        if ed.motion.sampling() {
            let k = motion::world_pose(ed, i);
            return Placement {
                rect: [k.x, k.y, k.w, k.h].map(f64::from),
                angle: k.angle,
                opacity: k.opacity,
            };
        }
        let preview = primary.get() || multi_target.get() || input.get().vector;
        committed.with(|item| {
            let Some(l) = item.as_ref() else {
                return Placement {
                    rect: [0.; 4],
                    angle: 0,
                    opacity: 100,
                };
            };
            Placement {
                rect: std::array::from_fn(|a| {
                    if preview {
                        ed.display_axis(i, a)
                    } else {
                        l.exact(a)
                    }
                }),
                angle: l.angle,
                opacity: l.opacity,
            }
        })
    });
    let size = computed(move || {
        let rect = sampled.get().rect;
        (rect[2] as i32, rect[3] as i32)
    });
    let blend = computed(move || {
        committed.with(|item| {
            item.as_ref()
                .and_then(|l| l.style.blend.as_deref())
                .and_then(ui::BlendMode::parse)
        })
    });
    let transform = move |v: View| {
        v.mix_blend_mode(blend.get().unwrap_or_default())
            .test_id(&format!("paint-{i}"))
            .rotate(move || deg(sampled.get().angle as f32))
            .opacity(move || sampled.get().opacity as f32 / 100.)
    };

    // A translation changes the wrapper only. Isolate paint work from changes
    // to other layers, sibling motion tracks and hidden ancestors.
    // Keep detached paint payloads stable on unrelated document edits.
    let local = computed(move || {
        ed.motion.preview_layer(i).unwrap_or_else(|| {
            if primary.get() || input.get().vector {
                ed.display_layer(i)
            } else {
                committed.get().unwrap_or_else(|| Layer::new("", 0))
            }
        })
    });
    // The mask/visibility walk only depends on ancestry and variant state.
    #[derive(Clone, Copy, Default, PartialEq)]
    struct Ancestors {
        hidden: bool,
        masked: bool,
        locked: bool,
        design_hidden: bool,
    }
    let inherited = computed(move || {
        ed.ancestor_revision.get();
        ed.layers.with_untracked(|ls| {
            ed.motion.variants.with(|variants| {
                let mut next = ls.get(i).and_then(|l| l.parent);
                let mut state = Ancestors::default();
                for _ in 0..ls.len() {
                    let Some((id, parent)) = next.and_then(|id| ls.get(id).map(|p| (id, p))) else {
                        break;
                    };
                    state.hidden |= !variants.get(&id).unwrap_or(parent).visible;
                    state.masked |= parent.clip && parent.style.contours.is_some();
                    state.locked |= parent.locked;
                    state.design_hidden |= !parent.visible;
                    next = parent.parent;
                }
                state
            })
        })
    });
    let paint_layer = computed(move || {
        let mut layer = local.get();
        if !ed.reveal_hidden() && (!layer.visible || inherited.get().hidden) {
            return None;
        }
        if ed.preview.get() && !layer.bindings.is_empty() {
            use variables::VariableBinding;
            ed.motion.runtime.with(|vs| {
                let bindings = std::mem::take(&mut layer.bindings);
                for (field, id) in &bindings {
                    if let Some(v) = vs.get(id)
                        && v.property() == field
                    {
                        v.write(&mut layer, None)
                    }
                }
                layer.bindings = bindings;
            });
        }
        if ed.motion.sampling() && layer.style.keys.iter().any(|k| k.track >= 5) {
            let k = ed.motion.preview_pose(i, &layer);
            let muted = ed.motion.muted_tracks(i);
            if muted != 0 {
                layer.style.keys.retain(|k| muted & (1 << k.track) == 0);
            }
            motion::apply_paint(&mut layer, k);
        }
        layer.fill = ed.motion.color(i, layer.fill);
        if ed.motion.sampling() {
            (layer.w, layer.h) = size.get();
        } else if multi_target.get()
            && !layer.locked
            && let Some((from, to)) = ed.multi_preview.get()
        {
            for a in 0..2 {
                let n = gestures::transformed(&layer, from, to, a + 2);
                layer.resize_axis(a, n.round() as i32);
                layer.set_fraction(a + 2, n);
            }
        } else if primary.get()
            && (layer.kind != 2
                || !layer.points.is_empty()
                || layer.shadow
                || layer.guide
                || layer.style.bitmap.is_some()
                || advanced::styled(&layer))
            && let Some((id, b)) = ed.resize_preview.get()
            && id == i
        {
            (layer.w, layer.h) = (b.w, b.h);
        }
        if !layer.locked
            && ed.paint_preview_active.get()
            && (primary.get()
                || ed.selection_index.with(|ids| ids.contains(&i))
                || ed.popup.get() == "Selection paint"
                    && ed
                        .paint_preview
                        .with_untracked(|p| p.is_some_and(|p| p.includes_descendant(i))))
            && let Some(preview) = ed.paint_preview.get()
            && ed.popup.get() == preview.popup
        {
            preview.apply(i, &mut layer);
        }
        // The paint memo lives as long as the mounted node. Do not retain the
        // cloned timeline allocation after extracting the sampled appearance.
        layer.style.keys = Vec::new();
        layer.locked = false;
        layer.bindings.clear();
        layer.variable_mode = None;
        layer.overrides.clear();
        layer.interaction = None;
        layer.target = None;
        // Names and variant axes belong to editor overlays, never the painted subtree.
        layer.name.clear();
        layer.x = 0;
        layer.y = 0;
        layer.style.subpixels[..2].fill((0, 0));
        // A rotated path can extend well beyond its unrotated backing (e.g.
        // a narrow elliptical arc). Rasterize its transformed paint bounds
        // before applying ancestor clips, just as for contour masks.
        let masked =
            inherited.get().masked || (!layer.points.is_empty() && sampled.get().angle % 180 != 0);
        // Contour masks bake transforms into SVG coordinates. Other layers
        // update native transform properties without remounting their content.
        if masked {
            let p = sampled.get();
            (layer.angle, layer.opacity) = (p.angle, p.opacity);
        } else {
            layer.angle = 0;
            layer.opacity = 100;
        }
        // A plain bitmap keeps its image node while the crop rectangle moves.
        if !masked && layer.style.bitmap.is_some() && !advanced::styled(&layer) {
            layer.style.crop_zoom = 100;
            layer.style.crop_position = [50, 50];
        }
        Some((layer, masked))
    });
    let editing = computed(move || input.get().editing);
    let is_set = move || {
        variants::default_member(ed, i).is_some()
            && ed.layers.with(|ls| ls.get(i).is_some_and(|l| !l.instance))
    };
    let outline_color = move || {
        rgb(ed
            .layers
            .with(|ls| ls.get(i).map_or(BLUE, gestures::selection_color)))
    };
    let selected_state = computed(move || {
        picked.get()
            && !ed.preview.get()
            && !ed.motion.sampling()
            && (ed.visible(i) || ed.reveal_hidden())
            && ed.layers.with(|ls| ls.get(i).is_some_and(|l| !l.locked))
    });
    let selected = move || selected_state.get();
    let individual = move || {
        gestures::vector::editing(ed, i)
            || ed.others.with(Vec::is_empty)
            || ed.ui.smart_marks.with(|marks| marks.contains(&i))
            || ed.tool.get() == 19
            || ed.motion.recording()
    };
    let axis = move |a: usize| px(sampled.get().rect[a] as f32 * ed.paint_zoom.get());
    view()
        .absolute()
        .left(move || axis(0))
        .top(move || axis(1))
        .w(move || axis(2))
        .h(move || axis(3))
        // Use the native transform during a drag. Reflow only on commit.
        .test_id(&format!("placement-{i}"))
        .translate_x(move || px(ed.offset(i).0 * ed.paint_zoom.get()))
        .translate_y(move || px(ed.offset(i).1 * ed.paint_zoom.get()))
        .pointer_events(move || {
            if (ed.preview.get() && ed.ancestors_match(i, |_, l| l.style.behavior.is_some()))
                || inherited.get().locked
                || committed.with(|item| {
                    item.as_ref().is_none_or(|l| {
                        (!ed.preview.get() && l.locked)
                            || (!ed.reveal_hidden()
                                && (!l.visible || inherited.get().design_hidden))
                    })
                })
            {
                PointerEvents::None
            } else {
                PointerEvents::Auto
            }
        })
        .child(
            view()
                .w_full()
                .h_full()
                .test_id(&format!("object-{i}"))
                .cursor(move || {
                    if input.get().editing {
                        Cursor::Text
                    } else if gestures::vector::editing(ed, i) && ed.vector_tool.get() != 0 {
                        Cursor::Crosshair
                    } else if (primary.get() || input.get().hover) && ed.dragging.get() {
                        Cursor::Move
                    } else {
                        Cursor::Default
                    }
                })
                .on_touch(gestures::move_layer(ed, i))
                .on_mouse_enter(move |e: &MouseEvent| {
                    if ed.preview.get() {
                        if ed
                            .get(i)
                            .style
                            .behavior
                            .as_ref()
                            .is_some_and(|b| b.disabled)
                        {
                            return;
                        }
                        prototype::trigger(ed, i, document::Trigger::Hover);
                        return;
                    }
                    if ed.dragging.get() || ed.marquee.with(Option::is_some) {
                        return;
                    }
                    ed.ui.measure.set(e.modifiers.alt);
                    ed.ui.hover.set(Some(i))
                })
                .on_mouse_move(move |e: &MouseEvent| {
                    if gestures::vector::editing(ed, i) && ed.ui.resizing.with(Option::is_none) {
                        let hit = gestures::vector::hover(ed, i, e);
                        if path_hover.get() != hit {
                            path_hover.set(hit)
                        }
                    }
                })
                .on_mouse_leave(move |_: &MouseEvent| {
                    path_hover.set(Default::default());
                    if ed.ui.hover.get() == Some(i) {
                        ed.ui.hover.set(None)
                    }
                })
                .on_press(move |e: &PressEvent| {
                    if ed.preview.get() {
                        if ed.get(i).style.behavior.is_none() {
                            prototype::trigger(ed, i, document::Trigger::Click)
                        }
                    } else if ed.tool.get() == toolbar::COPY_COLORS {
                        menu::copy_colors(ed, i);
                    } else if ed.motion.mode.get() == 3 {
                        ed.reveal_layer(i);
                        ed.pick(i, e.modifiers.shift)
                    } else {
                        if e.modifiers.shift
                            && ed.vector.get().is_some()
                            && !ed.contains(i)
                            && gestures::vector::extend(ed, i)
                        {
                            return;
                        }
                        if gestures::vector::editing(ed, i) {
                            gestures::vector::click(ed, i, e);
                            return;
                        }
                        let deep = e.modifiers.cmd || e.modifiers.ctrl;
                        let hit = if e.clicks == 0 {
                            i
                        } else {
                            let Some(hit) =
                                ed.pointer_layer(Some(i), e.page_position.x.0, e.page_position.y.0)
                            else {
                                return;
                            };
                            hit
                        };
                        press_layer(ed, hit, e.clicks, deep, e.modifiers.shift);
                    }
                })
                .on_context_menu(move |e: &ContextMenuEvent| {
                    let target = ed.canvas_target(i, e.modifiers.cmd || e.modifiers.ctrl, false);
                    ed.context(Some(target), e)
                })
                .child(dynamic(move || {
                    // Keep focus and the native text range across wheel/pinch updates.
                    if editing.get()
                        && ed
                            .layers
                            .with_untracked(|ls| ls.get(i).is_some_and(|l| l.style.sheet.is_some()))
                    {
                        return super::sheets::inline(ed, i);
                    }
                    if editing.get() {
                        return gestures::edit_text(ed, i);
                    }
                    let Some((l, masked)) = paint_layer.get() else {
                        return view();
                    };
                    if ed.preview.get() {
                        if ed.ancestors_match(i, |_, p| p.style.behavior.is_some()) {
                            return view();
                        }
                        if let Some(b) = &l.style.behavior {
                            return prototype::controls::control(ed, i, &l, b.clone());
                        }
                    }
                    if !ed.outline_view()
                        && let Some(sheet) = &l.style.sheet
                    {
                        let body = view()
                            .w_full()
                            .h_full()
                            .scale_x(if l.flip_x { -1. } else { 1. })
                            .scale_y(if l.flip_y { -1. } else { 1. })
                            .child(super::sheets::body(ed, i, sheet));
                        return transform(rounded_layer(ed, &l, body, 0.).overflow_hidden());
                    }
                    if ed.outline_view() {
                        let vector =
                            l.kind == 7 || !l.points.is_empty() || l.style.contours.is_some();
                        let shape = center()
                            .w_full()
                            .flex_1()
                            .scale_x(if l.flip_x { -1. } else { 1. })
                            .scale_y(if l.flip_y { -1. } else { 1. });
                        let shape = if vector {
                            shape.child(drawing::outline_path(&l, ed.paint_zoom.get()))
                        } else {
                            rounded_layer(ed, &l, shape, 0.)
                                .border_1()
                                .border_color(rgb(tone(INK)))
                        };
                        return center()
                            .flex_1()
                            .test_id(&format!("outline-{i}"))
                            .rotate(move || deg(sampled.get().angle as f32))
                            .child(shape)
                            .when(ed.options.outline_bounds.get(), |v| {
                                v.child(
                                    view()
                                        .test_id(&format!("outline-bounds-{i}"))
                                        .absolute()
                                        .w_full()
                                        .h_full()
                                        .border_1()
                                        .border_color(rgb(BLUE))
                                        .pointer_events(PointerEvents::None),
                                )
                            });
                    }
                    let styled = advanced::styled(&l);
                    if styled && !masked && !l.shadow && !l.guide {
                        return transform(advanced::render(&l, ed));
                    }
                    // Only paths, guides and effects need rebuilding at a new scale.
                    let vector = l.kind == 7 || !l.points.is_empty();
                    let z = if l.shadow || l.guide || vector {
                        ed.paint_zoom.get()
                    } else {
                        1.
                    };
                    let finish = |body| {
                        paint::effect(body, &l, z).when(
                            l.guide
                                && !l.style.guide_options.hidden
                                && ed.options.guides.get()
                                && !ed.preview.get(),
                            |v| v.child(paint::guides(&l, z)),
                        )
                    };
                    if masked {
                        return advanced::masked(ed, i, l);
                    }
                    if styled {
                        return finish(transform(advanced::render(&l, ed)));
                    }
                    let mut body = transform(rounded_layer(ed, &l, center().flex_1(), 0.))
                        .scale_x(if l.flip_x { -1. } else { 1. })
                        .scale_y(if l.flip_y { -1. } else { 1. })
                        .when(l.clip && (!l.stroke || l.style.stroke_position == 0), |v| {
                            v.overflow_hidden()
                        })
                        .when(l.filled && !vector && l.style.bitmap.is_none(), |v| {
                            let start = paint::ink(l.fill, l.style.alpha);
                            let end = paint::ink(l.style.end_color, l.style.alpha);
                            match l.style.gradient {
                                1 => v.bg_linear_to_r().gradient_from(start).gradient_to(end),
                                _ => v.bg(start),
                            }
                        })
                        .when(l.filled, |v| {
                            if let Some(bitmap) = &l.style.bitmap {
                                let (width, height) = (l.w, l.h);
                                let rect = computed(move || {
                                    let place = |current: &Layer| {
                                        current.style.bitmap.as_ref().map_or([0.; 4], |b| {
                                            b.placement_at(current, width, height)
                                        })
                                    };
                                    ed.motion.variants.with(|v| match v.get(&i) {
                                        Some(current) => place(current),
                                        None => {
                                            ed.layers.with(|ls| ls.get(i).map_or([0.; 4], place))
                                        }
                                    })
                                });
                                v.child(
                                    rounded_layer(ed, &l, view(), 0.)
                                        .absolute()
                                        .w_full()
                                        .h_full()
                                        .overflow_hidden()
                                        .child(
                                            if ed.preview.get()
                                                && let Some(player) =
                                                    media::player(bitmap, l.style.playback)
                                            {
                                                player
                                                    .absolute()
                                                    .left(move || {
                                                        px(rect.get()[0] * ed.paint_zoom.get())
                                                    })
                                                    .top(move || {
                                                        px(rect.get()[1] * ed.paint_zoom.get())
                                                    })
                                                    .w(move || {
                                                        px(rect.get()[2] * ed.paint_zoom.get())
                                                    })
                                                    .h(move || {
                                                        px(rect.get()[3] * ed.paint_zoom.get())
                                                    })
                                                    .opacity(l.style.alpha as f32 / 100.)
                                                    .into_element()
                                            } else {
                                                ui::element::image(ed.bitmap_source(bitmap))
                                                    .absolute()
                                                    .left(move || {
                                                        px(rect.get()[0] * ed.paint_zoom.get())
                                                    })
                                                    .top(move || {
                                                        px(rect.get()[1] * ed.paint_zoom.get())
                                                    })
                                                    .w(move || {
                                                        px(rect.get()[2] * ed.paint_zoom.get())
                                                    })
                                                    .h(move || {
                                                        px(rect.get()[3] * ed.paint_zoom.get())
                                                    })
                                                    .object_fit(ui::ResizeMode::Stretch)
                                                    .opacity(l.style.alpha as f32 / 100.)
                                                    .into_element()
                                            },
                                        ),
                                )
                            } else {
                                v
                            }
                        })
                        .when(vector, |v| v.child(drawing::shape(&l, z)));
                    if !vector && l.stroke {
                        let weight = l.style.stroke_width();
                        let d = weight * l.style.stroke_position as f32 / 2.;
                        body = body.child(
                            rounded_layer(ed, &l, view(), d)
                                .absolute()
                                .left(move || px(-d * ed.paint_zoom.get()))
                                .top(move || px(-d * ed.paint_zoom.get()))
                                .right(move || px(-d * ed.paint_zoom.get()))
                                .bottom(move || px(-d * ed.paint_zoom.get()))
                                .border(move || px(weight * ed.paint_zoom.get()))
                                .border_color(paint::ink(
                                    l.style.stroke_color,
                                    l.style.stroke_alpha,
                                ))
                                .pointer_events(PointerEvents::None),
                        );
                    }
                    finish(body)
                })),
        )
        .child(when(
            move || {
                committed.with(|item| item.as_ref().is_some_and(|l| l.style.sheet.is_some()))
                    && !ed.preview.get()
                    && !ed.outline_view()
                    && ed.visible(i)
            },
            move || super::sheets::header(ed, i),
        ))
        .child(when(
            move || {
                ed.layer_search.get()
                    && ed.tab.get() == 0
                    && !ed.minimized.get()
                    && !ed.preview.get()
                    && !ed.motion.sampling()
                    && ed.find.contains(i)
                    && ed.visible(i)
            },
            move || {
                view()
                    .absolute()
                    .w_full()
                    .h_full()
                    .pointer_events(PointerEvents::None)
                    .test_id("Search hit")
                    .rotate(move || deg(sampled.get().angle as f32))
                    .border_1()
                    .border_color(move || rgb(if input.get().primary { BLUE } else { 0xe59a16 }))
                    .bg(move || {
                        if input.get().primary {
                            rgba(0x0d99ff24)
                        } else {
                            rgba(0xffbb221a)
                        }
                    })
            },
        ))
        .child(when(
            move || ed.path_preview.get().is_some_and(|(id, _)| id == i),
            move || gestures::vector::preview::overlay(ed, i),
        ))
        .child(when(
            move || {
                if simplifying(ed, i)
                    || (selected()
                        && primary.get()
                        && ed.others.with(Vec::is_empty)
                        && ed.marquee.with(Option::is_none))
                    || (!selected()
                        && input.get().hover
                        && matches!(ed.tool.get(), 0 | toolbar::COPY_COLORS)
                        && !ed.ui.hand.get())
                {
                    return false;
                }
                if gestures::vector::editing(ed, i)
                    || (ed.tool.get() == 0
                        && selected()
                        && individual()
                        && ed.marquee.with(Option::is_none)
                        && ed
                            .layers
                            .with(|ls| ls.get(i).and_then(micron_vector::shapes::length).is_some()))
                {
                    return false;
                }
                selected()
                    || ((committed.with(|item| {
                        item.as_ref()
                            .is_some_and(|l| l.kind == document::SLICE_KIND)
                    }) || is_set() && ed.options.labels.get())
                        && (ed.visible(i) || ed.reveal_hidden())
                        && !ed.motion.sampling()
                        && !ed.preview.get())
            },
            move || layer_outline(ed, i),
        ))
        .child(when(
            move || {
                ed.ui.inspect.tab.get() == menu::InspectTab::Checks
                    && matches!(ed.motion.mode.get(), 1 | 3)
                    && !ed.preview.get()
                    && ed
                        .ui
                        .inspect
                        .markers
                        .with(|v| v.get(i).is_some_and(|n| *n != 0))
            },
            move || {
                view()
                    .absolute()
                    .top(px(1.))
                    .right(px(1.))
                    .w(px(7.))
                    .h(px(7.))
                    .rounded(px(4.))
                    .border_1()
                    .border_color(rgb(tone(PAPER)))
                    .test_id(&format!("issue-marker-{i}"))
                    .pointer_events(PointerEvents::None)
                    .bg(move || {
                        rgb(check_color(
                            ed.ui
                                .inspect
                                .markers
                                .with(|v| v.get(i).copied().unwrap_or_default()),
                        ))
                    })
            },
        ))
        .child(when(
            move || {
                ed.options.labels.get()
                    && committed.with(|item| item.as_ref().is_some_and(show_canvas_label))
                    && (selected()
                        || (is_set()
                            || ed.layers.with(|ls| {
                                ls.get(i).is_some_and(|l| {
                                    l.kind != 1 || l.parent.is_none_or(|p| ls[p].kind == 5)
                                })
                            }))
                            && (ed.visible(i) || ed.reveal_hidden())
                            && !ed.preview.get()
                            && !ed.motion.sampling())
            },
            move || {
                let section = ed.get(i).kind == 5;
                let master = ed.get(i).component;
                let clearance = computed(move || {
                    ed.layers.with(|ls| {
                        let Some(frame) = ls.get(i) else { return 0. };
                        let Some(parent) = frame
                            .parent
                            .filter(|&p| ls.get(p).is_some_and(|l| l.kind == 5))
                        else {
                            return f32::INFINITY;
                        };
                        let bounds = layout::world_edges(frame);
                        ed.children_of(parent)
                            .into_iter()
                            .filter_map(|id| ls.get(id))
                            .map(|l| label_clearance(bounds, l))
                            .fold(f32::INFINITY, f32::min)
                    })
                });
                let readable = computed(move || {
                    section
                        || selected()
                        || clearance.get() * ed.zoom_factor() >= 18.
                        || input.get().hover
                });
                // Captions share the selection overlay's axis-aligned bounds, even
                // when the retained paint scale differs from the live camera zoom.
                let bounds = computed(move || {
                    let pose = sampled.get();
                    gestures::screen_bounds(pose.rect[2] as f32, pose.rect[3] as f32, pose.angle)
                });
                let caption = move || {
                    row()
                        .when(section, |v| {
                            v.rounded(px(5.))
                                .bg(move || {
                                    if selected() {
                                        outline_color()
                                    } else {
                                        rgb(tone(LINE))
                                    }
                                })
                                .px(px(8.))
                                .h(px(24.))
                        })
                        .absolute()
                        .left(px(0.))
                        .when(!section, |v| {
                            v.overflow_hidden().h(px(14.)).gap(px(4.)).max_w(move || {
                                // Keep the native text layout stable while the camera scales.
                                // The inverse transform below still follows every frame.
                                let z = if ed.camera_active.get() {
                                    ed.magnification.get_untracked()
                                } else {
                                    ed.zoom_factor()
                                };
                                let width = bounds.get()[2] * z;
                                px(if selected() {
                                    (width - 40.).max(30.)
                                } else {
                                    width.max(0.)
                                })
                            })
                        })
                        .when(master, |v| {
                            v.child(icon(glyph!("components"), 12., 0x9747ff))
                        })
                        .child(dynamic(move || {
                            let l = ed.get(i);
                            if l.status_id.is_none()
                                || ed.preview.get()
                                || ed.motion.sampling()
                                || ed.ancestors_match(i, |_, p| {
                                    p.kind == 1 && !p.is_group
                                        || p.kind == 5 && p.status_id.is_some()
                                })
                            {
                                return view().absolute();
                            }
                            let Some(s) = menu::delivery::status(ed, &l) else {
                                return view().absolute();
                            };
                            button()
                                .test_id(&format!("canvas-status-{i}"))
                                .w(px(14.))
                                .h(px(14.))
                                .on_press(move || {
                                    ed.select(vec![i]);
                                    ed.popup.set("Dev status")
                                })
                                .child(view().w(px(9.)).h(px(9.)).rounded(px(5.)).bg(rgb(s.color)))
                        }))
                        .test_id(&format!("canvas-label-{i}"))
                        .top(px(if section { -32. } else { -18. }))
                        .on_touch(gestures::move_layer(ed, i))
                        .on_press(move |e: &PressEvent| {
                            ed.pick(i, e.modifiers.shift);
                            if e.clicks == 2 {
                                ed.renaming.set(Some(i))
                            }
                        })
                        .child(
                            text(move || ed.get(i).name.clone())
                                .number_of_lines(1)
                                .text_size(px(11.))
                                .text_color(move || {
                                    if section && selected() {
                                        rgb(PAPER)
                                    } else if master || selected() || is_set() || input.get().hover
                                    {
                                        outline_color()
                                    } else {
                                        rgb(if section { tone(MUTED) } else { 0xb3b3b3 })
                                    }
                                }),
                        )
                };
                view()
                    .absolute()
                    .w(px(0.))
                    .h(px(0.))
                    .left(move || px(bounds.get()[0] * ed.paint_zoom.get()))
                    .top(move || px(bounds.get()[1] * ed.paint_zoom.get()))
                    .pointer_events(move || {
                        if readable.get() {
                            PointerEvents::BoxNone
                        } else {
                            PointerEvents::None
                        }
                    })
                    .test_id("micron-retained-camera")
                    .scale(move || {
                        // Offscreen-size captions need no per-frame inverse scale.
                        if readable.get() {
                            label_scale(ed.paint_zoom.get(), ed.zoom_factor())
                        } else {
                            1.
                        }
                    })
                    .opacity(move || if readable.get() { 1_f32 } else { 0_f32 })
                    .child(caption())
            },
        ))
        .child(when(
            move || {
                selected()
                    && ed.marquee.with(Option::is_none)
                    && individual()
                    && (gestures::vector::editing(ed, i) || !ed.others.with(Vec::is_empty))
                    && show_handles(ed, i)
            },
            move || {
                when(
                    move || gestures::vector::editing(ed, i),
                    move || gestures::vector::handles(ed, i, path_hover),
                )
                .otherwise(move || gestures::handles(ed, i))
            },
        ))
        .child(when(
            move || ed.ui.crop.with(|v| v.as_ref().is_some_and(|x| x.0 == i)),
            move || {
                label("Crop · Drag / Scroll · Enter / Esc")
                    .absolute()
                    .top(px(-24.))
                    .bg(rgb(BLUE))
                    .text_color(rgb(PAPER))
                    .px(px(5.))
            },
        ))
        .child(when(
            move || {
                selected()
                    && ed.motion.mode.get() != 3
                    && ed.marquee.with(Option::is_none)
                    && !ed.ui.prototype.get()
                    && ed.vector.get().is_none()
                    && ed.others.with(Vec::is_empty)
                    && ed.tool.get() == 0
                    && ed.editing.get().is_none()
            },
            move || interaction::style_handles(ed, i),
        ))
        .child(when(
            move || selected() && ed.marquee.with(Option::is_none) && ed.ui.prototype.get(),
            move || interaction::port(ed, i),
        ))
}
