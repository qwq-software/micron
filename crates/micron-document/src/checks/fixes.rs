//! Reviewable layout edits. Callers own permissions, undo and relayout.
use super::{Issue, Rule, layout_issues};
use crate::document::{Background, Layer, Size};

#[derive(Clone, Debug, PartialEq)]
pub struct Suggestion {
    pub issue: Issue,
    pub name: String,
    pub colors: Option<(u32, u32)>,
    background: Option<u32>,
    archive_id: u64,
    parent: Option<usize>,
}

fn editable(l: &Layer) -> bool {
    !l.locked
        && l.visible
        && l.opacity > 0
        && !l.component
        && !l.instance
        && l.source.is_none()
        && l.master_part.is_none()
        && l.library_link.is_none()
        && l.style.keys.is_empty()
        && l.style.sheet.is_none()
}

// Use the same parent-first order as the checks. A locked frame protects
// its subtree, including descendants outside the current selection.
pub(super) fn writable_layers(layers: &[Layer], order: &[usize]) -> Vec<bool> {
    let mut writable = vec![false; layers.len()];
    for &id in order {
        if let Some(l) = layers.get(id) {
            writable[id] = editable(l) && l.parent.is_none_or(|p| writable.get(p) == Some(&true));
        }
    }
    writable
}
// Find the first passing shade in each direction on the 8-bit RGB grid.
// Integer arithmetic makes the preview and committed paint identical.
fn readable(fg: u32, bg: u32, threshold: f64) -> Option<u32> {
    [0u32, 255]
        .into_iter()
        .filter_map(|target| {
            let mix = |t: u32| {
                [0u32, 8, 16].into_iter().fold(0u32, |out, shift| {
                    let channel = (fg >> shift) & 255;
                    out | (((channel * (255 - t) + target * t + 127) / 255) << shift)
                })
            };
            if super::contrast_ratio(mix(255), bg) < threshold {
                return None;
            }
            let (mut lo, mut hi) = (0, 255);
            while hi - lo > 1 {
                let mid = (lo + hi) / 2;
                if super::contrast_ratio(mix(mid), bg) >= threshold {
                    hi = mid;
                } else {
                    lo = mid;
                }
            }
            let color = mix(hi);
            let distance = [0u32, 8, 16]
                .into_iter()
                .map(|shift| {
                    ((fg >> shift) & 255)
                        .abs_diff((color >> shift) & 255)
                        .pow(2)
                })
                .sum::<u32>();
            Some((distance, color))
        })
        .min()
        .map(|(_, c)| c)
}

fn snap_allowed(l: &Layer, layers: &[Layer], axis: usize) -> bool {
    matches!(l.kind, 1 | 2 | 4 | 7)
        && !l.is_group
        && !l.guide
        && l.angle == 0
        && l.points.is_empty()
        && l.style.contours.is_none()
        && l.repeat.is_none()
        && l.bindings.is_empty()
        && !l.style.container
        && (axis < 2 || (axis < 4 && l.kind != 4 && l.style.sizing[axis - 2] == Size::Fixed))
        && l.parent.is_none_or(|p| {
            layers
                .get(p)
                .is_some_and(|p| p.kind == 1 && !p.is_group && !p.style.container && p.angle == 0)
        })
}

