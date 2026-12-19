use crate::*;
use commands::Document;
// Camera, current page and selection are local. Compare shared fields in place.
pub(crate) fn differs(ed: Editor, d: &Document) -> bool {
    ed.layers.with(|l| l != &d.layers)
        || ed.order.with(|o| o != &d.order)
        || ed.pages.with(|p| p != &d.pages)
        || ed.backgrounds.with(|bg| bg != &d.backgrounds)
        || ed.title.with(|t| t != &d.title)
        || ed.collections.with(|v| v != &d.collections)
        || ed.vars.with(|v| v != &d.variables)
}
pub(crate) fn snapshot(ed: Editor) -> Document {
    let mut doc = ed.snapshot();
    doc.page = 0;
    doc.selection.clear();
    doc
}
/// Keep review bounded and never serialize bitmap payloads into the inspector.
pub(crate) fn differences(current: &Document, other: &Document) -> String {
    let mut lines = vec![];
    let mut count = 0;
    // ZIP versions may compact slots. Prefer stable identities within the same archive.
    let stable = current.archive_id != 0
        && current.archive_id == other.archive_id
        && current
            .layers
            .iter()
            .chain(&other.layers)
            .all(|l| l.archive_id != 0);
    let ids = other
        .layers
        .iter()
        .enumerate()
        .filter(|(_, l)| stable && l.archive_id != 0)
        .map(|(i, l)| (l.archive_id, i))
        .collect::<std::collections::HashMap<_, _>>();
    let stable = stable
        && ids.len() == other.layers.len()
        && current
            .layers
            .iter()
            .map(|l| l.archive_id)
            .collect::<std::collections::HashSet<_>>()
            .len()
            == current.layers.len();
    let mut matched = 0;
    for (i, a) in current.layers.iter().enumerate() {
        let index = if stable && a.archive_id != 0 {
            ids.get(&a.archive_id).copied()
        } else {
            Some(i)
        };
        let Some(b) = index.and_then(|j| other.layers.get(j)) else {
            continue;
        };
        matched += 1;
        if a == b {
            continue;
        }
        count += 1;
        if lines.len() >= 24 {
            continue;
        }
        let mut fields = vec![];
        if a.name != b.name {
            fields.push("name");
        }
        if (0..4).any(|j| a.exact(j) != b.exact(j)) || a.angle != b.angle {
            fields.push("geometry");
        }
        if a.fill != b.fill || a.filled != b.filled {
            fields.push("fill");
        }
        if a.stroke != b.stroke
            || a.style.stroke_color != b.style.stroke_color
            || a.style.weight != b.style.weight
        {
            fields.push("stroke");
        }
        if a.radius != b.radius {
            fields.push("radius");
        }
        if a.opacity != b.opacity {
            fields.push("opacity");
        }
        if (
            a.shadow,
            a.style.blur,
            a.style.spread,
            a.style.strength,
            a.style.tint,
            a.style.offset_x,
            a.style.offset_y,
        ) != (
            b.shadow,
            b.style.blur,
            b.style.spread,
            b.style.strength,
            b.style.tint,
            b.style.offset_x,
            b.style.offset_y,
        ) {
            fields.push("effects");
        }
        if a.content != b.content {
            fields.push("text");
        }
        if a.style.keys != b.style.keys {
            fields.push("motion");
        }
        if a.interaction != b.interaction || a.target != b.target {
            fields.push("prototype");
        }
        if a.bindings != b.bindings || a.variable_mode != b.variable_mode {
            fields.push("bindings");
        }
        if fields.is_empty() {
            fields.push("other properties");
        }
        // Only include bounded scalar values; never stringify text or image payloads.
        let mut values = Vec::new();
        if a.fill != b.fill {
            values.push(format!("#{:06X} → #{:06X}", a.fill, b.fill));
        }
        if a.style.stroke_color != b.style.stroke_color {
            values.push(format!(
                "stroke #{:06X} → #{:06X}",
                a.style.stroke_color, b.style.stroke_color
            ));
        }
        for (label, before, after) in [
            ("radius", a.radius, b.radius),
            ("opacity", a.opacity, b.opacity),
            ("weight", a.style.weight, b.style.weight),
            ("blur", a.style.blur, b.style.blur),
            ("spread", a.style.spread, b.style.spread),
            ("strength", a.style.strength, b.style.strength),
        ] {
            if before != after {
                values.push(format!("{label} {before} → {after}"));
            }
        }
        for (axis, label) in ["X", "Y", "W", "H"].into_iter().enumerate() {
            if a.exact(axis) != b.exact(axis) {
                values.push(format!("{label} {} → {}", a.exact(axis), b.exact(axis)))
            }
        }
        let extra = if values.is_empty() {
            String::new()
        } else {
            format!("\n  {}", values.join(" · "))
        };
        lines.push(format!(
            "#{i} {} · {}{extra}",
            a.name.chars().take(30).collect::<String>(),
            fields.join(", ")
        ));
    }
    let mut summary = format!(
        "Layers +{} / −{} · {count} changed",
        other.layers.len() - matched,
        current.layers.len() - matched
    );
    for (changed, name) in [
        (
            current.collections != other.collections || current.variables != other.variables,
            "variables",
        ),
        (current.pages != other.pages, "pages"),
        (current.backgrounds != other.backgrounds, "backgrounds"),
        (current.order != other.order, "stacking"),
        (current.title != other.title, "title"),
    ] {
        if changed {
            summary.push_str(" · ");
            summary.push_str(name)
        }
    }
    for line in lines {
        summary.push('\n');
        summary.push_str(&line)
    }
    summary
}

#[test]
fn review_tracks_compacted_layer_ids_and_redacts_content() {
    let mut old = Document::blank();
    old.archive_id = 42;
    for id in 1..=2 {
        let mut l = Layer::new("Card", 0);
        l.archive_id = id;
        old.layers.push(l)
    }
    let mut next = old.clone();
    next.layers.remove(0);
    next.layers[0].fill = 0x102030;
    next.layers[0].content = "private text".into();
    next.layers[0].opacity = 40;
    let summary = differences(&old, &next);
    assert!(summary.contains("+0 / −1") && summary.contains("#1 Card · fill, opacity, text"));
    assert!(summary.contains("→ #102030") && summary.contains("opacity 100 → 40"));
    assert!(!summary.contains("private text"));
}
