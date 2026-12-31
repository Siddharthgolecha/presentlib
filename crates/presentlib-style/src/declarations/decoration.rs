use presentlib_ir::units::{parse_length, parse_pt};
use presentlib_ir::{Length, Theme};

use super::background::apply_background_declaration;
use super::border::apply_border_declaration;
use crate::values::{function_end, parse_shadow, split_top_level_commas, split_top_level_ws};
use crate::{ComputedStyle, ObjectFit, PictureEllipseClip, TransformOp};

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
                | "filter"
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
        "filter" => return apply_filter(v, style, theme),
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

fn apply_filter(value: &str, style: &mut ComputedStyle, theme: &Theme) -> bool {
    let value = value.trim();
    if value.eq_ignore_ascii_case("none") {
        style.filter_shadow = None;
        return true;
    }
    let Some(args) = value
        .get(..12)
        .filter(|prefix| prefix.eq_ignore_ascii_case("drop-shadow("))
        .and_then(|_| value.get(12..))
    else {
        return false;
    };
    let Some(end) = function_end(args).filter(|end| *end + 1 == args.len()) else {
        return false;
    };
    let mut lengths = Vec::with_capacity(3);
    let mut color = None;
    let mut has_color = false;
    for token in split_top_level_ws(&args[..end]) {
        if let Ok(points) = parse_pt(token)
            && points.is_finite()
        {
            lengths.push(points);
        } else if !has_color {
            has_color = true;
            if !token.eq_ignore_ascii_case("currentcolor") {
                let Some(parsed) = theme.resolve_color(token) else {
                    return false;
                };
                color = Some(parsed);
            }
        } else {
            return false;
        }
    }
    let (x, y, blur) = match lengths.as_slice() {
        [x, y] => (*x, *y, 0.0),
        [x, y, blur] if *blur >= 0.0 => (*x, *y, *blur),
        _ => return false,
    };
    style.filter_shadow = Some((
        presentlib_ir::Shadow {
            x: x.clamp(-512.0, 512.0),
            y: y.clamp(-512.0, 512.0),
            blur: (blur * 2.0).clamp(0.0, 256.0),
            color: color.unwrap_or(style.color),
        },
        color.is_none(),
    ));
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
        style.clip_ellipse = None;
    } else if let Some(inset) = v
        .strip_prefix("inset(")
        .and_then(|args| args.strip_suffix(')'))
        && let Some(edges) = expand_radii(inset)
    {
        style.clip_inset = Some(edges);
        style.clip_polygon.clear();
        style.clip_ellipse = None;
    } else if let Some(polygon) = v.strip_prefix("polygon(").and_then(|v| v.strip_suffix(')'))
        && let Some(points) = parse_polygon(polygon)
    {
        style.clip_inset = None;
        style.clip_polygon = points;
        style.clip_ellipse = None;
    } else if let Some(ellipse) = parse_ellipse_clip(v) {
        style.clip_inset = None;
        style.clip_polygon.clear();
        style.clip_ellipse = Some(ellipse);
    } else {
        return false;
    }
    true
}

