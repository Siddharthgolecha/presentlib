//! Validation and preview support for authored PowerPoint controls.

use crate::{AnimationTrigger, Node, NodeKind, ShapeKind, native_shape, native_text};

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Support {
    Native,
    Approximated,
    Unsupported,
}

pub fn support(node: &Node, name: &str, value: &str) -> Option<Support> {
    let text = matches!(
        node.kind,
        NodeKind::Text { .. } | NodeKind::Bullets { .. } | NodeKind::Shape { label: Some(_), .. }
    );
    let list = matches!(node.kind, NodeKind::Bullets { .. });
    let connector = matches!(node.kind, NodeKind::Connector { .. });
    let valid = match name {
        "text-warp-adjustment" => text && native_text::warp_adjustments(value).is_some(),
        "animate" => node.animate.is_some(),
        "animate-by" => {
            value == "paragraph"
                && node.animate.is_some()
                && !node.grouped
                && matches!(node.kind, NodeKind::Text { .. } | NodeKind::Bullets { .. })
        }
        "animate-group" => !value.trim().is_empty() && node.animate.is_some(),
        "show-master-artwork" => node.tag == "slide" && matches!(value, "true" | "false"),
        "text-columns" => text && native_text::column_count(value).is_some(),
        "text-writing" => text && native_text::writing_mode(value).is_some(),
        "text-warp" => text && native_text::warp_preset(value).is_some(),
        "text-column-gap" | "paragraph-margin" | "hanging-indent" => {
            text && native_text::points(value, 0.0, 1000.0).is_some()
        }
        "first-line-indent" => text && native_text::points(value, -1000.0, 1000.0).is_some(),
        "tab-stops" => text && native_text::tab_stops(value).is_some(),
        "bullet-char" => {
            text && (value == "none"
                || (value.chars().count() == 1 && !value.chars().any(char::is_control)))
        }
        "numbering" => text && native_text::numbering_scheme(value).is_some(),
        "numbering-start" => {
            text && node
                .attrs
                .get("numbering")
                .and_then(|value| native_text::numbering_scheme(value))
                .is_some()
                && value.parse::<u16>().is_ok_and(|v| (1..=32767).contains(&v))
        }
        "line-cap" => connector && matches!(value, "butt" | "round" | "square"),
        "line-join" => connector && matches!(value, "miter" | "round" | "bevel"),
        "arrow-start" | "arrow-end" => {
            connector
                && matches!(
                    value,
                    "none" | "triangle" | "stealth" | "diamond" | "oval" | "open"
                )
        }
        "arrow-start-width" | "arrow-end-width" | "arrow-start-length" | "arrow-end-length" => {
            connector && matches!(value, "small" | "medium" | "large")
        }
        "corner-adjustment" | "tip-adjustment" | "shaft-adjustment" => valid_adjustment(node, name),
        _ => return None,
    };
    if !valid {
        return Some(Support::Unsupported);
    }
    let approximation = match name {
        "animate" | "animate-by" | "animate-group" | "tab-stops" => true,
        "text-writing" => list || value == "stacked",
        "text-columns" | "text-column-gap" => list,
        _ => false,
    };
    Some(if approximation {
        Support::Approximated
    } else {
        Support::Native
    })
}

pub fn group_overrides_trigger(node: &Node) -> bool {
    node.attrs
        .get("animate-group")
        .is_some_and(|name| !name.trim().is_empty())
        && node
            .animate
            .is_some_and(|anim| anim.trigger == AnimationTrigger::AfterPrevious)
}

fn valid_adjustment(node: &Node, name: &str) -> bool {
    let NodeKind::Shape { shape, .. } = node.kind else {
        return false;
    };
    let limit = match (name, shape) {
        ("corner-adjustment", ShapeKind::Rounded) => 50.0,
        ("tip-adjustment", ShapeKind::Chevron)
        | (
            "tip-adjustment" | "shaft-adjustment",
            ShapeKind::Arrow | ShapeKind::LeftArrow | ShapeKind::UpArrow | ShapeKind::DownArrow,
        ) => 100.0,
        _ => return false,
    };
    native_shape::preset_adjustment(&node.attrs, name, limit).is_some()
}
