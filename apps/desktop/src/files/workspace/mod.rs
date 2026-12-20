#[cfg(not(target_arch = "wasm32"))]
pub(crate) mod tabs;
pub(crate) mod versions;
use crate::*;
use commands::Document;
use std::{
    fs,
    path::{Path, PathBuf},
    time::SystemTime,
};

pub(crate) fn root(_: Editor) -> Option<PathBuf> {
    project_dir()
}
fn project_dir() -> Option<PathBuf> {
    if let Some(dir) = std::env::var_os("MICRON_PROJECTS_DIR") {
        return Some(dir.into());
    }
    let home = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE"))?;
    Some(PathBuf::from(home).join(".micron/projects"))
}
fn stamp() -> u128 {
    SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos()
}

pub fn show(ed: Editor) {
    ed.motion.stop();
    ed.ui.project_query.set(String::new());
    ed.ui.project_tab.set(0);
    if !ed.ui.versions.pending.get()
        && !ed.ui.versions.draft_changed(ed)
        && ed
            .workspace_path
            .with(|p| p.as_ref().is_some_and(|p| p.is_file()))
    {
        ed.popup.set("Projects");
        return;
    }
    ed.import_generation.update(|g| *g += 1);
    let generation = ed.import_generation.get();
    ed.import_phase.set("Saving…");
    ed.import_pulse.set(0.);
    ed.popup.set("Saving…");
    ed.spawn(async move {
        if project::save_before_navigation(ed).await {
            ed.popup.set("Projects")
        } else if ed.import_generation.get() == generation && ed.popup.get() == "Saving…" {
            ed.popup.set("");
        }
    });
}
pub fn stash(ed: Editor) -> bool {
    save_local(ed, false)
}
pub(crate) fn is_blank(ed: Editor) -> bool {
    // Avoid cloning a populated document solely to compare it with an empty one.
    ed.layers.with(Vec::is_empty) && ed.snapshot() == blank(ed)
}

pub(crate) fn fresh_path(dir: &Path) -> PathBuf {
    dir.join(format!("{}-{}.micron", stamp(), std::process::id()))
}

fn save_local(ed: Editor, explicit: bool) -> bool {
    #[cfg(not(target_arch = "wasm32"))]
    project::finish_commit(ed);
    let Some(dir) = root(ed) else {
        ed.popup.set("Home folder unavailable");
        return false;
    };
    let new_path = || fresh_path(&dir);
    let mut path = ed.workspace_path.get().unwrap_or_else(new_path);
    if !explicit && ed.workspace_path.get().is_none() && is_blank(ed) {
        return true;
    }
    let doc = project::local_snapshot(ed);
    let result = fs::create_dir_all(&dir).and_then(|_| project::save_draft(&path, &doc));
    // If the on-disk draft was externally damaged, preserve it and fork the live copy.
    if result.is_err_and(|e| {
        e.kind() != std::io::ErrorKind::InvalidData || {
            path = new_path();
            project::save_draft(&path, &doc).is_err()
        }
    }) {
        ed.notify("Could not save local draft");
        return false;
    }
    ed.workspace_path.set(Some(path));
    ed.ui.versions.draft_saved(ed);
    true
}
pub(crate) fn save_import(
    dir: &Path,
    doc: &Document,
    original: Option<&[u8]>,
) -> std::io::Result<PathBuf> {
    fs::create_dir_all(dir)?;
    let path = dir.join(format!("{}-{}.micron", stamp(), std::process::id()));
    if let Some(bytes) = original {
        project::publish(&path, bytes)?
    } else {
        project::write_project(&path, doc)?;
    }
    Ok(path)
}

