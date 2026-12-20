use crate::*;

pub(crate) fn mode(ed: Editor, i: usize) {
    batch(|| {
        if i != 1 {
            ed.ui.versions.hide();
        }
        ed.popup.set("");
        ed.motion.stop();
        ed.ui
            .inspect
            .tab
            .set(crate::interface::menu::InspectTab::Properties);
        ed.ui.inspect.focus.set(None);
        if i == DEV {
            ed.tab.set(0);
        }
        ed.motion.mode.set(i);
        ed.choose(0);
    });
}

// Toolbar slots are not document tool IDs: e.g. section belongs to Region,
// while Code and Spec share one slot and retain the last choice.
const DRAW: usize = 0;
const ANIMATE: usize = 2;
const DEV: usize = 3;
pub(crate) const CODE: usize = 17;
pub(crate) const SPEC: usize = 18;
pub(crate) const COPY_COLORS: usize = 23;

pub(crate) fn code_tool(ed: Editor, id: usize) {
    ed.ui.prototype.set(false);
    ed.ui.versions.hide();
    ed.ui.inspect.spec_tool.set(id == SPEC);
    ed.ui.inspect.running.set(None);
    ed.choose(id);
}
pub(crate) const SLICE: usize = 20;
const INK_GROUP: usize = 21;
pub(crate) const STICKY: usize = 24;
const MENUS: [&str; 7] = [
    "Move tools",
    "Region tools",
    "Shape tools",
    "Creation tools",
    "Type tools",
    "Code tools",
    "Comment tools",
];
fn slots(mode: usize) -> &'static [usize] {
    match mode {
        DRAW => &[0, INK_GROUP, 1, 2, 4, 5, 6, 7],
        DEV => &[0, COPY_COLORS, 6, 7],
        _ => &[0, 1, 2, 3, 4, 5, 6, 7],
    }
}
fn dropdown(mode: usize, slot: usize) -> bool {
    mode != DEV && slot < MENUS.len()
}
fn trailing(mode: usize, slot: usize) -> f32 {
    if dropdown(mode, slot) {
        9.
    } else if slots(mode).last() != Some(&slot) {
        4.
    } else {
        0.
    }
}
fn palette_width(mode: usize) -> f32 {
    // Outer padding, divider, and the four-mode switch.
    16. + 16.
        + 122.
        + slots(mode)
            .iter()
            .map(|&slot| {
                if slot == INK_GROUP {
                    170.
                } else {
                    32. + trailing(mode, slot) + if dropdown(mode, slot) { 16. } else { 0. }
                }
            })
            .sum::<f32>()
}
const MODE_NAMES: [&str; 4] = ["Draw", "Design", "Motion", "Dev Mode"];
const MODE_ICONS: [&str; 4] = [
    glyph!("scribble"),
    glyph!("mode-design"),
    glyph!("mode-motion"),
    glyph!("code"),
];
fn compact_modes(ed: Editor) -> bool {
    let available = ed.canvas_width();
    available > 0. && available < 16. + palette_width(ed.motion.mode.get())
}
fn actual_width(ed: Editor) -> f32 {
    palette_width(ed.motion.mode.get()) - if compact_modes(ed) { 122. - 48. } else { 0. }
}
pub(crate) fn mode_picker(ed: Editor) -> View {
    let width = 144.;
    chrome::dark(width)
        .absolute()
        .left(px(
            (ed.cursor.get().0 - width + 48.).clamp(6., (window().width.0 - width - 6.).max(6.))
        ))
        .bottom(move || {
            px(if ed.motion.active() {
                ed.motion.strip.height() + 68.
            } else {
                71.
            })
        })
        .children(MODE_NAMES.iter().enumerate().map(move |(i, &name)| {
            chrome::entry(name)
                .test_id(&format!("tool-false-{i}"))
                .on_press(move || {
                    if ed.motion.mode.get() == i {
                        ed.popup.set("")
                    } else {
                        mode(ed, i)
                    }
                })
                .child(spacer())
                .when(i == ed.motion.mode.get(), |v| {
                    v.child(icon(glyph!("check"), 14., PAPER))
                })
        }))
}
fn modes(ed: Editor) -> View {
    if compact_modes(ed) {
        let i = ed.motion.mode.get();
        return button()
            .flex_row()
            .gap(px(4.))
            .w(px(44.))
            .h(px(28.))
            .test_id("compact-modes")
            .tooltip(tip(MODE_NAMES[i]))
            .on_press(move |e: &PressEvent| {
                ed.cursor.set((e.page_position.x.0 - e.position.x.0, 0.));
                ed.popup.set("Palette modes")
            })
            .child(icon(MODE_ICONS[i], 17., 0x007aff))
            .child(down());
    }
    row()
        .gap(px(2.))
        .children(MODE_ICONS.into_iter().enumerate().map(move |(i, src)| {
            button()
                .test_id(&format!("tool-false-{i}"))
                .tooltip(tip(MODE_NAMES[i]))
                .w(px(28.))
                .h(px(28.))
                .on_press(move || {
                    if ed.motion.mode.get() != i {
                        mode(ed, i)
                    }
                })
                .child(dynamic(move || {
                    let active = ed.motion.mode.get() == i;
                    center()
                        .w(px(28.))
                        .h(px(28.))
                        .rounded(px(5.))
                        .when(active, |v| v.bg(rgb(tone(PAPER))).shadow_xs())
                        .child(icon(src, 17., if active { 0x007aff } else { MUTED }))
                }))
        }))
}
fn ink_group(ed: Editor) -> View {
    let line = || view().w(px(1.)).h(px(48.)).bg(rgb(tone(LINE)));
    row()
        .test_id("draw-tools")
        .w(px(162.))
        .h(px(48.))
        .gap(px(4.))
        .mr(px(8.))
        .child(line())
        .children(
            [
                (3, glyph!("ink-pen")),
                (15, glyph!("ink-brush")),
                (10, glyph!("ink-pencil")),
            ]
            .into_iter()
            .map(move |(n, svg)| {
                button()
                    .test_id(editor::TOOLS[n])
                    .tooltip(tip(editor::TOOLS[n]))
                    .w(px(48.))
                    .h(px(48.))
                    .overflow_hidden()
                    .on_press(move || ed.choose(n))
                    .child(dynamic(move || {
                        let active = ed.tool.get() == n;
                        let size = if active { 46. } else { 40. };
                        center()
                            .absolute()
                            .bottom(px(0.))
                            .w(px(48.))
                            .h(px(size))
                            .pointer_events(PointerEvents::None)
                            .child(icon(svg, size, INK))
                    }))
            }),
        )
        .child(line())
}
fn tool_group(tool: usize, mode: usize) -> usize {
    match tool {
        8 if mode == DEV => 8,
        CODE | SPEC => 5,
        8 | 19 => 0,
        5 | SLICE => 1,
        STICKY => 6,
        7 | 9 | 11..=14 => 2,
        10 | 15 => 3,
        _ => tool,
    }
}
pub(crate) fn remember_choice(ed: Editor, tool: usize) {
    let slot = tool_group(tool, ed.motion.mode.get());
    if matches!(slot, 1..=3 | 6) && ed.tool_choices.get()[slot] != Some(tool) {
        ed.tool_choices.update(|items| items[slot] = Some(tool));
    }
}

