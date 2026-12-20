//! Checkpoints are independent of draft writes and undo.
//! Preview never installs a document into the live editor or its sync watchers.
use super::*;
use project::archive::history::Entry;
use std::sync::Arc;
const INTERVAL: u64 = 30 * 60;

use micron_project::history::External;
fn read_external(path: &Path) -> std::io::Result<Vec<u8>> {
    project::verified_bytes(path)
}

#[derive(Clone, PartialEq, Eq)]
pub(crate) struct Store(PathBuf, Option<PathBuf>);
impl Store {
    pub(crate) fn current(ed: Editor) -> Option<Self> {
        Self::local(&ed.workspace_path.get()?)
    }
    pub(crate) fn local(path: &Path) -> Option<Self> {
        let key = format!(
            "draft-{}",
            micron_project::hex_digest(path.file_name()?.to_str()?.as_bytes())
        );
        Some(Self(
            path.parent()?.join(".versions").join(key),
            Some(path.to_owned()),
        ))
    }
    pub(crate) fn include(&self, data: Vec<u8>) -> std::io::Result<Vec<u8>> {
        let old = self.1.as_ref().map(project::verified_bytes).transpose()?;
        project::archive::history::carry(data, old.as_deref(), || self.files(), None)
    }
    pub(crate) fn files(&self) -> std::io::Result<Vec<External>> {
        Ok(self
            .external_timeline()?
            .into_iter()
            .rev()
            .map(|(id, entry)| External {
                id,
                entry,
                load: {
                    let path = self.0.join(format!("{id}.micron"));
                    Box::new(move || read_external(&path))
                },
            })
            .collect())
    }
    fn list(&self) -> std::io::Result<Vec<u64>> {
        if let Some(path) = &self.1 {
            let mut ids = project::archive::history::list(path)?;
            if !ids.is_empty() {
                ids.reverse();
                return Ok(ids);
            }
        }
        self.external()
    }
    fn external(&self) -> std::io::Result<Vec<u64>> {
        let names = match fs::read_dir(&self.0) {
            Ok(files) => files
                .map(|file| Ok(file?.file_name().to_string_lossy().into_owned()))
                .collect::<std::io::Result<Vec<_>>>()?,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => vec![],
            Err(e) => return Err(e),
        };

        let mut ids = names
            .into_iter()
            .filter_map(|name| {
                let id = name.strip_suffix(".micron")?.parse::<u64>().ok()?;
                (id > 0 && name == format!("{id}.micron")).then_some(id)
            })
            .collect::<Vec<_>>();
        ids.sort_unstable_by(|a, b| b.cmp(a));
        Ok(ids)
    }
    fn timeline(&self) -> std::io::Result<Vec<(u64, Entry)>> {
        if let Some(path) = &self.1 {
            let entries = project::archive::history::timeline(path)?;
            if !entries.is_empty() {
                return Ok(entries);
            }
        }
        self.external_timeline()
    }
    fn external_timeline(&self) -> std::io::Result<Vec<(u64, Entry)>> {
        Ok(self
            .external()?
            .into_iter()
            .map(|id| {
                let meta = {
                    let path = self.0.join(format!("{id}.json"));
                    fs::metadata(&path)
                        .ok()
                        .filter(|m| m.len() <= 8192)
                        .and_then(|_| fs::read(path).ok())
                        .and_then(|data| serde_json::from_slice(&data).ok())
                };

                (id, meta.unwrap_or_default())
            })
            .collect())
    }
    #[cfg(test)]
    fn append(&self, doc: &Document) -> std::io::Result<()> {
        self.append_entry(doc, Entry::default())
    }
    fn append_entry(&self, doc: &Document, entry: Entry) -> std::io::Result<()> {
        if let Some(path) = &self.1 {
            return project::update_draft(path, doc, Some((self, entry)));
        }
        let bytes = project::archive::encode(doc)?;
        let id = self
            .list()?
            .first()
            .copied()
            .unwrap_or(0)
            .checked_add(1)
            .ok_or(std::io::ErrorKind::InvalidData)?;

        {
            let mut id = id;
            fs::create_dir_all(&self.0)?;
            // Publish only complete archives. A concurrent saver must never replace a number.
            let temp = self
                .0
                .join(format!(".pending-{}-{}", std::process::id(), stamp()));
            project::write_atomic(&temp, &bytes)?;
            let result = loop {
                match fs::hard_link(&temp, self.0.join(format!("{id}.micron"))) {
                    Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists && id < u64::MAX => {
                        id += 1
                    }
                    result => break result,
                }
            };
            let _ = fs::remove_file(temp);
            result?;
            if entry.time != 0 {
                project::write_atomic(
                    &self.0.join(format!("{id}.json")),
                    &serde_json::to_vec(&entry)?,
                )?;
            }
            Ok(())
        }
    }
    fn annotate(
        &self,
        id: u64,
        expected: &Entry,
        title: String,
        description: String,
    ) -> std::io::Result<()> {
        let entry = Entry {
            title: title.trim().chars().take(96).collect(),
            description: description.trim().chars().take(256).collect(),
            ..expected.clone()
        };

        if let Some(path) = &self.1
            && project::archive::history::annotate(path, id, expected, entry.clone())?
        {
            return Ok(());
        }
        if !self
            .external_timeline()?
            .iter()
            .any(|(n, e)| *n == id && e == expected)
        {
            return Err(std::io::ErrorKind::InvalidData.into());
        }

        {
            project::write_atomic(
                &self.0.join(format!("{id}.json")),
                &serde_json::to_vec(&entry)?,
            )
        }
    }
    fn restore_pair(
        &self,
        before: &Document,
        after: &Document,
        entries: [Entry; 2],
    ) -> std::io::Result<()> {
        let [first, last] = entries;

        if let Some(path) = &self.1 {
            return project::restore_draft(path, self, before, after, first, last);
        }
        self.append_entry(before, first)?;
        self.append_entry(after, last)
    }
    fn read(&self, id: u64) -> Option<Document> {
        {
            if let Some(path) = &self.1
                && !project::archive::history::list(path).ok()?.is_empty()
            {
                return project::archive::history::version(path, id);
            }
            project::read_checked(&self.0.join(format!("{id}.micron"))).ok()
        }
    }
}

