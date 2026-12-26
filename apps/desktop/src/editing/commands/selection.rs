use super::*;
use std::collections::{HashMap, HashSet};

fn same_font(l: &Layer, r: &Layer) -> bool {
    l.kind == 4
        && r.kind == 4
        && fonts::same_family(l.font_name(), r.font_name())
        && l.weight() == r.weight()
        && l.style.typography.axes == r.style.typography.axes
}

fn same_text(l: &Layer, r: &Layer) -> bool {
    same_font(l, r)
        && l.style.typography == r.style.typography
        && l.font_size == r.font_size
        && l.style.line_height == r.style.line_height
        && l.style.tracking == r.style.tracking
        && l.style.paragraph == r.style.paragraph
        && l.style.decoration == r.style.decoration
        && l.style.text_align == r.style.text_align
        && l.style.max_lines == r.style.max_lines
        && l.style.runs == r.style.runs
}

fn same_paints(l: &Layer, r: &Layer, kind: usize) -> bool {
    l.style.paints.iter().filter(|p| p.kind == kind).eq(r
        .style
        .paints
        .iter()
        .filter(|p| p.kind == kind))
}

// Older documents may store explicit 100% values for every stop.
fn same_stop_alpha(a: &[u8], b: &[u8]) -> bool {
    a == b || (a.is_empty() || b.is_empty()) && a.iter().chain(b).all(|&v| v == 100)
}

fn same_fill(l: &Layer, r: &Layer) -> bool {
    let (a, b) = (&l.style, &r.style);
    l.filled == r.filled
        && same_paints(l, r, 0)
        && (!l.filled
            || (l.fill == r.fill
                && a.alpha == b.alpha
                && a.gradient == b.gradient
                && (a.gradient == 0
                    || (a.stops == b.stops
                        && same_stop_alpha(&a.stop_alpha, &b.stop_alpha)
                        && a.end_color == b.end_color
                        && a.gradient_space == b.gradient_space
                        && a.gradient_angle.rem_euclid(360) == b.gradient_angle.rem_euclid(360)))
                && a.bitmap == b.bitmap
                && (a.bitmap.is_none()
                    || (a.image_mode == b.image_mode
                        && a.crop_position == b.crop_position
                        && a.crop_zoom == b.crop_zoom))))
}

// Match the active source used by Style::width_at. Switching presets retains
// custom samples so the user can switch back without losing the curve.
fn same_width_profile(l: &Layer, r: &Layer) -> bool {
    let (a, b) = (&l.style, &r.style);
    if a.width_profile != b.width_profile {
        return false;
    }
    let reversed = a.width_reversed != b.width_reversed;
    match a.width_profile {
        1..=3 => !reversed,
        6 if a.width_points.is_empty() && b.width_points.is_empty() => {
            if reversed {
                a.width_samples.iter().eq(b.width_samples.iter().rev())
            } else {
                a.width_samples == b.width_samples
            }
        }
        6 if reversed => a.width_points.iter().map(|(&k, &v)| (k, v)).eq(b
            .width_points
            .iter()
            .rev()
            .map(|(&k, &v)| (10000 - k, v))),
        6 => a.width_points == b.width_points,
        _ => true,
    }
}

fn same_stroke(l: &Layer, r: &Layer) -> bool {
    let (a, b) = (&l.style, &r.style);
    l.stroke == r.stroke
        && same_paints(l, r, 1)
        && (!l.stroke
            || (a.stroke_color == b.stroke_color
                && a.stroke_alpha == b.stroke_alpha
                && a.stroke_width() == b.stroke_width()
                && a.stroke_position == b.stroke_position
                && a.cap == b.cap
                && a.endpoints.unwrap_or([0; 2]) == b.endpoints.unwrap_or([0; 2])
                && a.stroke_join == b.stroke_join
                && a.stroke_dash == b.stroke_dash
                && (a.stroke_join != 1
                    || a.miter_angle.unwrap_or(2896) == b.miter_angle.unwrap_or(2896))
                && a.stroke_side == b.stroke_side
                && same_width_profile(l, r)
                && a.trim_start == b.trim_start
                && a.trim_end == b.trim_end))
}
fn same_effect(l: &Layer, r: &Layer) -> bool {
    l.shadow == r.shadow
        && same_paints(l, r, 2)
        && (!l.shadow
            || (l.style.effect_at(0) == r.style.effect_at(0)
                && l.style.extra_effects == r.style.extra_effects))
}
fn matches_property(l: &Layer, r: &Layer, command: &str) -> bool {
    match command {
        "Select all with same fill" => same_fill(l, r),
        "Select all with same stroke" => same_stroke(l, r),
        "Select all with same effect" => same_effect(l, r),
        "Select all with same font" => same_font(l, r),
        "Select all with same text properties" => same_text(l, r),
        "Select all with same properties" => {
            same_fill(l, r)
                && same_stroke(l, r)
                && same_effect(l, r)
                && l.opacity == r.opacity
                && l.style.blend == r.style.blend
                && l.radius == r.radius
                && l.style.corners == r.style.corners
                && l.style.corner_smoothing == r.style.corner_smoothing
                && ((l.kind != 4 && r.kind != 4) || same_text(l, r))
        }
        _ => false,
    }
}

