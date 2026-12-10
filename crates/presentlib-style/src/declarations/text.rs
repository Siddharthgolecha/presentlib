use presentlib_ir::units::parse_pt;
use presentlib_ir::{HAlign, Theme, VAlign, Weight};

use crate::{ComputedStyle, TextDecoration, TextTransform};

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
