use super::*;

const FILTERS: [&str; 4] = ["Recents and saved", "Recents", "Saved", "Installed"];

pub(super) fn panel(ed: Editor) -> View {
    let query = signal(String::new());
    let filter = signal(0usize);
    let menu = signal(false);
    let tools = signal(false);
    view()
        .test_id("Dev plugins")
        .pb(px(24.))
        .child(
            row()
                .h(px(40.))
                .pl(px(16.))
                .pr(px(8.))
                .gap(px(8.))
                .child(icon(glyph!("search"), 14., MUTED))
                .child(
                    input()
                        .flex_1()
                        .test_id("Search plugins")
                        .placeholder(tr("Search all plugins"))
                        .text_color(rgb(tone(INK)))
                        .text_size(px(11.))
                        .on_change(move |s: &str| query.set(s.to_owned())),
                )
                .child(
                    button()
                        .test_id("Plugin options")
                        .tooltip(tip("More"))
                        .w(px(24.))
                        .h(px(24.))
                        .child(icon(glyph!("plugin-options"), 16., INK))
                        .on_press(move || {
                            menu.set(false);
                            tools.update(|v| *v = !*v)
                        }),
                ),
        )
        .child(divider())
        .child(when(
            move || tools.get(),
            move || {
                let mut options = view().px(px(8.)).py(px(4.)).child(
                    button()
                        .test_id("Dev run file")
                        .h(px(28.))
                        .items_start()
                        .px(px(8.))
                        .on_press(move || {
                            tools.set(false);
                            chrome::run(ed, "Run plugin…")
                        })
                        .child(label("Run plugin…")),
                );
                if ed.catalog.configured {
                    options = options.child(
                        button()
                            .h(px(28.))
                            .items_start()
                            .px(px(8.))
                            .on_press(move || {
                                tools.set(false);
                                ed.catalog.import(ed)
                            })
                            .child(label("Import plugin…")),
                    );
                }
                options.child(divider())
            },
        ))
        .child(
            row().px(px(8.)).pt(px(12.)).child(
                outline()
                    .test_id("Plugin filter")
                    .h(px(24.))
                    .px(px(8.))
                    .gap(px(10.))
                    .hover(|v| v.bg(rgb(tone(GRAY))))
                    .on_press(move || {
                        tools.set(false);
                        menu.update(|v| *v = !*v)
                    })
                    .child(dynamic(move || label(FILTERS[filter.get()])))
                    .child(down()),
            ),
        )
        .child(when(
            move || menu.get(),
            move || {
                view()
                    .mx(px(8.))
                    .p(px(4.))
                    .rounded(px(8.))
                    .bg(rgb(tone(PAPER)))
                    .shadow_md()
                    .children(FILTERS.into_iter().enumerate().map(move |(i, name)| {
                        button()
                            .test_id(
                                [
                                    "All plugins",
                                    "Recent plugins",
                                    "Saved plugins",
                                    "Installed plugins",
                                ][i],
                            )
                            .h(px(26.))
                            .px(px(6.))
                            .flex_row()
                            .justify_start()
                            .gap(px(6.))
                            .child(
                                icon(glyph!("check"), 14., INK).opacity(if filter.get() == i {
                                    1.
                                } else {
                                    0.
                                }),
                            )
                            .child(label(name))
                            .on_press(move || {
                                filter.set(i);
                                menu.set(false)
                            })
                    }))
            },
        ))
        .child(ed.catalog.notice())
        .child(dynamic(move || {
            results(ed, filter.get(), &query.get().trim().to_lowercase())
        }))
}

// Quick access is independent of the source list. Saving a plugin never
// changes its installation state or makes it executable.
fn sections(filter: usize, recent: bool, saved: bool, installed: bool) -> [bool; 4] {
    [
        recent && matches!(filter, 0 | 1),
        saved && matches!(filter, 0 | 2),
        installed && matches!(filter, 0 | 3),
        filter == 0 && !installed,
    ]
}

