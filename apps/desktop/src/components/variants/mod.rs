mod definitions;
use crate::*;
type Values = Vec<(String, String)>;

// Layer names keep the axes editable through ordinary layer rename.
fn parse(name: &str) -> Option<Values> {
    Some(
        fields(name)?
            .into_iter()
            .map(|(k, v)| (k.to_owned(), v.to_owned()))
            .collect(),
    )
}
pub(crate) fn fields(name: &str) -> Option<Vec<(&str, &str)>> {
    let mut fields = vec![];
    for part in name.split(',') {
        let (key, value) = part.split_once('=')?;
        let (key, value) = (key.trim(), value.trim());
        if key.is_empty() || value.is_empty() || fields.iter().any(|(k, _)| *k == key) {
            return None;
        }
        fields.push((key, value));
    }
    Some(fields)
}
pub(crate) fn is_variant_name(name: &str) -> bool {
    fields(name).is_some()
}
pub fn eligible(ed: Editor) -> bool {
    let ids = ed.ids();
    ids.len() > 1
        && !ed
            .get(ids[0])
            .parent
            .is_some_and(|p| default_member(ed, p).is_some())
        && ids.iter().all(|&i| {
            let l = ed.get(i);
            !l.locked
                && !l.instance
                && l.master_part.is_none()
                && default_member(ed, i).is_none()
                && l.component
                && l.parent == ed.get(ids[0]).parent
                && l.kind == ed.get(ids[0]).kind
        })
}
// A single component becomes the first member. Its identity stays intact
// so existing instances still refer to the same master after wrapping.
pub(crate) fn add_from_master(ed: Editor, i: usize) {
    if ed.ids() != [i] {
        return;
    }
    let l = ed.get(i);
    if !l.component
        || l.instance
        || l.locked
        || l.master_part.is_some()
        || l.library_link.is_some()
        || ed.ancestors_match(i, |_, p| p.locked || p.instance)
    {
        return;
    }
    if let Some(member) = default_member(ed, i) {
        batch(|| {
            ed.select(vec![member]);
            definitions::duplicate(ed, i, member);
        });
        return;
    }
    if let Some(root) = l.parent.filter(|&p| default_member(ed, p).is_some()) {
        definitions::duplicate(ed, root, i);
        return;
    }
    if l.w > 49988
        || ed.layers.with(Vec::len) + ed.branch().len() + 1 > micron_document::document::MAX_LAYERS
    {
        ed.notify("Too many layers");
        return;
    }
    batch(|| {
        // duplicate_at owns the undo checkpoint for the whole operation.
        ed.duplicate_at((l.w + 24, 0));
        let Some(copy) = ed.selected.get().filter(|&j| j != i) else {
            return;
        };
        ed.select(vec![i, copy]);
        ed.wrap_variant_copy();
        let Some(set) = ed.selected.get().filter(|&j| j != i && j != copy) else {
            return;
        };
        ed.layers.update(|ls| {
            ls[set].component = true;
            ls[set].name = l.name.clone();
            ls[i].name = "State=Default".into();
            ls[copy].name = "State=Variant 2".into();
        });
        ed.select(vec![copy]);
    });
}
pub fn combine(ed: Editor) {
    if !eligible(ed) {
        return;
    }
    let ids = ed.ids();
    let names = ed
        .layers
        .with(|ls| ids.iter().map(|&i| ls[i].name.clone()).collect::<Vec<_>>());
    let (title, values) = match definitions::infer(&names) {
        Ok(plan) => plan,
        Err(problem) => {
            ed.popup.set(problem);
            return;
        }
    };
    batch(|| {
        ed.wrap_frame(false);
        let Some(root) = ed.selected.get().filter(|id| !ids.contains(id)) else {
            return;
        };
        ed.layers.update(|ls| {
            ls[root].name = title;
            ls[root].component = true;
            for (id, fields) in ids.into_iter().zip(values) {
                ls[id].name = definitions::serialize(&fields);
            }
        });
    });
}
fn combination_problem<'a>(members: impl IntoIterator<Item = &'a Values>) -> Option<&'static str> {
    let mut index = Combinations::default();
    for member in members {
        if let Err(problem) = index.insert(
            member
                .iter()
                .map(|(k, v)| (k.as_str(), v.as_str()))
                .collect(),
        ) {
            return Some(problem);
        }
    }
    None
}
#[derive(Default)]
struct Combinations<'a> {
    axes: Option<Vec<&'a str>>,
    seen: std::collections::HashSet<Vec<(&'a str, &'a str)>>,
}
impl<'a> Combinations<'a> {
    fn insert(&mut self, mut pairs: Vec<(&'a str, &'a str)>) -> Result<(), &'static str> {
        pairs.sort_unstable();
        let names = self
            .axes
            .get_or_insert_with(|| pairs.iter().map(|p| p.0).collect());
        if !names.iter().copied().eq(pairs.iter().map(|p| p.0)) {
            return Err("Inconsistent variant properties");
        }
        if !self.seen.insert(pairs) {
            return Err("Duplicate variant combination");
        }
        Ok(())
    }
}
fn choice(current: &Values, next: &Values, axis: &str) -> Option<String> {
    if current.len() != next.len()
        || current
            .iter()
            .any(|pair| pair.0 != axis && !next.contains(pair))
    {
        return None;
    }
    next.iter().find(|p| p.0 == axis).map(|p| p.1.clone())
}
pub fn swap(ed: Editor, i: usize, source: usize, next: usize) {
    let roots = if ed.contains(i) { ed.ids() } else { vec![i] };
    commit_swaps(ed, roots.into_iter().map(|id| (id, source, next)).collect());
}
pub(crate) fn commit_swaps(ed: Editor, changes: Vec<(usize, usize, usize)>) {
    if changes.iter().all(|&(_, src, next)| src == next)
        || changes.iter().any(|&(id, src, next)| {
            let l = ed.get(id);
            let new = ed.get(next);
            l.locked
                || !l.instance
                || l.source != Some(src)
                || l.master_part.is_some()
                || new.instance
                || !new.component
                || new.master_part.is_some()
                || ed.ancestors_match(id, |k, l| k == next || l.locked)
                || ed.ancestors_match(next, |k, _| k == id)
        })
    {
        return;
    }
    ed.checkpoint();
    ed.layers.update(|ls| {
        let mut masters = std::collections::HashMap::new();
        for (id, src, next) in changes {
            if src == next {
                continue;
            }
            let (old, new) = masters
                .entry((src, next))
                .or_insert_with(|| (ls[src].clone(), ls[next].clone()));
            let instance = &mut ls[id];
            instance.inherit_changes(old, new);
            if instance.name == format!("{} instance", old.name) {
                instance.name = format!("{} instance", new.name);
            }
            instance.source = Some(next);
        }
    });
    ed.relayout(None);
}

