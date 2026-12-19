//! Instances inherit the master's tree. Never emit materialized parts twice.
use super::*;
use micron_document::document::MAX_LAYERS;

fn children(d: &Document) -> Vec<Vec<usize>> {
    let mut lists = vec![vec![]; d.layers.len()];
    for &i in &d.order {
        if let Some(p) = d.layers[i].parent {
            lists[p].push(i)
        }
    }
    lists
}

#[derive(Default)]
pub(super) struct Plan {
    pub linked: HashMap<usize, usize>,
    pub inherited: HashSet<usize>,
}

impl Plan {
    pub fn new(d: &Document) -> Self {
        let mut plan = Self::default();
        let children = children(d);
        let active: HashSet<_> = d.order.iter().copied().collect();
        let targets: HashSet<_> = d.order.iter().filter_map(|&i| d.layers[i].target).collect();
        // Overrides need an explicit symbol override map. Keep those instances
        // as ordinary editable frames so their local edits remain visible.
        'instances: for &index in &d.order {
            let l = &d.layers[index];
            let Some(source) = l.source else { continue };
            if !l.instance
                || l.kind != 1
                || !active.contains(&source)
                || d.layers[source].kind != 1
                || !l.overrides.is_empty()
                || l.master_part.is_some()
            {
                continue;
            }
            let mut pending = vec![(index, source)];
            let mut parts = vec![];
            while let Some((copy, original)) = pending.pop() {
                if children[copy].len() != children[original].len() {
                    continue 'instances;
                }
                for (&i, &j) in children[copy].iter().zip(&children[original]) {
                    let child = &d.layers[i];
                    if child.master_part != Some(j)
                        || child.instance
                        || child.component
                        || !child.overrides.is_empty()
                        || targets.contains(&i)
                        || child.target.is_some()
                        || !child.style.keys.is_empty()
                    {
                        continue 'instances;
                    }
                    parts.push(i);
                    pending.push((i, j));
                }
            }
            plan.linked.insert(index, source);
            plan.inherited.extend(parts);
        }
        plan
    }
}

// An override path names the nested instances followed by the target layer.
// Unresolved library paths remain in the source document for native export.
pub(super) fn apply_override(l: &mut Layer, v: &V) -> Result<()> {
    if let Some(name) = field(v, "name").as_str() {
        l.name = name.into();
        l.overrides.insert("name".into());
    }
    if let Some(text) = field(field(v, "textData"), "characters").as_str() {
        l.content = text.into();
        l.overrides.insert("content".into());
    }
    if let Some(vis) = field(v, "visible").as_bool() {
        l.visible = vis;
        l.overrides.insert("visible".into());
    }
    if let Some(opacity) = field(v, "opacity").as_f32() {
        l.opacity = (opacity * 100.).round() as i32;
        l.overrides.insert("opacity".into());
    }
    if let Some(radius) = field(v, "cornerRadius").as_f32() {
        l.radius = radius.round() as i32;
        l.overrides.insert("radius".into());
    }
    for (key, name) in [("fillPaints", "fill"), ("strokePaints", "stroke")] {
        let Some(paints) = field(v, key).as_array() else {
            continue;
        };
        let mut visible = false;
        if let Some(p) = paints.first() {
            if str_at(p, "type") != "SOLID" {
                continue;
            }
            let c = field(p, "color");
            let alpha = (100. * num(p, "opacity", 1.) * num(c, "a", 1.)).round() as i32;
            if name == "fill" {
                l.fill = color(c)?;
                l.style.alpha = alpha;
                l.style.gradient = 0;
            } else {
                l.style.stroke_color = color(c)?;
                l.style.stroke_alpha = alpha;
            }
            visible = flag(p, "visible", true);
        }
        if name == "fill" {
            l.filled = visible
        } else {
            l.stroke = visible
        }
        l.overrides.insert(name.into());
    }
    if v.get("effects").is_some() {
        let mut fx = Layer::new("", 0);
        appearance::Assets::new(&[]).apply(v, &mut fx)?;
        l.shadow = false;
        l.style.extra_effects.clear();
        l.apply_effect_style(&fx.effect_stack());
        l.overrides.insert("shadow".into());
    }
    Ok(())
}

