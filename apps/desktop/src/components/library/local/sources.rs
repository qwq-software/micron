use super::*;
use std::path::{Path, PathBuf};

#[derive(Clone, PartialEq, serde::Serialize, serde::Deserialize)]
struct Source {
    archive: u64,
    path: PathBuf,
}

const LIMIT: usize = 12;
fn remember(items: &mut Vec<Source>, src: Source) {
    items.retain(|v| v.archive != src.archive && v.path != src.path);
    items.insert(0, src);
    items.truncate(LIMIT);
}
fn read_index(file: &Path) -> Vec<Source> {
    let Ok(meta) = file.metadata() else {
        return vec![];
    };
    if !meta.is_file() || meta.len() > 65536 {
        return vec![];
    }
    std::fs::read(file)
        .ok()
        .and_then(|b| serde_json::from_slice::<Vec<Source>>(&b).ok())
        .unwrap_or_default()
        .into_iter()
        .filter(|s| s.archive != 0 && s.path.is_absolute())
        .take(LIMIT)
        .collect()
}
fn save_index(file: &Path, items: &[Source]) -> std::io::Result<()> {
    if let Some(dir) = file.parent() {
        std::fs::create_dir_all(dir)?;
    }
    project::write_atomic(file, &serde_json::to_vec(items)?)
}

type Release = Option<(Arc<Document>, i64)>;

fn read_release(path: &Path, expected: Option<u64>) -> Result<(Arc<Document>, i64), &'static str> {
    if !path.is_file() {
        return Err("Locate library file");
    }
    let (doc, bytes) = project::read_copy(path)?;
    if doc.archive_id == 0 || expected.is_some_and(|id| id != doc.archive_id) {
        return Err("Different library file");
    }
    if !doc
        .order
        .iter()
        .any(|&id| doc.layers[id].component && !doc.layers[id].instance)
    {
        return Err("No master components");
    }
    let hash = micron_project::hex_digest(&bytes);
    Ok((
        Arc::new(doc),
        i64::from_str_radix(&hash[..15], 16)
            .map_err(|_| "Version unavailable")?
            .max(1),
    ))
}

#[derive(Clone, Copy)]
enum Request {
    Browse,
    Refresh,
    Next,
    Locate,
}

