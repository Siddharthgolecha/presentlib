//! Applying individual CSS declarations and presentational HTML attributes to a [`ComputedStyle`].

mod attrs;
pub(crate) mod audio;
mod background;
mod border;
mod box_model;
mod decoration;
mod grid;
mod kind;
mod layout;
mod smartart;
#[cfg(test)]
mod snapshot_tests;
mod text;

use presentlib_ir::Theme;

pub(crate) use attrs::{AttrContext, CascadePass, apply_html_attrs};
pub(crate) use kind::{TypographyOverrides, apply_kind_defaults};

use crate::{BorderSide, ComputedStyle};
use box_model::apply_box_model_declaration;
use decoration::apply_decoration_declaration;
use layout::apply_layout_declaration;
use smartart::apply_smartart_declaration;
use text::apply_text_declaration;

/// Reset a declaration whose `var()` substitution failed to the CSS `unset` value.
/// `unset` is inherited for inherited properties and initial for other properties.
pub(crate) fn apply_unset_declaration(
    name: &str,
    style: &mut ComputedStyle,
    unset: &ComputedStyle,
) -> bool {
    if box_model::reset_unset(name, style, unset) {
        return true;
    }
    if reset_border_side(name, style, unset) {
        return true;
    }
    style.copy_layout_math_property(name, unset);
    reset_text_unset(name, style, unset)
        || reset_layout_unset(name, style, unset)
        || reset_decoration_unset(name, style, unset)
}

fn reset_text_unset(name: &str, style: &mut ComputedStyle, unset: &ComputedStyle) -> bool {
    match name {
        "color" => style.color = unset.color,
        "font" | "font-family" => {
            style.font_family.clone_from(&unset.font_family);
            style.font_fallbacks.clone_from(&unset.font_fallbacks);
            style.font_theme = unset.font_theme;
        }
        "font-size" => style.font_size = unset.font_size,
        "font-weight" => style.font_weight = unset.font_weight,
        "font-style" => style.italic = unset.italic,
        "line-height" => {
            style.line_height = unset.line_height;
            style.line_height_pt = unset.line_height_pt;
        }
        "white-space" => style.white_space = unset.white_space,
        "text-wrap" => style.text_wrap_balance = unset.text_wrap_balance,
        "text-overflow" => style.text_overflow = unset.text_overflow,
        "line-clamp" => style.line_clamp = unset.line_clamp,
        "content" => style.generated_content.clone_from(&unset.generated_content),
        "counter-reset" => style.counter_reset.clone_from(&unset.counter_reset),
        "counter-increment" => style.counter_increment.clone_from(&unset.counter_increment),
        "text-align" => {
            style.text_align = unset.text_align;
            style.text_align_start = unset.text_align_start;
        }
        "text-indent" => style.text_indent = unset.text_indent,
        "vertical-align" => style.vertical_align = unset.vertical_align,
        "direction" => {
            style.dir = unset.dir;
            style.resolve_logical_alignment();
        }
        "letter-spacing" => style.letter_spacing = unset.letter_spacing,
        "text-transform" => style.text_transform = unset.text_transform,
        "text-warp" => style.text_warp.clone_from(&unset.text_warp),
        "text-warp-adjustment" => style
            .text_warp_adjustments
            .clone_from(&unset.text_warp_adjustments),
        "text-decoration" => style.text_decoration = unset.text_decoration,
        "list-style" | "list-style-type" => style.list_style_type = unset.list_style_type,
        _ => return false,
    }
    true
}