#[derive(Clone, Copy)]
pub(crate) struct State {
    open: Signal<bool>,
    manual: Signal<bool>,
    mine: Signal<bool>,
    last: Signal<Option<Arc<Document>>>,
    draft: Signal<Option<Arc<Document>>>,
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) pending: Signal<bool>,
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) commit: ui::element::Stored<Option<project::DraftCommit>>,
    due: Signal<u64>,
    failed: Signal<bool>,
    title: Signal<String>,
    description: Signal<String>,
    editing: Signal<Option<(u64, Entry)>>,
    pub(crate) busy: Signal<bool>,
    generation: Signal<u64>,
    pub(crate) refresh: Signal<u64>,
    viewing: Signal<Option<(Store, u64, Arc<Document>)>>,
}
impl State {
    pub fn new() -> Self {
        Self {
            open: signal(false),
            manual: signal(false),
            mine: signal(false),
            last: signal(None),
            draft: signal(None),
            #[cfg(not(target_arch = "wasm32"))]
            pending: signal(false),
            #[cfg(not(target_arch = "wasm32"))]
            commit: ui::element::stored(None),
            due: signal(0),
            failed: signal(false),
            title: signal(String::new()),
            description: signal(String::new()),
            editing: signal(None),
            busy: signal(false),
            generation: signal(0),
            refresh: signal(0),
            viewing: signal(None),
        }
    }
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn accept_draft(self, doc: Document) {
        self.draft.set(Some(Arc::new(doc)));
    }
    pub(crate) fn draft_saved(self, ed: Editor) {
        self.draft.set(Some(Arc::new(history::snapshot(ed))));
    }
    pub(crate) fn draft_changed(self, ed: Editor) -> bool {
        self.draft
            .with(|saved| saved.as_ref().is_some_and(|doc| history::differs(ed, doc)))
    }
    pub fn baseline(self, ed: Editor) {
        self.install_baseline(history::snapshot(ed))
    }
    pub(super) fn install_baseline(self, doc: Document) {
        let doc = Arc::new(doc);
        self.last.set(Some(doc.clone()));
        self.draft.set(Some(doc));
        self.due.set(comments::now().saturating_add(INTERVAL));
    }
    pub fn close(self) {
        self.viewing.set(None)
    }
    fn clear_form(self) {
        self.editing.set(None);
        self.title.set(String::new());
        self.description.set(String::new());
    }
    pub fn visible(self, ed: Editor) -> bool {
        self.open.get() && ed.motion.mode.get() == 1 && ed.tool.get() != 6
    }
    pub fn hide(self) {
        self.open.set(false);
        self.manual.set(false);
        self.mine.set(false);
        self.clear_form();
    }
    pub fn reset(self) {
        self.close();
        self.hide();
        self.last.set(None);
        self.failed.set(false);
        self.busy.set(false);
        self.generation.update(|i| *i += 1)
    }
}
pub(crate) fn watch(ed: Editor) {
    let state = ed.ui.versions;
    if state.last.with_untracked(Option::is_none) {
        untracked(move || state.baseline(ed));
    }
    let _timer = set_interval(std::time::Duration::from_secs(15), move || {
        tick(ed, comments::now())
    });
}
fn tick(ed: Editor, now: u64) {
    let state = ed.ui.versions;
    if now < state.due.get()
        || !ed.project_open.get()
        || ed.preview.get()
        || state.busy.get()
        || !ed.popup.get().is_empty()
        || ed.editing.get().is_some()
        || ed.drag.get() != Default::default()
        || ed.ui.resizing.with(Option::is_some)
        || ed.ui.adjusting.with(Option::is_some)
        || ed.ui.crop.with(Option::is_some)
        || ed.draft.get().is_some()
        || !ed.path.with(Vec::is_empty)
    {
        return;
    }
    if state
        .last
        .with(|last| last.as_ref().is_some_and(|d| history::differs(ed, d)))
    {
        state.due.set(now.saturating_add(60));
        request(ed, None, true);
    }
}
pub(crate) fn save(ed: Editor) {
    if ed.preview.get()
        || !ed.project_open.get()
        || !ed.popup.get().is_empty()
        || ed.drag.get() != Default::default()
        || ed.ui.versions.busy.get()
    {
        return;
    }
    show(ed);
    ed.ui.versions.clear_form();
    ed.popup.set("Version form");
}
pub(crate) fn show(ed: Editor) {
    if !ed.ui.versions.visible(ed) {
        toolbar::mode(ed, 1);
        ed.ui.versions.open.set(true);
    }
}
fn request(ed: Editor, number: Option<u64>, automatic: bool) {
    #[cfg(not(target_arch = "wasm32"))]
    project::finish_commit(ed);
    let state = ed.ui.versions;
    if state.busy.get() || (!automatic && !state.open.get()) || !ed.popup.get().is_empty() {
        return;
    }

    if number.is_none() && ed.workspace_path.get().is_none() && !save_local(ed, true) {
        return;
    }
    let Some(store) = Store::current(ed) else {
        if automatic {
            state.failed.set(true)
        } else {
            ed.popup.set("Version unavailable");
        }
        return;
    };
    let edit = if !automatic && number.is_none() {
        state.editing.get()
    } else {
        None
    };
    let checkpoint = number.is_none() && edit.is_none();
    let doc = checkpoint.then(|| project::local_snapshot(ed));
    let baseline = checkpoint.then(|| Arc::new(history::snapshot(ed)));

    let entry = Entry {
        automatic,
        time: comments::now(),
        author: "Local".into(),
        description: if automatic {
            String::new()
        } else {
            state.description.get().trim().chars().take(256).collect()
        },
        title: if automatic {
            String::new()
        } else {
            state.title.get().trim().chars().take(96).collect()
        },
    };
    let source = store.clone();
    let generation = state.generation.get();
    state.busy.set(true);
    let work = move || match doc {
        None if edit.is_some() => {
            let (id, expected) = edit.unwrap();
            source
                .annotate(id, &expected, entry.title, entry.description)
                .map(|_| None)
                .map_err(|_| "Could not save version")
        }
        Some(doc) => source
            .append_entry(&doc, entry)
            .map(|_| None)
            .map_err(|_| "Could not save version"),
        None => source
            .read(number.unwrap())
            .map(Some)
            .ok_or("Version unavailable"),
    };
    ed.spawn(async move {
        let result = {
            let job = std::thread::spawn(work);
            while !job.is_finished() {
                timer(std::time::Duration::from_millis(24)).await;
            }
            job.join().unwrap_or(Err("Version unavailable"))
        };

        if state.generation.get() != generation {
            return;
        }
        state.busy.set(false);
        if Store::current(ed).as_ref() != Some(&store) {
            return;
        }
        match result {
            Ok(None) => {
                if checkpoint {
                    state.last.set(baseline);
                    state.due.set(comments::now().saturating_add(INTERVAL));
                }
                state.failed.set(false);
                if !automatic {
                    state.clear_form();
                }
                state.refresh.update(|n| *n += 1)
            }
            Err(_) if automatic => state.failed.set(true),
            Ok(Some(doc)) if state.open.get() && ed.popup.get().is_empty() => {
                state
                    .viewing
                    .set(Some((store, number.unwrap(), Arc::new(doc))));
                ed.popup.set("Version preview")
            }
            Err(msg) if ed.popup.get().is_empty() => ed.popup.set(msg),
            _ => {}
        }
    });
}
mod dialogs;
pub(crate) use dialogs::{filters, form};
mod timeline;
use timeline::name;
pub(crate) use timeline::panel;
fn restore(ed: Editor) {
    #[cfg(not(target_arch = "wasm32"))]
    project::finish_commit(ed);
    let Some((store, id, doc)) = ed.ui.versions.viewing.get() else {
        return;
    };
    if Store::current(ed).as_ref() != Some(&store) {
        ed.dismiss_popup();
        ed.popup.set("Could not restore version");
        return;
    }
    let time = comments::now();

    let entries = [tr("Before restore"), tr("Restored from")].map(|prefix| Entry {
        time,
        author: "Local".into(),
        title: format!("{prefix} · {}", name(id)),
        ..Default::default()
    });
    if store
        .restore_pair(&project::compact(ed.snapshot()), &doc, entries)
        .is_err()
    {
        ed.ui.versions.refresh.update(|v| *v += 1);
        ed.dismiss_popup();
        ed.popup.set("Could not restore version");
        return;
    }
    batch(|| {
        ed.checkpoint();
        ed.ui.versions.close();
        ed.editing.set(None);
        ed.renaming.set(None);
        ed.open_layers.set(vec![]);
        ed.ui.wire.set(None);
        ed.ui.hover.set(None);
        ed.page_rename.set(None);
        ed.restore((*doc).clone());
        ed.ui.versions.clear_form();
        ed.ui.versions.baseline(ed);
        ed.ui.versions.refresh.update(|v| *v += 1);
        ed.views.update(|v| v.clear());
        ed.fit(true);
    })
}
mod properties;
fn change_list(ed: Editor, old: Arc<Document>, live: &Document) -> View {
    let mut slots = live.order.clone();
    slots.sort_unstable();
    let expected_layers = live.layers.clone();
    let current = Arc::new(project::compact(live.clone()));
    let (summary, rows) = history::change_index(&old, &current);
    let rows = Arc::new(rows);
    let report_rows = rows.clone();
    let report_summary = summary.clone();
    let latest = current.clone();
    let same_archive = live.archive_id != 0 && live.archive_id == old.archive_id;
    let report_old = old.clone();
    let save = button()
        .test_id("Export change report")
        .h(px(26.))
        .px(px(6.))
        .on_press(move || {
            let latest = latest.clone();
            let items = report_rows.clone();
            let mut output = report_summary.clone();
            let previous = report_old.clone();
            let dialog = ui::file_dialog::SaveDialog::new()
                .file_name("changes.txt")
                .filter(ui::file_dialog::FileFilter::new("Text", ["txt"]));
            ed.spawn(async move {
                let path = match pick_save_path(dialog).await {
                    Ok(Some(p)) => p,
                    Ok(None) => return,
                    Err(_) => return ed.notify("Save dialog unavailable"),
                };
                let result = tokio::task::spawn_blocking(move || {
                    for item in items.iter() {
                        output.push('\n');
                        output.push_str(&item.describe(&previous, &latest));
                    }
                    project::write_atomic(&path, output.as_bytes())
                })
                .await;
                ed.notify(if matches!(result, Ok(Ok(()))) {
                    "Export complete"
                } else {
                    "Save failed"
                });
            });
        })
        .child(label("Export change report"));
    const PAGE: usize = 24;
    let page = signal(0usize);
    let pages = rows.len().div_ceil(PAGE);
    let list = dynamic(move || {
        let mut list = view().gap(px(3.)).child(
            text(summary.clone())
                .test_id("Version differences")
                .text_size(px(11.))
                .text_color(rgb(tone(MUTED))),
        );
        for item in rows.iter().skip(page.get() * PAGE).take(PAGE) {
            let id = item.live();
            let line = item.describe(&old, &current);
            let caption = text(line).text_size(px(11.)).text_color(rgb(tone(INK)));
            if let Some(now) = id
                && let Some(&slot) = slots.get(now)
            {
                let key = current.layers[now].archive_id;
                list = list.child(
                    button()
                        .test_id(&format!("Locate change {slot}"))
                        .items_start()
                        .py(px(4.))
                        .rounded(px(4.))
                        .hover(|s| s.bg(rgb(tone(GRAY))))
                        .on_press(move || {
                            if ed.order.with(|o| o.contains(&slot))
                                && ed.get(slot).archive_id == key
                            {
                                ed.dismiss_popup();
                                ed.switch(ed.get(slot).page);
                                ed.select(vec![slot]);
                                ed.reveal_layer(slot);
                                ed.fit(false);
                            }
                        })
                        .child(caption),
                );
                if same_archive && let Some(prev) = item.previous() {
                    let expected = expected_layers[slot].clone();
                    if expected.archive_id == key {
                        list = list.child(properties::controls(
                            ed,
                            slot,
                            old.layers[prev].clone(),
                            expected,
                        ));
                    }
                }
            } else {
                list = list.child(caption);
            }
        }
        scroll().h(px(132.)).child(list)
    });
    let panel = view().child(list).when(pages > 1, |v| {
        v.child(row().justify_center().child(result_pager(page, pages)))
    });
    panel.child(save)
}

