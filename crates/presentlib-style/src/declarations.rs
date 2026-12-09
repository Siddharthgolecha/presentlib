//! Applying individual CSS declarations and presentational HTML attributes to a [`ComputedStyle`].

use std::collections::HashMap;

use presentlib_ir::units::{parse_length, parse_pt, parse_spacing};
use presentlib_ir::{Align, HAlign, Length, Node, NodeKind, Theme, VAlign, Weight};

use crate::values::{expand_vars, parse_align, parse_justify, parse_linear_gradient, parse_shadow};
use crate::{Background, ComputedStyle, Display, FlexDirection, Position};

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
        _ => {}
    }
}

pub(crate) fn apply_html_attrs(
    node: &Node,
    style: &mut ComputedStyle,
    vars: &HashMap<String, String>,
    theme: &Theme,
) {
    for (k, raw_v) in &node.attrs {
        let v = expand_vars(raw_v, vars);
        match k.as_str() {
            "width" => apply_declaration("width", &v, style, theme),
            "height" => apply_declaration("height", &v, style, theme),
            "flex" => apply_declaration("flex", &v, style, theme),
            "gap" => apply_declaration("gap", &v, style, theme),
            "row-gap" | "row_gap" => apply_declaration("row-gap", &v, style, theme),
            "column-gap" | "column_gap" => apply_declaration("column-gap", &v, style, theme),
            "padding" => apply_declaration("padding", &v, style, theme),
            "margin" => apply_declaration("margin", &v, style, theme),
            "align" | "align-items" => apply_declaration("align-items", &v, style, theme),
            "justify" | "justify-content" => apply_declaration("justify-content", &v, style, theme),
            "align-self" => apply_declaration("align-self", &v, style, theme),
            "bg" | "background" | "fill" => apply_declaration("background", &v, style, theme),
            "color" => apply_declaration("color", &v, style, theme),
            "size" | "font-size" => apply_declaration("font-size", &v, style, theme),
            "weight" | "font-weight" => apply_declaration("font-weight", &v, style, theme),
            "font" | "font-family" => apply_declaration("font-family", &v, style, theme),
            "text-align" => apply_declaration("text-align", &v, style, theme),
            "valign" | "vertical-align" => apply_declaration("vertical-align", &v, style, theme),
            "radius" | "border-radius" => apply_declaration("border-radius", &v, style, theme),
            "border" => apply_declaration("border", &v, style, theme),
            "border-color" | "line" => apply_declaration("border-color", &v, style, theme),
            "border-width" | "line-width" => apply_declaration("border-width", &v, style, theme),
            "opacity" => apply_declaration("opacity", &v, style, theme),
            "span" => {
                if let Ok(n) = v.trim().parse::<usize>() {
                    style.grid_span = n.max(1);
                }
            }
            "x" | "left" => {
                style.position = Position::Absolute;
                apply_declaration("left", &v, style, theme);
            }
            "y" | "top" => {
                style.position = Position::Absolute;
                apply_declaration("top", &v, style, theme);
            }
            _ => {}
        }
    }
}

/// Apply one CSS declaration; unknown properties are ignored.
pub(crate) fn apply_declaration(name: &str, value: &str, style: &mut ComputedStyle, theme: &Theme) {
    let v = value.trim();
    let _handled = apply_layout_declaration(name, v, style)
        || apply_box_model_declaration(name, v, style)
        || apply_decoration_declaration(name, v, style, theme)
        || apply_text_declaration(name, v, style, theme)
        || apply_smartart_declaration(name, v, style);
}

