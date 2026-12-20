mod collections;
pub use crate::document::Variable;
use crate::*;
use collections::active;
pub use collections::sidebar;
mod table;
use crate::document::resolve;
pub use table::table;
mod modes;
pub(crate) use modes::activate;
use modes::{modes_bar, selection_modes, theme_action};

const GROUPS: [&str; 12] = [
    "All",
    "Radius",
    "Stroke",
    "Space",
    "Height",
    "Weight",
    "Font Size",
    "Line Height",
    "Dark",
    "Light",
    "Duration",
    "Easing",
];
#[cfg(test)]
pub fn defaults() -> Vec<Variable> {
    ["4", "2", "0"]
        .into_iter()
        .enumerate()
        .map(|(id, value)| Variable {
            formula: None,
            collection: "Collection 1".into(),
            id: id as u64,
            group: "Radius".into(),
            name: ["Control", "Small", "None"][id].into(),
            value: value.into(),
            alias: None,
            modes: None,
        })
        .collect()
}
#[derive(Clone, Copy, PartialEq)]
enum Filter {
    All,
    Colors,
    Numbers,
}
impl Filter {
    fn accepts(self, color: bool) -> bool {
        self == Self::All || (self == Self::Colors) == color
    }
}

// Preserve the standard property order, then show imported groups in document order.
fn groups(vars: &[Variable], collection: &str) -> Vec<(String, usize)> {
    let mut counts = std::collections::HashMap::new();
    let mut names: Vec<_> = GROUPS[1..].to_vec();
    for v in vars.iter().filter(|v| v.collection == collection) {
        let count = counts.entry(v.group.as_str()).or_insert(0);
        if *count == 0 && !GROUPS[1..].contains(&v.group.as_str()) {
            names.push(&v.group);
        }
        *count += 1;
    }
    names
        .into_iter()
        .filter_map(|g| counts.get(g).map(|n| (g.to_owned(), *n)))
        .collect()
}

#[test]
fn imported_groups_keep_document_order_and_full_counts() {
    let mut vars = defaults();
    for (v, g) in vars.iter_mut().zip(["Spacing", "Brand", "Spacing"]) {
        v.group = g.into();
    }
    assert!(groups(&[], "Collection 1").is_empty());
    let entries = groups(&vars, "Collection 1");
    assert_eq!(&entries[..], &[("Spacing".into(), 2), ("Brand".into(), 1)]);
}

pub(crate) fn save_page_color(ed: Editor) {
    let color = format!("{:06X}", ed.background().color);
    batch(|| {
        ed.var_group.set(None);
        add(ed, Filter::Colors, Some(&color));
        ed.tab.set(4);
    });
}

fn add(ed: Editor, filter: Filter, color: Option<&str>) {
    insert(ed, filter, color, None)
}

pub(crate) fn save_swatch(ed: Editor, name: &str, color: u32) -> bool {
    let name = name.trim();
    if name.is_empty()
        || name.len() > 128
        || ed
            .vars
            .with(|vs| vs.iter().any(|v| v.group == "Light" && v.name == name))
    {
        return false;
    }
    insert(
        ed,
        Filter::Colors,
        Some(&format!("{color:06X}")),
        Some(name),
    );
    true
}

