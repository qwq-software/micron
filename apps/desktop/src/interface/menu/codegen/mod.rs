use super::*;
use document::behavior::{BehaviorKind as Kind, ComponentBehavior};

fn literal(s: &str) -> String {
    serde_json::Value::String(s.to_owned())
        .to_string()
        .replace('<', "\\u003c")
}

pub(crate) fn component(ed: Editor, i: usize, css: &str, format: usize) -> String {
    if format == 2 {
        return tailwind::render(css);
    }
    let l = ed.get(i);
    let behavior = l.style.behavior.as_ref();
    let (label, initial, options) = if let Some(b) = behavior {
        let (slots, label, initial) = prototype::controls::bindings(ed, i, &l, b);
        (
            label,
            initial,
            slots.into_iter().map(|s| s.name).collect::<Vec<_>>(),
        )
    } else {
        let label = ed
            .children_of(i)
            .into_iter()
            .find_map(|id| {
                let child = ed.get(id);
                (child.visible && child.kind == 4).then(|| child.content.clone())
            })
            .unwrap_or_else(|| l.name.clone());
        (label, String::new(), vec![])
    };
    if format == 1 {
        vue::render(css, behavior, &label, &initial, &options)
    } else {
        react::generate(css, behavior, &label, &initial, &options)
    }
}

mod react;
mod tailwind;
mod vue;
pub(crate) const FORMATS: [&str; 3] = ["React", "Vue", "Tailwind"];
pub(crate) const COPY: [&str; 3] = ["Copy React", "Copy Vue", "Copy Tailwind"];

fn declarations(css: &str) -> std::collections::BTreeMap<&str, &str> {
    let mut result = std::collections::BTreeMap::new();
    for line in css
        .lines()
        .take_while(|line| !line.trim_start().starts_with("@keyframes"))
    {
        let Some((name, value)) = line.trim().trim_end_matches(';').split_once(": ") else {
            continue;
        };
        if !name.starts_with(|c: char| c.is_ascii_lowercase())
            || !name.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'-')
        {
            continue;
        }
        result.insert(name, value);
    }
    result
}

#[test]
fn vue_escapes_document_strings() {
    for kind in Kind::ALL {
        let mut b = ComponentBehavior::new(kind);
        b.group = "</script>".into();
        let source = vue::render(
            "background: var(--surface);\nwidth: 100%;",
            Some(&b),
            "</script>{{danger}}",
            "1",
            &["A".into(), "</script>".into()],
        );
        assert_eq!(source.matches("</script>").count(), 1);
        assert!(source.contains("var(--surface)") && source.contains("defineProps"));
    }
}