/// Display, flex, alignment, gap and sizing properties.
///
/// Each `apply_*_declaration` returns `true` when `name` belongs to its property group.
fn apply_layout_declaration(name: &str, v: &str, style: &mut ComputedStyle) -> bool {
    match name {
        "display" => match v.to_ascii_lowercase().as_str() {
            "flex" => style.display = Display::Flex,
            "grid" => style.display = Display::Grid,
            "stack" => style.display = Display::Stack,
            "block" => style.display = Display::Block,
            "none" => style.display = Display::None,
            _ => {}
        },
        "flex-direction" => match v.to_ascii_lowercase().as_str() {
            "row" => style.flex_direction = FlexDirection::Row,
            "column" => style.flex_direction = FlexDirection::Column,
            _ => {}
        },
        "flex-wrap" => {
            style.flex_wrap = v.eq_ignore_ascii_case("wrap");
        }
        "flex" => {
            if let Ok(n) = v.split_whitespace().next().unwrap_or("").parse::<f32>() {
                style.flex_grow = n;
            }
        }
        "flex-grow" => {
            if let Ok(n) = v.parse::<f32>() {
                style.flex_grow = n;
            }
        }
        "flex-shrink" => {
            if let Ok(n) = v.parse::<f32>() {
                style.flex_shrink = n;
            }
        }
        "align-items" => {
            if let Some(a) = parse_align(v) {
                style.align_items = a;
            }
        }
        "align-self" => {
            style.align_self = parse_align(v);
        }
        "justify-content" => {
            if let Some(j) = parse_justify(v) {
                style.justify_content = j;
            }
        }
        "gap" => {
            let parts: Vec<&str> = v.split_whitespace().collect();
            if parts.len() == 1 {
                if let Ok(pt) = parse_pt(parts[0]) {
                    style.row_gap = pt;
                    style.column_gap = pt;
                }
            } else if parts.len() >= 2
                && let (Ok(rg), Ok(cg)) = (parse_pt(parts[0]), parse_pt(parts[1]))
            {
                style.row_gap = rg;
                style.column_gap = cg;
            }
        }
        "row-gap" => {
            if let Ok(pt) = parse_pt(v) {
                style.row_gap = pt;
            }
        }
        "column-gap" => {
            if let Ok(pt) = parse_pt(v) {
                style.column_gap = pt;
            }
        }
        "width" => {
            if let Ok(l) = parse_length(v) {
                style.width = l;
            }
        }
        "height" => {
            if let Ok(l) = parse_length(v) {
                style.height = l;
            }
        }
        "min-width" => style.min_width = parse_length(v).ok(),
        "max-width" => style.max_width = parse_length(v).ok(),
        "min-height" => style.min_height = parse_length(v).ok(),
        "max-height" => style.max_height = parse_length(v).ok(),
        _ => return false,
    }
    true
}

/// Padding, margin, positioning and stacking properties.
fn apply_box_model_declaration(name: &str, v: &str, style: &mut ComputedStyle) -> bool {
    match name {
        "padding" => {
            if let Ok(sp) = parse_spacing(v) {
                style.padding = sp;
            }
        }
        "padding-top" => {
            if let Ok(pt) = parse_pt(v) {
                style.padding.top = pt;
            }
        }
        "padding-right" => {
            if let Ok(pt) = parse_pt(v) {
                style.padding.right = pt;
            }
        }
        "padding-bottom" => {
            if let Ok(pt) = parse_pt(v) {
                style.padding.bottom = pt;
            }
        }
        "padding-left" => {
            if let Ok(pt) = parse_pt(v) {
                style.padding.left = pt;
            }
        }
        "margin" => {
            if let Ok(sp) = parse_spacing(v) {
                style.margin = sp;
            }
        }
        "position" => match v.to_ascii_lowercase().as_str() {
            "absolute" => style.position = Position::Absolute,
            "relative" => style.position = Position::Relative,
            _ => {}
        },
        "top" => style.top = parse_length(v).ok(),
        "right" => style.right = parse_length(v).ok(),
        "bottom" => style.bottom = parse_length(v).ok(),
        "left" => style.left = parse_length(v).ok(),
        "z-index" => {
            if let Ok(z) = v.parse::<i32>() {
                style.z_index = z;
            }
        }
        _ => return false,
    }
    true
}

