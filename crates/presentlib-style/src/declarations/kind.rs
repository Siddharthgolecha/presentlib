use presentlib_ir::{Align, Color, HAlign, Length, Node, NodeKind, Spacing, TextDir, Theme};

use crate::{BorderSide, BorderStyle, ComputedStyle, Display, FlexDirection};

pub(crate) fn apply_kind_defaults(node: &Node, style: &mut ComputedStyle, theme: &Theme) {
    apply_language_and_direction(node, style);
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
            apply_semantic_box_defaults(node.tag.as_str(), style, theme);
        }
        NodeKind::Fieldset { .. } => apply_fieldset_defaults(style, theme),
        NodeKind::Spacer => {
            style.flex_grow = 1.0;
        }
        NodeKind::Text { text_style, .. } => {
            apply_text_defaults(node, text_style.as_deref(), style, theme);
        }
        NodeKind::Divider { vertical, .. } => apply_divider_defaults(*vertical, style, theme),
        NodeKind::CodeBlock { .. } => apply_code_block_defaults(style, theme),
        _ => {}
    }
    if node.hidden {
        style.display = Display::None;
    }
}

fn apply_language_and_direction(node: &Node, style: &mut ComputedStyle) {
    if let Some(lang) = &node.lang {
        style.lang = Some(lang.clone());
    }
    if let Some(dir) = node.dir {
        style.dir = dir;
        if dir == TextDir::Rtl {
            style.text_align = HAlign::Right;
        }
    }
}

fn apply_fieldset_defaults(style: &mut ComputedStyle, theme: &Theme) {
    style.display = Display::Flex;
    style.flex_direction = FlexDirection::Column;
    style.row_gap = 6.0;
    style.padding = Spacing {
        top: 16.0,
        right: 12.0,
        bottom: 12.0,
        left: 12.0,
    };
    style.border_width = 1.0;
    style.border_color = theme
        .resolve_color("border")
        .or(Some(Color::DEFAULT_BORDER));
    style.border_radius = 4.0;
}

fn apply_text_defaults(
    node: &Node,
    text_style: Option<&str>,
    style: &mut ComputedStyle,
    theme: &Theme,
) {
    if let Some(ts_name) = text_style
        && let Some(ts) = theme.text_styles.get(ts_name)
    {
        style.font_family = ts.font_family.clone();
        style.font_size = ts.font_size;
        style.font_weight = ts.weight;
        style.color = ts.color;
        style.line_height = ts.line_height;
    }
    if matches!(node.tag.as_str(), "cite" | "address") {
        style.italic = true;
    } else if node.tag == "dd" {
        style.margin.left = 16.0;
    }
}

fn apply_divider_defaults(vertical: bool, style: &mut ComputedStyle, theme: &Theme) {
    if vertical {
        style.height = Length::Percent(100.0);
    } else {
        style.width = Length::Percent(100.0);
    }
    if style.border_color.is_none() {
        style.border_color = theme.resolve_color("border");
    }
}

fn apply_code_block_defaults(style: &mut ComputedStyle, theme: &Theme) {
    style.font_family = theme.mono_font.clone();
    style.font_size = 11.5;
    style.line_height = 1.4;
    style.padding = Spacing::all(12.0);
    style.border_radius = 6.0;
}

fn apply_semantic_box_defaults(tag: &str, style: &mut ComputedStyle, theme: &Theme) {
    match tag {
        "blockquote" => {
            style.padding = Spacing {
                top: 8.0,
                right: 12.0,
                bottom: 8.0,
                left: 14.0,
            };
            style.row_gap = 6.0;
            style.border_sides.left = Some(BorderSide {
                width: 3.0,
                style: BorderStyle::Solid,
                color: theme
                    .resolve_color("primary")
                    .unwrap_or(Color::DEFAULT_PRIMARY),
            });
            style.italic = true;
        }
        "figure" => {
            style.row_gap = 6.0;
        }
        "dl" => {
            style.row_gap = 4.0;
        }
        "address" => {
            style.italic = true;
        }
        _ => {}
    }
}
