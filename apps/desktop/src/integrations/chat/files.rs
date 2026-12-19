//! Explicit, bounded references. Only user-selected content enters a request;
//! never resolve remote URLs or interpret attached source as editor commands.
use super::*;
use std::sync::Arc;
#[derive(Clone, PartialEq)]
pub struct Attachment {
    pub name: String,
    pub data: Arc<str>,
    pub image: bool,
}
const LIMIT: usize = 4 * 1024 * 1024;
fn decode(name: &str, b: &[u8]) -> Result<Attachment, &'static str> {
    if b.is_empty() || b.len() > LIMIT {
        return Err("Invalid or oversized attachment");
    }
    let image = matches!(
        ::image::guess_format(b),
        Ok(::image::ImageFormat::Jpeg | ::image::ImageFormat::Png)
    );
    let data = if image {
        media::Bitmap::load(b)?.uri
    } else {
        let ext = name.rsplit('.').next().unwrap_or("").to_lowercase();
        if !matches!(
            ext.as_str(),
            "txt"
                | "md"
                | "json"
                | "html"
                | "css"
                | "tsx"
                | "ts"
                | "js"
                | "jsx"
                | "rs"
                | "py"
                | "svg"
        ) || b.len() > 32000
            || b.contains(&0)
        {
            return Err("Invalid or oversized attachment");
        }
        std::str::from_utf8(b)
            .map_err(|_| "Invalid attachment")?
            .into()
    };
    Ok(Attachment {
        name: name.chars().take(80).collect(),
        data,
        image,
    })
}
fn add(ed: Editor, result: Result<Attachment, &'static str>) {
    let s = ed.settings;
    match result {
        Ok(a)
            if s.chat.files.with(|fs| {
                fs.len() < 4
                    && fs.iter().map(|f| f.data.len()).sum::<usize>() + a.data.len()
                        <= 6 * 1024 * 1024
            }) =>
        {
            s.chat.files.update(|fs| fs.push(a));
            s.status.set("")
        }
        Ok(_) => s.status.set("Attachment limit reached"),
        Err(e) => s.status.set(e),
    }
}