fn eligible(ls: &[Layer], mut i: usize) -> bool {
    loop {
        let l = &ls[i];
        if l.locked || !l.visible {
            return false;
        }
        let Some(p) = l.parent else { return true };
        i = p;
    }
}

fn implicit_text(l: &Layer) -> bool {
    l.kind == 4
        && (l.name == l.content
            || l.name == "Text"
            || l.name
                .strip_prefix("Text ")
                .is_some_and(|s| s.parse::<usize>().is_ok()))
}

fn same_name(l: &Layer, r: &Layer) -> bool {
    if implicit_text(l) && implicit_text(r) {
        same_text(l, r)
    } else {
        l.name == r.name
            || (l.component
                && r.component
                && variants::is_variant_name(&l.name)
                && variants::is_variant_name(&r.name))
    }
}

// Walk corresponding branches, ignoring the top frame name. Keep hidden siblings
// in the index so hiding a duplicate never redirects edits to its neighbour.
fn matching(ls: &[Layer], page: &[usize], seed: usize) -> Vec<usize> {
    let mut path = vec![];
    let mut root = seed;
    while let Some(p) = ls[root].parent {
        if ls[p].kind == 5 {
            break;
        }
        path.push(root);
        root = p;
    }
    if path.is_empty() {
        return vec![seed];
    }
    path.reverse();
    let mut children: HashMap<Option<usize>, Vec<usize>> = HashMap::new();
    for &i in page.iter().rev() {
        children.entry(ls[i].parent).or_default().push(i)
    }
    let mut found = vec![seed];
    let Some(roots) = children.get(&ls[root].parent) else {
        return found;
    };
    let ordinal: Vec<_> = path
        .iter()
        .map(|&i| {
            children[&ls[i].parent]
                .iter()
                .take_while(|&&j| j != i)
                .filter(|&&j| same_name(&ls[i], &ls[j]))
                .count()
        })
        .collect();
    'frame: for &other in roots {
        if other == root || ls[other].kind == 5 {
            continue;
        }
        let mut parent = other;
        for (&i, &index) in path.iter().zip(&ordinal) {
            let Some(row) = children.get(&Some(parent)) else {
                continue 'frame;
            };
            let mut candidates = row.iter().copied().filter(|&j| same_name(&ls[i], &ls[j]));
            let selected = if implicit_text(&ls[i]) {
                candidates.min_by(|&a, &b| {
                    let distance = |j: usize| {
                        (0..2)
                            .map(|k| {
                                (ls[j].exact(k) - ls[other].exact(k) - ls[i].exact(k)
                                    + ls[root].exact(k))
                                .powi(2)
                            })
                            .sum::<f64>()
                    };
                    distance(a).total_cmp(&distance(b))
                })
            } else {
                candidates.nth(index)
            };
            let Some(next) = selected else {
                continue 'frame;
            };
            parent = next;
        }
        if eligible(ls, parent) {
            found.push(parent)
        }
    }
    found
}

// Invert within each selected sibling list. Don't pick a container that
// would implicitly reselect a descendant, or a child of an excluded layer.
fn sibling_selection(
    ls: &[Layer],
    page: &[usize],
    selection: &[usize],
    inverse: bool,
) -> Vec<usize> {
    let mut parents = HashSet::new();
    let mut excluded = HashSet::new();
    if inverse {
        for &i in selection {
            parents.insert(ls[i].parent);
            let mut cursor = Some(i);
            while let Some(j) = cursor {
                if !excluded.insert(j) {
                    break;
                }
                cursor = ls[j].parent;
            }
        }
    }
    if parents.is_empty() {
        parents.insert(selection.last().and_then(|&i| ls[i].parent));
    }
    let mut blocked = HashSet::new();
    if inverse {
        blocked.extend(selection.iter().copied());
    }
    // Page stacking visits each parent before its children.
    let mut result = Vec::new();
    for &i in page {
        let layer = &ls[i];
        if layer.locked || !layer.visible || layer.parent.is_some_and(|p| blocked.contains(&p)) {
            blocked.insert(i);
        } else if parents.contains(&layer.parent) && !excluded.contains(&i) {
            result.push(i);
        }
    }
    result
}

