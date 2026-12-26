use super::*;
fn tree() -> Vec<Layer> {
    let mut frame = Layer::new("frame", 0);
    frame.kind = 1;
    frame.x = 50;
    frame.y = 70;
    frame.w = 300;
    frame.h = 100;
    let mut item = Layer::new("child", 0);
    item.parent = Some(0);
    item.x = 60;
    item.y = 80;
    item.w = 40;
    item.h = 20;
    vec![frame, item.clone(), item]
}
#[test]
fn infer_grid_only_when_the_original_matrix_is_reproducible() {
    let mut ls = vec![Layer::new("Card", 0); 6];
    for (k, l) in ls.iter_mut().enumerate() {
        l.w = 32;
        l.h = 24;
        l.x = 10 + (k % 3) as i32 * 40;
        l.y = 5 + (k / 3) as i32 * 36;
    }
    let order = [4, 5, 3, 0, 2, 1];
    assert_eq!(regular_grid(&ls, &order), Some((3, 8, 12)));
    let mut grid = Layer::new("grid", 0);
    grid.kind = 1;
    grid.flow = 3;
    grid.style.container = true;
    grid.x = 10;
    grid.y = 5;
    grid.style.sizing = [Hug; 2];
    grid.style.columns = 3;
    grid.gap = 8;
    grid.style.gap_y = 12;
    for (j, l) in ls.iter_mut().enumerate() {
        l.parent = Some(6);
        l.style.rank = j;
    }
    ls.push(grid);
    solve(&mut ls, &[6, 4, 5, 3, 0, 2, 1], []);
    assert_eq!((ls[6].w, ls[6].h), (112, 60));
    assert_eq!((ls[5].x, ls[5].y), (90, 41));
    ls[4].y += 1;
    assert_eq!(regular_grid(&ls, &order), None);
    ls[4].visible = false;
    assert_eq!(regular_grid(&ls, &order), None);
}
#[test]
fn baseline_and_outer_strokes_affect_hug_and_fill() {
    let mut ls = tree();
    ls[0].style.container = true;
    ls[0].flow = 2;
    ls[0].gap = 8;
    ls[0].style.include_strokes = true;
    ls[0].style.text_baseline = true;
    ls[0].style.sizing = [Hug; 2];
    for (l, n) in ls[1..].iter_mut().zip([12, 24]) {
        l.kind = 4;
        l.font_size = n;
        l.h = n;
        l.style.line_height = n;
        l.style.text_align = [0, 0];
    }
    ls[1].stroke = true;
    ls[1].style.stroke_position = 1;
    ls[1].style.weight = 3;
    solve(&mut ls, &[0, 1, 2], []);
    assert_eq!(ls[0].w, 91);
    assert_eq!(ls[1].exact(0), 51.5);
    assert_eq!(ls[2].x, 101);
    assert_eq!(
        ls[1].exact(1) + arrange::first_baseline(&ls[1]),
        ls[2].exact(1) + arrange::first_baseline(&ls[2])
    );
    ls[0].style.sizing[0] = Fixed;
    ls[0].w = 120;
    ls[2].style.sizing[0] = Fill;
    solve(&mut ls, &[0, 1, 2], []);
    assert_eq!(ls[2].w, 69);
}
#[test]
fn overlap_hugs_and_keeps_centered_or_trailing_edges() {
    let mut ls = tree();
    ls[0].style.container = true;
    ls[0].style.sizing = [Hug; 2];
    ls[0].flow = 2;
    ls[0].gap = -12;
    ls[2].h = 10;
    ls[2].y = 85;
    ls[0].style.alignment = cross_alignment(&ls, &[1, 2], 1);
    assert_eq!(ls[0].style.alignment, 3);
    solve(&mut ls, &[0, 1, 2], []);
    assert_eq!((ls[0].w, ls[2].x, ls[2].y), (68, 78, 75));
    ls[2].y = 80;
    assert_eq!(cross_alignment(&ls, &[1, 2], 1), 6);
}
#[test]
fn fractional_flow_preserves_fixed_edges_fill_and_hug() {
    let mut ls = tree();
    ls[0].style.container = true;
    ls[0].flow = 2;
    ls[0].gap = 7;
    ls[0].style.padding = 10;
    ls[0].set_fraction(2, 299.625);
    ls[0].translate_precise(-0.375, 0.);
    ls[1].set_fraction(2, 40.375);
    ls[2].style.sizing = [Fill, Fill];
    solve(&mut ls, &[0, 1, 2], []);
    assert_eq!(ls[2].exact(0), 107.);
    assert_eq!(ls[2].exact(2), 232.25);
    ls[0].style.sizing[0] = Hug;
    ls[2].style.sizing[0] = Fixed;
    solve(&mut ls, &[0, 1, 2], []);
    assert_eq!(ls[0].exact(2), 299.625);
}
#[test]
fn center_constraint_and_nested_flow_keep_subpixels() {
    let mut ls = tree();
    ls[1].style.constraints[0] = 2;
    solve(&mut ls, &[0, 1, 2], [(0, 299., 100.)]);
    assert_eq!(ls[1].exact(0), 60.5);
    ls[0].style.container = true;
    ls[0].flow = 2;
    ls[0].style.padding = 10;
    ls[0].translate_precise(0.125, -0.25);
    ls[2].parent = Some(1);
    for _ in 0..2 {
        solve(&mut ls, &[0, 1, 2], []);
        assert_eq!(ls[1].exact(0), 60.125);
        assert_eq!(ls[2].exact(0), 59.625);
        assert_eq!(ls[2].exact(1), 79.75);
    }
}
#[test]
fn mixed_tracks_share_remaining_space_and_reserve_gaps() {
    let mut ls = tree();
    ls[0].flow = 3;
    ls[0].style.columns = 3;
    ls[0].gap = 5;
    ls[0].style.gap_y = 0;
    ls[0].style.tracks = Some([vec![50, -1, -2], vec![45]]);
    ls[1].style.span = [2, 1];
    ls[1].style.sizing = [Fill, Fill];
    ls[2].style.sizing = [Fill, Fill];
    flow(&mut ls, 0, &[1, 2], true);
    assert_eq!((ls[1].w, ls[1].h, ls[2].x, ls[2].w), (135, 45, 190, 160));
}
#[test]
fn grid_reserves_spanned_cells() {
    let mut ls = tree();
    ls[0].flow = 3;
    ls[0].style.columns = 3;
    ls[0].gap = 0;
    ls[0].style.gap_y = 0;
    ls[1].style.span = [2, 2];
    ls[1].style.sizing = [Fill, Fill];
    flow(&mut ls, 0, &[1, 2], true);
    assert_eq!((ls[1].w, ls[1].h, ls[2].x), (200, 100, 250));
}
#[test]
fn group_resizes_children_and_tracks_their_bounds() {
    let mut ls = tree();
    ls[0].is_group = true;
    ls[2].x = 120;
    solve(&mut ls, &[0, 1, 2], None);
    assert_eq!((ls[0].x, ls[0].w, ls[1].x), (60, 100, 60));
    ls[0].w = 200;
    solve(&mut ls, &[0, 1, 2], Some((0, 100., 20.)));
    assert_eq!((ls[1].w, ls[2].x, ls[0].w), (80, 180, 200));
    ls[1].x = 50;
    solve(&mut ls, &[0, 1, 2], None);
    assert_eq!((ls[0].x, ls[0].w, ls[2].x), (50, 210, 180));
}
#[test]
fn fixed_constraints_and_local_origin() {
    let mut ls = tree();
    ls[1].style.constraints = [1, 2];
    ls[2].style.constraints = [3, 4];
    solve(&mut ls, &[2, 0, 1], Some((0, 200., 50.)));
    assert_eq!((ls[1].x, ls[1].y), (160, 105));
    assert_eq!((ls[2].w, ls[2].h, ls[2].y), (140, 40, 90));
}
#[test]
fn divide_remainder_and_hide() {
    let mut ls = tree();
    ls[0].style.container = true;
    ls[0].flow = 2;
    ls[0].gap = 7;
    ls[0].style.padding = 10;
    for l in &mut ls[1..] {
        l.style.sizing = [Fill, Fill]
    }
    solve(&mut ls, &[0, 1, 2], None);
    assert_eq!((ls[1].w, ls[2].w, ls[2].h, ls[2].x), (136, 137, 80, 203));
    ls[1].visible = false;
    solve(&mut ls, &[0, 1, 2], None);
    assert_eq!((ls[2].x, ls[2].w), (60, 280));
}
#[test]
fn nested_wrap_updates_both_axes() {
    let mut ls = tree();
    ls[0].flow = 2;
    ls[0].style.container = true;
    ls[0].style.wrap = true;
    ls[0].style.sizing = [Fixed, Hug];
    ls[0].w = 90;
    ls[2].kind = 1;
    ls[2].style.container = true;
    ls[2].flow = 1;
    ls[2].style.sizing = [Hug, Hug];
    ls.push(ls[1].clone());
    ls[3].parent = Some(2);
    solve(&mut ls, &[0, 1, 2, 3], None);
    assert_eq!((ls[0].h, ls[3].x, ls[3].y), (20, 98, 70));
    ls[3].w = 80;
    solve(&mut ls, &[0, 1, 2, 3], None);
    assert_eq!((ls[0].h, ls[3].x, ls[3].y), (48, 50, 98));
}

