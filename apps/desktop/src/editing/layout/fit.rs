use super::*;

// Freeform children use world coordinates. Moving the frame's edges must
// leave the children's coordinates intact, even for constrained descendants.
fn content_bounds(ls: &[Layer], ids: &[usize]) -> Option<[f64; 4]> {
    let [x, y, w, h] = extent(ids.iter().map(|&i| &ls[i]).filter(|l| l.visible))?;
    if [x, y].iter().any(|n| n.round().abs() >= 10_000_000.) {
        return None;
    }
    Some([x, y, w, h].map(numeric::thousandths))
}

// Page IDs are in parent-first paint order. A clipping frame contributes its
// own extent, so nothing behind that clip can enlarge the page's viewport.
pub(crate) fn view_bounds(
    ls: &[Layer],
    ids: &[usize],
    page: bool,
    visibility: CanvasVisibility,
) -> Option<[f64; 4]> {
    if !page {
        return extent(ids.iter().filter_map(|&i| ls.get(i)));
    }
    let mut suppressed = vec![false; ls.len()];
    extent(ids.iter().filter_map(|&i| {
        let layer = ls.get(i)?;
        let hidden = (!visibility.include_hidden && !layer.visible)
            || layer
                .parent
                .is_some_and(|p| suppressed.get(p).copied().unwrap_or(true));
        suppressed[i] = hidden || (layer.clip && !visibility.ignore_clips);
        (!hidden).then_some(layer)
    }))
}

pub(crate) fn world_edges(l: &Layer) -> [f64; 4] {
    frame_edges(std::array::from_fn(|a| l.exact(a)), l.angle)
}

pub(crate) fn frame_edges([x, y, w, h]: [f64; 4], angle: i32) -> [f64; 4] {
    let (s, c) = match angle.rem_euclid(180) {
        0 => (0., 1.),
        90 => (1., 0.),
        a => (a as f64).to_radians().sin_cos(),
    };

    let dx = (w * c.abs() + h * s.abs() - w) / 2.;
    let dy = (w * s.abs() + h * c.abs() - h) / 2.;
    [x - dx, y - dy, x + w + dx, y + h + dy]
}

pub(super) fn extent<'a>(layers: impl Iterator<Item = &'a Layer>) -> Option<[f64; 4]> {
    let mut low = [f64::INFINITY; 2];
    let mut high = [f64::NEG_INFINITY; 2];
    for child in layers {
        let edges = world_edges(child);
        for a in 0..2 {
            low[a] = low[a].min(edges[a]);
            high[a] = high[a].max(edges[a + 2]);
        }
    }
    low[0]
        .is_finite()
        .then_some([low[0], low[1], high[0] - low[0], high[1] - low[1]])
}

impl Editor {
    pub fn resize_to_fit(self) {
        let Some(i) = self.selected.get() else { return };
        let before = self.get(i);
        if !self.others.get().is_empty()
            || before.locked
            || before.is_group
            || !matches!(before.kind, 1 | 5)
        {
            return;
        }
        let children = self.children_of(i);
        let bounds = self.layers.with(|ls| content_bounds(ls, &children));
        let Some([x, y, w, h]) = bounds else { return };
        if before.style.container {
            if !self.layers.with(|ls| {
                children
                    .iter()
                    .any(|&j| ls[j].visible && !ls[j].style.absolute)
            }) || before.style.sizing == [Hug; 2]
            {
                return;
            }
            self.checkpoint();
            self.layers.update(|ls| {
                for j in children {
                    if !ls[j].style.absolute && ls[j].style.sizing.contains(&Fill) {
                        ls[j].override_fields(|l| {
                            for size in &mut l.style.sizing {
                                if *size == Fill {
                                    *size = Fixed;
                                }
                            }
                        });
                    }
                }
                ls[i].override_fields(|l| {
                    l.style.sizing = [Hug; 2];
                    l.style.subpixels[2..].fill((0, 0));
                });
            });
        } else {
            let mut next = before.clone();
            next.override_fields(|l| {
                l.x = x.round() as i32;
                l.y = y.round() as i32;
                l.w = l.bounded(0, w.round() as i32);
                l.h = l.bounded(1, h.round() as i32);
                l.style.sizing = [Fixed; 2];
                for (a, v) in [x, y, w, h].into_iter().enumerate() {
                    l.set_fraction(a, v)
                }
            });
            if next == before {
                return;
            }
            self.checkpoint();
            self.layers.update(|ls| ls[i] = next);
        }
        self.motion.stop();
        self.relayout(None);
        self.sync_component(i, &before);
    }
}

#[test]
fn bounds_cover_rotation_fraction_and_ignore_hidden_children() {
    let mut child = Layer::new("child", 0);
    child.x = -12;
    child.set_fraction(0, -12.25);
    child.w = 40;
    child.h = 20;
    child.angle = 90;
    let mut hidden = Layer::new("hidden", 0);
    hidden.visible = false;
    let ls = [child, hidden];
    assert_eq!(content_bounds(&ls, &[0, 1]), Some([-2.25, -10., 20., 40.]));
    assert_eq!(content_bounds(&ls, &[1]), None);
}

#[test]
fn page_fit_respects_nested_clips_but_selection_can_focus_the_child() {
    let mut frame = Layer::new("Frame", 0);
    frame.w = 200;
    frame.h = 100;
    frame.clip = true;
    let mut child = Layer::new("Child", 0);
    child.parent = Some(0);
    child.clip = false;
    child.x = 5000;
    child.w = 60;
    child.h = 20;
    child.angle = 90;
    let mut grandchild = child.clone();
    grandchild.parent = Some(1);
    grandchild.x = 9000;
    let mut ls = [frame, child, grandchild];
    assert_eq!(
        view_bounds(&ls, &[0, 1, 2], true, Default::default()),
        Some([0., 0., 200., 100.])
    );
    let [x, _, w, h] = view_bounds(&ls, &[1], false, Default::default()).unwrap();
    assert_eq!([x, w.round(), h], [5020., 20., 60.]);
    let outlines = CanvasVisibility {
        ignore_clips: true,
        include_hidden: false,
    };
    assert_eq!(
        view_bounds(&ls, &[0, 1, 2], true, outlines).unwrap()[2],
        9040.
    );
    ls[0].visible = false;
    assert_eq!(view_bounds(&ls, &[0, 1, 2], true, outlines), None);
    assert_eq!(
        view_bounds(
            &ls,
            &[0, 1, 2],
            true,
            CanvasVisibility {
                include_hidden: true,
                ..outlines
            }
        )
        .unwrap()[2],
        9040.
    );
    ls[0].visible = true;
    ls[0].clip = false;
    assert_eq!(
        view_bounds(&ls, &[0, 1, 2], true, Default::default()).unwrap()[2],
        9040.
    );
    ls[0].visible = false;
    assert_eq!(view_bounds(&ls, &[0, 1, 2], true, Default::default()), None);
}