fn insert(ed: Editor, filter: Filter, color: Option<&str>, custom: Option<&str>) {
    let collection = active(ed).unwrap_or_else(document::default_collection);
    let selected = if custom.is_some() {
        None
    } else {
        ed.var_group.get()
    };
    let group = selected
        .as_deref()
        .filter(|g| GROUPS[1..].contains(g))
        .filter(|g| filter.accepts(matches!(*g, "Dark" | "Light")))
        .unwrap_or(if filter == Filter::Colors {
            "Light"
        } else {
            "Radius"
        });
    if selected.is_some() {
        ed.var_group.set(Some(group.to_owned()));
    }
    ed.checkpoint();
    if !ed.collections.with(|names| names.contains(&collection)) {
        ed.collections
            .update(|names| names.push(collection.clone()));
    }
    let reserved = |l: &Layer| {
        let rule = l.interaction.as_ref()?;
        rule.condition
            .iter()
            .chain(&rule.actions)
            .chain(&rule.else_actions)
            .map(|(id, expr)| (*id).max(prototype::reference(expr).unwrap_or_default()))
            .chain(
                rule.clauses
                    .iter()
                    .map(|(_, id, expr)| (*id).max(prototype::reference(expr).unwrap_or_default())),
            )
            .max()
    };
    let last = ed
        .layers
        .with(|ls| ls.iter().filter_map(reserved).max())
        .max(
            ed.clipboard
                .with(|ls| ls.iter().filter_map(|(_, l)| reserved(l)).max()),
        );
    ed.vars.update(|vs| {
        let mut n = vs.len() + 1;
        let mut name = format!("Variable {n}");
        while vs.iter().any(|v| v.group == group && v.name == name) {
            n += 1;
            name = format!("Variable {n}");
        }
        let initial = if group == "Easing" {
            "ease"
        } else if matches!(group, "Dark" | "Light") {
            color.unwrap_or("FFFFFF")
        } else {
            "0"
        };
        let mut modes = vs.first().and_then(|v| v.modes.clone());
        if let Some(m) = &mut modes {
            for item in m.other.values_mut() {
                *item = (initial.into(), None)
            }
        }
        vs.insert(
            0,
            Variable {
                formula: None,
                collection,
                modes,
                alias: None,
                id: vs
                    .iter()
                    .map(|v| v.id)
                    .max()
                    .max(last)
                    .unwrap_or(0)
                    .saturating_add(1),
                group: group.into(),
                name: custom.map_or(name, str::to_owned),
                value: initial.into(),
            },
        )
    })
}
pub(crate) fn inherited_mode<'a>(
    layers: &'a [Layer],
    pages: &'a [document::Background],
    mut i: usize,
) -> Option<&'a str> {
    // Transactions can reach this path before parent validation.
    for _ in 0..129 {
        let layer = layers.get(i)?;
        if let Some(name) = layer.variable_mode.as_deref() {
            return Some(name);
        }
        let Some(parent) = layer.parent else {
            return pages.get(layer.page)?.variable_mode.as_deref();
        };
        i = parent;
    }
    None
}

pub(crate) fn selection_modes_by_id(
    ed: Editor,
    ids: &[usize],
) -> std::collections::HashMap<usize, String> {
    ed.layers.with(|ls| {
        ids.iter()
            .filter_map(|&i| {
                ed.backgrounds
                    .with(|pages| inherited_mode(ls, pages, i).map(|name| (i, name.to_owned())))
            })
            .collect()
    })
}