pub(super) fn expand(
    d: &mut Document,
    instances: Vec<(usize, Id, &V)>,
    indices: &HashMap<Id, usize>,
) -> Result<()> {
    if instances.is_empty() {
        return Ok(());
    }
    let children = children(d);
    let mut extra = HashMap::new();
    let mut overrides = HashMap::new();
    for &(i, reference, symbol) in &instances {
        if let Some(&source) = indices.get(&reference) {
            if !d.layers[source].component {
                return Err(INVALID);
            }
            d.layers[i].source = Some(source);
        }
        for v in field(symbol, "symbolOverrides")
            .as_array()
            .into_iter()
            .flatten()
        {
            let Some(ids) = field(field(v, "guidPath"), "guids").as_array() else {
                continue;
            };
            if ids.is_empty() || ids.len() > 100 {
                continue;
            }
            let Some(path) = ids
                .iter()
                .map(|g| indices.get(&identifier(g).ok()?).copied())
                .collect::<Option<Vec<_>>>()
            else {
                continue;
            };
            if path.len() == 1 && Some(path[0]) == d.layers[i].source {
                apply_override(&mut d.layers[i], v)?;
            } else {
                overrides
                    .entry(i)
                    .or_insert_with(HashMap::new)
                    .insert(path, v);
            }
        }
    }
    for (i, _, _) in instances {
        let Some(source) = d.layers[i].source else {
            continue;
        };
        if !children[i].is_empty() {
            continue;
        }
        let mut parts = vec![];
        let mut pending = vec![(source, i, vec![i], 0)];
        while let Some((original, copy, path, depth)) = pending.pop() {
            let dx = d.layers[copy].exact(0) - d.layers[original].exact(0);
            let dy = d.layers[copy].exact(1) - d.layers[original].exact(1);
            for &j in &children[original] {
                if d.layers.len() >= MAX_LAYERS || depth >= 100 {
                    return Err("FIG document too complex");
                }
                if path.contains(&j) {
                    return Err(INVALID);
                }
                let mut part = d.layers[j].clone();
                part.component = false;
                part.parent = Some(copy);
                part.page = d.layers[i].page;
                part.master_part = Some(j);
                part.translate_precise(dx, dy);
                let mut target = path.clone();
                target.push(j);
                // Inner defaults first, enclosing instance overrides last.
                for pos in (0..path.len()).rev() {
                    if let Some(v) = overrides
                        .get(&path[pos])
                        .and_then(|m| m.get(&target[pos + 1..]))
                    {
                        apply_override(&mut part, v)?;
                    }
                }
                let k = d.layers.len();
                if let Some(master) = part.source {
                    pending.push((master, k, target, depth + 1));
                } else if !children[j].is_empty() {
                    pending.push((j, k, path.clone(), depth + 1));
                }
                d.layers.push(part);
                parts.push(k);
            }
        }
        extra.insert(i, parts);
    }
    let mut order = Vec::with_capacity(d.layers.len());
    for &i in &d.order {
        order.push(i);
        if let Some(parts) = extra.remove(&i) {
            order.extend(parts);
        }
    }
    d.order = order;
    Ok(())
}

#[test]
fn forward_symbol_links_do_not_duplicate_children() {
    let mut d = Document::blank();
    let mut master = Layer::new("Main", 0);
    master.kind = 1;
    master.component = true;
    let mut item = Layer::new("Part", 0);
    item.parent = Some(0);
    let mut copy = master.clone();
    copy.component = false;
    copy.instance = true;
    copy.source = Some(0);
    copy.x += 145;
    let mut child = item.clone();
    child.master_part = Some(1);
    child.parent = Some(2);
    child.x += 145;
    d.layers = vec![master, item, copy, child];
    d.order = vec![2, 3, 0, 1];
    let result = import(&export(&d).unwrap()).unwrap();
    assert_eq!(result.layers.len(), 4);
    assert_eq!(result.layers[0].source, Some(1));
    assert!(result.layers[1].component);
    assert_eq!(result.layers[3].master_part, Some(2));
    assert_eq!(result.layers[3].parent, Some(0));
    assert_eq!(result.layers[3].x, 145);
}

#[test]
#[ignore = "large generated component exchange"]
fn large_component_exchange() {
    // Keep the wire document small while exercising six-digit expanded trees.
    const PARTS: usize = 320;
    const COPIES: usize = 352;
    let mut doc = Document::blank();
    let mut master = Layer::new("Card", 0);
    master.kind = 1;
    master.component = true;
    doc.layers.push(master);
    for n in 0..PARTS {
        let mut item = Layer::new("Tile", 0);
        item.kind = 2;
        item.parent = Some(0);
        item.x = (n % 20) as i32;
        item.y = (n / 20) as i32;
        doc.layers.push(item);
    }
    for _ in 0..COPIES {
        let parent = doc.layers.len();
        let mut instance = doc.layers[0].clone();
        instance.component = false;
        instance.instance = true;
        instance.source = Some(0);
        doc.layers.push(instance);
        for n in 1..=PARTS {
            let mut child = doc.layers[n].clone();
            child.master_part = Some(n);
            child.parent = Some(parent);
            doc.layers.push(child);
        }
    }
    doc.order = (0..doc.layers.len()).collect();
    let bytes = export(&doc).unwrap();
    drop(doc);
    let reopened = import(&bytes).unwrap();
    assert_eq!(reopened.layers.len(), (PARTS + 1) * (COPIES + 1));
    assert_eq!(
        reopened
            .layers
            .iter()
            .filter(|l| l.master_part.is_some())
            .count(),
        PARTS * COPIES
    );
    assert!(export(&reopened).unwrap() == bytes);
}