// Keep the reset map exhaustive with declaration application to preserve the
// composite-property rollback behavior.
#[allow(clippy::too_many_lines)]
fn reset_layout_unset(name: &str, style: &mut ComputedStyle, unset: &ComputedStyle) -> bool {
    match name {
        "display" => {
            style.display = unset.display;
            style.explicit_block = unset.explicit_block;
        }
        "flex-direction" => style.flex_direction = unset.flex_direction,
        "flex-wrap" => {
            style.flex_wrap = unset.flex_wrap;
            style.flex_wrap_reverse = unset.flex_wrap_reverse;
        }
        "flex-flow" => {
            style.flex_direction = unset.flex_direction;
            style.flex_wrap = unset.flex_wrap;
            style.flex_wrap_reverse = unset.flex_wrap_reverse;
        }
        "flex" => {
            style.flex_grow = unset.flex_grow;
            style.flex_shrink = unset.flex_shrink;
            style.flex_basis = unset.flex_basis;
            style.flex_basis_content = unset.flex_basis_content;
        }
        "flex-grow" => style.flex_grow = unset.flex_grow,
        "flex-shrink" => style.flex_shrink = unset.flex_shrink,
        "flex-basis" => {
            style.flex_basis = unset.flex_basis;
            style.flex_basis_content = unset.flex_basis_content;
        }
        "order" => style.order = unset.order,
        "align-items" => style.align_items = unset.align_items,
        "align-self" => style.align_self = unset.align_self,
        "justify-items" => style.justify_items = unset.justify_items,
        "justify-self" => style.justify_self = unset.justify_self,
        "align-content" => style.align_content = unset.align_content,
        "justify-content" => style.justify_content = unset.justify_content,
        "gap" => {
            style.row_gap = unset.row_gap;
            style.column_gap = unset.column_gap;
            style.row_gap_percent = unset.row_gap_percent;
            style.column_gap_percent = unset.column_gap_percent;
        }
        "row-gap" => {
            style.row_gap = unset.row_gap;
            style.row_gap_percent = unset.row_gap_percent;
        }
        "column-gap" => {
            style.column_gap = unset.column_gap;
            style.column_gap_percent = unset.column_gap_percent;
        }
        "width" => style.width = unset.width,
        "height" => style.height = unset.height,
        "min-width" => {
            style.min_width = unset.min_width;
            style.min_width_intrinsic = unset.min_width_intrinsic;
        }
        "max-width" => {
            style.max_width = unset.max_width;
            style.max_width_intrinsic = unset.max_width_intrinsic;
        }
        "min-height" => {
            style.min_height = unset.min_height;
            style.min_height_intrinsic = unset.min_height_intrinsic;
        }
        "max-height" => {
            style.max_height = unset.max_height;
            style.max_height_intrinsic = unset.max_height_intrinsic;
        }
        "aspect-ratio" => style.aspect_ratio = unset.aspect_ratio,
        "box-sizing" => style.content_box = unset.content_box,
        "grid-template-columns" => {
            style.grid_template_columns = unset.grid_template_columns.clone();
            style.grid_template_columns_subgrid = unset.grid_template_columns_subgrid;
            style.grid_template_columns_repeat = unset.grid_template_columns_repeat.clone();
        }
        "grid-template-rows" => {
            style.grid_template_rows = unset.grid_template_rows.clone();
            style.grid_template_rows_repeat = unset.grid_template_rows_repeat.clone();
            style.grid_template_rows_subgrid = unset.grid_template_rows_subgrid;
        }
        "grid-auto-columns" => style.grid_auto_columns.clone_from(&unset.grid_auto_columns),
        "grid-auto-rows" => style.grid_auto_rows.clone_from(&unset.grid_auto_rows),
        "grid-auto-flow" => style.grid_flow = unset.grid_flow,
        "grid-template-areas" => style.grid_areas = unset.grid_areas.clone(),
        "grid-area" => {
            style.grid_area = unset.grid_area.clone();
            style.grid_row = unset.grid_row;
            style.grid_column = unset.grid_column;
            style.grid_span = unset.grid_span;
        }
        "grid-area-name" => style.grid_area.clone_from(&unset.grid_area),
        "grid-row" => style.grid_row = unset.grid_row,
        "grid-column" => {
            style.grid_column = unset.grid_column;
            style.grid_span = unset.grid_span;
        }
        "grid-row-start" | "grid-row-end" => {
            let index = usize::from(name.ends_with("-end"));
            style.grid_row.get_or_insert([crate::GridLine::Auto; 2])[index] = unset
                .grid_row
                .map_or(crate::GridLine::Auto, |lines| lines[index]);
        }
        "grid-column-start" | "grid-column-end" => {
            let index = usize::from(name.ends_with("-end"));
            style.grid_column.get_or_insert([crate::GridLine::Auto; 2])[index] = unset
                .grid_column
                .map_or(crate::GridLine::Auto, |lines| lines[index]);
        }
        "position" => {
            style.position = unset.position;
            style.position_declared = unset.position_declared;
        }
        "inset" => {
            for side in ["top", "right", "bottom", "left"] {
                style.copy_layout_math_property(side, unset);
            }
            style.top = unset.top;
            style.right = unset.right;
            style.bottom = unset.bottom;
            style.left = unset.left;
        }
        "top" => style.top = unset.top,
        "right" => style.right = unset.right,
        "bottom" => style.bottom = unset.bottom,
        "left" => style.left = unset.left,
        "z-index" => {
            style.z_index = unset.z_index;
            style.z_index_declared = unset.z_index_declared;
        }
        "container-type" => {
            style.container_inline_size = unset.container_inline_size;
            style.container_block_size = unset.container_block_size;
        }
        "container-name" => style.container_names.clone_from(&unset.container_names),
        _ => return false,
    }
    true
}

