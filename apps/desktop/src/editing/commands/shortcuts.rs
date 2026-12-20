use super::*;

impl Editor {
    fn used_key(self, key: &str) {
        let mut parts = key.split('+').collect::<Vec<_>>();
        let base = parts.pop().unwrap_or_default();
        let mut name = String::new();
        for (m, c) in [("alt", '⌥'), ("shift", '⇧'), ("mod", '⌘')] {
            if parts.contains(&m) {
                name.push(c)
            }
        }
        name.push_str(&base.to_ascii_uppercase());
        if !self.options.shortcut_used.with(|v| v.contains(&name)) {
            self.options.shortcut_used.update(|v| v.push(name))
        }
    }
    pub fn shortcuts(self) {
        on_key("ctrl+shift+/", move |_| {
            if self.popup.get().is_empty() && !self.preview.get() {
                self.options.shortcuts.update(|v| *v = !*v)
            }
        });
        let ed = self;
        on_key("space", move |_| {
            if ed.preview.get() && ed.motion.controls.focus.get().is_some() {
                return;
            }
            if (ed.preview.get() || ed.motion.active()) && ed.popup.get().is_empty() {
                ed.motion.toggle(motion::duration(ed))
            } else if ed.popup.get().is_empty() && ed.editing.get().is_none() {
                ed.ui.hand.set(true)
            }
        });
        on_key("f2", move |_| {
            if ed.popup.get().is_empty() && !ed.preview.get() && ed.tab.get() == 0 {
                menu::rename::start(ed)
            }
        });
        on_key("alt+l", move |_| {
            if ed.popup.get().is_empty() {
                ed.collapse_layers()
            }
        });
        for (key, i) in [
            ("v", 0),
            ("f", 1),
            ("a", 1),
            ("r", 2),
            ("p", 3),
            ("t", 4),
            ("shift+s", 5),
            ("s", toolbar::STICKY),
            ("ctrl+shift+s", toolbar::SLICE),
            ("c", 6),
            ("o", 7),
            ("h", 8),
            ("k", 19),
            ("l", 9),
            ("shift+l", 14),
            ("shift+p", 10),
            ("b", 15),
        ] {
            on_key(key, move |_| {
                if !ed.preview.get()
                    && ed.tab.get() != 4
                    && ed.popup.get().is_empty()
                    && (ed.motion.mode.get() != 3 || matches!(i, 0 | 6 | 8))
                {
                    ed.used_key(key);
                    if i == 15 && ed.motion.mode.get() == 1 && ed.vector.get().is_none() {
                        toolbar::code_tool(ed, toolbar::CODE)
                    } else if ed.vector.get().is_some() && matches!(i, 0 | 3) {
                        gestures::vector::tool(ed, if i == 0 { 0 } else { gestures::vector::PEN })
                    } else {
                        ed.choose(i)
                    }
                }
            })
        }
        for (key, x, y) in [
            ("left", -1, 0),
            ("right", 1, 0),
            ("up", 0, -1),
            ("down", 0, 1),
        ] {
            for (binding, big) in [(key.to_string(), false), (format!("shift+{key}"), true)] {
                let opt = KeyOptions {
                    repeat: true,
                    ..Default::default()
                };
                on_key_with(&binding, opt, move |_| {
                    if ed.popup.get() == "Quick preview" && x != 0 && !big {
                        options::step_preview(ed, x)
                    } else if ed.popup.get() == "Prototype view" && y != 0 && !big {
                        ed.options.play_focus.update(|focus| {
                            // First arrow focuses Present; stop at either edge.
                            *focus = Some(focus.is_some() && y > 0);
                        });
                    } else if !ed.preview.get() && ed.tab.get() != 4 && ed.popup.get().is_empty() {
                        let step = ed.settings.nudge_step(big);
                        if let Some(i) = ed.vector.get() {
                            gestures::vector::nudge(
                                ed,
                                i,
                                x as f32 * step as f32,
                                y as f32 * step as f32,
                            )
                        } else {
                            ed.nudge(x as f64 * step, y as f64 * step)
                        }
                    } else if ed.preview.get() && x != 0 && ed.motion.controls.focus.get().is_none()
                    {
                        motion::advance(ed, x)
                    }
                });
            }
        }
        for (key, k) in [("q", 1), ("shift+b", 2), ("x", 4), ("shift+e", 5)] {
            on_key(key, move |_| {
                if ed.popup.get().is_empty() {
                    gestures::vector::tool(ed, k)
                }
            });
        }
        for (key, k) in [
            ("m", gestures::vector::BUILDER),
            ("shift+w", gestures::vector::WIDTH),
        ] {
            on_key(key, move |_| {
                if ed.popup.get().is_empty() {
                    gestures::vector::tool(ed, k)
                }
            });
        }
        on_key("enter", move |_| {
            if ed.path_preview.get().is_some() && ed.popup.get().is_empty() {
                gestures::vector::preview::apply(ed);
                return;
            }
            if ed.popup.get() == "Prototype view" {
                if let Some(inline) = ed.options.play_focus.get() {
                    options::play(ed, inline);
                }
                return;
            }
            if ed.ui.crop.get().is_some() {
                ed.finish_crop(false);
                return;
            }
            if ed.tool.get() == 3 && ed.popup.get().is_empty() && !ed.preview.get() {
                ed.finish_path(false)
            } else if ed.popup.get().is_empty() && !ed.preview.get() && ed.tab.get() != 4 {
                if ed.vector.get().is_some() {
                    ed.end_vector()
                } else if !gestures::vector::enter(ed) {
                    ed.navigate("enter")
                }
            }
        });
        for (key, flag) in [
            ("mod+shift+o", ed.options.outlines),
            ("shift+'", ed.options.grid),
            ("mod+shift+'", ed.options.pixel_snap),
            ("shift+r", ed.options.rulers),
            ("shift+g", ed.options.guides),
            ("shift+c", ed.options.comments),
        ] {
            on_key(key, move |_| {
                if ed.popup.get().is_empty() && !ed.preview.get() {
                    ed.used_key(key);
                    flag.update(|v| *v = !*v)
                }
            });
        }
        on_key("shift+space", move |_| options::play(ed, true));
        on_key("alt+mod+enter", move |_| options::play(ed, false));
        on_key("mod+shift+k", move |_| {
            if ed.popup.get().is_empty() && !ed.preview.get() {
                media::place(ed)
            }
        });
        if ui::element::os() == ui::platform::Os::MacOs {
            on_key("ctrl+mod+m", move |_| {
                if ed.popup.get().is_empty() && !ed.preview.get() {
                    boolean::apply(ed, "Use as mask")
                }
            });
        }
        on_key("mod+k", move |_| {
            if ed.popup.get().is_empty() && !ed.preview.get() {
                ed.used_key("mod+k");
                ed.popup.set("Actions…")
            }
        });
        on_key_with(
            "escape",
            KeyOptions {
                when: ui::keymap::When::Always,
                ..Default::default()
            },
            move |_| ed.escape(),
        );
        for key in [
            "shift+enter",
            "tab",
            "shift+tab",
            "backspace",
            "delete",
            "mod+z",
            "mod+shift+z",
            "mod+d",
            "shift+d",
            "d",
            "alt+shift+u",
            "alt+shift+s",
            "alt+shift+i",
            "alt+shift+e",
            "alt+shift+f",
            "alt+mod+m",
            "alt+mod+o",
            "alt+mod+k",
            "mod+c",
            "alt+mod+c",
            "alt+mod+v",
            "alt+a",
            "alt+h",
            "alt+d",
            "alt+w",
            "alt+v",
            "alt+s",
            "alt+shift+h",
            "alt+shift+v",
            "mod+x",
            "mod+v",
            "mod+shift+v",
            "mod+shift+r",
            "alt+mod+g",
            "alt+mod+shift+r",
            "shift+h",
            "shift+v",
            "mod+a",
            "mod+shift+a",
            "alt+mod+a",
            "shift+a",
            "alt+shift+a",
            "mod+g",
            "mod+shift+g",
            "mod+backspace",
            "mod+delete",
            "mod+shift+l",
            "mod+shift+h",
            "mod+r",
            "mod+]",
            "mod+[",
            "alt+mod+]",
            "alt+mod+[",
            "mod+shift+]",
            "mod+shift+[",
            "]",
            "[",
            "shift+1",
            "shift+2",
            "shift+0",
            "mod+=",
            "mod+shift+=",
            "shift+=",
            "mod+-",
            "=",
            "-",
            "alt+mod+s",
            "mod+s",
            "mod+o",
            "mod+enter",
        ] {
            on_key(key, move |_| {
                if ed.preview.get() && key == "backspace" {
                    motion::back(ed);
                    return;
                }
                if ed.ui.crop.get().is_some() {
                    ed.finish_crop(false)
                }
                if ed.preview.get()
                    || !ed.popup.get().is_empty()
                    || (ed.tab.get() == 4
                        && !matches!(key, "mod+z" | "mod+shift+z" | "mod+s" | "mod+o"))
                {
                    return;
                }
                ed.used_key(key);
                match key {
                    "shift+enter" if ed.tool.get() == 3 && ed.path.with(|p| p.len() >= 2) => {
                        ed.finish_path(false);
                        ed.tool.set(3);
                    }
                    "backspace" | "delete"
                        if ed.tool.get() == 3 && !ed.path.with(Vec::is_empty) =>
                    {
                        ed.path.update(|points| {
                            points.pop();
                        });
                        ed.pen_tangents.update(|tangents| {
                            tangents.pop();
                        });
                    }
                    "shift+enter" | "tab" | "shift+tab" => ed.navigate(key),
                    "backspace" | "delete" => {
                        if let Some(i) = ed.vector.get() {
                            gestures::vector::erase(ed, i)
                        } else {
                            ed.remove()
                        }
                    }
                    "mod+z" => ed.history(false),
                    "mod+shift+z" => ed.history(true),
                    "mod+d" => ed.paste(true),
                    "alt+shift+u" => boolean::apply(ed, "Union"),
                    "alt+shift+s" => boolean::apply(ed, "Subtract"),
                    "alt+shift+i" => boolean::apply(ed, "Intersect"),
                    "alt+shift+e" => boolean::apply(ed, "Exclude"),
                    "alt+shift+f" => boolean::apply(ed, "Flatten"),
                    "alt+mod+m" => boolean::apply(ed, "Use as mask"),
                    "alt+mod+o" => boolean::outline_stroke(ed),
                    "alt+mod+k" => context::run(ed, "Create component"),
                    "shift+d" | "d"
                        if ed.drag.get() == Default::default()
                            && ed.editing.get().is_none()
                            && ed.draft.get().is_none()
                            && ed.path.with(Vec::is_empty) =>
                    {
                        if key == "shift+d" {
                            toolbar::mode(ed, if ed.motion.mode.get() == 3 { 1 } else { 3 })
                        } else if ed.motion.mode.get() != 3 {
                            toolbar::code_tool(ed, toolbar::SPEC)
                        }
                    }
                    "mod+c" => ed.copy_selection(),
                    "alt+mod+c" => ed.copy_properties(),
                    "alt+mod+v" => ed.paste_properties(),
                    "alt+a" => ed.align(0),
                    "alt+h" => ed.align(1),
                    "alt+d" => ed.align(2),
                    "alt+w" => ed.align(3),
                    "alt+v" => ed.align(4),
                    "alt+s" => ed.align(5),
                    "alt+shift+h" => ed.distribute(true),
                    "alt+shift+v" => ed.distribute(false),
                    "mod+x" => {
                        ed.copy_selection();
                        ed.remove()
                    }
                    "mod+v" => ed.paste(false),
                    "mod+shift+v" => ed.paste_over(),
                    "mod+shift+r" => ed.paste_at(true),
                    "alt+mod+shift+r" => ed.resize_to_fit(),
                    "alt+mod+g" => ed.wrap_frame(false),
                    "shift+h" => chrome::run(ed, "Flip horizontal"),
                    "shift+v" => chrome::run(ed, "Flip vertical"),
                    "mod+a" => {
                        if let Some(i) = ed.vector.get() {
                            gestures::vector::select_points(ed, i)
                        } else {
                            ed.select_all()
                        }
                    }
                    "mod+shift+a" => ed.invert_selection(),
                    "alt+mod+a" => ed.select_similar("Select matching layers"),
                    "shift+a" => ed.auto_layout(),
                    "alt+shift+a" => ed.layout(0, 0),
                    "mod+g" => ed.group(true),
                    "mod+shift+g" | "mod+backspace" | "mod+delete" => ed.group(false),
                    "mod+shift+l" => ed.lock(),
                    "mod+shift+h" => ed.toggle_visibility(),
                    "mod+r" => menu::rename::start(ed),
                    "[" | "]" if matches!(ed.tool.get(), 10 | 15) => {
                        if let Some(brush) = ed.brush() {
                            brush.update(|b| {
                                b.width = (b.width + if key == "]" { 1 } else { -1 }).clamp(1, 200)
                            })
                        }
                    }
                    "mod+]" => ed.arrange(true, false),
                    "mod+[" => ed.arrange(false, false),
                    "]" | "alt+mod+]" | "mod+shift+]" => ed.arrange(true, true),
                    "[" | "alt+mod+[" | "mod+shift+[" => ed.arrange(false, true),
                    "shift+1" => ed.fit(true),
                    "shift+2" => ed.fit(false),
                    "shift+0" => ed.set_zoom(100),
                    "=" | "shift+=" | "mod+=" | "mod+shift+=" => ed.zoom_step(true),
                    "-" | "mod+-" => ed.zoom_step(false),
                    "alt+mod+s" => workspace::versions::save(ed),
                    "mod+s" => project::save(ed),
                    "mod+o" => project::open(ed),
                    "mod+enter" => ed.settings.chat.floating.update(|b| *b = !*b),
                    _ => (),
                }
            });
        }
    }
}