pub(crate) trait VariableBinding {
    fn write(&self, l: &mut Layer, mode: Option<&str>);
}
impl VariableBinding for Variable {
    fn write(&self, l: &mut Layer, mode: Option<&str>) {
        let value = self.value_in_mode(mode);
        let n = value.parse::<i32>().unwrap_or_default().clamp(0, 10000);
        match self.property() {
            "Fill" => {
                if let Ok(c) = u32::from_str_radix(value, 16) {
                    l.fill = c;
                    l.filled = true
                }
            }
            "Radius" => {
                l.radius = n;
                l.style.corners = None
            }
            "Line Height" => l.style.line_height = n,
            "Height" => {
                l.h = n.max(1);
                l.style.subpixels[3] = (l.h, 0)
            }
            "Weight" => l.set_weight(n),
            "Font Size" => l.font_size = n.clamp(1, 512),
            "Stroke" => {
                l.stroke = n > 0;
                if n > 0 {
                    l.style.weight = n.min(200)
                }
            }
            "Space" => l.gap = n,
            _ => (),
        }
    }
}
// Re-evaluate after parenting and instance reconciliation, before layout uses
// bound sizes. No per-layer variable table or mode switch is needed.
pub(crate) fn scoped_values(
    layers: &mut [Layer],
    vars: &[Variable],
    pages: &[document::Background],
) {
    let Some(modes) = vars.first().and_then(|v| v.modes.as_ref()) else {
        return;
    };
    let mut lookup = None;
    for i in 0..layers.len() {
        if layers[i].bindings.is_empty() {
            continue;
        }
        let values = lookup.get_or_insert_with(|| {
            vars.iter()
                .map(|v| (v.id, v))
                .collect::<std::collections::HashMap<_, _>>()
        });
        let mode = inherited_mode(layers, pages, i)
            .and_then(|name| modes.other.get_key_value(name))
            .map(|(name, _)| name.as_str());
        let layer = &mut layers[i];
        let bindings = std::mem::take(&mut layer.bindings);
        for (field, id) in &bindings {
            if let Some(v) = values.get(id)
                && v.property() == field
            {
                v.write(layer, mode)
            }
        }
        layer.bindings = bindings;
    }
}
pub(crate) fn apply_suggestion(ed: Editor, id: u64, property: &str) {
    let Some(v) = ed
        .vars
        .get()
        .into_iter()
        .find(|v| v.id == id && v.property() == property)
    else {
        return;
    };
    ed.popup.set("");
    let tab = ed.tab.get();
    apply(ed, &v);
    ed.tab.set(tab);
}
fn apply(ed: Editor, v: &Variable) {
    if ed.ids().is_empty() {
        ed.notify("Select a layer first");
        return;
    }
    let mut ids = ed.movable_selection();
    if ids.is_empty() {
        return;
    }
    if matches!(v.property(), "Weight" | "Line Height" | "Font Size") {
        ids.retain(|&i| ed.get(i).kind == 4);
    }
    if ids.is_empty() {
        ed.notify("Select a text layer");
        return;
    }
    // Keep existing layout direction, wrapping, grid tracks and child order.
    if v.property() == "Space" && ids.iter().any(|&i| !ed.get(i).style.container) {
        if ids.len() != ed.ids().len() {
            return;
        }
        ed.layout(
            2,
            v.value.parse::<i32>().unwrap_or_default().clamp(0, 10000),
        );
        ids = ed.movable_selection();
        if ids.len() != 1 || !ed.get(ids[0]).style.container {
            return;
        }
    } else {
        ed.checkpoint();
    }
    let modes = selection_modes_by_id(ed, &ids);
    ed.modify_indexed(ids, |i, l| {
        if matches!(v.property(), "Duration" | "Easing") {
            let r = l.interaction.get_or_insert_with(Default::default);
            r.smart_ms.get_or_insert(300);
        }
        if v.property() == "Space" {
            l.style.distribute = false;
        }
        if v.property() == "Fill" {
            l.style.gradient = 0;
            l.style.bitmap = None;
            l.style.clear_stops();
        }
        v.write(l, modes.get(&i).map(String::as_str));
        l.bindings.insert(v.property().into(), v.id);
    });
    ed.tab.set(0)
}
// Resolve the whole alias chain before touching layers. One edit should cause
// at most one layout pass, even when hundreds of tokens share a source.
fn propagate(ed: Editor, old: &[Variable], vars: Vec<Variable>) {
    let changed: std::collections::HashMap<_, _> = old
        .iter()
        .zip(&vars)
        .filter(|(a, b)| a.value != b.value || a.modes != b.modes)
        .map(|(_, v)| (v.id, v))
        .collect();
    let mut affected = false;
    if !changed.is_empty() {
        ed.layers.update(|ls| {
            for i in 0..ls.len() {
                if ls[i].bindings.is_empty() {
                    continue;
                }
                let mode = ed
                    .backgrounds
                    .with(|pages| inherited_mode(ls, pages, i).map(str::to_owned));
                let l = &mut ls[i];
                let updates: Vec<_> = l
                    .bindings
                    .iter()
                    .filter_map(|(field, id)| {
                        changed.get(id).filter(|v| v.property() == field).copied()
                    })
                    .collect();
                for v in updates {
                    v.write(l, mode.as_deref());
                    affected = true;
                }
            }
        });
    }
    ed.vars.set(vars);
    if affected {
        ed.relayout(None);
    }
}