fn reset_decoration_unset(name: &str, style: &mut ComputedStyle, unset: &ComputedStyle) -> bool {
    match name {
        "background" => {
            style.background = unset.background.clone();
            style.background_image = unset.background_image.clone();
            style.background_position = unset.background_position;
        }
        "background-color" => {
            style.background = unset.background.clone();
            if style
                .background_image
                .as_ref()
                .is_some_and(|image| image.overlay.is_none())
            {
                style.background_image = unset.background_image.clone();
            }
        }
        "background-image" => style.background_image = unset.background_image.clone(),
        "background-size" => {
            if let Some(current) = &mut style.background_image {
                current.fit = unset
                    .background_image
                    .as_ref()
                    .map_or(presentlib_ir::ImageFit::Cover, |base| base.fit);
            }
        }
        "background-position" => style.background_position = unset.background_position,
        "opacity" => style.opacity = unset.opacity,
        "border-radius" => {
            style.border_radius = unset.border_radius;
            style.corner_radii = unset.corner_radii;
        }
        "border-top-left-radius" => style.corner_radii[0] = unset.corner_radii[0],
        "border-top-right-radius" => style.corner_radii[1] = unset.corner_radii[1],
        "border-bottom-right-radius" => style.corner_radii[2] = unset.corner_radii[2],
        "border-bottom-left-radius" => style.corner_radii[3] = unset.corner_radii[3],
        "border-width" => style.border_width = unset.border_width,
        "border-color" => style.border_color = unset.border_color,
        "border-style" => style.border_style = unset.border_style,
        "border" => {
            style.border_width = unset.border_width;
            style.border_color = unset.border_color;
            style.border_style = unset.border_style;
            style.border_sides = unset.border_sides;
        }
        "box-shadow" => style.box_shadow = unset.box_shadow,
        "filter" => {
            style.filter_shadow = unset.filter_shadow;
            style.picture_drop_shadow = unset.picture_drop_shadow;
        }
        "clip-path" => {
            style.clip_inset = unset.clip_inset;
            style.clip_polygon.clone_from(&unset.clip_polygon);
            style.clip_ellipse = unset.clip_ellipse;
        }
        "rotate" => style.rotate_deg = unset.rotate_deg,
        "flip-v" => style.flip_v = unset.flip_v,
        "transform" => style.transforms.clone_from(&unset.transforms),
        "transform-origin" => style.transform_origin = unset.transform_origin,
        "object-fit" => style.object_fit = unset.object_fit,
        "object-position" => {
            style.object_position = unset.object_position;
            style.object_position_from_end = unset.object_position_from_end;
        }
        "caption-side" => style.caption_side = unset.caption_side,
        "accent-color" => style.accent_color = unset.accent_color,
        "smartart" | "-presentlib-smartart" | "smartart-layout" => {
            style.smartart = unset.smartart.clone();
        }
        "smartart-style" | "-presentlib-smartart-style" | "smartart-quick-style" => {
            style.smartart_style = unset.smartart_style.clone();
        }
        "smartart-colors" | "-presentlib-smartart-colors" | "smartart-color-scheme" => {
            style.smartart_colors = unset.smartart_colors.clone();
        }
        _ => return false,
    }
    true
}

