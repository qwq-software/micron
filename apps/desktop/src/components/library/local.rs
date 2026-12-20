// Local releases use native snapshots. Neither filenames nor absolute paths enter the document.
use super::*;
mod sources;
use document::{Document, LibraryLink, Variable};
use std::collections::{BTreeMap, HashSet};
use std::sync::Arc;
use ui::file_dialog::{FileFilter, OpenDialog};

fn identity(doc: &Document, root: usize) -> Option<String> {
    let id = doc.layers.get(root)?.archive_id;
    (doc.archive_id != 0 && id != 0).then(|| format!("micron:{:016x}:{id:016x}", doc.archive_id))
}

fn descendants(doc: &Document, roots: &[usize]) -> Vec<usize> {
    let mut included: HashSet<_> = roots.iter().copied().collect();
    let mut ids = roots.to_vec();
    let mut by_parent = BTreeMap::<usize, Vec<usize>>::new();
    for &i in &doc.order {
        if let Some(parent) = doc.layers[i].parent {
            by_parent.entry(parent).or_default().push(i);
        }
    }
    let mut pos = 0;
    while pos < ids.len() {
        if let Some(kids) = by_parent.get(&ids[pos]) {
            ids.extend(kids.iter().copied().filter(|k| included.insert(*k)));
        }
        pos += 1;
    }
    ids
}

// Only copy reachable tokens. Bindings never resolve to unrelated local ids.
fn tokens(
    mut local: Vec<Variable>,
    source: &[Variable],
    branch: &mut [(usize, Layer)],
) -> Result<Vec<Variable>, &'static str> {
    let vars = source.iter().map(|v| (v.id, v)).collect::<BTreeMap<_, _>>();
    let mut pending = Vec::new();
    for (_, layer) in branch.iter() {
        pending.extend(layer.bindings.values().copied());
        if let Some(r) = &layer.interaction {
            for (id, s) in r
                .actions
                .iter()
                .chain(&r.else_actions)
                .chain(&r.condition)
                .map(|(i, s)| (*i, s))
                .chain(r.clauses.iter().map(|(_, i, s)| (*i, s)))
            {
                pending.push(id);
                pending.extend(prototype::reference(s));
            }
        }
    }
    let mut next = local.iter().map(|v| v.id).max().unwrap_or(0);
    let mut map = BTreeMap::new();
    while let Some(id) = pending.pop() {
        if map.contains_key(&id) {
            continue;
        }
        let v = vars.get(&id).ok_or("Invalid value")?;
        next = next.checked_add(1).ok_or("Invalid value")?;
        map.insert(id, next);
        pending.extend(v.dependencies());
    }
    for (&id, &new) in &map {
        let mut v = vars[&id].clone();
        v.id = new;
        v.alias = v.alias.map(|k| map[&k]);
        if let Some(f) = &mut v.formula {
            f.remap(|k| map[&k]);
        }
        if let Some(m) = &mut v.modes {
            for (_, a) in m.other.values_mut() {
                *a = a.map(|k| map[&k]);
            }
        }
        local.push(v);
    }
    if !document::valid_variables(&local) {
        return Err("Incompatible library variables");
    }
    for (_, l) in branch {
        for id in l.bindings.values_mut() {
            *id = map[id];
        }
        if let Some(r) = &mut l.interaction {
            let remap = |id: &mut u64, s: &mut String| {
                *id = map[id];
                if let Some(k) = prototype::reference(s) {
                    s.truncate(s.rfind('@').unwrap() + 1);
                    s.push_str(&map[&k].to_string());
                }
            };
            for (id, s) in r
                .actions
                .iter_mut()
                .chain(&mut r.else_actions)
                .chain(&mut r.condition)
            {
                remap(id, s);
            }
            for (_, id, s) in &mut r.clauses {
                remap(id, s);
            }
        }
    }
    Ok(local)
}

