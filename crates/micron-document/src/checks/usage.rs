//! Count distinct layers per authored value, independent of their screen position.
use super::matching::Field;
use crate::document::Layer;
use std::collections::HashMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Attribute {
    Fill,
    StrokeColor,
    FontSize,
    FontWeight,
    LineHeight,
    Gap,
    Padding,
    Radius,
    /// Stored in thousandths of a pixel to keep distinct thin strokes separate.
    StrokeWidth,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, serde::Serialize)]
pub struct Style {
    pub attribute: Attribute,
    pub value: u32,
    /// Paint alpha, excluding layer/ancestor opacity. Absent for non-color attributes.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub alpha: Option<i32>,
}
impl Attribute {
    pub fn field(self) -> Option<Field> {
        Some(match self {
            Self::Fill => Field::Fill,
            Self::StrokeWidth => Field::Stroke,
            Self::Gap => Field::Gap,
            Self::Radius => Field::Radius,
            Self::FontSize => Field::FontSize,
            Self::LineHeight => Field::LineHeight,
            Self::Padding | Self::StrokeColor | Self::FontWeight => return None,
        })
    }
}

#[derive(Default, Debug, Clone, PartialEq, Eq)]
pub struct Usage {
    pub targets: Vec<usize>,
    pub bound: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    pub style: Style,
    pub usage: Usage,
    pub similar: Option<u32>,
}

impl Entry {
    pub fn summary(&self) -> serde_json::Value {
        let s = self.style;
        let value = if s.alpha.is_some() {
            format!("#{:06X}", s.value)
        } else if s.attribute == Attribute::StrokeWidth {
            format!("{}px", s.value as f64 / 1000.)
        } else if s.attribute == Attribute::FontWeight {
            s.value.to_string()
        } else {
            format!("{}px", s.value)
        };
        serde_json::json!({"attribute":s.attribute,"value":value,"alpha_percent":s.alpha,
            "similar_color": self.similar.map(|c|format!("#{c:06X}")), "layers":self.usage.targets.len(),"bound_layers":self.usage.bound})
    }
}