fn reset_border_side(name: &str, style: &mut ComputedStyle, unset: &ComputedStyle) -> bool {
    let Some(rest) = name.strip_prefix("border-") else {
        return false;
    };
    let (side, component) = match rest.split_once('-') {
        None => (rest, None),
        Some((side, component @ ("width" | "color" | "style"))) => (side, Some(component)),
        _ => return false,
    };
    let (current, baseline) = match side {
        "top" => (&mut style.border_sides.top, unset.border_sides.top),
        "right" => (&mut style.border_sides.right, unset.border_sides.right),
        "bottom" => (&mut style.border_sides.bottom, unset.border_sides.bottom),
        "left" => (&mut style.border_sides.left, unset.border_sides.left),
        _ => return false,
    };
    let Some(component) = component else {
        *current = baseline;
        return true;
    };
    let base = BorderSide {
        width: unset.border_width,
        style: unset.border_style,
        color: unset
            .border_color
            .unwrap_or(presentlib_ir::Color::DEFAULT_BORDER),
    };
    let baseline = baseline.unwrap_or(base);
    let current = current.get_or_insert(BorderSide {
        width: style.border_width,
        style: style.border_style,
        color: style
            .border_color
            .unwrap_or(presentlib_ir::Color::DEFAULT_BORDER),
    });
    match component {
        "width" => current.width = baseline.width,
        "color" => current.color = baseline.color,
        "style" => current.style = baseline.style,
        _ => unreachable!(),
    }
    true
}

/// Apply one CSS declaration; unknown properties are ignored.
pub(crate) fn apply_declaration(
    name: &str,
    value: &str,
    style: &mut ComputedStyle,
    theme: &Theme,
) -> bool {
    let v = value.trim();
    if is_css_wide_keyword(v) {
        return apply_css_wide_keyword(name, v, style, theme);
    }
    let mut candidate = style.clone();
    if apply_layout_declaration(name, v, &mut candidate)
        || apply_box_model_declaration(name, v, &mut candidate)
        || apply_decoration_declaration(name, v, &mut candidate, theme)
        || apply_text_declaration(name, v, &mut candidate, theme)
        || apply_smartart_declaration(name, v, &mut candidate)
    {
        *style = candidate;
        true
    } else {
        false
    }
}

/// Check whether a declaration's value is handled without using a synthetic root style as a
/// proxy for contextual CSS-wide keyword behavior.
pub(crate) fn supports_declaration(name: &str, value: &str, theme: &Theme) -> bool {
    let value = value.trim();
    if value.eq_ignore_ascii_case("revert") {
        return false;
    }
    let mut style = ComputedStyle::root_default(theme);
    if value.eq_ignore_ascii_case("inherit") || value.eq_ignore_ascii_case("unset") {
        return apply_unset_declaration(name, &mut style, &ComputedStyle::root_default(theme));
    }
    apply_layout_declaration(name, value, &mut style)
        || apply_box_model_declaration(name, value, &mut style)
        || apply_decoration_declaration(name, value, &mut style, theme)
        || apply_text_declaration(name, value, &mut style, theme)
        || apply_smartart_declaration(name, value, &mut style)
}

fn is_css_wide_keyword(value: &str) -> bool {
    ["inherit", "initial", "unset", "revert", "revert-layer"]
        .iter()
        .any(|keyword| value.eq_ignore_ascii_case(keyword))
}

fn apply_css_wide_keyword(
    name: &str,
    value: &str,
    style: &mut ComputedStyle,
    theme: &Theme,
) -> bool {
    if value.eq_ignore_ascii_case("revert-layer") {
        // Layer semantics are resolved by the cascade before declarations are applied. Direct
        // callers still need this to count as an accepted value for a recognized property.
        return property_supported(name, theme);
    }
    // Both template axes are non-inherited, so unset restores their initial tracks.
    if value.eq_ignore_ascii_case("unset")
        && matches!(name, "grid-template-columns" | "grid-template-rows")
    {
        return reset_layout_unset(name, style, &ComputedStyle::root_default(theme));
    }
    if !value.eq_ignore_ascii_case("initial") {
        return false;
    }
    if !property_supported(name, theme) {
        return false;
    }
    if name == "text-indent" {
        style.text_indent = Some(presentlib_ir::Length::Pt(0.0));
        return true;
    }
    let reset = ComputedStyle::root_default(theme);
    apply_unset_declaration(name, style, &reset)
}

fn property_supported(name: &str, theme: &Theme) -> bool {
    // Use the same source property acceptance path as ordinary declarations.
    let mut style = ComputedStyle::root_default(theme);
    apply_layout_declaration(name, "revert-layer", &mut style)
        || apply_box_model_declaration(name, "revert-layer", &mut style)
        || apply_decoration_declaration(name, "revert-layer", &mut style, theme)
        || apply_text_declaration(name, "revert-layer", &mut style, theme)
        || apply_smartart_declaration(name, "revert-layer", &mut style)
}
