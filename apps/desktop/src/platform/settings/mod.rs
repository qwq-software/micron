use crate::*;
mod nudge;
pub(crate) use nudge::nudge_fields;
use serde::{Deserialize, Serialize};
use std::{fs, path::PathBuf};

#[derive(Clone, Copy, Default, Serialize, Deserialize, PartialEq)]
pub struct Appearance {
    pub dark: bool,
    #[serde(default)]
    pub language: locale::Language,
}
#[derive(Clone, Default, Serialize, Deserialize, PartialEq)]
struct Preferences {
    #[serde(default)]
    nudges: Option<[f64; 2]>,
    #[serde(default)]
    name: String,
    ui: Appearance,
    endpoint: String,
    model: String,
    keyed: bool,
    #[serde(default)]
    auto_install: bool,
}
pub fn directory() -> Option<PathBuf> {
    std::env::var_os("MICRON_SETTINGS_DIR")
        .map(PathBuf::from)
        .or_else(|| {
            std::env::var_os("HOME")
                .or_else(|| std::env::var_os("USERPROFILE"))
                .map(|s| PathBuf::from(s).join(".micron"))
        })
}

fn path() -> Option<PathBuf> {
    directory().map(|p| p.join("settings.json"))
}
fn preferences() -> std::io::Result<Preferences> {
    let file = path().ok_or(std::io::ErrorKind::NotFound)?;
    match fs::read(file) {
        Ok(bytes) => Ok(serde_json::from_slice(&bytes)?),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Preferences::default()),
        Err(e) => Err(e),
    }
}

fn persist(p: &Preferences) -> std::io::Result<()> {
    let file = path().ok_or(std::io::ErrorKind::NotFound)?;
    fs::create_dir_all(file.parent().unwrap())?;
    let temp = file.with_extension(format!("{}.tmp", std::process::id()));
    fs::write(&temp, serde_json::to_vec_pretty(p)?)?;
    fs::rename(temp, file)
}
#[cfg(target_os = "macos")]
const SERVICE: &str = "Micron AI";
#[cfg(target_os = "macos")]
pub fn read_key(url: &str) -> Result<String, &'static str> {
    security_framework::passwords::get_generic_password(SERVICE, url)
        .ok()
        .and_then(|b| String::from_utf8(b).ok())
        .ok_or("Cannot read Keychain. Re-enter the key")
}
#[cfg(not(target_os = "macos"))]
pub fn read_key(_: &str) -> Result<String, &'static str> {
    Err("Re-enter the API key")
}

