use crate::*;
mod choices;
pub(crate) mod delivery;
mod inspect;
pub(crate) use choices::{choice_rows, choices};
pub(crate) mod codegen;
pub(crate) use inspect::code_preview;
pub(crate) use inspect::handoff_preview;
pub(crate) use inspect::{InspectState, InspectTab, copy_colors};
pub(crate) mod rename;
mod shortcuts;
fn item(name: &'static str, f: impl Fn() + 'static) -> View {
    button()
        .h(px(27.))
        .items_start()
        .px(px(10.))
        .on_press(f)
        .child(label(name))
}
fn file_menu(ed: Editor, x: f32, width: f32) -> View {
    let close = move || ed.dismiss_popup();
    let expanded = signal(false);
    let item =
        move |title| chrome::entry(title).on_mouse_enter(move |_: &MouseEvent| expanded.set(false));
    let left = (x - 12.).clamp(6., (width - 230.).max(6.));
    let offset = if left + 408. <= width {
        222.
    } else if left >= 188. {
        -182.
    } else {
        (width - left - 188.).max(0.)
    };
    view()
        .absolute()
        .left(px(left))
        .top(px(38.))
        .child(
            chrome::dark(224.)
                .child(item("Show version history").on_press(move || {
                    close();
                    workspace::versions::show(ed)
                }))
                .child(
                    chrome::entry("Library")
                        .test_id("library-options")
                        .bg(move || rgb(if expanded.get() { MENU_ACTIVE } else { MENU_BG }))
                        .on_mouse_enter(move |_: &MouseEvent| expanded.set(true))
                        .on_press(move || expanded.set(true))
                        .child(icon(glyph!("chevron-right"), 12., PAPER)),
                )
                .child(item("Export…").on_press(move || {
                    close();
                    export::save(
                        ed,
                        ed.export_settings().scale,
                        export::FORMATS[ed.export_settings().format],
                    )
                }))
                .child(view().my(px(6.)).h(px(1.)).bg(rgb(0x404040)))
                .children(
                    ["Rename file", "Open project…", "Save project as…"]
                        .into_iter()
                        .map(move |cmd| {
                            item(cmd).on_press(move || {
                                close();
                                chrome::run(ed, cmd)
                            })
                        }),
                )
                .when(!cfg!(target_arch = "wasm32"), |v| {
                    v.child(
                        item(if ed.recovery.get().is_some() {
                            "Stop recovery copies"
                        } else {
                            "Enable recovery copies…"
                        })
                        .on_press(move || {
                            close();
                            project::toggle_recovery(ed)
                        }),
                    )
                })
                .child(view().my(px(6.)).h(px(1.)).bg(rgb(0x404040)))
                .child(item("Undo").on_press(move || {
                    close();
                    ed.history(false)
                }))
                .child(item("Redo").on_press(move || {
                    close();
                    ed.history(true)
                }))
                .child(
                    item("Keyboard shortcuts")
                        .on_press(move || chrome::run(ed, "Keyboard shortcuts")),
                ),
        )
        .child(when(
            move || expanded.get(),
            move || {
                chrome::dark(182.)
                    .absolute()
                    .left(px(offset))
                    .top(px(24.))
                    .child(
                        chrome::entry("Manage libraries")
                            .test_id("manage-file-libraries")
                            .on_press(move || ed.popup.set("Libraries")),
                    )
                    .child(chrome::entry("Assets").on_press(move || {
                        close();
                        chrome::run(ed, "Libraries")
                    }))
            },
        ))
}
pub fn toast(ed: Editor) -> AnyElement {
    dynamic(move || {
        let (serial, message) = ed.notice.get();
        if message.is_empty() || !ed.project_open.get() || ed.preview.get() {
            return view().absolute();
        }
        let size = window();
        let (left, right) = (ed.left_width(), ed.right_width());
        let width = size.width.0 - left - right;
        let (left, right) = if width >= 220. {
            (left, right)
        } else {
            (0., 0.)
        };
        let offset = if ed.motion.active() {
            ed.motion.strip.height()
        } else {
            0.
        };
        view()
            .absolute()
            .left(px(left))
            .right(px(right))
            .bottom(px((76. + offset).min((size.height.0 - 64.).max(8.))))
            .items_center()
            .pointer_events(PointerEvents::BoxNone)
            .child(
                row()
                    .test_id("Editor notice")
                    .max_w(px((size.width.0 - left - right - 16.).max(80.)))
                    .rounded(px(8.))
                    .bg(rgb(MENU_BG))
                    .pl(px(12.))
                    .pr(px(6.))
                    .py(px(6.))
                    .gap(px(8.))
                    .shadow_xs()
                    .child(label(message).flex_shrink(1.).text_color(rgb(PAPER)))
                    .child(
                        center()
                            .w(px(24.))
                            .h(px(24.))
                            .rounded(px(4.))
                            .hover(|s| s.bg(rgb(0x404040)))
                            .test_id("Dismiss notice")
                            .tooltip(tip("Dismiss notice"))
                            .on_press(move || ed.notice.set((serial, "")))
                            .child(icon(glyph!("x"), 14., PAPER)),
                    ),
            )
    })
}
fn import_progress(ed: Editor) -> View {
    let width = (window().width.0 - 56.).clamp(100., 244.);
    center()
        .absolute()
        .size_full()
        .bg(rgb(0).opacity(0.10))
        .child(
            view()
                .test_id("import-progress")
                .w(px(width + 32.))
                .p(px(16.))
                .rounded(px(12.))
                .bg(rgb(tone(PAPER)))
                .shadow_md()
                .child(
                    row()
                        .gap(px(8.))
                        .child(bold(ed.popup.get()).text_size(px(13.)))
                        .child(spacer())
                        .child(row().gap(px(3.)).children([0., 0.5, 1.].into_iter().map(
                            move |phase| {
                                view()
                                    .w(px(4.))
                                    .h(px(4.))
                                    .rounded(px(2.))
                                    .bg(rgb(BLUE))
                                    .opacity(move || {
                                        1. - 0.75 * (ed.import_pulse.get() - phase).abs()
                                    })
                                    .translate_y(move || {
                                        px(-3.
                                            * (1. - 2. * (ed.import_pulse.get() - phase).abs())
                                                .max(0.))
                                    })
                            },
                        ))),
                )
                .child(
                    view()
                        .mt(px(14.))
                        .mb(px(8.))
                        .h(px(3.))
                        .rounded(px(2.))
                        .bg(rgb(tone(LINE)))
                        .child(
                            view()
                                .w(px(width * 0.32))
                                .h(px(3.))
                                .rounded(px(2.))
                                .bg(rgb(BLUE))
                                .translate_x(move || px(width * 0.68 * ed.import_pulse.get())),
                        ),
                )
                .child(
                    row()
                        .child(
                            text(move || tr(ed.import_phase.get()).to_owned())
                                .text_size(px(11.))
                                .text_color(rgb(tone(MUTED))),
                        )
                        .child(spacer())
                        .child(
                            button()
                                .h(px(24.))
                                .px(px(8.))
                                .rounded(px(6.))
                                .bg(rgb(tone(LINE)))
                                .on_press(move || ed.dismiss_popup())
                                .child(label("Cancel")),
                        ),
                ),
        )
}

