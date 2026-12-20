// Align both revisions in world coordinates before fitting the shared preview.
use super::*;
use resvg::{tiny_skia, usvg};

fn frames(old: &Document, live: &Document) -> Vec<(Option<usize>, Option<usize>, String)> {
    let mut used = vec![false; live.pages.len()];
    let mut pairs = old
        .pages
        .iter()
        .enumerate()
        .map(|(i, name)| {
            let matched = live
                .pages
                .iter()
                .enumerate()
                .position(|(j, v)| !used[j] && v == name);
            if let Some(j) = matched {
                used[j] = true;
            }
            (Some(i), matched, name.clone())
        })
        .collect::<Vec<_>>();
    // Match renames by position only after exact name matches have been reserved.
    for (i, (_, j, title)) in pairs.iter_mut().enumerate() {
        if j.is_none() && used.get(i) == Some(&false) {
            *j = Some(i);
            used[i] = true;
            *title = format!("{title} → {}", live.pages[i]);
        } else if j.is_none() {
            *title = format!("− {title}");
        }
    }
    pairs.extend(
        live.pages
            .iter()
            .enumerate()
            .filter(|(j, _)| !used[*j])
            .map(|(j, name)| (None, Some(j), format!("+ {name}"))),
    );
    pairs
}

fn render_page(
    doc: &Document,
    page: Option<usize>,
    layers: &[Layer],
    bounds: (i32, i32, i32, i32),
) -> Option<String> {
    let Some(page) = page else {
        return Some(String::new());
    };
    let bg = doc.backgrounds.get(page).cloned();
    if layers.is_empty() {
        let bg = bg?;
        return Some(format!(
            r##"<svg xmlns="http://www.w3.org/2000/svg" width="{}" height="{}"><rect width="100%" height="100%" fill="#{:06x}" opacity="{}"/></svg>"##,
            bounds.2 as i64 - bounds.0 as i64,
            bounds.3 as i64 - bounds.1 as i64,
            bg.color,
            bg.opacity as f32 / 100.
        ));
    }
    export::document_in(layers, 1, bg, Some(bounds))
        .ok()
        .map(|v| export::preview_markup(v.0))
}

fn pixels(xml: &str, w: u32, h: u32) -> Option<tiny_skia::Pixmap> {
    let mut pix = tiny_skia::Pixmap::new(w, h)?;
    if !xml.is_empty() {
        let tree = usvg::Tree::from_str(xml, &export::raster_options(false)).ok()?;
        let size = tree.size();
        resvg::render(
            &tree,
            tiny_skia::Transform::from_scale(w as f32 / size.width(), h as f32 / size.height()),
            &mut pix.as_mut(),
        );
    }
    Some(pix)
}

fn difference(a: &str, b: &str, w: u32, h: u32) -> Option<(usize, Vec<u8>)> {
    let mut old = pixels(a, w, h)?;
    let new = pixels(b, w, h)?;
    let mut n = 0;
    for (before, after) in old
        .data_mut()
        .as_chunks_mut::<4>()
        .0
        .iter_mut()
        .zip(new.data().as_chunks::<4>().0)
    {
        if before == after {
            let shade = 230 + (after[1] / 12);
            before.copy_from_slice(&[shade, shade, shade, 255]);
        } else {
            n += 1;
            before.copy_from_slice(&[233, 53, 113, 255]);
        }
    }
    Some((n, old.take()))
}

// Both images keep the same measured size. Dragging moves only the clipping edge.
fn wipe(before: View, after: View, w: f32, h: f32) -> View {
    use ui::{Cursor, TouchEvent, TouchPhase};
    let fraction = signal(0.5_f32);
    let drag = signal(None::<(f32, f32)>);
    let handle = center()
        .absolute()
        .test_id("Compare divider")
        .left(move || px(w * fraction.get() - 9.))
        .top(px(0.))
        .w(px(18.))
        .h(px(h))
        .cursor(Cursor::EwResize)
        .child(
            view()
                .w(px(2.))
                .h_full()
                .bg(rgb(BLUE))
                .pointer_events(PointerEvents::None),
        )
        .on_press(move |e: &PressEvent| {
            if e.clicks == 2 {
                fraction.set(0.5)
            }
        })
        .on_touch(move |e: &TouchEvent| {
            if e.phase == TouchPhase::Cancel {
                drag.set(None);
                return;
            }
            if let Some(p) = e.points.first() {
                if e.phase == TouchPhase::Start {
                    drag.set(Some((p.page.x.0, fraction.get())));
                } else if let Some((x, initial)) = drag.get() {
                    fraction.set((initial + (p.page.x.0 - x) / w.max(1.)).clamp(0., 1.));
                }
            }
            if e.phase == TouchPhase::End {
                drag.set(None);
            }
        });
    center()
        .flex_1()
        .gap(px(8.))
        .child(
            row()
                .w(px(w))
                .child(label("Version"))
                .child(spacer())
                .child(label("Current version")),
        )
        .child(
            view()
                .w(px(w))
                .h(px(h))
                .child(after.absolute().left(px(0.)).top(px(0.)).w(px(w)).h(px(h)))
                .child(
                    view()
                        .absolute()
                        .left(px(0.))
                        .top(px(0.))
                        .h(px(h))
                        .w(move || px(w * fraction.get()))
                        .overflow_hidden()
                        .bg(rgb(tone(GRAY)))
                        .child(before.absolute().left(px(0.)).top(px(0.)).w(px(w)).h(px(h))),
                )
                .child(handle),
        )
}