#[derive(Clone, Copy)]
pub struct Settings {
    #[cfg(all(windows, target_arch = "x86_64"))]
    pub update: Signal<updates::Status>,
    pub auto_install: Signal<bool>,
    saved: Signal<Preferences>,
    name: Signal<String>,
    pub ui: Signal<Appearance>,
    pub open: Signal<bool>,
    endpoint: Signal<String>,
    key: Signal<String>,
    session_key: Signal<String>,
    keep: Signal<bool>,
    pub chat: chat::Chat,
    pub prompt: Signal<String>,
    pub model: Signal<String>,
    pub models: Signal<Vec<String>>,
    pub status: Signal<&'static str>,
    pub busy: Signal<bool>,
    pub generation: Signal<u64>,
    pub pending: Signal<Option<ai::Request>>,
    pub target: Signal<Option<ai_design::Target>>,
}
impl Settings {
    pub fn new() -> Self {
        let p = preferences().unwrap_or_default();

        Self {
            ui: signal(p.ui),
            open: signal(false),
            endpoint: signal(p.endpoint.clone()),
            chat: chat::Chat::new(),
            prompt: signal(String::new()),
            model: signal(p.model.clone()),
            keep: signal(p.keyed),
            #[cfg(all(windows, target_arch = "x86_64"))]
            update: signal(updates::Status::Idle),
            auto_install: signal(p.auto_install),
            name: signal(p.name.clone()),
            saved: signal(p),
            key: signal(String::new()),
            session_key: signal(String::new()),
            models: signal(vec![]),
            status: signal(""),
            busy: signal(false),
            generation: signal(0),
            pending: signal(None),
            target: signal(None),
        }
    }
    fn invalidate(self) {
        self.chat.interrupt();
        self.generation.update(|n| *n += 1);
        self.pending.set(None);
        self.busy.set(false);
        self.status.set("");
        self.models.set(vec![]);
        self.target.set(None)
    }
    pub fn show(self, ed: Editor) {
        self.invalidate();
        if ed.popup.get() != "Projects" {
            ed.popup.set("Settings")
        }
        self.open.set(true);
    }
    pub fn close(self, ed: Editor) {
        let p = self.saved.get();
        self.invalidate();
        self.open.set(false);
        if ed.popup.get() == "Settings" {
            ed.popup.set("")
        }
        self.name.set(p.name);
        self.ui.set(p.ui);
        self.auto_install.set(p.auto_install);
        self.endpoint.set(p.endpoint);
        self.model.set(p.model);
        self.key.set(String::new());
        self.keep.set(p.keyed || !self.session_key.get().is_empty());
    }
    fn save(self, ed: Editor) {
        let name = self.name.get();
        if !valid_name(&name) && (!name.is_empty() || self.saved.with(|p| !p.name.is_empty())) {
            self.status.set("Enter a name (1–40 characters)");
            return;
        }
        let endpoint = if self.endpoint.with(|s| s.trim().is_empty())
            && self.key.with(String::is_empty)
            && self.model.with(|s| s.trim().is_empty())
        {
            String::new()
        } else if let Ok(endpoint) = ai::base(&self.endpoint.get()) {
            endpoint
        } else {
            self.status.set("Invalid server URL");
            return;
        };
        let key = self.key.get();
        let old = self.saved.get();
        let mut keyed = self.keep.get() && old.keyed && old.endpoint == endpoint;
        #[cfg(target_os = "macos")]
        {
            use security_framework::passwords::*;
            if !key.is_empty() {
                if set_generic_password(SERVICE, &endpoint, key.as_bytes()).is_err() {
                    self.status.set("Cannot save to Keychain");
                    return;
                }
                keyed = true
            } else if old.keyed
                && old.endpoint == endpoint
                && !self.keep.get()
                && let Err(e) = delete_generic_password(SERVICE, &endpoint)
                && e.code() != -25300
            {
                self.status.set("Cannot remove key");
                return;
            }
        }
        #[cfg(not(target_os = "macos"))]
        if !self.keep.get() {
            keyed = false
        }
        let p = Preferences {
            name: name.trim().to_owned(),
            nudges: self.saved.with(|p| p.nudges),
            ui: self.ui.get(),
            endpoint,
            model: self.model.get().trim().to_owned(),
            keyed,
            auto_install: self.auto_install.get(),
        };

        let failed = persist(&p).is_err();
        if failed {
            self.status.set("Cannot save settings");
            return;
        }
        #[cfg(not(target_os = "macos"))]
        if !self.keep.get() {
            self.session_key.set(key.clone());
        }
        if old.endpoint != p.endpoint || old.model != p.model || !key.is_empty() {
            self.chat.clear();
        }
        self.saved.set(p);
        self.close(ed)
    }
    fn fetch(self) {
        if !self.open.get() || self.busy.get() {
            return;
        }
        let Ok(endpoint) = ai::base(&self.endpoint.get()) else {
            self.status.set("Invalid server URL");
            return;
        };
        if !self.keep.get() && self.key.with(String::is_empty) {
            self.status.set("API key required");
            return;
        }
        self.invalidate();
        self.status.set("Loading models…");
        self.busy.set(true);
        self.pending.set(Some(ai::Request {
            endpoint,
            key: if self.keep.get() {
                self.session_key.get()
            } else {
                self.key.get()
            },
            saved: self.keep.get() && self.saved.get().keyed,
            chat: None,
        }))
    }
    pub fn configured(self) -> bool {
        self.saved.with(|p| {
            !p.endpoint.is_empty()
                && !p.model.is_empty()
                && (p.keyed || !self.session_key.with(String::is_empty))
        })
    }
    pub fn cancel(self) {
        self.chat.paused.set(true);
        self.invalidate()
    }
    pub fn ask(self, ed: Editor, prompt: String) {
        if prompt.trim().is_empty() {
            return;
        }
        if !self.configured() {
            self.show(ed);
            return;
        }
        let prompt = prompt.trim().to_owned();
        if prompt.len() > 12000 {
            self.status.set("Prompt too large");
            return;
        }
        let task = chat::Task::new(ed, prompt.clone());
        if self.busy.get() || (!self.chat.paused.get() && !self.chat.queue.with(Vec::is_empty)) {
            if self.chat.queue.with(Vec::len) >= 8 {
                self.status.set("Queue full");
                return;
            }
            self.chat.queue.update(|q| q.push(task));
        } else {
            if self.chat.queue.with(Vec::is_empty) {
                self.chat.paused.set(false);
            }
            if !self.start_task(ed, task) {
                return;
            }
        }
        self.chat.files.set(vec![]);
        if self.prompt.with(|draft| draft.trim() == prompt) {
            self.prompt.set(String::new());
        }
    }
    pub fn start_task(self, ed: Editor, task: chat::Task) -> bool {
        let p = self.saved.get();
        let (mut target, mut data) =
            match ai_design::context(ed, task.prompt.clone(), task.detached) {
                Ok(v) => v,
                Err(e) => {
                    self.status.set(e);
                    return false;
                }
            };
        self.invalidate();
        self.busy.set(true);
        target.ask_only = task.ask;
        let model = if task.model.is_empty() {
            p.model
        } else {
            task.model.clone()
        };
        self.chat.last.set(Some(task.clone()));
        self.chat.begin(ed, task, &mut data);
        self.target.set(Some(target));
        self.pending.set(Some(ai::Request {
            endpoint: p.endpoint,
            key: self.session_key.get(),
            saved: p.keyed,
            chat: Some((model, data)),
        }));
        true
    }
}
fn choice(
    id: &'static str,
    title: &'static str,
    selected: bool,
    action: impl Fn() + 'static,
) -> View {
    center()
        .test_id(id)
        .flex_1()
        .h(px(30.))
        .rounded(px(6.))
        .bg(rgb(if selected { tone(SELECT) } else { tone(GRAY) }))
        .hover(move |v| {
            v.bg(rgb(if selected {
                if theme::is_dark() { 0x205071 } else { 0xd2ebff }
            } else {
                tone(0xeeeeee)
            }))
        })
        .on_press(action)
        .child(bold(title).text_color(rgb(if selected {
            if theme::is_dark() {
                tone(BLUE)
            } else {
                0x075bb3
            }
        } else {
            tone(INK)
        })))
}
pub fn trigger(ed: Editor) -> View {
    let trigger = outline()
        .test_id("Settings")
        .w(px(32.))
        .h(px(32.))
        .justify_center()
        .hover(|v| v.bg(rgb(tone(GRAY))))
        .on_press(move || ed.settings.show(ed))
        .child(icon(glyph!("adjustments"), 18., INK));
    #[cfg(all(windows, target_arch = "x86_64"))]
    let trigger = trigger.child(when(
        move || matches!(ed.settings.update.get(), updates::Status::Available(_)),
        move || {
            view()
                .absolute()
                .right(px(3.))
                .top(px(3.))
                .w(px(7.))
                .h(px(7.))
                .rounded(px(4.))
                .bg(rgb(BLUE))
                .pointer_events(PointerEvents::None)
        },
    ));
    trigger
}
fn languages(ui: Signal<Appearance>) -> View {
    let current = ui.get_untracked().language;
    view()
        .gap(px(5.))
        .children(locale::Language::OPTIONS.chunks(4).map(move |items| {
            row()
                .gap(px(5.))
                .children(items.iter().copied().map(move |(language, id, title)| {
                    choice(id, title, current == language, move || {
                        ui.update(|a| a.language = language)
                    })
                }))
        }))
}
fn field() -> View {
    row()
        .h(px(34.))
        .gap(px(6.))
        .px(px(9.))
        .rounded(px(6.))
        .border_1()
        .border_color(rgb(tone(LINE)))
        .focus_within(|s| s.border_color(rgb(BLUE)))
}
pub fn dialog(ed: Editor) -> View {
    let s = ed.settings;
    let a = s.ui.get_untracked();
    let choose = |title, id, active, change: fn(&mut Appearance)| {
        choice(id, title, active, move || s.ui.update(change))
    };
    let body = view()
        .p(px(18.))
        .gap(px(10.))
        .child(label("Display name"))
        .child(name_field(s.name, move || s.save(ed)))
        .child(label("Language"))
        .child(languages(s.ui))
        .child(
            row()
                .gap(px(5.))
                .child(label("Appearance").w(px(156.)))
                .child(choose("Light", "Light", !a.dark, |ui| ui.dark = false))
                .child(choose("Dark", "Dark", a.dark, |ui| ui.dark = true)),
        );
    #[cfg(all(windows, target_arch = "x86_64"))]
    let body = body
        .child(divider())
        .child(updates::panel(ed))
        .child(dynamic(move || {
            let auto = s.auto_install.get();
            row()
                .gap(px(5.))
                .child(label("On startup").w(px(156.)))
                .child(choice("Notify only", "Notify only", !auto, move || {
                    s.auto_install.set(false)
                }))
                .child(choice("Auto install", "Auto install", auto, move || {
                    s.auto_install.set(true)
                }))
        }));
    let body =
        body.child(divider().my(px(4.)))
            .child(bold("AI · OpenAI compatible").text_size(px(13.)))
            .child(label("Server URL"))
            .child(
                field().child(
                    input()
                        .test_id("AI endpoint")
                        .placeholder("https://api.openai.com/v1")
                        .flex_1()
                        .text_size(px(12.))
                        .text_color(rgb(tone(INK)))
                        .value(move || s.endpoint.get())
                        .on_change(move |v: &str| {
                            s.invalidate();
                            s.endpoint.set(v.into());
                            s.keep.set(false);
                            s.key.set(String::new());
                            s.model.set(String::new())
                        })
                        .on_submit(move |_: &str| s.fetch()),
                ),
            )
            .child(label("API key"))
            .child(
                field()
                    .child(
                        input()
                            .test_id("AI key")
                            .flex_1()
                            .masked(true)
                            .text_size(px(12.))
                            .text_color(rgb(tone(INK)))
                            .placeholder(move || {
                                if s.keep.get() {
                                    "••••••••••••"
                                } else {
                                    tr("API key required")
                                }
                            })
                            .value(move || s.key.get())
                            .on_change(move |v: &str| {
                                s.invalidate();
                                s.keep.set(false);
                                s.key.set(v.trim().to_owned())
                            })
                            .on_submit(move |_: &str| s.fetch()),
                    )
                    .child(
                        button()
                            .test_id("Clear key")
                            .on_press(move || {
                                s.invalidate();
                                s.keep.set(false);
                                s.key.set(String::new())
                            })
                            .child(label("Clear").text_color(rgb(tone(MUTED)))),
                    ),
            )
            .child(
                label(if cfg!(target_os = "macos") {
                    "Key stored in macOS Keychain for this URL"
                } else {
                    "Key used only for this session"
                })
                .text_color(rgb(tone(MUTED))),
            )
            .child(
                row().child(bold("Agent model")).child(spacer()).child(
                    button()
                        .test_id("Fetch models")
                        .h(px(24.))
                        .on_press(move || s.fetch())
                        .child(label("Refresh models").text_color(rgb(tone(BLUE)))),
                ),
            )
            .child(
                field().child(
                    input()
                        .test_id("Agent model")
                        .flex_1()
                        .text_size(px(12.))
                        .text_color(rgb(tone(INK)))
                        .placeholder(tr("Choose or enter a model ID"))
                        .value(move || s.model.get())
                        .on_change(move |v: &str| s.model.set(v.to_owned())),
                ),
            )
            .child(dynamic(move || {
                let ids = s.models.get();
                view()
                    .h(px((ids.len().min(4) * 28) as f32))
                    .child(scroll().flex_1().child(view().children(ids.into_iter().map(
                        move |id| {
                            let title = id.clone();
                            let selected = id.clone();
                            button()
                                .h(px(28.))
                                .items_start()
                                .px(px(8.))
                                .test_id(&format!("model-{id}"))
                                .bg(move || {
                                    rgb(tone(if s.model.get() == selected {
                                        SELECT
                                    } else {
                                        PAPER
                                    }))
                                })
                                .on_press(move || {
                                    s.model.set(id.clone());
                                    s.status.set("")
                                })
                                .child(
                                    text(title)
                                        .text_size(px(12.))
                                        .text_color(rgb(tone(INK)))
                                        .number_of_lines(1),
                                )
                        },
                    ))))
            }))
            .child(
                text(move || tr(s.status.get()))
                    .text_size(px(11.))
                    .text_color(rgb(tone(MUTED))),
            );

    center()
        .absolute()
        .w_full()
        .h_full()
        .bg(rgba(0x00000070))
        .child(
            view()
                .absolute()
                .w_full()
                .h_full()
                .on_press(move || s.close(ed)),
        )
        .child(
            view()
                .w(px(480.))
                .h(move || px((window().height.0 - 48.).min(648.)))
                .rounded(px(14.))
                .shadow_xs()
                .bg(rgb(tone(PAPER)))
                .child(
                    row()
                        .h(px(46.))
                        .px(px(16.))
                        .child(bold("Settings").text_size(px(13.)))
                        .child(spacer())
                        .child(
                            button()
                                .test_id("Close settings")
                                .w(px(26.))
                                .h(px(26.))
                                .on_press(move || s.close(ed))
                                .child(icon(glyph!("x"), 16., INK)),
                        ),
                )
                .child(divider())
                .child(scroll().flex_1().child(body))
                .child(divider())
                .child(
                    row()
                        .h(px(56.))
                        .px(px(16.))
                        .gap(px(10.))
                        .child(spacer())
                        .child(
                            button()
                                .h(px(32.))
                                .px(px(12.))
                                .on_press(move || s.close(ed))
                                .child(label("Cancel")),
                        )
                        .child(
                            primary_button()
                                .test_id("Save settings")
                                .h(px(32.))
                                .px(px(18.))
                                .on_press(move || s.save(ed))
                                .child(bold("Save").text_color(rgb(PAPER))),
                        ),
                ),
        )
}

mod welcome;
pub(crate) use welcome::welcome;
use welcome::{name_field, valid_name};
