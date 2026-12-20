use crate::*;
use std::collections::HashSet;

// Use the same leading-edge ordering as apply_layout. Center sorting can
// invert overlapping items of different widths and produce the wrong gap.
fn suggested_flow(ls: &[Layer], ids: &mut [usize]) -> (usize, i32) {
    // A tall item beside a short one can have a greater vertical center
    // span even though their top edges clearly describe a horizontal row.
    let aligned = micron_document::layout::stack_axis(ls, ids);
    if aligned.is_none()
        && let Some((_, gap, _)) = layout::regular_grid(ls, ids)
    {
        return (3, gap);
    }
    if aligned.is_none()
        && let Some(plan) = layout::irregular_grid(ls, ids)
    {
        return (3, plan.gap[0]);
    }
    let span = |axis: usize| {
        let values = ids
            .iter()
            .map(|&i| ls[i].exact(axis) + ls[i].exact(axis + 2) / 2.);
        values.clone().fold(f64::NEG_INFINITY, f64::max) - values.fold(f64::INFINITY, f64::min)
    };
    let main = if let Some(axis) = aligned {
        axis
    } else {
        let main = usize::from(span(1) > span(0));
        ids.sort_by_key(|&j| layout::flow_key(&ls[j], main));
        main
    };
    let mut gaps: Vec<_> = ids
        .windows(2)
        .map(|pair| {
            let a = &ls[pair[0]];
            (ls[pair[1]].exact(main) - a.exact(main) - a.exact(main + 2)).round() as i32
        })
        .collect();
    gaps.sort_unstable();
    let gap = match gaps.len() {
        0 => 8,
        n => (gaps[(n - 1) / 2] + gaps[n / 2]) / 2,
    };
    (2 - main, gap.clamp(-10000, 10000))
}

// Promote only exact nested rows and columns, without inventing groups or
// rewriting instance internals. Opposing pins on the cross axis become Fill.
fn infer_nested(ls: &mut [Layer], page: &[usize], root: usize) {
    let mut children = vec![vec![]; ls.len()];
    for &j in page {
        if let Some(p) = ls[j].parent
            && ls[j].visible
            && !ls[j].style.absolute
        {
            children[p].push(j)
        }
    }
    let mut stack = children[root].clone();
    while let Some(i) = stack.pop() {
        let f = &ls[i];
        if f.kind != 1
            || f.instance
            || f.component
            || f.master_part.is_some()
            || f.locked
            || f.is_group
        {
            continue;
        }
        let ids = &mut children[i];
        stack.extend(ids.iter().copied());
        if f.style.container
            || ids.len() < 2
            || ids.iter().any(|&j| {
                ls[j].locked
                    || ls[j].angle != 0
                    || ls[j].style.sizing.contains(&layout::Size::Fill)
                    || (0..4).any(|a| ls[j].exact(a).fract() != 0.)
            })
        {
            continue;
        }
        let (flow, gap) = suggested_flow(ls, ids);
        let a = usize::from(flow == 1);
        let b = 1 - a;
        if flow == 3
            || gap < 0
            || !ids.windows(2).all(|p| {
                let l = &ls[p[0]];
                let r = &ls[p[1]];
                l.exact(b) == r.exact(b) && l.exact(a) + l.exact(a + 2) + gap as f64 == r.exact(a)
            })
        {
            continue;
        }
        let min = |a| {
            ids.iter()
                .map(|&j| ls[j].exact(a))
                .fold(f64::INFINITY, f64::min)
        };
        let max = |a| {
            ids.iter()
                .map(|&j| ls[j].exact(a) + ls[j].exact(a + 2))
                .fold(f64::NEG_INFINITY, f64::max)
        };
        let pad = [
            min(1) - f.exact(1),
            f.exact(0) + f.exact(2) - max(0),
            f.exact(1) + f.exact(3) - max(1),
            min(0) - f.exact(0),
        ];
        if pad
            .iter()
            .any(|v| v.fract() != 0. || !(0.0..=10000.).contains(v))
        {
            continue;
        }
        let cross = max(b) - min(b);
        let f = &mut ls[i];
        f.flow = flow;
        f.gap = gap;
        f.style.container = true;
        f.style.distribute = false;
        f.style.wrap = false;
        f.style.alignment = 0;
        f.style.insets = Some(pad.map(|v| v as i32));
        for (rank, &j) in ids.iter().enumerate() {
            let l = &mut ls[j];
            l.style.rank = rank;
            if l.style.constraints[b] == 3
                && l.exact(b + 2) == cross
                && l.style.sizing[b] == layout::Size::Fixed
            {
                l.style.sizing[b] = layout::Size::Fill;
            }
        }
    }
}
#[test]
fn nested_rows_keep_padding_and_respond_to_both_edge_pins() {
    let mut ls = vec![Layer::new("frame", 0); 5];
    for l in &mut ls {
        l.kind = 1;
        l.x = 0;
        l.y = 0;
        l.w = 120;
        l.h = 60;
        l.component = false;
    }
    ls[1].parent = Some(0);
    ls[2].parent = Some(1);
    for (i, x) in [(3, 10), (4, 70)] {
        ls[i].parent = Some(2);
        ls[i].x = x;
        ls[i].y = 5;
        ls[i].w = 40;
        ls[i].h = 50;
        ls[i].style.constraints[1] = 3;
    }
    let page = [0, 1, 2, 3, 4];
    infer_nested(&mut ls, &page, 0);
    assert_eq!(ls[2].flow, 2);
    assert_eq!(ls[2].gap, 20);
    assert_eq!(ls[2].style.insets, Some([5, 10, 5, 10]));
    assert_eq!(ls[3].style.sizing[1], layout::Size::Fill);
    ls[2].h = 100;
    ls[4].style.maximum[1] = 65;
    layout::solve(&mut ls, &page, [(2, 120., 60.)]);
    assert_eq!((ls[3].h, ls[4].h), (90, 65));
}
#[test]
fn suggest_overlapping_row_and_uneven_column() {
    let mut items = vec![Layer::new("item", 0); 3];
    for (l, x) in items.iter_mut().zip([80, 0, 40]) {
        l.x = x;
        l.w = 52;
    }
    assert_eq!(suggested_flow(&items, &mut [0, 1, 2]), (2, -12));
    for (l, y) in items.iter_mut().zip([0, 32, 68]) {
        l.x = 0;
        l.y = y;
        l.h = 24;
    }
    assert_eq!(suggested_flow(&items, &mut [0, 1, 2]), (1, 10));
}