// Intersect choices across selected sources. Never silently reset another axis
// when a component set lacks a particular combination.
#[derive(Clone)]
struct TargetGroup {
    sources: std::sync::Arc<[usize]>,
    next: usize,
}
fn axis_targets(
    members: &[(usize, Values)],
    sources: &std::collections::HashSet<usize>,
    key: &str,
) -> std::collections::HashMap<String, Vec<TargetGroup>> {
    let mut groups = std::collections::HashMap::new();
    for (j, fields) in members {
        let mut signature: Vec<_> = fields.iter().filter(|(k, _)| k != key).collect();
        signature.sort_unstable();
        let Some((_, v)) = fields.iter().find(|(k, _)| k == key) else {
            continue;
        };
        groups
            .entry(signature)
            .or_insert_with(Vec::new)
            .push((*j, v));
    }
    let mut result = std::collections::HashMap::new();
    // Share the selected IDs among options with identical remaining properties.
    // A large single-axis set must not allocate a source × option table.
    let mut count = 0;
    for group in groups.values() {
        let selected: std::sync::Arc<[usize]> = group
            .iter()
            .filter_map(|(j, _)| sources.contains(j).then_some(*j))
            .collect();
        if selected.is_empty() {
            continue;
        }
        count += 1;
        for &(next, value) in group {
            result
                .entry(value.clone())
                .or_insert_with(Vec::new)
                .push(TargetGroup {
                    sources: selected.clone(),
                    next,
                });
        }
    }
    result.retain(|_, groups| groups.len() == count);
    result
}
fn apply_axis(ed: Editor, groups: &[TargetGroup]) {
    let targets: std::collections::HashMap<_, _> = groups
        .iter()
        .flat_map(|g| g.sources.iter().map(move |&src| (src, g.next)))
        .collect();
    let changes: Option<Vec<_>> = ed
        .ids()
        .into_iter()
        .map(|id| {
            let src = ed.get(id).source?;
            Some((id, src, *targets.get(&src)?))
        })
        .collect();
    if let Some(changes) = changes {
        commit_swaps(ed, changes)
    }
}
// Share one ordered membership index between canvas outlines and instance creation.
// Looking up every root separately would scan and clone the page per component.
pub(crate) fn variant_groups(layers: &[Layer], order: &[usize]) -> Vec<(usize, Vec<usize>)> {
    let mut groups = std::collections::HashMap::<usize, Vec<usize>>::new();
    for &i in order {
        if let Some(parent) = layers.get(i).and_then(|l| l.parent)
            && layers
                .get(parent)
                .is_some_and(|l| l.component && l.kind == 1)
        {
            groups.entry(parent).or_default().push(i);
        }
    }
    groups
        .into_iter()
        .filter_map(|(root, children)| {
            if children.len() < 2 {
                return None;
            }
            let first = children[0];
            // Borrow names for the canvas index; only the editable panel needs owned strings.
            let mut index = Combinations::default();
            index.seen.reserve(children.len());
            for &i in &children {
                let l = &layers[i];
                if !l.component || l.instance || l.kind != layers[first].kind {
                    return None;
                }
                index.insert(fields(&l.name)?).ok()?;
            }
            Some((root, children))
        })
        .collect()
}

