use super::*;

pub(crate) fn thumbnail(layers: &[Layer], width: f32, height: f32) -> View {
    scaled_thumbnail(layers, move || width, move || height)
}
// Resize the SVG surface without rebuilding component markup on panel drags.
fn scaled_thumbnail(
    layers: &[Layer],
    width: impl Fn() -> f32 + Copy + 'static,
    height: impl Fn() -> f32 + Copy + 'static,
) -> View {
    let frame = center().w(move || px(width())).h(move || px(height()));
    if let Ok((xml, w, h)) = export::thumbnail(layers, 1, None) {
        let scale = move || (width() / w.max(1) as f32).min(height() / h.max(1) as f32);
        frame.child(
            svg(ImageSrc::svg_markup(&export::preview_markup(xml)))
                .w(move || px(w as f32 * scale()))
                .h(move || px(h as f32 * scale())),
        )
    } else {
        frame.child(icon(glyph!("components"), 20., MUTED))
    }
}

fn folder(name: String, layers: &[Layer], action: impl Fn() + 'static) -> View {
    row()
        .h(px(66.))
        .gap(px(8.))
        .rounded(px(6.))
        .hover(|v| v.bg(rgb(tone(GRAY))))
        .on_press(action)
        .child(
            center()
                .w(px(58.))
                .h(px(58.))
                .rounded(px(5.))
                .border_1()
                .border_color(rgb(tone(LINE)))
                .bg(rgb(tone(GRAY)))
                .child(thumbnail(layers, 48., 48.)),
        )
        .child(
            text(name)
                .flex_1()
                .number_of_lines(1)
                .text_size(px(11.))
                .text_color(rgb(tone(INK))),
        )
        .child(icon(glyph!("chevron-right"), 12., MUTED))
}

const KIT_GAP: f32 = 16.;
const MIN_CARD: f32 = 160.;

fn cover_width(available: f32, grid: bool) -> f32 {
    if grid && available >= MIN_CARD * 2. + KIT_GAP {
        (available - KIT_GAP) / 2.
    } else {
        available.max(1.)
    }
}

