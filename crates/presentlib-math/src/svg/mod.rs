//! Pure-Rust vector SVG renderer and intrinsic box measurement for `MathNode`.

mod inline;
mod measure;
mod render;

pub use inline::{to_inline_svg_tspans, to_unicode_inline};
pub use measure::measure_node;
pub(crate) use render::FONT_FAMILY;
pub(crate) use render::render_inline;
pub use render::{MathBoxParams, render_svg_box};

/// Fraction of the font size used for sub/superscript, fraction and limit content.
const SCRIPT_SCALE: f32 = 0.7;
/// Fraction of the font size between stacked rows (matrices, cases, aligned blocks).
const ROW_GAP_RATIO: f32 = 0.35;
/// Fraction of the font size between matrix columns.
const COLUMN_GAP_RATIO: f32 = 0.9;
/// Depth of the math axis below the text baseline, as a fraction of the font size.
const AXIS_DEPTH_RATIO: f32 = 0.25;