pub fn load(ed: Editor, doc: Document, path: Option<PathBuf>) {
    load_prepared(ed, doc, path, None)
}
pub(crate) fn load_prepared(
    ed: Editor,
    doc: Document,
    path: Option<PathBuf>,
    baseline: Option<Document>,
) {
    batch(|| {
        #[cfg(not(target_arch = "wasm32"))]
        if ed.options.file_tabs.get() {
            tabs::leave(ed);
        }
        ed.ui.versions.reset();
        ed.ui.resizing.set(None);
        ed.ui.crop.set(None);
        ed.ui.wire.set(None);
        ed.ui.trail.set(vec![]);
        ed.ui.repeat.set(None);
        ed.ui.nudge.set(None);
        ed.settings.cancel();
        ed.settings.chat.clear();
        ed.settings.prompt.set(String::new());
        ed.epoch.update(|n| *n += 1);
        ed.plan.set(serde_json::Value::Null);
        ed.project_open.set(true);
        ed.workspace_path.set(path);
        ed.recovery.set(None);
        ed.open_layers.set(vec![]);
        ed.clipboard.set(vec![]);
        ed.clipboard_origins.set(Default::default());
        ed.properties_clipboard.set(None);
        ed.past.set(vec![]);
        ed.future.set(vec![]);
        ed.tab.set(0);
        ed.motion.mode.set(1);
        ed.motion.strip.reset();
        ed.editing.set(None);
        ed.page_rename.set(None);
        ed.var_collection.set(None);
        ed.var_group.set(None);
        ed.restore(doc);
        if let Some(snapshot) = baseline {
            ed.ui.versions.install_baseline(snapshot);
        } else {
            ed.ui.versions.baseline(ed);
        }
        ed.views.update(|v| v.clear());
        ed.camera.set((0., 0.));
        ed.set_zoom(100);
        #[cfg(not(target_arch = "wasm32"))]
        if ed.options.file_tabs.get() && tabs::enter(ed) {
            return;
        }
        ed.fit_on_open();
    });
}

pub(crate) fn blank(ed: Editor) -> Document {
    let mut doc = Document::blank();
    if ed.settings.ui.get_untracked().dark {
        doc.backgrounds[0].color = 0x1e1e1e;
    }
    doc
}

fn create(ed: Editor) {
    load(ed, blank(ed), None)
}

pub(crate) fn thumbnail_layers(doc: &Document) -> Vec<Layer> {
    page_layers(doc, doc.page)
}
pub(crate) fn page_layers(doc: &Document, page: usize) -> Vec<Layer> {
    let mut remap = std::collections::HashMap::new();
    let mut layers = vec![];
    for &i in &doc.order {
        let l = &doc.layers[i];
        if l.page == page && l.visible {
            let mut ancestor = l.parent;
            let mut visible = true;
            while let Some(p) = ancestor {
                let parent = &doc.layers[p];
                if !parent.visible {
                    visible = false;
                    break;
                }
                ancestor = parent.parent
            }
            if visible {
                remap.insert(i, layers.len());
                layers.push(l.clone())
            }
        }
    }
    for layer in &mut layers {
        layer.parent = layer.parent.and_then(|j| remap.get(&j).copied())
    }
    layers
}
struct Card {
    problem: Option<&'static str>,
    backup: bool,

    path: PathBuf,

    title: String,
    modified: SystemTime,
    created: Option<SystemTime>,

    png: Option<ImageSrc>,
    star: Signal<bool>,
}