fn modal(ed: Editor, title: &'static str, width: f32, close_id: &'static str, body: View) -> View {
    center()
        .absolute()
        .size_full()
        .bg(rgb(0x000000).opacity(0.14))
        .child(
            view()
                .w(px(width.min(window().width.0 - 24.)))
                .rounded(px(12.))
                .bg(rgb(tone(PAPER)))
                .shadow_md()
                .child(
                    row()
                        .h(px(44.))
                        .pl(px(16.))
                        .pr(px(8.))
                        .child(bold(title))
                        .child(spacer())
                        .child(
                            button()
                                .test_id(close_id)
                                .w(px(28.))
                                .h(px(28.))
                                .on_press(move || ed.dismiss_popup())
                                .child(icon(glyph!("x"), 16., INK)),
                        ),
                )
                .child(divider())
                .child(body),
        )
}

pub fn overlay(ed: Editor) -> AnyElement {
    dynamic(move || {
        let menu = ed.popup.get();
        // Escape or switching panels can unmount a track before touch end.
        if ed
            .paint_preview
            .get_untracked()
            .is_some_and(|p| p.popup != menu)
        {
            ed.paint_preview.set(None);
        }
        let close = move || ed.dismiss_popup();
        // The initial project browser is the page itself, not a dismissible overlay.
        if menu == "Rename layers" {
            return rename::dialog(ed);
        }
        if menu == "Browse statuses" {
            return delivery::all_statuses(ed);
        }
        if menu == "Edit statuses" {
            return delivery::manage(ed);
        }
        if matches!(menu, "Dev status" | "Handoff list") {
            return delivery::dialog(ed, menu == "Handoff list");
        }
        if matches!(menu, "Opening project…" | "Saving…") {
            return import_progress(ed);
        }
        if menu == "Sheet editor" {
            return editor::sheets::expanded(ed);
        }
        if menu == "Projects" && !ed.project_open.get() {
            return view().absolute();
        }
        if ed.preview.get() {
            return motion::player(ed).when(
                matches!(menu, "Loop motion" | "Playback speed"),
                |v| {
                    v.child(view().absolute().w_full().h_full().on_press(close))
                        .child(motion::options_menu(ed))
                },
            );
        }
        if menu.is_empty() && ed.options.shortcuts.get() {
            return shortcuts::panel(ed);
        }
        if menu.is_empty() || menu == "Settings" {
            return view().absolute();
        }
        if menu == "Version form" {
            return workspace::versions::form(ed);
        }
        if menu == "Version filters" {
            return workspace::versions::filters(ed);
        }
        if menu == "Version preview" {
            return workspace::versions::preview(ed);
        }
        // Pickers own only their bounds. The very first outside drag must
        // reach the canvas, including when the library tab has focus.
        if paint::is_picker(menu) {
            return paint::picker(ed, menu);
        }
        let (x, y) = ed.cursor.get();
        let size = window();
        let panel = view()
            .absolute()
            .w(px(218.))
            .rounded(px(10.))
            .bg(rgb(tone(PAPER)))
            .p(px(8.))
            .shadow_xs();
        let panel = match menu {
            "Page options" => panel
                .left(px(x.clamp(6., (size.width.0 - 224.).max(6.))))
                .top(px(y.clamp(6., (size.height.0 - 150.).max(6.)))),
            _ => panel
                .right(px(10.))
                .top(px(if menu == "Zoom" { 78. } else { 48. })),
        };
        let panel = panel.when(menu != "Edit" && menu != "Tools", |v| {
            v.child(
                row()
                    .px(px(10.))
                    .h(px(32.))
                    .child(bold(menu).flex_1())
                    .child(button().on_press(close).child(icon(glyph!("x"), 16., INK))),
            )
        });
        let content = match menu {
            "Nudge amount…" => panel.child(settings::nudge_fields(ed)),
            "Loop motion"
            | "Playback speed"
            | "Easing"
            | "Snap interval"
            | "Timeline properties" => motion::options_menu(ed),
            "Prototype action" | "Prototype transition" | "Prototype position" => {
                prototype::options_menu(ed)
            }
            "Blend mode" => properties::blend_menu(ed),
            "Weight presets" | "Size presets" => properties::font_menu(ed),
            "Transform origin" => motion::origin_panel(ed, y),
            "Keyframe track" => motion::choose_track(ed),
            "Add animation" | "Animation presets" | "Animation settings" => {
                motion::palette(ed, menu)
            }
            "Effect styles" | "Stroke variables" => {
                properties::style_picker(ed, menu == "Stroke variables")
            }
            "Main menu" => chrome::main_menu(ed),
            "Actions…" => chrome::actions(ed),
            "Inspect colors" => {
                chrome::dark(110.)
                    .absolute()
                    .right(px(
                        (size.width.0 - x - 40.).clamp(6., (size.width.0 - 116.).max(6.))
                    ))
                    .top(px((y + 12.).min(size.height.0 - 96.).max(6.)))
                    .children(["Hex", "RGB", "HSL"].into_iter().enumerate().map(
                        move |(n, name)| {
                            chrome::entry(name)
                                .test_id(&format!("inspect-color-{name}"))
                                .when(ed.ui.inspect.color.get() == n, |v| {
                                    v.child(icon(glyph!("check"), 14., PAPER))
                                })
                                .on_press(move || {
                                    ed.ui.inspect.color.set(n);
                                    close()
                                })
                        },
                    ))
            }
            "Inspect format" => chrome::dark(128.)
                .absolute()
                .right(px(
                    (size.width.0 - x - 48.).clamp(6., (size.width.0 - 134.).max(6.))
                ))
                .top(px((y + 14.).min(size.height.0 - 100.).max(6.)))
                .children(inspect::Format::ALL.map(move |on| {
                    let name = on.label();
                    chrome::entry(name)
                        .test_id(&format!("format-{name}"))
                        .when(ed.ui.inspect.format.get() == on, |v| {
                            v.child(icon(glyph!("check"), 14., PAPER))
                        })
                        .on_press(move || {
                            ed.ui.inspect.format.set(on);
                            close()
                        })
                })),
            "Page variable mode" => inspector::mode_menu(ed),
            "Export options" => inspector::export_options(ed),
            "Format" | "Scale" | "Add export format" => chrome::pick(ed, menu),
            "MCP" => panels::mcp(ed),
            "Projects" => workspace::home(ed),
            "Asset filters" | "Tool filters" | "Source" | "Category" => catalog::filters(ed, menu),
            "Page options" => {
                let i = ed.page_target.get();
                let n = ed.pages.with(Vec::len);
                let separator = || view().h(px(1.)).my(px(8.)).bg(rgb(0x414141));
                let movement = move |name, to| {
                    chrome::entry(name).on_press(move || {
                        close();
                        ed.move_page(i, to)
                    })
                };
                chrome::dark(200.)
                    .absolute()
                    .left(px(x.min(size.width.0 - 208.).max(4.)))
                    .top(px(y.min(size.height.0 - 265.).max(4.)))
                    .child(chrome::entry("Copy link to page").on_press(move || {
                        close();
                        copy_text(
                            ed,
                            format!("micron://local/page/{}", i + 1),
                            "Page link copied",
                        );
                    }))
                    .child(separator())
                    .child(chrome::entry("Rename page").on_press(move || {
                        close();
                        ed.page_rename.set(Some(i))
                    }))
                    .child(chrome::entry("Duplicate page").on_press(move || {
                        close();
                        ed.duplicate_page(i)
                    }))
                    .when(n > 1, |v| {
                        v.child(separator())
                            .when(i > 0, |v| {
                                v.child(movement("Move up", i - 1))
                                    .child(movement("Move to top", 0))
                            })
                            .when(i + 1 < n, |v| {
                                v.child(movement("Move down", i + 1))
                                    .child(movement("Move to bottom", n - 1))
                            })
                            .child(separator())
                            .child(chrome::entry("Delete page").on_press(move || {
                                close();
                                ed.delete_page(i)
                            }))
                    })
            }
            "Width sizing" | "Height sizing" | "Horizontal constraint" | "Vertical constraint" => {
                properties::axis_menu(ed, menu, y)
            }
            "New comment" | "Edit comment" => comments::composer(ed, x, y),
            "Edit" => context::menu(ed),
            "Palette modes" => toolbar::mode_picker(ed),
            "Move tools" | "Region tools" | "Shape tools" | "Creation tools" | "Type tools"
            | "Comment tools" | "Code tools" => toolbar::picker(ed, menu),
            "Tools" => chrome::dark(218.)
                .absolute()
                .left(px(x.min(size.width.0 - 225.).max(8.)))
                .bottom(px(68.))
                .child(scroll().max_h(px((size.height.0 - 96.).max(48.))).children(
                    editor::TOOLS.iter().enumerate().map(move |(i, &name)| {
                        chrome::entry(name)
                            .on_press(move || {
                                close();
                                ed.choose(i)
                            })
                            .when(ed.tool.get() == i, |v| {
                                v.child(icon(glyph!("check"), 14., PAPER))
                            })
                    }),
                )),
            "Component configuration"
            | "Stroke settings"
            | "Corner smoothing"
            | "Edit width profile"
            | "Guide settings"
            | "Shadow settings"
            | "Effect settings" => properties::popover(ed, menu),
            "Zoom" => options::zoom(ed),
            "Prototype view" => options::play_menu(ed),
            "Quick preview" => options::preview(ed),
            "Start point" | "End point" | "Font family" | "End points" | "Stroke sides"
            | "Fill type" | "Stroke type" | "Width profile" | "Effect type" | "Canvas stacking"
            | "Guide type" | "Stroke position" => paint::choices(ed, menu),
            "Replace project font" => properties::font_panel::replacement(ed),
            "Playground" => library::playground::panel(ed),
            "Libraries" => library::manage(ed),
            "Frame presets" => view()
                .absolute()
                .right(px(ed.right_width() + 4.))
                .top(px(12.))
                .w(px(240.))
                .rounded(px(12.))
                .bg(rgb(tone(PAPER)))
                .shadow_md()
                .child(
                    scroll()
                        .h(px((size.height.0 - 24.).clamp(1., 544.)))
                        .child(inspector::frame_presets(ed, ed.selected.get())),
                ),
            "Wrap with transform" => chrome::dark(180.)
                .absolute()
                .left(px((x - 156.).clamp(8., (size.width.0 - 188.).max(8.))))
                .top(px((y + 16.).min(size.height.0 - 72.).max(8.)))
                .children([("Linear repeat", false), ("Radial repeat", true)].map(
                    move |(name, radial)| {
                        row()
                            .test_id(name)
                            .h(px(24.))
                            .px(px(8.))
                            .rounded(px(5.))
                            .hover(|v| v.bg(rgb(MENU_ACTIVE)))
                            .on_press(move || {
                                close();
                                ed.wrap_transform(radial)
                            })
                            .child(label(name).text_color(rgb(PAPER)))
                    },
                )),
            "Vector tools" => chrome::dark(190.)
                .absolute()
                .left(px((x - 48.).clamp(8., (size.width.0 - 198.).max(8.))))
                .top(px((y - 84.).max(8.)))
                .children(
                    [
                        (
                            "Shape builder",
                            "M",
                            gestures::vector::BUILDER,
                            glyph!("vector-builder"),
                        ),
                        (
                            "Variable width",
                            "⇧W",
                            gestures::vector::WIDTH,
                            glyph!("vector-width"),
                        ),
                    ]
                    .into_iter()
                    .map(move |(name, key, k, src)| {
                        row()
                            .test_id(name)
                            .h(px(24.))
                            .px(px(8.))
                            .gap(px(8.))
                            .rounded(px(5.))
                            .hover(|v| v.bg(rgb(MENU_ACTIVE)))
                            .on_press(move || {
                                close();
                                gestures::vector::tool(ed, k)
                            })
                            .child(icon(src, 16., PAPER))
                            .child(label(name).text_color(rgb(PAPER)))
                            .child(spacer())
                            .child(label(key).text_color(rgb(0xbbbbbb)))
                    }),
                ),
            "Boolean operations" => {
                let menu = chrome::dark(152.).absolute().child(operations(ed, false));
                if ed.motion.mode.get() == 0 {
                    menu.left(px((x - 8.).clamp(8., (size.width.0 - 160.).max(8.))))
                        .top(px((y - 148.).max(8.)))
                } else {
                    menu.right(px(12.)).top(px(124.))
                }
            }
            "Layer" => chrome::dark(268.)
                .absolute()
                .right(px(8.))
                .top(px(124_f32.min((size.height.0 - 396.).max(6.))))
                .when(ed.ids().len() == 1, |v| {
                    let i = ed.ids()[0];
                    let l = ed.get(i);
                    if l.locked {
                        return v;
                    }
                    let actions = if l.source.is_some() {
                        vec![
                            (
                                "Push changes to main component",
                                glyph!("arrow-down"),
                                "push",
                            ),
                            ("Detach instance", glyph!("diamond"), "detach"),
                            ("Reset instance", glyph!("rotate-clockwise"), "reset"),
                        ]
                    } else if l.component {
                        vec![("Create instance", glyph!("diamond"), "create")]
                    } else {
                        vec![("Create component", glyph!("components"), "create")]
                    };
                    v.children(actions.into_iter().map(move |(name, src, action)| {
                        row()
                            .test_id(name)
                            .h(px(26.))
                            .px(px(8.))
                            .gap(px(8.))
                            .rounded(px(5.))
                            .hover(|v| v.bg(rgb(MENU_ACTIVE)))
                            .on_press(move || {
                                close();
                                if action == "create" {
                                    context::run(ed, name)
                                } else {
                                    library::run_instance(ed, i, action)
                                }
                            })
                            .child(icon(src, 16., PAPER))
                            .child(label(name).text_color(rgb(PAPER)))
                    }))
                    .child(view().h(px(1.)).my(px(6.)).bg(rgb(0x404040)))
                })
                .child(operations(ed, true))
                .child(chrome::entry("Locate layer").on_press(move || {
                    if let Some(i) = ed.selected.get() {
                        ed.focus(i)
                    }
                    close()
                }))
                .child(chrome::entry("Edit layer").on_press(move || {
                    ed.cursor.set((size.width.0 - ed.right_width(), 128.));
                    ed.popup.set("Edit")
                }))
                .child(chrome::entry("Copy as SVG").on_press(move || {
                    close();
                    export::copy(ed)
                }))
                .child(chrome::entry("Deselect").on_press(move || {
                    ed.select(vec![]);
                    close()
                })),
            "File menu" => file_menu(ed, x, size.width.0),
            "Review changes" => panel
                .w(px((size.width.0 - 24.).clamp(218., 380.)))
                .child(extensions::dialog(ed)),
            "Share" => options::share(ed),
            _ => panel.child(item("OK", close)),
        };
        view()
            .absolute()
            .w_full()
            .h_full()
            .pointer_events(PointerEvents::BoxNone)
            .child(
                if matches!(menu, "Animation presets" | "Transform origin") {
                    view()
                        .absolute()
                        .left(px(0.))
                        .right(move || px(ed.right_width()))
                        .h_full()
                        .on_press(close)
                } else {
                    view()
                        .absolute()
                        .w_full()
                        .h_full()
                        .on_press(close)
                        .when(matches!(menu, "Edit" | "Page options"), |v| {
                            v.on_context_menu(move |_: &ContextMenuEvent| close())
                        })
                },
            )
            .child(content)
            .when(menu == "Animation presets", |v| {
                v.child(dynamic(move || {
                    ed.motion
                        .browser_origin
                        .get()
                        .map_or_else(view, |y| motion::origin_panel(ed, y))
                }))
            })
    })
}

