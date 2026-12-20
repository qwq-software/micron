use crate::*;
mod local;
mod manager;
pub(crate) mod playground;
pub use manager::manage;
pub fn insert(ed: Editor, mut l: Layer) {
    if let Some(j) = l.source.and_then(|i| variants::default_member(ed, i)) {
        l = ed.get(j);
        l.source = Some(j);
    }
    insert_with(ed, l, |_| {});
}
fn insert_with(ed: Editor, mut l: Layer, attach: impl FnOnce(usize)) -> bool {
    let (x, y) = ed.camera.get();
    l.x = x as i32 - l.w / 2;
    l.y = y as i32 - l.h / 2;
    l.page = ed.page.get();

    l.locked = false;
    l.visible = true;
    l.target = None;
    l.library_link = None;
    l.clear_status();
    l.instance = true;
    l.name.push_str(" instance");
    let ok = ed.add_with(l, attach);
    if ok {
        ed.tab.set(0)
    }
    ok
}
mod assets;
pub use assets::assets;
pub(crate) use assets::thumbnail;
impl Editor {
    fn linked_parts(self, i: usize) -> Vec<(usize, usize)> {
        self.page_ids()
            .into_iter()
            .filter(|&j| self.ancestors_match(j, |p, _| p == i))
            .filter_map(|j| self.get(j).master_part.map(|s| (j, s)))
            .collect()
    }
    pub fn sync_component(self, i: usize, before: &Layer) {
        if (!before.component || before.instance) && before.parent.is_none() {
            return;
        }
        // Most nested edits have no linked instances. Avoid constructing
        // the reverse dependency map and issuing another layer notification.
        if self
            .layers
            .with(|ls| ls.iter().any(|l| l.master_part.or(l.source) == Some(i)))
        {
            self.layers.update(|layers| propagate(layers, i, before))
        }
    }
}

