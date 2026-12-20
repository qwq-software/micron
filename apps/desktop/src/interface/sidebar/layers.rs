use super::*;

pub(super) type ChildIndex = ui::element::Memo<std::collections::HashMap<usize, Vec<usize>>>;
type Rows = ui::element::Memo<Vec<usize>>;
pub(super) fn visible_rows(
    roots: &[usize],
    children: &std::collections::HashMap<usize, Vec<usize>>,
    expanded: &[usize],
) -> Vec<usize> {
    let open: std::collections::HashSet<_> = expanded.iter().copied().collect();
    let mut stack: Vec<_> = roots.iter().rev().copied().collect();
    let mut rows = Vec::with_capacity(roots.len());
    while let Some(id) = stack.pop() {
        rows.push(id);
        if open.contains(&id)
            && let Some(ids) = children.get(&id)
        {
            stack.extend(ids.iter().rev().copied());
        }
    }
    rows
}
// Store only the silhouette at sidebar resolution. Huge imported paths
// must not make the layer list retain a second copy of the document.
#[derive(Clone, Default, PartialEq)]
struct Symbol {
    sheet: Option<bool>,
    kind: usize,
    group: bool,
    component: bool,
    instance: bool,
    width: f32,
    height: f32,
    radius: f32,
    arrows: [bool; 2],
    outline: std::sync::Arc<[Option<(f32, f32)>]>,
}
impl From<&Layer> for Symbol {
    fn from(l: &Layer) -> Self {
        let scale = 10. / l.w.max(l.h).max(1) as f32;
        let extent = |n: i32| (n as f32 * scale).round().max(3.);
        let mut shape = Self {
            sheet: l.style.sheet.as_ref().map(|s| s.code()),
            kind: l.kind,
            group: l.is_group,
            arrows: l
                .style
                .endpoints
                .map_or([false, l.kind == 14], |ends| ends.map(|cap| cap >= 3)),
            component: l.component,
            instance: l.instance,
            width: extent(l.w),
            height: extent(l.h),
            radius: (l.radius as f32 * scale).round(),
            ..Default::default()
        };
        if l.component || l.instance {
            return shape;
        }
        let mut path = Vec::new();
        if let Some(rings) = &l.style.contours {
            // Outlined brushes and compound vectors store independent, closed rings.
            // Bound both the work and the retained preview regardless of import size.
            let budget = 64 / rings.len().clamp(1, 8);
            for ring in rings.iter().take(8).filter(|r| r.len() >= 2) {
                if !path.is_empty() {
                    path.push(None);
                }
                let count = ring.len().min(budget);
                for i in 0..=count {
                    let [x, y] = ring[(i % count) * ring.len() / count];
                    path.push(Some((x as f32, y as f32)));
                }
            }
        } else if l.points.len() >= 2 {
            // A full annulus ends with a synthetic return to the outer ring.
            let last = l.points.len() - 1;
            let segments = last - usize::from(last > 1 && l.ring_break(last));
            let resolution = if l.style.curves.is_some() {
                (64 / segments).clamp(1, 8)
            } else {
                1
            };
            let samples = (segments * resolution).min(64);
            for k in 0..samples {
                let t = k * segments;
                let n = t / samples;
                if l.ring_break(n + 1) {
                    if t.is_multiple_of(samples) {
                        path.push(Some(l.points[n]));
                        path.push(None);
                    }
                    continue;
                }
                path.push(Some(micron_vector::sample(
                    l,
                    n,
                    (t % samples) as f32 / samples as f32,
                )));
            }
            path.push(Some(l.points[segments]));
            if (l.filled || l.style.radial.is_some())
                && l.points.first() != l.points.last()
                && !path.contains(&None)
            {
                path.push(Some(l.points[0]));
            }
        } else if l.kind == 7 && shape.width != shape.height {
            for i in 0..=24 {
                let (s, c) = (std::f32::consts::TAU * i as f32 / 24.).sin_cos();
                path.push(Some((0.5 + 0.5 * c, 0.5 + 0.5 * s)));
            }
        } else if l.kind == 2 && l.angle != 0 {
            path.extend(
                micron_vector::editable_points(l)
                    .unwrap_or_default()
                    .into_iter()
                    .map(Some),
            );
        }
        if !path.is_empty() {
            fit_outline(l, &mut path);
            shape.outline = path.into();
        }
        shape
    }
}
// Fit the visible geometry rather than the control-point box. A single scale
// preserves thin strokes and removes empty margins around rotated paths.
fn fit_outline(l: &Layer, path: &mut [Option<(f32, f32)>]) {
    let (mut left, mut top, mut right, mut bottom) = (
        f32::INFINITY,
        f32::INFINITY,
        f32::NEG_INFINITY,
        f32::NEG_INFINITY,
    );
    for p in path.iter_mut().flatten() {
        *p = micron_vector::screen(l, *p, 1.);
        left = left.min(p.0);
        top = top.min(p.1);
        right = right.max(p.0);
        bottom = bottom.max(p.1);
    }
    let scale = 9. / (right - left).max(bottom - top).max(0.001);
    for (x, y) in path.iter_mut().flatten() {
        *x = 6. + (*x - (left + right) * 0.5) * scale;
        *y = 6. + (*y - (top + bottom) * 0.5) * scale;
    }
}