fn dev_action(title: &'static str, glyph: &str, action: impl Fn() + 'static) -> View {
    button()
        .test_id(title)
        .tooltip(tip(title))
        .flex_row()
        .gap(px(6.))
        .px(px(8.))
        .h(px(28.))
        .border_1()
        .border_color(rgb(tone(LINE)))
        .on_press(action)
        .child(icon(glyph, 14., MUTED))
        .child(label(title))
}

pub fn inspect(ed: Editor) -> View {
    let Some(i) = ed.selected.get() else {
        return view();
    };
    let spec = handoff(ed, i);
    view()
        .gap(px(10.))
        .py(px(10.))
        .child(inspect::header(ed, i, &spec))
        .children(inspect::contrast(ed))
        .when(
            ed.layers
                .with(|ls| ls[i].component || ls[i].instance || ls[i].style.behavior.is_some()),
            |v| v.child(inspect::recommended(ed, i, &spec.css)),
        )
        .child(divider())
        .child(inspect::properties(ed, i, &spec))
        .child(inspect::interactions(ed, i))
        .child(divider())
        .child(inspect::assets(ed, i))
}

pub fn copy_css(ed: Editor) {
    if let Some(i) = ed.selected.get() {
        copy_text(ed, handoff(ed, i).css, "CSS copied");
    }
}
pub fn copy_feedback(text: String, status: Signal<&'static str>) {
    let write = set_clipboard_text(text);
    spawn(async move {
        status.set(match write.await {
            ClipboardWrite::Written => "Copied",
            ClipboardWrite::Requested => "Copy requested",
            ClipboardWrite::Failed => "Clipboard unavailable",
        })
    });
}
pub fn copy_text(ed: Editor, text: String, success: &'static str) {
    let answer = set_clipboard_text(text);
    ed.spawn(async move {
        ed.notify(match answer.await {
            ClipboardWrite::Written => success,
            ClipboardWrite::Requested => "Copy requested",
            ClipboardWrite::Failed => "Clipboard unavailable",
        });
    });
}