fn cards(dir: &Path) -> Vec<Card> {
    let mut all = vec![];
    let Ok(files) = fs::read_dir(dir) else {
        return all;
    };
    for file in files.flatten() {
        let path = file.path();
        if !file.file_type().is_ok_and(|t| t.is_file())
            || !matches!(
                path.extension().and_then(|e| e.to_str()),
                Some("micron" | "trash")
            )
        {
            continue;
        }
        let primary = project::archive::card(&path);
        let created = file.metadata().and_then(|m| m.created()).ok();
        let backup = path.with_extension("previous").is_file();
        let problem = primary.as_ref().err().copied();
        let Ok((title, png)) =
            primary.or_else(|_| project::archive::card(&path.with_extension("previous")))
        else {
            all.push(Card {
                created,
                title: path
                    .file_stem()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .into_owned(),
                modified: file
                    .metadata()
                    .and_then(|m| m.modified())
                    .unwrap_or(SystemTime::UNIX_EPOCH),
                star: signal(path.with_extension("star").exists()),
                path,
                problem,
                backup: false,
                png: None,
            });
            continue;
        };

        all.push(Card {
            created,
            problem,
            backup,
            star: signal(path.with_extension("star").exists()),
            path,
            title,
            modified: file
                .metadata()
                .and_then(|m| m.modified())
                .unwrap_or(SystemTime::UNIX_EPOCH),
            png: Some(png),
        })
    }
    all
}
fn relative_time(t: SystemTime) -> String {
    let min = t.elapsed().unwrap_or_default().as_secs() / 60;
    match min {
        0 => tr("Edited just now").into(),
        1..60 => tr("Edited {} min ago").replace("{}", &min.to_string()),
        60..1440 => tr("Edited {} h ago").replace("{}", &(min / 60).to_string()),
        _ => tr("Edited {} d ago").replace("{}", &(min / 1440).to_string()),
    }
}
fn action(name: &'static str, src: &'static str, active: bool, f: impl Fn() + 'static) -> View {
    button()
        .w(px(28.))
        .h(px(28.))
        .test_id(name)
        .bg(rgb(tone(if active { SELECT } else { PAPER })))
        .on_press(f)
        .child(icon(src, 16., if active { BLUE } else { INK }))
}
#[derive(Clone, Copy)]
struct Selection {
    ids: Signal<Vec<usize>>,
    count: Signal<usize>,
}
impl Selection {
    fn toggle(self, index: usize, range: bool) {
        self.ids.update(|ids| {
            if range && let Some(&anchor) = ids.last() {
                for i in anchor.min(index)..=anchor.max(index) {
                    if !ids.contains(&i) {
                        ids.push(i)
                    }
                }
            } else if let Some(i) = ids.iter().position(|v| *v == index) {
                ids.remove(i);
            } else {
                ids.push(index);
            }
        });
    }
    fn intercept(self, index: usize, e: &PressEvent) -> bool {
        let m = e.modifiers;
        if m.cmd || m.ctrl || m.shift || self.ids.with(|v| !v.is_empty()) {
            self.toggle(index, m.shift);
            true
        } else {
            false
        }
    }
    fn check(self, index: usize) -> View {
        let selected = move || self.ids.with(|v| v.contains(&index));
        center()
            .test_id("Select project")
            .w(px(28.))
            .h(px(28.))
            .on_press(move |e: &PressEvent| self.toggle(index, e.modifiers.shift))
            .child(
                center()
                    .w(px(17.))
                    .h(px(17.))
                    .border_1()
                    .rounded(px(5.))
                    .border_color(move || rgb(if selected() { BLUE } else { tone(MUTED) }))
                    .bg(move || rgb(if selected() { BLUE } else { tone(PAPER) }))
                    .child(when(selected, || icon(glyph!("check"), 14., PAPER))),
            )
    }
    fn all(self) {
        self.ids.set((0..self.count.get()).collect())
    }
    fn clear(self) {
        self.ids.set(vec![])
    }
}
fn command(name: &'static str, f: impl Fn() + 'static) -> View {
    button()
        .test_id(name)
        .px(px(9.))
        .h(px(28.))
        .on_press(f)
        .child(
            bold(name).text_color(rgb(tone(if name == "Delete permanently" {
                0xf24822
            } else {
                INK
            }))),
        )
}
fn bar(sel: Selection) -> View {
    row()
        .gap(px(6.))
        .h(px(40.))
        .mb(px(12.))
        .px(px(6.))
        .rounded(px(9.))
        .bg(rgb(tone(GRAY)))
        .child(command("Select visible", move || sel.all()))
        .child(dynamic(move || {
            let n = sel.ids.with(Vec::len);
            if n == 0 {
                return view();
            }
            row()
                .gap(px(8.))
                .child(
                    text(locale::with_value("{} selected", n))
                        .text_size(px(12.))
                        .text_color(rgb(tone(BLUE))),
                )
                .child(command("Clear selection", move || sel.clear()))
        }))
        .child(spacer())
}

fn restore_file(path: &Path) -> std::io::Result<()> {
    let dest = path.with_extension("micron");
    if dest.exists() {
        return Err(std::io::ErrorKind::AlreadyExists.into());
    }
    fs::rename(path, dest)
}

fn bulk_bar(
    ed: Editor,
    sel: Selection,
    refresh: Signal<u32>,
    files: Vec<(PathBuf, String)>,
    trash: bool,
) -> View {
    bar(sel).child(dynamic(move || {
        let selected = sel
            .ids
            .get()
            .into_iter()
            .filter_map(|i| files.get(i).cloned())
            .collect::<Vec<_>>();
        if selected.is_empty() {
            return view();
        }
        let update = selected.clone();
        let unstar = !trash
            && selected
                .iter()
                .all(|(p, _)| p.with_extension("star").exists());
        let name = if trash {
            "Restore selected"
        } else if unstar {
            "Unstar selected"
        } else {
            "Star selected"
        };
        row()
            .gap(px(5.))
            .child(command(name, move || {
                let mut failures = 0;
                for (path, _) in &update {
                    let star = path.with_extension("star");
                    let result = if trash {
                        restore_file(path)
                    } else if unstar {
                        fs::remove_file(star)
                    } else {
                        fs::File::create_new(star).map(drop).or_else(|e| {
                            if e.kind() == std::io::ErrorKind::AlreadyExists {
                                Ok(())
                            } else {
                                Err(e)
                            }
                        })
                    };
                    if result.is_err() {
                        failures += 1
                    }
                }
                sel.clear();
                refresh.update(|i| *i += 1);
                if failures > 0 {
                    ed.popup.set("Could not update draft")
                }
            }))
            .child(command(
                if trash {
                    "Delete permanently"
                } else {
                    "Move to trash"
                },
                move || ed.ui.deleting.set(Some(selected.clone())),
            ))
    }))
}

