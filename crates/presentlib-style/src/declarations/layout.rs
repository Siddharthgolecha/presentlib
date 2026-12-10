use presentlib_ir::units::{parse_length, parse_pt};

use super::grid::{parse_grid_column_span, parse_grid_template_columns};
use crate::values::{parse_align, parse_justify};
use crate::{ComputedStyle, Display, FlexDirection};

/// Display, flex, alignment, gap and sizing properties.
///
/// Each `apply_*_declaration` returns `true` when `name` belongs to its property group.
pub(super) fn apply_layout_declaration(name: &str, v: &str, style: &mut ComputedStyle) -> bool {
    apply_flex_declaration(name, v, style)
        || apply_gap_declaration(name, v, style)
        || apply_size_declaration(name, v, style)
        || apply_grid_declaration(name, v, style)
}

/// `display` and the flex/alignment properties.
fn apply_flex_declaration(name: &str, v: &str, style: &mut ComputedStyle) -> bool {
    match name {
        "display" => match v.to_ascii_lowercase().as_str() {
            "flex" => style.display = Display::Flex,
            "grid" => style.display = Display::Grid,
            "stack" => style.display = Display::Stack,
            "block" => style.display = Display::Block,
            "none" => style.display = Display::None,
            _ => {}
        },
        "flex-direction" => match v.to_ascii_lowercase().as_str() {
            "row" => style.flex_direction = FlexDirection::Row,
            "column" => style.flex_direction = FlexDirection::Column,
            _ => {}
        },
        "flex-wrap" => {
            style.flex_wrap = v.eq_ignore_ascii_case("wrap");
        }
        "flex" => {
            if let Ok(n) = v.split_whitespace().next().unwrap_or("").parse::<f32>() {
                style.flex_grow = n;
            }
        }
        "flex-grow" => {
            if let Ok(n) = v.parse::<f32>() {
                style.flex_grow = n;
            }
        }
        "flex-shrink" => {
            if let Ok(n) = v.parse::<f32>() {
                style.flex_shrink = n;
            }
        }
        "align-items" => {
            if let Some(a) = parse_align(v) {
                style.align_items = a;
            }
        }
        "align-self" => {
            style.align_self = parse_align(v);
        }
        "justify-content" => {
            if let Some(j) = parse_justify(v) {
                style.justify_content = j;
            }
        }
        _ => return false,
    }
    true
}

/// `gap`, `row-gap` and `column-gap`.
fn apply_gap_declaration(name: &str, v: &str, style: &mut ComputedStyle) -> bool {
    match name {
        "gap" => {
            let parts: Vec<&str> = v.split_whitespace().collect();
            if parts.len() == 1 {
                if let Ok(pt) = parse_pt(parts[0]) {
                    style.row_gap = pt;
                    style.column_gap = pt;
                }
            } else if parts.len() >= 2
                && let (Ok(rg), Ok(cg)) = (parse_pt(parts[0]), parse_pt(parts[1]))
            {
                style.row_gap = rg;
                style.column_gap = cg;
            }
        }
        "row-gap" => {
            if let Ok(pt) = parse_pt(v) {
                style.row_gap = pt;
            }
        }
        "column-gap" => {
            if let Ok(pt) = parse_pt(v) {
                style.column_gap = pt;
            }
        }
        _ => return false,
    }
    true
}

/// `width`, `height` and their min/max variants.
fn apply_size_declaration(name: &str, v: &str, style: &mut ComputedStyle) -> bool {
    match name {
        "width" => {
            if let Ok(l) = parse_length(v) {
                style.width = l;
            }
        }
        "height" => {
            if let Ok(l) = parse_length(v) {
                style.height = l;
            }
        }
        "min-width" => style.min_width = parse_length(v).ok(),
        "max-width" => style.max_width = parse_length(v).ok(),
        "min-height" => style.min_height = parse_length(v).ok(),
        "max-height" => style.max_height = parse_length(v).ok(),
        _ => return false,
    }
    true
}

/// `grid-template-columns` and `grid-column`.
fn apply_grid_declaration(name: &str, v: &str, style: &mut ComputedStyle) -> bool {
    match name {
        "grid-template-columns" => {
            if let Some(cols) = parse_grid_template_columns(v) {
                style.grid_template_columns = Some(cols);
            }
        }
        "grid-column" => {
            if let Some(span) = parse_grid_column_span(v) {
                style.grid_span = span;
            }
        }
        _ => return false,
    }
    true
}