pub(crate) fn detach_changes(l: &mut Layer, before: &Layer) {
    let weight = l.weight();
    let height = l.exact(3);
    if l.bindings.is_empty() {
        return;
    }
    let l = &mut **l;
    l.bindings.retain(|key, id| {
        before.bindings.get(key) != Some(id)
            || match key.as_str() {
                "Fill" => {
                    before.fill == l.fill
                        && before.filled == l.filled
                        && before.style.gradient == l.style.gradient
                        && before.style.bitmap == l.style.bitmap
                }
                "Radius" => before.radius == l.radius && before.style.corners == l.style.corners,
                "Height" => before.exact(3) == height,
                "Weight" => before.weight() == weight,
                "Font Size" => before.font_size == l.font_size,
                "Stroke" => (before.stroke, before.style.weight) == (l.stroke, l.style.weight),
                "Line Height" => before.style.line_height == l.style.line_height,
                "Duration" | "Easing" => {
                    l.interaction.as_ref().and_then(|r| r.smart_ms)
                        == before.interaction.as_ref().and_then(|r| r.smart_ms)
                }
                "Space" => before.gap == l.gap && !l.style.distribute,
                _ => false,
            }
    })
}
// Direct edits override only the corresponding bound property.
pub(crate) trait LayerBindings {
    fn override_fields(&mut self, change: impl FnOnce(&mut Layer)) {
        self.override_with_runs(None, change);
    }
    fn override_with_runs(
        &mut self,
        runs: Option<Vec<document::Run>>,
        change: impl FnOnce(&mut Layer),
    );
}
impl LayerBindings for Layer {
    fn override_with_runs(
        &mut self,
        runs: Option<Vec<document::Run>>,
        change: impl FnOnce(&mut Layer),
    ) {
        let old = (!self.bindings.is_empty()
            || self.source.is_some()
            || self.master_part.is_some()
            || self.library_link.is_some())
        .then(|| self.clone());
        let previous_content =
            (runs.is_none() && !self.style.runs.is_empty()).then(|| self.content.clone());
        // A free path edit breaks the parametric relationship. Never regenerate
        // an edited outline from stale polygon or arc settings.
        let primitive = (self.style.radial.is_some() || self.style.arc.is_some()).then(|| {
            (
                self.style.radial,
                self.style.arc,
                self.radius,
                self.points.clone(),
                self.style.curves.clone(),
            )
        });
        change(self);
        if let Some((radial, arc, radius, points, curves)) = primitive
            && (radial, arc, radius) == (self.style.radial, self.style.arc, self.radius)
            && (points != self.points || curves != self.style.curves)
        {
            self.style.radial = None;
            self.style.arc = None;
            self.kind = 3;
            self.radius = 0;
        }
        if let Some(runs) = runs {
            self.style.runs = runs;
        } else if let Some(previous_content) = previous_content {
            let data = &mut **self;
            advanced::adjust_runs(&mut data.style.runs, &previous_content, &data.content)
        }
        if let Some(old) = &old {
            detach_changes(self, old)
        }
        if let Some(old) = &old
            && (self.source.is_some() || self.master_part.is_some() || self.library_link.is_some())
        {
            self.record_changes(old)
        }
    }
}
pub(crate) trait VariableSwatch {
    fn swatch(&self) -> Option<u32>;
}
impl VariableSwatch for Variable {
    fn swatch(&self) -> Option<u32> {
        if self.property() == "Fill" {
            u32::from_str_radix(&self.value, 16).ok()
        } else {
            None
        }
    }
}

#[cfg(test)]
mod layer_tokens;