pub(super) fn panel(ed: Editor, release: Signal<Release>, selected: Signal<usize>) -> View {
    let index = settings::directory().map(|d| d.join("component-sources.json"));
    let items = signal(index.as_deref().map(read_index).unwrap_or_default());
    let active = signal(0usize);
    let loading = signal(false);
    let error = signal(None::<&'static str>);
    let load = move |request: Request| {
        if loading.get_untracked() {
            return;
        }
        let size = items.with_untracked(Vec::len);
        if matches!(request, Request::Next) && size > 0 {
            active.set((active.get_untracked() + 1) % size);
        }
        let previous = items.with_untracked(|v| v.get(active.get_untracked()).cloned());
        loading.set(true);
        ed.spawn(async move {
            let path = match request {
                Request::Browse | Request::Locate => {
                    pick_paths(OpenDialog::files().filter(FileFilter::new("Micron", ["micron"])))
                        .await
                        .ok()
                        .flatten()
                        .and_then(|p| p.into_iter().next())
                }
                _ => previous.as_ref().map(|v| v.path.clone()),
            };
            if let Some(path) = path {
                let expected = if matches!(request, Request::Browse) {
                    None
                } else {
                    previous.map(|v| v.archive)
                };
                let picked = matches!(request, Request::Browse | Request::Locate);
                let source = path.clone();
                let result = tokio::task::spawn_blocking(move || read_release(&path, expected))
                    .await
                    .unwrap_or(Err("Version unavailable"));
                match result {
                    Ok((doc, rev)) => {
                        if picked {
                            items.update(|v| {
                                remember(
                                    v,
                                    Source {
                                        archive: doc.archive_id,
                                        path: source,
                                    },
                                )
                            });
                            active.set(0);
                            persist(ed, items);
                        }
                        selected.set(0);
                        release.set(Some((doc, rev)));
                        error.set(None);
                    }
                    Err(reason) => {
                        if matches!(request, Request::Browse) {
                            ed.notify(reason);
                        } else {
                            release.set(None);
                            error.set(Some(reason));
                        }
                    }
                }
            }
            loading.set(false);
        });
    };
    // Paths are trusted only from a local picker. Never use a path from a document.
    if !items.with_untracked(Vec::is_empty) {
        load(Request::Refresh);
    }
    view()
        .gap(px(4.))
        .child(
            button()
                .test_id("Open component file")
                .flex_row()
                .gap(px(6.))
                .h(px(28.))
                .px(px(6.))
                .on_press(move || load(Request::Browse))
                .child(icon(glyph!("book"), 14., INK))
                .child(dynamic(move || {
                    label(if loading.get() {
                        "Loading…"
                    } else {
                        "Open component file"
                    })
                })),
        )
        .child(dynamic(move || {
            let at = active.get();
            let Some(src) = items.with(|v| v.get(at).cloned()) else {
                return view();
            };
            let n = items.with(Vec::len);
            let file = src
                .path
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned();
            let failed = error.get();
            let mut panel = view().gap(px(4.)).child(
                row()
                    .child(
                        button()
                            .flex_1()
                            .flex_row()
                            .items_center()
                            .h(px(24.))
                            .test_id("Next library")
                            .on_press(move || {
                                if n > 1 {
                                    load(Request::Next)
                                }
                            })
                            .child(
                                text(file)
                                    .flex_1()
                                    .number_of_lines(1)
                                    .text_size(px(11.))
                                    .text_color(rgb(tone(INK))),
                            )
                            .when(n > 1, |v| {
                                v.child(
                                    text(format!("{}/{n}", at + 1))
                                        .text_size(px(10.))
                                        .text_color(rgb(tone(MUTED))),
                                )
                                .child(icon(
                                    glyph!("chevron-right"),
                                    12.,
                                    MUTED,
                                ))
                            }),
                    )
                    .child(
                        button()
                            .w(px(22.))
                            .h(px(24.))
                            .tooltip(tip("Forget library path"))
                            .test_id("Forget library path")
                            .on_press(move || {
                                if loading.get() {
                                    return;
                                }
                                items.update(|v| v.retain(|s| s.archive != src.archive));
                                active.set(0);
                                error.set(None);
                                release.set(None);
                                persist(ed, items);
                                if !items.with(Vec::is_empty) {
                                    load(Request::Refresh);
                                }
                            })
                            .child(icon(glyph!("x"), 12., MUTED)),
                    ),
            );
            if let Some(msg) = failed {
                panel = panel.child(label(msg).text_color(rgb(tone(MUTED))).number_of_lines(2));
            }
            let action = if failed.is_some() {
                "Locate library file"
            } else {
                "Check library updates"
            };
            panel.child(
                outline()
                    .h(px(25.))
                    .justify_center()
                    .test_id(action)
                    .on_press(move || {
                        load(if failed.is_some() {
                            Request::Locate
                        } else {
                            Request::Refresh
                        })
                    })
                    .child(label(action)),
            )
        }))
}

fn persist(ed: Editor, items: Signal<Vec<Source>>) {
    if let Some(dir) = settings::directory()
        && items
            .with(|v| save_index(&dir.join("component-sources.json"), v))
            .is_err()
    {
        ed.notify("Save failed");
    }
}

#[test]
fn sources_relocate_by_identity_and_survive_reopen() {
    let dir = std::env::temp_dir().join(format!("micron-sources-{}", project::archive::fresh()));
    let file = dir.join("sources.json");
    let mut index = vec![];
    for archive in 1..=18 {
        remember(
            &mut index,
            Source {
                archive,
                path: dir.join(format!("{archive}.micron")),
            },
        );
    }
    remember(
        &mut index,
        Source {
            archive: 15,
            path: dir.join("renamed.micron"),
        },
    );
    save_index(&file, &index).unwrap();
    let read = read_index(&file);
    assert_eq!(read.len(), LIMIT);
    assert!(read == index);
    assert_eq!(read.iter().filter(|v| v.archive == 15).count(), 1);
    assert_eq!(read[0].path, dir.join("renamed.micron"));
    std::fs::remove_dir_all(dir).unwrap();
}
