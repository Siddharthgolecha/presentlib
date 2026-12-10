use presentlib_ir::{Align, Length, Node, NodeKind, Spacing, Theme};

use crate::{ComputedStyle, Display, FlexDirection};

pub(crate) fn apply_kind_defaults(node: &Node, style: &mut ComputedStyle, theme: &Theme) {
    match &node.kind {
        NodeKind::Row { .. } => {
            style.display = Display::Flex;
            style.flex_direction = FlexDirection::Row;
            style.align_items = Align::Stretch;
        }
        NodeKind::Column { .. } => {
            style.display = Display::Flex;
            style.flex_direction = FlexDirection::Column;
            style.align_items = Align::Stretch;
        }
        NodeKind::Grid { .. } => {
            style.display = Display::Grid;
            style.align_items = Align::Stretch;
        }
        NodeKind::Stack { .. } => {
            style.display = Display::Stack;
        }
        NodeKind::Box { .. } => {
            style.display = Display::Flex;
            style.flex_direction = FlexDirection::Column;
        }
        NodeKind::Spacer => {
            style.flex_grow = 1.0;
        }
        NodeKind::Text { text_style, .. } => {
            if let Some(ts_name) = text_style
                && let Some(ts) = theme.text_styles.get(ts_name)
            {
                style.font_family = ts.font_family.clone();
                style.font_size = ts.font_size;
                style.font_weight = ts.weight;
                style.color = ts.color;
                style.line_height = ts.line_height;
            }
        }
        NodeKind::Divider { vertical, .. } => {
            if *vertical {
                style.height = Length::Percent(100.0);
            } else {
                style.width = Length::Percent(100.0);
            }
            if style.border_color.is_none() {
                style.border_color = theme.resolve_color("border");
            }
        }
        NodeKind::CodeBlock { .. } => {
            style.font_family = theme.mono_font.clone();
            style.font_size = 11.5;
            style.line_height = 1.4;
            style.padding = Spacing::all(12.0);
            style.border_radius = 6.0;
        }
        _ => {}
    }
}
