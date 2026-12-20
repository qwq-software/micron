//! Keep only local draft paths and viewports in memory. A switch goes through
//! the same save barrier and cancellable decoder as navigation from Home.
use super::*;
use ui::{TouchEvent, TouchPhase};

#[derive(Clone, PartialEq)]
struct Tab {
    path: PathBuf,
    title: String,
    page: usize,
    camera: (f32, f32),
    zoom: f32,
}
#[derive(Default, Clone, PartialEq)]
pub(crate) struct Session {
    open: Vec<Tab>,
    closed: Vec<Tab>,
    // Consume only on successful entry into this exact load generation.
    closing: Option<(u64, PathBuf, PathBuf)>,
}
impl Session {
    fn remember(&mut self, tab: Tab) {
        self.closed.retain(|t| t.path != tab.path);
        if let Some(old) = self.open.iter_mut().find(|t| t.path == tab.path) {
            *old = tab
        } else {
            self.open.push(tab)
        }
    }
    fn close(&mut self, index: usize) {
        if index < self.open.len() {
            self.closed.insert(0, self.open.remove(index));
            self.closed.truncate(8);
        }
    }
    fn reorder(&mut self, index: usize, delta: isize) {
        if index >= self.open.len() {
            return;
        }
        let target = index.saturating_add_signed(delta).min(self.open.len() - 1);
        let tab = self.open.remove(index);
        self.open.insert(target, tab);
    }
    fn restrict(&mut self, dir: &Path) {
        self.open.retain(|t| t.path.parent() == Some(dir));
        self.closed.retain(|t| t.path.parent() == Some(dir));
    }
}
fn current(ed: Editor) -> Option<Tab> {
    if !local_editor(ed) {
        return None;
    }
    let path = ed.workspace_path.get()?;
    if path.parent() != Some(root(ed)?.as_path()) {
        return None;
    }
    Some(Tab {
        path,
        title: ed.title.get(),
        page: ed.page.get(),
        camera: ed.camera.get(),
        zoom: ed.zoom_factor(),
    })
}
pub(super) fn leave(ed: Editor) {
    if let Some(tab) = current(ed) {
        ed.options.files.update(|s| {
            s.restrict(tab.path.parent().unwrap());
            s.remember(tab)
        })
    }
}
pub(super) fn enter(ed: Editor) -> bool {
    let Some(mut tab) = current(ed) else {
        return false;
    };
    let mut restored = false;
    ed.options.files.update(|s| {
        s.restrict(tab.path.parent().unwrap());
        if let Some((generation, source, target)) = s.closing.take()
            && generation == ed.import_generation.get()
            && target == tab.path
            && let Some(index) = s.open.iter().position(|t| t.path == source)
        {
            s.close(index);
        }
        if let Some(old) = s
            .open
            .iter()
            .chain(s.closed.iter())
            .find(|t| t.path == tab.path)
        {
            if old.page < ed.pages.with(Vec::len) {
                tab.page = old.page;
                tab.camera = old.camera;
                tab.zoom = old.zoom;
                restored = true;
            }
        }
        s.remember(tab.clone());
    });
    if restored {
        ed.switch(tab.page);
        ed.camera.set(tab.camera);
        ed.set_magnification(tab.zoom);
    }
    restored
}

fn navigate(ed: Editor, target: Option<PathBuf>, close: bool) {
    if target.as_ref().is_some_and(|p| {
        p.parent() != root(ed).as_deref() || ed.workspace_path.with(|f| f.as_ref() == Some(p))
    }) {
        return;
    }
    ed.motion.stop();
    ed.import_generation.update(|v| *v += 1);
    ed.import_phase.set("Saving…");
    ed.import_pulse.set(0.);
    ed.popup.set("Saving…");
    ed.spawn(async move {
        if !project::save_before_navigation(ed).await || !local_editor(ed) {
            return;
        }
        if let Some(path) = target {
            project::open_draft(ed, path.clone());
            if close && let Some(source) = ed.workspace_path.get() {
                ed.options
                    .files
                    .update(|s| s.closing = Some((ed.import_generation.get(), source, path)));
            }
        } else {
            create(ed);
            save_local(ed, true);
        }
    });
}

fn action(id: &str, label: &'static str, src: &str, f: impl Fn() + 'static) -> View {
    button()
        .test_id(id)
        .tooltip(tip(label))
        .w(px(24.))
        .h(px(24.))
        .child(icon(src, 14., MUTED))
        .on_press(f)
}

