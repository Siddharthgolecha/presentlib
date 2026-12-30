use presentlib_ir::{Align, Color, HAlign, Length, Node, NodeKind, Spacing, Theme};

use crate::{BorderSide, BorderStyle, ComputedStyle, Display, FlexDirection};

#[derive(Clone, Copy, Default)]
pub(crate) struct TypographyOverrides(u8);

impl TypographyOverrides {
    fn bit(name: &str) -> u8 {
        match name {
            "font" | "font-family" => 1,
            "size" | "font-size" => 2,
            "weight" | "font-weight" => 4,
            "color" => 8,
            "line-height" => 16,
            "text-align" => 32,
            _ => 0,
        }
    }

    pub(crate) fn record(&mut self, name: &str) {
        self.0 |= Self::bit(name);
    }

    pub(crate) fn contains(self, name: &str) -> bool {
        self.0 & Self::bit(name) != 0
    }
}

pub(crate) fn apply_kind_defaults(
    node: &Node,
    style: &mut ComputedStyle,
    theme: &Theme,
    typography: TypographyOverrides,
) {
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
            apply_text_defaults(node, text_style.as_deref(), style, theme, typography);
        }
        NodeKind::Math { .. } if !typography.contains("text-align") => {
            style.text_align = HAlign::Center;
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
        style.resolve_logical_alignment();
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
    typography: TypographyOverrides,
) {
    if let Some(ts_name) = text_style
        && let Some(ts) = theme.text_styles.get(ts_name)
    {
        let explicit = node.attrs.contains_key("text-style");
        if explicit || !typography.contains("font-family") {
            style.font_family.clone_from(&ts.font_family);
            style.font_fallbacks.clear();
            style.font_theme = ts
                .font_role
                .and_then(|role| theme.font_link(role, &ts.font_family));
        }
        if explicit || !typography.contains("font-size") {
            style.font_size = ts.font_size;
        }
        if explicit || !typography.contains("font-weight") {
            style.font_weight = ts.weight;
        }
        if explicit || !typography.contains("color") {
            style.color = ts.color;
        }
        if explicit || !typography.contains("line-height") {
            style.line_height = ts.line_height;
            style.line_height_pt = None;
        }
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
    style.font_fallbacks.clear();
    style.font_theme = None;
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
