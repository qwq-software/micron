use crate::{Layer, closed, geometry};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Mirror {
    #[default]
    None,
    Angle,
    Both,
}

/// Link the opposite control in pixel space. At the closing seam the two
/// copies of the anchor share a tangent. Open ends have no opposite handle.
pub fn link_handle(l: &mut Layer, segment: usize, side: usize, mode: Mirror) -> Option<()> {
    if mode == Mirror::None || side > 1 || segment >= l.points.len().checked_sub(1)? {
        return None;
    }
    let last = l.points.len() - 1;
    let node = segment + side;
    let opposite = if side == 0 {
        if node == 0 {
            if !closed(&l.points) {
                return None;
            }
            last - 1
        } else {
            node - 1
        }
    } else if node == last {
        if !closed(&l.points) {
            return None;
        }
        0
    } else {
        node
    };
    let (w, h) = (l.exact(2) as f32, l.exact(3) as f32);
    let (x, y) = l.points[node];
    let curves = l.style.curves.as_mut()?;
    let a = curves.get(&segment)?;
    let (dx, dy) = (x - a[2 * side], y - a[2 * side + 1]);
    let length = (dx * w).hypot(dy * h);
    if length < 0.0001 {
        return None;
    }
    let b = curves.get_mut(&opposite)?;
    let j = 2 * (1 - side);
    let scale = if mode == Mirror::Angle {
        ((b[j] - x) * w).hypot((b[j + 1] - y) * h) / length
    } else {
        1.
    };
    b[j] = x + dx * scale;
    b[j + 1] = y + dy * scale;
    if !(0. ..=1.).contains(&b[j]) || !(0. ..=1.).contains(&b[j + 1]) {
        geometry::rebox(l)?;
    }
    Some(())
}

#[test]
fn mirror_respects_pixel_lengths_and_open_ends() {
    let mut l = Layer::new("Path", 0);
    l.w = 200;
    l.h = 100;
    l.points = vec![(0., 0.), (0.5, 0.5), (1., 1.)];
    l.style.curves = Some([(0, [0., 0., 0.5, 0.3]), (1, [0.75, 0.5, 1., 1.])].into());
    assert!(link_handle(&mut l, 0, 0, Mirror::Both).is_none());
    link_handle(&mut l, 1, 0, Mirror::Angle).unwrap();
    assert_eq!(l.style.curves.as_ref().unwrap()[&0][2..], [0.4, 0.5]);
    link_handle(&mut l, 1, 0, Mirror::Both).unwrap();
    assert_eq!(l.style.curves.as_ref().unwrap()[&0][2..], [0.25, 0.5]);
}

#[test]
fn mirror_links_both_directions_across_the_closing_seam() {
    let mut l = Layer::new("Loop", 0);
    l.w = 100;
    l.h = 100;
    l.points = vec![(0.5, 0.5), (1., 0.), (0., 1.), (0.5, 0.5)];
    l.style.curves = Some([(0, [0.75, 0.5, 1., 0.]), (2, [0., 1., 0.5, 0.25])].into());
    link_handle(&mut l, 0, 0, Mirror::Both).unwrap();
    assert_eq!(l.style.curves.as_ref().unwrap()[&2][2..], [0.25, 0.5]);
    l.style.curves.as_mut().unwrap().get_mut(&2).unwrap()[3] = 0.25;
    link_handle(&mut l, 2, 1, Mirror::Both).unwrap();
    assert_eq!(l.style.curves.as_ref().unwrap()[&0][..2], [0.75, 0.75]);
}
