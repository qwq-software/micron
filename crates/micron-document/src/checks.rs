//! Page diagnostics and reviewable edits. Call with the active page's parent-first paint order.
use crate::document::{Background, Layer, Trigger};
pub mod fixes;
pub mod matching;
pub mod usage;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Rule {
    Contrast,
    SmallText,
    Target,
    EmptyFrame,
    Depth,
    Gap,
    Padding,
    Radius,
    DefaultName,
    EmptyText,
    Pixel,
    Stack,
    UnboundFill,
    UnboundType,
    UnboundLayout,
    MissingFont,
    Overflow,
    BrokenInstance,
    BrokenTarget,
}
impl Rule {
    pub const ALL: [Self; 19] = [
        Self::Contrast,
        Self::SmallText,
        Self::Target,
        Self::EmptyFrame,
        Self::Depth,
        Self::Gap,
        Self::Padding,
        Self::Radius,
        Self::DefaultName,
        Self::EmptyText,
        Self::Pixel,
        Self::Stack,
        Self::UnboundFill,
        Self::UnboundType,
        Self::UnboundLayout,
        Self::MissingFont,
        Self::Overflow,
        Self::BrokenInstance,
        Self::BrokenTarget,
    ];
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Issue {
    pub id: usize,
    pub rule: Rule,
    pub part: Option<usize>,
    pub actual: f64,
    pub minimum: f64,
}

pub fn solid(l: &Layer) -> Option<u32> {
    (l.filled
        && l.opacity == 100
        && l.style.alpha == 100
        && l.style.gradient == 0
        && l.style.bitmap.is_none()
        && l.style.blend.is_none()
        && l.style.face_fills.is_empty()
        && !l.style.paints.iter().any(|p| !p.hidden)
        && l.style.runs.iter().all(|r| r.color == l.fill))
    .then_some(l.fill)
}

// Only accept a known backdrop. A bounded walk avoids quadratic work on a
// page of many text siblings. Unknown, blended and rotated backdrops are skipped.
fn backdrop(ls: &[Layer], below: &[usize], text: &Layer, page: &Background) -> Option<u32> {
    if text.angle != 0 || text.shadow || !text.style.keys.is_empty() {
        return None;
    }
    for &id in below.iter().rev().take(64) {
        let l = ls.get(id)?;
        if !l.visible || l.opacity == 0 {
            continue;
        }
        if l.angle != 0 || l.shadow || l.repeat.is_some() || !l.style.keys.is_empty() {
            return None;
        }
        if Some(id) == text.parent {
            if l.kind != 1
                || l.is_group
                || l.stroke
                || l.radius != 0
                || l.style.corners.is_some()
                || l.x > text.x
                || l.y > text.y
                || l.x + l.w < text.x + text.w
                || l.y + l.h < text.y + text.h
            {
                return None;
            }
            return solid(l);
        }
        if l.x < text.x + text.w
            && text.x < l.x + l.w
            && l.y < text.y + text.h
            && text.y < l.y + l.h
        {
            return None;
        }
    }
    (below.len() <= 64 && text.parent.is_none() && page.visible && page.opacity == 100)
        .then_some(page.color)
}

fn generic_name(l: &Layer) -> bool {
    if l.w < 24 && l.h < 24 && matches!(l.kind, 2 | 7 | 9) {
        return false;
    }
    let s = l.name.trim();
    let stem = s.trim_end_matches(|c: char| c.is_ascii_digit()).trim_end();
    if stem.len() == s.len() || stem.is_empty() {
        return false;
    }
    let kind = if l.instance {
        "Instance"
    } else if l.component {
        "Component"
    } else if l.is_group {
        "Group"
    } else {
        match l.kind {
            1 | 2 | 3 | 4 | 5 | 7 | 9 | 10 | 11 | 12 | 13 | 14 | 15 | 16 => {
                crate::document::TOOLS[l.kind]
            }
            _ => return false,
        }
    };
    stem.eq_ignore_ascii_case(kind)
}

fn scale_issue(value: i32) -> Option<i32> {
    if value <= 0 || value == 2 || value % 4 == 0 {
        return None;
    }
    Some(if value < 3 { 2 } else { ((value + 2) / 4) * 4 })
}

fn layout_issues(l: &Layer, id: usize, out: &mut Vec<Issue>) {
    for axis in 0..4 {
        let actual = l.exact(axis);
        let minimum = actual.round();
        if (actual - minimum).abs() >= 0.01 - 1e-9 {
            out.push(Issue {
                id,
                rule: Rule::Pixel,
                part: Some(axis),
                actual,
                minimum,
            });
        }
    }
    let mut add = |rule, part, actual: i32, suggested: i32| {
        out.push(Issue {
            id,
            rule,
            part,
            actual: actual as f64,
            minimum: suggested as f64,
        });
    };
    if l.style.container {
        if !l.auto_gap()
            && let Some(value) = scale_issue(l.gap)
        {
            add(Rule::Gap, None, l.gap, value);
        }
        if (l.style.wrap || l.flow == 3)
            && let Some(value) = scale_issue(l.style.gap_y)
        {
            add(Rule::Gap, Some(0), l.style.gap_y, value);
        }
        let edges = l.style.padding_edges();
        let uniform = edges == [edges[0]; 4];
        for (i, n) in edges.into_iter().enumerate() {
            if let Some(value) = scale_issue(n) {
                add(Rule::Padding, (!uniform).then_some(i), n, value);
            }
            if uniform {
                break;
            }
        }
    }
    if matches!(l.kind, 1 | 2) && !l.is_group && l.style.sheet.is_none() {
        let corners = l.radii();
        let uniform = corners == [corners[0]; 4];
        let max = l.w.min(l.h) / 2;
        for (i, n) in corners.into_iter().enumerate() {
            if n > 0 && n < max && n % 2 != 0 {
                add(Rule::Radius, (!uniform).then_some(i), n, (n + 1).min(max));
            }
            if uniform {
                break;
            }
        }
    }
}

#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub enum Profile {
    Compact,
    #[default]
    Standard,
    Strict,
}
impl Profile {
    // Product thresholds in document pixels, not a compliance certificate.
    pub fn limits(self) -> [i32; 3] {
        match self {
            Self::Compact => [11, 24, 10],
            Self::Standard => [12, 44, 8],
            Self::Strict => [14, 48, 6],
        }
    }
}
pub fn scan(ls: &[Layer], order: &[usize], page: &Background) -> Vec<Issue> {
    scan_with(ls, order, page, Profile::Standard, false)
}
pub fn scan_with(
    ls: &[Layer],
    order: &[usize],
    page: &Background,
    profile: Profile,
    variables: bool,
) -> Vec<Issue> {
    scan_with_diagnostics(ls, order, page, profile, variables, |_, _, _| {})
}