#[test]
fn bounded_fill_redistributes_and_absolute_uses_constraints() {
    let mut ls = tree();
    ls[0].style.container = true;
    ls[0].flow = 2;
    ls[0].gap = 10;
    ls[0].style.insets = Some([4, 15, 6, 5]);
    ls[1].style.sizing = [Fill, Fill];
    ls[2].style.sizing = [Fill, Fill];
    ls[1].style.maximum = [70, 60];
    solve(&mut ls, &[0, 1, 2], None);
    assert_eq!((ls[1].w, ls[1].h, ls[2].w, ls[2].h), (70, 60, 200, 90));
    ls[2].style.absolute = true;
    ls[2].style.constraints = [1, 0];
    ls[0].w = 400;
    ls[0].style.sizing[1] = Hug;
    solve(&mut ls, &[0, 1, 2], Some((0, 300., 100.)));
    assert_eq!((ls[2].x, ls[0].h), (235, 70));
}
#[test]
fn auto_gap_freezes_only_the_hug_axis_and_remembers_manual_gap() {
    let mut ls = tree();
    ls[0].style.container = true;
    ls[0].flow = 2;
    ls[0].gap = 12;
    ls[0].style.sizing = [Hug, Hug];
    ls[0].set_auto_gap(true);
    solve(&mut ls, &[0, 1, 2], None);
    assert_eq!(ls[0].style.sizing, [Fixed, Hug]);
    assert_eq!(ls[2].x, 310);
    ls[0].set_auto_gap(false);
    solve(&mut ls, &[0, 1, 2], None);
    assert_eq!(ls[2].x, 102);
    ls[0].flow = 3;
    ls[0].set_auto_gap(true);
    assert!(!ls[0].auto_gap());
}
#[test]
fn between_uses_only_visible_flow_members() {
    let mut ls = tree();
    ls[0].style.container = true;
    ls[0].flow = 1;
    ls[0].style.distribute = true;
    ls[0].style.insets = Some([3, 10, 7, 20]);
    ls.push(ls[1].clone());
    ls[3].visible = false;
    solve(&mut ls, &[0, 1, 2, 3], None);
    assert_eq!((ls[1].x, ls[1].y, ls[2].y), (70, 73, 143));
}
#[test]
fn implicit_grid_matches_explicit_tracks_with_fractional_alignment() {
    let mut ls = tree();
    ls[0].flow = 3;
    ls[0].style.container = true;
    ls[0].style.columns = 2;
    ls[0].style.alignment = 4;
    ls[0].gap = 5;
    ls[0].set_fraction(0, 50.25);
    ls[0].set_fraction(2, 300.25);
    ls[1].style.sizing = [Fill; 2];
    ls[2].set_fraction(2, 40.125);
    solve(&mut ls, &[0, 1, 2], []);
    assert_eq!(ls[1].exact(2), 147.625);
    assert_eq!(ls[1].h, 100);
    assert_eq!(ls[2].exact(0), 256.625);
    assert_eq!(ls[2].y, 110);
    let implicit = ls.clone();
    ls[0].style.tracks = Some([vec![-1, -1], vec![-1]]);
    solve(&mut ls, &[0, 1, 2], []);
    assert_eq!(ls[1..], implicit[1..]);
}

