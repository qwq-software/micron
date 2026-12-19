//! Resolve only the inspected layer's bindings. Never include unrelated tokens
//! or values from inactive modes in the handoff.
use super::*;
use std::collections::{HashMap, HashSet};

#[derive(serde::Serialize)]
pub(in crate::interface::menu) struct Binding {
    field: String,
    collection: String,
    mode: Option<String>,
    chain: Vec<String>,
    name: String,
    value: String,
}

fn identifier(v: &document::Variable) -> String {
    let name = v
        .name
        .split(|c: char| !c.is_alphanumeric() && c != '_')
        .filter(|word| !word.is_empty())
        .collect::<Vec<_>>()
        .join("-");
    if name.is_empty() {
        format!("--token-{}", v.id)
    } else {
        format!("--{name}")
    }
}

pub(in crate::interface::menu) fn apply(
    spec: &mut Handoff,
    l: &Layer,
    vars: &[document::Variable],
    mode: Option<&str>,
) {
    if l.bindings.is_empty() {
        return;
    }
    let by_id: HashMap<_, _> = vars.iter().map(|v| (v.id, v)).collect();
    let mut names = HashSet::new();
    let mut keys = HashMap::new();
    for v in vars {
        let mut key = identifier(v);
        if !names.insert(key.clone()) {
            key.push_str(&format!("-{}", v.id));
            while !names.insert(key.clone()) {
                key.push('_')
            }
        }
        keys.insert(v.id, key);
    }
    for (field, id) in &l.bindings {
        let Some(first) = by_id.get(id).filter(|v| v.property() == field) else {
            continue;
        };
        let mut current = *first;
        let mut chain = vec![];
        let mut seen = HashSet::new();
        let mut mode_name = None;
        while seen.insert(current.id) {
            chain.push(current.name.clone());
            let mut next = current.alias;
            if let Some(m) = &current.modes {
                if let Some((name, (_, alias))) = mode.and_then(|n| m.other.get_key_value(n)) {
                    mode_name = Some(name.clone());
                    next = *alias;
                } else {
                    mode_name = Some(m.active.clone())
                }
            }
            let Some(target) = next.and_then(|id| by_id.get(&id)) else {
                break;
            };
            current = target;
        }
        let key = &keys[id];
        let (property, value) = match field.as_str() {
            "Fill" if l.filled && l.style.bitmap.is_none() && l.style.gradient == 0 => (
                if l.kind == 4 {
                    "color"
                } else if l.has_vector_path() {
                    "fill"
                } else {
                    "background"
                },
                css_color(l.fill, l.style.alpha),
            ),
            "Radius" if l.style.corners.is_none() && l.kind != 7 => {
                ("border-radius", format!("{}px", l.radius))
            }
            "Font Size" if l.kind == 4 => ("font-size", format!("{}px", l.font_size)),
            "Weight" if l.kind == 4 => ("font-weight", l.weight().to_string()),
            "Line Height" if l.kind == 4 => ("line-height", format!("{}px", l.leading())),
            "Height" => ("height", format!("{}px", l.exact(3))),
            "Stroke" if l.stroke && l.has_vector_path() => {
                ("stroke-width", format!("{}px", l.style.weight))
            }
            "Stroke" if l.stroke => (
                [
                    "border",
                    "border-top",
                    "border-right",
                    "border-bottom",
                    "border-left",
                ][l.style.stroke_side],
                format!("{}px", l.style.weight),
            ),
            "Space" if l.style.container && !l.auto_gap() => ("gap", format!("{}px", l.gap)),
            _ => continue,
        };
        let reference = format!("var({key}, {value})");
        let declaration = format!("{property}: ");
        let mut css = String::new();
        for line in spec.css.lines() {
            if let Some(rest) = line.strip_prefix(&declaration) {
                let mut values = rest
                    .trim_end_matches(';')
                    .split_whitespace()
                    .collect::<Vec<_>>();
                let index = usize::from(property == "gap" && l.flow != 1);
                if values.get(index) == Some(&value.as_str())
                    && (field != "Fill" || l.style.alpha == 100)
                {
                    values[index] = &reference;
                }
                css += &format!("{declaration}{};\n", values.join(" "));
            } else {
                css.push_str(line);
                css.push('\n')
            }
        }
        if property == "border-radius" && l.radius == 0 {
            css += &format!("border-radius: {reference};\n");
        }
        spec.css = css;
        spec.variables.push(Binding {
            field: field.clone(),
            collection: first.collection.clone(),
            mode: mode_name,
            chain,
            name: key.clone(),
            value,
        });
    }
}

pub(super) fn hint(name: &str, spec: &Handoff, rem: bool) -> Option<View> {
    let b = spec.variables.iter().find(|b| b.name == name)?;
    let value = if rem && b.value.ends_with("px") {
        format!("{} ({})", rem_css(&b.value).trim(), b.value)
    } else {
        b.value.clone()
    };
    let mut title = b.collection.clone();
    if let Some(mode) = &b.mode {
        title.push_str(" / ");
        title.push_str(mode)
    }
    Some(
        view()
            .bg(rgb(MENU_BG))
            .rounded(px(5.))
            .px(px(8.))
            .py(px(6.))
            .shadow_xs()
            .max_w(px(320.))
            .gap(px(3.))
            .child(
                text(value)
                    .test_id("inspect-token-value")
                    .font_family("JetBrains Mono")
                    .text_size(px(12.))
                    .text_color(rgb(PAPER)),
            )
            .child(
                text(format!("{title} · {}", b.chain.join(" → ")))
                    .text_size(px(11.))
                    .text_color(rgb(PAPER)),
            ),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn inherited_mode_resolves_alias_and_css_fallback() {
        let (mut doc,_)=micron_html::import::read(br#"<style>:root{--base:#abc;--accent:var(--base);--pad:12px}</style><main><div style="background:var(--accent);border-radius:var(--pad)"></div></main>"#,None).unwrap();
        let id = doc.layers[2].bindings["Fill"];
        for v in &mut doc.variables {
            let value = if v.property() == "Fill" {
                "112233"
            } else {
                "16"
            };
            v.modes = Some(document::Modes {
                active: "Day".into(),
                other: [("Night".into(), (value.into(), v.alias))].into(),
            });
        }
        doc.layers[1].variable_mode = Some("Night".into());
        variables::scoped_values(&mut doc.layers, &doc.variables, &doc.backgrounds);
        let l = &doc.layers[2];
        let mut spec = describe(l, None);
        apply(
            &mut spec,
            l,
            &doc.variables,
            variables::inherited_mode(&doc.layers, &doc.backgrounds, 2),
        );
        let fill = spec.variables.iter().find(|b| b.field == "Fill").unwrap();
        assert_eq!(fill.value, "#112233");
        assert_eq!(
            spec.variables
                .iter()
                .find(|b| b.name == "--pad")
                .unwrap()
                .value,
            "16px"
        );
        assert_eq!(fill.mode.as_deref(), Some("Night"));
        assert_eq!(fill.chain, ["accent", "base"]);
        assert!(spec.css.contains("background: var(--accent, #112233);"));
        assert!(rem_css(&spec.css).contains("border-radius: var(--pad, 1rem);"));
        let json = serde_json::to_string(&spec).unwrap();
        assert!(!json.contains("AABBCC"));
        doc.variables.iter_mut().find(|v| v.id == id).unwrap().name = "x); color: red; /*".into();
        let mut spec = describe(l, None);
        apply(&mut spec, l, &doc.variables, Some("Night"));
        assert!(spec.css.contains("var(--x-color-red, #112233)"));
    }
}
