//! Marquee selection uses world geometry, not the unrotated inspector fields.
//! Paint order visits parents first; selected or inaccessible branches stop here.
use super::*;
use i_overlay::{
    core::{fill_rule::FillRule, overlay_rule::OverlayRule},
    float::single::SingleFloatOverlay,
};

type Rings = Vec<Vec<[f64; 2]>>;
#[derive(Clone, Copy)]
struct Rect {
    left: f64,
    top: f64,
    right: f64,
    bottom: f64,
}
impl Rect {
    fn overlap(self, b: Self) -> Option<Self> {
        let r = Self {
            left: self.left.max(b.left),
            top: self.top.max(b.top),
            right: self.right.min(b.right),
            bottom: self.bottom.min(b.bottom),
        };
        (r.left < r.right && r.top < r.bottom).then_some(r)
    }
    fn contains(self, b: Self) -> bool {
        self.left <= b.left && self.top <= b.top && self.right >= b.right && self.bottom >= b.bottom
    }
    fn path(self) -> Rings {
        vec![vec![
            [self.left, self.top],
            [self.right, self.top],
            [self.right, self.bottom],
            [self.left, self.bottom],
        ]]
    }
}
fn bounds(l: &Layer) -> Rect {
    let [left, top, right, bottom] = layout::world_edges(l);
    Rect {
        left,
        top,
        right,
        bottom,
    }
}
fn simple(l: &Layer) -> bool {
    l.angle % 90 == 0
        && l.kind != 7
        && l.points.is_empty()
        && l.style.contours.is_none()
        && l.radii() == [0; 4]
}
fn intersects(ls: &[Layer], i: usize, area: Rect, ignore_clips: bool) -> bool {
    let mut area = area;
    let mut outline: Option<Rings> = None;
    let mut next = Some(i);
    while let Some(id) = next {
        let l = &ls[id];
        next = if ignore_clips { None } else { l.parent };
        if id != i && !l.clip {
            continue;
        }
        let Some(overlap) = area.overlap(bounds(l)) else {
            return false;
        };
        area = overlap;
        // Keep ordinary rectangular frames allocation-free. For shaped masks,
        // intersect the same region through every ancestor, not independent hits.
        if outline.is_none() && simple(l) {
            continue;
        }
        let region = outline.take().unwrap_or_else(|| area.path());
        let result = region.overlay(
            &boolean::selection_outline(l),
            OverlayRule::Intersect,
            FillRule::EvenOdd,
        );
        if result.is_empty() {
            return false;
        }
        outline = Some(result.into_iter().flatten().collect());
    }
    true
}
// A frame behind a clip is not a drop target, even when its bounds contain the pointer.
pub(crate) fn drop_hit(l: &Layer, x: f64, y: f64) -> bool {
    let r = bounds(l);
    if x < r.left || x >= r.right || y < r.top || y >= r.bottom {
        return false;
    }
    if simple(l) {
        return true;
    }
    let mut inside = false;
    for ring in boolean::selection_outline(l) {
        let Some(mut prev) = ring.last().copied() else {
            continue;
        };
        for next in ring {
            if (prev[1] > y) != (next[1] > y)
                && x < prev[0] + (y - prev[1]) * (next[0] - prev[0]) / (next[1] - prev[1])
            {
                inside = !inside;
            }
            prev = next;
        }
    }
    inside
}
#[test]
fn drop_respects_frame_outline_and_fractional_edges() {
    let mut l = Layer::new("frame", 0);
    l.kind = 1;
    l.w = 100;
    l.h = 20;
    l.angle = 90;
    assert!(!drop_hit(&l, 2., 10.));
    assert!(drop_hit(&l, 50., 44.));
    l.angle = 0;
    l.h = 100;
    l.radius = 40;
    assert!(!drop_hit(&l, 1., 1.));
    assert!(drop_hit(&l, 50., 2.));
    l.radius = 0;
    l.set_fraction(0, 0.25);
    assert!(!drop_hit(&l, 0.1, 20.));
    assert!(drop_hit(&l, 100.1, 20.));
}
pub(super) fn matching_hits(
    ls: &[Layer],
    scope: &[usize],
    rect: Bounds,
    visibility: layout::CanvasVisibility,
) -> Vec<usize> {
    let area = Rect::from(rect);
    scope
        .iter()
        .copied()
        .filter(|&i| intersects(ls, i, area, visibility.ignore_clips))
        .collect()
}

impl From<Bounds> for Rect {
    fn from(rect: Bounds) -> Self {
        Self {
            left: rect.x as f64,
            top: rect.y as f64,
            right: rect.x as f64 + rect.w as f64,
            bottom: rect.y as f64 + rect.h as f64,
        }
    }
}