#[test]
fn hugging_grid_counts_fixed_tracks_and_gutters_once() {
    let mut ls = tree();
    ls[0].flow = 3;
    ls[0].style.container = true;
    ls[0].style.columns = 3;
    ls[0].style.sizing = [Hug; 2];
    ls[0].style.tracks = Some([vec![80, -1, -2], vec![-1]]);
    ls[0].gap = 5;
    ls[1].w = 110;
    ls[1].set_fraction(2, 110.25);
    ls[1].style.span = [2, 1];
    solve(&mut ls, &[0, 1, 2], []);
    assert_eq!(ls[0].exact(2), 165.75);
    assert_eq!(ls[2].exact(0), 165.25);
    assert_eq!(ls[0].h, 20);
}

#[test]
fn fractional_fill_rewraps_before_hug_height_is_final() {
    let mut ls = tree();
    ls[0].style.container = true;
    ls[0].flow = 2;
    ls[0].w = 80;
    ls[0].set_fraction(2, 79.75);
    ls[0].style.sizing[1] = Hug;
    let mut child = ls[0].clone();
    child.parent = Some(0);
    child.style.wrap = true;
    child.style.sizing[0] = Fill;
    child.gap = 0;
    child.style.gap_y = 4;
    child.set_fraction(2, 80.);
    ls.push(child);
    ls[1].parent = Some(3);
    ls[2].parent = Some(3);
    solve(&mut ls, &[0, 1, 2, 3], []);
    assert_eq!(ls[0].h, 44);
    assert_eq!(ls[2].y, 94);
}

