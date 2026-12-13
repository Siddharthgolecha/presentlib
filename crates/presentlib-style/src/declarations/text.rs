use presentlib_ir::units::{parse_length, parse_pt};
use presentlib_ir::{HAlign, Length, Theme, VAlign, Weight};

use crate::{ComputedStyle, TextDecoration, TextTransform, WhiteSpace};

/// Font, colour and text alignment properties.
pub(super) fn apply_text_declaration(
    name: &str,
    v: &str,
    style: &mut ComputedStyle,
    theme: &Theme,
) -> bool {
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
            let Ok(length) = parse_length(v) else {
                return false;
            };
            let point_size = match length {
                Length::Pt(pt) => pt,
                Length::Percent(pct) => style.font_size * pct / 100.0,
                Length::Auto => return false,
            };
            if !point_size.is_finite() || point_size < 0.0 {
                return false;
            }
            style.font_size = point_size;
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
            if let Ok(multiplier) = v.parse::<f32>()
                && multiplier.is_finite()
                && multiplier >= 0.0
            {
                style.line_height = multiplier;
                style.line_height_pt = None;
            } else if v.eq_ignore_ascii_case("normal") {
                style.line_height = 1.35;
                style.line_height_pt = None;
            } else {
                let Ok(length) = parse_length(v) else {
                    return false;
                };
                let Some(points) = length.resolve_pt(Some(style.font_size)) else {
                    return false;
                };
                if !points.is_finite() || points < 0.0 {
                    return false;
                }
                style.line_height_pt = Some(points);
            }
        }
        "white-space" => {
            style.white_space = Some(match v.to_ascii_lowercase().as_str() {
                "normal" => WhiteSpace::Normal,
                "nowrap" => WhiteSpace::NoWrap,
                "pre" => WhiteSpace::Pre,
                "pre-wrap" => WhiteSpace::PreWrap,
                "pre-line" => WhiteSpace::PreLine,
                _ => return false,
            });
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