pub(super) fn select(
    ls: &[Layer],
    page: &[usize],
    rect: Bounds,
    deep: bool,
    visibility: layout::CanvasVisibility,
) -> Vec<usize> {
    let area = Rect::from(rect);
    let mut blocked = vec![false; ls.len()];
    let mut picked = vec![];
    for &i in page {
        let l = &ls[i];
        if (!l.visible && !visibility.include_hidden)
            || l.locked
            || l.parent.is_some_and(|p| blocked[p])
        {
            blocked[i] = true;
            continue;
        }
        let frame = matches!(l.kind, 1 | 5) && !l.is_group;
        let hit = (!frame || area.contains(bounds(l)))
            && intersects(ls, i, area, visibility.ignore_clips);
        blocked[i] = hit || (!deep && (l.is_group || l.instance));
        if hit {
            picked.push(i);
        }
    }
    picked
}
#[cfg(test)]
mod tests {
    use super::*;
    fn at(x: i32, y: i32) -> Bounds {
        Bounds { x, y, w: 4, h: 4 }
    }
    #[test]
    fn matching_marquee_observes_clipping_without_selecting_container() {
        let mut frame = Layer::new("Frame", 0);
        frame.kind = 1;
        frame.w = 100;
        frame.h = 100;
        frame.clip = true;
        let mut child = Layer::new("Child", 0);
        child.x = 90;
        child.w = 40;
        child.h = 30;
        child.parent = Some(0);
        let ls = [frame, child];
        assert_eq!(
            matching_hits(&ls, &[1], at(94, 10), Default::default()),
            [1]
        );
        assert!(matching_hits(&ls, &[1], at(106, 10), Default::default()).is_empty());
        assert_eq!(
            matching_hits(
                &ls,
                &[1],
                Bounds {
                    x: -1,
                    y: -1,
                    w: 140,
                    h: 110
                },
                Default::default()
            ),
            [1]
        );
    }
    #[test]
    fn rotation_and_curved_corners_do_not_select_empty_pixels() {
        let mut l = Layer::new("bar", 0);
        l.w = 100;
        l.h = 20;
        l.angle = 90;
        assert!(select(&[l.clone()], &[0], at(2, 5), false, Default::default()).is_empty());
        assert_eq!(
            select(&[l.clone()], &[0], at(45, 45), false, Default::default()),
            [0]
        );
        l.angle = 45;
        assert!(select(&[l.clone()], &[0], at(13, 40), false, Default::default()).is_empty());
        l.angle = 0;
        l.kind = 7;
        l.h = 100;
        assert!(select(&[l.clone()], &[0], at(0, 0), false, Default::default()).is_empty());
        assert_eq!(
            select(&[l], &[0], at(48, 48), false, Default::default()),
            [0]
        );
    }
    #[test]
    fn clipped_children_must_overlap_the_visible_part_of_the_marquee() {
        let mut f = Layer::new("frame", 0);
        f.kind = 1;
        f.w = 100;
        f.h = 100;
        let mut child = Layer::new("child", 0);
        child.parent = Some(0);
        child.x = 101;
        let mut ls = [f, child];
        assert!(select(&ls, &[0, 1], at(99, 10), false, Default::default()).is_empty());
        let outlines = layout::CanvasVisibility {
            ignore_clips: true,
            include_hidden: true,
        };
        ls[0].visible = false;
        assert_eq!(select(&ls, &[0, 1], at(110, 10), false, outlines), [1]);
        ls[0].locked = true;
        assert!(select(&ls, &[0, 1], at(110, 10), false, outlines).is_empty());
        ls[0].locked = false;
        ls[0].visible = true;
        ls[1].x = 100;
        ls[1].set_fraction(0, 99.75);
        assert_eq!(
            select(&ls, &[0, 1], at(99, 10), false, Default::default()),
            [1]
        );
        ls[0].locked = true;
        assert!(select(&ls, &[0, 1], at(99, 10), true, Default::default()).is_empty());
    }
    #[test]
    fn rounded_frame_clips_children_and_full_selection_only_picks_parent() {
        let mut f = Layer::new("frame", 0);
        f.kind = 1;
        f.w = 100;
        f.h = 100;
        f.radius = 40;
        let mut child = Layer::new("child", 0);
        child.parent = Some(0);
        let mut ls = [f, child];
        assert!(select(&ls, &[0, 1], at(0, 0), true, Default::default()).is_empty());
        assert_eq!(
            select(&ls, &[0, 1], at(40, 1), true, Default::default()),
            [1]
        );
        let all = Bounds {
            x: 0,
            y: 0,
            w: 100,
            h: 100,
        };
        assert_eq!(select(&ls, &[0, 1], all, true, Default::default()), [0]);
        ls[0].visible = false;
        assert!(select(&ls, &[0, 1], at(40, 1), true, Default::default()).is_empty());
    }
}
