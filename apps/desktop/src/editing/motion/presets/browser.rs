use super::*;

pub(super) fn menu(selected: Signal<Option<Kind>>, quick: Signal<bool>) -> View {
    view()
        .w(px(120.))
        .p(px(6.))
        .rounded(px(12.))
        .bg(rgb(0x222222))
        .shadow_xs()
        .children(KINDS.map(move |k| {
            button()
                .test_id(&format!("Add {}", k.title()))
                .h(px(24.))
                .rounded(px(5.))
                .items_start()
                .px(px(8.))
                .hover(|v| v.bg(rgb(BLUE)))
                .on_press(move || {
                    selected.set(Some(k));
                    quick.set(false)
                })
                .child(
                    row()
                        .gap(px(8.))
                        .child(icon(k.glyph(), 14., 0xffffff))
                        .child(label(k.title()).text_color(rgb(0xffffff))),
                )
        }))
}

fn card(
    title: &'static str,
    src: &'static str,
    pose: [i32; 5],
    list: bool,
    apply: impl Fn() + 'static,
) -> View {
    let hovered = signal(false);
    let [dx, dy, scale, angle, alpha] = pose;
    let value = move |base: f32, target: f32| if hovered.get() { target } else { base };
    let name = row()
        .h(px(if list { 32. } else { 28. }))
        .gap(px(6.))
        .child(icon(src, 16., INK))
        .child(label(title));
    button()
        .test_id(&format!("Preset {title}"))
        .items_start()
        .rounded(px(5.))
        .on_mouse_enter(move |_: &MouseEvent| hovered.set(true))
        .on_mouse_leave(move |_: &MouseEvent| hovered.set(false))
        .on_press(apply)
        .when(!list, |v| {
            v.child(
                center()
                    .w(px(100.))
                    .h(px(100.))
                    .overflow_hidden()
                    .bg(move || rgb(tone(if hovered.get() { LINE } else { GRAY })))
                    .border_1()
                    .border_color(rgb(tone(LINE)))
                    .rounded(px(5.))
                    .child(
                        view()
                            .absolute()
                            .left(move || px(30. + value(0., dx as f32)))
                            .top(move || px(30. + value(0., dy as f32)))
                            .w(px(40.))
                            .h(px(40.))
                            .bg(rgb(tone(PAPER)))
                            .rounded(px(6.))
                            .shadow_md()
                            .rotate(move || deg(value(0., angle as f32)))
                            .scale(move || value(1., scale as f32 / 100.))
                            .opacity(move || value(1., alpha as f32 / 100.))
                            .transition()
                            .duration(320_f32)
                            .ease_out(),
                    ),
            )
        })
        .child(name)
}

