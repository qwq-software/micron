use super::*;
use crate::inspector::frame_sizes::CATEGORIES;

// A compact branch shares untouched layer data with the document. The three
// simulations are independent, so switching a preset never compounds rounding.
fn simulate(source: &[Layer], width: i32) -> Vec<Layer> {
    let mut layers = source.to_vec();
    let frame = &mut layers[0];
    let previous = (0, frame.exact(2), frame.exact(3));
    layout::set_dimension(frame, 0, width as f64, false);
    let ids = (0..layers.len()).collect::<Vec<_>>();
    layout::solve(&mut layers, &ids, [previous]);
    layers
}

// Report layout bounds, not the visual bleed of shadows and outside strokes.
// Absolute decorations intentionally sit outside the flow.
fn overflow(ls: &[Layer]) -> Vec<(usize, i32)> {
    ls.iter()
        .enumerate()
        .filter_map(|(i, l)| {
            if !l.visible || l.style.absolute {
                return None;
            }
            let p = &ls[l.parent?];
            if !p.style.container && l.parent != Some(0) {
                return None;
            }
            let [t, r, b, left] = if p.style.container {
                p.style.padding_edges()
            } else {
                [0; 4]
            };
            let [x, y, x2, y2] = layout::world_edges(l);
            let excess = (p.exact(0) + left as f64 - x)
                .max(p.exact(1) + t as f64 - y)
                .max(x2 - p.exact(0) - p.exact(2) + r as f64)
                .max(y2 - p.exact(1) - p.exact(3) + b as f64);
            (excess > 0.01).then_some((i, excess.ceil() as i32))
        })
        .collect()
}

fn diagnostic(ed: Editor, ids: &[usize], ls: &[Layer], scope: &'static str) -> Option<View> {
    let issues = overflow(ls);
    if issues.is_empty() {
        return None;
    }
    let count = issues.len();
    let expanded = signal(false);
    let rows: Vec<_> = issues
        .into_iter()
        .map(|(slot, excess)| (ids[slot], ls[slot].name.clone(), excess))
        .collect();
    Some(
        view()
            .gap(px(2.))
            .child(
                row().h(px(24.)).child(bold(scope)).child(spacer()).child(
                    text(format!("{} · {}", tr("Layout overflow"), count))
                        .text_size(px(11.))
                        .text_color(rgb(0xe06c27)),
                ),
            )
            .child(dynamic(move || {
                let mut result = view();
                let open = expanded.get();
                for &(id, ref name, px_over) in rows.iter().take(if open { count } else { 4 }) {
                    result = result.child(
                        row()
                            .h(px(24.))
                            .gap(px(5.))
                            .rounded(px(4.))
                            .hover(|s| s.bg(rgb(tone(GRAY))))
                            .on_press(move || {
                                ed.select(vec![id]);
                                ed.reveal_layer(id)
                            })
                            .child(
                                text(name.clone())
                                    .flex_1()
                                    .number_of_lines(1)
                                    .text_size(px(11.))
                                    .text_color(rgb(tone(INK))),
                            )
                            .child(
                                text(format!("+{px_over} px"))
                                    .text_size(px(10.))
                                    .text_color(rgb(0xe06c27)),
                            ),
                    );
                }
                if count > 4 {
                    result = result.child(list_more(open, Some(count - 4), move || {
                        expanded.set(!open)
                    }));
                }
                result
            })),
    )
}

fn thumbnail(ed: Editor, ls: &[Layer]) -> View {
    let f = &ls[0];
    let aspect = f.h as f32 / f.w.max(1) as f32;
    let width = move || (ed.right_width() - 32. - 24.).max(1.);
    let height = move || (width() * aspect + 24.).clamp(64., 144.);
    let body = center()
        .test_id("Responsive preview")
        .h(move || px(height()))
        .rounded(px(6.))
        .border_1()
        .border_color(rgb(tone(LINE)))
        .bg(rgb(tone(GRAY)))
        .overflow_hidden();
    let bounds = (f.x, f.y, f.x + f.w, f.y + f.h);
    match crate::export::document_in(ls, 1, None, Some(bounds)) {
        Ok((xml, w, h, _)) => {
            let scale = move || (width() / w.max(1) as f32).min((height() - 24.) / h.max(1) as f32);
            body.child(
                svg(ImageSrc::svg_markup(&xml))
                    .w(move || px(w as f32 * scale()))
                    .h(move || px(h as f32 * scale())),
            )
        }
        Err(_) => body.child(caption("Preview unavailable")),
    }
}