// A nested clone inherits from its corresponding master part first. Following
// source directly would bypass overrides belonging to the enclosing component.
pub(crate) fn propagate(layers: &mut [Layer], source: usize, before: &Layer) {
    propagate_many(layers, [(source, before)])
}
// Build the dependency index once per batch. Keep the edit order so a nested
// master sees its enclosing overrides before propagating to further instances.
pub(crate) fn propagate_many<'a>(
    layers: &mut [Layer],
    changes: impl IntoIterator<Item = (usize, &'a Layer)>,
) {
    use std::collections::{HashMap, HashSet, VecDeque};
    let mut changes = changes.into_iter().peekable();
    if changes.peek().is_none() {
        return;
    }
    let mut deps: HashMap<usize, Vec<usize>> = HashMap::new();
    for (id, l) in layers.iter().enumerate() {
        if let Some(parent) = l.master_part.or(l.source) {
            deps.entry(parent).or_default().push(id)
        }
    }
    for (source, before) in changes {
        if !deps.contains_key(&source) {
            continue;
        }
        let mut queue = VecDeque::from([(source, before.clone())]);
        let mut seen = HashSet::from([source]);
        while let Some((id, old)) = queue.pop_front() {
            let Some(children) = deps.get(&id) else {
                continue;
            };
            let next = layers[id].clone();
            for &child in children {
                if !seen.insert(child) {
                    continue;
                }
                let l = &mut layers[child];
                let prior = l.clone();
                l.inherit_changes(&old, &next);
                if *l != prior && deps.contains_key(&child) {
                    queue.push_back((child, prior))
                }
            }
        }
    }
}
#[test]
fn nested_component_keeps_outer_override_even_when_values_coincide() {
    let mut layers = vec![Layer::new("Icon", 0); 4];
    layers[1].source = Some(0);
    layers[2].source = Some(0);
    layers[2].master_part = Some(1);
    layers[3].master_part = Some(2);
    layers[1].overrides.insert("fill".into());
    let before = layers[0].clone();
    layers[0].fill = 0xff0000;
    layers[0].radius = 9;
    propagate(&mut layers, 0, &before);
    assert_eq!(layers[3].fill, before.fill);
    assert_eq!(layers[3].radius, 9);
    let old = layers[1].clone();
    layers[1].fill = 123;
    propagate(&mut layers, 1, &old);
    assert_eq!(layers[3].fill, 123);
}
// An instance can point at a locally imported master with no link on the copy.
fn dependency_link(ls: &[Layer], i: usize) -> Option<&document::LibraryLink> {
    // Follow nested parts as well as direct instances. Bound malformed cycles
    // without allocating a visited set per layer during the usage count.
    let mut cursor = Some(i);
    let mut fallback = None;
    for _ in 0..=128 {
        let Some(l) = cursor.and_then(|id| ls.get(id)) else {
            break;
        };
        if let Some(link) = &l.library_link {
            fallback = Some(link);
        }
        cursor = l.source.or(l.master_part);
    }
    fallback
}
#[test]
fn library_dependency_tracks_instance_swap() {
    let mut ls = vec![Layer::new("master", 0); 3];
    ls[0].library_link = Some(document::LibraryLink {
        project: "icons".into(),
        revision: 4,
        layer: 12,
    });
    ls[2].source = Some(0);
    assert_eq!(dependency_link(&ls, 2).unwrap().revision, 4);
    ls[2].source = Some(1);
    assert!(dependency_link(&ls, 2).is_none());
    ls[1].master_part = Some(0);
    assert_eq!(dependency_link(&ls, 2).unwrap().layer, 12);
    ls[1].master_part = Some(2);
    assert!(dependency_link(&ls, 2).is_none());
}
pub fn dependency(ed: Editor, i: usize) -> View {
    let Some(link) = ed.layers.with(|ls| dependency_link(ls, i).cloned()) else {
        return view().h(px(0.));
    };
    let count = ed.order.with(|order| {
        ed.layers.with(|ls| {
            order
                .iter()
                .filter(|&&j| {
                    ls[j].instance
                        && dependency_link(ls, j).is_some_and(|r| {
                            r.project == link.project
                                && r.layer == link.layer
                                && r.revision == link.revision
                        })
                })
                .count()
        })
    });
    view()
        .px(px(16.))
        .py(px(6.))
        .gap(px(4.))
        .child(bold("Library source"))
        .child(
            text(if link.project.starts_with("micron:") {
                format!("Micron · {:015x}", link.revision)
            } else {
                format!("{} · v{} · #{}", link.project, link.revision, link.layer)
            })
            .text_size(px(11.))
            .number_of_lines(1),
        )
        .child(
            text(format!("{}: {count}", tr("Linked instances")))
                .text_size(px(11.))
                .text_color(rgb(tone(MUTED))),
        )
        .when(link.project.starts_with("micron:"), |v| {
            v.child(local::updates(ed, i, link))
        })
}
pub fn instance_controls(ed: Editor, i: usize) -> View {
    let controls = instance_details(ed, i);
    let l = ed.get(i);
    if ed.ids().len() != 1 || (!l.component && l.source.is_none()) {
        return controls;
    }
    let source = l.source.unwrap_or(i);
    view()
        .border_b_1()
        .border_color(rgb(tone(LINE)))
        .child(controls)
        .child(
            feedback(outline())
                .test_id("Component playground")
                .h(px(theme::CONTROL + 4.))
                .mx(px(16.))
                .my(px(8.))
                .gap(px(6.))
                .justify_center()
                .hover(|v| v.bg(rgb(tone(theme::HOVER))))
                .active(|v| v.bg(rgb(tone(theme::FIELD_HOVER))))
                .on_press(move || playground::open(ed, playground::Source::Local(source)))
                .child(icon(glyph!("player-play"), 14., PURPLE))
                .child(label("Component playground")),
        )
}
fn instance_details(ed: Editor, i: usize) -> View {
    let roots = ed.ids();
    if roots.len() > 1 {
        return structure::multiple(ed, roots);
    }
    let l = ed.get(i);
    let Some(source) = l.source else {
        let ids: Vec<_> = ed
            .children_of(i)
            .into_iter()
            .filter(|&j| ed.get(j).instance)
            .collect();
        if ids.is_empty() {
            return view().h(px(0.));
        }
        let more = signal(false);
        let open = signal(true);
        let count = ids.len();
        return view()
            .px(px(16.))
            .pb(px(8.))
            .border_b_1()
            .border_color(rgb(tone(LINE)))
            .child({
                let (header, caret) = inspector_fold_parts(move || open.get());
                header
                    .test_id("Nested instances")
                    .gap(px(6.))
                    .on_press(move || open.update(|v| *v = !*v))
                    .child(bold("Nested instances").number_of_lines(1).flex_1())
                    .child(
                        text(count.to_string())
                            .text_size(px(11.))
                            .text_color(rgb(tone(MUTED))),
                    )
                    .child(caret)
            })
            .child(dynamic(move || {
                if !open.get() {
                    return view();
                }
                let expanded = more.get();
                let mut rows = view().mx(px(-6.)).children(
                    ids.iter().take(if expanded { count } else { 4 }).map(|&j| {
                        button()
                            .flex_row()
                            .px(px(6.))
                            .gap(px(6.))
                            .h(px(theme::CONTROL))
                            .test_id(&format!("nested-instance-{j}"))
                            .on_press(move || ed.focus(j))
                            .child(icon(glyph!("diamond"), 14., PURPLE))
                            .child(
                                text(ed.get(j).name.clone())
                                    .flex_1()
                                    .text_color(rgb(tone(INK)))
                                    .text_size(px(11.))
                                    .number_of_lines(1),
                            )
                    }),
                );
                if count > 4 {
                    rows = rows.child(
                        list_more(expanded, Some(count - 4), move || more.set(!expanded))
                            .test_id("More nested instances"),
                    );
                }
                rows
            }));
    };
    view()
        .px(px(16.))
        .pt(px(8.))
        .gap(px(6.))
        .child(
            row()
                .gap(px(2.))
                .child(bold("Instance").flex_1())
                .when(l.master_part.is_none(), |v| {
                    v.child(
                        button()
                            .test_id("Select matching instances")
                            .tooltip(tip("Select matching instances"))
                            .w(px(theme::CONTROL))
                            .h(px(theme::CONTROL))
                            .on_press(move || ed.select_similar("Select all instances"))
                            .child(icon(glyph!("squares-selected"), 14., MUTED)),
                    )
                })
                .child(
                    button()
                        .test_id("Go to component")
                        .tooltip(tip("Main component"))
                        .w(px(theme::CONTROL))
                        .h(px(theme::CONTROL))
                        .on_press(move || {
                            ed.switch(ed.get(source).page);
                            ed.focus(source)
                        })
                        .child(icon(glyph!("components"), 15., PURPLE)),
                ),
        )
        .child(structure::properties(ed, i))
        .child(row().gap(px(6.)).children(
            [("Reset overrides", "reset"), ("Detach", "detach")].map(|(title, action)| {
                button()
                    .test_id(title)
                    .tooltip(tip(title))
                    .flex_1()
                    .h(px(theme::CONTROL))
                    .bg(rgb(tone(GRAY)))
                    .on_press(move || run_instance(ed, i, action))
                    .child(label(title).number_of_lines(1))
            }),
        ))
}