impl Editor {
    pub(crate) fn roots(self) -> Vec<usize> {
        self.ids()
            .into_iter()
            .filter(|&i| !self.ancestors_match(i, |p, _| self.contains(p)))
            .collect()
    }
    pub(crate) fn frame_preset(self, i: usize, w: i32, h: i32) {
        let l = self.get(i);
        if l.kind != 1
            || l.is_group
            || l.instance
            || l.locked
            || self.ancestors_match(i, |_, p| p.locked || p.instance)
        {
            return;
        }
        self.edit(i, |frame| {
            for (axis, n) in [w, h].into_iter().enumerate() {
                frame.style.sizing[axis] = layout::Size::Fixed;
                frame.resize_axis(axis, n);
                frame.style.subpixels[axis + 2] = (n, 0);
            }
        });
    }
    pub fn wrap_frame(self, section: bool) {
        self.wrap_selection(section, false, None)
    }
    fn removable_frame(self, i: usize) -> bool {
        let l = self.get(i);
        l.kind == 1
            && !l.component
            && !l.instance
            && !l.locked
            && !self.ancestors_match(i, |_, p| p.locked || p.instance)
    }
    pub(crate) fn can_ungroup(self) -> bool {
        self.roots().into_iter().any(|i| self.removable_frame(i))
    }
    pub fn group(self, grouped: bool) {
        if grouped {
            return self.wrap_selection(false, true, None);
        }
        let roots = self.roots();
        let frames: HashSet<_> = roots
            .iter()
            .copied()
            .filter(|&i| self.removable_frame(i))
            .collect();
        if frames.is_empty() {
            return;
        }
        let result = self.layer_transaction(self.snapshot(), || {
            let mut selected = vec![];
            for i in roots {
                if !frames.contains(&i) {
                    selected.push(i);
                    continue;
                }
                let frame = self.get(i);
                let mut children = self.children_of(i);
                let mut siblings = frame
                    .parent
                    .filter(|&p| self.get(p).style.container)
                    .map(|p| self.children_of(p))
                    .unwrap_or_default();
                if let Some(pos) = siblings.iter().position(|&j| j == i) {
                    // Freeform children are listed front-to-back. A nested layout
                    // already has explicit flow ranks and must not be reversed.
                    if !frame.style.container {
                        children.reverse();
                    }
                    siblings.splice(pos..=pos, children.iter().copied());
                }
                self.layers.update(|ls| {
                    for &j in &children {
                        let child = &mut ls[j];
                        child.parent = frame.parent;
                        child.style.absolute |= frame.style.absolute;
                        layout::normalize_child_sizing(child, !siblings.is_empty());
                    }
                    for (rank, j) in siblings.into_iter().enumerate() {
                        ls[j].style.rank = rank
                    }
                });
                selected.extend(children);
            }
            self.delete_branch(frames.into_iter().collect());
            self.select(selected);
        });
        if let Err(reason) = result {
            self.notify(reason)
        }
    }
    pub fn auto_layout(self) {
        let roots = self.roots();
        if roots.is_empty() {
            return;
        }
        let existing = roots.len() == 1 && self.get(roots[0]).kind == 1;
        let mut ids = if existing {
            self.children_of(roots[0])
        } else {
            roots.clone()
        };
        let floating = !existing && roots.iter().all(|&j| self.get(j).style.absolute);
        ids.retain(|&j| self.get(j).visible && (floating || !self.get(j).style.absolute));
        let (flow, gap) = self.layers.with(|ls| suggested_flow(ls, &mut ids));
        if existing {
            let i = roots[0];
            if !self.get(i).locked
                && !self.get(i).instance
                && !self.get(i).style.container
                && !self.ancestors_match(i, |_, l| l.locked || l.instance)
            {
                let frame = self.get(i);
                let padding = self.bounds(&ids).map(|b| {
                    [
                        b.y - frame.y,
                        frame.x + frame.w - b.x - b.w,
                        frame.y + frame.h - b.y - b.h,
                        b.x - frame.x,
                    ]
                    .map(|v| v.clamp(0, 10000))
                });
                let page = self.page_ids();
                if let Err(reason) = self.layer_transaction(self.snapshot(), || {
                    self.layers.update(|ls| infer_nested(ls, &page, i));
                    self.apply_layout(i, flow, gap, padding)
                }) {
                    self.notify(reason)
                }
            }
        } else {
            self.wrap_selection(false, false, Some((flow, gap)))
        }
    }
    pub fn wrap_selection(self, section: bool, group: bool, layout: Option<(usize, i32)>) {
        if let Err(reason) = self.try_wrap_layers(section, group, layout, true) {
            self.notify(reason)
        }
    }
    pub(crate) fn wrap_variant_copy(self) {
        if let Err(reason) = self.try_wrap_layers(false, false, None, false) {
            self.notify(reason)
        }
    }
    pub(super) fn try_wrap_layers(
        self,
        section: bool,
        group: bool,
        layout: Option<(usize, i32)>,
        checkpoint: bool,
    ) -> Result<(), &'static str> {
        let roots = self.roots();
        if roots.is_empty() {
            return Ok(());
        }
        let parent = self.get(roots[0]).parent;
        if (section && parent.is_some_and(|p| self.get(p).kind != 5))
            || (!section && roots.iter().any(|&j| self.get(j).kind == 5))
        {
            return Err("Sections can only be placed on the canvas or in another section");
        }
        if roots.iter().any(|&i| {
            self.get(i).locked
                || self.get(i).parent != parent
                || self.ancestors_match(i, |_, p| p.locked || p.instance)
        }) {
            return Err("Select unlocked siblings");
        }
        let mut frame = Layer::new(
            if group {
                "Group"
            } else if section {
                "Section"
            } else {
                "Frame"
            },
            self.page.get(),
        );
        frame.component = false;
        frame.kind = if section { 5 } else { 1 };
        frame.parent = parent;
        frame.is_group = group;
        // Absolute positioning belongs to the relationship with the outer
        // layout. The new container must not displace its in-flow siblings.
        let floating = parent.is_some_and(|p| self.get(p).style.container)
            && roots.iter().all(|&j| self.get(j).style.absolute);
        frame.style.absolute = floating;
        if layout.is_some() {
            frame.style.sizing = [layout::Size::Hug; 2]
        }
        frame.style.rank = roots
            .iter()
            .map(|&i| self.get(i).style.rank)
            .min()
            .unwrap_or(0);
        frame.filled = section;
        if section {
            frame.fill = 0xe6e6e6;
        }
        frame.name = self.next_layer_name(&frame.name);
        frame.clip = false;
        if !self
            .layers
            .with(|ls| layout::fit_wrapper(&mut frame, ls, &roots))
        {
            return Err("Selection is too large");
        }
        if section {
            let pad = 80.min((100000 - frame.w.max(frame.h)) / 2);
            frame.translate_precise(-f64::from(pad), -f64::from(pad));
            for axis in 0..2 {
                let n = frame.exact(axis + 2) + f64::from(pad * 2);
                frame.resize_axis(axis, n.round() as i32);
                frame.set_fraction(axis + 2, n);
            }
        }
        let Some(index) = self.order.with(|order| {
            document::insertion_slots(self.layers.with(Vec::len), order, 1)
                .and_then(|ids| ids.first().copied())
        }) else {
            return Err("Too many layers");
        };
        let branch = self.branch();
        let change = || {
            self.layers.update(|ls| {
                if index == ls.len() {
                    ls.push(frame)
                } else {
                    ls[index] = frame
                }
                for &i in &roots {
                    if floating {
                        ls[i].style.absolute = false;
                    }
                    ls[i].parent = Some(index)
                }
            });
            self.order.update(|o| {
                // Keep the wrapped subtree contiguous at the topmost selected layer.
                let members: HashSet<_> = branch.iter().copied().collect();
                let end = o
                    .iter()
                    .rposition(|i| members.contains(i))
                    .map_or(o.len(), |k| k + 1);
                o.retain(|i| !members.contains(i));
                o.splice(
                    end - branch.len()..end - branch.len(),
                    std::iter::once(index).chain(branch),
                );
            });
            self.select(vec![index]);
            if let Some((flow, gap)) = layout {
                self.apply_layout(index, flow, gap, None)
            }
        };
        if checkpoint {
            self.layer_transaction(self.snapshot(), change)?;
        } else {
            change();
            self.relayout(None);
        }
        self.open_layers.update(|v| {
            if !v.contains(&index) {
                v.push(index)
            }
        });
        Ok(())
    }
}
#[cfg(test)]
mod frame_tests {
    use super::*;

