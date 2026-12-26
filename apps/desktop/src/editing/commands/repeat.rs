use super::*;
use document::Repeat;

const MAX_PATTERN_LAYERS: usize = 4096;
pub(crate) fn count_limit(source_len: usize) -> i32 {
    (MAX_PATTERN_LAYERS / source_len.max(1)).min(100) as i32
}

// Repetitions share their source tree. Only explicit apply creates document IDs.
fn copies(source: &[Layer], group: &Layer, r: Repeat) -> Result<Vec<Layer>, &'static str> {
    let len = source.len();
    if len == 0 || r.count > count_limit(len) {
        return Err("Too many layers");
    }
    let mut out = Vec::new();
    let center = [
        group.exact(0) + group.exact(2) / 2. + r.dx as f64,
        group.exact(1) + group.exact(3) / 2. + r.dy as f64,
    ];
    for n in 1..r.count {
        let rotation = if r.radial {
            f64::from(r.angle) * f64::from(n) / f64::from(r.count)
        } else {
            0.
        };
        let (s, c) = rotation.to_radians().sin_cos();
        let angle = rotation.round() as i32;
        for l in source {
            let mut item = l.clone();
            let x = l.exact(0) + l.exact(2) / 2. - center[0];
            let y = l.exact(1) + l.exact(3) / 2. - center[1];
            let (dx, dy) = if r.radial {
                ((c - 1.) * x - s * y, s * x + (c - 1.) * y)
            } else {
                ((n * r.dx) as f64, (n * r.dy) as f64)
            };
            placement::translate(&mut item, [dx, dy]);
            item.angle = item.angle.saturating_add(angle);
            if r.radial {
                placement::rotate_keys(&mut item, angle, (s, c));
            }
            item.parent = item.parent.map(|p| p + (n as usize - 1) * len);
            out.push(item);
        }
    }
    Ok(out)
}
pub(crate) fn expand(layers: &mut Vec<Layer>) {
    for k in (0..layers.len()).rev() {
        let Some(r) = layers[k].repeat.take() else {
            continue;
        };
        let mut ids = Vec::new();
        for (i, l) in layers.iter().enumerate() {
            let mut parent = l.parent;
            for _ in 0..layers.len() {
                let Some(p) = parent else { break };
                if p == k {
                    ids.push(i);
                    break;
                }
                parent = layers[p].parent;
            }
        }
        let source = remap(layers, &ids);
        if let Ok(mut result) = copies(&source, &layers[k], r) {
            // Keep later siblings in front of the entire pattern.
            let start = ids.last().map_or(k + 1, |id| id + 1);
            for l in layers.iter_mut() {
                if let Some(p) = &mut l.parent
                    && *p >= start
                {
                    *p += result.len();
                }
            }
            for l in &mut result {
                l.parent = Some(l.parent.map_or(k, |p| p + start));
            }
            layers.splice(start..start, result);
        }
    }
}
fn remap(ls: &[Layer], ids: &[usize]) -> Vec<Layer> {
    let map: std::collections::HashMap<_, _> =
        ids.iter().enumerate().map(|(i, &id)| (id, i)).collect();
    ids.iter()
        .map(|&id| {
            let mut l = ls[id].clone();
            l.parent = l.parent.and_then(|p| map.get(&p).copied());
            l
        })
        .collect()
}
impl Editor {
    pub(crate) fn wrap_transform(self, radial: bool) {
        if self.roots().is_empty() {
            return;
        }
        let limit = count_limit(self.branch().len());
        if limit < 2 {
            self.notify("Too many layers");
            return;
        }
        let before = self.snapshot();
        let name = self.next_layer_name(tr("Transform"));
        if let Err(reason) = self.try_wrap_layers(false, true, None, false) {
            self.notify(reason);
            return;
        }
        let i = self.selected.get().unwrap();
        if let Err(reason) = self.layer_transaction(before, || {
            self.layers.update(|ls| {
                let g = &mut ls[i];
                g.name = name;
                g.repeat = Some(Repeat {
                    radial,
                    count: limit.min(3),
                    dx: (g.w + 16).min(100000),
                    dy: 0,
                    angle: 360,
                });
            })
        }) {
            self.notify(reason)
        }
    }
    pub(crate) fn repeat_layers(self, i: usize, visible: bool) -> Result<Vec<Layer>, &'static str> {
        let g = self.get(i);
        let r = g.repeat.ok_or("Select a group")?;
        let ids = self
            .branch_of(vec![i])
            .into_iter()
            .filter(|&j| j != i && (!visible || self.visible(j)))
            .collect::<Vec<_>>();
        let mut source = self.layers.with(|ls| remap(ls, &ids));
        // Live previews need the nested artwork. Apply retains editable subgroups.
        if visible && source.iter().any(|l| l.repeat.is_some()) {
            expand(&mut source);
        }
        copies(&source, &g, r)
    }
    pub(crate) fn apply_repeat(self, i: usize) -> Result<(), &'static str> {
        if self.get(i).locked || self.ancestors_match(i, |_, p| p.locked || p.instance) {
            return Err("Selection is locked");
        }
        let mut copies = self.repeat_layers(i, false)?;
        let before = self.snapshot();
        let ids = document::insertion_slots(before.layers.len(), &before.order, copies.len())
            .ok_or("Too many layers")?;
        let original: std::collections::HashMap<_, _> = self
            .branch_of(vec![i])
            .into_iter()
            .filter(|&j| j != i)
            .enumerate()
            .map(|(pos, id)| (id, pos))
            .collect();
        let mut names = names::Names::collect(
            self.page_ids()
                .iter()
                .map(|&j| before.layers[j].name.as_str()),
        );
        for (n, l) in copies.iter_mut().enumerate() {
            let start = n / original.len() * original.len();
            let linked = |id| original.get(&id).map_or(id, |&pos| ids[start + pos]);
            l.target = l.target.map(linked);
            l.source = l.source.map(linked);
            l.master_part = l.master_part.map(linked);
            if l.parent.is_none() {
                l.name = names.next(&l.name);
            }
            l.parent = Some(l.parent.map_or(i, |p| ids[p]));
            l.archive_id = project::archive::fresh();
        }
        self.layer_transaction(before, || {
            self.layers.update(|ls| {
                ls[i].repeat = None;
                for (j, l) in ids.iter().copied().zip(copies) {
                    if j == ls.len() { ls.push(l) } else { ls[j] = l }
                }
            });
            self.order.update(|order| order.extend(ids));
        })
    }
}