pub(crate) fn strip(ed: Editor) -> AnyElement {
    // A new untitled document receives its path on the first successful save.
    ui::element::effect(move || {
        if ed.options.file_tabs.get() && local_editor(ed) && ed.workspace_path.with(Option::is_some)
        {
            untracked(|| leave(ed));
        }
    });
    dynamic(move || {
        if !ed.options.file_tabs.get()
            || ed.preview.get()
            || ed.minimized.get()
            || ed.tab.get() == 4
            || ed.canvas_width() < 264.
            || !local_editor(ed)
        {
            return view().absolute();
        }
        let Some(dir) = root(ed) else {
            return view().absolute();
        };
        let mut session = ed.options.files.get();
        session.restrict(&dir);
        let path = ed.workspace_path.get();
        let active = path
            .as_ref()
            .and_then(|path| session.open.iter().position(|t| &t.path == path));
        let neighbor = active
            .and_then(|i| {
                session
                    .open
                    .get(i + 1)
                    .or_else(|| i.checked_sub(1).and_then(|j| session.open.get(j)))
            })
            .map(|t| t.path.clone());
        let tabs = ed.options.files;
        let mut items = row().gap(px(2.));
        for (index, tab) in session.open.into_iter().enumerate() {
            let selected = Some(index) == active;
            let start = signal(None);
            let title = tab.title;
            let path = tab.path;
            let label = button()
                .flex_row()
                .h(px(24.))
                .w(px(110.))
                .px(px(6.))
                .gap(px(4.))
                .test_id(&format!("file-tab-{index}"))
                .on_touch(move |e: &TouchEvent| {
                    let Some(p) = e.points.first() else { return };
                    match e.phase {
                        TouchPhase::Start => start.set(Some(p.page.x.0)),
                        TouchPhase::End => {
                            if let Some(x) = start.get() {
                                let delta = ((p.page.x.0 - x) / 136.).round() as isize;
                                if delta != 0 {
                                    tabs.update(|s| s.reorder(index, delta))
                                }
                            }
                        }
                        TouchPhase::Cancel => start.set(None),
                        _ => (),
                    }
                })
                .on_press(move || {
                    if !selected {
                        navigate(ed, Some(path.clone()), false)
                    }
                })
                .when(selected, |v| {
                    v.child(when(
                        move || ed.ui.versions.pending.get() || ed.ui.versions.draft_changed(ed),
                        || {
                            view()
                                .test_id("file-tab-dirty")
                                .w(px(6.))
                                .h(px(6.))
                                .rounded(px(3.))
                                .bg(rgb(theme::focus()))
                        },
                    ))
                })
                .child(
                    text(move || {
                        if selected {
                            ed.title.get()
                        } else {
                            title.clone()
                        }
                    })
                    .flex_1()
                    .number_of_lines(1)
                    .text_size(px(11.))
                    .text_color(rgb(tone(if selected { INK } else { MUTED }))),
                );
            items = items.child(
                row()
                    .rounded(px(6.))
                    .when(selected, |v| v.bg(rgb(tone(SELECT))))
                    .child(label)
                    .child(if selected {
                        if let Some(next) = neighbor.clone() {
                            action("file-close-current", "Close", glyph!("x"), move || {
                                navigate(ed, Some(next.clone()), true)
                            })
                        } else {
                            view().w(px(24.))
                        }
                    } else {
                        action(
                            &format!("file-close-{index}"),
                            "Close",
                            glyph!("x"),
                            move || tabs.update(|s| s.close(index)),
                        )
                    }),
            );
        }
        if active.is_none() {
            items = items.child(
                row()
                    .rounded(px(6.))
                    .h(px(24.))
                    .w(px(112.))
                    .px(px(6.))
                    .bg(rgb(tone(SELECT)))
                    .child(
                        text(move || ed.title.get())
                            .number_of_lines(1)
                            .text_size(px(11.))
                            .text_color(rgb(tone(INK))),
                    ),
            );
        }
        row()
            .absolute()
            .test_id("file-tabs")
            .top(px(if ed.options.rulers.get() { 25. } else { 6. }))
            .left(px(ed.left_width() + 12.))
            .max_w(px(ed.canvas_width() - 24.))
            .h(px(32.))
            .p(px(4.))
            .gap(px(4.))
            .rounded(px(10.))
            .bg(rgb(tone(PAPER)))
            .shadow_xs()
            .child(action(
                "files-home",
                "Back to files",
                glyph!("file"),
                move || show(ed),
            ))
            .child(
                scroll()
                    .horizontal()
                    .h(px(24.))
                    .flex_shrink(1.)
                    .child(items),
            )
            .child(action("file-new", "Create", glyph!("plus"), move || {
                navigate(ed, None, false)
            }))
            .when(!session.closed.is_empty(), |v| {
                v.child(action(
                    "file-reopen",
                    "Reopen",
                    glyph!("clock"),
                    move || navigate(ed, Some(session.closed[0].path.clone()), false),
                ))
            })
    })
}
#[test]
fn tabs_preserve_order_reopen_and_isolate_local_roots() {
    let mut s = Session::default();
    for path in ["a/one", "a/two", "b/private"] {
        s.remember(Tab {
            path: path.into(),
            title: String::new(),
            page: 0,
            camera: (1., 2.),
            zoom: 1.,
        });
    }
    s.reorder(1, -1);
    assert_eq!(s.open[0].path, Path::new("a/two"));
    s.close(0);
    s.close(1);
    s.restrict(Path::new("a"));
    assert_eq!(s.closed.len(), 1);
    s.remember(s.closed[0].clone());
    assert!(s.closed.is_empty());
    assert_eq!(s.open.len(), 2);
}

fn local_editor(ed: Editor) -> bool {
    ed.project_open.get()
}