impl Editor {
    // Shift gestures specialize only when the whole selection belongs to
    // one matching family. Mixed selections keep ordinary additive selection.
    pub(crate) fn matching_scope(self) -> Vec<usize> {
        let Some(seed) = self.selected.get() else {
            return vec![];
        };
        self.layers.with(|ls| {
            if ls
                .get(seed)
                .and_then(|l| l.parent)
                .is_none_or(|p| ls[p].kind == 5)
                || !eligible(ls, seed)
            {
                return vec![];
            }
            self.stacking.with(|page| {
                let found = matching(ls, page, seed);
                if found.len() < 2 {
                    return vec![];
                }
                let members: HashSet<_> = found.into_iter().collect();
                if !self
                    .others
                    .with(|ids| ids.iter().all(|id| members.contains(id)))
                {
                    return vec![];
                }
                page.iter()
                    .copied()
                    .filter(|id| members.contains(id))
                    .collect()
            })
        })
    }

    pub(crate) fn can_select_matching(self) -> bool {
        self.matching_scope().len() > self.others.with(Vec::len) + 1
    }

    pub(crate) fn matching_target(self, hit: usize) -> Option<usize> {
        let scope = self.matching_scope();
        if scope.is_empty() {
            return None;
        }
        let members: HashSet<_> = scope.into_iter().collect();
        self.layers.with(|ls| {
            let mut cursor = Some(hit);
            while let Some(id) = cursor {
                if members.contains(&id) {
                    return Some(id);
                }
                cursor = ls[id].parent;
            }
            None
        })
    }