fn read(path: &std::path::Path) -> Result<Attachment, &'static str> {
    use std::io::Read;
    let err = "Invalid attachment";
    if !path.is_file() {
        return Err(err);
    }
    let mut data = vec![];
    std::fs::File::open(path)
        .map_err(|_| err)?
        .take(LIMIT as u64 + 1)
        .read_to_end(&mut data)
        .map_err(|_| err)?;
    decode(path.file_name().and_then(|v| v.to_str()).ok_or(err)?, &data)
}
pub fn drop_file(ed: Editor, event: &FileDropEvent) -> bool {
    if ed.tab.get() != 1
        || ed.minimized.get()
        || !ed.project_open.get()
        || !event.page_position.is_some_and(|p| {
            p.x.0 > 56. && p.x.0 < ed.left_width() && p.y.0 > ed.canvas_height() - 210.
        })
    {
        return false;
    }
    let file = match (event.uris.as_slice(), event.files.as_slice()) {
        ([uri], []) => url::Url::parse(uri)
            .ok()
            .filter(|u| u.scheme() == "file" && u.host().is_none())
            .and_then(|u| u.to_file_path().ok())
            .ok_or("Invalid attachment")
            .and_then(|path| read(&path)),
        ([], [f]) if f.status == ui::picker::PickedStatus::Read => decode(&f.name, f.data.as_ref()),
        _ => Err("Drop one file at a time"),
    };
    add(ed, file);
    true
}
pub fn pasted(ed: Editor, event: &ui::PasteEvent) {
    if !event.too_large.is_empty() {
        ed.settings.status.set("Invalid or oversized attachment");
        return;
    }
    for f in event.files.iter().take(4) {
        add(ed, decode(&f.name, &f.data))
    }
}
fn paste(ed: Editor) {
    let request = ui::element::clipboard_image();
    let generation = ed.settings.generation.get();
    ed.spawn(async move {
        let image = request.await;
        if ed.settings.generation.get() != generation {
            return;
        }
        use base64::Engine;
        let result = image
            .and_then(|im| {
                let (prefix, b) = im.url.split_once(',')?;
                if !prefix.starts_with("data:image/") || b.len() > 6 * 1024 * 1024 {
                    return None;
                }
                base64::engine::general_purpose::STANDARD.decode(b).ok()
            })
            .ok_or("No clipboard image")
            .and_then(|b| decode("Clipboard.png", &b));
        add(ed, result)
    });
}
fn capture(ed: Editor) {
    let layers = export::selection(ed);
    let generation = ed.settings.generation.get();
    ed.spawn(async move {
        let render = move || {
            export::encode(&layers, 1, "PNG", None)
                .map_err(|_| "Cannot capture selection")
                .and_then(|b| decode("Canvas.png", &b))
        };

        let result = tokio::task::spawn_blocking(render)
            .await
            .unwrap_or(Err("Cannot capture selection"));
        if generation == ed.settings.generation.get() {
            add(ed, result)
        }
    });
}
pub fn attachments(ed: Editor) -> View {
    let s = ed.settings;
    view().child(dynamic(move || {
        let files = s.chat.files.get();
        view().children(files.into_iter().enumerate().map(move |(i, f)| {
            button()
                .test_id(&format!("Remove attachment {i}"))
                .h(px(22.))
                .on_press(move || {
                    s.chat.files.update(|fs| {
                        if i < fs.len() {
                            fs.remove(i);
                        }
                    })
                })
                .child(
                    text(format!("{}  ×", f.name))
                        .number_of_lines(1)
                        .text_size(px(11.))
                        .text_color(rgb(tone(BLUE))),
                )
        }))
    }))
}
pub fn tools(ed: Editor, open: Signal<bool>) -> View {
    let s = ed.settings;
    view()
        .child(
            button()
                .test_id("Add context")
                .w(px(24.))
                .h(px(24.))
                .on_press(move || open.update(|b| *b = !*b))
                .child(icon(glyph!("plus"), 16., INK)),
        )
        .child(when(
            move || open.get(),
            move || {
                let item = |name: &'static str, svg: &'static str| {
                    row()
                        .h(px(24.))
                        .px(px(10.))
                        .gap(px(8.))
                        .rounded(px(5.))
                        .hover(|v| v.bg(rgb(MENU_ACTIVE)))
                        .child(icon(svg, 15., PAPER))
                        .child(label(name).text_color(rgb(PAPER)))
                };
                chrome::dark(216.)
                    .absolute()
                    .bottom(px(30.))
                    .left(px(0.))
                    .test_id("Attachment menu")
                    .child(
                        item("Add images and files", glyph!("file"))
                            .test_id("Attach file")
                            .on_press(move || {
                                open.set(false);
                                let generation = s.generation.get();
                                ed.spawn(async move {
                                    if let Ok(Some(paths)) =
                                        pick_paths(ui::file_dialog::OpenDialog::files()).await
                                        && s.generation.get() == generation
                                    {
                                        for path in paths.iter().take(4) {
                                            add(ed, read(path))
                                        }
                                    }
                                });
                            }),
                    )
                    .child(
                        item("Snapshot", glyph!("frame"))
                            .test_id("Capture selection")
                            .on_press(move || {
                                open.set(false);
                                capture(ed)
                            }),
                    )
                    .child(
                        item("Paste image", glyph!("copy"))
                            .test_id("Paste image")
                            .on_press(move || {
                                open.set(false);
                                paste(ed)
                            }),
                    )
                    .child(view().h(px(1.)).my(px(6.)).bg(rgb(0x404040)))
                    .child(item("Libraries", glyph!("components")).on_press(move || {
                        open.set(false);
                        chrome::run(ed, "Libraries")
                    }))
                    .child(item("Skills", glyph!("nav-tools")).on_press(move || {
                        open.set(false);
                        chrome::run(ed, "Tools")
                    }))
            },
        ))
}
#[test]
fn bounded_text_and_image() {
    assert!(decode("example.rs", b"fn test(){}").is_ok());
    assert!(decode("bad.png", b"not an image").is_err());
    assert!(decode("key.env", b"secret").is_err());
    assert!(decode("large.txt", &[0; 32001]).is_err());
}