fn parse_ellipse_clip(value: &str) -> Option<PictureEllipseClip> {
    let (function, args) = value.split_once('(')?;
    let circle = function.eq_ignore_ascii_case("circle");
    if !circle && !function.eq_ignore_ascii_case("ellipse") {
        return None;
    }
    let args = args.strip_suffix(')')?;
    let words: Vec<_> = args.split_whitespace().collect();
    let split = words
        .iter()
        .position(|word| word.eq_ignore_ascii_case("at"));
    let radius_words = split.map_or(words.as_slice(), |index| &words[..index]);
    let radius = |word| match parse_length(word).ok()? {
        length @ (Length::Pt(value) | Length::Percent(value))
            if value.is_finite() && value >= 0.0 =>
        {
            Some(length)
        }
        _ => None,
    };
    let radii = match radius_words {
        [single] if circle => [radius(single)?; 2],
        [horizontal, vertical] if !circle => [radius(horizontal)?, radius(vertical)?],
        _ => return None,
    };
    let (center, center_from_end) = match split {
        Some(index) => parse_object_position(&words[index + 1..].join(" "))?,
        None => ([Length::Percent(50.0); 2], [false; 2]),
    };
    Some(PictureEllipseClip {
        radii,
        circle,
        center,
        center_from_end,
    })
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
            let Some((position, from_end)) = parse_object_position(v) else {
                return false;
            };
            style.object_position = Some(position);
            style.object_position_from_end = from_end;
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

/// Parse the edge-offset grammar used by `object-position` while retaining the
/// computed percentage/length pair consumed by image placement. `transform-origin`
/// deliberately continues using the simpler one/two-value position grammar.
fn parse_object_position(value: &str) -> Option<([Length; 2], [bool; 2])> {
    let tokens: Vec<_> = value.split_whitespace().collect();
    if tokens.len() <= 2 {
        return parse_position(value).map(|position| (position, [false; 2]));
    }
    if !(3..=4).contains(&tokens.len()) {
        return None;
    }

    fn edge_offset(edge: &str, offset: &str) -> Option<(bool, bool, Length)> {
        let horizontal = match edge {
            "left" | "right" => true,
            "top" | "bottom" => false,
            _ => return None,
        };
        let length = parse_length(offset).ok()?;
        matches!(length, Length::Pt(n) | Length::Percent(n) if n.is_finite()).then_some((
            horizontal,
            matches!(edge, "right" | "bottom"),
            length,
        ))
    }

    let mut x = None;
    let mut y = None;
    let mut x_from_end = false;
    let mut y_from_end = false;
    let mut index = 0;
    let mut centered = false;
    while index < tokens.len() {
        let edge = tokens[index].to_ascii_lowercase();
        if edge == "center" {
            if centered {
                return None;
            }
            centered = true;
            index += 1;
            continue;
        }
        let edge = edge.as_str();
        let (horizontal, from_end, value, consumed) = match edge {
            "left" | "right" | "top" | "bottom" => {
                let next = tokens
                    .get(index + 1)
                    .map(|token| token.to_ascii_lowercase());
                if let Some(next) = next
                    .as_deref()
                    .filter(|next| !matches!(*next, "left" | "right" | "top" | "bottom" | "center"))
                {
                    let (horizontal, from_end, value) = edge_offset(edge, next)?;
                    (horizontal, from_end, value, 2)
                } else {
                    let (horizontal, from_end, value) = edge_offset(edge, "0")?;
                    (horizontal, from_end, value, 1)
                }
            }
            _ => return None,
        };
        let coordinate = if horizontal { &mut x } else { &mut y };
        if coordinate.is_some() {
            return None;
        }
        *coordinate = Some(value);
        if horizontal {
            x_from_end = from_end;
        } else {
            y_from_end = from_end;
        }
        index += consumed;
    }
    if centered && (x.is_some() == y.is_some()) {
        return None;
    }
    Some((
        [
            x.unwrap_or(Length::Percent(50.0)),
            y.unwrap_or(Length::Percent(50.0)),
        ],
        [x_from_end, y_from_end],
    ))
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

#[cfg(test)]
mod position_tests {
    use super::*;

    #[test]
    fn object_position_accepts_edge_offsets_without_changing_transform_origin() {
        assert_eq!(
            parse_object_position("right 12pt bottom 8pt"),
            Some(([Length::Pt(12.0), Length::Pt(8.0)], [true, true]))
        );
        assert_eq!(
            parse_object_position("right 25% bottom -10%"),
            Some((
                [Length::Percent(25.0), Length::Percent(-10.0)],
                [true, true]
            ))
        );
        assert_eq!(
            parse_object_position("left 12pt top 8pt"),
            Some(([Length::Pt(12.0), Length::Pt(8.0)], [false, false]))
        );
        assert_eq!(
            parse_object_position("right bottom"),
            Some((
                [Length::Percent(100.0), Length::Percent(100.0)],
                [false, false],
            ))
        );
        assert_eq!(
            parse_object_position("25% 75%"),
            Some((
                [Length::Percent(25.0), Length::Percent(75.0)],
                [false, false]
            ))
        );
        assert_eq!(parse_object_position("right 12pt bottom 8pt extra"), None);
        assert_eq!(parse_object_position("right 12pt left 8pt"), None);
        assert_eq!(
            parse_object_position("right 12pt bottom"),
            Some(([Length::Pt(12.0), Length::Pt(0.0)], [true, true]))
        );
        assert_eq!(
            parse_object_position("center top 8pt"),
            Some(([Length::Percent(50.0), Length::Pt(8.0)], [false, false]))
        );
        assert_eq!(
            parse_object_position("right 12pt center"),
            Some(([Length::Pt(12.0), Length::Percent(50.0)], [true, false],))
        );
        assert_eq!(
            parse_position("right 12pt"),
            Some([Length::Percent(100.0), Length::Pt(12.0)])
        );
    }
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