    pub fn select_all(self) {
        self.select_siblings(false);
    }
    pub fn invert_selection(self) {
        self.select_siblings(true);
    }
    fn select_siblings(self, inverse: bool) {
        let page = self.page_ids();
        let selection = self.ids();
        let ids = self
            .layers
            .with(|ls| sibling_selection(ls, &page, &selection, inverse));
        self.select(ids)
    }
    pub(crate) fn collapse_layers(self) {
        let mut keep = HashSet::new();
        for i in self.ids() {
            self.ancestors_match(i, |p, _| !keep.insert(p));
        }
        self.open_layers
            .update(|ids| ids.retain(|i| keep.contains(i)));
    }
    pub(crate) fn select_similar(self, command: &str) {
        let seeds = self.ids();
        if seeds.is_empty() {
            return;
        }
        if command == "Select matching layers" {
            let scope = self.matching_scope();
            if scope.len() > seeds.len() {
                let mut ids = seeds;
                ids.extend(scope.into_iter().filter(|&i| !self.contains(i)));
                let parents = self.layers.with(|ls| {
                    ids.iter()
                        .filter_map(|&id| ls[id].parent)
                        .collect::<Vec<_>>()
                });
                self.set_expanded(&parents, true);
                self.select(ids);
            }
            return;
        }
        let page = self.page_ids();
        let ids: Vec<_> = self.layers.with(|ls| {
            if command == "Select all instances" {
                let masters: HashSet<_> = seeds
                    .iter()
                    .filter_map(|&i| {
                        let l = &ls[i];
                        if l.component && !l.instance {
                            Some(i)
                        } else if l.instance && l.master_part.is_none() {
                            l.source
                        } else {
                            None
                        }
                    })
                    .collect();
                return page
                    .iter()
                    .copied()
                    .filter(|&i| {
                        let l = &ls[i];
                        l.instance
                            && l.master_part.is_none()
                            && l.source.is_some_and(|id| masters.contains(&id))
                            && eligible(ls, i)
                    })
                    .collect();
            }
            page.iter()
                .copied()
                .filter(|&i| {
                    eligible(ls, i)
                        && seeds
                            .iter()
                            .any(|&j| matches_property(&ls[j], &ls[i], command))
                })
                .collect()
        });
        if !ids.is_empty() {
            self.select(ids)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn layer(name: &str, parent: Option<usize>) -> Layer {
        let mut l = Layer::new(name, 0);
        l.parent = parent;
        l.kind = 1;
        l
    }
    #[test]
    fn inverse_skips_hidden_locked_and_selected_branches() {
        let mut ls = vec![
            layer("A", None),
            layer("A1", Some(0)),
            layer("A2", Some(0)),
            layer("B", None),
            layer("B1", Some(3)),
            layer("B2", Some(3)),
            layer("C", None),
            layer("D", None),
        ];
        let page = [0, 1, 2, 3, 4, 5, 6, 7];
        ls[6].locked = true;
        ls[7].visible = false;
        assert_eq!(sibling_selection(&ls, &page, &[], true), [0, 3]);
        assert_eq!(sibling_selection(&ls, &page, &[1, 5], true), [2, 4]);
        assert_eq!(sibling_selection(&ls, &page, &[1, 3], true), [2]);
        assert_eq!(sibling_selection(&ls, &page, &[0, 1], true), [3]);
        assert!(sibling_selection(&ls, &page, &[1, 2], true).is_empty());
        ls[0].locked = true;
        ls[3].visible = false;
        assert!(sibling_selection(&ls, &page, &[1, 4], true).is_empty());
        assert!(sibling_selection(&ls, &page, &[1], false).is_empty());
    }
    #[test]
    fn matching_respects_sections_ancestors_and_duplicate_indices() {
        let mut ls = vec![
            layer("A", None),
            layer("Screen", Some(0)),
            layer("Card", Some(1)),
            layer("Title", Some(2)),
            layer("Title", Some(2)),
            layer("Other", Some(0)),
            layer("Card", Some(5)),
            layer("Title", Some(6)),
            layer("Title", Some(6)),
            layer("B", None),
        ];
        ls[0].kind = 5;
        ls[9].kind = 5;
        let page: Vec<_> = (0..ls.len()).collect();
        assert_eq!(matching(&ls, &page, 4), [4, 8]);
        ls[8].visible = false;
        assert_eq!(matching(&ls, &page, 4), [4]);
        ls[8].visible = true;
        ls[6].locked = true;
        assert_eq!(matching(&ls, &page, 4), [4]);
        ls[6].locked = false;
        ls[6].name = "Footer".into();
        assert_eq!(matching(&ls, &page, 4), [4]);
        ls[6].name = "Card".into();
        ls[5].parent = Some(9);
        assert_eq!(matching(&ls, &page, 4), [4]);
    }
    #[test]
    fn matching_shift_click_descends_groups_and_stays_in_section() {
        let runtime = ui::element::Runtime::default();
        let _guard = runtime.enter();
        let (owner, ()) = ui::element::create_root(|| {
            let ed = Editor::new(None);
            let mut ls = vec![
                layer("Section", None),
                layer("A", Some(0)),
                layer("Card", Some(1)),
                layer("Button", Some(2)),
                layer("B", Some(0)),
                layer("Card", Some(4)),
                layer("Button", Some(5)),
                layer("Label", Some(6)),
                layer("Unrelated", Some(4)),
                layer("Outside", None),
                layer("Card", Some(9)),
                layer("Button", Some(10)),
            ];
            ls[0].kind = 5;
            ls[5].is_group = true;
            ed.order.set((0..ls.len()).collect());
            ed.layers.set(ls);
            ed.select(vec![3]);
            assert_eq!(ed.canvas_target(7, false, false), 5);
            assert_eq!(ed.matching_target(7), Some(6));
            assert_eq!(ed.matching_target(11), None);
            ed.select_similar("Select matching layers");
            assert_eq!(ed.ids(), [3, 6]);
            assert!(
                ed.open_layers
                    .with(|open| [0, 1, 2, 4, 5].iter().all(|id| open.contains(id)))
            );
            assert!(!ed.can_select_matching());
            ed.select(vec![8, 3]);
            assert!(ed.matching_scope().is_empty());
            ed.select_similar("Select matching layers");
            assert_eq!(ed.ids(), [8, 3]);
            ed.select(vec![3]);
            ed.layers.update(|ls| ls[5].locked = true);
            assert!(ed.matching_scope().is_empty());
            ed.layers.update(|ls| {
                ls[5].locked = false;
                ls[4].visible = false;
            });
            assert!(ed.matching_scope().is_empty());
        });
        owner.dispose()
    }

    #[test]
    fn automatic_text_uses_style_and_local_position() {
        let mut ls = vec![
            layer("Home", None),
            layer("Alpha", Some(0)),
            layer("Detail", None),
            layer("Beta", Some(2)),
            layer("Gamma", Some(2)),
        ];
        for i in [1, 3, 4] {
            ls[i].kind = 4;
            ls[i].content = ls[i].name.clone();
        }
        ls[2].x = 800;
        ls[3].x = 800;
        ls[4].x = 920;
        assert_eq!(matching(&ls, &[0, 1, 2, 3, 4], 1), [1, 3]);
        ls[3].font_size += 1;
        assert_eq!(matching(&ls, &[0, 1, 2, 3, 4], 1), [1, 4]);
        ls[1].name = "Explicit".into();
        assert_eq!(matching(&ls, &[0, 1, 2, 3, 4], 1), [1]);
    }
    #[test]
    fn same_property_uses_color_alpha_stroke_and_full_effect_stack() {
        let mut a = layer("A", None);
        a.filled = true;
        a.stroke = true;
        a.add_effect(1);
        let mut b = a.clone();
        b.x += 100;
        assert!(matches_property(&a, &b, "Select all with same properties"));
        b.style.alpha = 37;
        assert!(!same_fill(&a, &b));
        assert!(same_stroke(&a, &b));
        b.style.weight += 1;
        assert!(!same_stroke(&a, &b));
        assert!(same_effect(&a, &b));
        b.add_effect(2);
        assert!(!same_effect(&a, &b));
    }
    #[test]
    fn gradient_match_opaque_stops() {
        let mut a = layer("A", None);
        a.filled = true;
        a.style.gradient = 1;
        let mut b = a.clone();
        b.style.stop_alpha = vec![100, 100];
        assert!(same_fill(&a, &b));
        assert!(matches_property(&b, &a, "Select all with same properties"));
        b.style.stop_alpha[1] = 99;
        assert!(!same_fill(&a, &b));
    }

    #[test]
    fn gradient_match_full_turns() {
        let mut a = layer("A", None);
        a.filled = true;
        a.style.gradient = 1;
        a.style.gradient_angle = -45;
        let mut b = a.clone();
        b.style.gradient_angle = 315;
        assert!(same_fill(&a, &b));
        b.style.gradient_angle = 135;
        assert!(!same_fill(&a, &b));
    }

    #[test]
    fn stroke_match_distinguishes_arrow_direction() {
        let mut a = layer("Line", None);
        a.stroke = true;
        a.filled = false;
        a.points = vec![(0., 0.), (1., 0.)];
        a.style.endpoints = Some([0, 3]);
        let mut b = a.clone();
        b.style.endpoints = Some([3, 0]);
        assert_ne!(a.endpoint_shapes(), b.endpoint_shapes());
        assert!(!matches_property(&a, &b, "Select all with same stroke"));
        assert!(!matches_property(&a, &b, "Select all with same properties"));
    }

    #[test]
    fn stroke_match_uses_effective_miter_angle() {
        let mut a = layer("A", None);
        a.stroke = true;
        a.style.stroke_join = 1;
        let mut b = a.clone();
        b.style.miter_angle = Some(2896);
        assert!(same_stroke(&a, &b));
        b.style.miter_angle = Some(4500);
        assert!(!same_stroke(&a, &b));
        a.style.stroke_join = 2;
        b.style.stroke_join = 2;
        assert!(same_stroke(&a, &b));
    }

    #[test]
    fn stroke_match_uses_active_profile_data() {
        let mut a = layer("A", None);
        a.stroke = true;
        let mut b = a.clone();
        b.style.width_samples[0] = 40;
        b.style.width_reversed = true;
        assert!(same_stroke(&a, &b));
        a.style.width_profile = 1;
        b.style.width_profile = 1;
        assert!(!same_stroke(&a, &b));
        b.style.width_reversed = false;
        assert!(same_stroke(&a, &b));
        a.style.width_profile = 6;
        b.style.width_profile = 6;
        assert!(!same_stroke(&a, &b));
        a.style.width_points.insert(2500, 60);
        b.style.width_points.insert(2500, 60);
        assert!(same_stroke(&a, &b));
        b.style.width_points.insert(2500, 70);
        assert!(!same_stroke(&a, &b));
    }

    #[test]
    fn stroke_match_reversed_custom_curves() {
        let mut a = layer("A", None);
        a.stroke = true;
        a.style.width_profile = 6;
        a.style.width_samples = [10, 20, 30, 40, 50];
        let mut b = a.clone();
        b.style.width_reversed = true;
        assert!(!same_stroke(&a, &b));
        b.style.width_samples.reverse();
        assert!(same_stroke(&a, &b));
        a.style.width_points.insert(2500, 80);
        assert!(!same_stroke(&a, &b));
        b.style.width_points.insert(7500, 80);
        assert!(same_stroke(&a, &b));
        b.style.width_points.insert(5000, 30);
        assert!(!same_stroke(&a, &b));
    }

    #[test]
    fn text_match_respects_line_limit_and_font_axes() {
        let mut a = layer("A", None);
        a.kind = 4;
        let mut b = a.clone();
        b.style.max_lines = 2;
        assert!(same_font(&a, &b));
        assert!(!same_text(&a, &b));
        b.style.max_lines = a.style.max_lines;
        b.style.typography.set_axis("wdth", 75.);
        assert!(!same_font(&a, &b));
    }
}