fn extract(doc: &Document, ids: Vec<usize>) -> Vec<(usize, Layer)> {
    let included = ids.iter().copied().collect::<HashSet<_>>();
    let mut branch = Vec::new();
    for i in ids {
        let mut l = doc.layers[i].clone();
        l.page = usize::MAX;
        l.clear_status();
        l.parent = l.parent.filter(|p| included.contains(p));
        l.target = l.target.filter(|p| included.contains(p));
        // Nested external components remain editable visual copies.
        l.source = l.source.filter(|p| included.contains(p));
        l.master_part = l.master_part.filter(|p| included.contains(p));
        if l.source.is_none() && l.master_part.is_none() {
            l.instance = false;
            l.overrides.clear();
        }
        l.library_link = None;
        branch.push((i, l));
    }
    branch
}
fn release_document(mut doc: Document, roots: &[usize]) -> Result<Document, &'static str> {
    if roots.is_empty()
        || roots.iter().any(|&i| {
            !doc.layers
                .get(i)
                .is_some_and(|l| l.component && !l.instance)
        })
    {
        return Err("No master components");
    }
    let included = descendants(&doc, roots);
    let mut branch = extract(&doc, included);
    doc.variables = tokens(vec![], &doc.variables, &mut branch)?;
    doc.collections.clear();
    doc.selection.clear();
    doc.order = branch.iter().map(|(i, _)| *i).collect();
    for (i, mut l) in branch {
        l.page = 0;
        l.library_link = None;
        doc.layers[i] = l;
    }
    doc = project::compact(doc);
    doc.page = 0;
    doc.pages = vec!["Components".into()];
    doc.title = "Components".into();
    doc.statuses = document::statuses::defaults();
    doc.fig_source = None;
    doc.embedded_fonts.clear();
    let mut bg = document::Background::default();
    if let Some(source) = doc.backgrounds.first() {
        bg.archive_id = source.archive_id;
    }
    doc.backgrounds = vec![bg];
    document::validate(&doc)?;
    Ok(doc)
}

fn publish_selection(ed: Editor) {
    let roots = ed.ids();
    let source = ed.workspace_path.get();
    let original = project::local_snapshot(ed);
    let dialog = ui::file_dialog::SaveDialog::new()
        .file_name(project::suggested_name(
            &format!("{}-components", original.title),
            "micron",
        ))
        .filter(FileFilter::new("Micron", ["micron"]));
    ed.spawn(async move {
        let path = match pick_save_path(dialog).await {
            Ok(Some(path)) => path,
            Ok(None) => return,
            Err(_) => return ed.notify("Save dialog unavailable"),
        };
        let result = tokio::task::spawn_blocking(move || {
            if source.as_ref().is_some_and(|p| {
                p == &path
                    || std::fs::canonicalize(p)
                        .is_ok_and(|s| Some(s) == std::fs::canonicalize(&path).ok())
            }) {
                return Err("Choose a different file");
            }
            let release = release_document(original, &roots)?;
            project::save_copy(&path, &release, None).map_err(|_| "Save failed")
        })
        .await;
        ed.notify(match result {
            Ok(Ok(())) => "Export complete",
            Ok(Err(e)) => e,
            Err(_) => "Save failed",
        });
    });
}

fn import(ed: Editor, doc: &Document, root: usize, revision: i64) -> Result<(), &'static str> {
    let key = identity(doc, root).ok_or("Version unavailable")?;
    let mut branch = extract(doc, descendants(doc, &[root]));
    branch[0].1.library_link = Some(LibraryLink {
        project: key,
        revision,
        layer: 0,
    });
    let vars = tokens(ed.vars.get(), &doc.variables, &mut branch)?;
    ed.commit_copies(branch, (16, 16), None, false, None, Some(vars))?;

    Ok(())
}

