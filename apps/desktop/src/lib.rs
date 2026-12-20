use catalog::AssetExt;
use nsh_core as ui;
use ui::element::ImageSrc;
use ui::element::desktop::window as app_window;
use ui::element::input;
use ui::prelude::*;

macro_rules! glyph {
    ($name:literal) => {
        include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/icons/",
            $name,
            ".svg"
        ))
    };
}

mod canvas;
mod components;
mod editing;
mod files;
mod inspector;
mod integrations;
mod interface;
mod platform;

use canvas::{advanced, boolean, drawing, editor, faces, gestures, interaction};
use components::{catalog, library, structure, variables, variants};
use editing::{commands, layout, motion, numeric, prototype, tree};
use files::{export, history, media, project, workspace};
use inspector::{paint, properties};
pub use integrations::local_mcp;
use integrations::{ai, ai_design, bridge, chat, extensions};
use interface::theme::{self, tone};
use interface::widgets::*;
use interface::{
    chrome, comments, context, locale, menu, options, panels, sidebar, split, toolbar,
};
use locale::translate as tr;
use micron_document::document;
use platform::*;
// Conversion tools share the exact same container adapter as the editor.
use editor::{Editor, Layer};
#[cfg(not(target_arch = "wasm32"))]
pub use project::archive::encode_fig;
pub use project::archive::{encode as encode_project, read as read_project};

/// Micron desktop design workspace.
#[component]
pub fn App() -> impl IntoElement {
    desktop_window(settings::welcome)
}

fn register_editor_fonts() {
    for &(file, bytes) in fonts::BUNDLED {
        let registration = register_font(bytes);
        spawn(async move {
            if let Err(error) = registration.await {
                eprintln!("Could not register {file}: {error}")
            }
        });
    }
}

pub type Startup = fn() -> (document::Document, micron_catalog::Data);
pub fn desktop(start: Option<Startup>) -> impl IntoElement {
    desktop_window(move || workspace_view(start))
}
fn desktop_window(show: impl Fn() -> View + 'static) -> impl IntoElement {
    app_window()
        .id("main")
        .title("Micron")
        .attributes({
            let mut attrs = ui::desktop::WindowAttributes::default();
            attrs.min_size = Some(Some(size(px(960.), px(480.))));
            attrs
        })
        .default_size(size(px(1440.), px(900.)))
        .content(move || {
            register_editor_fonts();
            show()
        })
}
fn workspace_view(start: Option<Startup>) -> View {
    let ed = Editor::new(start);
    if !ed.project_open.get_untracked() {
        ed.popup.set("Projects");
    }
    ed.shortcuts();

    #[cfg(all(windows, target_arch = "x86_64"))]
    if !cfg!(debug_assertions) {
        updates::run(ed, false);
    }
    project::watch_recovery(ed);
    ai::watch(ed);
    if ed.catalog.configured {
        ed.catalog.refresh();
    }
    local_mcp::watch(ed);
    workspace_shell(ed)
}
fn workspace_shell(ed: Editor) -> View {
    workspace::versions::watch(ed);
    let shell = view().flex_1();

    let shell = shell.child(dynamic(move || {
        let appearance = ed.settings.ui.get();
        // Native editor tokens must follow the workspace, even when the OS differs.
        ui::element::set_color_scheme(if appearance.dark {
            ui::platform::Appearance::Dark
        } else {
            ui::platform::Appearance::Light
        });
        provide_context(appearance);
        untracked(|| {
            view()
                .on_key_up(move |e: &ui::KeyEvent| {
                    if e.key.as_ref() == " " || e.key.as_ref() == "Space" {
                        ed.ui.hand.set(false)
                    }
                    if e.key.as_ref() == "Alt" {
                        ed.ui.measure.set(false)
                    }
                })
                .selection_color(rgb(BLUE))
                .flex_1()
                .bg(rgb(tone(PAPER)))
                .child(
                    when(move || ed.project_open.get(), move || editor_view(ed))
                        .otherwise(move || workspace::home(ed)),
                )
                .child(menu::overlay(ed))
                .child(menu::toast(ed))
                .child(when(
                    move || ed.settings.open.get(),
                    move || settings::dialog(ed),
                ))
        })
    }));
    project::drop_target(shell, ed)
}
fn editor_view(ed: Editor) -> View {
    let collapsed = ed.minimized;
    let editor = view()
        .flex_1()
        .child(
            view()
                .flex_1()
                .flex_row()
                .child(when(
                    // Keep the file tree and its native scroll position on collapse.
                    // Other tabs may own inputs, media or background tasks.
                    move || {
                        !ed.preview.get()
                            && (!collapsed.get()
                                || (ed.tab.get() == 0
                                    && !ed.layer_search.get()
                                    && ed.renaming.get().is_none()
                                    && ed.page_rename.get().is_none()))
                    },
                    move || {
                        view()
                            .flex_shrink_0()
                            .overflow_hidden()
                            .w(move || px(ed.left_width()))
                            .pointer_events(move || {
                                if collapsed.get() {
                                    PointerEvents::None
                                } else {
                                    PointerEvents::BoxNone
                                }
                            })
                            .child(sidebar::sidebar(collapsed, ed).flex_1())
                    },
                ))
                .child(
                    when(move || ed.tab.get() == 4, move || variables::table(ed))
                        .otherwise(move || editor::canvas(ed)),
                )
                .child(when(
                    move || !ed.preview.get() && ed.tab.get() != 4,
                    move || inspector::panel(ed),
                ))
                .child(when(
                    move || !ed.preview.get() && !collapsed.get(),
                    move || split::handle(ed, split::Edge::Left),
                ))
                .child(when(
                    move || !ed.preview.get() && ed.tab.get() != 4,
                    move || split::handle(ed, split::Edge::Right),
                )),
        )
        .child(when(
            move || ed.motion.active() && !ed.preview.get() && ed.tab.get() != 4,
            move || dynamic(move || motion::timeline(ed)),
        ))
        .child(when(
            move || !ed.preview.get() && ed.tab.get() != 4 && ed.popup.get() != "Actions…",
            move || toolbar::toolbar(ed),
        ))
        .child(when(
            move || collapsed.get() && !ed.preview.get(),
            move || chrome::floating(ed),
        ))
        .child(when(
            move || ed.motion.playing.get() || ed.motion.tween_end.get() > 0,
            move || {
                motion::clock(ed.motion, motion::duration(ed));
                view().absolute()
            },
        ));
    #[cfg(not(target_arch = "wasm32"))]
    let editor = editor.child(workspace::tabs::strip(ed));
    editor.child(panels::tool_detail(ed))
}
use layout::LayerLayout;
use media::BitmapView;

use variables::LayerBindings;
use variables::VariableSwatch;

#[native_module("micron/native")]
fn native(_registry: &mut Registry) {}
