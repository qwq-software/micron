mod installs;
use crate::*;
use installs::Installs;
pub use micron_catalog::{Asset, Data, Tool, decode_catalog};

use std::{io::Read, path::Path, sync::Arc};
use ui::file_dialog::{FileFilter, OpenDialog};

fn read(path: &Path) -> std::io::Result<Vec<u8>> {
    let mut data = Vec::new();
    std::fs::File::open(path)?
        .take(micron_catalog::MAX_BYTES + 1)
        .read_to_end(&mut data)?;
    Ok(data)
}
fn import_file(path: &Path, bytes: &[u8]) -> Option<Data> {
    use base64::{Engine, engine::general_purpose::STANDARD};
    use serde_json::{Value, json};
    let wasm = bytes.starts_with(b"\0asm");
    let plan: Value = if wasm {
        Value::Null
    } else {
        serde_json::from_slice(bytes).ok()?
    };
    if !wasm && plan["api"] != 1 {
        return decode_catalog(bytes);
    }
    let name = path.file_stem()?.to_str()?.trim();
    let id = format!("local.{}", micron_project::hex_digest(name.as_bytes()));
    let mut plugin = json!({"id":id,"version":if wasm{"2"}else{"1"},"description":name});
    if wasm {
        plugin["wasm"] = STANDARD.encode(bytes).into()
    } else {
        plugin["plan"] = plan
    }
    let package = json!({"kits":[],"tools":[{"name":name,"kind":"Plugin","category":"Local","price":"Free","author":"Local","color":0x6655dd,"path":"M5 4H19V20H5Z M8 9H16 M8 13H13","plugin":plugin}]});
    decode_catalog(&serde_json::to_vec(&package).ok()?)
}
fn local(dir: &Path, source: Option<&Path>) -> Option<Data> {
    let path = dir.join("catalog.json");
    let bytes = match read(source.unwrap_or(&path)) {
        Ok(data) => data,
        Err(e) if source.is_none() && e.kind() == std::io::ErrorKind::NotFound => {
            return Some(Data::default());
        }
        Err(_) => return None,
    };
    if let Some(path_in) = source {
        let data = micron_catalog::merge(local(dir, None)?, import_file(path_in, &bytes)?)?;
        std::fs::create_dir_all(dir).ok()?;
        project::write_atomic(&path, &serde_json::to_vec(&data).ok()?).ok()?;
        Some(data)
    } else {
        decode_catalog(&bytes)
    }
}
#[test]
fn invalid_import_preserves_local_library() {
    let scratch = tempfile::tempdir().unwrap();
    let dir = scratch.path().join("project");
    assert!(local(&dir, None).unwrap().tools.is_empty());
    std::fs::create_dir_all(&dir).unwrap();
    let src = dir.join("library.json");
    let library = br#"{"kits":[{"name":"Fixture","color":0,"items":[]}],"tools":[]}"#;
    std::fs::write(&src, library).unwrap();
    let imported = local(&dir, Some(&src)).unwrap();
    assert_eq!(imported.kits[0].name, "Fixture");
    let plan = dir.join("resize.json");
    std::fs::write(&plan, br#"{"api":1,"steps":[{"field":"w","value":12}]}"#).unwrap();
    let imported = local(&dir, Some(&plan)).unwrap();
    assert_eq!(imported.kits.len(), 1);
    assert_eq!(imported.tools[0].name, "resize");
    assert!(local(&dir, Some(&plan)).unwrap() == imported);
    std::fs::write(&src, b"not JSON").unwrap();
    assert!(local(&dir, Some(&src)).is_none());
    assert!(local(&dir, None).unwrap() == imported);
}
#[derive(Clone, Copy)]
pub struct Catalog {
    pub configured: bool,
    pub data: Signal<Arc<Data>>,
    pub status: Signal<&'static str>,
    installs: Signal<Installs>,
    pub section: Signal<Option<usize>>,
    pub page: Signal<Option<usize>>,
    pub grid: Signal<bool>,
    pub folders: Signal<bool>,
    pub source: Signal<String>,
    pub category: Signal<String>,
    pub kind: Signal<String>,
    pub price: Signal<String>,
    pub detail: Signal<Option<usize>>,
    pub recent: Signal<Vec<usize>>,
}
impl Catalog {
    pub fn new(initial: Option<Data>) -> Self {
        let configured = initial.is_none();
        Self {
            configured,
            data: signal(Arc::new(initial.unwrap_or_default())),
            status: signal(""),
            installs: signal(Installs::load(configured)),
            section: signal(None),
            page: signal(None),
            grid: signal(true),
            folders: signal(true),
            source: signal(String::new()),
            category: signal(String::new()),
            kind: signal(String::new()),
            price: signal(String::new()),
            detail: signal(None),
            recent: signal(vec![]),
        }
    }
    pub fn refresh(self) {
        self.update(None)
    }
    pub fn import(self, ed: Editor) {
        ed.spawn(async move {
            if let Ok(Some(paths)) = pick_paths(OpenDialog::files().filter(FileFilter::new(
                "Micron catalog or plugin",
                ["json", "wasm"],
            )))
            .await
                && let Some(path) = paths.into_iter().next()
            {
                self.update(Some(path));
            }
        });
    }
    fn update(self, source: Option<std::path::PathBuf>) {
        if !self.configured || self.status.get_untracked() == "Loading catalog…" {
            return;
        }
        self.status.set("Loading catalog…");
        spawn(async move {
            let result = tokio::task::spawn_blocking(move || {
                local(&settings::directory()?, source.as_deref())
            })
            .await
            .ok()
            .flatten();
            self.accept(result);
        });
    }
    fn accept(self, result: Option<Data>) {
        if let Some(data) = result {
            if self.data.with(|old| old.as_ref() != &data) {
                self.detail.set(None);
                self.recent.set(Vec::new());
                self.reset();
                self.data.set(Arc::new(data));
                if self.section.get().is_some() {
                    self.section.set(None);
                    self.page.set(None);
                }
            }
            self.status.set("");
        } else {
            self.status.set(
                if self
                    .data
                    .with(|d| !d.tools.is_empty() || !d.kits.is_empty())
                {
                    "Invalid local catalog · Retry"
                } else {
                    "Catalog unavailable · Retry"
                },
            )
        }
    }

    pub fn tool(self, i: usize) -> Option<Tool> {
        self.data.with(|d| d.tools.get(i).cloned())
    }
    pub fn reset(self) {
        for s in [self.source, self.category, self.kind, self.price] {
            s.set(String::new())
        }
    }
    pub fn notice(self) -> AnyElement {
        dynamic(move || {
            let status = self.status.get();
            button()
                .test_id("Refresh catalog")
                .h(px(if status.is_empty() { 0. } else { 32. }))
                .on_press(move || self.refresh())
                .child(label(status).text_color(rgb(tone(BLUE))))
        })
    }
}
pub(crate) trait AssetExt {
    fn layers(&self, page: usize) -> Vec<Layer>;
    fn insert(&self, ed: Editor);
}
impl AssetExt for Asset {
    fn layers(&self, page: usize) -> Vec<Layer> {
        let mut frame = Layer::new(&self.name, page);
        frame.kind = 1;
        frame.x = 0;
        frame.y = 0;
        frame.w = self.width;
        frame.h = self.height;
        frame.radius = self.radius;
        frame.fill = self.fill;
        frame.clip = false;
        let mut item = Layer::new("Label", page);
        item.parent = Some(0);
        item.fill = self.ink;
        if self.label.is_empty() {
            item.kind = 7;
            item.style.constraints = [1, 2];
            item.name = "Thumb".into();
            item.h = (self.height - 6).max(1);
            item.w = item.h;
            item.x = self.width - item.w - 3;
            item.y = 3;
            item.fill = PAPER
        } else {
            item.kind = 4;
            item.style.constraints = [2, 2];
            item.font_size = 14;
            item.content = self.label.clone();
            item.filled = false;
            item.style.runs.push(document::Run {
                start: 0,
                end: item.content.len(),
                color: self.ink,
                family: item.style.family,
                weight: item.weight(),
            });
            item.h = 20;
            item.w = (self.label.chars().count() as i32 * 8 + 2).min(self.width);
            item.x = (self.width - item.w) / 2;
            item.y = (self.height - item.h) / 2
        }
        vec![frame, item]
    }
    fn insert(&self, ed: Editor) {
        let mut ls = self.layers(ed.page.get());
        let mut child = ls.pop().unwrap();
        let mut frame = ls.pop().unwrap();
        let (x, y) = ed.camera.get();
        frame.x = x as i32 - frame.w / 2;
        frame.y = y as i32 - frame.h / 2;
        ed.add(frame);
        let i = ed.selected.get().unwrap();
        let root = ed.get(i);
        child.parent = Some(i);
        child.x += root.x;
        child.y += root.y;
        let j = ed.layers.with(Vec::len);
        ed.layers.update(|ls| ls.push(child));
        ed.order.update(|o| o.push(j));
        ed.open_layers.update(|v| v.push(i));
        ed.relayout(None);
        ed.tab.set(0)
    }
}
fn menu_row(name: String, selected: bool, action: impl Fn() + 'static) -> View {
    let glyph = if name == tr("Grid") {
        Some(glyph!("layout-grid"))
    } else if name == tr("List") {
        Some(glyph!("list"))
    } else if name == tr("Show subfolders") {
        Some(glyph!("folder"))
    } else {
        None
    };
    let highlight = selected && name == tr("All libraries");
    row()
        .h(px(25.))
        .rounded(px(5.))
        .gap(px(6.))
        .px(px(6.))
        .bg(rgb(if highlight { MENU_ACTIVE } else { MENU_BG }))
        .hover(|v| v.bg(rgb(MENU_ACTIVE)))
        .on_press(action)
        .child(
            center()
                .w(px(14.))
                .when(selected, |v| v.child(icon(glyph!("check"), 13., PAPER))),
        )
        .when(glyph.is_some(), |v| {
            v.child(icon(glyph.unwrap(), 15., PAPER))
        })
        .child(
            text(name)
                .text_size(px(11.))
                .text_color(rgb(PAPER))
                .number_of_lines(1)
                .flex_1(),
        )
}
pub fn filters(ed: Editor, menu: &'static str) -> View {
    let c = ed.catalog;
    let close = move || ed.popup.set("");
    let mut v = chrome::dark(if menu == "Asset filters" { 188. } else { 140. });
    let sep = || view().h(px(1.)).my(px(7.)).bg(rgb(0x414141));
    let mut rows = 0;
    if menu == "Asset filters" {
        let mut entries = vec![(None, tr("All libraries").to_owned())];
        for (n, k) in c.data.get().kits.iter().enumerate() {
            if c.enabled(&k.name) {
                entries.push((Some(n), k.name.clone()))
            }
        }
        for (idx, (value, name)) in entries.into_iter().enumerate() {
            if idx == 1 {
                v = v.child(sep())
            }
            v = v.child(menu_row(name, c.section.get() == value, move || {
                c.section.set(value);
                c.page.set(None);
                close()
            }))
        }
        v = v.child(sep());
        for (name, on) in [("Grid", true), ("List", false)] {
            v = v.child(menu_row(tr(name).into(), c.grid.get() == on, move || {
                c.grid.set(on);
                close()
            }))
        }
        v = v.child(sep()).child(menu_row(
            tr("Show subfolders").into(),
            c.folders.get(),
            move || {
                c.folders.update(|x| *x = !*x);
                c.page.set(None);
                close()
            },
        ))
    } else {
        let groups = match menu {
            "Source" => vec![("Source", c.source, vec!["All", "Recent", "Installed"])],
            "Category" => vec![("Category", c.category, vec!["All"])],
            _ => vec![
                (
                    "Type",
                    c.kind,
                    vec![
                        "All",
                        "Plugin",
                        "Shader effect",
                        "Shader fill",
                        "Weave tool",
                        "Widget",
                    ],
                ),
                (
                    "Price",
                    c.price,
                    vec!["All prices", "Free", "AI credits", "Paid"],
                ),
            ],
        };
        let data = c.data.get();
        for (header, signal, mut items) in groups {
            if rows > 0 {
                v = v.child(sep())
            }
            v = v.child(
                label(header)
                    .ml(px(26.))
                    .my(px(6.))
                    .text_color(rgb(0xaaaaaa)),
            );
            if matches!(menu, "Source" | "Category") {
                for t in &data.tools {
                    let value = if menu == "Source" {
                        &t.author
                    } else {
                        &t.category
                    };
                    if !value.trim().is_empty() && !items.contains(&value.as_str()) {
                        items.push(value)
                    }
                }
            }
            for (n, item) in items.into_iter().enumerate() {
                let value = if n == 0 {
                    String::new()
                } else {
                    item.to_owned()
                };
                let display = locale::translate(item).to_owned();
                v = v.child(menu_row(display, signal.get() == value, move || {
                    signal.set(value.clone());
                    close()
                }));
                rows += 1
            }
        }
    }
    let x = match menu {
        "Source" => 74.,
        "Category" => 155.,
        _ => ed.left_width() - 36.,
    };
    let y = match menu {
        "Source" | "Category" => 181.,
        _ => 145.,
    };
    view()
        .absolute()
        .left(px(x))
        .top(px(y))
        .max_h(px(window().height.0 - y - 8.))
        .child(scroll().child(v))
}

#[test]
fn catalog_label_uses_text_color_without_a_background() {
    let asset = Asset {
        category: String::new(),
        name: "Button".into(),
        width: 120,
        height: 40,
        radius: 6,
        fill: 0xffffff,
        label: "Save".into(),
        ink: 0x123456,
    };
    let mut layers = asset.layers(0);
    // Exercise text conversion without the UI runtime's line wrapping.
    layers[1].style.sizing[0] = layout::Size::Hug;
    let label = &layers[1];
    assert!(!label.filled);
    assert_eq!(label.style.runs[0].color, asset.ink);
    let xml = export::document(&layers, 1, None).unwrap().0;
    assert!(xml.contains("<text "));
    let rendered = export::preview_markup(xml);
    assert!(!rendered.contains("<text "));
    assert!(rendered.contains("<path "));
}
