use presentlib_ir::units::{parse_length, parse_pt};
use presentlib_ir::{Length, Theme};

use super::background::apply_background_declaration;
use super::border::apply_border_declaration;
use crate::values::{function_end, parse_shadow, split_top_level_commas};
use crate::{ComputedStyle, ObjectFit, TransformOp};

/// Background, border, shadow, opacity and transform properties.
pub(super) fn apply_decoration_declaration(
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
            "border"
                | "border-top"
                | "border-right"
                | "border-bottom"
                | "border-left"
                | "border-width"
                | "border-style"
                | "border-color"
                | "border-radius"
                | "opacity"
                | "box-shadow"
                | "clip-path"
                | "object-fit"
                | "object-position"
                | "transform"
                | "transform-origin"
                | "accent-color"
                | "caption-side"
        )
    {
        return true;
    }
    apply_background_declaration(name, v, style, theme)
        || apply_border_declaration(name, v, style, theme)
        || apply_corner_declaration(name, v, style)
        || apply_effect_declaration(name, v, style, theme)
        || apply_image_declaration(name, v, style)
        || apply_transform_declaration(name, v, style)
        || apply_misc_declaration(name, v, style, theme)
}

/// `border-radius` and the four per-corner radius properties.
fn apply_corner_declaration(name: &str, v: &str, style: &mut ComputedStyle) -> bool {
    match name {
        "border-radius" => {
            if let Ok(pt) = parse_pt(v)
                && pt.is_finite()
                && pt >= 0.0
            {
                style.border_radius = pt.min(10_000.0);
                style.corner_radii = [None; 4];
            } else if let Some(radii) = parse_radii(v) {
                style.border_radius = 0.0;
                style.corner_radii = radii.map(Some);
            } else {
                return false;
            }
        }
        "border-top-left-radius"
        | "border-top-right-radius"
        | "border-bottom-right-radius"
        | "border-bottom-left-radius" => return apply_corner_radius(name, v, style),
        _ => return false,
    }
    true
}

fn apply_corner_radius(name: &str, v: &str, style: &mut ComputedStyle) -> bool {
    let index = match name {
        "border-top-left-radius" => 0,
        "border-top-right-radius" => 1,
        "border-bottom-right-radius" => 2,
        _ => 3,
    };
    let parts: Vec<_> = v.split_whitespace().collect();
    let radius = match parts.as_slice() {
        [one] => parse_radius(one).map(|radius| [radius; 2]),
        [x, y] => parse_radius(x).zip(parse_radius(y)).map(|(x, y)| [x, y]),
        _ => None,
    };
    let Some(radius) = radius else { return false };
    style.corner_radii[index] = Some(radius);
    true
}

/// Shadow, opacity and clipping.
fn apply_effect_declaration(name: &str, v: &str, style: &mut ComputedStyle, theme: &Theme) -> bool {
    match name {
        "box-shadow" => return apply_box_shadow(v, style, theme),
        "opacity" => {
            let Ok(opacity) = v.parse::<f32>() else {
                return false;
            };
            if !opacity.is_finite() {
                return false;
            }
            style.opacity = opacity.clamp(0.0, 1.0);
        }
        "clip-path" => return apply_clip_path(v, style),
        _ => return false,
    }
    true
}

fn apply_box_shadow(v: &str, style: &mut ComputedStyle, theme: &Theme) -> bool {
    let mut outer = None;
    let mut inner = None;
    if !v.eq_ignore_ascii_case("none") {
        for entry in split_top_level_commas(v) {
            let Some((inset, shadow)) = parse_shadow(entry, theme) else {
                return false;
            };
            let layer = if inset { &mut inner } else { &mut outer };
            if layer.replace(shadow).is_some() {
                return false;
            }
        }
    }
    style.box_shadow = outer;
    style.inner_shadow = inner;
    true
}