fn choice(ed: Editor, slot: usize, mode: usize) -> usize {
    match slot {
        5 => {
            if ed.ui.inspect.spec_tool.get() {
                SPEC
            } else {
                CODE
            }
        }
        1..=3 | 6 => ed.tool_choices.get()[slot].unwrap_or(if slot == 3 && mode == ANIMATE {
            10
        } else {
            slot
        }),
        _ => slot,
    }
}

pub(crate) fn active_icon(tool: usize) -> Option<&'static str> {
    Some(match tool {
        3 => glyph!("pen-nib"),
        5 => SECTION_ICON,
        CODE => glyph!("braces"),
        SPEC => glyph!("tool-spec"),
        COPY_COLORS => glyph!("tool-colors"),
        SLICE => SLICE_ICON,
        STICKY => glyph!("tool-note"),
        8 => glyph!("hand-stop"),
        19 => glyph!("scale-object"),
        7 => glyph!("circle"),
        9 => glyph!("tool-line"),
        10 => glyph!("ballpen"),
        11 => glyph!("triangle"),
        12 => glyph!("star"),
        13 => glyph!("triangle"),
        14 => glyph!("tool-arrow"),
        15 => glyph!("scribble"),
        1 => glyph!("frame"),
        2 => glyph!("square"),
        6 => glyph!("message-circle"),
        _ => return None,
    })
}
fn tools(ed: Editor, mode: usize) -> View {
    row()
        .test_id(
            [
                "draw-palette",
                "design-palette",
                "animation-palette",
                "dev-palette",
            ][mode],
        )
        .children(slots(mode).iter().copied().map(move |i| {
            if i == INK_GROUP {
                return ink_group(ed);
            }
            let selected = choice(ed, i, mode);
            let src = match i {
                0 => glyph!("pointer"),
                4 => glyph!("letter-t"),
                7 => glyph!("sparkles"),
                _ => active_icon(selected).unwrap_or(glyph!("pointer")),
            };
            let title = match i {
                COPY_COLORS => "Copy colors",
                7 => "Actions…",
                _ => picker_items(MENUS[i], mode == ANIMATE)
                    .iter()
                    .find(|item| item.0 == selected)
                    .map_or(editor::TOOLS[i], |item| item.1),
            };
            row()
                .mr(px(trailing(mode, i)))
                .child(
                    button()
                        .test_id(&format!("tool-true-{i}"))
                        .tooltip(tip(title))
                        .w(px(32.))
                        .h(px(32.))
                        .on_press(move || match i {
                            5 => code_tool(ed, selected),
                            7 => ed.popup.set("Actions…"),
                            _ => ed.choose(selected),
                        })
                        .child(dynamic(move || {
                            let tool = ed.tool.get();
                            let active = tool_group(tool, mode) == i;
                            let src = if active {
                                active_icon(tool).unwrap_or(src)
                            } else {
                                src
                            };
                            center()
                                .test_id(&format!(
                                    "palette-{i}-{}",
                                    if active { tool } else { selected }
                                ))
                                .w(px(32.))
                                .h(px(32.))
                                .rounded(px(6.))
                                .when(active, |v| v.bg(rgb(theme::PRIMARY)))
                                .child(icon(src, 21., if active { PAPER } else { MUTED }))
                        })),
                )
                .when(dropdown(mode, i), |v| {
                    v.child(
                        button()
                            .test_id(&format!("tool-menu-{i}"))
                            .tooltip(tip("More tools"))
                            .bg(move || {
                                rgb(tone(if ed.popup.get() == MENUS[i] {
                                    LINE
                                } else {
                                    PAPER
                                }))
                            })
                            .w(px(16.))
                            .h(px(32.))
                            .on_press(move |e: &PressEvent| {
                                ed.cursor.set((e.page_position.x.0 - e.position.x.0, 0.));
                                ed.popup.set(MENUS[i]);
                            })
                            .child(icon(glyph!("chevron-down"), 9., MUTED)),
                    )
                })
        }))
}
fn brush_bar(ed: Editor, brush: Signal<drawing::Brush>) -> View {
    let presets = signal(false);
    let draft = signal(None::<String>);
    let commit = move || {
        if let Some(s) = draft.get()
            && let Ok(width) = s.trim().parse::<i32>()
        {
            brush.update(|b| b.width = width.clamp(1, 200));
        }
        draft.set(None);
    };
    row()
        .test_id("Brush settings")
        .when(ed.tool.get() == 15, |v| {
            v.child(
                button()
                    .test_id("Brush presets")
                    .tooltip(tip("Brush presets"))
                    .w(px(24.))
                    .h(px(24.))
                    .on_press(move || presets.update(|v| *v = !*v))
                    .child(icon(glyph!("adjustments"), 16., INK)),
            )
            .child(when(
                move || presets.get(),
                move || {
                    view()
                        .child(drawing::presets(ed, brush, presets))
                        .absolute()
                        .bottom(px(48.))
                        .left(px(0.))
                        .p(px(6.))
                        .w(px(184.))
                        .bg(rgb(tone(PAPER)))
                        .rounded(px(10.))
                        .shadow_xs()
                        .children(
                            [
                                ("Fine ink", 2, 100, 1),
                                ("Round brush", 8, 78, 1),
                                ("Flat brush", 14, 100, 0),
                                ("Highlighter", 24, 35, 2),
                                ("Tapered ink", 12, 100, 1),
                                ("Taper start", 12, 100, 1),
                                ("Taper end", 12, 100, 1),
                                ("Dry brush", 18, 87, 1),
                                ("Scatter dots", 16, 100, 1),
                            ]
                            .into_iter()
                            .map(move |(name, width, alpha, cap)| {
                                row()
                                    .test_id(name)
                                    .h(px(32.))
                                    .px(px(8.))
                                    .gap(px(10.))
                                    .rounded(px(5.))
                                    .hover(|s| s.bg(rgb(tone(GRAY))))
                                    .on_press(move || {
                                        brush.update(|b| {
                                            b.profile = match name {
                                                "Tapered ink" => 1,
                                                "Dry brush" => 2,
                                                "Scatter dots" => 3,
                                                "Taper start" => 4,
                                                "Taper end" => 5,
                                                _ => 0,
                                            };
                                            b.width = width;
                                            b.alpha = alpha;
                                            b.cap = cap;
                                        });
                                        draft.set(None);
                                        presets.set(false);
                                    })
                                    .child(
                                        view()
                                            .w(px(44.))
                                            .h(px(width as f32 * 0.55))
                                            .rounded(px(if cap == 1 { 6. } else { 0. }))
                                            .bg(paint::ink(tone(INK), alpha)),
                                    )
                                    .child(label(name))
                            }),
                        )
                },
            ))
        })
        .h(px(40.))
        .px(px(8.))
        .gap(px(8.))
        .mb(px(8.))
        .rounded(px(12.))
        .shadow_xs()
        .bg(rgb(tone(PAPER)))
        .child(
            button()
                .test_id("Brush color")
                .tooltip(tip("Brush color"))
                .w(px(24.))
                .h(px(24.))
                .border_1()
                .border_color(rgb(tone(LINE)))
                .bg(move || {
                    let b = brush.get();
                    paint::ink(b.color, b.alpha)
                })
                .on_press(move |e: &PressEvent| paint::open(ed, e, "Brush paint")),
        )
        .child(
            row()
                .rounded(px(5.))
                .bg(rgb(tone(GRAY)))
                .h(px(24.))
                .child(
                    input()
                        .test_id("Brush width")
                        .tooltip(tip("Brush width"))
                        .w(px(52.))
                        .px(px(8.))
                        .text_size(px(11.))
                        .text_color(rgb(tone(INK)))
                        .select_text_on_focus(true)
                        .value(move || draft.get().unwrap_or_else(|| brush.get().width.to_string()))
                        .on_change(move |s: &str| draft.set(Some(s.into())))
                        .on_submit(move |_: &str| commit())
                        .on_blur(commit),
                )
                .child(view().w(px(1.)).h(px(24.)).bg(rgb(tone(PAPER))))
                .child(
                    view()
                        .test_id("Brush slider")
                        .w(px(120.))
                        .h(px(24.))
                        .justify_center()
                        .on_touch(move |e: &ui::TouchEvent| {
                            if e.phase == ui::TouchPhase::Cancel {
                                return;
                            }
                            if let Some(p) = e.points.first() {
                                let t = ((p.location.x.0 - 10.) / 100.).clamp(0., 1.);
                                let width = 1 + (199. * t * t).round() as i32;
                                brush.update(|b| b.width = width);
                                draft.set(None);
                            }
                        })
                        .child(
                            view()
                                .mx(px(10.))
                                .rounded(px(2.))
                                .h(px(4.))
                                .bg(rgb(tone(LINE)))
                                .pointer_events(PointerEvents::None),
                        )
                        .child(
                            view()
                                .absolute()
                                .top(px(6.))
                                .left(move || {
                                    px(4. + 100. * ((brush.get().width - 1) as f32 / 199.).sqrt())
                                })
                                .w(px(12.))
                                .h(px(12.))
                                .rounded(px(6.))
                                .bg(rgb(PAPER))
                                .shadow_xs()
                                .pointer_events(PointerEvents::None),
                        ),
                ),
        )
        .child(view().w(px(1.)).h(px(24.)).bg(rgb(tone(LINE))))
        .child(
            button()
                .test_id("Close brush")
                .tooltip(tip("Close brush"))
                .w(px(24.))
                .h(px(24.))
                .on_press(move || ed.choose(0))
                .child(icon(glyph!("x"), 16., INK)),
        )
}
fn matching_button(ed: Editor) -> View {
    button()
        .w(px(32.))
        .h(px(32.))
        .test_id("select-matching-layers")
        .tooltip(tip("Select matching layers"))
        .on_press(move || ed.select_similar("Select matching layers"))
        .child(icon(glyph!("squares-selected"), 18., INK))
}