pub(super) fn panel(ed: Editor, i: usize) -> View {
    let open = signal(false);
    view()
        .pr(px(8.))
        .gap(px(6.))
        .child(divider())
        .child(
            inspector_heading("Responsive layout", open)
                .h(px(theme::CONTROL))
                .test_id("Responsive layout"),
        )
        .child(when(
            move || open.get(),
            move || {
                // Only subscribe to the selected subtree while expanded. Do not run
                // three extra layout passes per resize sample.
                let source = computed(move || {
                    if ed.ui.resizing.with(Option::is_some) {
                        return vec![];
                    }
                    ed.page_index.with(|idx| {
                        ed.layers.with(|ls| {
                            idx.branch(ed.page.get(), i)
                                .iter()
                                .copied()
                                .filter(|&j| ls[j].kind != document::SLICE_KIND && ed.visible(j))
                                .map(|j| (j, ls[j].clone()))
                                .collect::<Vec<_>>()
                        })
                    })
                });
                let compact = computed(move || {
                    source.with(|src| {
                        let ids = src.iter().map(|v| v.0).collect::<Vec<_>>();
                        let ls = ed.layers.with_untracked(|ls| {
                            crate::export::compact_layers(&ids, |id| ls[id].clone())
                        });
                        (ids, ls)
                    })
                });
                let selected = signal(0usize);
                let presets =
                    [("Phone", 390), ("Tablet", 834), ("Desktop", 1440)].map(|(name, default)| {
                        let devices = CATEGORIES
                            .iter()
                            .find(|c| c.0 == name)
                            .expect("device category")
                            .1;
                        let index =
                            signal(devices.iter().position(|v| v.1 == default).unwrap_or(0));
                        (name, devices, index)
                    });
                let tabs = segmented().children(presets.into_iter().enumerate().map(
                    move |(n, (name, _, _))| {
                        segment(move || selected.get() == n)
                            .test_id(&format!("responsive-{name}"))
                            .tooltip(tip(name))
                            .on_press(move || selected.set(n))
                            .child(label(name).number_of_lines(1).text_color(move || {
                                rgb(tone(if selected.get() == n { INK } else { MUTED }))
                            }))
                    },
                ));
                view()
                    .gap(px(8.))
                    .pt(px(6.))
                    .child(tabs)
                    .child(dynamic(move || {
                        compact.with(|(ids, original)| {
                            if original.is_empty() {
                                return view();
                            }
                            let (name, devices, index) = presets[selected.get()];
                            let (device, width, _) = devices[index.get()];
                            let ls = simulate(original, width);
                            let picker = feedback(outline())
                                .h(px(theme::CONTROL))
                                .px(px(7.))
                                .gap(px(4.))
                                .hover(|v| v.bg(rgb(tone(theme::HOVER))))
                                .active(|v| v.bg(rgb(tone(theme::FIELD_HOVER))))
                                .test_id(&format!("preset-{name}"))
                                .tooltip(tip("Next device"))
                                .on_press(move || index.update(|n| *n = (*n + 1) % devices.len()))
                                .child(
                                    text(device)
                                        .flex_1()
                                        .number_of_lines(1)
                                        .text_size(px(11.))
                                        .text_color(rgb(tone(INK))),
                                )
                                .child(
                                    text(format!("{} × {}", ls[0].w, ls[0].h))
                                        .number_of_lines(1)
                                        .flex_shrink_0()
                                        .text_size(px(10.))
                                        .text_color(rgb(tone(MUTED))),
                                )
                                .child(icon(glyph!("chevron-right"), 10., MUTED));
                            let mut content =
                                view().gap(px(8.)).child(picker).child(thumbnail(ed, &ls));
                            if let Some(warning) = diagnostic(ed, ids, &ls, "Preview") {
                                content = content.child(warning);
                            }
                            if let Some(warning) = diagnostic(ed, ids, original, "Canvas") {
                                content = content.child(warning);
                            }
                            content
                        })
                    }))
            },
        ))
}

#[test]
fn breakpoint_preview_is_independent_and_reports_only_flow_overflow() {
    let mut f = Layer::new("Frame", 0);
    f.kind = 1;
    f.style.container = true;
    f.flow = 2;
    f.w = 600;
    f.h = 150;
    f.style.sizing = [layout::Size::Fixed; 2];
    let mut child = Layer::new("Card", 0);
    child.w = 440;
    child.h = 70;
    child.parent = Some(0);
    child.style.sizing = [layout::Size::Fixed; 2];
    let mut decoration = child.clone();
    decoration.style.absolute = true;
    decoration.x = 900;
    let ls = vec![f, child, decoration];
    let mobile = simulate(&ls, 390);
    assert_eq!(overflow(&mobile), vec![(1, 50)]);
    assert!(overflow(&simulate(&ls, 834)).is_empty());
    assert_eq!(ls[0].w, 600);
}