fn apply_clip_path(v: &str, style: &mut ComputedStyle) -> bool {
    if v.eq_ignore_ascii_case("none") {
        style.clip_inset = None;
        style.clip_polygon.clear();
    } else if let Some(inset) = v
        .strip_prefix("inset(")
        .and_then(|args| args.strip_suffix(')'))
        && let Some(edges) = expand_radii(inset)
    {
        style.clip_inset = Some(edges);
        style.clip_polygon.clear();
    } else if let Some(polygon) = v.strip_prefix("polygon(").and_then(|v| v.strip_suffix(')'))
        && let Some(points) = parse_polygon(polygon)
    {
        style.clip_inset = None;
        style.clip_polygon = points;
    } else {
        return false;
    }
    true
}

fn parse_polygon(value: &str) -> Option<Vec<[Length; 2]>> {
    let value = value.strip_prefix("nonzero,").unwrap_or(value);
    let points = value
        .split(',')
        .take(1025)
        .map(|pair| {
            let mut coordinates = pair.split_whitespace();
            let x = parse_length(coordinates.next()?).ok()?;
            let y = parse_length(coordinates.next()?).ok()?;
            (coordinates.next().is_none() && x != Length::Auto && y != Length::Auto)
                .then_some([x, y])
        })
        .collect::<Option<Vec<_>>>()?;
    (3..=1024).contains(&points.len()).then_some(points)
}

/// Image fitting and positioning.
fn apply_image_declaration(name: &str, v: &str, style: &mut ComputedStyle) -> bool {
    match name {
        "object-fit" => {
            style.object_fit = Some(match v.to_ascii_lowercase().as_str() {
                "fill" => ObjectFit::Fill,
                "contain" => ObjectFit::Contain,
                "cover" => ObjectFit::Cover,
                "none" => ObjectFit::None,
                "scale-down" => ObjectFit::ScaleDown,
                _ => return false,
            });
        }
        "object-position" => {
            let Some(position) = parse_position(v) else {
                return false;
            };
            style.object_position = Some(position);
        }
        _ => return false,
    }
    true
}

/// `transform` and `transform-origin`.
fn apply_transform_declaration(name: &str, v: &str, style: &mut ComputedStyle) -> bool {
    match name {
        "transform-origin" => {
            let Some(origin) = parse_position(v) else {
                return false;
            };
            style.transform_origin = Some(origin);
        }
        "transform" => {
            let Some(transforms) = parse_transforms(v) else {
                return false;
            };
            style.rotate_deg = if let [TransformOp::Rotate(degrees)] = transforms.as_slice() {
                *degrees
            } else {
                0.0
            };
            style.transforms = transforms;
        }
        _ => return false,
    }
    true
}

/// `accent-color` and `caption-side`.
fn apply_misc_declaration(name: &str, v: &str, style: &mut ComputedStyle, theme: &Theme) -> bool {
    match name {
        "accent-color" => apply_accent_color(v, style, theme),
        "caption-side" => {
            style.caption_side = match v.to_ascii_lowercase().as_str() {
                "top" => crate::CaptionSide::Top,
                "bottom" => crate::CaptionSide::Bottom,
                _ => return false,
            };
            true
        }
        _ => false,
    }
}

pub(super) fn parse_position(value: &str) -> Option<[Length; 2]> {
    let lower = value.to_ascii_lowercase();
    let tokens: Vec<_> = lower.split_whitespace().collect();
    let coordinate = |value: &str, start, end| {
        if value == start {
            Some(Length::Percent(0.0))
        } else if value == end {
            Some(Length::Percent(100.0))
        } else if value == "center" {
            Some(Length::Percent(50.0))
        } else {
            let length = parse_length(value).ok()?;
            match length {
                Length::Auto => None,
                Length::Pt(n) | Length::Percent(n) => n.is_finite().then_some(length),
            }
        }
    };
    let (x, y) = match tokens.as_slice() {
        [y @ ("top" | "bottom")] => ("center", *y),
        [x] => (*x, "center"),
        [y @ ("top" | "bottom"), x] | [y, x @ ("left" | "right")] | [x, y] => (*x, *y),
        _ => return None,
    };
    Some([
        coordinate(x, "left", "right")?,
        coordinate(y, "top", "bottom")?,
    ])
}

