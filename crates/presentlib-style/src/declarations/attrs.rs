use presentlib_ir::{Node, Theme};

use super::apply_declaration;
use crate::css_math::{ValueEnv, resolve_lengths};
use crate::values::VarScope;
use crate::values::expand_vars;
use crate::{ComputedStyle, Position};

/// Which pass of the cascade is being applied. `direction` is resolved before logical
/// sides map to physical edges, and `font-size` precedes values using `em` lengths.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum CascadePass {
    Direction,
    FontSize,
    Remaining,
}

impl CascadePass {
    /// Whether a property belongs to this pass.
    pub(crate) fn includes(self, name: &str) -> bool {
        match self {
            Self::Direction => name == "direction",
            Self::FontSize => name == "font-size" || name == "size",
            Self::Remaining => name != "direction" && name != "font-size" && name != "size",
        }
    }
}

/// Everything needed to resolve an attribute value into a declaration value.
#[derive(Clone, Copy)]
pub(crate) struct AttrContext<'a> {
    pub(crate) vars: &'a VarScope<'a>,
    pub(crate) theme: &'a Theme,
    pub(crate) env: ValueEnv,
}

pub(crate) fn apply_html_attrs(
    node: &Node,
    style: &mut ComputedStyle,
    unset: &ComputedStyle,
    cx: AttrContext<'_>,
    pass: CascadePass,
    mut on_declaration: impl FnMut(&str),
    mut on_invalid_audio: impl FnMut(&str, &str),
) {
    for (name, raw_value) in &node.attrs {
        if (node.tag == "slide" && name == "size") || !pass.includes(name) {
            continue;
        }
        let Some(value) = expand_vars(raw_value, cx.vars) else {
            if crate::values::contains_var(raw_value)
                && let Some(property) = css_property(name)
                && super::apply_unset_declaration(property, style, unset)
            {
                on_declaration(name);
            }
            continue;
        };
        let layout_prop = match name.as_str() {
            "width" | "height" => Some(name.as_str()),
            "x" | "left" => Some("left"),
            "y" | "top" => Some("top"),
            _ => None,
        };
        if let Some(property) = layout_prop
            && crate::layout_math::apply_layout_math(property, &value, cx.env, style, cx.theme)
                == Some(true)
        {
            if matches!(property, "left" | "top") {
                style.position = Position::Absolute;
            }
            on_declaration(name);
            continue;
        }
        let value = if takes_lengths(name) {
            let Some(resolved) = resolve_lengths(&value, cx.env) else {
                if crate::values::contains_var(raw_value)
                    && let Some(property) = css_property(name)
                    && super::apply_unset_declaration(property, style, unset)
                {
                    on_declaration(name);
                }
                continue;
            };
            resolved
        } else {
            value
        };
        if node.tag == "slide"
            && let Some(valid) = super::audio::apply(name, &value, &mut style.slide_audio, true)
        {
            if valid {
                super::audio::set_source(style, name, None);
            } else {
                on_invalid_audio(name, &value);
            }
        } else if apply_attr(name, value, style, cx) {
            on_declaration(name);
        }
    }
}

/// Attributes whose values may contain CSS lengths needing resolution.
fn takes_lengths(attr: &str) -> bool {
    matches!(
        attr,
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
            | "margin-top"
            | "margin-bottom"
            | "size"
            | "font-size"
            | "line-height"
            | "radius"
            | "border-radius"
            | "border"
            | "border-width"
            | "line-width"
            | "x"
            | "left"
            | "y"
            | "top"
    )
}

fn apply_attr(attr: &str, value: String, style: &mut ComputedStyle, cx: AttrContext<'_>) -> bool {
    let theme = cx.theme;
    match attr {
        "size" | "font-size" => apply_declaration(
            "font-size",
            &cx.env.resolve_font_percentage(value),
            style,
            theme,
        ),
        "span" => apply_grid_span(&value, style),
        "x" | "left" => apply_absolute_offset("left", &value, style, theme),
        "y" | "top" => apply_absolute_offset("top", &value, style, theme),
        _ => match css_property(attr) {
            Some(property) => apply_declaration(property, &value, style, theme),
            None => false,
        },
    }
}

/// The CSS property a plain presentational attribute maps onto.
fn css_property(attr: &str) -> Option<&'static str> {
    Some(match attr {
        "size" => "font-size",
        "x" => "left",
        "y" => "top",
        "width" => "width",
        "height" => "height",
        "flex" => "flex",
        "gap" => "gap",
        "row-gap" | "row_gap" => "row-gap",
        "column-gap" | "column_gap" => "column-gap",
        "padding" => "padding",
        "margin" => "margin",
        "margin-top" => "margin-top",
        "margin-bottom" => "margin-bottom",
        "align" | "align-items" => "align-items",
        "justify" | "justify-content" => "justify-content",
        "align-self" => "align-self",
        "bg" | "background" | "fill" => "background",
        "color" => "color",
        "weight" | "font-weight" => "font-weight",
        "line-height" => "line-height",
        "font" | "font-family" => "font-family",
        "text-align" => "text-align",
        "valign" | "vertical-align" => "vertical-align",
        "radius" | "border-radius" => "border-radius",
        "border" => "border",
        "border-color" | "line" => "border-color",
        "border-width" | "line-width" => "border-width",
        "opacity" => "opacity",
        "text-warp" => "text-warp",
        "text-warp-adjustment" => "text-warp-adjustment",
        _ => return None,
    })
}

fn apply_grid_span(value: &str, style: &mut ComputedStyle) -> bool {
    if let Ok(n) = value.trim().parse::<usize>() {
        style.grid_span = n.max(1);
        style.grid_column = None;
    }
    true
}

fn apply_absolute_offset(
    property: &str,
    value: &str,
    style: &mut ComputedStyle,
    theme: &Theme,
) -> bool {
    style.position = Position::Absolute;
    apply_declaration(property, value, style, theme)
}