#[test]
fn resizing_into_available_space_respects_padding_gaps_and_limits() {
    let mut ls = tree();
    ls[0].style.container = true;
    ls[0].flow = 2;
    ls[0].style.insets = Some([4, 10, 6, 20]);
    ls[0].gap = 8;
    ls[1].w = 222;
    ls[1].h = 90;
    let modes = |ls: &[Layer]| drag_sizing(ls, &[1, 2], 1, [40, 20]);
    assert_eq!(modes(&ls), [Fill, Fill]);
    // A fractional slot can round to the limit without actually fitting.
    ls[0].set_fraction(2, 300.25);
    ls[1].style.maximum[0] = 222;
    assert_eq!(modes(&ls), [Fixed, Fill]);
    ls[0].set_fraction(2, 300.);
    ls[1].w = 221;
    ls[1].style.maximum[0] = 221;
    assert_eq!(modes(&ls), [Fixed, Fill]);
    ls[0].style.sizing[1] = Hug;
    assert_eq!(modes(&ls), [Fixed, Fixed]);
    ls[2].style.absolute = true;
    ls[1].style.maximum[0] = 0;
    ls[1].w = 270;
    assert_eq!(modes(&ls), [Fill, Fixed]);
    ls[1].style.absolute = true;
    assert_eq!(modes(&ls), [Fixed, Fixed]);
}