fn card(
    ed: Editor,
    samples: Vec<Vec<Layer>>,
    title: String,
    count: usize,
    accent: u32,
    action: impl Fn() + 'static,
) -> View {
    // Rail, right border and horizontal padding are outside the card grid.
    let width = move || {
        cover_width(
            ed.left_width() - ed.rail_width() - 1. - 32.,
            ed.catalog.grid.get(),
        )
    };
    let mut cover = center()
        .test_id("kit-cover")
        .h(move || px(width() * 9. / 16.))
        .overflow_hidden()
        .gap(px(4.))
        .rounded(px(6.))
        .bg(rgb(tone(GRAY)))
        .border_1()
        .border_color(rgb(tone(GRAY)))
        .mb(px(6.))
        .hover(|v| v.border_color(rgb(tone(BLUE))));
    if samples.is_empty() {
        cover = cover.child(icon(glyph!("components"), 28., MUTED));
    } else {
        let cols = samples.len().min(3);
        let rows = samples.len().div_ceil(cols) as f32;
        let cell_width = move || (width() - 8.) / cols as f32 - 8.;
        let cell_height = move || (width() * 9. / 16. - 12.) / rows - 4.;
        for group in samples.chunks(cols) {
            let mut line = row().gap(px(4.)).justify_center();
            for sample in group {
                line = line.child(
                    center()
                        .rounded(px(5.))
                        .bg(rgb(tone(PAPER)))
                        .p(px(2.))
                        .child(scaled_thumbnail(sample, cell_width, cell_height)),
                );
            }
            cover = cover.child(line)
        }
    }
    {
        let color = accent;
        cover = cover.child(
            view()
                .absolute()
                .bottom(px(0.))
                .left(px(0.))
                .right(px(0.))
                .h(px(3.))
                .rounded(px(2.))
                .bg(rgb(color)),
        );
    }
    view()
        .w(move || px(width()))
        .gap(px(2.))
        .mb(px(12.))
        .on_press(action)
        .child(cover)
        .child(
            row()
                .gap(px(4.))
                .child(
                    text(title)
                        .flex_1()
                        .number_of_lines(1)
                        .text_size(px(11.))
                        .text_color(rgb(tone(INK))),
                )
                .child(icon(glyph!("book"), 12., MUTED)),
        )
        .child(
            text(locale::components(count))
                .text_size(px(11.))
                .text_color(rgb(tone(MUTED))),
        )
}
pub fn assets(ed: Editor) -> View {
    let q = signal(String::new());
    let section = ed.catalog.section;
    let page = ed.catalog.page;
    let grid = ed.catalog.grid;
    view()
        .flex_1()
        .px(px(16.))
        .child(
            row()
                .h(px(48.))
                .child(bold("Assets").text_size(px(12.)))
                .child(spacer())
                .child(
                    button()
                        .test_id("Libraries")
                        .w(px(24.))
                        .h(px(24.))
                        .on_press(move || ed.popup.set("Libraries"))
                        .child(icon(glyph!("book"), 16., INK)),
                ),
        )
        .child(
            row()
                .gap(px(8.))
                .child(
                    outline()
                        .test_id("asset-search-frame")
                        .flex_1()
                        .h(px(24.))
                        .bg(rgb(tone(GRAY)))
                        .border_color(rgb(tone(GRAY)))
                        .focus_within(|v| v.border_color(rgb(BLUE)))
                        .px(px(5.))
                        .gap(px(4.))
                        .child(icon(glyph!("search"), 14., INK))
                        .child(
                            input()
                                .text_color(rgb(tone(INK)))
                                .flex_1()
                                .text_size(px(11.))
                                .auto_focus(true)
                                .test_id("asset-search")
                                .placeholder(move || {
                                    tr(if section.get().is_some() {
                                        "Search in this library"
                                    } else {
                                        "Search all libraries"
                                    })
                                })
                                .value(move || q.get())
                                .on_change(move |s: &str| q.set(s.into())),
                        ),
                )
                .child(
                    button()
                        .test_id("Asset view")
                        .tooltip(tip("Asset view"))
                        .w(px(24.))
                        .h(px(24.))
                        .bg(move || {
                            rgb(tone(if ed.popup.get() == "Asset filters" {
                                SELECT
                            } else {
                                PAPER
                            }))
                        })
                        .on_press(move || ed.popup.set("Asset filters"))
                        .child(dynamic(move || {
                            icon(
                                glyph!("adjustments"),
                                16.,
                                if ed.popup.get() == "Asset filters" {
                                    BLUE
                                } else {
                                    INK
                                },
                            )
                        })),
                ),
        )
        .child(ed.catalog.notice())
        .child(scroll().flex_1().child(dynamic(move || {
            let data = ed.catalog.data.get();
            let kits = &data.kits;
            let query = q.get().trim().to_lowercase();
            let lib = section.get();
            let pg = page.get();
            let mut body = view().pt(px(14.)).gap(px(8.));
            if lib.is_none() && query.is_empty() {
                body = body.child(bold("All libraries").mb(px(10.)));
                let mut cards = Vec::new();
                for (n, kit) in kits.iter().enumerate() {
                    if !ed.catalog.enabled(&kit.name) {
                        continue;
                    }
                    cards.push(card(
                        ed,
                        kit.items.iter().take(6).map(|a| a.layers(0)).collect(),
                        kit.name.clone(),
                        kit.items.len(),
                        kit.color,
                        move || section.set(Some(n)),
                    ));
                }
                if !cards.is_empty() {
                    body = body
                        .child(divider())
                        .child(bold("UI kits").my(px(10.)))
                        .child(
                            view()
                                .flex_row()
                                .flex_wrap()
                                .gap(px(KIT_GAP))
                                .children(cards),
                        );
                }
                return body.child(
                    outline()
                        .h(px(24.))
                        .justify_center()
                        .on_press(move || ed.popup.set("Libraries"))
                        .test_id("Manage libraries")
                        .tooltip(tip("Manage libraries"))
                        .child(label("Manage libraries")),
                );
            }
            let searching = !query.is_empty();
            let kit = lib.and_then(|n| kits.get(n));
            let mut groups = Vec::new();
            if let Some(k) = kit
                && k.items.iter().any(|a| !a.category.trim().is_empty())
            {
                for asset in &k.items {
                    if !groups.contains(&asset.folder()) {
                        groups.push(asset.folder())
                    }
                }
            }
            let current = pg.filter(|_| !searching && ed.catalog.folders.get());
            let group = current.and_then(|n| groups.get(n).copied());
            body = body.child(
                row()
                    .gap(px(6.))
                    .h(px(24.))
                    .test_id("asset-back")
                    .tooltip(tip("Back"))
                    .on_press(move || {
                        q.set(String::new());
                        if searching {
                            return;
                        }
                        if pg.is_some() {
                            page.set(None)
                        } else {
                            section.set(None)
                        }
                    })
                    .child(icon(glyph!("chevron-right"), 14., INK).rotate(deg(180.)))
                    .child(
                        text(match lib {
                            Some(_) if group.is_some() => {
                                locale::translate(group.unwrap()).to_owned()
                            }
                            Some(k) => kits.get(k).map(|k| k.name.clone()).unwrap_or_default(),
                            None => tr("All libraries").to_owned(),
                        })
                        .text_color(rgb(tone(INK)))
                        .text_size(px(11.)),
                    ),
            );
            if ed.catalog.folders.get()
                && pg.is_none()
                && !searching
                && let Some(k) = kit
                && !groups.is_empty()
            {
                for (i, &name) in groups.iter().enumerate() {
                    if let Some(a) = k.items.iter().find(|a| a.folder() == name) {
                        body = body.child(folder(
                            locale::translate(name).into(),
                            &a.layers(0),
                            move || page.set(Some(i)),
                        ))
                    }
                }
                return body;
            }
            let mut cells = vec![];
            let tile = move |name: String,
                             id: String,
                             preview: Vec<Layer>,
                             source: playground::Source,
                             action: Box<dyn Fn()>| {
                let large = grid.get();

                let preview_button = button()
                    .test_id(&format!("try-{id}"))
                    .w(px(22.))
                    .h(px(22.))
                    .rounded(px(5.))
                    .bg(rgb(tone(PAPER)))
                    .on_press(move || playground::open(ed, source.clone()))
                    .child(icon(glyph!("eye"), 14., PURPLE));
                row()
                    .flex_1()
                    .when(large, |v| v.flex_col())
                    .child(
                        row()
                            .test_id(&id)
                            .on_press(action)
                            .when(large, |v| v.flex_col().justify_center())
                            .flex_1()
                            .h(px(if large { 94. } else { 40. }))
                            .rounded(px(6.))
                            .gap(px(6.))
                            .hover(|v| v.bg(rgb(tone(SELECT))))
                            .child(
                                center()
                                    .rounded(px(5.))
                                    .bg(rgb(tone(GRAY)))
                                    .w(px(if large { 86. } else { 32. }))
                                    .h(px(if large { 64. } else { 32. }))
                                    .child(thumbnail(
                                        &preview,
                                        if large { 74. } else { 26. },
                                        if large { 52. } else { 24. },
                                    )),
                            )
                            .child(
                                text(name)
                                    .text_size(px(11.))
                                    .text_color(rgb(tone(INK)))
                                    .number_of_lines(1)
                                    .when(large, |v| v.w(px(84.)))
                                    .when(!large, |v| v.flex_1()),
                            ),
                    )
                    .child(preview_button.when(large, |v| v.absolute().right(px(0.)).top(px(0.))))
            };
            if lib.is_none() && searching {
                let ids = ed
                    .order
                    .get()
                    .into_iter()
                    .rev()
                    .filter(|&i| {
                        let l = ed.get(i);
                        l.component && !l.instance && l.name.to_lowercase().contains(&query)
                    })
                    .collect::<Vec<_>>();

                let mut children = std::collections::HashMap::<usize, Vec<usize>>::new();
                ed.layers.with(|layers| {
                    ed.order.with(|order| {
                        for &id in order {
                            if let Some(p) = layers[id].parent
                                && layers[id].visible
                            {
                                children.entry(p).or_default().push(id);
                            }
                        }
                    })
                });
                let local = |root: usize| {
                    let root = variants::default_member(ed, root).unwrap_or(root);
                    let mut live = vec![root];
                    let mut n = 0;
                    while n < live.len() {
                        if let Some(ids) = children.get(&live[n]) {
                            live.extend_from_slice(ids);
                        }
                        n += 1;
                    }
                    export::compact_selection(ed, &live)
                };

                for i in ids {
                    let layer = ed.get(i);
                    cells.push(tile(
                        layer.name.clone(),
                        format!("asset-{i}"),
                        local(i),
                        playground::Source::Local(i),
                        Box::new(move || {
                            let mut l = ed.get(i);
                            l.source = Some(i);
                            insert(ed, l)
                        }),
                    ))
                }
            }
            for (n, k) in kits.iter().enumerate() {
                if !ed.catalog.enabled(&k.name) || lib.is_some_and(|j| j != n) {
                    continue;
                }
                for asset in k.items.iter().cloned() {
                    if group.is_some_and(|g| g != asset.folder()) {
                        continue;
                    }
                    if !format!(
                        "{} {} {} {}",
                        k.name,
                        asset.name,
                        asset.category,
                        locale::translate(&asset.category)
                    )
                    .to_lowercase()
                    .contains(&query)
                    {
                        continue;
                    }
                    cells.push(tile(
                        asset.name.clone(),
                        format!("kit-{n}-{}", asset.name),
                        asset.layers(0),
                        playground::Source::Kit(asset.clone()),
                        Box::new(move || asset.insert(ed)),
                    ))
                }
            }
            if cells.is_empty() {
                return body.child(label("No matching components"));
            }
            let cols = if grid.get() {
                ((ed.left_width() - 90.) / 94.).floor().max(1.) as usize
            } else {
                1
            };
            let mut items = cells.into_iter();
            while items.len() > 0 {
                let mut line = row().gap(px(6.));
                for _ in 0..cols {
                    line = line.child(items.next().unwrap_or_else(spacer))
                }
                body = body.child(line)
            }
            body
        })))
}
