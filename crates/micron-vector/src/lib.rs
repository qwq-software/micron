//! Vector geometry shared by canvas gestures, inspector edits and export.
//! Paths use normalized local coordinates. Stroke outlines use layer pixels.
use micron_document::document::Layer;
pub type Point = (f32, f32);
pub mod boolean;
pub mod brush;
pub mod compound;
pub mod faces;
mod geometry;
pub mod hit;
mod nodes;
mod operations;
pub mod path;
mod primitives;
pub mod shapes;
mod stroke;
pub mod width;

pub use geometry::{closed, inside, moved, path_copy, pull_curve, sample, screen, translate_nodes};
pub use nodes::{cut, erased, reverse_path, split_segment};
pub use operations::{Operation, tolerance};
/// Constrain a tangent in canvas pixels, preserving the handle length.
pub fn snap_tangent((x, y): Point) -> Point {
    let step = std::f32::consts::FRAC_PI_4;
    let (s, c) = ((y.atan2(x) / step).round() * step).sin_cos();
    let r = x.hypot(y);
    (c * r, s * r)
}
pub use primitives::{editable_points, set_path};
pub use stroke::{centerline, profiled_stroke, profiled_strokes};

mod tangents;
pub use tangents::{Mirror, link_handle};