mod card;
use card::card;
pub fn home(ed: Editor) -> View {
    let tab = ed.ui.project_tab;
    let q = ed.ui.project_query;
    let list = signal(false);
    let alpha = signal(false);
    let refresh = signal(0u32);
    let sel = Selection {
        ids: ed.ui.selected_projects,
        count: signal(0),
    };
    sel.clear();
    on_key("mod+a", move |_| {
        if ed.popup.get() == "Projects" && ed.ui.deleting.get().is_none() && !ed.settings.open.get()
        {
            sel.all()
        }
    });
    let names = ["Personal projects", "Recents", "Starred", "Trash"];
    let icons = [
        glyph!("folder"),
        glyph!("clock"),
        glyph!("star"),
        glyph!("trash"),
    ];
    let side = view()
        .w(px(240.))
        .border_r_1()
        .border_color(rgb(tone(LINE)))
        .p(px(10.))
        .gap(px(5.))
        .child(
            row()
                .h(px(34.))
                .gap(px(8.))
                .child(
                    center()
                        .w(px(24.))
                        .h(px(24.))
                        .rounded(px(12.))
                        .bg(rgb(0xffcd29))
                        .child(ed.settings.avatar()),
                )
                .child(bold("Local workspace")),
        )
        .child(
            row()
                .bg(rgb(tone(GRAY)))
                .rounded(px(7.))
                .px(px(8.))
                .h(px(32.))
                .gap(px(7.))
                .child(icon(glyph!("search"), 16., MUTED))
                .child(
                    input()
                        .text_color(rgb(tone(INK)))
                        .test_id("Search projects")
                        .flex_1()
                        .placeholder(tr("Search"))
                        .default_value(q.get_untracked())
                        .text_size(px(12.))
                        .on_change(move |s: &str| {
                            sel.clear();
                            q.set(s.to_lowercase())
                        }),
                ),
        )
        .children([1, 2, 0, 3].into_iter().map(move |i| {
            row()
                .h(px(32.))
                .px(px(8.))
                .gap(px(10.))
                .rounded(px(6.))
                .bg(move || rgb(tone(if tab.get() == i { SELECT } else { PAPER })))
                .hover(|s| s.bg(rgb(tone(GRAY))))
                .test_id(names[i])
                .on_press(move || {
                    sel.clear();
                    tab.set(i)
                })
                .child(icon(icons[i], 16., INK))
                .child(label(names[i]))
        }))
        .child(spacer());
    let top = row().child(spacer());
    let top = top
        .h(px(48.))
        .gap(px(10.))
        .child(
            outline()
                .px(px(12.))
                .h(px(32.))
                .on_press(move || project::open(ed))
                .child(label("Open project…")),
        )
        .child(
            primary_button()
                .flex_row()
                .test_id("Create project")
                .px(px(14.))
                .gap(px(8.))
                .h(px(32.))
                .rounded(px(6.))
                .on_press(move || {
                    create(ed);
                    save_local(ed, true);
                })
                .child(icon(glyph!("plus"), 16., PAPER))
                .child(bold("Create").text_color(rgb(PAPER))),
        );
    let top = top.child(settings::trigger(ed));
    let heading = row()
        .h(px(98.))
        .gap(px(12.))
        .child(icon(glyph!("folder"), 32., 0x96a5bc))
        .child(
            text(move || tr(names[tab.get()]))
                .text_color(rgb(tone(INK)))
                .text_size(px(24.))
                .font_weight(FontWeight::MEDIUM),
        )
        .child(spacer())
        .child(
            outline()
                .h(px(26.))
                .px(px(8.))
                .gap(px(6.))
                .on_press(move || {
                    sel.clear();
                    alpha.update(|v| *v = !*v)
                })
                .child(
                    text(move || tr(if alpha.get() { "Name" } else { "Last modified" }))
                        .text_color(rgb(tone(INK)))
                        .text_size(px(11.)),
                )
                .child(down()),
        )
        .child(dynamic(move || {
            row()
                .child(action(
                    "Grid view",
                    glyph!("layout-grid"),
                    !list.get(),
                    move || list.set(false),
                ))
                .child(action("List view", glyph!("list"), list.get(), move || {
                    list.set(true)
                }))
        }));

    let grid =
        dynamic(move || {
            refresh.get();

            let files = root(ed).map(|dir| cards(&dir)).unwrap_or_default();
            view().flex_1().child(dynamic(move || {
                let page = tab.get();
                let query = q.get();
                let compact = list.get();
                let mut shown = files
                    .iter()
                    .filter(|c| {
                        let trash = c.path.extension().unwrap() == "trash";
                        trash == (page == 3)
                            && (page != 2 || c.star.get())
                            && c.title.to_lowercase().contains(&query)
                    })
                    .collect::<Vec<_>>();
                if alpha.get() {
                    shown.sort_by_key(|c| c.title.to_lowercase())
                } else {
                    shown.sort_by_key(|c| std::cmp::Reverse(c.modified))
                }
                let cols = if compact {
                    1
                } else {
                    (((window().width.0 - 288.) / 320.) as usize).max(1)
                };
                sel.count.set(shown.len());
                if shown.is_empty() {
                    return center()
                        .h(px(160.))
                        .child(label("No projects found").text_color(rgb(tone(MUTED))));
                }

                let paths = shown
                    .iter()
                    .map(|c| (c.path.clone(), c.title.clone()))
                    .collect();

                let toolbar = bulk_bar(ed, sel, refresh, paths, page == 3);
                view()
                    .flex_1()
                    .child(toolbar)
                    .when(compact && window().width.0 >= 1040., |v| {
                        v.child(
                            row()
                                .test_id("Project columns")
                                .pl(px(72.))
                                .pr(px(13.))
                                .h(px(40.))
                                .gap(px(8.))
                                .child(
                                    button()
                                        .flex_1()
                                        .items_start()
                                        .on_press(move || {
                                            sel.clear();
                                            alpha.set(true)
                                        })
                                        .child(label("Name").text_color(rgb(tone(
                                            if alpha.get() { INK } else { MUTED },
                                        )))),
                                )
                                .child(
                                    button()
                                        .w(px(132.))
                                        .items_start()
                                        .on_press(move || {
                                            sel.clear();
                                            alpha.set(false)
                                        })
                                        .child(label("Last modified").text_color(rgb(tone(
                                            if !alpha.get() { INK } else { MUTED },
                                        )))),
                                )
                                .child(label("Created").w(px(132.)).text_color(rgb(tone(MUTED))))
                                .child(
                                    label("Active in file")
                                        .w(px(76.))
                                        .text_color(rgb(tone(MUTED))),
                                )
                                .child(view().w(px(108.))),
                        )
                    })
                    .child(scroll().flex_1().child(
                        view().gap(px(if compact { 2. } else { 20. })).children(
                            shown.chunks(cols).enumerate().map(|(r, chunk)| {
                                row().gap(px(30.)).children(
                                    chunk.iter().enumerate().map(|(j, c)| {
                                        card(ed, c, compact, refresh, sel, r * cols + j)
                                    }),
                                )
                            }),
                        ),
                    ))
            }))
        });
    view()
        .absolute()
        .w_full()
        .h_full()
        .flex_row()
        .bg(rgb(tone(PAPER)))
        .child(side)
        .child(
            view()
                .flex_1()
                .px(px(32.))
                .child(top)
                .child(heading)
                .child(grid),
        )
        .child(when(
            move || ed.ui.deleting.get().is_some(),
            move || confirm_delete(ed, refresh),
        ))
}

mod trash;
use trash::confirm_delete;
#[test]
fn favorite_icon_fills_center() {
    for (source, expected) in [(glyph!("star"), 0), (glyph!("star-filled"), 255)] {
        let xml = source.replace("currentColor", "#ffbf00");
        let tree = resvg::usvg::Tree::from_str(&xml, &Default::default()).unwrap();
        let mut pixels = resvg::tiny_skia::Pixmap::new(24, 24).unwrap();
        resvg::render(&tree, Default::default(), &mut pixels.as_mut());
        assert_eq!(pixels.pixel(12, 12).unwrap().alpha(), expected);
    }
}