pub(super) fn picker(ed: Editor) -> View {
    let release = signal(None::<(Arc<Document>, i64)>);
    let selected = signal(0usize);
    let mut panel = sources::panel(ed, release, selected);
    let ids = ed.ids();
    if !ids.is_empty()
        && ids.iter().all(|&i| {
            let l = ed.get(i);
            l.component && !l.instance
        })
    {
        panel = panel.child(
            outline()
                .h(px(25.))
                .justify_center()
                .test_id("Export selected components")
                .on_press(move || publish_selection(ed))
                .child(label("Export selected components")),
        );
    }
    panel.child(dynamic(move || {
        let Some((doc, rev)) = release.get() else {
            return view();
        };
        let mut known = BTreeMap::<String, bool>::new();
        ed.layers.with(|ls| {
            ed.order.with(|ids| {
                for &i in ids {
                    let l = &ls[i];
                    if l.component
                        && !l.instance
                        && let Some(link) = &l.library_link
                    {
                        *known.entry(link.project.clone()).or_default() |= link.revision == rev;
                    }
                }
            })
        });
        let mut roots = doc
            .order
            .iter()
            .copied()
            .filter_map(|i| {
                let layer = &doc.layers[i];
                if !layer.component || layer.instance {
                    return None;
                }
                let key = identity(&doc, i)?;
                Some((i, known.get(&key).copied()))
            })
            .collect::<Vec<_>>();
        if roots.is_empty() {
            return view().child(label("No master components"));
        }
        // Present changed releases first, followed by new and installed entries.
        roots.sort_by_key(|&(_, status)| match status {
            Some(false) => 0,
            None => 1,
            Some(true) => 2,
        });
        let at = selected.get() % roots.len();
        let (root, status) = roots[at];
        let installed = status == Some(true);
        let related = status.is_some();
        let ids = descendants(&doc, &[root]);
        let layers = export::compact_layers(&ids, |id| doc.layers[id].clone());
        let count = roots.len();
        let mut v = view()
            .gap(px(5.))
            .child(
                button()
                    .flex_row()
                    .gap(px(4.))
                    .h(px(26.))
                    .test_id("Next library component")
                    .on_press(move || selected.set((at + 1) % count))
                    .child(
                        text(doc.layers[root].name.clone())
                            .number_of_lines(1)
                            .flex_1()
                            .text_size(px(11.))
                            .text_color(rgb(tone(INK))),
                    )
                    .child(
                        text(format!("{} / {count}", at + 1))
                            .text_size(px(10.))
                            .text_color(rgb(tone(MUTED))),
                    )
                    .child(icon(glyph!("chevron-right"), 12., MUTED)),
            )
            .child(thumbnail(&layers, 128., 70.));
        if installed {
            v = v.child(label("Already imported"))
        } else {
            v = v.child(
                outline()
                    .h(px(26.))
                    .justify_center()
                    .test_id("Import local master")
                    .on_press(move || match import(ed, &doc, root, rev) {
                        Ok(()) => {
                            ed.popup.set("");
                            ed.fit(false);
                        }
                        Err(reason) => ed.notify(reason),
                    })
                    .child(label(if related {
                        "Import different version"
                    } else {
                        "Import components"
                    })),
            );
        }
        v
    }))
}

fn targets(ed: Editor, src: usize, scope: usize) -> Vec<usize> {
    let page = ed.page.get();
    let selected = ed.ids().into_iter().collect::<HashSet<_>>();
    ed.order.with(|order| {
        ed.layers.with(|ls| {
            order
                .iter()
                .copied()
                .filter(|&i| {
                    let l = &ls[i];
                    l.instance
                        && !l.locked
                        && l.master_part.is_none()
                        && l.source == Some(src)
                        && !ed.ancestors_match(i, |_, parent| parent.locked)
                        && (scope == 2
                            || scope == 1 && l.page == page
                            || scope == 0 && selected.contains(&i))
                })
                .collect()
        })
    })
}

fn can_unlink(ed: Editor, id: usize, link: &LibraryLink) -> bool {
    ed.motion.mode.get() == 1
        && !ed.preview.get()
        && ed.ids() == [id]
        && ed.layers.with(|ls| {
            ls.get(id).is_some_and(|l| {
                l.component
                    && !l.instance
                    && !l.locked
                    && l.master_part.is_none()
                    && l.library_link.as_ref() == Some(link)
            })
        })
        && link.project.starts_with("micron:")
        && !ed.ancestors_match(id, |_, p| p.locked || p.instance)
}

fn unlink(ed: Editor, id: usize, link: &LibraryLink) -> Result<(), &'static str> {
    if !can_unlink(ed, id, link) {
        return Err("Selection is locked");
    }
    ed.layer_transaction(ed.snapshot(), || {
        ed.layers.update(|ls| ls[id].library_link = None);
    })
}