#[cfg(test)]
fn set_defaults(layers: &[Layer], order: &[usize]) -> std::collections::HashMap<usize, usize> {
    defaults_for_groups(layers, &variant_groups(layers, order))
}

// Translation can change the top-left member without changing the variant matrix.
pub(crate) fn defaults_for_groups(
    layers: &[Layer],
    groups: &[(usize, Vec<usize>)],
) -> std::collections::HashMap<usize, usize> {
    groups
        .iter()
        .filter_map(|(root, children)| {
            // Insertion and asset thumbnails follow the top-left member, not z-order.
            let first = *children.iter().min_by(|&&a, &&b| {
                layers[a]
                    .exact(1)
                    .total_cmp(&layers[b].exact(1))
                    .then_with(|| layers[a].exact(0).total_cmp(&layers[b].exact(0)))
            })?;
            Some((*root, first))
        })
        .collect()
}

pub fn default_member(ed: Editor, i: usize) -> Option<usize> {
    ed.set_defaults.with(|sets| sets.get(&i).copied())
}

#[test]
fn set_outlines_follow_valid_variant_membership_and_order() {
    let mut root = Layer::new("Button / Save", 0);
    root.component = true;
    root.kind = 1;
    let mut a = root.clone();
    a.parent = Some(0);
    a.name = "Size=Mobile,Language=ZH,State=Disabled".into();
    let mut b = a.clone();
    b.name = "Size=Short,Language=EN,State=Disabled".into();
    let mut layers = [root, a, b];
    let order = [0, 2, 1];
    assert_eq!(set_defaults(&layers, &order).get(&0), Some(&2));
    let cached = variant_groups(&layers, &order);
    layers[2].x += 100;
    assert_eq!(defaults_for_groups(&layers, &cached).get(&0), Some(&1));
    assert_eq!(set_defaults(&layers, &order).get(&0), Some(&1));
    layers[2].instance = true;
    assert!(set_defaults(&layers, &order).is_empty());
    layers[2] = layers[1].clone();
    assert!(set_defaults(&layers, &order).is_empty());
}

