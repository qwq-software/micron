//! Marquee selection uses world geometry, not the unrotated inspector fields.
//! Paint order visits parents first; selected or inaccessible branches stop here.
use super::*;
use micron_vector::boolean::{Rings, clip_painted_selection, clip_selection};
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
        let painted = id == i
            && l.stroke
            && (l.has_vector_path() || matches!(l.kind, 2 | 7))
            && (!l.filled || l.stroke_outset() > 0.);
        let mut extent = bounds(l);
        if painted {
            // Conservative broad phase for rotated borders, markers and width profiles.
            let pad = if l.style.width_profile != 0 || l.style.endpoints.is_some() {
                16. * f64::from(l.style.stroke_width())
            } else {
                std::f64::consts::SQRT_2 * l.stroke_outset()
            };
            extent.left -= pad;
            extent.right += pad;
            extent.top -= pad;
            extent.bottom += pad;
        }
        let Some(overlap) = area.overlap(extent) else {
            return false;
        };
        area = overlap;
        // Keep ordinary rectangular frames allocation-free. For shaped masks,
        // intersect the same region through every ancestor, not independent hits.
        if !painted && outline.is_none() && simple(l) {
            continue;
        }
        let region = outline.take().unwrap_or_else(|| area.path());
        let result = if painted {
            clip_painted_selection(&region, l)
        } else {
            clip_selection(&region, l)
        };
        if result.is_empty() {
            return false;
        }
        outline = Some(result);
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
    boolean::selection_contains(l, x, y)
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
    fn border(kind: usize) -> Layer {
        let mut l = Layer::new("Border", 0);
        l.kind = kind;
        l.w = 100;
        l.h = 100;
        l.stroke = true;
        l.filled = false;
        l.style.weight = 10;
        l
    }

    #[test]
    fn marquee_hollow_shapes_leave_the_center_clear() {
        for kind in [2, 7] {
            let ls = [border(kind)];
            assert!(select(&ls, &[0], at(48, 48), false, Default::default()).is_empty());
            assert_eq!(select(&ls, &[0], at(48, 3), false, Default::default()), [0]);
        }
    }

    #[test]
    fn marquee_stroked_diagonal_only_hits_the_line() {
        let mut l = border(3);
        l.points = vec![(0., 0.), (1., 1.)];
        let ls = [l];
        assert!(matching_hits(&ls, &[0], at(5, 80), Default::default()).is_empty());
        assert_eq!(
            matching_hits(&ls, &[0], at(48, 48), Default::default()),
            [0]
        );
    }

    #[test]
    fn marquee_outside_stroke_respects_ancestor_clip() {
        let mut l = border(2);
        l.style.stroke_position = 2;
        l.filled = true;
        l.parent = Some(0);
        let mut clip = Layer::new("Mask", 0);
        clip.kind = 1;
        clip.clip = true;
        clip.w = 104;
        clip.h = 100;
        let ls = [clip, l];
        assert!(intersects(&ls, 1, at(101, 48).into(), false));
        assert!(!intersects(&ls, 1, at(105, 48).into(), false));
        assert!(intersects(&ls, 1, at(105, 48).into(), true));
        assert!(intersects(&ls, 1, at(50, 50).into(), false));
    }

    #[test]
    fn marquee_rotated_single_side_follows_paint() {
        let mut l = border(2);
        l.style.stroke_side = 1;
        l.angle = 90;
        let ls = [l];
        assert!(intersects(&ls, 0, at(95, 48).into(), false));
        assert!(!intersects(&ls, 0, at(48, 2).into(), false));
    }

    #[test]
    fn marquee_arrowhead_and_profile_extend_past_the_shaft() {
        let mut l = border(3);
        l.h = 10;
        l.points = vec![(0., 0.5), (1., 0.5)];
        let hit = |l: &Layer, x, y| intersects(std::slice::from_ref(l), 0, at(x, y).into(), false);
        assert!(!hit(&l, 56, 20));
        l.style.endpoints = Some([0, 4]);
        assert!(hit(&l, 56, 20));
        assert!(!hit(&l, 92, 20));
        l.style.endpoints = None;
        l.style.width_profile = 6;
        l.style.width_points = [(5000, 400)].into();
        assert!(hit(&l, 48, 18));
        assert!(!hit(&l, 2, 18));
    }

    fn horizontal() -> Layer {
        let mut l = border(3);
        l.points = vec![(0., 0.5), (1., 0.5)];
        l
    }

    fn check_line(l: &Layer, x: i32, y: i32, expected: bool) {
        assert_eq!(
            body_hit(l, f64::from(x), f64::from(y), 2.),
            expected,
            "pointer at {x},{y}"
        );
        assert_eq!(
            intersects(std::slice::from_ref(l), 0, at(x - 2, y - 2).into(), false),
            expected,
            "marquee at {x},{y}"
        );
    }

    #[test]
    fn marquee_dash_gaps_rotate_with_the_line() {
        let mut l = horizontal();
        l.style.stroke_dash = Some(vec![10, 20, 20, 10]);
        l.angle = 90;
        l.flip_x = true;
        check_line(&l, 50, 80, false);
        check_line(&l, 50, 60, true);
        check_line(&l, 50, 35, true);
        check_line(&l, 50, 20, false);
    }

    #[test]
    fn marquee_trim_takes_priority_over_dashes() {
        let mut l = horizontal();
        l.style.stroke_dash = Some(vec![10, 80]);
        l.style.trim_start = 25;
        l.style.trim_end = 75;
        check_line(&l, 5, 50, false);
        check_line(&l, 50, 50, true);
        check_line(&l, 95, 50, false);
    }

    #[test]
    fn marquee_empty_trim_keeps_only_the_fill() {
        let mut l = border(2);
        l.style.trim_end = 0;
        check_line(&l, 50, 5, false);
        l.filled = true;
        check_line(&l, 50, 5, true);
    }

    #[test]
    fn marquee_line_caps_match_visible_extensions() {
        let mut l = horizontal();
        l.style.weight = 20;
        check_line(&l, -6, 50, false);
        l.style.cap = 1;
        check_line(&l, -6, 50, true);
        check_line(&l, -10, 60, false);
        l.style.cap = 2;
        check_line(&l, -9, 59, true);
    }

    #[test]
    fn marquee_polyline_dash_phase_survives_turn() {
        let mut l = border(3);
        l.points = vec![(0., 0.), (1., 0.), (1., 1.)];
        l.style.stroke_dash = Some(vec![20, 20]);
        check_line(&l, 90, 0, true);
        check_line(&l, 100, 10, false);
        check_line(&l, 100, 30, true);
    }

    #[test]
    fn marquee_trim_crosses_polyline_corner() {
        let mut l = border(3);
        l.points = vec![(0., 0.), (1., 0.), (1., 1.)];
        l.style.stroke_dash = Some(vec![5, 90]);
        l.style.trim_start = 40;
        l.style.trim_end = 60;
        check_line(&l, 60, 0, false);
        check_line(&l, 90, 0, true);
        check_line(&l, 100, 10, true);
        check_line(&l, 100, 40, false);
    }

    #[test]
    fn marquee_bezier_dash_and_trim_use_arc_length() {
        let mut l = border(3);
        l.points = vec![(0., 0.), (1., 0.)];
        l.style.curves = Some([(0, [0., 1., 1., 1.])].into_iter().collect());
        // The midpoint of this arch lies 100 units along the curve.
        l.style.stroke_dash = Some(vec![80, 40]);
        check_line(&l, 50, 75, false);
        check_line(&l, 16, 56, true);
        l.style.trim_start = 40;
        l.style.trim_end = 60;
        check_line(&l, 50, 75, true);
        check_line(&l, 16, 56, false);
    }

    #[test]
    fn marquee_imported_dash_restarts_on_each_subpath() {
        let mut l = border(3);
        l.style.explicit_contours = true;
        l.style.contours = Some(vec![vec![[0., 0.], [0.6, 0.]], vec![[0., 1.], [1., 1.]]]);
        l.style.stroke_dash = Some(vec![20, 20]);
        check_line(&l, 10, 100, true);
        check_line(&l, 30, 100, false);
        check_line(&l, 30, 0, false);
    }

    #[test]
    fn marquee_closed_dash_includes_return_edge() {
        let mut l = border(3);
        l.style.contours = Some(vec![vec![[0., 0.], [1., 0.], [1., 1.], [0., 1.]]]);
        l.style.stroke_position = 1;
        l.style.stroke_dash = Some(vec![20, 20]);
        check_line(&l, 0, 50, false);
        check_line(&l, 0, 70, true);
        check_line(&l, 30, 0, false);
        check_line(&l, 10, 0, true);
    }

    #[test]
    fn marquee_closed_trim_keeps_only_last_quarter() {
        let mut l = border(3);
        l.points = vec![(0., 0.), (1., 0.), (1., 1.), (0., 1.), (0., 0.)];
        l.style.trim_start = 75;
        l.style.stroke_position = 2;
        check_line(&l, 50, -5, false);
        check_line(&l, -5, 50, true);
        check_line(&l, 5, 50, false);
        l.style.stroke_position = 0;
        check_line(&l, 5, 50, true);
        check_line(&l, -5, 50, false);
    }

    #[test]
    fn marquee_ellipse_trim_starts_at_rightmost_point() {
        let mut l = border(7);
        l.style.stroke_position = 1;
        l.style.trim_end = 25;
        check_line(&l, 15, 15, false);
        check_line(&l, 85, 85, true);
        l.flip_x = true;
        check_line(&l, 85, 85, false);
        check_line(&l, 15, 85, true);
    }

    #[test]
    fn marquee_rect_dash_tracks_aligned_perimeter() {
        let mut l = border(2);
        l.style.stroke_dash = Some(vec![20, 20]);
        check_line(&l, 35, 5, false);
        check_line(&l, 15, 5, true);
        // Inset perimeter is 360. The right edge starts at distance 90.
        check_line(&l, 95, 22, false);
        check_line(&l, 95, 40, true);
        l.style.stroke_position = 2;
        check_line(&l, 105, 0, false);
        check_line(&l, 105, 15, true);
    }

    #[test]
    fn marquee_closed_dash_joins_across_origin() {
        let mut l = border(2);
        l.style.stroke_position = 1;
        l.style.stroke_dash = Some(vec![30, 18]);
        // The final 16 units join the first dash around the upper-left corner.
        check_line(&l, -3, -3, true);
        l.style.stroke_dash = Some(vec![20, 20]);
        check_line(&l, -3, -3, false);
    }

    #[test]
    fn marquee_round_rect_dash_starts_after_first_arc() {
        let mut l = border(2);
        l.style.stroke_position = 1;
        l.style.stroke_dash = Some(vec![20, 20]);
        l.radius = 20;
        check_line(&l, 30, 0, true);
        check_line(&l, 50, 0, false);
        l.style.corners = Some([20, 15, 5, 10]);
        check_line(&l, 30, 0, true);
        check_line(&l, 50, 0, false);
    }

    fn dense_triangle() -> Layer {
        let mut l = Layer::new("Dense triangle", 0);
        l.kind = 3;
        l.w = 100;
        l.h = 100;
        l.filled = true;
        l.points = (0..=1024).map(|n| (n as f32 / 1024., 0.)).collect();
        l.points.push((0., 1.));
        l
    }

    #[test]
    fn marquee_dense_path_ignores_empty_corner() {
        let l = dense_triangle();
        assert!(intersects(
            std::slice::from_ref(&l),
            0,
            at(10, 10).into(),
            false
        ));
        assert!(!intersects(&[l], 0, at(80, 80).into(), false));
    }

    #[test]
    fn marquee_dense_clip_blocks_child_in_empty_corner() {
        let mut clip = dense_triangle();
        clip.clip = true;
        let mut child = Layer::new("Child", 0);
        child.w = 100;
        child.h = 100;
        child.parent = Some(0);
        let ls = [clip, child];
        assert!(intersects(&ls, 1, at(80, 80).into(), true));
        assert!(!intersects(&ls, 1, at(80, 80).into(), false));
    }

    #[test]
    fn marquee_dense_drop_applies_flip_and_rotation() {
        let mut l = dense_triangle();
        l.flip_x = true;
        l.angle = 90;
        l.set_fraction(0, 0.25);
        assert!(drop_hit(&l, 80., 80.));
        assert!(!drop_hit(&l, 10., 10.));
    }

    #[test]
    fn marquee_open_segment_preserves_sibling_hole() {
        let mut l = dense_triangle();
        l.points.clear();
        l.style.explicit_contours = true;
        l.style.contours = Some(vec![
            vec![[0., 0.], [1., 0.], [1., 1.], [0., 1.], [0., 0.]],
            vec![
                [0.25, 0.25],
                [0.75, 0.25],
                [0.75, 0.75],
                [0.25, 0.75],
                [0.25, 0.25],
            ],
            vec![[0., 0.], [1., 1.]],
        ]);
        assert!(drop_hit(&l, 10., 20.));
        assert!(!drop_hit(&l, 45., 55.));
        assert!(!intersects(&[l], 0, at(45, 55).into(), false));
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
