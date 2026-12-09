//! Applying individual CSS declarations and presentational HTML attributes to a [`ComputedStyle`].

use std::collections::HashMap;

use presentlib_ir::units::{parse_length, parse_pt, parse_spacing};
use presentlib_ir::{
    Align, HAlign, ImageFit, Length, Node, NodeKind, Spacing, Theme, VAlign, Weight,
};

use crate::values::{
    expand_vars, parse_align, parse_css_url, parse_gradient, parse_justify, parse_shadow,
};
use crate::{
    Background, BorderSide, BorderSides, BorderStyle, ComputedStyle, Display, FlexDirection,
    Position, TextDecoration, TextTransform,
};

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
        "grid-template-columns" => {
            if let Some(cols) = parse_grid_template_columns(v) {
                style.grid_template_columns = Some(cols);
            }
        }
        "grid-column" => {
            if let Some(span) = parse_grid_column_span(v) {
                style.grid_span = span;
            }
        }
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
        "margin-top" => {
            if let Ok(pt) = parse_pt(v) {
                style.margin.top = pt;
            }
        }
        "margin-right" => {
            if let Ok(pt) = parse_pt(v) {
                style.margin.right = pt;
            }
        }
        "margin-bottom" => {
            if let Ok(pt) = parse_pt(v) {
                style.margin.bottom = pt;
            }
        }
        "margin-left" => {
            if let Ok(pt) = parse_pt(v) {
                style.margin.left = pt;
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
                if name == "background" {
                    style.background_image = None;
                }
            } else if let Some(src) = parse_css_url(v) {
                let fit = style
                    .background_image
                    .as_ref()
                    .map(|b| b.fit)
                    .unwrap_or(ImageFit::Cover);
                style.background_image = Some(crate::BackgroundImage { src, fit });
            } else if let Some(grad) = parse_gradient(v, theme) {
                style.background = Some(Background::Gradient(grad));
            } else if let Some(c) = theme.resolve_color(v) {
                style.background = Some(Background::Solid(c));
            }
        }
        "background-image" => {
            if v.eq_ignore_ascii_case("none") {
                style.background_image = None;
            } else if let Some(src) = parse_css_url(v) {
                let fit = style
                    .background_image
                    .as_ref()
                    .map(|b| b.fit)
                    .unwrap_or(ImageFit::Cover);
                style.background_image = Some(crate::BackgroundImage { src, fit });
            }
        }
        "background-size" => {
            let fit = match v.to_ascii_lowercase().as_str() {
                "contain" => ImageFit::Contain,
                "stretch" | "100% 100%" => ImageFit::Stretch,
                _ => ImageFit::Cover,
            };
            if let Some(bg_img) = &mut style.background_image {
                bg_img.fit = fit;
            } else {
                style.background_image = Some(crate::BackgroundImage {
                    src: String::new(),
                    fit,
                });
            }
        }
        "border" => {
            if v.eq_ignore_ascii_case("none") {
                style.border_width = 0.0;
                style.border_color = None;
                style.border_style = BorderStyle::Solid;
                style.border_sides = BorderSides::default();
            } else {
                style.border_sides = BorderSides::default();
                for tok in v.split_whitespace() {
                    if let Some(bs) = parse_border_style(tok) {
                        style.border_style = bs;
                    } else if let Ok(pt) = parse_pt(tok) {
                        style.border_width = pt;
                    } else if let Some(c) = theme.resolve_color(tok) {
                        style.border_color = Some(c);
                    }
                }
            }
        }
        "border-style" => {
            if let Some(bs) = parse_border_style(v) {
                style.border_style = bs;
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
        "border-top" => {
            let fb = default_side(style);
            apply_side_shorthand(&mut style.border_sides.top, v, fb, theme);
        }
        "border-right" => {
            let fb = default_side(style);
            apply_side_shorthand(&mut style.border_sides.right, v, fb, theme);
        }
        "border-bottom" => {
            let fb = default_side(style);
            apply_side_shorthand(&mut style.border_sides.bottom, v, fb, theme);
        }
        "border-left" => {
            let fb = default_side(style);
            apply_side_shorthand(&mut style.border_sides.left, v, fb, theme);
        }
        "border-top-width" => {
            if let Ok(pt) = parse_pt(v) {
                let fb = default_side(style);
                ensure_side(&mut style.border_sides.top, fb).width = pt;
            }
        }
        "border-right-width" => {
            if let Ok(pt) = parse_pt(v) {
                let fb = default_side(style);
                ensure_side(&mut style.border_sides.right, fb).width = pt;
            }
        }
        "border-bottom-width" => {
            if let Ok(pt) = parse_pt(v) {
                let fb = default_side(style);
                ensure_side(&mut style.border_sides.bottom, fb).width = pt;
            }
        }
        "border-left-width" => {
            if let Ok(pt) = parse_pt(v) {
                let fb = default_side(style);
                ensure_side(&mut style.border_sides.left, fb).width = pt;
            }
        }
        "border-top-color" => {
            if let Some(c) = theme.resolve_color(v) {
                let fb = default_side(style);
                let side = ensure_side(&mut style.border_sides.top, fb);
                side.color = c;
                if side.width == 0.0 {
                    side.width = 1.0;
                }
            }
        }
        "border-right-color" => {
            if let Some(c) = theme.resolve_color(v) {
                let fb = default_side(style);
                let side = ensure_side(&mut style.border_sides.right, fb);
                side.color = c;
                if side.width == 0.0 {
                    side.width = 1.0;
                }
            }
        }
        "border-bottom-color" => {
            if let Some(c) = theme.resolve_color(v) {
                let fb = default_side(style);
                let side = ensure_side(&mut style.border_sides.bottom, fb);
                side.color = c;
                if side.width == 0.0 {
                    side.width = 1.0;
                }
            }
        }
        "border-left-color" => {
            if let Some(c) = theme.resolve_color(v) {
                let fb = default_side(style);
                let side = ensure_side(&mut style.border_sides.left, fb);
                side.color = c;
                if side.width == 0.0 {
                    side.width = 1.0;
                }
            }
        }
        "border-top-style" => {
            if let Some(bs) = parse_border_style(v) {
                let fb = default_side(style);
                ensure_side(&mut style.border_sides.top, fb).style = bs;
            }
        }
        "border-right-style" => {
            if let Some(bs) = parse_border_style(v) {
                let fb = default_side(style);
                ensure_side(&mut style.border_sides.right, fb).style = bs;
            }
        }
        "border-bottom-style" => {
            if let Some(bs) = parse_border_style(v) {
                let fb = default_side(style);
                ensure_side(&mut style.border_sides.bottom, fb).style = bs;
            }
        }
        "border-left-style" => {
            if let Some(bs) = parse_border_style(v) {
                let fb = default_side(style);
                ensure_side(&mut style.border_sides.left, fb).style = bs;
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
        "letter-spacing" => {
            if v.eq_ignore_ascii_case("normal") {
                style.letter_spacing = 0.0;
            } else if let Ok(pt) = parse_pt(v) {
                style.letter_spacing = pt;
            }
        }
        "text-transform" => match v.to_ascii_lowercase().as_str() {
            "none" => style.text_transform = TextTransform::None,
            "uppercase" => style.text_transform = TextTransform::Uppercase,
            "lowercase" => style.text_transform = TextTransform::Lowercase,
            "capitalize" => style.text_transform = TextTransform::Capitalize,
            _ => {}
        },
        "text-decoration" => match v.to_ascii_lowercase().as_str() {
            "none" => style.text_decoration = TextDecoration::None,
            "underline" => style.text_decoration = TextDecoration::Underline,
            "line-through" => style.text_decoration = TextDecoration::LineThrough,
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

fn parse_border_style(raw: &str) -> Option<BorderStyle> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "solid" => Some(BorderStyle::Solid),
        "dashed" => Some(BorderStyle::Dashed),
        "dotted" => Some(BorderStyle::Dotted),
        _ => None,
    }
}

fn default_side(style: &ComputedStyle) -> BorderSide {
    BorderSide {
        width: style.border_width,
        style: style.border_style,
        color: style
            .border_color
            .unwrap_or(presentlib_ir::Color::DEFAULT_BORDER),
    }
}

fn ensure_side(slot: &mut Option<BorderSide>, fallback: BorderSide) -> &mut BorderSide {
    slot.get_or_insert(fallback)
}

fn apply_side_shorthand(
    slot: &mut Option<BorderSide>,
    v: &str,
    fallback: BorderSide,
    theme: &Theme,
) {
    if v.eq_ignore_ascii_case("none") {
        *slot = Some(BorderSide {
            width: 0.0,
            style: BorderStyle::Solid,
            color: presentlib_ir::Color::TRANSPARENT,
        });
        return;
    }
    let mut side = BorderSide {
        width: 1.0,
        style: fallback.style,
        color: fallback.color,
    };
    for tok in v.split_whitespace() {
        if let Some(bs) = parse_border_style(tok) {
            side.style = bs;
        } else if let Ok(pt) = parse_pt(tok) {
            side.width = pt;
        } else if let Some(c) = theme.resolve_color(tok) {
            side.color = c;
        }
    }
    *slot = Some(side);
}

fn parse_grid_template_columns(raw: &str) -> Option<Vec<f32>> {
    let s = raw.trim();
    if let Some(inner) = s.strip_prefix("repeat(").and_then(|r| r.strip_suffix(')'))
        && let Some((count_str, _track)) = inner.split_once(',')
        && let Ok(count) = count_str.trim().parse::<usize>()
    {
        return Some(vec![1.0; count.max(1)]);
    }
    let cols: Vec<f32> = s
        .split_whitespace()
        .filter_map(|tok| {
            let trimmed = tok.trim_end_matches("fr");
            trimmed.parse::<f32>().ok().or_else(|| {
                if tok.eq_ignore_ascii_case("auto") {
                    Some(1.0)
                } else {
                    None
                }
            })
        })
        .collect();
    if cols.is_empty() { None } else { Some(cols) }
}

fn parse_grid_column_span(raw: &str) -> Option<usize> {
    let lower = raw.trim().to_ascii_lowercase();
    if let Some(idx) = lower.find("span") {
        let rest = lower[idx + 4..].trim();
        if let Some(num) = rest.split_whitespace().next()
            && let Ok(n) = num.parse::<usize>()
        {
            return Some(n.max(1));
        }
    }
    None
}