    fn scene(run: impl FnOnce(Editor)) {
        let runtime = ui::element::Runtime::default();
        let _guard = runtime.enter();
        let (owner, ()) = ui::element::create_root(|| {
            let ed = Editor::new(None);
            let mut frame = Layer::new("Frame", 0);
            frame.kind = 1;
            frame.style.container = true;
            frame.flow = 2;
            (frame.x, frame.y, frame.w, frame.h) = (0, 0, 500, 300);
            let mut item = Layer::new("Item", 0);
            item.kind = 2;
            item.parent = Some(0);
            (item.x, item.y, item.w, item.h) = (10, 20, 60, 40);
            let mut second = item.clone();
            second.x = 100;
            second.style.rank = 1;
            ed.layers.set(vec![frame, item, second]);
            ed.order.set(vec![0, 1, 2]);
            ed.select(vec![1, 2]);
            run(ed);
        });
        owner.dispose();
    }

    #[test]
    fn page_background_export_and_inheritance() {
        scene(|ed| {
            ed.select(vec![]);
            ed.set_background(|b| {
                b.color = 0x123456;
                b.opacity = 70;
            });
            let xml = || {
                crate::export::document(&[Layer::new("Logo", 0)], 1, ed.export_background())
                    .unwrap()
                    .0
            };
            assert!(xml().contains(r##"fill="#123456" opacity="0.7""##));
            ed.set_background(|b| b.export = false);
            assert!(!xml().contains("#123456"));
            assert!(ed.background().visible);
            let bytes = crate::project::archive::encode(&ed.snapshot()).unwrap();
            let saved = crate::project::archive::read(std::io::Cursor::new(bytes)).unwrap();
            let bg = &saved.backgrounds[saved.page];
            assert_eq!(
                (bg.color, bg.opacity, bg.visible, bg.export),
                (0x123456, 70, true, false)
            );
            ed.history(false);
            assert!(xml().contains("#123456"));
            ed.set_background(|b| b.visible = false);
            assert!(!xml().contains("#123456"));
            let inherited = ed.background().for_new_page();
            assert_eq!((inherited.color, inherited.opacity), (0x123456, 70));
            assert!(inherited.visible && inherited.export && inherited.comments.is_empty());
            ed.history(false);
            ed.select(vec![1]);
            assert!(ed.export_background().is_none());
            ed.settings.ui.update(|ui| ui.dark = true);
            assert_eq!(crate::workspace::blank(ed).backgrounds[0].color, 0x1e1e1e);
            assert_eq!(ed.background().color, 0x123456);
        })
    }
    #[test]
    fn pen_closure_preserves_stroke_and_mirrored_tangents() {
        scene(|ed| {
            ed.choose(3);
            for (p, d) in [
                ((700, 500), (0, 0)),
                ((800, 500), (20, 30)),
                ((750, 600), (0, 0)),
                ((701, 501), (0, 0)),
            ] {
                ed.pen_down(p);
                ed.pen_drag(d, true);
            }
            let i = ed.selected.get().unwrap();
            let l = ed.get(i);
            assert_eq!(ed.vector.get(), Some(i));
            assert!(!l.filled && l.stroke && micron_vector::closed(&l.points));
            assert_eq!(l.points.len(), 4);
            let c = l.style.curves.clone().unwrap();
            assert!((c[&0][2] + c[&1][0] - 2. * l.points[1].0).abs() < 0.001);
            assert!((c[&0][3] + c[&1][1] - 2. * l.points[1].1).abs() < 0.001);
            assert!(document::validate(&ed.snapshot()).is_ok());
            ed.history(false);
            assert_eq!(ed.order.get().len(), 3);
        })
    }
    #[test]
    fn frame_preset_and_edge_click() {
        scene(|ed| {
            ed.select(vec![0]);
            ed.frame_preset(0, 402, 874);
            assert_eq!((ed.get(0).w, ed.get(0).h), (402, 874));
            ed.choose(1);
            ed.draw(380., 840., None);
            let l = ed.get(ed.selected.get().unwrap());
            assert_eq!(l.parent, Some(0));
            assert!(!l.filled);
        })
    }
    #[test]
    fn nudge_across_section_boundary() {
        scene(|ed| {
            ed.choose(5);
            ed.draw(700., 700., None);
            let section = ed.selected.get().unwrap();
            ed.choose(2);
            ed.draw(
                500.,
                710.,
                Some(commands::Bounds {
                    x: 500,
                    y: 710,
                    w: 20,
                    h: 20,
                }),
            );
            let j = ed.selected.get().unwrap();
            ed.nudge(210., 0.);
            assert_eq!(ed.get(j).parent, Some(section));
            ed.nudge(-210., 0.);
            assert_eq!(ed.get(j).parent, None);
        })
    }
    #[test]
    fn slice_settings_are_independent_and_persistent() {
        scene(|ed| {
            ed.choose(toolbar::SLICE);
            ed.draw(700., 700., None);
            let a = ed.selected.get().unwrap();
            ed.update_export(|s| {
                s.scale = 3;
                s.format = 2;
                s.suffix = "@3x".into()
            });
            ed.choose(toolbar::SLICE);
            ed.draw(900., 900., None);
            assert!(ed.export_settings().suffix.is_empty());
            ed.select(vec![a]);
            assert_eq!(ed.export_settings().scale, 3);
            let doc = serde_json::from_slice(&serde_json::to_vec(&ed.snapshot()).unwrap()).unwrap();
            assert!(document::validate(&doc).is_ok());
            assert_eq!(doc.layers[a].slice_export.as_ref().unwrap().suffix, "@3x");
        })
    }
    #[test]
    fn frame_dimensions_and_section_parent_rules() {
        scene(|ed| {
            for (x, y, bounds, expected) in [
                (700, 700, None, (100, 100)),
                (
                    900,
                    900,
                    Some(commands::Bounds {
                        x: 900,
                        y: 900,
                        w: 400,
                        h: 300,
                    }),
                    (400, 300),
                ),
                (950, 950, None, (100, 100)),
                (1500, 1500, None, (400, 300)),
            ] {
                ed.choose(1);
                ed.draw(x as f32, y as f32, bounds);
                let l = ed.get(ed.selected.get().unwrap());
                assert_eq!((l.w, l.h), expected);
                assert!(l.clip && l.radius == 0 && l.kind == 1);
            }
            ed.choose(5);
            ed.draw(960., 960., None);
            let i = ed.selected.get().unwrap();
            assert!(ed.get(i).parent.is_none());
            ed.edit(i, |l| {
                l.x = 650;
                l.y = 650;
                l.w = 200;
                l.h = 200;
            });
            ed.adopt_section(i);
            assert_eq!(ed.get(3).parent, Some(i));
        })
    }

    #[test]
    fn region_commands_preserve_sources_and_export_viewport() {
        scene(|ed| {
            ed.select(vec![0]);
            context::run(ed, "Wrap in new section");
            let section = ed.selected.get().unwrap();
            assert_eq!(ed.get(section).kind, 5);
            assert_eq!(ed.get(0).parent, Some(section));
            assert!(!ed.get(section).clip);
            ed.history(false);
            assert_eq!(ed.get(0).parent, None);
            ed.tool.set(toolbar::SLICE);
            ed.draw(
                20.,
                30.,
                Some(commands::Bounds {
                    x: 20,
                    y: 30,
                    w: 120,
                    h: 80,
                }),
            );
            let id = ed.selected.get().unwrap();
            assert_eq!(ed.get(id).kind, document::SLICE_KIND);
            let (layers, viewport) = export::region(ed, false);
            assert_eq!(viewport, Some((20, 30, 140, 110)));
            assert!(layers.iter().all(|l| l.kind != document::SLICE_KIND));
            assert!(document::validate(&ed.snapshot()).is_ok());
        })
    }
    #[test]
    fn repeat_links_stay_with_each_copy_and_export_preserves_order() {
        scene(|ed| {
            ed.layers.update(|ls| {
                ls[0].flow = 0;
                ls[0].style.container = false;
                ls[1].target = Some(2);
            });
            ed.wrap_transform(true);
            let group = ed.selected.get().unwrap();
            assert!(ed.get(group).repeat.unwrap().radial);
            let mut layers = Vec::new();
            // Build a compact export tree with another frame above the group.
            let mut root = ed.get(group);
            root.parent = None;
            layers.push(root);
            let mut src = ed.get(1);
            src.parent = Some(0);
            layers.push(src);
            layers.push(ed.get(0));
            let mut child = ed.get(2);
            child.parent = Some(2);
            layers.push(child);
            commands::repeat::expand(&mut layers);
            assert_eq!(layers.len(), 6);
            assert_eq!(layers[4].name, "Frame");
            assert_eq!(layers[5].parent, Some(4));
            ed.apply_repeat(group).unwrap();
            let mut children = ed.children_of(group);
            children.reverse();
            assert_eq!(children.len(), 6);
            for pair in children.as_chunks::<2>().0 {
                assert_eq!(ed.get(pair[0]).target, Some(pair[1]));
            }
        })
    }
    #[test]
    fn transform_group_applies_and_undoes_one_step() {
        scene(|ed| {
            ed.layers.update(|ls| {
                ls[0].flow = 0;
                ls[0].style.container = false;
            });
            context::run(ed, "Wrap with transform");
            let group = ed.selected.get().unwrap();
            assert!(ed.get(group).repeat.is_some());
            assert_eq!(ed.children_of(group).len(), 2);
            assert_eq!(ed.repeat_layers(group, true).unwrap().len(), 4);
            assert_eq!(export::selection(ed).len(), 7);
            ed.edit(group, |l| {
                let r = l.repeat.as_mut().unwrap();
                r.radial = true;
                r.count = 4;
            });
            assert_eq!(ed.repeat_layers(group, true).unwrap()[0].angle, 90);
            ed.apply_repeat(group).unwrap();
            assert_eq!(ed.children_of(group).len(), 8);
            ed.history(false);
            assert_eq!(ed.children_of(group).len(), 2);
            assert_eq!(ed.get(group).repeat.unwrap().count, 4);
        })
    }
    #[test]
    fn outline_keeps_fill_and_is_undoable() {
        scene(|ed| {
            ed.select(vec![1]);
            ed.layers.update(|ls| {
                ls[1].stroke = true;
                ls[1].filled = true;
            });
            context::run(ed, "Outline stroke");
            assert!(!ed.get(1).stroke && ed.get(1).filled);
            assert!(ed.get(ed.selected.get().unwrap()).style.contours.is_some());
            ed.history(false);
            assert!(ed.get(1).stroke);
        })
    }

    #[test]
    fn nudge_mixed_selection_preserves_subpixels_and_reorders_once() {
        scene(|ed| {
            ed.layers.update(|ls| {
                let mut free = ls[1].clone();
                free.style.absolute = true;
                free.style.rank = 2;
                ls.push(free);
            });
            ed.order.update(|o| o.push(3));
            ed.select(vec![1, 3]);
            ed.nudge(0.25, 0.);
            assert_eq!(ed.get(3).exact(0), 10.25);
            assert!(ed.get(1).style.rank > ed.get(2).style.rank);
            ed.history(false);
            assert_eq!(ed.get(3).exact(0), 10.);
            assert!(ed.get(1).style.rank < ed.get(2).style.rank);
            ed.history(true);
            assert_eq!(ed.get(3).exact(0), 10.25);
        });
    }

    #[test]
    fn floating_auto_layout_round_trip_preserves_parent_and_flow_order() {
        scene(|ed| {
            ed.layers.update(|ls| {
                ls[1].style.absolute = true;
                ls[2].style.absolute = true;
            });
            ed.auto_layout();
            let i = ed.selected.get().unwrap();
            assert!(ed.get(i).style.absolute && ed.get(i).style.container);
            assert_eq!((ed.get(i).flow, ed.get(i).gap), (2, 30));
            assert_eq!(ed.children_of(i), vec![1, 2]);
            assert!(!ed.get(1).style.absolute);
            ed.group(false);
            assert_eq!(ed.children_of(0), vec![1, 2]);
            assert!(ed.get(1).style.absolute && ed.get(2).style.absolute);
            assert_eq!((ed.get(1).x, ed.get(2).x), (10, 100));
            ed.history(false);
            assert_eq!(ed.children_of(i), vec![1, 2]);
        });
    }

    #[test]
    fn group_tracks_rotated_and_fractional_edges_without_moving_children() {
        scene(|ed| {
            ed.layers.update(|ls| {
                ls[1].parent = None;
                ls[2].parent = None;
                ls[1].angle = 90;
                ls[1].set_fraction(0, 10.25);
                ls[2].set_fraction(0, 100.125);
            });
            ed.group(true);
            let i = ed.selected.get().unwrap();
            assert_eq!((ed.get(i).exact(0), ed.get(i).exact(2)), (20.25, 139.875));
            ed.layers.update(|ls| ls[1].translate_precise(0.125, 0.));
            ed.relayout(None);
            assert_eq!((ed.get(i).exact(0), ed.get(i).exact(2)), (20.375, 139.75));
            assert_eq!((ed.get(1).exact(0), ed.get(2).exact(0)), (10.375, 100.125));
        });
    }

    #[test]
    fn ungroup_freezes_fill_and_protects_component_roots() {
        scene(|ed| {
            ed.select(vec![0]);
            ed.layers.update(|ls| {
                ls[0].component = true;
                ls[1].style.sizing = [layout::Size::Fill; 2];
            });
            ed.group(false);
            assert_eq!(ed.ids(), vec![0]);
            ed.layers.update(|ls| ls[0].component = false);
            ed.relayout(None);
            let w = ed.get(1).w;
            ed.group(false);
            assert_eq!(ed.get(1).parent, None);
            assert_eq!(ed.get(1).style.sizing, [layout::Size::Fixed; 2]);
            assert_eq!(ed.get(1).w, w);
            ed.history(false);
            assert_eq!(ed.get(1).style.sizing, [layout::Size::Fill; 2]);
        });
    }
}

#[test]
fn shared_stack_hint_beats_center_span_for_tall_rows() {
    let mut ls = [Layer::new("Tall", 0), Layer::new("Short", 0)];
    ls[0].h = 640;
    ls[1].x = 136;
    let mut ids = [1, 0];
    assert_eq!(suggested_flow(&ls, &mut ids), (2, 16));
    assert_eq!(ids, [0, 1]);
}