/// Background, border, shadow, opacity and transform properties.
fn apply_decoration_declaration(
    name: &str,
    v: &str,
    style: &mut ComputedStyle,
    theme: &Theme,
) -> bool {
    match name {
        "background" | "background-color" => {
            if v.eq_ignore_ascii_case("none") || v.eq_ignore_ascii_case("transparent") {
                style.background = None;
            } else if let Some(grad) = parse_linear_gradient(v, theme) {
                style.background = Some(Background::Gradient(grad));
            } else if let Some(c) = theme.resolve_color(v) {
                style.background = Some(Background::Solid(c));
            }
        }
        "border" => {
            if v.eq_ignore_ascii_case("none") {
                style.border_width = 0.0;
                style.border_color = None;
            } else {
                for tok in v.split_whitespace() {
                    if let Ok(pt) = parse_pt(tok) {
                        style.border_width = pt;
                    } else if let Some(c) = theme.resolve_color(tok) {
                        style.border_color = Some(c);
                    }
                }
            }
        }
        "border-width" => {
            if let Ok(pt) = parse_pt(v) {
                style.border_width = pt;
            }
        }
        "border-color" => {
            if let Some(c) = theme.resolve_color(v) {
                style.border_color = Some(c);
                if style.border_width == 0.0 {
                    style.border_width = 1.0;
                }
            }
        }
        "border-radius" => {
            if let Ok(pt) = parse_pt(v) {
                style.border_radius = pt;
            }
        }
        "box-shadow" => {
            if v.eq_ignore_ascii_case("none") {
                style.box_shadow = None;
            } else if let Some(sh) = parse_shadow(v, theme) {
                style.box_shadow = Some(sh);
            }
        }
        "opacity" => {
            if let Ok(op) = v.parse::<f32>() {
                style.opacity = op.clamp(0.0, 1.0);
            }
        }
        "transform" => {
            if let Some(inner) = v.strip_prefix("rotate(").and_then(|s| s.strip_suffix(')'))
                && let Ok(deg) = inner.trim().trim_end_matches("deg").parse::<f32>()
            {
                style.rotate_deg = deg;
            }
        }
        _ => return false,
    }
    true
}

/// Font, colour and text alignment properties.
fn apply_text_declaration(name: &str, v: &str, style: &mut ComputedStyle, theme: &Theme) -> bool {
    match name {
        "color" => {
            if let Some(c) = theme.resolve_color(v) {
                style.color = c;
            }
        }
        "font-family" | "font" => {
            let primary = v.split(',').next().unwrap_or(v);
            style.font_family = theme.resolve_font(primary);
        }
        "font-size" => {
            if let Ok(pt) = parse_pt(v) {
                style.font_size = pt;
            }
        }
        "font-weight" => {
            if let Some(w) = Weight::parse(v) {
                style.font_weight = w;
            }
        }
        "font-style" => {
            style.italic = v.eq_ignore_ascii_case("italic");
        }
        "line-height" => {
            if let Ok(lh) = v.parse::<f32>() {
                style.line_height = lh;
            }
        }
        "text-align" => match v.to_ascii_lowercase().as_str() {
            "left" | "start" => style.text_align = HAlign::Left,
            "center" => style.text_align = HAlign::Center,
            "right" | "end" => style.text_align = HAlign::Right,
            "justify" => style.text_align = HAlign::Justify,
            _ => {}
        },
        "vertical-align" => match v.to_ascii_lowercase().as_str() {
            "top" => style.vertical_align = VAlign::Top,
            "middle" | "center" => style.vertical_align = VAlign::Middle,
            "bottom" => style.vertical_align = VAlign::Bottom,
            _ => {}
        },
        _ => return false,
    }
    true
}

/// CSS-driven SmartArt properties.
fn apply_smartart_declaration(name: &str, v: &str, style: &mut ComputedStyle) -> bool {
    match name {
        "smartart" | "-presentlib-smartart" | "smartart-layout" => {
            let trimmed = v.trim();
            if trimmed.eq_ignore_ascii_case("none") || trimmed.is_empty() {
                style.smartart = None;
            } else {
                style.smartart = Some(trimmed.to_string());
            }
        }
        "smartart-style" | "-presentlib-smartart-style" | "smartart-quick-style" => {
            let trimmed = v.trim();
            if !trimmed.is_empty() {
                style.smartart_style = Some(trimmed.to_string());
            }
        }
        "smartart-colors" | "-presentlib-smartart-colors" | "smartart-color-scheme" => {
            let trimmed = v.trim();
            if !trimmed.is_empty() {
                style.smartart_colors = Some(trimmed.to_string());
            }
        }
        _ => return false,
    }
    true
}