pub fn plan<'a>(
    layers: &[Layer],
    order: &[usize],
    page: &Background,
    issues: impl Iterator<Item = &'a Issue>,
) -> Vec<Suggestion> {
    let writable = writable_layers(layers, order);
    let mut positions = None;
    issues
        .filter_map(|issue| {
            let l = layers.get(issue.id)?;
            if !writable[issue.id] {
                return None;
            }
            let mut colors = None;
            let mut background = None;
            match issue.rule {
                Rule::Pixel
                    if snap_allowed(l, layers, issue.part?)
                        && [l.x, l.y, l.w, l.h][issue.part?] as f64 == issue.minimum => {}
                Rule::Contrast
                    if l.kind == 4
                        && !l.bindings.contains_key("Fill")
                        && l.style.runs.is_empty()
                        && !l.stroke =>
                {
                    let index = positions.get_or_insert_with(|| {
                        order
                            .iter()
                            .enumerate()
                            .map(|(i, &id)| (id, i))
                            .collect::<std::collections::HashMap<_, _>>()
                    });
                    let bg = super::backdrop(layers, &order[..*index.get(&issue.id)?], l, page)?;
                    let fg = super::solid(l)?;
                    if super::contrast_ratio(fg, bg) != issue.actual {
                        return None;
                    }
                    background = Some(bg);
                    colors = Some((fg, readable(fg, bg, issue.minimum)?));
                }
                Rule::SmallText
                    if l.kind == 4
                        && !l.content.trim().is_empty()
                        && l.style.runs.is_empty()
                        && !l.bindings.contains_key("Font Size")
                        && l.font_size as f64 == issue.actual
                        && issue.actual < issue.minimum
                        && [11., 12., 14.].contains(&issue.minimum) => {}
                Rule::Radius if !l.bindings.contains_key("Radius") => {}
                Rule::Gap if issue.part.is_some() || !l.bindings.contains_key("Space") => {}
                Rule::Padding => {}
                _ => return None,
            }
            Some(Suggestion {
                issue: *issue,
                colors,
                background,
                name: l.name.clone(),
                archive_id: l.archive_id,
                parent: l.parent,
            })
        })
        .collect()
}

// Recheck the proposed values against the current document before the first
// write. Multiple independently selected edges can share the same layer.
pub fn still_valid(
    layers: &[Layer],
    order: &[usize],
    page: &Background,
    changes: &[Suggestion],
) -> bool {
    if plan(layers, order, page, changes.iter().map(|c| &c.issue)) != changes {
        return false;
    }
    let contrast = changes
        .iter()
        .any(|c| c.issue.rule == Rule::Contrast)
        .then(|| {
            super::scan(layers, order, page)
                .into_iter()
                .filter(|i| i.rule == Rule::Contrast)
                .map(|i| (i.id, i))
                .collect::<std::collections::HashMap<_, _>>()
        });
    let mut current = Vec::new();
    changes.iter().all(|c| {
        if c.issue.rule == Rule::Contrast {
            return contrast.as_ref().and_then(|m| m.get(&c.issue.id)) == Some(&c.issue);
        }
        // plan above checked the exact font size and editability, including
        // bindings and rich runs. A fresh default scan would lose the profile.
        if c.issue.rule == Rule::SmallText {
            return true;
        }
        current.clear();
        layout_issues(&layers[c.issue.id], c.issue.id, &mut current);
        current.contains(&c.issue)
    })
}

