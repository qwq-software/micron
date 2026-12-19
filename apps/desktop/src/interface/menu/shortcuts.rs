use super::*;

type Group = (&'static str, &'static [(&'static str, &'static str)]);
const GROUPS: &[Group] = &[
    (
        "Tools",
        &[
            ("Move and select", "V"),
            ("Hand", "H"),
            ("Scale", "K"),
            ("Comment", "C"),
            ("Frame", "F"),
            ("Rectangle", "R"),
            ("Ellipse", "O"),
            ("Line", "L"),
            ("Text", "T"),
            ("Pen", "P"),
            ("Pencil", "⇧P"),
            ("Sticky note", "S"),
            ("Slice", "⌃⇧S"),
        ],
    ),
    (
        "Edit",
        &[
            ("Undo", "⌘Z"),
            ("Redo", "⇧⌘Z"),
            ("Cut", "⌘X"),
            ("Copy", "⌘C"),
            ("Paste", "⌘V"),
            ("Paste over selection", "⇧⌘V"),
            ("Paste to replace", "⇧⌘R"),
            ("Duplicate", "⌘D"),
            ("Copy properties", "⌥⌘C"),
            ("Paste properties", "⌥⌘V"),
            ("Select all", "⌘A"),
            ("Invert selection", "⇧⌘A"),
            ("Select matching layers", "⌥⌘A"),
            ("Rename", "⌘R"),
            ("Group selection", "⌘G"),
            ("Ungroup", "⇧⌘G"),
        ],
    ),
    (
        "Arrange",
        &[
            ("Bring forward", "⌘]"),
            ("Bring to front", "]"),
            ("Send backward", "⌘["),
            ("Send to back", "["),
            ("Align left", "⌥A"),
            ("Align horizontal centers", "⌥H"),
            ("Align right", "⌥D"),
            ("Align top", "⌥W"),
            ("Align vertical centers", "⌥V"),
            ("Align bottom", "⌥S"),
            ("Distribute horizontally", "⌥⇧H"),
            ("Distribute vertically", "⌥⇧V"),
            ("Add auto layout", "⇧A"),
            ("Remove auto layout", "⌥⇧A"),
            ("Frame selection", "⌥⌘G"),
            ("Flip horizontal", "⇧H"),
            ("Flip vertical", "⇧V"),
        ],
    ),
    (
        "View",
        &[
            ("Actions…", "⌘K"),
            ("Toggle Dev Mode", "⇧D"),
            ("Zoom to fit", "⇧1"),
            ("Zoom to selection", "⇧2"),
            ("Zoom in", "⌘="),
            ("Zoom out", "⌘-"),
            ("Rulers", "⇧R"),
            ("Layout guides", "⇧G"),
            ("Snap to pixel grid", "⇧⌘'"),
            ("Outlines", "⇧⌘O"),
            ("Save", "⌘S"),
            ("Open project…", "⌘O"),
        ],
    ),
];

pub(super) fn panel(ed: Editor) -> View {
    let tab = ed.options.shortcut_tab;
    let used = ed.options.shortcut_used;
    let size = window();
    let w = (size.width.0 - 24.).clamp(240., 1040.);
    let cols = ((w - 20.) / 246.).floor().clamp(1., 4.) as usize;
    let mut tabs = row().gap(px(4.)).h(px(34.));
    for (i, &(name, _)) in GROUPS.iter().enumerate() {
        tabs = tabs.child(
            row()
                .test_id(&format!("shortcuts-{name}"))
                .px(px(9.))
                .h(px(24.))
                .rounded(px(5.))
                .bg(move || rgb(if tab.get() == i { 0x494949 } else { MENU_BG }))
                .hover(|v| v.bg(rgb(0x404040)))
                .on_press(move || tab.set(i))
                .child(label(name).text_color(rgb(PAPER))),
        );
    }
    chrome::dark(w)
        .absolute()
        .left(px((size.width.0 - w) * 0.5))
        .bottom(px(64.
            + if ed.motion.active() {
                ed.motion.strip.height()
            } else {
                0.
            }))
        .test_id("Keyboard shortcuts panel")
        .child(
            tabs.child(spacer()).child(
                row()
                    .test_id("Close shortcuts")
                    .tooltip(tip("Close"))
                    .p(px(6.))
                    .on_press(move || ed.options.shortcuts.set(false))
                    .child(icon(glyph!("x"), 14., PAPER)),
            ),
        )
        .child(view().h(px(1.)).my(px(5.)).bg(rgb(0x414141)))
        .child(
            scroll()
                .max_h(px((size.height.0 * 0.33).min(224.)))
                .child(
                    view().children(GROUPS[tab.get()].1.chunks(cols).map(move |chunk| {
                        row().children(chunk.iter().map(move |&(name, key)| {
                            let keys = context::shortcut(
                                key,
                                ui::element::os() == ui::platform::Os::MacOs,
                            );
                            row()
                                .h(px(32.))
                                .w(px((w - 20.) / cols as f32))
                                .px(px(8.))
                                .gap(px(4.))
                                .child(
                                    label(name)
                                        .number_of_lines(1)
                                        .flex_1()
                                        .text_color(rgb(PAPER)),
                                )
                                .child(
                                    row()
                                        .rounded(px(4.))
                                        .px(px(6.))
                                        .h(px(20.))
                                        .bg(move || {
                                            rgb(if used.with(|v| v.iter().any(|k| k == key)) {
                                                0x126d50
                                            } else {
                                                0x414141
                                            })
                                        })
                                        .child(
                                            text(keys).text_size(px(11.)).text_color(rgb(PAPER)),
                                        ),
                                )
                        }))
                    })),
                ),
        )
}