#[derive(serde::Serialize)]
pub(crate) struct Handoff {
    box_model: inspect::BoxModel,
    name: String,
    parent: Option<String>,
    width: f64,
    height: f64,
    left: f64,
    top: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    right: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    bottom: Option<f64>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    variables: Vec<inspect::tokens::Binding>,
    #[serde(skip_serializing_if = "String::is_empty")]
    keyframes: String,
    pub(crate) css: String,
}
pub(crate) fn handoff(ed: Editor, i: usize) -> Handoff {
    ed.layers.with(|layers| {
        let l = &layers[i];
        let mut spec = describe(l, l.parent.and_then(|p| layers.get(p)));
        if !l.bindings.is_empty() {
            ed.backgrounds.with(|pages| {
                let mode = variables::inherited_mode(layers, pages, i);
                ed.vars
                    .with(|vs| inspect::tokens::apply(&mut spec, l, vs, mode));
            });
        }
        if !l.style.keys.is_empty() {
            let (animation, rules) = micron_html::motion::css(l, i);
            spec.css += &animation;
            spec.keyframes = rules;
        }
        spec
    })
}

fn describe(l: &Layer, parent: Option<&Layer>) -> Handoff {
    let round = |n: f64| (n * 1000.).round() / 1000.;
    let relative = |a| round(l.exact(a) - parent.map_or(0., |p| p.exact(a)));
    let (x, y, w, h) = (relative(0), relative(1), l.exact(2), l.exact(3));
    Handoff {
        box_model: inspect::box_model(l),
        name: l.name.clone(),
        parent: parent.map(|p| p.name.clone()),
        width: w,
        height: h,
        left: x,
        top: y,
        right: parent.map(|p| round(p.exact(2) - x - w)),
        bottom: parent.map(|p| round(p.exact(3) - y - h)),
        variables: Vec::new(),
        keyframes: String::new(),
        css: layer_css(l, parent, x, y),
    }
}

