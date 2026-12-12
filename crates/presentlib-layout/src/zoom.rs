use crate::{LayoutNode, Rect};
use presentlib_ir::NodeKind;

/// Lay out summary thumbnails in reading order with a consistent gutter.
pub fn zoom_tiles(frame: Rect, count: usize) -> impl Iterator<Item = Rect> {
    let cols = (count.max(1) as f32).sqrt().ceil() as usize;
    let rows = count.max(1).div_ceil(cols);
    let gap = if count <= 1 {
        0.0
    } else {
        6.0_f32
            .min(frame.width / cols as f32 * 0.1)
            .min(frame.height / rows as f32 * 0.1)
    };
    let width = (frame.width - gap * (cols - 1) as f32) / cols as f32;
    let height = (frame.height - gap * (rows - 1) as f32) / rows as f32;
    (0..count).map(move |i| Rect {
        x: frame.x + (i % cols) as f32 * (width + gap),
        y: frame.y + (i / cols) as f32 * (height + gap),
        width,
        height,
    })
}

pub fn contains_zoom(node: &LayoutNode) -> bool {
    matches!(node.node.kind, NodeKind::Zoom { .. }) || node.children.iter().any(contains_zoom)
}