fn parse_transforms(mut value: &str) -> Option<Vec<TransformOp>> {
    if value.eq_ignore_ascii_case("none") {
        return Some(Vec::new());
    }
    let mut transforms = Vec::new();
    while !value.trim_start().is_empty() {
        value = value.trim_start();
        let (function, args) = value.split_once('(')?;
        let end = function_end(args)?;
        let inputs: Vec<_> = args[..end].split(',').map(str::trim).collect();
        transforms.push(parse_transform(&function.to_ascii_lowercase(), &inputs)?);
        value = &args[end + 1..];
    }
    (!transforms.is_empty()).then_some(transforms)
}

fn parse_transform(function: &str, inputs: &[&str]) -> Option<TransformOp> {
    let zero = Length::Pt(0.0);
    let translation = |raw: &str| {
        let length = parse_length(raw).ok()?;
        matches!(length, Length::Pt(v) | Length::Percent(v) if v.is_finite()).then_some(length)
    };
    let scale = |raw: &str| {
        let (raw, divisor) = raw.strip_suffix('%').map_or((raw, 1.0), |v| (v, 100.0));
        let size = raw.parse::<f32>().ok()? / divisor;
        (size.is_finite() && size != 0.0).then_some(size)
    };
    match (function, inputs) {
        ("translate", [x]) | ("translatex", [x]) => {
            Some(TransformOp::Translate(translation(x)?, zero))
        }
        ("translatey", [y]) => Some(TransformOp::Translate(zero, translation(y)?)),
        ("translate", [x, y]) => Some(TransformOp::Translate(translation(x)?, translation(y)?)),
        ("scale", [x]) => Some(TransformOp::Scale(scale(x)?, scale(x)?)),
        ("scalex", [x]) => Some(TransformOp::Scale(scale(x)?, 1.0)),
        ("scaley", [y]) => Some(TransformOp::Scale(1.0, scale(y)?)),
        ("scale", [x, y]) => Some(TransformOp::Scale(scale(x)?, scale(y)?)),
        ("rotate", [angle]) => {
            let angle = angle.to_ascii_lowercase();
            let (value, factor) = [
                ("deg", 1.0),
                ("turn", 360.0),
                ("grad", 0.9),
                ("rad", 180.0 / std::f32::consts::PI),
            ]
            .into_iter()
            .find_map(|(unit, factor)| angle.strip_suffix(unit).map(|v| (v, factor)))
            .unwrap_or((&angle, 1.0));
            let degrees = value.parse::<f32>().ok()? * factor;
            degrees.is_finite().then_some(TransformOp::Rotate(degrees))
        }
        _ => None,
    }
}

fn parse_radius(raw: &str) -> Option<Length> {
    let length = parse_length(raw).ok()?;
    match length {
        Length::Pt(v) | Length::Percent(v) => (v.is_finite() && v >= 0.0).then_some(length),
        Length::Auto => None,
    }
}

fn expand_radii(raw: &str) -> Option<[Length; 4]> {
    let parts: Vec<_> = raw
        .split_whitespace()
        .map(parse_radius)
        .collect::<Option<_>>()?;
    Some(match parts.as_slice() {
        [all] => [*all; 4],
        [a, b] => [*a, *b, *a, *b],
        [a, b, c] => [*a, *b, *c, *b],
        [a, b, c, d] => [*a, *b, *c, *d],
        _ => return None,
    })
}

fn parse_radii(value: &str) -> Option<[[Length; 2]; 4]> {
    let (x, y) = value.split_once('/').unwrap_or((value, value));
    let x = expand_radii(x)?;
    let y = expand_radii(y)?;
    Some(std::array::from_fn(|i| [x[i], y[i]]))
}

fn apply_accent_color(v: &str, style: &mut ComputedStyle, theme: &Theme) -> bool {
    if v.eq_ignore_ascii_case("auto") {
        style.accent_color = None;
        return true;
    }
    let Some(c) = theme.resolve_color(v) else {
        return false;
    };
    style.accent_color = Some(c);
    true
}
