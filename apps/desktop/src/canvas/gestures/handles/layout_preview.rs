//! A pointer gesture works in a dense local subtree. No document signal,
//! component propagation or spatial index update until the release event.
use super::*;

pub(super) struct Plan {
    ids: Vec<usize>,
    layers: Vec<Layer>,
    order: Vec<usize>,
    target: usize,
    end: usize,
    parent: Option<usize>,
}

impl Plan {
    pub(super) fn new(ed: Editor, i: usize) -> Option<Self> {
        ed.page_index.with_untracked(|index| {
            ed.layers
                .with_untracked(|ls| Self::build(ls, index, ed.page.get_untracked(), i))
        })
    }

    fn build(ls: &[Layer], index: &tree::PageIndex, page: usize, i: usize) -> Option<Self> {
        let mut root = i;
        for _ in 0..ls.len() {
            let Some(p) = ls[root].parent else { break };
            if !ls[p].style.container && !ls[p].is_group {
                break;
            }
            root = p;
        }
        let (start, limit) = index.span(page, root)?;
        let (at, stop) = index.span(page, i)?;
        if at < start || stop > limit {
            return None;
        }
        let ids = index.branch(page, root).to_vec();
        let mut layers = Vec::with_capacity(ids.len());
        for &id in &ids {
            let mut layer = ls[id].clone();
            layer.parent = if id == root {
                None
            } else {
                Some(index.span(page, layer.parent?)?.0.checked_sub(start)?)
            };
            layers.push(layer);
        }
        Some(Self {
            order: (0..ids.len()).collect(),
            ids,
            layers,
            target: at - start,
            end: stop - start,
            parent: ls[root].parent,
        })
    }

    pub(super) fn sample(&self, b: Bounds, next: Bounds, ignore: bool) -> editor::BranchPreview {
        let mut ls = self.layers.clone();
        resize(
            &mut ls,
            &self.layers,
            self.target,
            if ignore || (b.x, b.y) == (next.x, next.y) || self.layers[self.target].kind != 1 {
                &[]
            } else {
                &self.order[self.target..self.end]
            },
            b,
            next,
            ignore,
        );
        let previous = (!ignore).then_some((self.target, b.w as f64, b.h as f64));
        layout::solve(&mut ls, &self.order, previous);
        self.publish(ls)
    }

    pub(super) fn scale(&self, anchor: (i32, i32), factor: f32) -> editor::BranchPreview {
        let mut ls = self.layers.clone();
        for i in self.target..self.end {
            ls[i] = scaled(self.layers[i].clone(), anchor, factor);
        }
        // Round child metrics before resolving Hug bounds, as on release.
        layout::solve(&mut ls, &self.order, []);
        self.publish(ls)
    }

    fn publish(&self, mut ls: Vec<Layer>) -> editor::BranchPreview {
        for layer in &mut ls {
            layer.parent = layer.parent.map(|p| self.ids[p]).or(self.parent);
        }
        (self.ids[0], self.ids.iter().copied().zip(ls).collect())
    }
}

// Start each sample from the original geometry, including fractional offsets.
pub(super) fn resize(
    ls: &mut [Layer],
    original: &[Layer],
    i: usize,
    branch: &[usize],
    b: Bounds,
    next: Bounds,
    ignore: bool,
) {
    let l = &mut ls[i];
    (l.x, l.y, l.w, l.h) = (next.x, next.y, next.w, next.h);
    for (a, start) in [b.w, b.h].into_iter().enumerate() {
        if l.dim(a) != start {
            l.style.sizing[a] = layout::Size::Fixed;
            l.style.subpixels[a + 2] = (l.dim(a), 0);
        } else {
            l.style.sizing[a] = original[i].style.sizing[a];
            l.style.subpixels[a + 2] = original[i].style.subpixels[a + 2];
        }
    }
    for &j in branch {
        if j == i {
            continue;
        }
        let prior = &original[j];
        let child = &mut ls[j];
        (child.x, child.y, child.w, child.h) = (prior.x, prior.y, prior.w, prior.h);
        child.style.subpixels = prior.style.subpixels;
        if !ignore {
            child.translate_precise((next.x - b.x) as f64, (next.y - b.y) as f64);
        }
    }
}

#[test]
fn nested_preview_matches_release_and_skips_unrelated_sections() {
    let mut layers = vec![Layer::new("section", 0); 4096];
    layers[0].kind = 5;
    let i = 3900;
    let mut frame = Layer::new("auto", 0);
    frame.kind = 1;
    frame.parent = Some(0);
    frame.style.container = true;
    frame.flow = 2;
    frame.w = 300;
    frame.h = 100;
    frame.gap = 12;
    layers[i] = frame;
    for (rank, j) in [2, 120].into_iter().enumerate() {
        layers[j].parent = Some(i);
        layers[j].style.rank = rank;
        layers[j].w = 40;
    }
    layers[2].style.sizing[0] = layout::Size::Fill;
    let parents = layers
        .iter()
        .map(|l| (l.page, l.parent))
        .collect::<Vec<_>>();
    let order = (0..layers.len()).collect::<Vec<_>>();
    let index = tree::index_pages(&parents, &order, &Default::default());
    let plan = Plan::build(&layers, &index, 0, i).unwrap();
    assert_eq!(plan.ids.len(), 3);
    let b = Bounds {
        x: layers[i].x,
        y: layers[i].y,
        w: 300,
        h: 100,
    };
    for w in [400, 220, 300, 400] {
        let next = Bounds {
            x: b.x + 300 - w,
            w,
            ..b
        };
        let (_, draft) = plan.sample(b, next, false);
        let mut expected = layers.clone();
        resize(&mut expected, &layers, i, &plan.ids, b, next, false);
        layout::solve_root(&mut expected, &index, 0, 0, Some((i, 300., 100.)));
        for id in [i, 2, 120] {
            assert!(draft[&id] == expected[id], "layer {id} at width {w}");
        }
        assert_eq!(layers[i].w, 300);
    }
}
