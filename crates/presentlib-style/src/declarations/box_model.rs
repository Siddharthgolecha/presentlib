use presentlib_ir::units::parse_length;
use presentlib_ir::{Length, Spacing, TextDir};

use crate::{ComputedStyle, Position};

pub(super) fn apply_box_model_declaration(
    name: &str,
    value: &str,
    style: &mut ComputedStyle,
) -> bool {
    if ["inherit", "initial", "unset", "revert", "revert-layer"]
        .iter()
        .any(|keyword| value.eq_ignore_ascii_case(keyword))
        && matches!(
            name,
            "margin"
                | "padding"
                | "inset"
                | "position"
                | "top"
                | "right"
                | "bottom"
                | "left"
                | "z-index"
        )
    {
        return true;
    }
    if let Some(side) = name.strip_prefix("padding") {
        return apply_spacing(
            side,
            value,
            &mut style.padding,
            &mut style.padding_lengths,
            false,
            style.dir,
        );
    }
    if let Some(side) = name.strip_prefix("margin") {
        return apply_spacing(
            side,
            value,
            &mut style.margin,
            &mut style.margin_lengths,
            true,
            style.dir,
        );
    }
    let target = match name {
        "position" => {
            style.position = match value.to_ascii_lowercase().as_str() {
                "absolute" => Position::Absolute,
                "relative" => Position::Relative,
                "static" => Position::Static,
                _ => return false,
            };
            style.position_declared = true;
            return true;
        }
        "inset" => {
            let Some([top, right, bottom, left]) = shorthand_lengths(value, true) else {
                return false;
            };
            style.top = Some(top);
            style.right = Some(right);
            style.bottom = Some(bottom);
            style.left = Some(left);
            return true;
        }
        "top" => &mut style.top,
        "right" => &mut style.right,
        "bottom" => &mut style.bottom,
        "left" => &mut style.left,
        "z-index" => {
            if value.eq_ignore_ascii_case("auto") {
                style.z_index = 0;
                style.z_index_declared = false;
            } else if let Ok(z) = value.parse() {
                style.z_index = z;
                style.z_index_declared = true;
            } else {
                return false;
            }
            return true;
        }
        _ => return false,
    };
    let Some(length) = spacing_length(value, true) else {
        return false;
    };
    *target = Some(length);
    true
}

fn spacing_length(value: &str, allow_negative_and_auto: bool) -> Option<Length> {
    let length = parse_length(value).ok()?;
    match length {
        Length::Auto => allow_negative_and_auto.then_some(length),
        Length::Pt(v) | Length::Percent(v) => {
            (v.is_finite() && (allow_negative_and_auto || v >= 0.0)).then_some(length)
        }
    }
}

fn shorthand_lengths(value: &str, allow_negative_and_auto: bool) -> Option<[Length; 4]> {
    let parts = value
        .split_whitespace()
        .map(|v| spacing_length(v, allow_negative_and_auto))
        .collect::<Option<Vec<_>>>()?;
    Some(match parts.as_slice() {
        [all] => [*all; 4],
        [v, h] => [*v, *h, *v, *h],
        [t, h, b] => [*t, *h, *b, *h],
        [t, r, b, l] => [*t, *r, *b, *l],
        _ => return None,
    })
}

/// One side of a padding or margin box.
#[derive(Clone, Copy)]
enum Edge {
    Top,
    Right,
    Bottom,
    Left,
}

impl Edge {
    /// The edge named by a property suffix such as `-top`.
    fn from_suffix(suffix: &str) -> Option<Self> {
        match suffix {
            "-top" => Some(Self::Top),
            "-right" => Some(Self::Right),
            "-bottom" => Some(Self::Bottom),
            "-left" => Some(Self::Left),
            _ => None,
        }
    }

    /// Position of this edge in `[top, right, bottom, left]` arrays.
    fn index(self) -> usize {
        match self {
            Self::Top => 0,
            Self::Right => 1,
            Self::Bottom => 2,
            Self::Left => 3,
        }
    }

    fn point_mut(self, points: &mut Spacing) -> &mut f32 {
        match self {
            Self::Top => &mut points.top,
            Self::Right => &mut points.right,
            Self::Bottom => &mut points.bottom,
            Self::Left => &mut points.left,
        }
    }
}

