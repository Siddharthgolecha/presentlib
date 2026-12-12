//! The node outline at its flow-facing side centres.

use presentlib_ir::ShapeKind;

/// How far the real outline of a node lies from its centre along the flow axis, at `offset`
/// from the centre across it. Rectangles are flat; diamonds and circles are not.
pub(super) fn outline_depth(shape: ShapeKind, flow: f32, cross: f32, offset: f32) -> f32 {
    let half_flow = flow * 0.5;
    let reach = (offset.abs() / (cross * 0.5)).min(1.0);
    match shape {
        ShapeKind::Diamond => half_flow * (1.0 - reach),
        ShapeKind::Circle => half_flow * (1.0 - reach * reach).sqrt(),
        _ => half_flow,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_diamond_outline_recedes_away_from_the_middle() {
        let middle = outline_depth(ShapeKind::Diamond, 100.0, 50.0, 0.0);
        let off = outline_depth(ShapeKind::Diamond, 100.0, 50.0, 12.5);
        assert_eq!(middle, 50.0);
        assert!((off - 25.0).abs() < 1e-3);
    }

    #[test]
    fn a_circle_outline_follows_the_circle() {
        let depth = outline_depth(ShapeKind::Circle, 60.0, 60.0, 18.0);
        assert!((depth - 24.0).abs() < 1e-3, "{depth}");
    }

    #[test]
    fn a_rectangle_is_flat() {
        assert_eq!(outline_depth(ShapeKind::Rect, 80.0, 40.0, 15.0), 40.0);
    }
}
