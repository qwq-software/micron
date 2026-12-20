use super::*;

pub fn manage(ed: Editor) -> View {
    let close = move || ed.popup.set("");
    let all = signal(false);
    let query = signal(String::new());
    let c = ed.catalog;
    let nav = move |title, glyph, browse| {
        row()
            .test_id(if browse {
                "library-browse"
            } else {
                "library-current"
            })
            .h(px(28.))
            .gap(px(8.))
            .px(px(6.))
            .rounded(px(5.))
            .bg(move || rgb(tone(if all.get() == browse { GRAY } else { PAPER })))
            .hover(|s| s.bg(rgb(tone(GRAY))))
            .on_press(move || all.set(browse))
            .child(icon(glyph, 15., INK))
            .child(label(title))
    };
    let sidebar = view()
        .w(move || px(if window().width.0 < 760. { 158. } else { 200. }))
        .p(px(8.))
        .gap(px(5.))
        .border_r_1()
        .border_color(rgb(tone(LINE)))
        .child(
            outline()
                .h(px(26.))
                .px(px(5.))
                .gap(px(4.))
                .mb(px(8.))
                .bg(rgb(tone(GRAY)))
                .focus_within(|s| s.border_color(rgb(BLUE)))
                .child(icon(glyph!("search"), 14., MUTED))
                .child(
                    input()
                        .test_id("library-search")
                        .flex_1()
                        .auto_focus(true)
                        .text_size(px(11.))
                        .text_color(rgb(tone(INK)))
                        .placeholder(tr("Search all libraries"))
                        .on_change(move |s: &str| query.set(s.trim().to_lowercase())),
                ),
        )
        .child(nav("This file", glyph!("book"), false))
        .child(divider().my(px(6.)))
        .child(
            label("Browse libraries")
                .text_color(rgb(tone(MUTED)))
                .ml(px(6.))
                .mb(px(4.)),
        )
        .child(nav("UI kits", glyph!("components"), true))
        .child(divider().my(px(6.)))
        .child(local::picker(ed));
    let main = view()
        .flex_1()
        .p(px(16.))
        .gap(px(12.))
        .child(
            row()
                .gap(px(8.))
                .bg(rgb(tone(GRAY)))
                .rounded(px(6.))
                .p(px(12.))
                .child(icon(glyph!("book"), 16., INK))
                .child(bold("Local libraries").flex_1())
                .when(c.configured, |v| {
                    v.child(
                        primary_button()
                            .test_id("Import catalog")
                            .h(px(26.))
                            .px(px(10.))
                            .on_press(move || c.import(ed))
                            .child(label("Import…").text_color(rgb(PAPER))),
                    )
                    .child(
                        outline()
                            .bg(rgb(tone(PAPER)))
                            .h(px(26.))
                            .px(px(10.))
                            .on_press(move || c.refresh())
                            .child(label("Refresh")),
                    )
                }),
        )
        .child(c.notice())
        .child(dynamic(move || {
            bold(if all.get() {
                "UI kits"
            } else {
                "Libraries added to this file"
            })
        }))
        .child(scroll().flex_1().child(dynamic(move || {
            let data = c.data.get();
            let q = query.get();
            let mut list = view();
            let mut found = false;
            for (index, kit) in data.kits.iter().enumerate() {
                let name = kit.name.clone();
                let enabled = c.enabled(&name);
                if !(all.get() || enabled) || !name.to_lowercase().contains(&q) {
                    continue;
                }
                found = true;
                let count = kit.items.len();
                let caption = locale::components(count);
                list = list.child(
                    row()
                        .h(px(74.))
                        .gap(px(12.))
                        .child(
                            center()
                                .w(px(100.))
                                .h(px(56.))
                                .rounded(px(5.))
                                .bg(rgb(tone(GRAY)))
                                .when(!kit.items.is_empty(), |v| {
                                    v.child(assets::thumbnail(&kit.items[0].layers(0), 90., 46.))
                                }),
                        )
                        .child(
                            view()
                                .flex_1()
                                .gap(px(4.))
                                .child(
                                    text(name.clone())
                                        .text_size(px(13.))
                                        .text_color(rgb(tone(INK)))
                                        .number_of_lines(1),
                                )
                                .child(
                                    text(caption)
                                        .text_size(px(11.))
                                        .text_color(rgb(tone(MUTED))),
                                ),
                        )
                        .child(
                            outline()
                                .test_id(&format!("library-toggle-{index}"))
                                .justify_center()
                                .w(px(78.))
                                .h(px(24.))
                                .hover(|s| s.bg(rgb(tone(GRAY))))
                                .child(label(if enabled { "Remove" } else { "Add" }))
                                .on_press(move || {
                                    if c.set_kit(&name, !enabled).is_err() {
                                        ed.popup.set("Cannot save installation");
                                    }
                                }),
                        ),
                );
            }
            if found || !c.status.get().is_empty() {
                return list;
            }
            center()
                .pt(px(48.))
                .gap(px(10.))
                .child(icon(glyph!("book"), 28., MUTED))
                .child(
                    label(if !q.is_empty() {
                        "No matching libraries"
                    } else if data.kits.is_empty() {
                        "Import a catalog to browse UI kits"
                    } else {
                        "No libraries added"
                    })
                    .text_color(rgb(tone(MUTED))),
                )
                .when(!data.kits.is_empty() && !all.get(), |v| {
                    v.child(
                        button()
                            .p(px(6.))
                            .on_press(move || all.set(true))
                            .child(label("Browse libraries").text_color(rgb(tone(BLUE)))),
                    )
                })
        })));
    center()
        .absolute()
        .w_full()
        .h_full()
        .child(
            view()
                .absolute()
                .w_full()
                .h_full()
                .bg(rgba(0x00000008))
                .on_press(close),
        )
        .child(
            view()
                .test_id("library-manager")
                .w(move || px((window().width.0 - 32.).clamp(1., 950.)))
                .h(move || px((window().height.0 - 32.).clamp(1., 640.)))
                .rounded(px(12.))
                .bg(rgb(tone(PAPER)))
                .shadow_xl()
                .child(
                    row()
                        .h(px(40.))
                        .pl(px(16.))
                        .pr(px(8.))
                        .child(bold("Manage libraries"))
                        .child(spacer())
                        .child(
                            button()
                                .test_id("Close libraries")
                                .w(px(26.))
                                .h(px(26.))
                                .on_press(close)
                                .child(icon(glyph!("x"), 16., INK)),
                        ),
                )
                .child(divider())
                .child(view().flex_1().flex_row().child(sidebar).child(main)),
        )
}