pub fn inventory(
    ls: &[Layer],
    order: &[usize],
    mask: Option<&[Option<bool>]>,
    unbound_only: bool,
) -> Vec<Entry> {
    use Attribute::*;
    let mut visible = vec![false; ls.len()];
    let mut index = HashMap::<Style, Usage>::new();
    for &id in order {
        let Some(l) = ls.get(id) else { continue };
        if !l.visible || l.opacity == 0 || l.parent.is_some_and(|p| visible.get(p) != Some(&true)) {
            continue;
        }
        visible[id] = true;
        if mask.is_some_and(|m| m.get(id) != Some(&Some(true))) {
            continue;
        }
        let mut add = |attribute, value, alpha, key: Option<&str>| {
            let bound = key.is_some_and(|k| l.bindings.contains_key(k));
            if unbound_only && bound || alpha == Some(0) {
                return;
            }
            let usage = index
                .entry(Style {
                    attribute,
                    value,
                    alpha,
                })
                .or_default();
            // Multiple equal edges or paints count once on the same layer.
            if usage.targets.last() != Some(&id) {
                usage.targets.push(id);
                usage.bound += usize::from(bound);
            }
        };
        let s = &l.style;
        if l.filled && s.gradient == 0 && s.bitmap.is_none() && s.face_fills.is_empty() {
            add(Fill, l.fill, Some(s.alpha), Some("Fill"));
            for r in &s.runs {
                add(Fill, r.color, Some(s.alpha), None);
            }
        }
        if l.stroke && s.weight > 0 && s.stroke_alpha > 0 {
            add(StrokeColor, s.stroke_color, Some(s.stroke_alpha), None);
            add(
                StrokeWidth,
                (s.stroke_width() * 1000.).round() as u32,
                None,
                Some("Stroke"),
            );
        }
        for p in s.paints.iter().filter(|p| !p.hidden && p.alpha > 0) {
            match p.kind {
                0 => add(Fill, p.color, Some(p.alpha), None),
                1 if p.width > 0 => {
                    add(StrokeColor, p.color, Some(p.alpha), None);
                    add(StrokeWidth, p.width as u32 * 1000, None, None);
                }
                _ => {}
            }
        }
        let mut px = |attr, n: i32, key| {
            if n > 0 {
                add(attr, n as u32, None, key)
            }
        };
        if l.kind == 4 {
            let weight = l.weight();
            px(FontWeight, weight, Some("Weight"));
            for run in &s.runs {
                px(FontWeight, run.weight, None)
            }
            px(FontSize, l.font_size, Some("Font Size"));
            px(LineHeight, s.line_height, Some("Line Height"));
        }
        if s.container {
            if !l.auto_gap() {
                px(Gap, l.gap, Some("Space"))
            }
            if s.wrap || l.flow == 3 {
                px(Gap, s.gap_y, None)
            }
            for n in s.padding_edges() {
                px(Padding, n, None)
            }
        }
        if matches!(l.kind, 1 | 2) && !l.is_group && s.sheet.is_none() {
            for n in s.corners.unwrap_or([l.radius; 4]) {
                px(Radius, n, Some("Radius"))
            }
        }
    }
    let mut entries = index
        .into_iter()
        .map(|(style, usage)| Entry {
            style,
            usage,
            similar: None,
        })
        .collect::<Vec<_>>();
    entries.sort_unstable_by_key(|e| (std::cmp::Reverse(e.usage.targets.len()), e.style));
    // Entries are in descending frequency order. Compare against a bounded
    // palette per paint type and alpha, never against every unique color.
    let mut palettes = HashMap::<(Attribute, i32), Vec<(u32, usize)>>::new();
    for e in &mut entries {
        let Some(alpha) = e.style.alpha else { continue };
        let palette = palettes.entry((e.style.attribute, alpha)).or_default();
        let count = e.usage.targets.len();
        let color = e.style.value;
        e.similar = palette
            .iter()
            .copied()
            .filter(|&(_, n)| n > count)
            .filter_map(|(c, _)| {
                let distance = [0u32, 8, 16]
                    .into_iter()
                    .map(|shift| {
                        let d = ((c >> shift) & 255u32).abs_diff((color >> shift) & 255u32);
                        d * d
                    })
                    .sum::<u32>();
                (distance <= 64).then_some((distance, c))
            })
            .min_by_key(|&(distance, _)| distance)
            .map(|(_, c)| c);
        if palette.len() < 64 {
            palette.push((color, count))
        }
    }
    entries
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn scope_respects_hidden_ancestors_and_counts_each_layer_once() {
        let mut ls = vec![Layer::new("Card", 0); 4];
        ls[0].visible = false;
        ls[1].parent = Some(0);
        ls[2].style.container = true;
        ls[2].style.insets = Some([8, 16, 8, 16]);
        ls[3].parent = Some(2);
        ls[3].style.corners = Some([8, 8, 8, 8]);
        let rows = inventory(
            &ls,
            &[0, 1, 2, 3],
            Some(&[None, Some(true), Some(true), Some(true)]),
            false,
        );
        assert_eq!(rows[0].usage.targets, [2, 3]);
        assert_eq!(
            rows.iter()
                .filter(|e| e.style.attribute == Attribute::Padding)
                .count(),
            2
        );
        assert!(rows.iter().skip(1).all(|e| e.usage.targets.len() == 1));
    }
    #[test]
    fn separates_opacity_and_bindings_and_never_exports_layer_names() {
        let mut ls = vec![Layer::new("private", 0); 3];
        ls[0].bindings.insert("Fill".into(), 42);
        ls[2].style.alpha = 50;
        let all = inventory(&ls, &[0, 1, 2], None, false);
        assert_eq!(all[0].usage.bound, 1);
        assert_eq!(all[0].usage.targets, [0, 1]);
        assert!(!all[0].summary().to_string().contains("private"));
        let rest = inventory(&ls, &[0, 1, 2], None, true);
        assert_eq!(rest.len(), 2);
        assert_eq!(rest[0].usage.targets, [2]);
        assert_eq!(rest[1].usage.targets, [1]);
    }

    #[test]
    fn near_colors_need_a_more_common_paint_of_the_same_opacity() {
        let mut ls = vec![Layer::new("Surface", 0); 5];
        ls[2].fill = 0xfdfdfd;
        ls[3].fill = 0xfdfdfd;
        ls[3].style.alpha = 80;
        ls[4].fill = 0x224466;
        let rows = inventory(&ls, &[0, 1, 2, 3, 4], None, false);
        let similar = rows
            .iter()
            .filter(|e| e.similar.is_some())
            .collect::<Vec<_>>();
        assert_eq!(similar.len(), 1);
        assert_eq!(similar[0].usage.targets, [2]);
        assert_eq!(similar[0].similar, Some(0xffffff));
    }
}
