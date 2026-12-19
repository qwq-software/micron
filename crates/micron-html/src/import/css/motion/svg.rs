//! Read declarative SVG animation only. No scripts, event triggers, or URL loads.
use super::*;
use resvg::usvg::roxmltree::{Document as Xml, Node as Element};
use std::sync::Arc;

#[derive(Default, Clone)]
pub(in crate::import) struct SvgMotion(Arc<Plans>);
#[derive(Default)]
struct Plans {
    rules: Rules,
    shapes: HashMap<String, (Vec<Sequence>, Animations, bool)>,
}

#[derive(Clone, Copy)]
struct Shape<'a, 'b>(Element<'a, 'b>, &'a Cell<usize>);
impl simplecss::Element for Shape<'_, '_> {
    fn parent_element(&self) -> Option<Self> {
        self.1.set(self.1.get().saturating_sub(1));
        (self.1.get() > 0).then_some(Self(self.0.parent_element()?, self.1))
    }
    fn prev_sibling_element(&self) -> Option<Self> {
        self.1.set(self.1.get().saturating_sub(1));
        (self.1.get() > 0).then_some(Self(self.0.prev_sibling_element()?, self.1))
    }
    fn has_local_name(&self, name: &str) -> bool {
        self.0.tag_name().name() == name
    }
    fn attribute_matches(&self, key: &str, op: AttributeOperator<'_>) -> bool {
        self.0.attribute(key).is_some_and(|v| op.matches(v))
    }
    fn pseudo_class_matches(&self, p: PseudoClass<'_>) -> bool {
        matches!(p, PseudoClass::FirstChild) && self.0.prev_sibling_element().is_none()
    }
}
struct Sequence {
    timing: Animation,
    property: &'static str,
    values: Vec<(f32, String)>,
}

fn clock(s: &str) -> Option<i32> {
    time(s).or_else(|| number(s).map(|n| (n * 1000.).round() as i32))
}
fn sequence(n: Element<'_, '_>) -> Option<Sequence> {
    if !matches!(n.attribute("calcMode"), None | Some("linear"))
        || n.attribute("additive") == Some("sum")
    {
        return None;
    }
    let property = match (n.tag_name().name(), n.attribute("attributeName")?) {
        ("animate", "fill") => "background-color",
        ("animate", "stroke") => "border-color",
        ("animate", "opacity") => "opacity",
        ("animate", "stroke-width") => "border-width",
        ("animateTransform", "transform") => match n.attribute("type")? {
            "translate" => "translate",
            "scale" => "scale",
            "rotate" => "rotate",
            _ => return None,
        },
        _ => return None,
    };
    let mut timing = Animation {
        duration: clock(n.attribute("dur")?.trim())?,
        delay: clock(n.attribute("begin").unwrap_or("0").trim())?,
        curve: None,
        forwards: n.attribute("fill") == Some("freeze"),
        ..Default::default()
    };
    if let Some(repeat) = n.attribute("repeatCount") {
        timing.cycles = if repeat == "indefinite" {
            1
        } else {
            repeat.parse::<usize>().ok()?.min(64)
        };
    }
    let list = if let Some(v) = n.attribute("values") {
        v.split(';')
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .take(257)
            .collect::<Vec<_>>()
    } else {
        vec![n.attribute("from")?.trim(), n.attribute("to")?.trim()]
    };
    if !(2..=256).contains(&list.len()) {
        return None;
    }
    let times = if let Some(t) = n.attribute("keyTimes") {
        let a = t
            .split(';')
            .take(257)
            .map(|s| number(s.trim()))
            .collect::<Option<Vec<_>>>()?;
        if a.len() != list.len()
            || a.first() != Some(&0.)
            || a.last() != Some(&1.)
            || a.windows(2).any(|p| p[0] >= p[1])
        {
            return None;
        }
        a
    } else {
        (0..list.len())
            .map(|i| i as f32 / (list.len() - 1) as f32)
            .collect()
    };
    let mut values = vec![];
    for (time, value) in times.into_iter().zip(list) {
        if value.len() > 128 || value.contains([';', ':', '{', '}']) {
            return None;
        }
        values.push((time * 100., value.to_owned()));
    }
    Some(Sequence {
        timing,
        property,
        values,
    })
}

impl SvgMotion {
    // usvg normalizes primitives to paths. Tag anonymous source shapes before
    // that pass so skipped/hidden nodes cannot shift an animation to a sibling.
    pub(in crate::import) fn prepare(bytes: &[u8]) -> Option<(Self, Vec<u8>)> {
        if bytes.len() > 1 << 20
            || !bytes
                .windows(8)
                .any(|s| s == b"<animate" || s == b"keyframe")
        {
            return None;
        }
        let text = std::str::from_utf8(bytes).ok()?;
        let doc = Xml::parse(text).ok()?;
        let mut source = normalize(
            &doc.descendants()
                .filter(|n| n.has_tag_name("style"))
                .filter_map(|n| n.text())
                .collect::<Vec<_>>()
                .join("\n"),
        );
        if source.len() > 131072 {
            return None;
        }
        let mut plans = Plans {
            rules: Rules::extract(&mut source).ok()?,
            ..Default::default()
        };
        if source.split('}').any(|v| {
            v.split_once('{')
                .is_some_and(|(k, b)| k.len() > 1024 || k.split(',').count() > 64 || b.len() > 8192)
        }) {
            return None;
        }
        let sheet = StyleSheet::parse(&source);
        let remaining = Cell::new(1_000_000usize);
        let mut out = Vec::new();
        let mut offset = 0;
        let mut count = 0;
        for node in doc.descendants().filter(|n| {
            matches!(
                n.tag_name().name(),
                "path" | "rect" | "circle" | "ellipse" | "polyline" | "polygon" | "line"
            )
        }) {
            let sequences = node
                .children()
                .filter(|n| n.is_element() && !n.attributes().any(|a| a.name() == "href"))
                .filter_map(sequence)
                .take(16)
                .collect::<Vec<_>>();
            let mut css = Animations::default();
            if !plans.rules.0.is_empty() {
                let el = Shape(node, &remaining);
                let inline = normalize(node.attribute("style").unwrap_or(""));
                remaining.set(
                    remaining
                        .get()
                        .checked_sub(sheet.rules.len() + inline.len())?,
                );
                for d in sheet
                    .rules
                    .iter()
                    .filter(|r| r.selector.matches(&el))
                    .flat_map(|r| r.declarations.iter().cloned())
                    .chain(DeclarationTokenizer::from(inline.as_str()))
                {
                    remaining.set(remaining.get().checked_sub(d.value.len() + 1)?);
                    if d.name.starts_with("animation") {
                        css.declaration(d.name, &d.value.trim().replace('\u{e000}', ")"));
                    }
                }
                if remaining.get() == 0 {
                    return None;
                }
            }
            if sequences.is_empty() && css.0.is_empty() {
                continue;
            }
            count += sequences.iter().map(|s| s.values.len()).sum::<usize>();
            if count > 4096 || plans.shapes.len() >= 256 {
                return None;
            }
            let id = if let Some(id) = node.attribute("id") {
                id.to_owned()
            } else {
                let start = node.range().start + 1;
                let pos = start + text[start..].find(|c: char| c.is_whitespace() || c == '>')?;
                let id = format!("micron-smil-{start}");
                out.extend_from_slice(&bytes[offset..pos]);
                out.extend_from_slice(format!(" id=\"{id}\"").as_bytes());
                offset = pos;
                id
            };
            plans
                .shapes
                .insert(id, (sequences, css, node.attribute("id").is_none()));
        }
        if plans.shapes.is_empty() {
            return None;
        }
        out.extend_from_slice(&bytes[offset..]);
        Some((Self(Arc::new(plans)), out))
    }

    pub(in crate::import) fn apply(
        &self,
        l: &mut Layer,
        scale: [f32; 2],
        budget: &Cell<usize>,
    ) -> Result<()> {
        let Some((sequences, css, anonymous)) = self.0.shapes.get(&l.name) else {
            return Ok(());
        };
        let mut rules = Rules::default();
        let mut animations = Animations::default();
        for (i, seq) in sequences.iter().enumerate() {
            let mut frames = vec![];
            for (pct, value) in &seq.values {
                let v = match seq.property {
                    "translate" => {
                        let mut parts = value
                            .split(|c: char| c == ',' || c.is_whitespace())
                            .filter(|v| !v.is_empty());
                        let Some(x) = parts.next().and_then(number) else {
                            break;
                        };
                        let Some(y) = number(parts.next().unwrap_or("0")) else {
                            break;
                        };
                        if parts.next().is_some() {
                            break;
                        }
                        format!("{}px {}px", x * scale[0], y * scale[1])
                    }
                    "border-width" => {
                        let Some(n) = px(value) else { break };
                        format!("{}px", n * scale[0].min(scale[1]))
                    }
                    "rotate" if number(value).is_none() => break,
                    _ => value.clone(),
                };
                if property(&mut Key::from_layer(l, 0), seq.property, &v).is_none() {
                    break;
                }
                frames.push((vec![*pct], format!("{}:{v}", seq.property)));
            }
            if frames.len() != seq.values.len() {
                continue;
            }
            let mut a = seq.timing.clone();
            a.name = i.to_string();
            rules.0.insert(a.name.clone(), frames);
            animations.0.push(a);
        }
        animations.apply(l, &Font::default(), &rules, budget)?;
        if !css.0.is_empty() {
            let previous = std::mem::take(&mut l.style.keys);
            css.apply(l, &Font::default(), &self.0.rules, budget)?;
            let mask = l.style.keys.iter().fold(0u32, |m, k| m | 1 << k.track);
            l.style
                .keys
                .extend(previous.into_iter().filter(|k| mask & (1 << k.track) == 0));
            l.style.keys.sort_by_key(|k| (k.ms, k.track));
        }
        if *anonymous {
            l.name = "Vector".into()
        }
        Ok(())
    }
}
