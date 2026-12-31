use presentlib_ir::{Gradient, ImageFit, Theme};

use crate::values::{parse_css_url, parse_gradient, split_top_level_commas};
use crate::{Background, BackgroundImage, ComputedStyle};

/// `background`, `background-color`, `background-image` and `background-size`.
pub(super) fn apply_background_declaration(
    name: &str,
    v: &str,
    style: &mut ComputedStyle,
    theme: &Theme,
) -> bool {
    if ["inherit", "initial", "unset", "revert", "revert-layer"]
        .iter()
        .any(|keyword| v.eq_ignore_ascii_case(keyword))
        && matches!(
            name,
            "background" | "background-color" | "background-image" | "background-size"
        )
    {
        return true;
    }
    if matches!(name, "background" | "background-image")
        && let [overlay, image] = split_top_level_commas(v).as_slice()
        && let Some(gradient) = parse_gradient(overlay, theme)
        && let Some(src) = parse_css_url(image)
    {
        if name == "background" {
            style.background = None;
        }
        set_background_image(style, src, Some(gradient));
        return true;
    }
    match name {
        "background" | "background-color" => {
            if v.eq_ignore_ascii_case("none") || v.eq_ignore_ascii_case("transparent") {
                style.background = None;
                if name == "background" {
                    style.background_image = None;
                }
            } else if let Some(src) = parse_css_url(v) {
                if name == "background-color" {
                    return false;
                }
                set_background_image(style, src, None);
            } else if let Some(grad) = parse_gradient(v, theme) {
                if name == "background-color" {
                    return false;
                }
                clear_layered_image(name, style);
                style.background = Some(Background::Gradient(grad));
            } else if let Some(c) = theme.resolve_color(v) {
                clear_layered_image(name, style);
                style.background = Some(Background::Solid(c));
            } else {
                return false;
            }
        }
        "background-image" => {
            if v.eq_ignore_ascii_case("none") {
                style.background_image = None;
            } else if let Some(src) = parse_css_url(v) {
                set_background_image(style, src, None);
            } else {
                return false;
            }
        }
        "background-size" => {
            let fit = match v.to_ascii_lowercase().as_str() {
                "contain" => ImageFit::Contain,
                "stretch" | "100% 100%" => ImageFit::Stretch,
                "cover" => ImageFit::Cover,
                _ => return false,
            };
            if let Some(bg_img) = &mut style.background_image {
                bg_img.fit = fit;
            } else {
                style.background_image = Some(BackgroundImage {
                    src: String::new(),
                    fit,
                    overlay: None,
                });
            }
        }
        _ => return false,
    }
    true
}

/// Set the background image source, keeping any fit chosen earlier (default: cover).
fn set_background_image(style: &mut ComputedStyle, src: String, overlay: Option<Gradient>) {
    let fit = style
        .background_image
        .as_ref()
        .map(|b| b.fit)
        .unwrap_or(ImageFit::Cover);
    style.background_image = Some(BackgroundImage { src, fit, overlay });
}

// Preserve the legacy standalone background image alongside a single fill. A CSS
// shorthand that replaces a two-layer background resets both layers together.
fn clear_layered_image(name: &str, style: &mut ComputedStyle) {
    if name == "background"
        && style
            .background_image
            .as_ref()
            .is_some_and(|image| image.overlay.is_some())
    {
        style.background_image = None;
    }
}
