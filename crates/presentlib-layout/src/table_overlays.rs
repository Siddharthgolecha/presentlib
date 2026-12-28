//! Shared geometry and color defaults for table cell overlays.

use presentlib_ir::{Color, Theme};

use crate::Rect;

const HORIZONTAL_PADDING_PT: f32 = 3.0;

/// The full track and the portion filled by the data value.
pub struct DataBarFrames {
    pub track: Rect,
    pub fill: Rect,
}

pub fn data_bar_frames(cell: Rect, value: f32, min: f32, max: f32) -> DataBarFrames {
    let pad = HORIZONTAL_PADDING_PT;
    let track = Rect {
        x: cell.x + pad,
        y: cell.y + cell.height * 0.35,
        width: (cell.width - 2.0 * pad).max(0.0),
        height: cell.height * 0.3,
    };
    let fraction = if max > min {
        ((value - min) / (max - min)).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let fill = Rect {
        width: track.width * fraction,
        ..track
    };
    DataBarFrames { track, fill }
}

/// Place the sparkline in the middle half of the cell. A narrow cell can use at most half its
/// width as padding on either side. At least two samples are needed to draw a line.
pub fn sparkline_points(
    cell: Rect,
    values: &[f32],
) -> Option<impl Iterator<Item = (f32, f32)> + '_> {
    if values.len() < 2 {
        return None;
    }
    let min = values.iter().copied().fold(f32::INFINITY, f32::min);
    let max = values.iter().copied().fold(f32::NEG_INFINITY, f32::max);
    let span = (max - min).max(0.0001);
    let pad_x = HORIZONTAL_PADDING_PT.min(cell.width * 0.5);
    let pad_y = (cell.height * 0.25).max(3.0).min(cell.height * 0.5);
    Some(values.iter().enumerate().map(move |(index, value)| {
        (
            cell.x + pad_x + index as f32 * (cell.width - 2.0 * pad_x) / (values.len() - 1) as f32,
            cell.y + cell.height - pad_y - (value - min) / span * (cell.height - 2.0 * pad_y),
        )
    }))
}

/// Resolve a color token for a metric or shape overlay.
pub fn overlay_color(theme: &Theme, authored: Option<&str>) -> Color {
    authored
        .and_then(|color| theme.resolve_color(color))
        .or_else(|| theme.resolve_color("primary"))
        .unwrap_or(Color::rgb(15, 98, 254))
}
