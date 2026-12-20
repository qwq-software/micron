use crate::*;
pub fn logo(ed: Editor) -> View {
    button()
        .test_id("Main menu")
        .tooltip(tip("Main menu"))
        .w(px(32.))
        .h(px(32.))
        .bg(move || {
            rgb(tone(if ed.popup.get() == "Main menu" {
                SELECT
            } else {
                PAPER
            }))
        })
        .on_press(move || ed.popup.set("Main menu"))
        .child(brand_mark())
}
fn name(ed: Editor) -> Text {
    text(move || ed.title.get())
        .font_family("Inter")
        .text_size(px(13.))
        .font_weight(FontWeight::MEDIUM)
        .text_color(rgb(tone(INK)))
        .number_of_lines(1)
}
pub fn floating(ed: Editor) -> View {
    row()
        .absolute()
        .top(px(12.))
        .left(px(12.))
        .rounded(px(13.))
        .shadow_xs()
        .bg(rgb(tone(PAPER)))
        .h(px(48.))
        .px(px(8.))
        .gap(px(12.))
        .pr(px(15.))
        .child(logo(ed))
        .child(
            row()
                .test_id("Expand UI")
                .tooltip(tip("Expand UI"))
                .gap(px(13.))
                .on_press(move || ed.minimized.set(false))
                .child(name(ed))
                .child(icon(glyph!("layout-sidebar"), 18., INK)),
        )
}
pub fn title(ed: Editor) -> AnyElement {
    dynamic(move || {
        if !ed.naming.get() {
            return row()
                .test_id("file-title")
                .gap(px(4.))
                .child(
                    button()
                        .test_id("edit-title")
                        .tooltip(tip("Rename file"))
                        .on_press(move || ed.naming.set(true))
                        .child(name(ed).when(ed.title.get().chars().count() > 16, |v| {
                            v.w(move || px((ed.left_width() - 165.).max(132.)))
                        })),
                )
                .child(
                    button()
                        .test_id("file-options")
                        .tooltip(tip("File menu"))
                        .bg(move || {
                            rgb(tone(if ed.popup.get() == "File menu" {
                                SELECT
                            } else {
                                PAPER
                            }))
                        })
                        .w(px(24.))
                        .h(px(24.))
                        .on_press(move |e: &PressEvent| {
                            ed.cursor.set((e.page_position.x.0, e.page_position.y.0));
                            ed.popup.set("File menu")
                        })
                        .child(down()),
                );
        }
        let draft = signal(ed.title.get());
        let commit = move || {
            if !ed.naming.get() {
                return;
            }
            let s = draft.get().trim().to_owned();
            ed.naming.set(false);
            if !s.is_empty() && ed.title.get() != s {
                ed.checkpoint();
                ed.title.set(s)
            }
        };
        outline()
            .border_color(rgb(BLUE))
            .h(px(24.))
            .w(move || px((ed.left_width() - 127.).max(170.)))
            .child(
                input()
                    .text_color(rgb(tone(INK)))
                    .flex_1()
                    .test_id("rename-file")
                    .text_size(px(13.))
                    .auto_focus(true)
                    .text_color(rgb(tone(INK)))
                    .pl(px(4.))
                    .default_value(ed.title.get())
                    .selection_color(rgb(0x008cff))
                    .select_text_on_focus(true)
                    .on_change(move |s: &str| draft.set(s.into()))
                    .on_submit(move |_: &str| commit())
                    .on_blur(commit),
            )
    })
}
pub(crate) const GROUPS: &[(&str, &[&str])] = &[
    ("Back to files", &[]),
    ("Actions…", &[]),
    (
        "File",
        &[
            "Rename file",
            "Open project…",
            "Save project as…",
            "Export PNG",
            "Export JPEG",
            "Export SVG",
            "Export PDF",
            "Export HTML",
        ],
    ),
    (
        "Edit",
        &[
            "Undo",
            "Redo",
            "Cut",
            "Copy",
            "Paste",
            "Paste over selection",
            "Paste to replace",
            "Copy properties",
            "Paste properties",
            "Duplicate",
            "Select all",
            "Invert selection",
            "Select matching layers",
            "Select all with same properties",
            "Select all with same fill",
            "Select all with same stroke",
            "Select all with same effect",
            "Select all with same text properties",
            "Select all with same font",
            "Select all instances",
            "Delete",
        ],
    ),
    (
        "View",
        &[
            "Zoom in",
            "Zoom out",
            "Zoom to fit",
            "Zoom to selection",
            "Minimize UI",
            "Present",
        ],
    ),
    (
        "Object",
        &[
            "Group selection",
            "Ungroup",
            "Lock / Unlock",
            "Show / Hide",
            "Resize to fit",
            "Add auto layout",
            "Create component",
        ],
    ),
    ("Text", &["Text tool", "Bold", "Uppercase", "Lowercase"]),
    (
        "Arrange",
        &[
            "Bring forward",
            "Bring to front",
            "Send backward",
            "Send to back",
            "Align left",
            "Align horizontal centers",
            "Align right",
            "Align top",
            "Align vertical centers",
            "Align bottom",
            "Tidy up",
            "Pack horizontal",
            "Pack vertical",
            "Distribute horizontally",
            "Distribute vertically",
            "Distribute left",
            "Distribute horizontal centers",
            "Distribute right",
            "Distribute top",
            "Distribute vertical centers",
            "Distribute bottom",
        ],
    ),
    (
        "Vector",
        &[
            "Pen",
            "Pencil",
            "Line",
            "Union",
            "Subtract",
            "Intersect",
            "Exclude",
            "Use as mask",
            "Flip horizontal",
            "Flip vertical",
            "Copy as SVG",
        ],
    ),
    ("Run plugin…", &[]),
    (
        "Preferences",
        &[
            "Settings",
            "Nudge amount…",
            "Snap to objects",
            "Snap to pixel grid",
            "Toggle pages",
            "Toggle sidebar",
        ],
    ),
    ("Libraries", &[]),
    ("Open in desktop app", &[]),
    ("Help", &["Keyboard shortcuts", "MCP"]),
];
pub fn available(_ed: Editor, s: &str) -> bool {
    s != "Open in desktop app"
}
pub fn run(ed: Editor, s: &'static str) {
    if !available(ed, s) {
        return;
    }
    ed.popup.set("");
    match s {
        "Union" | "Subtract" | "Intersect" | "Exclude" | "Use as mask" => boolean::apply(ed, s),
        "Create frame" => panels::create_frame(ed),
        "Nudge amount…" => ed.popup.set("Nudge amount…"),
        "Snap to objects" => ed.options.snap.update(|v| *v = !*v),
        "Snap to pixel grid" => ed.options.pixel_snap.update(|v| *v = !*v),
        "Settings" => ed.settings.show(ed),
        "Back to files" => workspace::show(ed),
        "Rename file" => {
            ed.minimized.set(false);
            ed.naming.set(true)
        }
        "Run plugin…" => extensions::plugin(ed),
        "Open project…" => project::open(ed),
        "Save project as…" => project::save(ed),
        "Find and replace…" => {
            ed.minimized.set(false);
            ed.tab.set(0);
            ed.layer_search.set(true);
            ed.layer_replace.set(true);
        }
        "Undo" => ed.history(false),
        "Redo" => ed.history(true),
        "Cut" => {
            ed.copy_selection();
            ed.remove()
        }
        "Copy" => ed.copy_selection(),
        "Paste" => ed.paste(false),
        "Paste over selection" => ed.paste_over(),
        "Paste to replace" => ed.paste_at(true),
        "Copy properties" => ed.copy_properties(),
        "Paste properties" => ed.paste_properties(),
        "Duplicate" => ed.paste(true),
        "Delete" => ed.remove(),
        "Select all" => ed.select_all(),
        "Invert selection" => ed.invert_selection(),
        "Select matching layers"
        | "Select all with same properties"
        | "Select all with same fill"
        | "Select all with same stroke"
        | "Select all with same effect"
        | "Select all with same text properties"
        | "Select all with same font"
        | "Select all instances" => ed.select_similar(s),
        "Zoom in" => ed.zoom_step(true),
        "Zoom out" => ed.zoom_step(false),
        "Zoom to fit" => ed.fit(true),
        "Resize to fit" => ed.resize_to_fit(),
        "Zoom to selection" => ed.fit(false),
        "Minimize UI" | "Toggle sidebar" => {
            if ed.tab.get() == 4 {
                ed.tab.set(0)
            }
            ed.minimized.update(|v| *v = !*v)
        }
        "Toggle pages" => ed.expanded.update(|v| *v = !*v),
        "Present" => {
            ed.tab.set(0);
            ed.present()
        }
        "Group selection" => ed.group(true),
        "Ungroup" => ed.group(false),
        "Lock / Unlock" => ed.lock(),
        "Show / Hide" => ed.toggle_visibility(),
        "Auto layout" | "Add auto layout" => ed.auto_layout(),
        "Create component" => ed.mutate(|l| l.component = true),
        "Text tool" => ed.choose(4),
        "Bold" => ed.mutate(|l| l.set_weight(if l.bold { 400 } else { 700 })),
        "Uppercase" => ed.mutate(|l| l.content = l.content.to_uppercase()),
        "Lowercase" => ed.mutate(|l| l.content = l.content.to_lowercase()),
        "Bring forward" => ed.arrange(true, false),
        "Bring to front" => ed.arrange(true, true),
        "Send backward" => ed.arrange(false, false),
        "Send to back" => ed.arrange(false, true),
        "Align left" => ed.align(0),
        "Align horizontal centers" => ed.align(1),
        "Align right" => ed.align(2),
        "Align top" => ed.align(3),
        "Align vertical centers" => ed.align(4),
        "Align bottom" => ed.align(5),
        "Tidy up" => ed.tidy(),
        "Pack horizontal" => ed.pack(0),
        "Pack vertical" => ed.pack(1),
        "Distribute horizontally" => ed.distribute(true),
        "Distribute vertically" => ed.distribute(false),
        "Distribute left" => ed.distribute_edges(0),
        "Distribute horizontal centers" => ed.distribute_edges(1),
        "Distribute right" => ed.distribute_edges(2),
        "Distribute top" => ed.distribute_edges(3),
        "Distribute vertical centers" => ed.distribute_edges(4),
        "Distribute bottom" => ed.distribute_edges(5),
        "Pen" => ed.choose(3),
        "Pencil" => ed.choose(10),
        "Line" => ed.choose(9),
        "Flip horizontal" => ed.mutate(|l| l.flip_x = !l.flip_x),
        "Flip vertical" => ed.mutate(|l| l.flip_y = !l.flip_y),
        "Copy as SVG" => export::copy(ed),
        "Libraries" | "Tools" | "Agents" => {
            ed.minimized.set(false);
            ed.tab.set(match s {
                "Agents" => 1,
                "Libraries" => 2,
                _ => 3,
            })
        }
        "Keyboard shortcuts" => ed.options.shortcuts.update(|v| *v = !*v),
        "Export PNG" | "Export JPEG" | "Export SVG" | "Export PDF" | "Export HTML" => {
            export::save(ed, 1, &s[7..])
        }
        "Color variables" => {
            ed.minimized.set(false);
            ed.tab.set(4);
        }
        "Actions…" | "MCP" => ed.popup.set(s),
        _ => ed.popup.set("Unknown command"),
    }
}
pub fn dark(w: f32) -> View {
    view()
        .bg(rgb(MENU_BG))
        .w(px(w))
        .rounded(px(12.))
        .p(px(8.))
        .shadow_xs()
}
pub fn entry(s: &'static str) -> View {
    feedback(row())
        .h(px(24.))
        .rounded(px(5.))
        .px(px(8.))
        .gap(px(7.))
        .hover(|v| v.bg(rgb(MENU_ACTIVE)))
        .when(s == "Actions…", |v| {
            v.child(icon(glyph!("search"), 16., PAPER))
        })
        .child(label(s).text_color(rgb(PAPER)))
        .child(spacer())
}
fn command_key(s: &str) -> &'static str {
    match s {
        "Undo" => "⌘Z",
        "Redo" => "⇧⌘Z",
        "Copy" => "⌘C",
        "Paste" => "⌘V",
        "Cut" => "⌘X",
        "Duplicate" => "⌘D",
        "Paste over selection" => "⇧⌘V",
        "Paste to replace" => "⇧⌘R",
        "Bring forward" => "⌘]",
        "Send backward" => "⌘[",
        "Bring to front" => "]",
        "Send to back" => "[",
        "Select all" => "⌘A",
        "Invert selection" => "⇧⌘A",
        "Select matching layers" => "⌥⌘A",
        "Copy properties" => "⌥⌘C",
        "Paste properties" => "⌥⌘V",
        "Align left" => "⌥A",
        "Align horizontal centers" => "⌥H",
        "Align right" => "⌥D",
        "Align top" => "⌥W",
        "Align vertical centers" => "⌥V",
        "Align bottom" => "⌥S",
        "Distribute horizontally" => "⌥⇧H",
        "Distribute vertically" => "⌥⇧V",
        _ => "",
    }
}
fn command_entry(ed: Editor, s: &'static str) -> View {
    let key = command_key(s);
    let enabled = match s {
        "Ungroup" => ed.can_ungroup(),
        "Paste over selection" | "Paste to replace" => {
            ed.selected.get().is_some() && !ed.clipboard.with(Vec::is_empty)
        }
        "Select matching layers" => ed.can_select_matching(),
        "Select all instances" => ed.ids().into_iter().any(|i| {
            let l = ed.get(i);
            (l.component && !l.instance)
                || (l.instance && l.master_part.is_none() && l.source.is_some())
        }),
        "Select all with same font" | "Select all with same text properties" => {
            ed.ids().into_iter().any(|i| ed.get(i).kind == 4)
        }
        _ if s.starts_with("Select all with same ") => ed.selected.get().is_some(),
        "Copy properties" => ed.ids().len() == 1,
        "Paste properties" => {
            ed.properties_clipboard.with(Option::is_some) && !ed.movable_selection().is_empty()
        }
        "Tidy up" => ed.can_tidy(),
        "Pack horizontal" | "Pack vertical" => ed.spacing_enabled(2),
        _ if s.starts_with("Distribute ") => ed.spacing_enabled(3),
        _ if s.starts_with("Align ") => ed.alignment_enabled(),
        _ => true,
    };
    entry(s)
        .when(
            (s == "Snap to objects" && ed.options.snap.get())
                || (s == "Snap to pixel grid" && ed.options.pixel_snap.get()),
            |v| v.child(icon(glyph!("check"), 14., PAPER)),
        )
        .test_id(&format!("command-{s}"))
        .when(!key.is_empty(), |v| {
            v.child(
                text(context::shortcut(
                    key,
                    ui::element::os() == ui::platform::Os::MacOs,
                ))
                .text_size(px(10.))
                .text_color(rgb(0xcccccc)),
            )
        })
        .when(!enabled, |v| v.opacity(0.45))
        .when(enabled, |v| v.on_press(move || run(ed, s)))
}
pub fn main_menu(ed: Editor) -> View {
    let active = signal(None::<usize>);
    let y: f32 = if ed.minimized.get() { 56. } else { 52. };
    let top = y.min(window().height.0 - 472.).max(4.);
    let max_height = (window().height.0 - top - 20.).max(1.);
    view()
        .absolute()
        .left(px(if ed.minimized.get() { 20. } else { 12. }))
        .top(px(top))
        .child(
            dark(195.).child(
                scroll().max_h(px(max_height)).child(
                    view().children(
                        GROUPS
                            .iter()
                            .enumerate()
                            .filter(move |(_, (s, _))| available(ed, s))
                            .map(move |(i, &(s, sub))| {
                                view()
                                    .when(matches!(i, 1 | 2 | 9 | 13), |v| {
                                        v.child(
                                            view()
                                                .h(px(1.))
                                                .mx(px(-8.))
                                                .my(px(8.))
                                                .bg(rgb(0x414141)),
                                        )
                                    })
                                    .child(
                                        entry(s)
                                            .test_id(&format!("main-{i}"))
                                            .bg(move || {
                                                rgb(if active.get() == Some(i) {
                                                    MENU_ACTIVE
                                                } else {
                                                    MENU_BG
                                                })
                                            })
                                            .on_mouse_enter(move |_: &MouseEvent| {
                                                active.set(Some(i))
                                            })
                                            .on_press(move || {
                                                if sub.is_empty() {
                                                    run(ed, s)
                                                } else {
                                                    active.set(Some(i))
                                                }
                                            })
                                            .when(!sub.is_empty(), |v| {
                                                v.child(icon(
                                                    glyph!("chevron-right"),
                                                    12.,
                                                    0xcccccc,
                                                ))
                                            })
                                            .when(i == 1, |v| {
                                                v.child(
                                                    text(context::shortcut(
                                                        "⌘K",
                                                        ui::element::os()
                                                            == ui::platform::Os::MacOs,
                                                    ))
                                                    .text_size(px(11.))
                                                    .text_color(rgb(0xcccccc)),
                                                )
                                            }),
                                    )
                            }),
                    ),
                ),
            ),
        )
        .child(dynamic(move || {
            let Some(i) = active.get() else {
                return view().absolute();
            };
            let sub = GROUPS[i].1;
            if sub.is_empty() {
                return view().absolute();
            }
            let offset = 24. * GROUPS[..i].iter().filter(|(s, _)| available(ed, s)).count() as f32
                + 17. * [1, 2, 9, 13].into_iter().filter(|&n| i >= n).count() as f32;
            dark(if matches!(GROUPS[i].0, "Edit" | "Arrange") {
                254.
            } else {
                195.
            })
            .absolute()
            .left(px(192.))
            .top(px(offset.min((max_height - 24. * sub.len() as f32).max(0.))))
            .child(
                scroll()
                    .max_h(px(max_height))
                    .child(view().children(sub.iter().map(move |&s| command_entry(ed, s)))),
            )
        }))
}
#[derive(Clone, Copy, PartialEq)]
enum ResultItem {
    Command(&'static str),
    Asset(usize),
    Tool(usize),
}
impl ResultItem {
    fn name(self, ed: Editor) -> String {
        match self {
            Self::Command(s) => s.into(),
            Self::Asset(i) => ed.get(i).name.clone(),
            Self::Tool(i) => ed.catalog.tool(i).map(|t| t.name).unwrap_or_default(),
        }
    }
    fn execute(self, ed: Editor) {
        ed.popup.set("");
        match self {
            Self::Command(s) => {
                ed.options.recent.update(|v| {
                    v.retain(|&x| x != s);
                    v.insert(0, s);
                    v.truncate(4)
                });
                run(ed, s)
            }
            Self::Tool(i) => {
                if let Some(t) = ed.catalog.tool(i) {
                    panels::tool(ed, t.action)
                }
            }
            Self::Asset(i) => {
                let mut l = ed.get(i);
                l.source = Some(i);
                library::insert(ed, l)
            }
        }
    }
}
pub(crate) fn ask_agent(ed: Editor, prompt: &str) {
    ed.popup.set("");
    ed.settings.prompt.update(|draft| {
        if draft
            .trim_end()
            .strip_suffix(prompt.trim_end())
            .is_some_and(|before| before.is_empty() || before.ends_with('\n'))
        {
            return;
        }
        if !draft.trim().is_empty() {
            draft.push('\n')
        }
        draft.push_str(prompt)
    });
    ed.settings.chat.floating.set(true);
}
pub fn actions(ed: Editor) -> View {
    let q = signal(String::new());
    let tab = signal(0);
    let matches = computed(move || {
        let query = q.get().trim().to_lowercase();
        let mut items = Vec::new();
        if tab.get() == 0 {
            for s in ed
                .options
                .recent
                .get()
                .into_iter()
                .chain(["Find and replace…", "Select all", "Undo", "Redo"])
                .chain(
                    GROUPS
                        .iter()
                        .flat_map(|(title, items)| {
                            if items.is_empty() {
                                std::slice::from_ref(title)
                            } else {
                                items
                            }
                        })
                        .copied()
                        .filter(|s| *s != "Actions…"),
                )
            {
                let cmd = ResultItem::Command(s);
                if available(ed, s) && !items.contains(&cmd) {
                    items.push(cmd)
                }
            }
        }
        if tab.get() != 2 {
            items.extend(
                ed.order
                    .get()
                    .into_iter()
                    .filter(|&i| {
                        let l = ed.get(i);
                        l.component && !l.instance
                    })
                    .map(ResultItem::Asset),
            );
        }
        if tab.get() != 1 {
            items.extend((0..ed.catalog.data.with(|d| d.tools.len())).map(ResultItem::Tool))
        }
        items.retain(|item| item.name(ed).to_lowercase().contains(&query) || matches!(item, ResultItem::Command(name) if tr(name).to_lowercase().contains(&query)));
        items
    });
    let results = move || matches.get();
    let suggest = move |prompt: String| ask_agent(ed, &prompt);
    let result_list = move || {
        let items = results();
        if tab.get() == 2
            && ed.catalog.data.with(|d| d.tools.is_empty())
            && !ed.catalog.status.get().is_empty()
        {
            return view().child(ed.catalog.notice());
        }
        let group = |title| label(title).p(px(8.)).text_color(rgb(tone(MUTED)));
        let mut list = view();
        let all = tab.get() == 0 && q.get().is_empty();
        let recent = ed.options.recent.get();
        let count = items
            .iter()
            .take_while(|item| matches!(item,ResultItem::Command(name) if recent.contains(name)))
            .count();
        if !all {
            list = list.child(group(if items.is_empty() {
                "No results"
            } else if !q.get().is_empty() {
                "Results"
            } else if tab.get() == 1 {
                "Components"
            } else {
                "Local tools"
            }));
        } else if count > 0 {
            list = list.child(group("Recents"));
        }
        for (index, item) in items.into_iter().take(100).enumerate() {
            if all && index == count {
                list = list.child(group("Agent suggestions"));
                for prompt in [
                    "Create an icon",
                    "Tidy and rename layers",
                    "Improve contrast",
                ] {
                    list = list.child(
                        row()
                            .h(px(32.))
                            .px(px(8.))
                            .gap(px(12.))
                            .rounded(px(5.))
                            .hover(|v| v.bg(rgb(tone(GRAY))))
                            .on_press(move || suggest(tr(prompt).into()))
                            .child(icon(glyph!("nav-agents"), 16., INK))
                            .child(label(prompt).text_size(px(13.))),
                    );
                }
                list = list.child(group("Suggestions"));
            }
            let key = match item {
                ResultItem::Command(name) => command_key(name),
                _ => "",
            };
            list = list.child(
                row()
                    .when(index == 0 && (!all || count > 0), |v| v.bg(rgb(tone(GRAY))))
                    .rounded(px(5.))
                    .h(px(32.))
                    .px(px(8.))
                    .gap(px(10.))
                    .hover(|s| s.bg(rgb(tone(GRAY))))
                    .on_press(move || item.execute(ed))
                    .child(icon(
                        match item {
                            ResultItem::Asset(_) => glyph!("components"),
                            ResultItem::Tool(_) => glyph!("nav-tools"),
                            ResultItem::Command("Find and replace…") => glyph!("search"),
                            _ => glyph!("pointer"),
                        },
                        16.,
                        INK,
                    ))
                    .child(
                        text(match item {
                            ResultItem::Command(name) => tr(name).to_owned(),
                            _ => item.name(ed),
                        })
                        .text_color(rgb(tone(INK)))
                        .text_size(px(13.))
                        .flex_1()
                        .number_of_lines(1),
                    )
                    .when(!key.is_empty(), |v| {
                        v.child(
                            text(context::shortcut(
                                key,
                                ui::element::os() == ui::platform::Os::MacOs,
                            ))
                            .text_size(px(11.))
                            .text_color(rgb(tone(MUTED))),
                        )
                    }),
            );
        }
        list
    };
    let panel = view()
        .rounded(px(12.))
        .bg(rgb(tone(PAPER)))
        .p(px(8.))
        .shadow_xs()
        .child(
            row().gap(px(4.)).children(
                ["All", "Assets", "Plugins & widgets"]
                    .into_iter()
                    .take(3)
                    .enumerate()
                    .map(move |(n, title)| {
                        button()
                            .test_id(&format!("actions-{n}"))
                            .rounded(px(5.))
                            .h(px(24.))
                            .px(px(8.))
                            .bg(move || rgb(tone(if tab.get() == n { GRAY } else { PAPER })))
                            .on_press(move || tab.set(n))
                            .child(label(title).text_color(move || {
                                rgb(tone(if tab.get() == n { INK } else { MUTED }))
                            }))
                    }),
            ),
        )
        .child(
            scroll()
                .h(px((window().height.0 - 210.).clamp(140., 310.)))
                .child(dynamic(result_list)),
        );
    view()
        .absolute()
        .bottom(move || {
            px(if ed.motion.active() {
                ed.motion.strip.height() + 22.
            } else {
                14.
            })
        })
        .left(relative(0.5))
        .ml(px(-252.))
        .w(px(504.))
        .gap(px(8.))
        .child(panel)
        .child(
            view()
                .rounded(px(12.))
                .bg(rgb(tone(PAPER)))
                .px(px(16.))
                .shadow_xs()
                .child(when(
                    move || ed.selected.get().is_some(),
                    move || {
                        row().pt(px(10.)).child(
                            row()
                                .test_id("Command selection")
                                .h(px(22.))
                                .rounded(px(5.))
                                .px(px(6.))
                                .gap(px(6.))
                                .bg(rgb(tone(SELECT)))
                                .child(dynamic(move || {
                                    ed.selected
                                        .get()
                                        .map(|i| sidebar::prompt_icon(&ed.get(i)))
                                        .unwrap_or_else(view)
                                }))
                                .child(
                                    text(move || {
                                        if ed.others.with(Vec::is_empty)
                                            && let Some(i) = ed.selected.get()
                                        {
                                            return ed.get(i).name.clone();
                                        }
                                        format!(
                                            "{} {}",
                                            ed.others.with(Vec::len) + 1,
                                            tr("selected")
                                        )
                                    })
                                    .number_of_lines(1)
                                    .max_w(px(260.))
                                    .text_size(px(11.))
                                    .text_color(rgb(tone(BLUE))),
                                )
                                .child(
                                    button()
                                        .test_id("Clear command selection")
                                        .on_press(move || ed.select(vec![]))
                                        .child(icon(glyph!("x"), 13., BLUE)),
                                ),
                        )
                    },
                ))
                .child(
                    row()
                        .h(px(44.))
                        .gap(px(12.))
                        .child(icon(glyph!("search"), 16., INK))
                        .child(
                            input()
                                .text_color(rgb(tone(INK)))
                                .flex_1()
                                .auto_focus(true)
                                .test_id("actions-query")
                                .placeholder(tr("Search commands"))
                                .h(px(32.))
                                .text_size(px(13.))
                                .on_change(move |s: &str| q.set(s.into()))
                                .on_submit(move |value: &str| {
                                    if let Some(n) =
                                        value.trim().strip_prefix("micron://local/page/")
                                    {
                                        if let Ok(n) = n.parse::<usize>()
                                            && n > 0
                                            && n <= ed.pages.with(Vec::len)
                                        {
                                            ed.popup.set("");
                                            ed.switch(n - 1)
                                        }
                                        return;
                                    }
                                    if let Some(s) = results().first() {
                                        s.execute(ed)
                                    }
                                }),
                        )
                        .child(when(
                            move || !q.get().trim().is_empty() && !results().is_empty(),
                            move || {
                                button()
                                    .test_id("Run command")
                                    .w(px(24.))
                                    .h(px(24.))
                                    .rounded(px(12.))
                                    .bg(rgb(BLUE))
                                    .on_press(move || {
                                        if let Some(item) = results().first() {
                                            item.execute(ed)
                                        }
                                    })
                                    .child(icon(glyph!("arrow-down"), 16., PAPER).rotate(deg(180.)))
                            },
                        )),
                ),
        )
}
pub fn pick(ed: Editor, menu: &str) -> View {
    let add = menu == "Add export format";
    let format = menu != "Scale";
    let (x, y) = ed.cursor.get();
    let opts = if add {
        &export::FORMATS[..4]
    } else if format {
        &export::FORMATS[..]
    } else {
        &["1x", "2x", "3x", "4x"][..]
    };
    let width = if add { 164. } else { 118. };
    let height = 16. + 24. * opts.len() as f32;
    let picker = if add {
        let top = if y >= height + 20. {
            y - height - 16.
        } else {
            y + 16.
        };
        dark(width).absolute().right(px(8.)).top(px(top))
    } else {
        dark(width)
            .absolute()
            .left(px(
                (x - 16.).clamp(4., (window().width.0 - width - 4.).max(4.))
            ))
            .top(px(
                (y - 24.).clamp(4., (window().height.0 - height - 4.).max(4.))
            ))
    };
    picker.children(opts.iter().copied().enumerate().map(move |(i, s)| {
        let active = !add
            && if format {
                ed.export_settings().format == i
            } else {
                ed.export_settings().scale == i + 1
            };
        row()
            .h(px(24.))
            .px(px(4.))
            .gap(px(5.))
            .rounded(px(5.))
            .test_id(&format!("pick-{s}"))
            .when(active, |v| v.bg(rgb(MENU_ACTIVE)))
            .hover(|v| v.bg(rgb(MENU_ACTIVE)))
            .on_press(move || {
                if format {
                    ed.update_export(|s| s.format = i);
                    if add {
                        ed.export_added.update(|n| *n = n.wrapping_add(1));
                    }
                } else {
                    ed.update_export(|s| s.scale = i + 1)
                }
                ed.popup.set("")
            })
            .child(
                center()
                    .w(px(14.))
                    .when(active, |v| v.child(icon(glyph!("check"), 14., PAPER))),
            )
            .child(label(s).text_color(rgb(PAPER)))
    }))
}