fn css_color(color: u32, alpha: i32) -> String {
    if alpha == 100 {
        format!("#{color:06X}")
    } else {
        format!("#{color:06X}{:02X}", (alpha.clamp(0, 100) * 255 + 50) / 100)
    }
}

fn layer_css(l: &Layer, parent: Option<&Layer>, x: f64, y: f64) -> String {
    let s = &l.style;
    let flow = parent.filter(|p| p.style.container && !s.absolute);
    let mut css = if flow.is_some() {
        String::from("position: relative;\n")
    } else {
        format!("position: absolute;\nleft: {x}px;\ntop: {y}px;\n")
    };
    if let Some(name) = &s.blend {
        css += &format!("mix-blend-mode: {name};\n");
    }
    if let Some(p) = flow.filter(|p| !p.auto_gap() && p.gap < 0 && s.rank > 0) {
        let side = if p.flow == 1 { "top" } else { "left" };
        css += &format!("margin-{side}: {}px;\n", p.gap);
    }
    if let Some(grid) = flow.filter(|p| p.flow == 3) {
        for (name, n) in [
            (
                "column",
                s.span[0].clamp(1, grid.style.columns.clamp(1, 128) as usize),
            ),
            ("row", s.span[1].clamp(1, 64)),
        ] {
            if n > 1 {
                css += &format!("grid-{name}: span {n};\n")
            }
        }
    }
    for (a, axis) in ["width", "height"].iter().enumerate() {
        let value = match s.sizing[a] {
            layout::Size::Hug => "fit-content".into(),
            layout::Size::Fill if flow.is_some_and(|p| p.flow == [2, 1][a]) => {
                css += "flex: 1 1 0%;\n";
                "auto".into()
            }
            layout::Size::Fill if flow.is_some() => "100%".into(),
            _ => format!("{}px", l.exact(a + 2)),
        };
        css += &format!("{axis}: {value};\n");
    }
    css += &format!("opacity: {};\n", l.opacity as f32 / 100.);
    if l.clip {
        css += "overflow: hidden;\n";
    }
    if l.stroke && !s.container {
        css += "box-sizing: border-box;\n";
    }
    for (a, axis) in ["width", "height"].iter().enumerate() {
        if s.minimum[a] > 0 {
            css += &format!("min-{axis}: {}px;\n", s.minimum[a])
        }
        if s.maximum[a] > 0 {
            css += &format!("max-{axis}: {}px;\n", s.maximum[a])
        }
    }
    if s.container {
        let [t, r, b, left] = s.padding_edges();
        css += &format!("box-sizing: border-box;\npadding: {t}px {r}px {b}px {left}px;\n");
        let [col, row] = l.gaps_xy().map(|n| n.max(0));
        if l.flow == 3 {
            let cols = s.columns.clamp(1, 128) as usize;
            let tracks = s.tracks.as_ref();
            let sizes = |values: &[i32], count: usize| {
                (0..count)
                    .map(|i| match values.get(i).copied().unwrap_or(-1) {
                        n if n > 0 => format!("{n}px"),
                        n => format!("{}fr", n.unsigned_abs()),
                    })
                    .collect::<Vec<_>>()
                    .join(" ")
            };
            let columns = tracks
                .filter(|t| !t[0].is_empty())
                .map_or_else(|| format!("repeat({cols}, 1fr)"), |t| sizes(&t[0], cols));
            css += &format!(
                "display: grid;\ngrid-template-columns: {columns};\ngap: {}px {}px;\n",
                row, col
            );
            if let Some(t) = tracks.filter(|t| !t[1].is_empty()) {
                css += &format!("grid-template-rows: {};\n", sizes(&t[1], t[1].len()));
            }
        } else {
            let vertical = l.flow == 1;
            let [a, b] = l.flow_axes(s.alignment_xy());
            let pos = ["flex-start", "center", "flex-end"];
            let auto = l.auto_gap();
            css += &format!(
                "display: flex;\nflex-direction: {};\nflex-wrap: {};\njustify-content: {};\nalign-items: {};\ngap: {row}px {col}px;\n",
                if vertical { "column" } else { "row" },
                if s.wrap { "wrap" } else { "nowrap" },
                if auto { "space-between" } else { pos[a] },
                if !vertical && s.text_baseline {
                    "baseline"
                } else {
                    pos[b]
                }
            );
        }
    }
    if l.filled {
        if let Some(bitmap) = &s.bitmap {
            match s.image_mode {
                4 => {
                    css += &format!(
                        "background-repeat: repeat;\nbackground-size: {}px {}px;\n",
                        bitmap.w, bitmap.h
                    )
                }
                2 => {
                    let [left, top, w, h] = bitmap.placement(l);
                    css += &format!(
                        "background-size: {w}px {h}px;\nbackground-position: {left}px {top}px;\nbackground-repeat: no-repeat;\n"
                    );
                }
                mode => {
                    css += &format!(
                        "object-fit: {};\n",
                        match mode {
                            1 => "contain",
                            3 => "fill",
                            _ => "cover",
                        }
                    )
                }
            }
        } else if s.gradient == 0 {
            let prop = if l.kind == 4 {
                "color"
            } else if l.has_vector_path() {
                "fill"
            } else {
                "background"
            };
            css += &format!("{prop}: {};\n", css_color(l.fill, s.alpha));
        } else {
            let (w, h) = (l.w.max(1) as f32, l.h.max(1) as f32);
            let percent = |v: f32| (v * 10000.).round() / 100.;
            // CSS paints along the full box projection. Map imported endpoints
            // onto that axis, including stops outside the visible rectangle.
            let mut projection = None;
            let kind = match s.gradient {
                1 if s.gradient_space.is_some() => {
                    let [a, b, x, ..] = s.gradient_matrix(w, h);
                    let span = a.abs() + b.abs();
                    if span > 0. {
                        projection = Some((x + a.min(0.) + b.min(0.), span));
                    }
                    let degrees = ((b / h).atan2(a / w).to_degrees() + 90.).rem_euclid(360.);
                    format!("linear-gradient({}deg", (degrees * 100.).round() / 100.)
                }
                1 if s.gradient_angle == 0 => "linear-gradient(to right".to_owned(),
                1 => format!(
                    "linear-gradient({}deg",
                    (s.gradient_angle.rem_euclid(360) + 90) % 360
                ),
                2 if s.gradient_space.is_some() => {
                    let [a, b, c, d, x, y] = s.gradient_to_layer(w, h);
                    // CSS radial ellipses are axis-aligned. Project the radii onto
                    // the box axes for the closest bounds when the paint is skewed.
                    let rx = percent(a.hypot(c) * 0.5 / w);
                    let ry = percent(b.hypot(d) * 0.5 / h);
                    let cx = percent((x + (a + c) * 0.5) / w);
                    let cy = percent((y + (b + d) * 0.5) / h);
                    format!("radial-gradient(ellipse {rx}% {ry}% at {cx}% {cy}%")
                }
                _ => "radial-gradient(circle".to_owned(),
            };
            css += &format!("background: {kind}");
            let ramp = s.gradient_stops(l.fill);
            for (i, &(pct, color, alpha)) in ramp.iter().enumerate() {
                css += &format!(
                    ", {}",
                    css_color(color, (s.alpha * i32::from(alpha) + 50) / 100)
                );
                if let Some((offset, span)) = projection {
                    let position = percent((f32::from(pct) / 100. - offset) / span);
                    css += &format!(" {position}%");
                } else if i > 0 && i + 1 < ramp.len() {
                    css += &format!(" {pct}%");
                }
            }
            css += ");\n";
        }
    }
    if l.kind == 4 && l.filled && s.gradient != 0 && s.bitmap.is_none() {
        css += "background-clip: text;\ncolor: transparent;\n";
    }
    if l.has_vector_path() && !l.filled {
        css += "fill: none;\n";
    }
    if l.stroke && l.has_vector_path() {
        css += &format!(
            "stroke: {};\nstroke-width: {}px;\nstroke-linecap: {};\nstroke-linejoin: {};\n",
            css_color(s.stroke_color, s.stroke_alpha),
            s.stroke_width(),
            ["butt", "round", "square"][s.cap],
            ["round", "miter", "bevel"][s.stroke_join]
        );
        if let Some(pattern) = l.dash_pattern() {
            css += &format!("stroke-dasharray: {pattern};\n");
        }
        if s.stroke_join == 1 && s.miter_angle.is_some() {
            css += &format!("stroke-miterlimit: {};\n", l.miter_limit());
        }
    } else if l.stroke {
        css += &format!(
            "{}: {}px solid {};\n",
            [
                "border",
                "border-top",
                "border-right",
                "border-bottom",
                "border-left"
            ][s.stroke_side],
            s.stroke_width(),
            css_color(s.stroke_color, s.stroke_alpha)
        );
    }
    if l.kind == 7 {
        css += "border-radius: 50%;\n";
    } else if let Some([a, b, c, d]) = l.style.corners {
        css += &format!("border-radius: {a}px {b}px {d}px {c}px;\n");
    } else if l.radius > 0 {
        css += &format!("border-radius: {}px;\n", l.radius);
    }
    let effects = l.effect_stack();
    for (kind, property) in [(2, "filter"), (3, "backdrop-filter")] {
        let values = effects
            .iter()
            .filter(|fx| !fx.muted && fx.effect == kind)
            .map(|fx| format!("blur({}px)", fx.blur as f32 / 2.))
            .collect::<Vec<_>>();
        if !values.is_empty() {
            css += &format!("{property}: {};\n", values.join(" "));
        }
    }
    let shadows = effects
        .into_iter()
        .filter(|fx| !fx.muted && fx.effect < 2)
        .map(|fx| {
            format!(
                "{}{}px {}px {}px {}px {}",
                if fx.effect == 0 { "inset " } else { "" },
                fx.offset_x,
                fx.offset_y,
                fx.blur,
                fx.spread,
                css_color(fx.tint, fx.strength)
            )
        })
        .collect::<Vec<_>>();
    if !shadows.is_empty() {
        css += &format!("box-shadow: {};\n", shadows.join(", "));
    }
    if l.angle != 0 || l.flip_x || l.flip_y {
        css += &format!("transform: rotate({}deg)", l.angle);
        if l.flip_x {
            css += " scaleX(-1)";
        }
        if l.flip_y {
            css += " scaleY(-1)";
        }
        css += ";\n";
    }
    if l.kind == 4 {
        css += &format!(
            "text-align: {};\ntext-decoration: {};\n",
            ["left", "center", "right"][s.text_align[0]],
            ["none", "underline", "line-through"][s.decoration]
        );
        css += &format!(
            "line-height: {}px;\nfont-size: {}px;\nfont-weight: {};\n",
            l.leading_px(),
            l.font_px(),
            l.weight()
        );
        css += &format!(
            "font-family: '{}';\nletter-spacing: {}px;\n",
            l.font_name().replace('\\', "\\\\").replace('\'', "\\'"),
            l.text_px(document::TextMetric::Tracking)
        );
        let t = &l.style.typography;
        if l.text_px(document::TextMetric::Indent) > 0. {
            css += &format!(
                "text-indent: {}px;\n",
                l.text_px(document::TextMetric::Indent)
            )
        }
        if t.no_kerning {
            css += "font-kerning: none;\n"
        }
        if t.small_caps {
            css += "font-variant: small-caps;\n"
        }
        let axes = fonts::variations_css(l);
        if !axes.is_empty() {
            css += &format!("font-variation-settings: {axes};\n")
        }
    }
    css
}