mod compare;
pub(crate) fn preview(ed: Editor) -> View {
    let Some((_, id, doc)) = ed.ui.versions.viewing.get() else {
        return view().absolute();
    };
    let page = signal(doc.page);
    let confirm = signal(false);
    let live = ed.snapshot();
    let changes = change_list(ed, doc.clone(), &live);
    let (stage, pages) = compare::stage(ed, doc, live, page, signal(0));
    view()
        .absolute()
        .w_full()
        .h_full()
        .flex_row()
        .bg(rgb(tone(GRAY)))
        .on_press(|| {})
        .child(stage)
        .child(
            view()
                .w(move || px(ed.right_width()))
                .bg(rgb(tone(PAPER)))
                .border_l_1()
                .border_color(rgb(tone(LINE)))
                .child(
                    view()
                        .p(px(12.))
                        .gap(px(10.))
                        .child(text(name(id)).text_size(px(13.)).text_color(rgb(tone(INK))))
                        .child(label("Read-only preview").text_color(rgb(tone(MUTED))))
                        .child(changes)
                        .child(
                            primary_button()
                                .h(px(30.))
                                .on_press(move || ed.dismiss_popup())
                                .child(label("Back to current").text_color(rgb(PAPER))),
                        )
                        .child(
                            when(
                                move || confirm.get(),
                                move || {
                                    view()
                                        .gap(px(8.))
                                        .child(bold("Replace current file?"))
                                        .child(
                                            row()
                                                .gap(px(8.))
                                                .child(
                                                    button()
                                                        .flex_1()
                                                        .h(px(28.))
                                                        .on_press(move || confirm.set(false))
                                                        .child(label("Cancel")),
                                                )
                                                .child(
                                                    primary_button()
                                                        .flex_1()
                                                        .h(px(28.))
                                                        .on_press(move || restore(ed))
                                                        .child(
                                                            label("Confirm restore")
                                                                .text_color(rgb(PAPER)),
                                                        ),
                                                ),
                                        )
                                },
                            )
                            .otherwise(move || {
                                outline()
                                    .h(px(30.))
                                    .justify_center()
                                    .on_press(move || confirm.set(true))
                                    .child(label("Restore version"))
                            }),
                        ),
                )
                .child(divider())
                .child(scroll().flex_1().child(view().p(px(8.)).children(
                    pages.into_iter().enumerate().map(move |(i, title)| {
                        button()
                            .h(px(32.))
                            .px(px(8.))
                            .items_start()
                            .bg(move || rgb(tone(if page.get() == i { SELECT } else { PAPER })))
                            .on_press(move || page.set(i))
                            .child(
                                text(title)
                                    .number_of_lines(1)
                                    .text_size(px(11.))
                                    .text_color(rgb(tone(INK))),
                            )
                    }),
                ))),
        )
}

#[cfg(test)]
mod tests;