impl Suggestion {
    pub fn apply(&self, l: &mut Layer) {
        let value = self.issue.minimum as i32;
        match (self.issue.rule, self.issue.part) {
            (Rule::Contrast, _) => {
                if let Some((_, paint)) = self.colors {
                    l.fill = paint;
                }
            }
            (Rule::SmallText, _) => l.font_size = value,
            (Rule::Pixel, Some(i)) => l.set_fraction(i, self.issue.minimum),
            (Rule::Gap, None) => l.gap = value,
            (Rule::Gap, Some(_)) => l.style.gap_y = value,
            (Rule::Padding, side) => {
                let mut edges = l.style.padding_edges();
                if let Some(i) = side {
                    edges[i] = value;
                } else {
                    edges = [value; 4];
                }
                l.set_padding_edges(edges);
            }
            (Rule::Radius, side) => {
                let mut corners = l.style.corners.unwrap_or([l.radius; 4]);
                if let Some(i) = side {
                    corners[i] = value;
                } else {
                    corners = [value; 4];
                }
                l.radius = corners[0];
                l.style.corners = (corners != [corners[0]; 4]).then_some(corners);
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn snap_only_free_geometry_and_preserve_unselected_fractions() {
        let mut ls = [Layer::new("Card", 0), Layer::new("Path", 0)];
        ls[0].set_fraction(0, -0.25);
        ls[0].set_fraction(2, 120.125);
        ls[1].kind = 3;
        ls[1].set_fraction(0, 0.2);
        let bg = Background::default();
        let issues = super::super::scan(&ls, &[0, 1], &bg);
        let changes = plan(&ls, &[0, 1], &bg, issues.iter());
        assert_eq!(changes.len(), 2);
        ls[0].locked = true;
        assert!(!still_valid(&ls, &[0, 1], &bg, &changes));
        ls[0].locked = false;
        changes[0].apply(&mut ls[0]);
        assert_eq!(ls[0].exact(0), 0.);
        assert_eq!(ls[0].exact(2), 120.125);
        assert!(!still_valid(&ls, &[0, 1], &bg, &changes));
    }

    #[test]
    fn contrast_preview_tracks_backdrop_and_binding() {
        let mut bg = Background {
            visible: true,
            opacity: 100,
            color: 0xffffff,
            ..Default::default()
        };
        let mut ls = [Layer::new("Label", 0)];
        ls[0].kind = 4;
        ls[0].content = "Example".into();
        ls[0].font_size = 16;
        ls[0].fill = 0x999999;
        let issues = super::super::scan(&ls, &[0], &bg);
        let changes = plan(&ls, &[0], &bg, issues.iter());
        assert_eq!(changes.len(), 1);
        assert!(still_valid(&ls, &[0], &bg, &changes));
        bg.color = 0;
        assert!(!still_valid(&ls, &[0], &bg, &changes));
        bg.color = 0xffffff;
        ls[0].bindings.insert("Fill".into(), 5);
        assert!(!still_valid(&ls, &[0], &bg, &changes));
        ls[0].bindings.clear();
        changes[0].apply(&mut ls[0]);
        assert_eq!(ls[0].fill, 0x767676);
        assert!(super::super::scan(&ls, &[0], &bg).is_empty());
    }

    #[test]
    fn independent_edges_preserve_other_values_and_reject_stale_edits() {
        let mut layer = Layer::new("Card", 0);
        layer.kind = 1;
        layer.flow = 1;
        layer.style.container = true;
        layer.style.insets = Some([3, 8, 7, 8]);
        layer.style.corners = Some([3, 4, 9, 12]);
        layer.gap = 5;
        layer.bindings.insert("Space".into(), 7);
        let mut layers = [layer];
        let mut issues = Vec::new();
        layout_issues(&layers[0], 0, &mut issues);
        let edits = plan(&layers, &[0], &Background::default(), issues.iter());
        assert_eq!(edits.len(), 4);
        assert!(still_valid(&layers, &[0], &Background::default(), &edits));
        for edit in &edits {
            edit.apply(&mut layers[0]);
        }
        assert_eq!(layers[0].style.insets, Some([4, 8, 8, 8]));
        assert_eq!(layers[0].style.corners, Some([4, 4, 10, 12]));
        assert_eq!(layers[0].gap, 5);
        assert!(!still_valid(&layers, &[0], &Background::default(), &edits));
    }
    #[test]
    fn protected_ancestors_and_variable_bindings_block_changes() {
        let mut ls = [Layer::new("Panel", 0), Layer::new("Card", 0)];
        ls[1].parent = Some(0);
        ls[1].radius = 5;
        let mut issues = Vec::new();
        layout_issues(&ls[1], 1, &mut issues);
        let edits = plan(&ls, &[0, 1], &Background::default(), issues.iter());
        assert_eq!(edits.len(), 1);
        ls[0].locked = true;
        assert!(!still_valid(&ls, &[0, 1], &Background::default(), &edits));
        ls[0].locked = false;
        ls[0].component = true;
        assert!(!still_valid(&ls, &[0, 1], &Background::default(), &edits));
        ls[0].component = false;
        ls[1].bindings.insert("Radius".into(), 1);
        assert!(!still_valid(&ls, &[0, 1], &Background::default(), &edits));
    }
}

#[test]
fn text_fix_respects_profile_and_revalidates_bindings() {
    let mut l = Layer::new("Caption", 0);
    l.kind = 4;
    l.font_size = 12;
    l.content = "Hello".into();
    let mut ls = [l];
    let bg = Background::default();
    let issues = super::scan_with(&ls, &[0], &bg, super::Profile::Strict, false);
    let plan = plan(
        &ls,
        &[0],
        &bg,
        issues.iter().filter(|i| i.rule == Rule::SmallText),
    );
    assert_eq!(plan.len(), 1);
    assert!(still_valid(&ls, &[0], &bg, &plan));
    ls[0].bindings.insert("Font Size".into(), 5);
    assert!(!still_valid(&ls, &[0], &bg, &plan));
    ls[0].bindings.clear();
    plan[0].apply(&mut ls[0]);
    assert_eq!(ls[0].font_size, 14);
    assert!(!still_valid(&ls, &[0], &bg, &plan));
}