fn operations(ed: Editor, with_mask: bool) -> View {
    let close = move || ed.dismiss_popup();
    view().children(
        [
            ("Use as mask", "⌥⌘M", glyph!("boolean-mask")),
            ("Union", "⌥⇧U", glyph!("boolean-union")),
            ("Subtract", "⌥⇧S", glyph!("boolean-subtract")),
            ("Intersect", "⌥⇧I", glyph!("boolean-intersect")),
            ("Exclude", "⌥⇧E", glyph!("boolean-exclude")),
            ("Flatten", "⌥⇧F", glyph!("boolean-flatten")),
        ]
        .into_iter()
        .skip(usize::from(!with_mask))
        .map(move |(op, key, icon_src)| {
            view()
                .child(
                    row()
                        .test_id(op)
                        .h(px(24.))
                        .px(px(8.))
                        .gap(px(8.))
                        .rounded(px(5.))
                        .hover(|v| v.bg(rgb(MENU_ACTIVE)))
                        .on_press(move || {
                            close();
                            boolean::apply(ed, op)
                        })
                        .child(icon(icon_src, 16., PAPER))
                        .child(label(op).text_color(rgb(PAPER)))
                        .child(spacer())
                        .child(label(key).text_color(rgb(0xbbbbbb))),
                )
                .when(with_mask && matches!(op, "Use as mask" | "Flatten"), |v| {
                    v.child(view().h(px(1.)).my(px(6.)).bg(rgb(0x404040)))
                })
        }),
    )
}