fn has_matches(ed: Editor) -> bool {
    ed.tool.get() == 0
        && ed.drag.get() == Default::default()
        && ed.editing.get().is_none()
        && !ed.ui.resizing.with(Option::is_some)
        && ed.can_select_matching()
}

pub(crate) fn toolbar(ed: Editor) -> View {
    let code_layer = computed(move || {
        let i = ed.selected.get()?;
        if ed.tool.get() != 0 || !ed.others.with(Vec::is_empty) || ed.editing.get().is_some() {
            return None;
        }
        ed.layers
            .with(|ls| ls.get(i)?.style.sheet.as_ref()?.code().then_some(i))
    });
    view()
        .absolute()
        .test_id("canvas-toolbar")
        .bottom(move || {
            px(if ed.motion.active() {
                ed.motion.strip.height() + 12.
            } else {
                15.
            })
        })
        .pointer_events(PointerEvents::BoxNone)
        // Keep the palette centered on wide windows and inside the canvas on narrower ones.
        .left(move || {
            px(
                if ed.left_width().max(ed.right_width()) * 2. + actual_width(ed) + 16.
                    > window().width.0
                {
                    ed.left_width() - ed.right_width()
                } else {
                    0.
                },
            )
        })
        .right(px(0.))
        .items_center()
        // Keep the main palette mounted while the contextual row changes.
        .child(
            when(
                move || ed.vector.get().is_some(),
                move || gestures::vector::toolbar(ed),
            )
            .otherwise(move || {
                when(
                    move || ed.path_preview.with(Option::is_some),
                    move || gestures::vector::preview::bar(ed),
                )
                .otherwise(move || {
                    dynamic(move || match ed.motion.mode.get() {
                        DEV if ed.ui.inspect.focus.get().is_some() => row()
                            .mb(px(8.))
                            .p(px(6.))
                            .rounded(px(12.))
                            .bg(rgb(tone(PAPER)))
                            .shadow_xs()
                            .child(
                                button()
                                    .test_id("Exit focus")
                                    .h(px(28.))
                                    .px(px(8.))
                                    .child(label("Back"))
                                    .on_press(move || {
                                        ed.ui.inspect.focus.set(None);
                                        ed.popup.set("Handoff list")
                                    }),
                            ),
                        DEV => view(),
                        DRAW if ed.tool.get() == 0 && ed.selected.get().is_some() => {
                            draw_selection(ed)
                        }
                        1 if code_layer.get().is_some() => code_layer
                            .get()
                            .map_or_else(view, |i| editor::sheets::code_bar(ed, i)),
                        1 if has_matches(ed) => row()
                            .h(px(40.))
                            .px(px(4.))
                            .mb(px(8.))
                            .rounded(px(13.))
                            .bg(rgb(tone(PAPER)))
                            .shadow_xs()
                            .child(matching_button(ed)),
                        DRAW => ed.brush().map_or_else(view, |b| brush_bar(ed, b)),
                        _ if matches!(ed.tool.get(), 10 | 15) => {
                            ed.brush().map_or_else(view, |b| brush_bar(ed, b))
                        }
                        _ => view(),
                    })
                })
            }),
        )
        .child(
            row()
                .test_id("tool-palette")
                .scale(move || {
                    let width = actual_width(ed);
                    ((ed.canvas_width() - 16.) / width).clamp(0.45, 1.)
                })
                .rounded(px(13.))
                .shadow_xs()
                .bg(rgb(tone(PAPER)))
                .h(px(48.))
                .px(px(8.))
                .child(dynamic(move || tools(ed, ed.motion.mode.get())))
                .child(
                    view()
                        .w(px(1.))
                        .h(px(48.))
                        .bg(rgb(tone(LINE)))
                        .ml(px(8.))
                        .mr(px(7.)),
                )
                .child(
                    row()
                        .test_id("tool-modes")
                        .bg(rgb(tone(GRAY)))
                        .rounded(px(5.))
                        .p(px(2.))
                        .gap(px(2.))
                        .child(dynamic(move || modes(ed))),
                ),
        )
}

