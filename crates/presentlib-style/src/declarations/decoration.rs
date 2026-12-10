use presentlib_ir::Theme;
use presentlib_ir::units::parse_pt;

use super::background::apply_background_declaration;
use super::border::apply_border_declaration;
use crate::ComputedStyle;
use crate::values::parse_shadow;

/// Background, border, shadow, opacity and transform properties.
pub(super) fn apply_decoration_declaration(
    name: &str,
    v: &str,
    style: &mut ComputedStyle,
    theme: &Theme,
) -> bool {
    if apply_background_declaration(name, v, style, theme)
        || apply_border_declaration(name, v, style, theme)
    {
        return true;
    }
    match name {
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