#[test]
fn grid_drag_fills_spanned_cell_only_on_resized_axis() {
    let mut ls = tree();
    ls[0].style.container = true;
    ls[0].flow = 3;
    ls[0].style.columns = 3;
    ls[0].gap = 5;
    ls[0].style.tracks = Some([vec![50, -1, -2], vec![20]]);
    ls[1].style.span = [2, 1];
    ls[1].w = 135;
    assert_eq!(drag_sizing(&ls, &[1, 2], 1, [40, 20]), [Fill, Fixed]);
    ls[1].w = 136;
    assert_eq!(drag_sizing(&ls, &[1, 2], 1, [40, 20]), [Fixed, Fixed]);
}

#[test]
fn fractional_size_cannot_escape_limits_by_rounding() {
    let mut ls = tree();
    ls[1].style.minimum[0] = 40;
    ls[1].style.maximum[1] = 20;
    ls[1].set_fraction(2, 39.875);
    ls[1].set_fraction(3, 20.25);
    solve(&mut ls, &[0, 1, 2], []);
    assert_eq!([ls[1].exact(2), ls[1].exact(3)], [40., 20.]);
}

#[test]
fn cross_fill_rewrap_does_not_reuse_previous_full_height_or_width() {
    for main in 0..2 {
        let cross = 1 - main;
        let mut ls = tree();
        ls[0].flow = if main == 0 { 2 } else { 1 };
        ls[0].style.container = true;
        ls[0].style.wrap = true;
        ls[0].gap = 0;
        ls[0].style.gap_y = 8;
        ls[0].resize_axis(main, 120);
        ls[0].resize_axis(cross, 108);
        ls.push(ls[1].clone());
        for l in &mut ls[1..] {
            l.resize_axis(main, 40);
            l.resize_axis(cross, 20);
        }
        ls[1].style.sizing[cross] = Fill;
        solve(&mut ls, &[0, 1, 2, 3], []);
        assert_eq!(ls[1].dim(cross), 108);
        ls[0].resize_axis(main, 80);
        solve(&mut ls, &[0, 1, 2, 3], []);
        assert_eq!(ls[1].dim(cross), 20);
        assert_eq!(ls[3].exact(cross) - ls[0].exact(cross), 28.);
        ls[2].style.sizing[cross] = Fill;
        ls[3].style.sizing[cross] = Fill;
        solve(&mut ls, &[0, 1, 2, 3], []);
        assert_eq!(ls[1].dim(cross), 50);
        assert_eq!(ls[3].dim(cross), 50);
        assert_eq!(ls[3].exact(cross) - ls[0].exact(cross), 58.);
        for child in &mut ls[1..=2] {
            child.style.maximum[cross] = 18;
        }
        solve(&mut ls, &[0, 1, 2, 3], []);
        assert_eq!(ls[1].dim(cross), 18);
        assert_eq!(gap_centers(&ls, 0, &[1, 2, 3])[cross].unwrap()[cross], 54.);
    }
}

#[test]
fn linked_dimensions_keep_fractional_ratio_and_respect_both_limits() {
    let mut l = tree().remove(1);
    l.style.sizing = [Fill, Hug];
    set_dimension(&mut l, 0, 83.5, true);
    assert_eq!([l.exact(2), l.exact(3)], [83.5, 41.75]);
    assert_eq!(l.style.sizing, [Fixed; 2]);
    l.style.maximum[0] = 100;
    set_dimension(&mut l, 1, 90., true);
    assert_eq!([l.exact(2), l.exact(3)], [100., 50.]);
    l.style.minimum[1] = 25;
    set_dimension(&mut l, 0, 30., true);
    assert_eq!([l.exact(2), l.exact(3)], [50., 25.]);
    set_dimension(&mut l, 1, 16000.375, false);
    assert_eq!([l.exact(2), l.exact(3)], [50., 16000.375]);
}

#[test]
fn gap_handles_follow_actual_tracks_not_child_bounds() {
    let mut ls = tree();
    ls[0].style.container = true;
    ls[0].flow = 3;
    ls[0].style.columns = 3;
    ls[0].style.tracks = Some([vec![60, 80, 100], vec![36, 40]]);
    ls[0].style.insets = Some([6, 0, 0, 10]);
    ls[0].gap = 8;
    ls[0].style.gap_y = 12;
    ls[1].style.span = [2, 1];
    ls[1].w = 14;
    assert_eq!(
        gap_centers(&ls, 0, &[1, 2]),
        [Some([162., 24.]), Some([84., 48.])]
    );
}