#[test]
fn animated_repeat_carries_linear_and_radial_motion() {
    let mut l = Layer::new("Tile", 0);
    (l.x, l.y, l.w, l.h) = (10, 20, 20, 20);
    let mut key = document::Key::from_layer(&l, 0);
    key.x += 8;
    l.style.keys.push(key);
    let mut r = Repeat {
        radial: false,
        count: 4,
        dx: 25,
        dy: -12,
        angle: 360,
    };
    let source = std::slice::from_ref(&l);
    let linear = copies(source, &l, r).unwrap();
    let k = linear[2].style.keys[0];
    assert_eq!((k.x, k.y), (93, -16));
    r.radial = true;
    let radial = copies(source, &l, r).unwrap();
    let k = radial[0].style.keys[0];
    assert_eq!((k.x - radial[0].x, k.y - radial[0].y, k.angle), (0, 8, 90));
    assert_eq!(l.style.keys[0], key);
}

#[test]
fn animated_repeat_preserves_full_turns_and_pose_size() {
    let mut l = Layer::new("Spin", 0);
    (l.x, l.y, l.w, l.h) = (10, 20, 20, 20);
    let mut key = document::Key::from_layer(&l, 0);
    l.style.keys.push(key);
    key.ms = 1000;
    key.angle = 720;
    key.w = 40;
    l.style.keys.push(key);
    let r = Repeat {
        radial: true,
        count: 4,
        dx: 0,
        dy: 0,
        angle: 360,
    };
    let layers = copies(std::slice::from_ref(&l), &l, r).unwrap();
    let mid = crate::motion::pose_at(&layers, &layers[0], 500);
    assert_eq!(mid.angle, 450);
    assert_eq!((mid.x, mid.y, mid.w), (5, 20, 30));
}
