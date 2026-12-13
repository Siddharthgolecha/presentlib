use presentlib_ir::{ImageFit, Theme};

use crate::values::{parse_css_url, parse_gradient};
use crate::{Background, BackgroundImage, ComputedStyle};

/// `background`, `background-color`, `background-image` and `background-size`.
pub(super) fn apply_background_declaration(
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
                set_background_image(style, src);
            } else if let Some(grad) = parse_gradient(v, theme) {
                style.background = Some(Background::Gradient(grad));
            } else if let Some(c) = theme.resolve_color(v) {
                style.background = Some(Background::Solid(c));
            } else {
                return false;
            }
        }
        "background-image" => {
            if v.eq_ignore_ascii_case("none") {
                style.background_image = None;
            } else if let Some(src) = parse_css_url(v) {
                set_background_image(style, src);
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
                });
            }
        }
        _ => return false,
    }
    true
}

/// Set the background image source, keeping any fit chosen earlier (default: cover).
fn set_background_image(style: &mut ComputedStyle, src: String) {
    let fit = style
        .background_image
        .as_ref()
        .map(|b| b.fit)
        .unwrap_or(ImageFit::Cover);
    style.background_image = Some(BackgroundImage { src, fit });
}