#[test]
fn gap_handles_follow_wrapped_lines_strokes_and_exclusions() {
    let mut ls = tree();
    ls[0].style.container = true;
    ls[0].flow = 2;
    ls[0].style.wrap = true;
    ls[0].w = 100;
    ls[0].gap = 8;
    ls[0].style.gap_y = 10;
    ls[0].style.include_strokes = true;
    ls.push(ls[1].clone());
    ls[1].stroke = true;
    ls[1].style.stroke_position = 2;
    ls[1].style.weight = 3;
    solve(&mut ls, &[0, 1, 2, 3], []);
    assert_eq!(
        gap_centers(&ls, 0, &[1, 2, 3]),
        [Some([50., 13.]), Some([50., 31.])]
    );
    ls[2].visible = false;
    ls[3].style.absolute = true;
    assert_eq!(gap_centers(&ls, 0, &[1, 2, 3]), [None, None]);
}

#[test]
fn keyboard_lanes_respect_wrap_and_grid_spans() {
    let mut ls = tree();
    ls[0].style.container = true;
    ls[0].flow = 3;
    ls[0].style.columns = 3;
    ls.extend(vec![ls[1].clone(); 5]);
    ls[1].style.span = [2, 1];
    ls[3].style.absolute = true;
    ls[4].visible = false;
    let children = [1, 2, 3, 4, 5, 6, 7];
    assert_eq!(
        reorder_lanes(&ls, 0, &children, 0),
        vec![vec![1, 2], vec![5, 6, 7]]
    );
    assert_eq!(
        reorder_lanes(&ls, 0, &children, 1),
        vec![vec![1, 5], vec![6], vec![2, 7]]
    );
    for main in 0..=1 {
        ls[0].flow = if main == 0 { 2 } else { 1 };
        ls[0].style.wrap = true;
        ls[0].gap = 0;
        ls[0].resize_axis(main, 80);
        for child in &mut ls[1..] {
            child.resize_axis(main, 40)
        }
        assert_eq!(
            reorder_lanes(&ls, 0, &children, main),
            vec![vec![1, 2], vec![5, 6], vec![7]]
        );
        assert_eq!(
            reorder_lanes(&ls, 0, &children, 1 - main),
            vec![vec![1, 5, 7], vec![2, 6]]
        );
    }
}

#[test]
fn fractional_frame_constraints_keep_local_offsets_and_reverse_cleanly() {
    let mut ls = tree();
    ls[0].translate_precise(0.25, 0.);
    ls[0].set_fraction(2, 300.375);
    ls[0].set_fraction(3, 100.25);
    ls[1].style.constraints = [1, 2];
    ls[2].style.constraints = [3, 4];
    ls[2].set_fraction(2, 40.125);
    ls[2].set_fraction(3, 20.25);
    solve(&mut ls, &[0, 1, 2], [(0, 300., 100.)]);
    assert_eq!([ls[1].exact(0), ls[1].exact(1)], [60.375, 80.125]);
    assert_eq!(
        [ls[2].exact(2), ls[2].exact(1), ls[2].exact(3)],
        [40.5, 80.025, 20.301]
    );
    ls[0].set_fraction(2, 300.);
    ls[0].set_fraction(3, 100.);
    solve(&mut ls, &[0, 1, 2], [(0, 300.375, 100.25)]);
    assert_eq!([ls[1].exact(0), ls[1].exact(1)], [60., 80.]);
    assert_eq!(
        [ls[2].exact(2), ls[2].exact(1), ls[2].exact(3)],
        [40.125, 80., 20.25]
    );
}

