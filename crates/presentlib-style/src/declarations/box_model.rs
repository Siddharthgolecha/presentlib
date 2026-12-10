use presentlib_ir::units::{parse_length, parse_pt, parse_spacing};

use crate::{ComputedStyle, Position};

/// Padding, margin, positioning and stacking properties.
pub(super) fn apply_box_model_declaration(name: &str, v: &str, style: &mut ComputedStyle) -> bool {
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