pub(super) fn stage(
    ed: Editor,
    old: Arc<Document>,
    live: Document,
    page: Signal<usize>,
    mode: Signal<usize>,
) -> (View, Vec<String>) {
    let pairs = frames(&old, &live);
    let names = pairs.iter().map(|v| v.2.clone()).collect();
    let area = view()
        .flex_1()
        .p(px(16.))
        .gap(px(12.))
        .child(inspector_choices(
            mode,
            [
                "Preview",
                "Side by side",
                "Overlay",
                "Pixel changes",
                "Wipe",
            ],
            "Compare ",
        ))
        .child(dynamic(move || {
            let Some(&(a, b, _)) = pairs.get(page.get()) else {
                return view();
            };
            let left = a.map(|i| page_layers(&old, i)).unwrap_or_default();
            let right = b.map(|i| page_layers(&live, i)).unwrap_or_default();
            let bounds = [&left, &right]
                .into_iter()
                .filter_map(|ls| export::selected_bounds(ls, |_| true))
                .reduce(|a, b| (a.0.min(b.0), a.1.min(b.1), a.2.max(b.2), a.3.max(b.3)))
                .unwrap_or((0, 0, 320, 180));
            let w = (bounds.2 as f64 - bounds.0 as f64).max(1.) as f32;
            let h = (bounds.3 as f64 - bounds.1 as f64).max(1.) as f32;
            let Some(before) = render_page(&old, a, &left, bounds) else {
                return center().child(label("Version unavailable"));
            };
            let Some(after) = render_page(&live, b, &right, bounds) else {
                return center().child(label("Version unavailable"));
            };
            // A window resize changes presentation size only, not raster resolution.
            let diff = std::cell::OnceCell::new();
            view().flex_1().child(dynamic(move || {
                let m = mode.get();
                let size = window();
                let scale = ((size.width.0 - ed.right_width() - 56.).max(1.)
                    / if m == 1 { 2. } else { 1. }
                    / w)
                    .min((size.height.0 - 128.).max(1.) / h);
                let (width, height) = (w * scale, h * scale);
                let picture = |xml: &str| {
                    if xml.is_empty() {
                        return center()
                            .w(px(width))
                            .h(px(height))
                            .child(label("No visible layers"));
                    }
                    center().child(svg(ImageSrc::svg_markup(xml)).w(px(width)).h(px(height)))
                };
                let panel = |title, xml: &str| {
                    center()
                        .gap(px(8.))
                        .flex_1()
                        .child(bold(title))
                        .child(picture(xml))
                };
                match m {
                    1 => row()
                        .flex_1()
                        .gap(px(12.))
                        .child(panel("Version", &before))
                        .child(panel("Current version", &after)),
                    2 => center().flex_1().child(
                        view()
                            .w(px(width))
                            .h(px(height))
                            .when(!before.is_empty(), |v| v.child(picture(&before)))
                            .when(!after.is_empty(), |v| {
                                v.child(
                                    picture(&after)
                                        .absolute()
                                        .top(px(0.))
                                        .left(px(0.))
                                        .opacity(0.5),
                                )
                            }),
                    ),
                    3 => {
                        let ratio = (1600. / w.max(h)).min(1.);
                        let (pw, ph) = (
                            (w * ratio).round().max(1.) as u32,
                            (h * ratio).round().max(1.) as u32,
                        );
                        let area = center().flex_1().gap(px(8.)).test_id("Version pixel map");
                        match diff.get_or_init(|| {
                            difference(&before, &after, pw, ph)
                                .map(|(n, data)| (n, ImageSrc::rgba(pw, ph, data)))
                        }) {
                            None => area.child(label("Version unavailable")),
                            Some((0, _)) => area.child(label("No visual changes")),
                            Some((count, data)) => area
                                .child(
                                    text(format!("{count} px · {pw} × {ph}"))
                                        .text_size(px(11.))
                                        .text_color(rgb(tone(MUTED))),
                                )
                                .child(ui::element::image(data.clone()).w(px(width)).h(px(height))),
                        }
                    }
                    4 => wipe(picture(&before), picture(&after), width, height),
                    _ => panel("Version", &before),
                }
            }))
        }));
    (area, names)
}

#[test]
fn pixel_map_distinguishes_movement_and_identical_images() {
    let svg = r#"<svg xmlns="http://www.w3.org/2000/svg" width="4" height="2"><rect x="0" width="2" height="2"/></svg>"#;
    assert_eq!(difference(svg, svg, 4, 2).unwrap().0, 0);
    assert_eq!(
        difference(svg, &svg.replace("x=\"0\"", "x=\"1\""), 4, 2)
            .unwrap()
            .0,
        4
    );
    assert_eq!(difference("", svg, 4, 2).unwrap().0, 4);
}
