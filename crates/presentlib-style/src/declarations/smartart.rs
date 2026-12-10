use crate::ComputedStyle;

/// CSS-driven SmartArt properties.
pub(super) fn apply_smartart_declaration(name: &str, v: &str, style: &mut ComputedStyle) -> bool {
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