#[test]
fn gap_handles_cover_all_vertical_gaps_inside_padding() {
    let mut ls = tree();
    ls.push(ls[1].clone());
    ls[0].style.container = true;
    ls[0].flow = 1;
    ls[0].gap = 8;
    ls[0].style.insets = Some([4, 10, 4, 10]);
    solve(&mut ls, &[0, 1, 2, 3], []);
    let g = gap_marks(&ls, 0, &[1, 2, 3]);
    assert!(g[0].is_empty());
    assert_eq!(g[1].len(), 2);
    assert_eq!(g[1][0].size, [280., 8.]);
    assert_eq!(g[1][1].center, [150., 56.]);
}

#[test]
fn resize_branch_matches_full_layout_and_skips_other_roots() {
    let mut ls = tree();
    ls[0].style.container = true;
    ls[0].flow = 2;
    ls[0].gap = 12;
    ls[1].style.sizing[0] = Fill;
    ls[0].w = 400;
    let mut other = Layer::new("other", 0);
    other.kind = 1;
    other.w = 50;
    other.style.minimum[0] = 400;
    ls.push(other);
    let parents = ls.iter().map(|l| (l.page, l.parent)).collect::<Vec<_>>();
    let index = crate::tree::index_pages(&parents, &[3, 0, 1, 2], &Default::default());
    let mut expected = ls.clone();
    solve(&mut expected, &[0, 1, 2], [(0, 300., 100.)]);
    solve_root(&mut ls, &index, 0, 0, Some((0, 300., 100.)));
    assert!(ls == expected);
    assert_eq!(ls[1].w, 348);
    assert_eq!(ls[3].w, 50);
}

#[test]
fn font_auto_size_cache_tracks_indent_constraints_and_content() {
    let runtime = ui::element::Runtime::default();
    let _guard = runtime.enter();
    let mut l = Layer::new("Label", 0);
    l.style.typography.no_kerning = true;
    l.kind = 4;
    l.style.sizing = [Hug; 2];
    l.content = "AV".into();
    l.measure_label();
    let base = l.w;
    l.style.typography.indent = 17;
    l.measure_label();
    assert_eq!(l.w, base + 17);
    l.content = "AV AV AV".into();
    l.measure_label();
    assert!(l.w > base + 17);
    l.style.maximum[0] = base + 17;
    l.measure_label();
    assert_eq!(l.w, base + 17);
    assert!(l.h > l.leading());
    l.style.maximum[0] = 0;
    l.content = "AV".into();
    l.measure_label();
    assert_eq!(l.w, base + 17);
    assert!((l.exact(3) - f64::from(l.leading_px())).abs() < 0.001);
    let measured = [l.exact(2), l.exact(3)];
    l.measure_label();
    assert_eq!(measured, [l.exact(2), l.exact(3)]);
}

#[test]
fn animated_layout_nested_reflow_moves_keys_once() {
    let mut ls = tree();
    ls[0].flow = 2;
    ls[0].style.container = true;
    ls[1].kind = 1;
    ls[2].parent = Some(1);
    for layer in &mut ls[1..] {
        let k = document::Key::from_layer(layer, 0);
        layer.style.keys.push(k);
    }
    solve(&mut ls, &[0, 1, 2], []);
    assert_ne!(ls[1].x, 60);
    for layer in &ls[1..] {
        let key = layer.style.keys[0];
        assert_eq!((key.x, key.y), (layer.x, layer.y));
    }
    let stable = ls.clone();
    solve(&mut ls, &[0, 1, 2], []);
    assert!(ls == stable);
}

#[test]
fn animated_layout_constraints_preserve_motion_offsets() {
    let mut ls = tree();
    ls[1].style.constraints = [1, 2];
    let mut k = document::Key::from_layer(&ls[1], 0);
    k.x += 7;
    k.y -= 4;
    ls[1].style.keys.push(k);
    solve(&mut ls, &[0, 1, 2], [(0, 260., 75.)]);
    let child = &ls[1];
    let k = child.style.keys[0];
    assert_eq!((k.x - child.x, k.y - child.y), (7, -4));
}
