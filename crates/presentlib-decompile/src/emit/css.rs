//! CSS declaration-block builders for slide elements.

use std::fmt::Write;

use presentlib_layout::Rect;
use presentlib_style::Background;

use super::format::{css_escape, css_font_weight, fmt_f, halign_name, valign_name};
use crate::slide::ElementStyle;
use crate::text::ParsedTextBody;

/// Minimum padding or gap (pt) worth emitting as a CSS declaration.
pub(super) const MIN_EMITTED_SPACING_PT: f32 = 0.5;

/// Opacity deviation from 1.0 below which no `opacity` is emitted.
const OPACITY_EPSILON: f32 = 0.01;
/// Rotation (degrees) below which no `transform` is emitted.
const MIN_ROTATION_DEG: f32 = 0.1;
/// Smallest width/height (pt) emitted for an absolutely positioned box.
const MIN_BOX_EXTENT_PT: f32 = 1.0;

/// Append a `padding:` declaration when any side exceeds [`MIN_EMITTED_SPACING_PT`].
pub(super) fn push_padding_decl(decls: &mut String, (pt, pr, pb, pl): (f32, f32, f32, f32)) {
    let worth_emitting = [pt, pr, pb, pl]
        .iter()
        .any(|side| *side > MIN_EMITTED_SPACING_PT);
    if worth_emitting {
        putln!(
            decls,
            "  padding: {}pt {}pt {}pt {}pt;",
            fmt_f(pt),
            fmt_f(pr),
            fmt_f(pb),
            fmt_f(pl)
        );
    }
}

/// Append a `gap:` declaration when `gap_pt` exceeds [`MIN_EMITTED_SPACING_PT`].
pub(super) fn push_gap_decl(decls: &mut String, gap_pt: f32) {
    if gap_pt > MIN_EMITTED_SPACING_PT {
        putln!(decls, "  gap: {}pt;", fmt_f(gap_pt));
    }
}

/// ` gap="Npt"` attribute for `row`/`col`/`grid`, or empty when the gap is negligible.
pub(super) fn gap_attr(gap_pt: f32) -> String {
    if gap_pt > MIN_EMITTED_SPACING_PT {
        format!(" gap=\"{}pt\"", fmt_f(gap_pt))
    } else {
        String::new()
    }
}

/// Append `position: absolute` plus the rect's offsets and size.
pub(super) fn append_abs_rect(out: &mut String, r: Rect, extent: fn(f32) -> String) {
    putln!(out, "  position: absolute;");
    putln!(out, "  left: {}pt;", fmt_f(r.x));
    putln!(out, "  top: {}pt;", fmt_f(r.y));
    putln!(out, "  width: {}pt;", extent(r.width));
    putln!(out, "  height: {}pt;", extent(r.height));
}

/// Width/height as an extent never smaller than [`MIN_BOX_EXTENT_PT`], formatted for CSS.
pub(super) fn fmt_extent(v: f32) -> String {
    fmt_f(v.max(MIN_BOX_EXTENT_PT))
}

/// Round-trip point precision for shapes whose preset adjustments scale with their extents.
pub(super) fn fmt_preset_extent(v: f32) -> String {
    v.max(MIN_BOX_EXTENT_PT).to_string()
}

pub(super) fn format_background(bg: &Background) -> String {
    match bg {
        Background::Solid(c) => c.to_css(),
        Background::Gradient(g) => {
            let stops = g
                .stops
                .iter()
                .map(|s| format!("{} {:.0}%", s.color.to_css(), s.pos * 100.0))
                .collect::<Vec<_>>()
                .join(", ");
            match g.kind {
                presentlib_ir::GradientKind::Linear => {
                    format!("linear-gradient({}deg, {stops})", fmt_f(g.angle))
                }
                presentlib_ir::GradientKind::Radial { cx, cy } => {
                    format!(
                        "radial-gradient(circle at {:.0}% {:.0}%, {stops})",
                        cx * 100.0,
                        cy * 100.0
                    )
                }
            }
        }
    }
}

