//! Shape emitters: boxes, preset geometry, text boxes, bullets, math, pictures and connectors.

mod connector;
pub(crate) use connector::connector_can_attach;
mod geometry;
mod picture;
mod text;

pub use connector::{ConnectorSpec, emit_connector_shape};
pub use geometry::{emit_box_shape, emit_geom_shape};
pub use picture::{MediaPictureInputs, emit_media_picture, emit_picture, emit_svg_picture};
pub use text::{BulletList, emit_bullets_shape, emit_math_shape, emit_text_shape};
