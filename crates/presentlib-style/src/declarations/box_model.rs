use presentlib_ir::units::parse_length;
use presentlib_ir::{Length, Spacing};

use crate::{ComputedStyle, Position};

pub(super) fn apply_box_model_declaration(
    name: &str,
    value: &str,
    style: &mut ComputedStyle,
) -> bool {
    if let Some(side) = name.strip_prefix("padding") {
        return apply_spacing(
            side,
            value,
            &mut style.padding,
            &mut style.padding_lengths,
            false,
        );
    }
    if let Some(side) = name.strip_prefix("margin") {
        return apply_spacing(
            side,
            value,
            &mut style.margin,
            &mut style.margin_lengths,
            true,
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

    let Some(edge) = Edge::from_suffix(side) else {
        return false;
    };
    if let Some(length) = spacing_length(value, margin) {
        set_spacing(edge.point_mut(points), &mut lengths[edge.index()], length);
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