fn boolean(value: &str) -> Option<bool> {
    match value.to_ascii_lowercase().as_str() {
        "true" | "yes" | "on" => Some(true),
        "false" | "no" | "off" => Some(false),
        _ => None,
    }
}
pub fn panel(ed: Editor, i: usize) -> View {
    let l = ed.get(i);
    let source = l.source.unwrap_or(i);
    let master = ed.get(source);
    let own = parse(&master.name);
    let root = if own.is_some() {
        master.parent.unwrap_or(source)
    } else {
        source
    };
    let empty = || view().h(px(0.));
    if !ed.get(root).component || ed.get(root).kind != 1 {
        return empty();
    }
    let mut members = vec![];

    ed.layers.with(|ls| {
        for j in ed.order.get() {
            let child = &ls[j];

            if child.parent == Some(root)
                && child.component
                && !child.instance
                && let Some(values) = parse(&child.name)
            {
                members.push((j, values))
            }
        }
    });
    if members.len() < 2
        || members
            .iter()
            .any(|(j, _)| ed.get(*j).kind != ed.get(members[0].0).kind)
    {
        return empty();
    }
    if let Some(problem) = combination_problem(members.iter().map(|(_, fields)| fields)) {
        return view()
            .px(px(16.))
            .pb(px(10.))
            .child(label(problem).text_color(rgb(0xe04842)));
    }
    let active = if root == source { None } else { own };
    let Some(default) = default_member(ed, root) else {
        return empty();
    };
    let Some((_, axes)) = members.iter().find(|(id, _)| *id == default) else {
        return empty();
    };
    let sources: std::collections::HashSet<_> = ed
        .ids()
        .into_iter()
        .filter_map(|id| ed.get(id).source)
        .collect();
    if ed.others.with(|ids| !ids.is_empty())
        && (!l.instance
            || ed.ids().iter().any(|&j| {
                ed.get(j)
                    .source
                    .is_none_or(|src| ed.get(src).parent != Some(root))
            }))
    {
        return empty();
    }
    let expanded = signal(None::<usize>);
    let mut body = view().gap(px(6.)).pb(px(8.));
    let editable = !l.instance
        && !l.locked
        && !ed.get(root).locked
        && !ed.ancestors_match(root, |_, p| p.locked);
    if editable && source == root {
        body = body.child(definitions::add(ed, root));
    } else {
        body = body.child(
            row()
                .h(px(26.))
                .child(bold("Current variant").text_color(rgb(tone(MUTED)))),
        );
    }
    if editable && source != root && l.master_part.is_none() {
        body = body.child(
            button()
                .test_id("Add variant")
                .tooltip(tip("Add variant"))
                .h(px(26.))
                .bg(rgb(tone(GRAY)))
                .on_press(move || definitions::duplicate(ed, root, i))
                .child(
                    row()
                        .gap(px(6.))
                        .child(icon(glyph!("plus"), 14., PURPLE))
                        .child(label("Add variant").text_color(rgb(PURPLE))),
                ),
        );
    }
    for (k, (key, val)) in axes.iter().enumerate() {
        let val = active
            .as_ref()
            .and_then(|pairs| pairs.iter().find(|(name, _)| name == key))
            .map_or(val, |p| &p.1);
        let mut options = vec![];
        let mut seen = std::collections::HashSet::new();
        for (j, fields) in members
            .iter()
            .filter(|(id, _)| *id == default)
            .chain(members.iter().filter(|(id, _)| *id != default))
        {
            let value = if let Some(current) = &active {
                choice(current, fields, key)
            } else {
                fields.iter().find(|p| p.0 == *key).map(|p| p.1.clone())
            };
            if let Some(value) = value
                && seen.insert(value.clone())
            {
                options.push((*j, value))
            }
        }
        let mixed = sources.len() > 1
            && members.iter().any(|(j, fields)| {
                sources.contains(j) && fields.iter().any(|(name, v)| name == key && v != val)
            });
        let targets = if sources.len() > 1 {
            axis_targets(&members, &sources, key)
        } else {
            std::collections::HashMap::new()
        };
        if sources.len() > 1 {
            options.retain(|(_, v)| targets.contains_key(v));
        }
        let summary = if mixed {
            tr("Mixed").to_owned()
        } else if active.is_some() {
            val.clone()
        } else {
            options
                .iter()
                .map(|(_, v)| v.as_str())
                .collect::<Vec<_>>()
                .join(", ")
        };
        let instance = l.instance;
        let axis = text(key.clone())
            .number_of_lines(1)
            .text_size(px(11.))
            .text_color(rgb(tone(MUTED)))
            .w(px(86.));
        if l.instance
            && sources.len() == 1
            && options.len() == 2
            && let Some(on) = boolean(val)
            && let Some(&(next, _)) = options.iter().find(|(_, v)| boolean(v) == Some(!on))
        {
            body = body.child(
                row()
                    .test_id(&format!("variant-{key}"))
                    .on_press(move || swap(ed, i, source, next))
                    .h(px(26.))
                    .child(axis)
                    .child(spacer())
                    .child(
                        row()
                            .w(px(26.))
                            .h(px(16.))
                            .rounded(px(8.))
                            .px(px(2.))
                            .bg(rgb(if on { PURPLE } else { tone(MUTED) }))
                            .when(on, |v| v.child(spacer()))
                            .child(
                                view()
                                    .w(px(12.))
                                    .h(px(12.))
                                    .rounded(px(6.))
                                    .bg(rgb(0xffffff)),
                            ),
                    ),
            );
            continue;
        }
        let value = outline()
            .h(px(24.))
            .px(px(8.))
            .flex_1()
            .test_id(&format!("variant-{key}"))
            .on_press(move || expanded.set((expanded.get() != Some(k)).then_some(k)))
            .child(
                text(summary)
                    .number_of_lines(1)
                    .flex_1()
                    .text_size(px(11.))
                    .text_color(rgb(tone(INK))),
            )
            .child(down());
        body = body.child(row().gap(px(6.)).child(axis).child(value));
        let field = key.clone();
        let current = val.clone();
        body = body.child(when(
            move || expanded.get() == Some(k),
            move || {
                let mut menu = view()
                    .gap(px(4.))
                    .p(px(4.))
                    .rounded(px(6.))
                    .border_1()
                    .border_color(rgb(tone(LINE)));
                if editable {
                    menu = menu.child(definitions::controls(
                        ed,
                        root,
                        source,
                        field.clone(),
                        current.clone(),
                    ));
                }
                let targets = &targets;
                menu.children(options.clone().into_iter().map(|(j, value)| {
                    let batch = targets.get(&value).cloned();
                    let checked = !mixed && (j == source || source == root && j == default);
                    row()
                        .gap(px(6.))
                        .px(px(6.))
                        .h(px(26.))
                        .rounded(px(4.))
                        .hover(|s| s.bg(rgb(tone(GRAY))))
                        .test_id(&format!("variant-option-{k}-{j}"))
                        .on_press(move || {
                            expanded.set(None);
                            if let Some(map) = &batch {
                                apply_axis(ed, map)
                            } else if instance && source != root {
                                swap(ed, i, source, j)
                            } else {
                                ed.switch(ed.get(j).page);
                                ed.focus(j)
                            }
                        })
                        .child(icon(glyph!("check"), 13., PURPLE).opacity(if checked {
                            1.
                        } else {
                            0.
                        }))
                        .child(
                            text(value)
                                .flex_1()
                                .number_of_lines(1)
                                .text_size(px(11.))
                                .text_color(rgb(tone(if checked { PURPLE } else { INK }))),
                        )
                }))
            },
        ));
    }
    body
}
#[test]
fn variants_match_only_the_requested_axis() {
    let src = parse("Icon=Cut, Theme=Light, State=Default").unwrap();
    let dst = parse("Theme=Dark, Icon=Cut, State=Default").unwrap();
    assert_eq!(choice(&src, &dst, "Theme").as_deref(), Some("Dark"));
    assert!(choice(&src, &dst, "State").is_none());
    assert!(parse("Theme=Dark, Theme=Light").is_none());
    assert_eq!(combination_problem([&src, &dst]), None);
    assert_eq!(
        combination_problem([&src, &parse("State=Default,Theme=Light,Icon=Cut").unwrap()]),
        Some("Duplicate variant combination")
    );
    assert_eq!(
        combination_problem([&src, &parse("Theme=Dark").unwrap()]),
        Some("Inconsistent variant properties")
    );
}