pub(super) fn browser(
    ed: Editor,
    i: usize,
    selected: Signal<Option<Kind>>,
    source: Signal<Option<Preset>>,
    quick: Signal<bool>,
) -> View {
    let library = signal(false);
    let list = signal(false);
    let query = signal(String::new());
    let filter = signal(0usize);
    let opened = signal(false);
    let tab = move |name, lib| {
        button()
            .test_id(&format!("Animations {name}"))
            .h(px(24.))
            .px(px(8.))
            .rounded(px(5.))
            .bg(move || rgb(tone(if library.get() == lib { GRAY } else { PAPER })))
            .on_press(move || {
                filter.set(0);
                library.set(lib);
                opened.set(false)
            })
            .child(
                label(name)
                    .text_color(move || rgb(tone(if library.get() == lib { INK } else { MUTED }))),
            )
    };
    let categories = ["All", "Basic", "Enter", "Cycle", "Exit"];
    let rule = || view().h(px(1.)).bg(rgb(tone(LINE)));
    view()
        .test_id("Animation browser")
        .child(
            row()
                .h(px(40.))
                .px(px(8.))
                .child(tab("Custom", false))
                .child(tab("Libraries", true))
                .child(spacer())
                .child(tool("New animation", glyph!("plus"), move || {
                    quick.set(true)
                }))
                .child(tool("Close animations", glyph!("x"), move || {
                    ed.dismiss_popup()
                })),
        )
        .child(rule())
        .child(
            view()
                .px(px(8.))
                .py(px(12.))
                .gap(px(8.))
                .child(
                    row()
                        .gap(px(8.))
                        .child(
                            properties::field()
                                .flex_1()
                                .child(icon(glyph!("search"), 14., INK))
                                .child(
                                    input()
                                        .test_id("Search animations")
                                        .auto_focus(true)
                                        .flex_1()
                                        .text_size(px(11.))
                                        .text_color(rgb(tone(INK)))
                                        .placeholder(tr("Search"))
                                        .on_change(move |s: &str| {
                                            query.set(s.trim().to_lowercase())
                                        }),
                                ),
                        )
                        .child(when(
                            move || !library.get(),
                            move || {
                                dynamic(move || {
                                    tool(
                                        "Animation view",
                                        if list.get() {
                                            glyph!("layout-grid")
                                        } else {
                                            glyph!("list")
                                        },
                                        move || list.update(|v| *v = !*v),
                                    )
                                })
                            },
                        )),
                )
                .child(
                    outline()
                        .test_id("Animation filter")
                        .h(px(24.))
                        .px(px(8.))
                        .on_press(move || opened.update(|v| *v = !*v))
                        .child(
                            text(move || tr(categories[filter.get()]))
                                .text_size(px(11.))
                                .text_color(rgb(tone(INK)))
                                .flex_1(),
                        )
                        .child(down()),
                ),
        )
        .child(rule())
        .child(
            scroll()
                .h(px((window().height.0 - 268.).clamp(90., 364.)))
                .child(dynamic(move || {
                    let q = query.get();
                    let n = filter.get();
                    let show_list = list.get();
                    let matches = |k: Kind| {
                        (n <= 1)
                            && (tr(k.title()).to_lowercase().contains(&q)
                                || k.title().to_lowercase().contains(&q))
                    };
                    let mut items = view().p(px(12.)).gap(px(8.));
                    if library.get() {
                        items = items.child(bold("Animations"));
                        let order = ed.order.get();
                        let entries = ed.layers.with(|ls| {
                            order
                                .into_iter()
                                .filter_map(|j| ls.get(j).map(|l| (j, l)))
                                .filter(|(j, l)| *j != i && !l.style.keys.is_empty())
                                .flat_map(|(j, l)| {
                                    (1..=4).filter_map(move |t| {
                                        pair(l, t).map(|p| (j, l.name.clone(), p))
                                    })
                                })
                                .filter(|(_, name, p)| {
                                    matches(p.kind)
                                        || ((n <= 1) && name.to_lowercase().contains(&q))
                                })
                                .collect::<Vec<_>>()
                        });
                        if entries.is_empty() {
                            return items.child(label("No matching animations"));
                        }
                        return items.children(entries.into_iter().map(move |(j, name, p)| {
                            button()
                                .test_id(&format!("Reuse animation {j} {}", p.kind.track()))
                                .h(px(30.))
                                .items_start()
                                .hover(|v| v.bg(rgb(tone(GRAY))))
                                .on_press(move || {
                                    source.set(Some(p));
                                    selected.set(Some(p.kind))
                                })
                                .child(
                                    row()
                                        .gap(px(6.))
                                        .child(icon(p.kind.glyph(), 14., INK))
                                        .child(
                                            text(format!("{} · {}", name, tr(p.kind.title())))
                                                .number_of_lines(1)
                                                .text_size(px(11.))
                                                .text_color(rgb(tone(INK)))
                                                .flex_1(),
                                        ),
                                )
                        }));
                    }
                    let hits = KINDS
                        .into_iter()
                        .filter(|&k| matches(k))
                        .collect::<Vec<_>>();
                    let mut any = false;
                    if !hits.is_empty() {
                        any = true;
                        items = items.child(row().h(px(20.)).child(bold("Basic")));
                        for chunk in hits.chunks(if show_list { 1 } else { 2 }) {
                            items =
                                items.child(row().gap(px(16.)).children(chunk.iter().map(|&k| {
                                    let pose = match k {
                                        Slide => [40, 0, 100, 0, 100],
                                        Scale => [0, 0, 145, 0, 100],
                                        Rotate => [0, 0, 100, 90, 100],
                                        Size => [0, 0, 65, 0, 100],
                                        Fade => [0, 0, 100, 0, 12],
                                    };
                                    card(k.title(), k.glyph(), pose, show_list, move || {
                                        selected.set(Some(k))
                                    })
                                })));
                        }
                    }
                    for (group, &name) in categories.iter().enumerate().skip(2) {
                        if n != 0 && n != group {
                            continue;
                        }
                        let styles = styles::STYLES
                            .iter()
                            .filter(|s| {
                                s.group == group
                                    && (s.name.to_lowercase().contains(&q)
                                        || tr(s.name).to_lowercase().contains(&q))
                            })
                            .collect::<Vec<_>>();
                        if styles.is_empty() {
                            continue;
                        }
                        any = true;
                        items = items.child(bold(name));
                        for chunk in styles.chunks(if show_list { 1 } else { 2 }) {
                            items =
                                items.child(row().gap(px(16.)).children(chunk.iter().map(|&&s| {
                                    let mut pose = s.pose;
                                    pose[0] /= 3;
                                    pose[1] /= 3;
                                    card(
                                        s.name,
                                        glyph!("mode-motion"),
                                        pose,
                                        show_list,
                                        move || {
                                            if let Err(e) = styles::apply_selection(ed, s) {
                                                ed.notify(e)
                                            }
                                        },
                                    )
                                })));
                        }
                    }
                    if !any {
                        return items.child(label("No matching animations"));
                    }
                    items
                })),
        )
        .child(when(
            move || opened.get(),
            move || {
                view()
                    .absolute()
                    .top(px(110.))
                    .left(px(8.))
                    .w(px(224.))
                    .rounded(px(8.))
                    .bg(rgb(0x222222))
                    .p(px(6.))
                    .children(
                        categories
                            .into_iter()
                            .take(if library.get() { 2 } else { 5 })
                            .enumerate()
                            .map(move |(n, title)| {
                                button()
                                    .test_id(&format!("Filter {title}"))
                                    .h(px(24.))
                                    .rounded(px(5.))
                                    .items_start()
                                    .px(px(8.))
                                    .hover(|v| v.bg(rgb(BLUE)))
                                    .on_press(move || {
                                        filter.set(n);
                                        opened.set(false)
                                    })
                                    .bg(move || {
                                        rgb(if filter.get() == n {
                                            0x0d8ce9
                                        } else {
                                            0x222222
                                        })
                                    })
                                    .child(
                                        row()
                                            .gap(px(4.))
                                            .child(icon(glyph!("check"), 12., 0xffffff).opacity(
                                                move || if filter.get() == n { 1_f32 } else { 0. },
                                            ))
                                            .child(label(title).text_color(rgb(0xffffff))),
                                    )
                            }),
                    )
            },
        ))
}