fn apply_spacing(
    side: &str,
    value: &str,
    points: &mut Spacing,
    lengths: &mut [Option<Length>; 4],
    margin: bool,
    dir: TextDir,
) -> bool {
    if side.is_empty() {
        let Some(expanded) = shorthand_lengths(value, margin) else {
            return false;
        };
        let point_sides = [
            &mut points.top,
            &mut points.right,
            &mut points.bottom,
            &mut points.left,
        ];
        for ((point, length), value) in point_sides.into_iter().zip(lengths).zip(expanded) {
            set_spacing(point, length, value);
        }
        return true;
    }

    if let Some((axis, logical_side)) = logical_spacing_side(side) {
        let edges = logical_edges(axis, logical_side, dir);
        if logical_side.is_none() {
            let Some(values) = logical_shorthand_lengths(value, margin) else {
                return false;
            };
            for (edge, value) in edges.into_iter().zip(values) {
                set_spacing(
                    match edge {
                        Edge::Top => &mut points.top,
                        Edge::Right => &mut points.right,
                        Edge::Bottom => &mut points.bottom,
                        Edge::Left => &mut points.left,
                    },
                    &mut lengths[edge.index()],
                    value,
                );
            }
        } else {
            let Some(value) = spacing_length(value, margin) else {
                return false;
            };
            let edge = edges[0];
            set_spacing(
                match edge {
                    Edge::Top => &mut points.top,
                    Edge::Right => &mut points.right,
                    Edge::Bottom => &mut points.bottom,
                    Edge::Left => &mut points.left,
                },
                &mut lengths[edge.index()],
                value,
            );
        }
        return true;
    }

    let Some(edge) = Edge::from_suffix(side) else {
        return false;
    };
    let Some(length) = spacing_length(value, margin) else {
        return false;
    };
    set_spacing(edge.point_mut(points), &mut lengths[edge.index()], length);
    true
}

fn logical_spacing_side(side: &str) -> Option<(&str, Option<&str>)> {
    let side = side.strip_prefix('-')?;
    let (axis, edge) = side
        .split_once('-')
        .map_or((side, None), |(a, e)| (a, Some(e)));
    if !matches!(axis, "inline" | "block")
        || edge.is_some_and(|edge| !matches!(edge, "start" | "end"))
    {
        return None;
    }
    Some((axis, edge))
}

fn logical_edges(axis: &str, side: Option<&str>, dir: TextDir) -> Vec<Edge> {
    match (axis, side) {
        ("block", None) => vec![Edge::Top, Edge::Bottom],
        ("block", Some("start")) => vec![Edge::Top],
        ("block", Some("end")) => vec![Edge::Bottom],
        ("inline", None) => match dir {
            TextDir::Ltr => vec![Edge::Left, Edge::Right],
            TextDir::Rtl => vec![Edge::Right, Edge::Left],
        },
        ("inline", Some("start")) => vec![match dir {
            TextDir::Ltr => Edge::Left,
            TextDir::Rtl => Edge::Right,
        }],
        ("inline", Some("end")) => vec![match dir {
            TextDir::Ltr => Edge::Right,
            TextDir::Rtl => Edge::Left,
        }],
        _ => Vec::new(),
    }
}

fn logical_shorthand_lengths(value: &str, margin: bool) -> Option<[Length; 2]> {
    let values = value
        .split_whitespace()
        .map(|value| spacing_length(value, margin))
        .collect::<Option<Vec<_>>>()?;
    match values.as_slice() {
        [all] => Some([*all; 2]),
        [start, end] => Some([*start, *end]),
        _ => None,
    }
}

pub(super) fn reset_unset(name: &str, style: &mut ComputedStyle, unset: &ComputedStyle) -> bool {
    let (points, lengths, unset_points, unset_lengths, margin) = if name.starts_with("padding") {
        (
            &mut style.padding,
            &mut style.padding_lengths,
            &unset.padding,
            &unset.padding_lengths,
            false,
        )
    } else if name.starts_with("margin") {
        (
            &mut style.margin,
            &mut style.margin_lengths,
            &unset.margin,
            &unset.margin_lengths,
            true,
        )
    } else {
        return false;
    };
    let side = &name[if margin {
        "margin".len()
    } else {
        "padding".len()
    }..];
    let edge_list = if side.is_empty() {
        vec![Edge::Top, Edge::Right, Edge::Bottom, Edge::Left]
    } else if let Some((axis, logical_side)) = logical_spacing_side(side) {
        logical_edges(axis, logical_side, style.dir)
    } else if let Some(edge) = Edge::from_suffix(side) {
        vec![edge]
    } else {
        return false;
    };
    if edge_list.is_empty() {
        return false;
    }
    for edge in edge_list {
        let index = edge.index();
        let (point, unset_point) = match edge {
            Edge::Top => (&mut points.top, unset_points.top),
            Edge::Right => (&mut points.right, unset_points.right),
            Edge::Bottom => (&mut points.bottom, unset_points.bottom),
            Edge::Left => (&mut points.left, unset_points.left),
        };
        *point = unset_point;
        lengths[index] = unset_lengths[index];
    }
    true
}

fn set_spacing(point: &mut f32, length: &mut Option<Length>, value: Length) {
    if let Length::Pt(value) = value {
        *point = value;
        *length = None;
    } else {
        *point = 0.0;
        *length = Some(value);
    }
}