#[test]
fn mixed_selection_preserves_unedited_axes_and_rejects_partial_changes() {
    let members = [
        "Size=S,State=Off",
        "Size=L,State=Off",
        "State=On,Size=S",
        "Size=L,State=On",
        "Size=S,State=Busy",
    ]
    .into_iter()
    .enumerate()
    .map(|(j, name)| (j, parse(name).unwrap()))
    .collect::<Vec<_>>();
    let targets = axis_targets(&members, &[0, 3].into(), "State");
    assert!(
        targets["On"]
            .iter()
            .any(|g| g.sources.contains(&0) && g.next == 2)
    );
    assert!(
        targets["On"]
            .iter()
            .any(|g| g.sources.contains(&3) && g.next == 3)
    );
    assert!(!targets.contains_key("Busy"));
}

#[test]
#[ignore = "manual component set benchmark"]
fn variant_matrix_timing() {
    let mut root = Layer::new("Product", 0);
    root.kind = 1;
    root.component = true;
    let mut ls = vec![root; 4097];
    for (i, l) in ls.iter_mut().skip(1).enumerate() {
        l.parent = Some(0);
        l.name = format!(
            "Color={},Size={},Locale={},State={}",
            i % 8,
            i / 8 % 8,
            i / 64 % 8,
            i / 512
        );
    }
    let order: Vec<_> = (0..ls.len()).collect();
    let t = std::time::Instant::now();
    for _ in 0..10 {
        assert_eq!(set_defaults(&ls, &order).len(), 1);
    }
    eprintln!("variant matrix x10 {:?}", t.elapsed());
}