fn results(ed: Editor, filter: usize, query: &str) -> View {
    let catalog = ed.catalog;
    let data = catalog.data.get();
    let recent = catalog.recent.get();
    let mut groups: [Vec<_>; 4] = Default::default();
    for t in &data.tools {
        let Some(plugin) = &t.plugin else { continue };
        if !query.is_empty()
            && ![&t.name, &t.author, &plugin.description, &t.category]
                .iter()
                .any(|s| s.to_lowercase().contains(query))
        {
            continue;
        }
        let installed = catalog.installed(t);
        let saved = catalog.plugin_saved(t);
        let rank = recent
            .iter()
            .position(|&id| id == t.action)
            .filter(|_| installed);
        for (group, visible) in sections(filter, rank.is_some(), saved, installed)
            .into_iter()
            .enumerate()
        {
            if visible {
                groups[group].push((rank, t, installed, saved));
            }
        }
    }
    groups[0].sort_by_key(|item| item.0);
    let mut entries = view();
    let mut empty = true;
    for (group, items) in groups.into_iter().enumerate() {
        if items.is_empty() {
            continue;
        }
        if !empty {
            entries = entries.child(divider())
        }
        empty = false;
        let title = ["Recents", "Saved", "From installed", "Imported"][group];
        let heading = if group >= 2 {
            bold(title)
        } else {
            label(title).text_color(rgb(tone(MUTED)))
        };
        entries = entries
            .child(
                row()
                    .h(px(36.))
                    .px(px(16.))
                    .child(heading)
                    .child(spacer())
                    .when(group == 2, |v| v.child(icon(glyph!("folder"), 16., INK))),
            )
            .child(
                view().pb(px(8.)).children(
                    items
                        .into_iter()
                        .map(|(_, t, installed, saved)| entry(ed, t, installed, saved, group)),
                ),
            );
    }
    entries.when(empty, |v| {
        v.child(
            center()
                .py(px(32.))
                .gap(px(10.))
                .child(icon(glyph!("nav-tools"), 22., MUTED))
                .child(
                    label(if !query.is_empty() {
                        "No results"
                    } else if filter == 2 {
                        "No saved plugins"
                    } else if filter == 0 {
                        "No plugins available"
                    } else {
                        "No results"
                    })
                    .text_color(rgb(tone(MUTED))),
                ),
        )
    })
}

fn entry(ed: Editor, t: &catalog::Tool, installed: bool, saved: bool, group: usize) -> View {
    let details = group >= 2;
    let action = t.action;
    let catalog = ed.catalog;
    let tool = move || catalog.tool(action - micron_catalog::EXTERNAL);
    let opened = signal(false);
    let toggle = move || {
        if let Some(t) = tool()
            && catalog.toggle_saved(&t).is_err()
        {
            ed.notify("Cannot save installation")
        }
    };
    let install = move || {
        if let Some(t) = tool()
            && catalog.set_plugin(&t, !installed).is_err()
        {
            ed.notify("Cannot save installation")
        }
    };
    let run = move || {
        if installed {
            panels::tool(ed, action)
        } else {
            install()
        }
    };
    let mut info = view().flex_1().gap(px(3.)).child(
        text(t.name.clone())
            .number_of_lines(1)
            .font_weight(FontWeight::MEDIUM)
            .text_size(px(11.))
            .text_color(rgb(tone(INK))),
    );
    if details && let Some(p) = &t.plugin {
        for s in [&p.description, &t.author] {
            if !s.is_empty() {
                info = info.child(
                    text(s.clone())
                        .number_of_lines(1)
                        .text_size(px(11.))
                        .text_color(rgb(tone(MUTED))),
                )
            }
        }
    }
    let save = if saved {
        "Remove from saved"
    } else {
        "Save plugin"
    };
    view()
        .mx(px(8.))
        .child(
            row()
                .rounded(px(6.))
                .px(px(8.))
                .h(px(if details { 68. } else { 44. }))
                .hover(|s| s.bg(rgb(tone(GRAY))))
                .child(
                    row()
                        .test_id(&format!("dev-plugin-{group}-{action}"))
                        .tooltip(tip(if installed { "Run" } else { "Install" }))
                        .h_full()
                        .flex_1()
                        .gap(px(10.))
                        .on_press(run)
                        .child(panels::tool_icon(t, 24.))
                        .child(info),
                )
                .child(
                    button()
                        .test_id(&format!("plugin-menu-{group}-{action}"))
                        .w(px(24.))
                        .h(px(24.))
                        .tooltip(tip("More"))
                        .on_press(move || opened.update(|v| *v = !*v))
                        .child(icon(glyph!("dots"), 16., INK)),
                )
                .when(saved, |v| {
                    v.child(
                        button()
                            .w(px(20.))
                            .h(px(24.))
                            .tooltip(tip(save))
                            .on_press(toggle)
                            .child(icon(glyph!("plugin-bookmark"), 14., INK)),
                    )
                }),
        )
        .child(when(
            move || opened.get(),
            move || {
                let option = |name| {
                    button()
                        .h(px(26.))
                        .items_start()
                        .px(px(8.))
                        .child(label(name))
                };
                view()
                    .rounded(px(6.))
                    .p(px(4.))
                    .bg(rgb(tone(PAPER)))
                    .shadow_md()
                    .child(
                        option(if installed { "Run" } else { "Install" }).on_press(move || {
                            opened.set(false);
                            run()
                        }),
                    )
                    .child(
                        option(save)
                            .test_id(&format!("save-dev-plugin-{group}-{action}"))
                            .on_press(toggle),
                    )
                    .when(installed, |v| {
                        v.child(option("Uninstall").on_press(install))
                    })
            },
        ))
}

#[test]
fn source_membership_is_independent_of_saved_and_recent_filters() {
    assert_eq!(
        sections(0, false, false, false),
        [false, false, false, true]
    );
    assert_eq!(sections(0, true, true, true), [true, true, true, false]);
    assert_eq!(sections(2, false, true, false), [false, true, false, false]);
    assert_eq!(sections(3, false, true, false), [false; 4]);
    assert_eq!(sections(3, false, true, true), [false, false, true, false]);
}