#[test]
fn explicit_override_survives_matching_master_and_reload() {
    let mut master = Layer::new("Button", 0);
    let mut instance = master.clone();
    instance.source = Some(0);
    instance.override_fields(|l| {
        l.content = "Save".into();
        l.style.tracking = 2;
    });
    let mut same = master.clone();
    same.content = "Save".into();
    same.style.tracking = 2;
    instance.inherit_changes(&master, &same);
    let mut restored: Layer =
        serde_json::from_slice(&serde_json::to_vec(&instance).unwrap()).unwrap();
    master.content = "New".into();
    master.style.tracking = 4;
    master.style.line_height = 21;
    restored.inherit_changes(&same, &master);
    assert_eq!(restored.content, "Save");
    assert_eq!(restored.style.tracking, 2);
    assert_eq!(restored.style.line_height, 21);
}

#[test]
fn fractional_size_overrides_are_independent_from_placement() {
    let mut base = Layer::new("Size", 0);
    base.w = 84;
    let mut local = base.clone();
    local.source = Some(0);
    local.override_fields(|l| {
        l.set_fraction(0, l.x as f64 + 0.25);
        l.set_fraction(2, 83.875)
    });
    let mut release = base.clone();
    release.set_fraction(2, 83.625);
    release.set_fraction(3, release.h as f64 + 0.375);
    local.inherit_changes(&base, &release);
    assert_eq!(local.exact(0), base.x as f64 + 0.25);
    assert_eq!(local.exact(2), 83.875);
    assert_eq!(local.exact(3), base.h as f64 + 0.375);
}