pub(super) fn updates(ed: Editor, id: usize, link: LibraryLink) -> View {
    let src = ed.get(id).source.unwrap_or(id);
    if !ed.get(src).component || ed.motion.mode.get() != 1 {
        return view();
    }
    let versions = ed.layers.with(|ls| {
        ed.order.with(|order| {
            order
                .iter()
                .copied()
                .filter(|&j| {
                    let l = &ls[j];
                    l.component
                        && !l.instance
                        && l.library_link.as_ref().is_some_and(|v| {
                            v.project == link.project && v.revision != link.revision
                        })
                })
                .collect::<Vec<_>>()
        })
    });
    let mut controls = view();
    if can_unlink(ed, id, &link) {
        controls = controls.child(
            outline()
                .h(px(26.))
                .justify_center()
                .test_id("Unlink library")
                .on_press(move || {
                    if let Err(reason) = unlink(ed, id, &link) {
                        ed.notify(reason);
                    }
                })
                .child(label("Unlink library")),
        );
    }
    if versions.is_empty() {
        return controls;
    }
    let open = signal(false);
    let scope = signal(if id == src { 1 } else { 0 });
    let index = signal(0usize);
    let count = versions.len();
    controls
        .child(inspector_heading("Switch library version", open).test_id("Switch library version"))
        .child(dynamic(move || {
            if !open.get() {
                return view();
            }
            let at = index.get() % count;
            let next = versions[at];
            let preview = |root| {
                let ids = ed
                    .page_index
                    .with(|idx| idx.branch(ed.get(root).page, root).to_vec());
                thumbnail(&export::compact_layers(&ids, |j| ed.get(j)), 78., 56.)
            };
            let ids = targets(ed, src, scope.get());
            let n = ids.len();
            let mut v = view()
                .gap(px(6.))
                .child(
                    row()
                        .justify_center()
                        .gap(px(6.))
                        .child(preview(src))
                        .child(icon(glyph!("chevron-right"), 12., MUTED))
                        .child(preview(next)),
                )
                .child(
                    button()
                        .h(px(24.))
                        .on_press(move || index.set((at + 1) % count))
                        .child(
                            text(format!("{} · {} / {count}", ed.get(next).name, at + 1))
                                .number_of_lines(1)
                                .text_size(px(11.))
                                .text_color(rgb(tone(INK))),
                        ),
                )
                .child(inspector_choices(
                    scope,
                    ["Selection", "Current page", "Entire file"],
                    "Library scope ",
                ))
                .child(label("Linked instances").text_color(rgb(tone(MUTED))));
            if n > 0 {
                v = v.child(
                    outline()
                        .h(px(26.))
                        .justify_center()
                        .test_id("Apply library version")
                        .on_press(move || {
                            variants::commit_swaps(
                                ed,
                                ids.iter().map(|&i| (i, src, next)).collect(),
                            )
                        })
                        .child(
                            text(format!("{} · {n}", tr("Apply")))
                                .text_size(px(11.))
                                .text_color(rgb(tone(INK))),
                        ),
                );
            }
            v
        }))
}

#[test]
fn local_revision_switch_is_scoped_and_undoable() {
    let runtime = ui::element::Runtime::default();
    let _guard = runtime.enter();
    let (owner, ()) = ui::element::create_root(|| {
        let ed = Editor::new(None);
        ed.project_open.set(true);
        ed.motion.mode.set(1);
        let mut doc = ed.snapshot();
        doc.archive_id = 42;
        let mut master = Layer::new("Button", 0);
        master.component = true;
        master.kind = 1;
        master.archive_id = 43;
        doc.layers = vec![master];
        doc.order = vec![0];
        let mut source = doc.clone();
        source.layers.push(Layer::new("Private", 0));
        source.order.push(1);
        source.fig_source = Some(Arc::from([1u8, 2, 3]));
        let release = release_document(source, &[0]).unwrap();
        let bytes = project::archive::encode(&release).unwrap();
        let release = project::archive::read(std::io::Cursor::new(bytes)).unwrap();
        assert_eq!(release.layers.len(), 1);
        assert!(release.fig_source.is_none());
        assert_eq!(identity(&doc, 0), identity(&release, 0));
        import(ed, &release, 0, 1).unwrap();
        let old = ed.ids()[0];
        doc.layers[0].radius = 12;
        import(ed, &doc, 0, 2).unwrap();
        let new = ed.ids()[0];
        assert_ne!(old, new);
        assert_eq!(
            ed.get(old).library_link.as_ref().unwrap().project,
            ed.get(new).library_link.as_ref().unwrap().project
        );
        for n in 0..2 {
            let mut copy = ed.get(old);
            copy.instance = true;
            copy.component = false;
            copy.source = Some(old);
            copy.archive_id = 80 + n;
            copy.library_link = None;
            ed.layers.update(|ls| ls.push(copy));
        }
        ed.order.update(|o| o.extend([2, 3]));
        ed.select(vec![2]);
        assert_eq!(targets(ed, old, 0), [2]);
        assert_eq!(targets(ed, old, 2), [2, 3]);
        variants::commit_swaps(ed, vec![(2, old, new)]);
        assert_eq!(ed.get(2).source, Some(new));
        assert_eq!(ed.get(3).source, Some(old));
        ed.history(false);
        assert_eq!(ed.get(2).source, Some(old));
        ed.select(vec![old]);
        let link = ed.get(old).library_link.clone().unwrap();
        unlink(ed, old, &link).unwrap();
        assert!(ed.get(old).library_link.is_none());
        assert_eq!(ed.get(2).source, Some(old));
        assert!(ed.get(new).library_link.is_some());
        ed.history(false);
        assert_eq!(ed.get(old).library_link.as_ref(), Some(&link));
    });
    owner.dispose();
}