#[test]
fn sidebar_tracks_actual_sides_and_bounds_path_cost() {
    let mut l = Layer::new("Polygon", 0);
    l.kind = 13;
    micron_vector::shapes::radial(&mut l, 3, 382, 0);
    let triangle = Symbol::from(&l);
    assert_eq!(triangle.outline.len(), 4);
    assert_eq!(triangle.outline.first(), triangle.outline.last());
    micron_vector::shapes::radial(&mut l, 6, 382, 0);
    assert_eq!(Symbol::from(&l).outline.len(), 7);
    l.kind = 3;
    l.points = vec![(0., 0.); 10_000];
    assert!(Symbol::from(&l).outline.len() <= 66);
    l.instance = true;
    assert!(Symbol::from(&l).outline.is_empty());
}

#[test]
fn sidebar_preserves_brush_islands_and_line_direction() {
    let mut l = Layer::new("Brush", 0);
    l.component = false;
    l.kind = 3;
    l.w = 100;
    l.h = 10;
    l.style.contours = Some(vec![
        vec![[0., 0.], [0.4, 1.], [0.4, 0.]],
        vec![[0.6, 0.], [1., 1.], [1., 0.]],
    ]);
    let brush = Symbol::from(&l);
    assert_eq!(brush.outline[4], None);
    assert_eq!(brush.outline[0], brush.outline[3]);
    assert_eq!(brush.outline[5], brush.outline[8]);
    assert!((brush.outline[0].unwrap().1 - 5.55).abs() < 0.001);
    l.kind = 9;
    l.filled = false;
    l.style.contours = None;
    l.points = vec![(0., 0.5), (1., 0.5)];
    l.angle = 90;
    l.flip_x = true;
    let line = Symbol::from(&l);
    let (x, y) = line.outline[0].unwrap();
    assert!((x - 6.).abs() < 0.001 && (y - 10.5).abs() < 0.001);
}

#[test]
fn sidebar_separates_arc_rings_and_tracks_swapped_arrows() {
    let mut l = Layer::new("Shape", 0);
    l.kind = 7;
    l.component = false;
    micron_vector::shapes::arc(&mut l, 30, 100, 50);
    let arc = Symbol::from(&l);
    assert_eq!(arc.outline.iter().filter(|p| p.is_none()).count(), 1);
    assert_ne!(arc.outline.first(), arc.outline.last());
    l.kind = 14;
    l.style.endpoints = Some([3, 0]);
    assert_eq!(Symbol::from(&l).arrows, [true, false]);
}

