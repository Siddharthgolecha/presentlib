use presentlib_ir::Theme;
use presentlib_ir::units::parse_pt;

use crate::{BorderSide, BorderSides, BorderStyle, ComputedStyle};

/// Border properties: the shorthand, uniform width/style/colour and every per-side variant.
pub(super) fn apply_border_declaration(
    name: &str,
    v: &str,
    style: &mut ComputedStyle,
    theme: &Theme,
) -> bool {
    match name {
        "border" => apply_border_shorthand(v, style, theme),
        "border-style" => {
            let Some(border_style) = parse_border_style(v) else {
                return false;
            };
            style.border_style = border_style;
        }
        "border-width" => {
            let Ok(width) = parse_pt(v) else {
                return false;
            };
            if !width.is_finite() {
                return false;
            }
            style.border_width = width.clamp(-10_000.0, 10_000.0);
        }
        "border-color" => {
            let Some(color) = theme.resolve_color(v) else {
                return false;
            };
            style.border_color = Some(color);
            if style.border_width == 0.0 {
                style.border_width = 1.0;
            }
        }
        _ => return apply_side_declaration(name, v, style, theme),
    }
    true
}

fn apply_border_shorthand(v: &str, style: &mut ComputedStyle, theme: &Theme) {
    style.border_sides = BorderSides::default();
    if v.eq_ignore_ascii_case("none") {
        style.border_width = 0.0;
        style.border_color = None;
        style.border_style = BorderStyle::Solid;
        return;
    }
    for tok in v.split_whitespace() {
        if let Some(bs) = parse_border_style(tok) {
            style.border_style = bs;
        } else if let Ok(pt) = parse_pt(tok)
            && pt.is_finite()
        {
            style.border_width = pt.clamp(-10_000.0, 10_000.0);
        } else if let Some(c) = theme.resolve_color(tok) {
            style.border_color = Some(c);
        }
    }
}

#[derive(Clone, Copy)]
enum Side {
    Top,
    Right,
    Bottom,
    Left,
}

impl Side {
    fn slot(self, sides: &mut BorderSides) -> &mut Option<BorderSide> {
        match self {
            Side::Top => &mut sides.top,
            Side::Right => &mut sides.right,
            Side::Bottom => &mut sides.bottom,
            Side::Left => &mut sides.left,
        }
    }
}

#[derive(Clone, Copy)]
enum SideProperty {
    Shorthand,
    Width,
    Color,
    Style,
}

/// Split `border-top`, `border-left-width`, ... into the side and the property it sets.
fn parse_side_property(name: &str) -> Option<(Side, SideProperty)> {
    let rest = name.strip_prefix("border-")?;
    let (side_name, property) = match rest.split_once('-') {
        None => (rest, SideProperty::Shorthand),
        Some((side_name, "width")) => (side_name, SideProperty::Width),
        Some((side_name, "color")) => (side_name, SideProperty::Color),
        Some((side_name, "style")) => (side_name, SideProperty::Style),
        Some(_) => return None,
    };
    let side = match side_name {
        "top" => Side::Top,
        "right" => Side::Right,
        "bottom" => Side::Bottom,
        "left" => Side::Left,
        _ => return None,
    };
    Some((side, property))
}

fn apply_side_declaration(name: &str, v: &str, style: &mut ComputedStyle, theme: &Theme) -> bool {
    let Some((side, property)) = parse_side_property(name) else {
        return false;
    };
    let fallback = default_side(style);
    let slot = side.slot(&mut style.border_sides);
    match property {
        SideProperty::Shorthand => apply_side_shorthand(slot, v, fallback, theme),
        SideProperty::Width => {
            let Ok(width) = parse_pt(v) else {
                return false;
            };
            if !width.is_finite() {
                return false;
            }
            ensure_side(slot, fallback).width = width.clamp(-10_000.0, 10_000.0);
        }
        SideProperty::Color => {
            let Some(color) = theme.resolve_color(v) else {
                return false;
            };
            let side = ensure_side(slot, fallback);
            side.color = color;
            if side.width == 0.0 {
                side.width = 1.0;
            }
        }
        SideProperty::Style => {
            let Some(border_style) = parse_border_style(v) else {
                return false;
            };
            ensure_side(slot, fallback).style = border_style;
        }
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

/// Side seeded from the uniform border settings, used when a side is first customised.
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
        } else if let Ok(pt) = parse_pt(tok)
            && pt.is_finite()
        {
            side.width = pt.clamp(-10_000.0, 10_000.0);
        } else if let Some(c) = theme.resolve_color(tok) {
            side.color = c;
        }
    }
    *slot = Some(side);
}
