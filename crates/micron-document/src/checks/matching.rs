//! Exact, mode-aware variable matching for an ordered page or a selected branch.
use super::usage::Style;
use crate::document::{Background, Layer, Variable};
use std::collections::HashMap;

impl Variable {
    /// Both active and inactive values already contain the resolved alias value.
    pub fn value_in_mode(&self, mode: Option<&str>) -> &str {
        mode.and_then(|key| self.modes.as_ref()?.other.get(key))
            .map_or(self.value.as_str(), |(v, _)| v.as_str())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Field {
    Fill,
    Radius,
    Stroke,
    Gap,
    FontSize,
    LineHeight,
}
impl Field {
    pub const ALL: [Self; 6] = [
        Self::Fill,
        Self::Radius,
        Self::Stroke,
        Self::Gap,
        Self::FontSize,
        Self::LineHeight,
    ];
    pub fn key(self) -> &'static str {
        match self {
            Self::Fill => "Fill",
            Self::Radius => "Radius",
            Self::Stroke => "Stroke",
            Self::Gap => "Space",
            Self::FontSize => "Font Size",
            Self::LineHeight => "Line Height",
        }
    }
    pub(super) fn read(self, l: &Layer) -> Option<u32> {
        let value = match self {
            Self::Fill
                if l.filled
                    && l.style.alpha > 0
                    && l.style.gradient == 0
                    && l.style.bitmap.is_none()
                    && l.style.face_fills.is_empty()
                    && !l.style.paints.iter().any(|p| !p.hidden)
                    && l.style.runs.is_empty() =>
            {
                return Some(l.fill);
            }
            Self::Radius if matches!(l.kind, 1 | 2) && !l.is_group && l.style.corners.is_none() => {
                l.radius
            }
            Self::Stroke
                if l.stroke
                    && l.style.stroke_alpha > 0
                    && l.style.stroke_width().fract() == 0.
                    && l.style.weight <= 200 =>
            {
                l.style.weight
            }
            Self::Gap if l.style.container && !l.style.distribute => l.gap,
            Self::FontSize if l.kind == 4 && l.font_size <= 512 => l.font_size,
            Self::LineHeight if l.kind == 4 => l.style.line_height,
            _ => return None,
        };
        (1..=10000).contains(&value).then_some(value as u32)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Candidate {
    pub id: u64,
    pub label: String,
    pub alias: Option<u64>,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Group {
    pub field: Field,
    pub value: u32,
    pub mode: String,
    pub candidates: Vec<Candidate>,
    pub targets: Vec<(usize, u64)>,
}
type Values = HashMap<(Field, u32), Vec<Candidate>>;
fn index(vars: &[Variable], mode: &str) -> Values {
    let mut values = Values::new();
    for v in vars {
        let Some(field) = Field::ALL.into_iter().find(|f| f.key() == v.property()) else {
            continue;
        };
        let value = v.value_in_mode(Some(mode));
        let parsed = if field == Field::Fill {
            u32::from_str_radix(value, 16)
        } else {
            value.parse::<u32>()
        };
        let Ok(n) = parsed else { continue };
        let alias = v
            .modes
            .as_ref()
            .and_then(|m| m.other.get(mode))
            .map_or(v.alias, |(_, a)| *a);
        values.entry((field, n)).or_default().push(Candidate {
            id: v.id,
            label: format!("{} / {} / {}", v.collection, v.group, v.name),
            alias,
        });
    }
    values
}

/// Build a value index once per encountered mode. Never choose between aliases
/// or collections by iteration order. The reviewer makes that decision.
pub fn groups(
    layers: &[Layer],
    order: &[usize],
    pages: &[Background],
    vars: &[Variable],
    mask: Option<&[Option<bool>]>,
) -> Vec<Group> {
    groups_for_style(layers, order, pages, vars, mask, None)
}

pub fn groups_for_style(
    layers: &[Layer],
    order: &[usize],
    pages: &[Background],
    vars: &[Variable],
    mask: Option<&[Option<bool>]>,
    style: Option<Style>,
) -> Vec<Group> {
    if vars.is_empty() {
        return Vec::new();
    }
    let active = vars[0].modes.as_ref().map_or("", |m| m.active.as_str());
    let mut modes = vec![active; layers.len()];
    let writable = super::fixes::writable_layers(layers, order);
    let mut by_mode = HashMap::<&str, Values>::new();
    let mut found = HashMap::<(&str, Field, u32), usize>::new();
    let mut groups = Vec::<Group>::new();
    for &id in order {
        let Some(l) = layers.get(id) else { continue };
        if !writable[id] {
            continue;
        }
        let mode = l
            .variable_mode
            .as_deref()
            .or_else(|| l.parent.and_then(|p| modes.get(p).copied()))
            .or_else(|| pages.get(l.page)?.variable_mode.as_deref())
            .unwrap_or(active);
        modes[id] = mode;
        if mask.is_some_and(|m| m.get(id) != Some(&Some(true))) {
            continue;
        }

        for field in Field::ALL {
            if style.is_some_and(|s| {
                s.attribute.field() != Some(field) || s.alpha.is_some_and(|a| a != l.style.alpha)
            }) || l.bindings.contains_key(field.key())
            {
                continue;
            }
            let Some(value) = field.read(l) else { continue };
            if style.is_some_and(|s| s.value != value) {
                continue;
            }
            let values = by_mode.entry(mode).or_insert_with(|| index(vars, mode));
            let Some(options) = values.get(&(field, value)) else {
                continue;
            };
            let at = *found.entry((mode, field, value)).or_insert_with(|| {
                groups.push(Group {
                    field,
                    value,
                    mode: mode.to_owned(),
                    candidates: options.clone(),
                    targets: vec![],
                });
                groups.len() - 1
            });
            groups[at].targets.push((id, l.archive_id));
        }
    }
    groups.sort_by_key(|g| std::cmp::Reverse(g.targets.len()));
    groups
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::document::Modes;
    fn color(id: u64) -> Variable {
        Variable {
            formula: None,
            id,
            collection: "Theme".into(),
            group: "Light".into(),
            name: format!("Ink {id}"),
            value: "123456".into(),
            alias: None,
            modes: Some(Modes {
                active: "Day".into(),
                other: [("Night".into(), ("000000".into(), None))].into(),
            }),
        }
    }
    #[test]
    fn inherited_mode_and_alias_collisions_survive_selection() {
        let mut layers = vec![Layer::new("Frame", 0); 4];
        layers[0].variable_mode = Some("Night".into());
        for l in &mut layers[1..] {
            l.parent = Some(0);
            l.fill = 0;
        }
        layers[2].bindings.insert("Fill".into(), 1);
        layers[3].variable_mode = Some("Day".into());
        let mut vars = [color(1), color(2)];
        vars[1]
            .modes
            .as_mut()
            .unwrap()
            .other
            .get_mut("Night")
            .unwrap()
            .1 = Some(1);
        let hits = groups(
            &layers,
            &[0, 1, 2, 3],
            &[],
            &vars,
            Some(&[None, Some(true), Some(true), Some(true)]),
        );
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].targets, [(1, 0)]);
        assert_eq!(hits[0].candidates.len(), 2);
        assert_eq!(hits[0].candidates[1].alias, Some(1));
        assert_eq!(hits[0].mode, "Night");
        layers[0].locked = true;
        assert!(groups(&layers, &[0, 1, 2, 3], &[], &vars, None).is_empty());
    }
    #[test]
    fn field_identity_and_visual_exclusions() {
        let mut l = Layer::new("Card", 0);
        l.radius = 4;
        l.stroke = true;
        l.style.weight = 4;
        l.fill = 0x123456;
        let mut radius = color(4);
        radius.group = "Radius".into();
        radius.value = "4".into();
        let vars = [color(3), radius];
        let hits = groups(std::slice::from_ref(&l), &[0], &[], &vars, None);
        assert_eq!(hits.len(), 2);
        assert_eq!(hits[1].field, Field::Radius);
        l.style.gradient = 1;
        l.style.corners = Some([4, 2, 4, 2]);
        assert!(groups(&[l], &[0], &[], &vars, None).is_empty());
    }

    #[test]
    fn numeric_matches_respect_property_and_skip_automatic_spacing() {
        let mut frame = Layer::new("Frame", 0);
        frame.style.container = true;
        frame.flow = 2;
        frame.gap = 16;
        frame.stroke = true;
        frame.style.stroke_alpha = 100;
        frame.style.weight = 16;
        let mut text = Layer::new("Caption", 0);
        text.kind = 4;
        text.font_size = 16;
        text.style.line_height = 24;
        text.stroke = false;
        let vars = [
            ("Space", "16"),
            ("Stroke", "16"),
            ("Font Size", "16"),
            ("Line Height", "24"),
        ]
        .into_iter()
        .enumerate()
        .map(|(id, (key, value))| Variable {
            formula: None,
            group: key.into(),
            value: value.into(),
            modes: None,
            ..color(id as u64)
        })
        .collect::<Vec<_>>();
        let mut layers = [frame, text];
        let hits = groups(&layers, &[0, 1], &[], &vars, None);
        assert_eq!(hits.len(), 4);
        for g in hits {
            let v = &vars[g.candidates[0].id as usize];
            assert_eq!(g.candidates.len(), 1);
            assert_eq!(v.property(), g.field.key());
            assert_eq!(g.targets.len(), 1);
            assert_eq!(g.targets[0].0, usize::from(v.id >= 2));
        }
        layers[0].style.distribute = true;
        layers[1].bindings.insert("Font Size".into(), 2);
        let hits = groups(&layers, &[0, 1], &[], &vars, None);
        assert_eq!(hits.len(), 2);
        assert!(
            hits.iter()
                .all(|g| matches!(g.field, Field::Stroke | Field::LineHeight))
        );
    }

    #[test]
    fn focused_match_checks_paint_alpha_and_source_value() {
        let mut ls = vec![Layer::new("Card", 0); 3];
        for l in &mut ls {
            l.fill = 0x123456;
        }
        ls[1].style.alpha = 50;
        ls[2].fill = 0x445566;
        let style = Style {
            attribute: crate::checks::usage::Attribute::Fill,
            value: 0x123456,
            alpha: Some(50),
        };
        let hits = groups_for_style(&ls, &[0, 1, 2], &[], &[color(1)], None, Some(style));
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].targets, [(1, 0)]);
        ls[1].style.alpha = 100;
        assert!(groups_for_style(&ls, &[0, 1, 2], &[], &[color(1)], None, Some(style)).is_empty());
    }
}