/// Host-specific checks share the visibility walk without requiring a font database
/// in the portable document crate.
pub fn scan_with_diagnostics(
    ls: &[Layer],
    order: &[usize],
    page: &Background,
    profile: Profile,
    variables: bool,
    mut inspect: impl FnMut(usize, &Layer, &mut dyn FnMut(Rule, f64, f64)),
) -> Vec<Issue> {
    let [font, target, nesting] = profile.limits();
    let mut issues = Vec::new();
    let mut children = std::collections::HashMap::<usize, Vec<usize>>::new();
    for &id in order {
        if let Some(p) = ls
            .get(id)
            .and_then(|l| l.parent)
            .filter(|&p| ls.get(p).is_some_and(|f| f.kind == 1 && !f.is_group))
        {
            children.entry(p).or_default().push(id);
        }
    }
    // Depth zero is invisible. Track compositing separately so an opaque child
    // of a translucent group is not misreported as a known contrast pair.
    let mut state = vec![(0usize, false); ls.len()];
    for (at, &id) in order.iter().enumerate() {
        let Some(l) = ls.get(id) else {
            continue;
        };
        let (depth, flat) = l
            .parent
            .and_then(|p| state.get(p).copied())
            .unwrap_or((1, true));
        if depth == 0 || !l.visible || l.opacity == 0 {
            continue;
        }
        let flat = flat
            && l.opacity == 100
            && l.style.blend.is_none()
            && l.angle == 0
            && !l.shadow
            && l.style.keys.is_empty();
        state[id] = (depth + 1, flat);
        let mut report = |rule, actual, minimum| {
            issues.push(Issue {
                id,
                rule,
                part: None,
                actual,
                minimum,
            })
        };
        inspect(id, l, &mut report);
        if l.kind == 4 && !l.content.trim().is_empty() {
            if l.font_size < font {
                report(Rule::SmallText, l.font_size as f64, font as f64);
            }
            if flat
                && let Some(fg) = solid(l)
                && let Some(bg) = backdrop(ls, &order[..at], l, page)
            {
                let bold = (l.bold || l.style.font_weight >= 700)
                    && l.style.runs.iter().all(|r| r.weight >= 700);
                let minimum = if l.font_size >= 24 || (bold && l.font_size >= 19) {
                    3.
                } else {
                    4.5
                };
                let ratio = contrast_ratio(fg, bg);
                if ratio < minimum {
                    report(Rule::Contrast, ratio, minimum);
                }
            }
        }
        if l.w.min(l.h) < target
            && (l.target.is_some()
                || l.interaction.as_ref().is_some_and(|a| {
                    a.events.contains(&Trigger::Click) || a.events.contains(&Trigger::Press)
                }))
        {
            report(Rule::Target, l.w.min(l.h) as f64, target as f64);
        }
        if l.kind == 1
            && !children.contains_key(&id)
            && !l.is_group
            && !l.instance
            && !l.component
            && l.style.sheet.is_none()
            && l.style.bitmap.is_none()
            && l.interaction.is_none()
            && l.target.is_none()
        {
            report(Rule::EmptyFrame, 0., 1.);
        }
        if generic_name(l) {
            report(Rule::DefaultName, 0., 0.);
        }
        if l.kind == 4 && l.content.trim().is_empty() {
            report(Rule::EmptyText, 0., 1.);
        }
        // Report only the first layer beyond the chosen limit for each branch.
        if depth == nesting as usize + 1 {
            report(Rule::Depth, depth as f64, nesting as f64);
        }
        if !l.style.container
            && !l.instance
            && l.style.sheet.is_none()
            && l.angle == 0
            && let Some(ids) = children.get_mut(&id)
            && let Some(axis) = crate::layout::stack_axis(ls, ids)
        {
            issues.push(Issue {
                id,
                rule: Rule::Stack,
                part: Some(axis),
                actual: ids.len() as f64,
                minimum: 2.,
            });
        }
        layout_issues(l, id, &mut issues);
        if variables && !l.is_group && !l.instance && !l.guide && l.style.sheet.is_none() {
            use matching::Field;
            for (part, field) in Field::ALL.into_iter().enumerate() {
                if l.bindings.contains_key(field.key()) || (field == Field::Gap && l.auto_gap()) {
                    continue;
                }
                let rule = match field {
                    Field::Fill => Rule::UnboundFill,
                    Field::FontSize | Field::LineHeight => {
                        if l.content.trim().is_empty() || !l.style.runs.is_empty() {
                            continue;
                        }
                        Rule::UnboundType
                    }
                    _ => Rule::UnboundLayout,
                };
                if let Some(value) = field.read(l) {
                    issues.push(Issue {
                        id,
                        rule,
                        part: Some(part),
                        actual: value as f64,
                        minimum: 0.,
                    });
                }
            }
        }
    }
    issues
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scale_checks_explain_edges_and_respect_automatic_spacing() {
        let mut l = frame();
        l.style.container = true;
        l.flow = 1;
        l.gap = 7;
        l.style.distribute = true;
        l.style.insets = Some([3, 4, 2, 0]);
        l.radius = 5;
        let mut issues = Vec::new();
        layout_issues(&l, 0, &mut issues);
        assert_eq!(issues.len(), 2);
        assert_eq!(
            (issues[0].rule, issues[0].part, issues[0].minimum),
            (Rule::Padding, Some(0), 4.)
        );
        assert_eq!((issues[1].rule, issues[1].minimum), (Rule::Radius, 6.));
        l.radius = 999;
        l.style.insets = None;
        l.style.padding = 8;
        l.style.distribute = false;
        issues.clear();
        layout_issues(&l, 0, &mut issues);
        assert_eq!(issues.len(), 1);
        assert_eq!(issues[0].rule, Rule::Gap);
    }
    #[test]
    fn names_must_match_the_layer_type() {
        let mut l = Layer::new("Rectangle 12", 0);
        assert!(generic_name(&l));
        l.name = "Receipt 12".into();
        assert!(!generic_name(&l));
        l.name = "Rectangle 1".into();
        l.w = 16;
        l.h = 16;
        assert!(!generic_name(&l));
    }
    fn frame() -> Layer {
        let mut l = Layer::new("Frame", 0);
        l.kind = 1;
        l
    }
    #[test]
    fn checks_skip_obscured_and_inherited_hidden_text() {
        let mut l = Layer::new("Title", 0);
        l.parent = Some(0);
        l.kind = 4;
        l.content = "Heading".into();
        l.fill = 0x777777;
        l.font_size = 11;
        let mut ls = [frame(), l, Layer::new("Overlap", 0)];
        let bg = Background::default();
        assert_eq!(scan(&ls, &[0, 1], &bg).len(), 2);
        assert_eq!(scan(&ls, &[0, 2, 1], &bg).len(), 1);
        ls[0].opacity = 60;
        assert_eq!(scan(&ls, &[0, 1], &bg).len(), 1);
        ls[0].visible = false;
        assert!(scan(&ls, &[0, 1], &bg).is_empty());
    }
    #[test]
    fn stack_hints_require_one_aligned_non_overlapping_axis() {
        let mut layers = [frame(), Layer::new("Left", 0), Layer::new("Right", 0)];
        layers[1].parent = Some(0);
        layers[2].parent = Some(0);
        let axis = |ls: &[Layer]| {
            scan(ls, &[0, 2, 1], &Background::default())
                .into_iter()
                .find(|i| i.rule == Rule::Stack)
                .and_then(|i| i.part)
        };
        assert_eq!(axis(&layers), None);
        layers[2].x = 136;
        assert_eq!(axis(&layers), Some(0));
        layers[2].y = 100;
        assert_eq!(axis(&layers), None);
        layers[2].x = 0;
        assert_eq!(axis(&layers), Some(1));
        layers[0].style.container = true;
        assert_eq!(axis(&layers), None);
    }
    #[test]
    fn thresholds_and_empty_container_checks() {
        let mut ls = vec![frame(); 10];
        for (i, layer) in ls.iter_mut().enumerate().skip(1) {
            layer.parent = Some(i - 1);
        }
        ls[0].interaction = Some(Default::default());
        ls[0].w = 43;
        let ids: Vec<_> = (0..10).collect();
        let hits = scan(&ls, &ids, &Background::default());
        assert_eq!(
            hits.iter().map(|h| (h.id, h.rule)).collect::<Vec<_>>(),
            [(0, Rule::Target), (8, Rule::Depth), (9, Rule::EmptyFrame)]
        );
    }
}