pub(crate) fn stack_icon(l: &Layer) -> View {
    layer_icon(Symbol::from(l), 0xbcbcbc)
}
pub(crate) fn prompt_icon(l: &Layer) -> View {
    layer_icon(Symbol::from(l), BLUE)
}
fn layer_icon(symbol: Symbol, color: u32) -> View {
    let Symbol {
        sheet,
        kind,
        group,
        component,
        instance,
        width,
        height,
        radius,
        arrows,
        outline,
    } = symbol;
    let slot = center().w(px(16.)).h(px(20.)).flex_shrink_0();
    if let Some(code) = sheet {
        return slot.child(icon(
            if code {
                glyph!("braces")
            } else {
                glyph!("tool-spec")
            },
            14.,
            color,
        ));
    }
    if !outline.is_empty() {
        let mut pen = Painter::new()
            .stroke_color(rgb(tone(color)))
            .line_width(1.)
            .line_join(ui::canvas::LineJoin::Round)
            .line_cap(ui::canvas::LineCap::Round)
            .begin_path();
        let mut start = true;
        for p in outline.iter() {
            let Some(&(x, y)) = p.as_ref() else {
                start = true;
                continue;
            };
            pen = if start {
                pen.move_to(x, y)
            } else {
                pen.line_to(x, y)
            };
            start = false;
        }
        if let [Some(a), Some(b)] = outline.as_ref() {
            for (show, (x, y), (u, v)) in [(arrows[0], *b, *a), (arrows[1], *a, *b)] {
                if !show {
                    continue;
                }
                let angle = (v - y).atan2(u - x);
                for delta in [-0.75, 0.75] {
                    let (s, c) = (angle + delta).sin_cos();
                    pen = pen.move_to(u, v).line_to(u - 3.5 * c, v - 3.5 * s);
                }
            }
        }
        return slot.child(
            canvas(pen.stroke())
                .w(px(12.))
                .h(px(12.))
                .pointer_events(PointerEvents::None),
        );
    }
    if !component && !instance && matches!(kind, 2 | 7) {
        let r = if kind == 7 { width.max(height) } else { radius };
        return slot.child(
            view()
                .w(px(width))
                .h(px(height))
                .rounded(px(r))
                .border_1()
                .border_color(rgb(tone(color))),
        );
    }
    let shape = match kind {
        _ if instance => glyph!("diamond"),
        _ if component => glyph!("components"),
        1 if group => glyph!("group"),
        4 => {
            glyph!("layer-text")
        }
        5 => glyph!("tool-section"),
        16 => glyph!("tool-slice"),
        3 | 15 => glyph!("scribble"),
        9 => glyph!("layer-line"),
        10 => glyph!("ink-pencil"),
        11 | 13 => glyph!("triangle"),
        14 => glyph!("layer-arrow"),
        12 => glyph!("star"),
        _ => glyph!("frame"),
    };
    slot.child(icon(shape, 16., color))
}
pub(super) fn layer(
    ed: Editor,
    i: usize,
    expanded: Signal<Vec<usize>>,
    depth: usize,
    recursive: bool,
    index: ChildIndex,
    rows: Rows,
) -> View {
    let expanded_here = computed(move || expanded.with(|v| v.contains(&i)));
    let open = move || expanded_here.get();
    let has_children = move || index.with(|map| map.contains_key(&i));
    let hover = signal(false);
    let selected = computed(move || ed.selection_preview(i));
    let active = move || selected.get();
    let nesting = move || {
        ed.ui
            .drop
            .get()
            .is_some_and(|t| t.marker == i && t.side == 0)
    };
    let nested = computed(move || ed.ancestors_match(i, |p, _| ed.contains(p)));
    let symbol = computed(move || {
        ed.layers
            .with(|ls| ls.get(i).map(Symbol::from).unwrap_or_default())
    });
    let visible = computed(move || ed.layers.with(|ls| ls.get(i).is_some_and(|l| l.visible)));
    let mode = computed(move || ed.layers.with(|ls| ls.get(i)?.variable_mode.clone()));
    // Component descendants are ordinary rows. Avoid walking every ancestor for their ink.
    let color = move || {
        symbol.with(|s| {
            if s.component || s.instance {
                PURPLE
            } else if active() {
                INK
            } else {
                MUTED
            }
        })
    };
    let selected_bg = move || {
        if ed.motion.mode.get() == 3 {
            if theme::is_dark() { 0x164531 } else { 0xd9ebe1 }
        } else {
            SELECT
        }
    };
    view()
        .child(
            view()
                .h(px(interaction::ROW_HEIGHT))
                .justify_center()
                .child(when(
                    move || {
                        ed.ui
                            .drop
                            .get()
                            .is_some_and(|t| t.marker == i && t.side != 0)
                    },
                    move || {
                        view()
                            .absolute()
                            .top(move || {
                                px(if ed.ui.drop.get().is_some_and(|t| t.side < 0) {
                                    0.
                                } else {
                                    interaction::ROW_HEIGHT - 2.
                                })
                            })
                            .test_id(&format!("layer-insert-{i}"))
                            .left(move || px(ed.ui.drop.get().map_or(0., |t| t.indent) + 4.))
                            .right(px(0.))
                            .h(px(2.))
                            .bg(rgb(BLUE))
                    },
                ))
                .child(
                    row()
                        .h(px(24.))
                        .rounded(px(5.))
                        .pl(px(4. + interaction::indent(depth)))
                        .on_mouse_enter(move |_: &MouseEvent| {
                            hover.set(true);
                            ed.ui.hover.set(Some(i))
                        })
                        .on_mouse_leave(move |_: &MouseEvent| {
                            hover.set(false);
                            ed.ui.hover.set(None)
                        })
                        .bg(move || {
                            if ed.renaming.get() == Some(i) {
                                return rgb(tone(PAPER));
                            }
                            rgb(tone(if nesting() || active() {
                                selected_bg()
                            } else if nested.get() {
                                return rgba((tone(SELECT) << 8) | 0x88);
                            } else if hover.get() {
                                theme::HOVER
                            } else {
                                PAPER
                            }))
                        })
                        .child(
                            button()
                                .w(px(16.))
                                .h(px(24.))
                                .test_id(&format!("expand-{i}"))
                                .tooltip(tip("Expand or collapse layer"))
                                .pointer_events(move || {
                                    if has_children() {
                                        PointerEvents::Auto
                                    } else {
                                        PointerEvents::None
                                    }
                                })
                                .opacity(move || if has_children() { 1. } else { 0_f32 })
                                .on_press(move || ed.set_expanded(&[i], !open()))
                                .child(dynamic(move || {
                                    icon(
                                        if open() {
                                            glyph!("chevron-down")
                                        } else {
                                            glyph!("chevron-right")
                                        },
                                        10.,
                                        color(),
                                    )
                                })),
                        )
                        .child(
                            when(
                                move || ed.renaming.get() == Some(i),
                                move || {
                                    row()
                                        .flex_1()
                                        .pr(px(4.))
                                        .gap(px(4.))
                                        .child(dynamic(move || {
                                            layer_icon(symbol.get(), color())
                                                .test_id(&format!("layer-icon-{i}"))
                                        }))
                                        .child(rename(ed, i, false, ed.get(i).name.clone()))
                                },
                            )
                            .otherwise(move || {
                                row()
                                    .h(px(24.))
                                    .flex_1()
                                    .test_id(&format!("layer-{i}"))
                                    .on_touch(interaction::tree_drag(ed, i, rows))
                                    .on_context_menu(move |e: &ContextMenuEvent| {
                                        ed.context(Some(i), e)
                                    })
                                    .on_press(move |e: &PressEvent| {
                                        if e.clicks == 2
                                            && ed.motion.mode.get() == 0
                                            && (0.0..16.0).contains(&e.position.x.0)
                                        {
                                            ed.select(vec![i]);
                                            ed.fit_selection();
                                        } else if e.clicks == 2 && ed.motion.mode.get() != 3 {
                                            ed.renaming.set(Some(i))
                                        } else if e.modifiers.shift {
                                            let ids = rows.with(|list| {
                                                let anchor = ed
                                                    .others
                                                    .with(|v| v.first().copied())
                                                    .or(ed.selected.get());
                                                let start =
                                                    list.iter().position(|&j| Some(j) == anchor)?;
                                                let end = list.iter().position(|&j| j == i)?;
                                                let mut ids =
                                                    list[start.min(end)..=start.max(end)].to_vec();
                                                if start > end {
                                                    ids.reverse();
                                                }
                                                Some(ids)
                                            });
                                            ed.select(ids.unwrap_or_else(|| vec![i]))
                                        } else if e.modifiers.cmd || e.modifiers.ctrl {
                                            ed.pick(i, true)
                                        } else {
                                            ed.select_in_view(i)
                                        }
                                    })
                                    .child(dynamic(move || {
                                        layer_icon(symbol.get(), color())
                                            .test_id(&format!("layer-icon-{i}"))
                                    }))
                                    .child(
                                        text(move || {
                                            ed.layers.with(|ls| {
                                                ls.get(i)
                                                    .map(|l| l.name.clone())
                                                    .unwrap_or_default()
                                            })
                                        })
                                        .font_family("Inter")
                                        .text_size(px(11.))
                                        .ml(px(8.))
                                        .flex_1()
                                        .opacity(move || if visible.get() { 1. } else { 0.45_f32 })
                                        .number_of_lines(1)
                                        .text_color(
                                            move || {
                                                rgb(tone(
                                                    if symbol.with(|s| s.component && !s.instance) {
                                                        PURPLE
                                                    } else {
                                                        INK
                                                    },
                                                ))
                                            },
                                        ),
                                    )
                            }),
                        )
                        .child(when(
                            move || {
                                ed.renaming.get() != Some(i)
                                    && !hover.get()
                                    && mode.with(Option::is_some)
                                    && ed.layers.with(|ls| {
                                        ls.get(i).is_some_and(|l| l.visible && !l.locked)
                                    })
                            },
                            move || {
                                center()
                                    .test_id(&format!("layer-mode-{i}"))
                                    .rounded(px(4.))
                                    .h(px(16.))
                                    .max_w(px(60.))
                                    .px(px(4.))
                                    .mr(px(4.))
                                    .bg(rgb(tone(theme::FIELD)))
                                    .child(
                                        text(move || mode.get().unwrap_or_default())
                                            .text_size(px(10.))
                                            .number_of_lines(1)
                                            .text_color(rgb(tone(MUTED))),
                                    )
                            },
                        ))
                        .child(when(
                            move || {
                                ed.renaming.get() != Some(i)
                                    && (hover.get()
                                        || ed.layers.with(|ls| {
                                            ls.get(i).is_some_and(|l| l.locked || !l.visible)
                                        }))
                            },
                            move || {
                                row()
                                    .absolute()
                                    .right(px(2.))
                                    .bg(move || {
                                        rgb(tone(if active() {
                                            selected_bg()
                                        } else {
                                            theme::HOVER
                                        }))
                                    })
                                    .children([false, true].into_iter().map(move |eye| {
                                        button()
                                            .w(px(24.))
                                            .h(px(24.))
                                            .tooltip(tip(if eye {
                                                "Toggle layer visibility"
                                            } else {
                                                "Toggle layer lock"
                                            }))
                                            .test_id(&format!(
                                                "layer-{}-{i}",
                                                if eye { "eye" } else { "lock" }
                                            ))
                                            .on_press(move || {
                                                let l = ed.get(i);
                                                ed.set_layer_flags(
                                                    &[i],
                                                    eye.then_some(!l.visible),
                                                    (!eye).then_some(!l.locked),
                                                )
                                            })
                                            .child(dynamic(move || {
                                                let l = ed.get(i);
                                                let src = match (eye, l.visible, l.locked) {
                                                    (true, true, _) => glyph!("eye"),
                                                    (true, false, _) => glyph!("eye-off"),
                                                    (false, _, true) => glyph!("lock"),
                                                    _ => glyph!("lock-open"),
                                                };
                                                icon(src, 14., INK)
                                            }))
                                    }))
                            },
                        )),
                ),
        )
        .child(when(nesting, move || {
            view()
                .absolute()
                .test_id(&format!("layer-nest-{i}"))
                .pointer_events(PointerEvents::None)
                .top(px(2.))
                .h(px(interaction::ROW_HEIGHT - 4.))
                .left(px(interaction::indent(depth)))
                .right(px(0.))
                .rounded(px(5.))
                .border_1()
                .border_color(rgb(BLUE))
        }))
        .child(when(
            move || recursive && open(),
            move || {
                view().child(each(
                    move || index.with(|map| map.get(&i).cloned().unwrap_or_default()),
                    |j| *j,
                    move |j, _| {
                        layer(
                            ed,
                            j.get_untracked(),
                            expanded,
                            depth + 1,
                            true,
                            index,
                            rows,
                        )
                    },
                ))
            },
        ))
}
