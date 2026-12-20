//! Convert an entire SVG or fall back to the existing sandboxed renderer.
//! Coordinates are resolved after CSS layout, without involving paths in flex/grid.
use super::*;
mod gradient;
mod text;
use resvg::{tiny_skia::PathSegment, usvg};

#[derive(Clone)]
pub(super) enum Artwork {
    Raster(Bitmap),
    Vector(Vector),
}
#[derive(Clone)]
pub(super) struct Vector {
    pub size: [f32; 2],
    pub motion: css::motion::SvgMotion,
    paths: Vec<(Layer, [f32; 4], f32)>,
}
impl Vector {
    pub fn parse(tree: &usvg::Tree) -> Option<Self> {
        let mut art = Self {
            size: [tree.size().width(), tree.size().height()],
            paths: vec![],
            motion: Default::default(),
        };
        let mut budget = 16384;
        art.collect(tree.root(), &mut budget)?;
        (!art.paths.is_empty()).then_some(art)
    }
    pub fn count(&self) -> usize {
        self.paths.len()
    }
    pub fn points(&self) -> usize {
        self.paths.iter().map(|(l, _, _)| l.points.len()).sum()
    }
    fn collect(&mut self, group: &usvg::Group, budget: &mut usize) -> Option<()> {
        if group.should_isolate() {
            return None;
        }
        for node in group.children() {
            match node {
                usvg::Node::Text(t) => {
                    if self.paths.len() >= 256 {
                        return None;
                    }
                    let item = text::layer(t)?;
                    *budget = budget.checked_sub(item.0.content.chars().count())?;
                    self.paths.push(item);
                }
                usvg::Node::Group(g) => self.collect(g, budget)?,
                usvg::Node::Path(p) if !p.is_visible() => continue,
                usvg::Node::Path(p) => {
                    let path = p.data().clone().transform(p.abs_transform())?;
                    // Keep filled compound paths together: splitting would fill their holes.
                    if p.fill().is_none()
                        && path
                            .segments()
                            .filter(|s| matches!(s, PathSegment::MoveTo(_)))
                            .nth(1)
                            .is_some()
                    {
                        let mut builder = resvg::tiny_skia::PathBuilder::new();
                        let mut started = false;
                        for seg in path.segments() {
                            match seg {
                                PathSegment::MoveTo(q) => {
                                    if started {
                                        self.add_path(p, builder.finish()?, budget)?;
                                        builder = resvg::tiny_skia::PathBuilder::new();
                                    }
                                    builder.move_to(q.x, q.y);
                                    started = true;
                                }
                                PathSegment::LineTo(q) => builder.line_to(q.x, q.y),
                                PathSegment::QuadTo(a, q) => builder.quad_to(a.x, a.y, q.x, q.y),
                                PathSegment::CubicTo(a, b, q) => {
                                    builder.cubic_to(a.x, a.y, b.x, b.y, q.x, q.y)
                                }
                                PathSegment::Close => builder.close(),
                            }
                        }
                        self.add_path(p, builder.finish()?, budget)?;
                    } else {
                        self.add_path(p, path, budget)?;
                    }
                }
                _ => return None,
            }
        }
        Some(())
    }
    fn add_path(
        &mut self,
        p: &usvg::Path,
        path: resvg::tiny_skia::Path,
        budget: &mut usize,
    ) -> Option<()> {
        if self.paths.len() >= 256 {
            return None;
        }
        let b = path.bounds();
        let w = b.width().max(f32::EPSILON);
        let h = b.height().max(f32::EPSILON);
        let point = |q: resvg::tiny_skia::Point| {
            (
                ((q.x - b.left()) / w).clamp(0., 1.),
                ((q.y - b.top()) / h).clamp(0., 1.),
            )
        };
        let mut l = Layer::new(if p.id().is_empty() { "Vector" } else { p.id() }, 0);
        l.kind = 3;
        l.filled = p.fill().is_some();
        if let Some(fill) = p.fill() {
            gradient::apply(&mut l, p, b, fill)?;
        }
        l.stroke = p.stroke().is_some();
        let mut weight = 0.;
        if let Some(stroke) = p.stroke() {
            let (sx, sy) = p.abs_transform().get_scale();
            if (sx - sy).abs() > 0.001 {
                return None;
            }
            weight = stroke.width().get() * sx;
            if let Some(dashes) = stroke.dasharray() {
                if stroke.dashoffset() != 0. || dashes.len() > 64 {
                    return None;
                }
                let mut pattern = Vec::with_capacity(dashes.len());
                for &dash in dashes {
                    let length = dash * sx;
                    if (length - length.round()).abs() > 0.001 {
                        return None;
                    }
                    pattern.push(length.round() as i32);
                }
                if !Layer::valid_dash(&pattern) {
                    return None;
                }
                l.style.stroke_dash = Some(pattern);
            }
            l.style.stroke_color = solid(stroke.paint())?;
            l.style.stroke_alpha = (stroke.opacity().get() * 100.).round() as i32;
            l.style.stroke_position = 1;
            l.style.cap = match stroke.linecap() {
                usvg::LineCap::Butt => 0,
                usvg::LineCap::Round => 1,
                usvg::LineCap::Square => 2,
            };
            l.style.stroke_join = match stroke.linejoin() {
                usvg::LineJoin::Round => 0,
                usvg::LineJoin::Bevel => 2,
                _ => 1,
            };
        }
        let mut closed = false;
        for segment in path.segments() {
            *budget = budget.checked_sub(1)?;
            if closed || l.points.len() >= 4096 {
                return None;
            }
            let (end, controls) = match segment {
                PathSegment::MoveTo(q) if l.points.is_empty() => (point(q), None),
                PathSegment::MoveTo(_) => return None,
                PathSegment::LineTo(q) => (point(q), None),
                PathSegment::CubicTo(a, b, q) => {
                    let ((x, y), (u, v)) = (point(a), point(b));
                    (point(q), Some([x, y, u, v]))
                }
                PathSegment::QuadTo(c, q) => {
                    let &(x, y) = l.points.last()?;
                    let (u, v) = point(q);
                    let (a, b) = point(c);
                    (
                        (u, v),
                        Some([
                            (x + 2. * a) / 3.,
                            (y + 2. * b) / 3.,
                            (u + 2. * a) / 3.,
                            (v + 2. * b) / 3.,
                        ]),
                    )
                }
                PathSegment::Close => {
                    closed = true;
                    if !l.filled && l.points.first() != l.points.last() {
                        let first = *l.points.first()?;
                        l.points.push(first);
                    }
                    continue;
                }
            };
            if let Some(ctrl) = controls {
                let index = l.points.len().checked_sub(1)?;
                l.style
                    .curves
                    .get_or_insert_with(Default::default)
                    .insert(index, ctrl);
            }
            l.points.push(end);
        }
        if !closed && l.stroke && l.points.len() == 2 && l.style.curves.is_none() {
            l.filled = false;
        }
        if l.points.len() < 2 || (!closed && l.stroke && l.filled) {
            return None;
        }
        self.paths.push((l, [b.left(), b.top(), w, h], weight));
        Some(())
    }
    pub fn place<'a>(
        self,
        parent: usize,
        frame: &Layer,
        budget: &'a Cell<usize>,
    ) -> impl Iterator<Item = Result<Layer>> + use<'a> {
        let sx = frame.w as f32 / self.size[0];
        let sy = frame.h as f32 / self.size[1];
        let (x, y) = (frame.x, frame.y);
        self.paths
            .into_iter()
            .map(move |(mut l, [left, top, w, h], weight)| {
                l.parent = Some(parent);
                l.style.absolute = true;
                l.x = x.saturating_add((left * sx).round() as i32);
                l.y = y.saturating_add((top * sy).round() as i32);
                l.w = ((w * sx).round() as i32).max(1);
                l.h = ((h * sy).round() as i32).max(1);
                if l.stroke {
                    let scale = sx.min(sy);
                    l.style.set_stroke_width(weight * scale);
                    if let Some(pattern) = &mut l.style.stroke_dash {
                        for length in pattern {
                            *length = (*length as f32 * scale).round().clamp(1., 10000.) as i32;
                        }
                    }
                }
                if l.kind == 4 {
                    l.font_size = (l.font_size as f32 * sy).round().clamp(1., 512.) as i32;
                    l.style.line_height = l.h.min(10000);
                    l.style.tracking =
                        (l.style.tracking as f32 * sx).round().clamp(-100., 500.) as i32;
                }
                if l.style.gradient == 1 && sx != sy {
                    let (sin, cos) = (l.style.gradient_angle as f32).to_radians().sin_cos();
                    l.style.gradient_angle =
                        ((sin * sx).atan2(cos * sy).to_degrees().round() as i32).rem_euclid(360);
                    let angle = l.style.gradient_angle;
                    if let Some(space) = &mut l.style.gradient_space {
                        space.initial_angle = angle;
                    }
                }
                self.motion.apply(&mut l, [sx, sy], budget)?;
                Ok(l)
            })
    }
}
fn solid(p: &usvg::Paint) -> Option<u32> {
    let usvg::Paint::Color(c) = p else {
        return None;
    };
    Some(u32::from_be_bytes([0, c.red, c.green, c.blue]))
}