#[cfg(test)]
mod dev_tests {
    use super::*;
    #[test]
    fn imported_card_keeps_effects_in_dev_css() {
        let source=br#"<div style="width:240px;height:80px;background:white;mix-blend-mode:multiply;filter:blur(1.5px);backdrop-filter:blur(8px);box-shadow:0 4px 8px black;border-radius:1px 2px 3px 4px"></div>"#;
        let (doc, _) = micron_html::import::read(source, None).unwrap();
        let data = crate::export::encode(&doc.layers, 1, "HTML", None).unwrap();
        let (reopened, _) = micron_html::import::read(&data, None).unwrap();
        let card = &reopened.layers[1];
        assert_eq!(card.radii(), [1, 2, 4, 3]);
        let css = layer_css(card, None, 0., 0.);
        for line in [
            "mix-blend-mode: multiply;",
            "filter: blur(1.5px);",
            "backdrop-filter: blur(8px);",
            "border-radius: 1px 2px 3px 4px;",
            "box-shadow: 0px 4px 8px 0px #000000;",
        ] {
            assert!(css.lines().any(|v| v == line), "{css}");
        }
    }

    #[test]
    fn fractional_handoff_and_auto_layout() {
        let mut p = Layer::new("Parent", 0);
        p.x = 100;
        p.set_fraction(0, 100.125);
        let mut child = Layer::new("Child", 0);
        child.w = 240;
        child.x = 113;
        child.set_fraction(0, 113.375);
        child.set_fraction(2, 240.25);
        let spec = describe(&child, Some(&p));
        let json = serde_json::to_value(&spec).unwrap();
        let css = spec.css;
        assert_eq!(json["left"], 13.25);
        assert_eq!(json["width"], 240.25);
        assert_eq!(json["css"], css);
        assert_eq!(spec.left, 13.25);
        assert_eq!(json["right"], -133.5);
        assert_eq!(json["bottom"], 0.0);
        assert!(css.contains("left: 13.25px;"));
        p.style.container = true;
        p.flow = 2;
        child.style.absolute = false;
        child.style.sizing = [layout::Size::Fill, layout::Size::Hug];
        let css = describe(&child, Some(&p)).css;
        assert!(!css.contains("position: absolute"));
        assert!(css.contains("flex: 1 1 0%") && css.contains("height: fit-content"));
    }
    #[test]
    fn handoff_preserves_grid_tracks_spans_text_and_alpha() {
        let mut grid = Layer::new("Grid", 0);
        grid.flow = 3;
        grid.style.container = true;
        grid.style.columns = 3;
        grid.style.tracks = Some([vec![48, -2], vec![32, -1]]);
        let css = describe(&grid, None).css;
        assert!(css.contains("grid-template-columns: 48px 2fr 1fr;"));
        assert!(css.contains("grid-template-rows: 32px 1fr;"));
        let mut label = Layer::new("Title", 0);
        label.kind = 4;
        label.style.span = [2, 3];
        label.filled = true;
        label.fill = 0x1155aa;
        label.style.alpha = 50;
        label.shadow = true;
        label.style.effect = 1;
        label.style.strength = 50;
        label.style.tint = 0x345678;
        let css = describe(&label, Some(&grid)).css;
        assert!(css.contains("grid-column: span 2;") && css.contains("grid-row: span 3;"));
        assert!(css.contains("color: #1155AA80;") && !css.contains("background:"));
        assert!(css.contains("#34567880;"));
        label.style.absolute = true;
        assert!(!describe(&label, Some(&grid)).css.contains("grid-column"));
    }
    #[test]
    fn vector_strokes_use_svg_properties() {
        let mut l = Layer::new("Path", 0);
        l.points = vec![(0., 0.), (1., 1.)];
        l.filled = false;
        l.stroke = true;
        l.style.cap = 1;
        l.style.stroke_join = 2;
        l.style.weight = 3;
        let css = describe(&l, None).css;
        for rule in [
            "fill: none;",
            "stroke-width: 3px;",
            "stroke-linecap: round;",
            "stroke-linejoin: bevel;",
        ] {
            assert!(css.contains(rule), "{css}");
        }
        assert!(!css.contains("border:"));
    }
    #[test]
    fn image_modes_and_gradient_stops() {
        let mut l = Layer::new("Test", 0);
        l.filled = true;
        let png = resvg::tiny_skia::Pixmap::new(3, 4)
            .unwrap()
            .encode_png()
            .unwrap();
        l.style.bitmap = Some(media::Bitmap::load(&png).unwrap());
        for (mode, rule) in [
            "object-fit: cover",
            "object-fit: contain",
            "background-position:",
            "object-fit: fill",
            "background-size: 3px 4px",
        ]
        .iter()
        .enumerate()
        {
            l.style.image_mode = mode;
            assert!(describe(&l, None).css.contains(rule));
        }
        l.style.bitmap = None;
        l.style.gradient = 1;
        l.style.alpha = 50;
        l.style.stops = vec![(85, 0xaabbcc), (10, 0xff0011)];
        l.style.gradient_angle = 45;
        let css = describe(&l, None).css;
        assert!(css.contains("linear-gradient(135deg"));
        assert!(css.contains("#FF001180 10%, #AABBCC80 85%"));
        l.style.gradient_space = Some(document::GradientSpace {
            matrix: [2., 0., -0.5, 0., 1., 0.],
            initial_angle: 45,
        });
        let css = describe(&l, None).css;
        assert!(
            css.contains("linear-gradient(90deg") && css.contains(" 25%,") && css.contains(" 75%)")
        );
        l.style.gradient = 2;
        l.style.gradient_angle = 0;
        l.style.gradient_space = Some(document::GradientSpace {
            matrix: [0.6329114, 0., 0.29113925, 0., 0.6329114, 0.34810126],
            initial_angle: 0,
        });
        assert!(
            describe(&l, None)
                .css
                .contains("radial-gradient(ellipse 79% 79% at 33% 24%")
        );
    }
}
