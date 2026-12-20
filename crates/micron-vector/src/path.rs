//! Normalized editable paths. Full annuli store two loops in one node list.
//! The connectors and trailing editing anchor are not visible geometry.
use crate::{Layer, Point};
use std::ops::Range;

pub type Segment<'a> = (Point, Point, Option<&'a [f32; 4]>);

pub struct Subpath<'a> {
    layer: &'a Layer,
    range: Range<usize>,
}

impl Subpath<'_> {
    pub fn first(&self) -> Point {
        self.layer.points[self.range.start]
    }
    pub fn last(&self) -> Point {
        self.layer.points[self.range.end - 1]
    }
    pub fn segments(&self) -> impl Iterator<Item = Segment<'_>> {
        let start = self.range.start;
        let curves = self.layer.style.curves.as_ref();
        self.layer.points[self.range.clone()]
            .windows(2)
            .enumerate()
            .map(move |(i, p)| (p[0], p[1], curves.and_then(|map| map.get(&(start + i)))))
    }
}

pub fn subpaths(layer: &Layer, range: Range<usize>) -> impl Iterator<Item = Subpath<'_>> {
    let mut start = range.start;
    let stop = range.end.min(layer.points.len());
    let split = layer
        .style
        .arc
        .is_some_and(|[_, s, r]| s.unsigned_abs() == 100 && r > 0);
    std::iter::from_fn(move || {
        while start < stop {
            let end = if split {
                (start + 1..stop)
                    .find(|&i| layer.ring_break(i))
                    .unwrap_or(stop)
            } else {
                stop
            };
            let range = start..end;
            start = end;
            if !split || range.len() > 1 {
                return Some(Subpath { layer, range });
            }
        }
        None
    })
}

#[test]
fn annulus_has_two_independent_strokes() {
    let mut l = Layer::new("Ring", 0);
    l.kind = 7;
    l.w = 200;
    l.h = 200;
    l.filled = true;
    l.style.weight = 1;
    for sweep in [100, -100] {
        crate::shapes::arc(&mut l, 0, sweep, 50);
        assert_eq!(subpaths(&l, 0..l.points.len()).count(), 2);
        assert_eq!(crate::boolean::local_rings(&l).unwrap().len(), 2);
        assert!(crate::hit::stroke_hit(&l, 200., 100., 1.));
        assert!(crate::hit::stroke_hit(&l, 150., 100., 1.));
        assert!(!crate::hit::stroke_hit(&l, 175., 100., 1.));
        l.stroke = true;
        l.style.width_profile = 1;
        assert_eq!(crate::profiled_strokes(&l).unwrap().count(), 2);
        assert!(!crate::hit::stroke_hit(&l, 175., 100., 1.));
        l.style.width_profile = 0;
    }
    crate::shapes::arc(&mut l, 0, 50, 50);
    assert_eq!(subpaths(&l, 0..l.points.len()).count(), 1);
    assert!(crate::hit::stroke_hit(&l, 175., 100., 1.));
}
