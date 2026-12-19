use super::*;
fn mcp_command(client: &str) -> String {
    let Ok(path) = std::env::current_exe() else {
        return tr("MCP unavailable").into();
    };
    let exe = path
        .to_string_lossy()
        .replace(char::from(39), if cfg!(windows) { "''" } else { r"'\''" });
    let mode = "--mcp";
    match client {
        "Codex" => format!("codex mcp add micron -- '{exe}' {mode}"),
        "Claude Code" => format!("claude mcp add --transport stdio micron -- '{exe}' {mode}"),
        _ => {
            let root = if client == "VS Code" {
                "servers"
            } else {
                "mcpServers"
            };
            serde_json::json!({(root):{"micron":{"type":"stdio","command":path,"args":[mode]}}})
                .to_string()
        }
    }
}

fn client_setup(chosen: Signal<&'static str>) -> View {
    let copied = signal("");
    view()
        .gap(px(10.))
        .child(divider())
        .child(bold("Connect a client"))
        .child(
            row()
                .p(px(3.))
                .rounded(px(7.))
                .bg(rgb(tone(GRAY)))
                .children(
                    ["Codex", "Claude Code", "Cursor", "VS Code", "Other"]
                        .into_iter()
                        .map(move |name| {
                            button()
                                .flex_1()
                                .h(px(26.))
                                .bg(move || {
                                    rgb(tone(if chosen.get() == name { PAPER } else { GRAY }))
                                })
                                .on_press(move || {
                                    chosen.set(name);
                                    copied.set("")
                                })
                                .child(label(name))
                        }),
                ),
        )
        .child(
            view()
                .child(
                    row()
                        .child(
                            text(move || {
                                tr(if matches!(chosen.get(), "Codex" | "Claude Code") {
                                    "Run in Terminal"
                                } else {
                                    "Paste into MCP configuration"
                                })
                            })
                            .text_color(rgb(tone(MUTED)))
                            .text_size(px(11.)),
                        )
                        .child(spacer())
                        .child(
                            button()
                                .test_id("copy-mcp-config")
                                .px(px(5.))
                                .h(px(22.))
                                .on_press(move || {
                                    menu::copy_feedback(mcp_command(chosen.get()), copied)
                                })
                                .child(
                                    text(move || {
                                        tr(if !copied.get().is_empty() {
                                            copied.get()
                                        } else if matches!(chosen.get(), "Codex" | "Claude Code") {
                                            "Copy command"
                                        } else {
                                            "Copy config"
                                        })
                                    })
                                    .text_size(px(11.))
                                    .text_color(rgb(tone(BLUE))),
                                ),
                        ),
                )
                .child(
                    view().rounded(px(6.)).bg(rgb(tone(GRAY))).p(px(10.)).child(
                        text(move || mcp_command(chosen.get()))
                            .font_family("Menlo")
                            .text_size(px(11.))
                            .text_color(rgb(tone(INK)))
                            .number_of_lines(4),
                    ),
                ),
        )
        .child(label("Restart the client and call editor_inspect.").text_color(rgb(tone(MUTED))))
}
fn mcp_hint(ed: Editor) -> &'static str {
    match ed.control_status.get() {
        "MCP unavailable" => return "Check local MCP permissions.",
        "MCP window busy" => return "Disable MCP in the other window, then re-enable it here.",
        "MCP off" => return "Enable MCP before requesting access.",
        _ => {}
    }
    "Apps running as your user can read and edit this window."
}
pub fn mcp(ed: Editor) -> View {
    let close = move || ed.popup.set("");
    let panel = view()
        .w(px(488.))
        .max_h(px(window().height.0 - 32.))
        .bg(rgb(tone(PAPER)))
        .rounded(px(12.))
        .shadow_xs()
        .child(
            row()
                .px(px(16.))
                .h(px(48.))
                .gap(px(9.))
                .child(icon(glyph!("code"), 18., INK))
                .child(bold("Micron MCP").text_size(px(13.)))
                .child(spacer())
                .child(
                    button()
                        .w(px(24.))
                        .h(px(24.))
                        .test_id("Close MCP")
                        .on_press(close)
                        .child(icon(glyph!("x"), 16., INK)),
                ),
        )
        .child(divider())
        .child(
            view()
                .p(px(16.))
                .gap(px(12.))
                .child(
                    row()
                        .gap(px(8.))
                        .child(view().rounded(px(4.)).w(px(8.)).h(px(8.)).bg(move || {
                            rgb(match ed.control_status.get() {
                                "MCP on" => 0x14ae5c,
                                "MCP unavailable" | "MCP window busy" => 0xf24822,
                                _ => tone(MUTED),
                            })
                        }))
                        .child(
                            text(move || tr(ed.control_status.get()))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(rgb(tone(INK)))
                                .text_size(px(12.)),
                        )
                        .child(spacer())
                        .child(
                            outline()
                                .px(px(10.))
                                .h(px(28.))
                                .test_id("toggle-mcp")
                                .hover(|v| v.bg(rgb(tone(GRAY))))
                                .on_press(move || {
                                    let enable = !ed.control.get();
                                    ed.control.set(enable);

                                    ed.control_status.set(if enable {
                                        "Connecting…"
                                    } else {
                                        "MCP off"
                                    });
                                })
                                .child(
                                    text(move || {
                                        tr(if ed.control.get() {
                                            match ed.control_status.get() {
                                                "MCP on" => "Disconnect",
                                                _ => "Disable MCP",
                                            }
                                        } else {
                                            "Enable MCP"
                                        })
                                    })
                                    .text_size(px(11.))
                                    .text_color(rgb(tone(BLUE))),
                                ),
                        ),
                )
                .child(
                    text(move || tr(mcp_hint(ed)))
                        .text_size(px(11.))
                        .text_color(rgb(tone(MUTED))),
                )
                .child(client_setup(signal("Codex"))),
        )
        .child(divider())
        .child(
            row()
                .px(px(16.))
                .h(px(50.))
                .gap(px(6.))
                .child(icon(glyph!("lock"), 14., MUTED))
                .child(label("Access ends when you quit Micron.").text_color(rgb(tone(MUTED))))
                .child(spacer())
                .child(
                    primary_button()
                        .h(px(28.))
                        .px(px(14.))
                        .on_press(close)
                        .child(bold("Done").text_color(rgb(PAPER))),
                ),
        );
    center()
        .absolute()
        .w_full()
        .h_full()
        .child(
            view()
                .absolute()
                .w_full()
                .h_full()
                .bg(rgba(0x00000073))
                .on_press(close),
        )
        .child(panel)
}