pub(crate) fn run_instance(ed: Editor, i: usize, action: &str) {
    if let Err(msg) = instance_action(ed, i, action) {
        ed.notify(msg)
    }
}
pub(crate) fn instance_action(ed: Editor, i: usize, action: &str) -> Result<(), &'static str> {
    let instance = ed.get(i);
    let source = instance.source.ok_or("Expected instance")?;
    let parts = ed.linked_parts(i);
    if instance.locked || parts.iter().any(|&(j, _)| ed.get(j).locked) {
        return Err("Locked layer");
    }
    match action {
        "reset" => {
            let base = ed.get(source);
            ed.edit(i, |l| {
                let (x, y, page, target) = (l.x, l.y, l.page, l.target);
                let parent = l.parent;
                let rank = l.style.rank;
                let part = l.master_part;
                let identity = l.archive_id;
                *l = base;
                l.archive_id = identity;
                l.parent = parent;
                l.style.rank = rank;
                l.master_part = part;
                l.x = x;
                l.y = y;
                l.page = page;

                l.target = target;
                l.instance = true;
                l.source = Some(source);
                l.name.push_str(" instance")
            });
            ed.layers.update(|ls| {
                ls[i].overrides.clear();
                let (dx, dy) = (ls[i].x - ls[source].x, ls[i].y - ls[source].y);
                for &(j, src) in &parts {
                    let mut orig = ls[src].clone();
                    orig.archive_id = ls[j].archive_id;
                    orig.overrides.clear();
                    orig.x += dx;
                    orig.y += dy;
                    orig.parent = ls[j].parent;
                    orig.page = ls[j].page;
                    orig.target = ls[j].target;

                    orig.master_part = Some(src);
                    ls[j] = orig
                }
            });
            ed.relayout(None)
        }
        "detach" => {
            if instance.master_part.is_some() {
                return Err("Detach the outer instance first");
            }
            ed.edit(i, |l| {
                l.instance = false;
                l.component = false;
                l.source = None;
                l.overrides.clear();
            });
            ed.layers.update(|ls| {
                for &(j, _) in &parts {
                    ls[j].master_part = None;
                    if ls[j].source.is_none() {
                        ls[j].overrides.clear()
                    }
                }
            })
        }
        "push" => {
            let master = ed.get(source);
            if instance.master_part.is_some()
                || master.locked
                || master.library_link.is_some()
                || master.instance
                || !master.component
            {
                return Err("Select a local component instance");
            }
            let mut pairs = parts;
            pairs.push((i, source));
            let mut changes = Vec::new();
            for &(j, src) in &pairs {
                let local = ed.get(j);
                if local.overrides.is_empty() {
                    continue;
                }
                let old = ed.get(src);
                if old.locked
                    || old.library_link.is_some()
                    || (src != source && !ed.ancestors_match(src, |p, _| p == source))
                {
                    return Err("Cannot change linked or locked master");
                }
                let mut next = old.clone();
                next.override_fields(|v| v.apply_overrides_from(&local));
                changes.push((src, old, next));
            }
            if changes.is_empty() {
                return Err("No overrides to push");
            }
            ed.checkpoint();
            ed.motion.stop();
            ed.layers.update(|ls| {
                for &(j, _) in &pairs {
                    ls[j].overrides.clear();
                }
                for (src, _, next) in &changes {
                    ls[*src] = next.clone()
                }
                propagate_many(ls, changes.iter().map(|(src, before, _)| (*src, before)));
            });
            ed.relayout(None);
        }
        _ => return Err("Invalid component action"),
    }
    Ok(())
}
