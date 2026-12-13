use std::collections::HashMap;

use presentlib_ir::{Node, Theme};

use super::apply_declaration;
use crate::css_math::{ValueEnv, resolve_lengths};
use crate::values::expand_vars;
use crate::{ComputedStyle, Position};

pub(crate) fn apply_html_attrs(
    node: &Node,
    style: &mut ComputedStyle,
    vars: &HashMap<String, String>,
    theme: &Theme,
    env: ValueEnv,
    font_only: bool,
) {
    for (k, raw_v) in &node.attrs {
        if matches!(k.as_str(), "size" | "font-size") != font_only {
            continue;
        }
        let Some(v) = expand_vars(raw_v, vars) else {
            continue;
        };
        let v = if matches!(
            k.as_str(),
            "width"
                | "height"
                | "flex"
                | "gap"
                | "row-gap"
                | "row_gap"
                | "column-gap"
                | "column_gap"
                | "padding"
                | "margin"
                | "size"
                | "font-size"
                | "radius"
                | "border-radius"
                | "border"
                | "border-width"
                | "line-width"
                | "x"
                | "left"
                | "y"
                | "top"
        ) {
            let Some(resolved) = resolve_lengths(&v, env) else {
                continue;
            };
            resolved
        } else {
            v
        };
        let _ = match k.as_str() {
            "width" => apply_declaration("width", &v, style, theme),
            "height" => apply_declaration("height", &v, style, theme),
            "flex" => apply_declaration("flex", &v, style, theme),
            "gap" => apply_declaration("gap", &v, style, theme),
            "row-gap" | "row_gap" => apply_declaration("row-gap", &v, style, theme),
            "column-gap" | "column_gap" => apply_declaration("column-gap", &v, style, theme),
            "padding" => apply_declaration("padding", &v, style, theme),
            "margin" => apply_declaration("margin", &v, style, theme),
            "align" | "align-items" => apply_declaration("align-items", &v, style, theme),
            "justify" | "justify-content" => apply_declaration("justify-content", &v, style, theme),
            "align-self" => apply_declaration("align-self", &v, style, theme),
            "bg" | "background" | "fill" => apply_declaration("background", &v, style, theme),
            "color" => apply_declaration("color", &v, style, theme),
            "size" | "font-size" => {
                apply_declaration("font-size", &env.resolve_font_percentage(v), style, theme)
            }
            "weight" | "font-weight" => apply_declaration("font-weight", &v, style, theme),
            "font" | "font-family" => apply_declaration("font-family", &v, style, theme),
            "text-align" => apply_declaration("text-align", &v, style, theme),
            "valign" | "vertical-align" => apply_declaration("vertical-align", &v, style, theme),
            "radius" | "border-radius" => apply_declaration("border-radius", &v, style, theme),
            "border" => apply_declaration("border", &v, style, theme),
            "border-color" | "line" => apply_declaration("border-color", &v, style, theme),
            "border-width" | "line-width" => apply_declaration("border-width", &v, style, theme),
            "opacity" => apply_declaration("opacity", &v, style, theme),
            "span" => {
                if let Ok(n) = v.trim().parse::<usize>() {
                    style.grid_span = n.max(1);
                    style.grid_column = None;
                }
                true
            }
            "x" | "left" => {
                style.position = Position::Absolute;
                apply_declaration("left", &v, style, theme)
            }
            "y" | "top" => {
                style.position = Position::Absolute;
                apply_declaration("top", &v, style, theme)
            }
            _ => false,
        };
    }
}
