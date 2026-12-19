use super::*;

fn rounded_layer(ed: Editor, layer: &Layer, v: View, inset: f32) -> View {
    let radius = |n: i32| {
        move || {
            px(if n == 0 {
                0.
            } else {
                (n as f32 + inset).max(0.) * ed.zoom_factor()
            })
        }
    };
    let [a, b, c, d] = layer.radii();
    v.rounded_tl(radius(a))
        .rounded_tr(radius(b))
        .rounded_bl(radius(c))
        .rounded_br(radius(d))
}
pub(super) fn clipped_object(ed: Editor, i: usize) -> AnyElement {
    let unclipped = computed(move || ed.in_unclipped_branch(i));
    let clips = computed(move || {
        ed.layers.with(|ls| {
            let mut clips = vec![];
            let mut next = ls.get(i).and_then(|l| l.parent);
            while let Some(p) = next {
                if ls[p].clip && ls[p].style.contours.is_none() {
                    clips.push((p, ls[p].radii(), ls[p].flip_x, ls[p].flip_y))
                }
                next = ls[p].parent;
            }
            clips
        })
    });
    dynamic(move || {
        let mut node = object(ed, i);
        let repeated = computed(move || {
            ed.layers
                .with(|ls| ls.get(i).is_some_and(|l| l.repeat.is_some()))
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
                                            * ed.zoom_factor())
                                    })
                                    .top(move || {
                                        px((y as f32 - ed.get(i).exact(1) as f32)
                                            * ed.zoom_factor())
                                    })
                                    .w(move || px(w as f32 * ed.zoom_factor()))
                                    .h(move || px(h as f32 * ed.zoom_factor()))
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
            let sampled = computed(move || motion::world_pose(ed, p));
            let pose = move || sampled.get();
            let pos = move |axis| {
                if ed.motion.sampling() {
                    [pose().x, pose().y][axis] as f32
                } else {
                    ed.layers
                        .with(|ls| ls.get(p).map_or(0., |l| l.exact(axis) as f32))
                }
            };
            let x = move || (pos(0) + ed.offset(p).0) * ed.zoom_factor();
            let y = move || (pos(1) + ed.offset(p).1) * ed.zoom_factor();
            let inner = view()
                .absolute()
                .pointer_events(PointerEvents::BoxNone)
                .left(move || px(-x()))
                .top(move || px(-y()))
                .child(node);
            node = view()
                .absolute()
                .pointer_events(PointerEvents::BoxNone)
                .left(move || px(x()))
                .top(move || px(y()))
                .w(move || {
                    px((if ed.motion.sampling() {
                        pose().w as f32
                    } else {
                        ed.layers
                            .with(|ls| ls.get(p).map_or(0., |l| l.exact(2) as f32))
                    }) * ed.zoom_factor())
                })
                .h(move || {
                    px((if ed.motion.sampling() {
                        pose().h as f32
                    } else {
                        ed.layers
                            .with(|ls| ls.get(p).map_or(0., |l| l.exact(3) as f32))
                    }) * ed.zoom_factor())
                })
                .rounded_tl(move || px(radii[0] as f32 * ed.zoom_factor()))
                .rounded_tr(move || px(radii[1] as f32 * ed.zoom_factor()))
                .rounded_bl(move || px(radii[2] as f32 * ed.zoom_factor()))
                .rounded_br(move || px(radii[3] as f32 * ed.zoom_factor()))
                .rotate(move || deg(pose().angle as f32))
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
                        .rotate(move || deg(-pose().angle as f32))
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

fn press_layer(ed: Editor, hit: usize, clicks: u32, deep: bool, shift: bool) {
    let target = if shift && !deep {
        ed.matching_target(hit)
            .unwrap_or_else(|| ed.canvas_target(hit, false, false))
    } else {
        ed.canvas_target(hit, deep, clicks == 2)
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

fn object(ed: Editor, i: usize) -> View {
    let path_hover = signal(gestures::vector::Hover::default());
    // Share one sample across layout, rotation and opacity. Do not forward changes
    // to the playhead time or easing metadata when the visible values are equal.
    let sampled = computed(move || {
        let k = motion::world_pose(ed, i);
        (k.x, k.y, k.w, k.h, k.angle, k.opacity)
    });
    let size = computed(move || {
        let p = sampled.get();
        (p.2, p.3)
    });
    let blend = computed(move || {
        ed.layers.with(|ls| {
            ls.get(i)
                .and_then(|l| l.style.blend.as_deref())
                .and_then(ui::BlendMode::parse)
        })
    });
    let transform = move |v: View| {
        v.mix_blend_mode(blend.get().unwrap_or_default())
            .test_id(&format!("paint-{i}"))
            .rotate(move || deg(sampled.get().4 as f32))
            .opacity(move || sampled.get().5 as f32 / 100.)
    };

    // A translation changes the wrapper only. Isolate paint work from changes
    // to other layers, sibling motion tracks and hidden ancestors.
    let primary = computed(move || ed.selected.get() == Some(i));
    let multi_target =
        computed(move || !ed.others.with(Vec::is_empty) && ed.moves_with_selection(i));
    let paint_layer = computed(move || {
        let mut layer = ed.motion.preview_layer(i).unwrap_or_else(|| {
            if primary.get() || ed.vector.get() == Some(i) {
                ed.display_layer(i)
            } else {
                ed.get(i)
            }
        });
        if !ed.reveal_hidden()
            && (!layer.visible
                || ed.ancestors_match(i, |j, l| {
                    !ed.motion.variants.with(|v| v.get(&j).unwrap_or(l).visible)
                }))
        {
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
            && (primary.get() || ed.selection_index.with(|ids| ids.contains(&i)))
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
        let masked = ed.ancestors_match(i, |_, p| p.clip && p.style.contours.is_some());
        // Contour masks bake transforms into SVG coordinates. Other layers
        // update native transform properties without remounting their content.
        if masked {
            let p = sampled.get();
            (layer.angle, layer.opacity) = (p.4, p.5);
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
    let editing = computed(move || ed.editing.get() == Some(i));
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
        ed.selection_preview(i)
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
    view()
        .absolute()
        .left(move || {
            px((if ed.motion.sampling() {
                sampled.get().0 as f32
            } else {
                ed.display_axis(i, 0) as f32
            }) * ed.zoom_factor())
        })
        .top(move || {
            px((if ed.motion.sampling() {
                sampled.get().1 as f32
            } else {
                ed.display_axis(i, 1) as f32
            }) * ed.zoom_factor())
        })
        // Use the native transform during a drag. Reflow only on commit.
        .test_id(&format!("placement-{i}"))
        .translate_x(move || px(ed.offset(i).0 * ed.zoom_factor()))
        .translate_y(move || px(ed.offset(i).1 * ed.zoom_factor()))
        .w(move || {
            px(if ed.motion.sampling() {
                sampled.get().2 as f32
            } else {
                ed.display_axis(i, 2) as f32
            } * ed.zoom_factor())
        })
        .h(move || {
            px(if ed.motion.sampling() {
                sampled.get().3 as f32
            } else {
                ed.display_axis(i, 3) as f32
            } * ed.zoom_factor())
        })
        .pointer_events(move || {
            if ed.ui.hand.get()
                || !(ed.visible(i) || ed.reveal_hidden())
                || ed.ancestors_match(i, |_, l| l.locked)
                || (!ed.preview.get()
                    && (ed.layers.with(|ls| ls.get(i).is_none_or(|l| l.locked))
                        || !matches!(ed.tool.get(), 0 | 19 | toolbar::COPY_COLORS)))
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
                    if ed.editing.get() == Some(i) {
                        Cursor::Text
                    } else if gestures::vector::editing(ed, i) && ed.vector_tool.get() != 0 {
                        Cursor::Crosshair
                    } else if ed.dragging.get() {
                        Cursor::Move
                    } else {
                        Cursor::Default
                    }
                })
                .on_touch(gestures::move_layer(ed, i))
                .on_mouse_enter(move |e: &MouseEvent| {
                    if ed.preview.get() {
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
                        prototype::trigger(ed, i, document::Trigger::Click)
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
                        press_layer(ed, i, e.clicks, deep, e.modifiers.shift);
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
                            shape.child(drawing::outline_path(&l, ed.zoom_factor()))
                        } else {
                            rounded_layer(ed, &l, shape, 0.)
                                .border_1()
                                .border_color(rgb(tone(INK)))
                        };
                        return center()
                            .flex_1()
                            .test_id(&format!("outline-{i}"))
                            .rotate(move || deg(sampled.get().4 as f32))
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
                        ed.zoom_factor()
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
                                                        px(rect.get()[0] * ed.zoom_factor())
                                                    })
                                                    .top(move || {
                                                        px(rect.get()[1] * ed.zoom_factor())
                                                    })
                                                    .w(move || px(rect.get()[2] * ed.zoom_factor()))
                                                    .h(move || px(rect.get()[3] * ed.zoom_factor()))
                                                    .opacity(l.style.alpha as f32 / 100.)
                                                    .into_element()
                                            } else {
                                                ui::element::image(ed.bitmap_source(bitmap))
                                                    .absolute()
                                                    .left(move || {
                                                        px(rect.get()[0] * ed.zoom_factor())
                                                    })
                                                    .top(move || {
                                                        px(rect.get()[1] * ed.zoom_factor())
                                                    })
                                                    .w(move || px(rect.get()[2] * ed.zoom_factor()))
                                                    .h(move || px(rect.get()[3] * ed.zoom_factor()))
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
                        let weight = l.style.weight as f32;
                        let d = weight * l.style.stroke_position as f32 / 2.;
                        body = body.child(
                            rounded_layer(ed, &l, view(), d)
                                .absolute()
                                .left(move || px(-d * ed.zoom_factor()))
                                .top(move || px(-d * ed.zoom_factor()))
                                .right(move || px(-d * ed.zoom_factor()))
                                .bottom(move || px(-d * ed.zoom_factor()))
                                .border(move || px(weight * ed.zoom_factor()))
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
                !ed.preview.get()
                    && !ed.outline_view()
                    && ed.visible(i)
                    && ed
                        .layers
                        .with(|ls| ls.get(i).is_some_and(|l| l.style.sheet.is_some()))
            },
            move || super::sheets::header(ed, i),
        ))
        .child(when(
            move || ed.path_preview.get().is_some_and(|(id, _)| id == i),
            move || gestures::vector::preview::overlay(ed, i),
        ))
        .child(when(
            move || {
                if ed.path_preview.get().is_some_and(|(id, op)| {
                    id == i && matches!(op, micron_vector::Operation::Simplify(_))
                }) {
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
                    || ((ed
                        .layers
                        .with(|ls| ls.get(i).is_some_and(|l| l.kind == document::SLICE_KIND))
                        || is_set() && ed.options.labels.get()
                        || ed.ui.hover.get() == Some(i)
                            && matches!(ed.tool.get(), 0 | toolbar::COPY_COLORS)
                            && !ed.ui.hand.get())
                        && (ed.visible(i) || ed.reveal_hidden())
                        && !ed.motion.sampling()
                        && !ed.preview.get())
            },
            move || {
                view()
                    .absolute()
                    .w_full()
                    .h_full()
                    .pointer_events(PointerEvents::None)
                    .border_1()
                    .test_id("Layer outline")
                    .rotate(move || deg(sampled.get().4 as f32))
                    .border_color(outline_color)
                    .when(is_set() || ed.get(i).kind == document::SLICE_KIND, |v| {
                        v.border_dashed()
                    })
            },
        ))
        .child(when(
            move || {
                ed.motion.mode.get() == 3
                    && !ed.preview.get()
                    && ed.visible(i)
                    && ed
                        .layers
                        .with(|ls| ls.get(i).is_some_and(|l| !l.style.annotation.is_empty()))
            },
            move || {
                row()
                    .absolute()
                    .left(relative(1.))
                    .ml(px(8.))
                    .top(px(0.))
                    .test_id(&format!("canvas-spec-{i}"))
                    .max_w(px(180.))
                    .px(px(8.))
                    .py(px(4.))
                    .gap(px(4.))
                    .rounded(px(6.))
                    .bg(rgb(tone(PAPER)))
                    .shadow_xs()
                    .on_press(move || {
                        ed.pick(i, false);
                        ed.reveal_layer(i)
                    })
                    .child(icon(glyph!("tool-spec"), 14., 0x14ae5c))
                    .child(
                        text(move || ed.get(i).style.annotation)
                            .number_of_lines(2)
                            .text_size(px(11.))
                            .text_color(rgb(tone(INK))),
                    )
            },
        ))
        .child(when(
            move || {
                (selected()
                    || (is_set()
                        || ed.layers.with(|ls| {
                            ls.get(i).is_some_and(|l| {
                                l.kind != 1 || l.parent.is_none_or(|p| ls[p].kind == 5)
                            })
                        }))
                        && (ed.visible(i) || ed.reveal_hidden())
                        && !ed.preview.get()
                        && !ed.motion.sampling())
                    && ed.options.labels.get()
                    && ed
                        .layers
                        .with(|ls| ls.get(i).is_some_and(show_canvas_label))
            },
            move || {
                let section = ed.get(i).kind == 5;
                let master = ed.get(i).component;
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
                        v.h(px(14.)).gap(px(4.)).max_w(move || {
                            let reserve = if selected() { 40. } else { 0. };
                            px(
                                (ed.display_axis(i, 2) as f32 * ed.zoom_factor() - reserve)
                                    .max(30.),
                            )
                        })
                    })
                    .when(master, |v| {
                        v.child(icon(glyph!("components"), 12., 0x9747ff))
                    })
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
                        text(move || ed.get(i).name)
                            .number_of_lines(1)
                            .text_size(px(11.))
                            .text_color(move || {
                                if section && selected() {
                                    rgb(PAPER)
                                } else if master
                                    || selected()
                                    || is_set()
                                    || ed.ui.hover.get() == Some(i)
                                {
                                    outline_color()
                                } else {
                                    rgb(if section { tone(MUTED) } else { 0xb3b3b3 })
                                }
                            }),
                    )
            },
        ))
        .child(when(
            move || {
                selected()
                    && ed.marquee.with(Option::is_none)
                    && individual()
                    && ed.path_preview.get().is_none()
                    && ed.motion.mode.get() != 3
                    && matches!(ed.tool.get(), 0 | 19)
                    && ed.editing.get() != Some(i)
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