/// Visual (non-typographic) declarations of an element: fill, border, shadow, opacity, rotation.
pub(super) fn format_element_style_css(s: &ElementStyle) -> String {
    let mut out = String::new();
    if let Some(bg) = &s.background {
        putln!(out, "  background: {};", format_background(bg));
    }
    if let Some((path, fit)) = &s.background_image {
        let size = match fit {
            presentlib_ir::ImageFit::Cover => "cover",
            presentlib_ir::ImageFit::Contain => "contain",
            presentlib_ir::ImageFit::Stretch => "stretch",
        };
        putln!(out, "  background-image: url(\"{}\");", css_escape(path));
        putln!(out, "  background-size: {size};");
    }
    if s.border_width_pt > 0.0
        && let Some(bc) = s.border_color
    {
        putln!(
            out,
            "  border: {}pt {} {};",
            fmt_f(s.border_width_pt),
            s.border_style,
            bc.to_css()
        );
    }
    if let Some(radii) = &s.corner_radii_pt {
        let axis = |horizontal| {
            radii
                .iter()
                .map(|(x, y)| format!("{}pt", format_radius(if horizontal { *x } else { *y })))
                .collect::<Vec<_>>()
                .join(" ")
        };
        putln!(out, "  border-radius: {} / {};", axis(true), axis(false));
    } else if s.border_radius_pt > 0.0 {
        putln!(
            out,
            "  border-radius: {}pt;",
            format_radius(s.border_radius_pt)
        );
    }
    let shadow = |s: presentlib_ir::Shadow| {
        format!(
            "{}pt {}pt {}pt {}",
            fmt_f(s.x),
            fmt_f(s.y),
            fmt_f(s.blur),
            s.color.to_css()
        )
    };
    let layers: Vec<_> = s
        .box_shadow
        .map(shadow)
        .into_iter()
        .chain(
            s.inner_shadow
                .map(|layer| format!("inset {}", shadow(layer))),
        )
        .collect();
    if !layers.is_empty() {
        putln!(out, "  box-shadow: {};", layers.join(", "));
    }
    if let Some(shadow) = s.picture_drop_shadow {
        putln!(
            out,
            "  filter: drop-shadow({}pt {}pt {}pt {});",
            fmt_f(shadow.x),
            fmt_f(shadow.y),
            fmt_f(shadow.blur / 2.0),
            shadow.color.to_css()
        );
    }
    if (s.opacity - 1.0).abs() > OPACITY_EPSILON {
        putln!(out, "  opacity: {:.2};", s.opacity);
    }
    if s.rotate_deg.abs() > MIN_ROTATION_DEG || s.flip_h || s.flip_v {
        let mut transform = format!("rotate({}deg)", fmt_f(s.rotate_deg));
        if s.flip_h || s.flip_v {
            let h = if s.flip_h { -1 } else { 1 };
            let v = if s.flip_v { -1 } else { 1 };
            transform.push_str(&format!(" scale({h}, {v})"));
        }
        putln!(out, "  transform: {};", transform);
    }
    out
}

fn format_radius(radius: f32) -> String {
    // Keep ordinary CSS values readable. Small corners need more digits to survive.
    if radius == 0.0 || radius >= 0.2 {
        return fmt_f(radius);
    }
    let precise = format!("{radius:.5}");
    precise
        .trim_end_matches('0')
        .trim_end_matches('.')
        .to_owned()
}

/// Typographic declarations of a text body: font, color, alignment, spacing, padding.
pub(super) fn format_text_style_css(tx: &ParsedTextBody) -> String {
    let mut out = String::new();
    if let Some(ff) = &tx.font_family {
        putln!(out, "  font-family: \"{}\";", css_escape(ff));
    }
    if let Some(sz) = tx.font_size_pt {
        putln!(out, "  font-size: {}pt;", fmt_f(sz));
    }
    if let Some(w) = tx.font_weight {
        putln!(out, "  font-weight: {};", css_font_weight(w));
    }
    if tx.italic {
        putln!(out, "  font-style: italic;");
    }
    if let Some(c) = tx.color {
        putln!(out, "  color: {};", c.to_css());
    }
    if let Some(a) = tx.text_align {
        putln!(out, "  text-align: {};", halign_name(a));
    }
    if let Some(va) = tx.vertical_align {
        putln!(out, "  vertical-align: {};", valign_name(va));
    }
    if tx
        .paragraphs
        .iter()
        .flatten()
        .any(|span| span.text.contains("  "))
    {
        let whitespace = if tx.wrap { "pre-wrap" } else { "pre" };
        putln!(out, "  white-space: {};", whitespace);
    }
    if let Some(lh) = tx.line_height_pt {
        putln!(out, "  line-height: {}pt;", fmt_f(lh));
    } else if let Some(lh) = tx.line_height {
        putln!(out, "  line-height: {:.2};", lh);
    }
    if let Some(ls) = tx.letter_spacing_pt {
        putln!(out, "  letter-spacing: {}pt;", fmt_f(ls));
    }
    push_padding_decl(&mut out, tx.padding_pt);
    out
}