const SECTION_ICON: &str = glyph!("tool-section");
const SLICE_ICON: &str = glyph!("tool-slice");
const PATH_ICON: &str = glyph!("tool-path");
// Keep tool IDs and shortcuts independent of the displayed language. The same
// menu definitions drive both rendering and translation coverage tests.
pub(super) fn picker_items(
    menu: &str,
    motion: bool,
) -> &'static [(usize, &'static str, &'static str)] {
    match menu {
        "Shape tools" => &[
            (2, "Rectangle", "R"),
            (9, "Line", "L"),
            (14, "Arrow", "⇧L"),
            (7, "Ellipse", "O"),
            (13, "Polygon", ""),
            (12, "Star", ""),
            (16, "Image/video…", "⇧⌘K"),
        ],
        "Comment tools" => &[(6, "Comment", "C"), (STICKY, "Sticky note", "S")],
        "Region tools" => &[
            (1, "Frame", "F"),
            (5, "Section", "⇧S"),
            (SLICE, "Slice", "⌃⇧S"),
        ],
        "Creation tools" if motion => &[(10, "Pencil", "⇧P"), (3, "Pen", "P"), (15, "Brush", "B")],
        "Creation tools" => &[(3, "Pen", "P"), (10, "Pencil", "⇧P"), (15, "Brush", "")],
        "Type tools" => &[(4, "Text", "T"), (22, "Text on path", "")],
        "Code tools" if motion => &[(17, "Code", ""), (18, "Spec", "D")],
        "Code tools" => &[(17, "Code", "B"), (18, "Spec", "D")],
        _ => &[(0, "Move", "V"), (8, "Hand tool", "H"), (19, "Scale", "K")],
    }
}
pub fn picker(ed: Editor, menu: &str) -> View {
    let list = picker_items(menu, ed.motion.active());
    let mode = ed.motion.mode.get();
    let slot = tool_group(list[0].0, mode);
    let current = if slot == 0 {
        if matches!(ed.tool.get(), 8 | 19) {
            ed.tool.get()
        } else {
            0
        }
    } else {
        choice(ed, slot, mode)
    };
    let width = match list[0].0 {
        0 | 1 => 152.,
        4 => 144.,
        2 => 196.,
        6 => 158.,
        17 => 128.,
        _ => 200.,
    };
    chrome::dark(width)
        .test_id("Tool picker")
        .absolute()
        .left(px({
            let [x, _, w, _] = ed.canvas_viewport();
            ed.cursor
                .get()
                .0
                .clamp(6., (x + w + ed.right_width() - width - 6.).max(6.))
        }))
        .bottom(move || {
            px(if ed.motion.active() {
                ed.motion.strip.height() + 68.
            } else {
                71.
            })
        })
        .children(list.iter().map(move |&(id, label_text, key)| {
            let active = current == id;
            row()
                .test_id(&format!("tool-choice-{id}"))
                .h(px(24.))
                .px(px(6.))
                .gap(px(6.))
                .rounded(px(5.))
                .when(active, |v| v.bg(rgb(0x0b8ce9)))
                .hover(|s| s.bg(rgb(0x0b8ce9)))
                .on_press(move || {
                    ed.popup.set("");
                    match id {
                        16 => media::place(ed),
                        CODE | SPEC => code_tool(ed, id),
                        22 => drawing::text_on_path(ed),
                        _ => ed.choose(id),
                    }
                })
                .child(icon(glyph!("check"), 14., PAPER).opacity(if active { 1. } else { 0. }))
                .child(icon(
                    match id {
                        0 => glyph!("pointer"),
                        22 => PATH_ICON,
                        4 => glyph!("letter-t"),
                        16 => glyph!("file"),
                        _ => active_icon(id).unwrap_or(glyph!("file")),
                    },
                    16.,
                    PAPER,
                ))
                .child(label(label_text).text_color(rgb(PAPER)))
                .child(spacer())
                .child(
                    text(context::shortcut(
                        if id == CODE && ed.motion.mode.get() == DRAW {
                            ""
                        } else {
                            key
                        },
                        ui::element::os() == ui::platform::Os::MacOs,
                    ))
                    .text_size(px(11.))
                    .text_color(rgb(if active { PAPER } else { 0xbbbbbb })),
                )
        }))
}