pub fn contrast_ratio(a: u32, b: u32) -> f64 {
    fn luminance(color: u32) -> f64 {
        let channel = |shift: u32| {
            let value = ((color >> shift) & 255) as f64 / 255.;
            if value <= 0.04045 {
                value / 12.92
            } else {
                ((value + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * channel(16) + 0.7152 * channel(8) + 0.0722 * channel(0)
    }
    let (a, b) = (luminance(a), luminance(b));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

#[test]
fn profiles_and_variable_checks_preserve_default_scan() {
    let mut l = Layer::new("Buy", 0);
    l.kind = 4;
    l.content = "Buy".into();
    l.font_size = 12;
    l.filled = true;
    l.fill = 0x123456;
    l.w = 32;
    l.h = 32;
    l.target = Some(0);
    let bg = Background::default();
    let run = |l: &Layer, p| scan_with(std::slice::from_ref(l), &[0], &bg, p, true);
    let compact = run(&l, Profile::Compact);
    assert!(
        !compact
            .iter()
            .any(|i| matches!(i.rule, Rule::SmallText | Rule::Target))
    );
    let normal = scan(std::slice::from_ref(&l), &[0], &bg);
    assert!(
        normal
            .iter()
            .any(|i| i.rule == Rule::Target && i.minimum == 44.)
    );
    assert!(!normal.iter().any(|i| matches!(
        i.rule,
        Rule::SmallText | Rule::UnboundFill | Rule::UnboundType
    )));
    let strict = run(&l, Profile::Strict);
    assert!(
        strict
            .iter()
            .any(|i| i.rule == Rule::SmallText && i.minimum == 14.)
    );
    assert!(
        strict
            .iter()
            .any(|i| i.rule == Rule::UnboundFill && i.actual == 0x123456 as f64)
    );
    l.bindings.insert("Fill".into(), 1);
    assert!(
        !run(&l, Profile::Strict)
            .iter()
            .any(|i| i.rule == Rule::UnboundFill)
    );
    l.visible = false;
    assert!(run(&l, Profile::Strict).is_empty());
}
