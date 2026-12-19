//! Vector geometry shared by canvas gestures, inspector edits and export.
//! Paths use normalized local coordinates. Stroke outlines use layer pixels.
use micron_document::document::Layer;
pub type Point = (f32, f32);
pub mod compound;
mod geometry;
mod nodes;
mod operations;
mod primitives;
pub mod shapes;
mod stroke;
pub mod width;

pub use geometry::{closed, inside, moved, path_copy, pull_curve, sample, screen, translate_nodes};
pub use nodes::{cut, erased, reverse_path, split_segment};
pub use operations::Operation;
pub use primitives::{editable_points, set_path};
pub use stroke::{centerline, profiled_stroke};

mod tangents;
pub use tangents::{Mirror, link_handle};