fn draw_selection(ed: Editor) -> View {
    let tool = |title: &'static str, src: &str, run: fn(Editor)| {
        button()
            .w(px(32.))
            .h(px(32.))
            .test_id(&format!("Draw {title}"))
            .tooltip(tip(title))
            .on_press(move || run(ed))
            .child(icon(src, 18., INK))
    };
    row()
        .test_id("Draw selection actions")
        .h(px(40.))
        .px(px(6.))
        .mb(px(8.))
        .bg(rgb(tone(PAPER)))
        .rounded(px(13.))
        .shadow_xs()
        .child(when(move || has_matches(ed), move || matching_button(ed)))
        .child(tool("Create component", glyph!("components"), |e| {
            context::run(e, "Create component")
        }))
        .child(tool(
            "Edit object",
            glyph!("edit-vector"),
            gestures::vector::edit_object,
        ))
        .child(tool("Use as mask", glyph!("boolean-mask"), |e| {
            boolean::apply(e, "Use as mask")
        }))
        .child(tool("Union", glyph!("boolean-union"), |e| {
            boolean::apply(e, "Union")
        }))
        .child(
            button()
                .test_id("Draw Boolean operations")
                .w(px(18.))
                .h(px(24.))
                .tooltip(tip("Boolean operations"))
                .on_press(move |e: &PressEvent| paint::open(ed, e, "Boolean operations"))
                .child(down()),
        )
        .child(view().w(px(1.)).h(px(24.)).mx(px(4.)).bg(rgb(tone(LINE))))
        .child(tool("Offset", glyph!("path-offset"), |e| {
            gestures::vector::preview::start(e, false)
        }))
        .child(tool("Simplify", glyph!("path-simplify"), |e| {
            gestures::vector::preview::start(e, true)
        }))
}
