use std::collections::HashMap;

use presentlib_ir::units::{EMU_PER_PT, OOXML_ANGLE_UNITS_PER_DEG, OOXML_PCT_UNITS, pt_to_emu};
use presentlib_ir::{Color, Length, Shadow, ShapeKind};
use presentlib_layout::{Rect, RoundedPathStep, rounded_path};
use presentlib_style::ComputedStyle;

use super::types::ElementStyle;
use crate::theme::PptxTheme;
use crate::xml_util::XmlNode;

pub(super) fn parse_shape_style(
    sp_pr: Option<&XmlNode>,
    theme: &PptxTheme,
    clr_map_ovr: Option<&HashMap<String, String>>,
) -> ElementStyle {
    let mut style = ElementStyle::default();
    let Some(sp_pr) = sp_pr else {
        return style;
    };

    if let Some(xfrm) = sp_pr.child("xfrm") {
        if let Some(rot) = xfrm.attr_f32("rot") {
            style.rotate_deg = rot / OOXML_ANGLE_UNITS_PER_DEG;
        }
        style.flip_h = matches!(xfrm.attr("flipH"), Some("1" | "true"));
        style.flip_v = matches!(xfrm.attr("flipV"), Some("1" | "true"));
    }

    style.background = theme.resolve_fill(sp_pr, clr_map_ovr);

    if let Some(ln) = sp_pr.child("ln")
        && ln.child("noFill").is_none()
        && let Some(solid) = ln.child("solidFill")
        && let Some(c) = theme.resolve_color_with_map(solid, clr_map_ovr)
    {
        style.border_color = Some(c);
        style.border_width_pt = ln
            .attr_i64("w")
            .map(|w| (w as f32 / EMU_PER_PT).max(0.5))
            .unwrap_or(1.0);
        style.border_style = match ln.child("prstDash").and_then(|d| d.attr("val")) {
            Some("dash") | Some("lgDash") | Some("dashDot") => "dashed",
            Some("sysDot") | Some("dot") => "dotted",
            _ => "solid",
        };
    }

    if let Some(effects) = sp_pr.child("effectLst") {
        style.box_shadow = effects
            .child("outerShdw")
            .map(|shadow| parse_shadow(shadow, theme, clr_map_ovr));
        style.inner_shadow = effects
            .child("innerShdw")
            .map(|shadow| parse_shadow(shadow, theme, clr_map_ovr));
    }
    style
}

fn parse_shadow(
    shadow: &XmlNode,
    theme: &PptxTheme,
    clr_ovr: Option<&HashMap<String, String>>,
) -> Shadow {
    let blur = shadow
        .attr_i64("blurRad")
        .map(|v| v as f32 / EMU_PER_PT)
        .unwrap_or(6.0);
    let distance = shadow
        .attr_i64("dist")
        .map(|v| v as f32 / EMU_PER_PT)
        .unwrap_or(2.0);
    let angle = shadow
        .attr_f32("dir")
        .map(|v| (v / OOXML_ANGLE_UNITS_PER_DEG).to_radians())
        .unwrap_or(std::f32::consts::FRAC_PI_2);
    let color = theme
        .resolve_color_with_map(shadow, clr_ovr)
        .unwrap_or_else(|| Color::rgba(0, 0, 0, 0.2));
    Shadow {
        x: distance * angle.cos(),
        y: distance * angle.sin(),
        blur,
        color,
    }
}

pub(super) fn detect_shape_kind(
    sp_pr: Option<&XmlNode>,
    style: &mut ElementStyle,
    rect: Rect,
) -> (ShapeKind, bool) {
    let Some(sp_pr) = sp_pr else {
        return (ShapeKind::Rect, false);
    };
    if let Some(custom) = sp_pr.child("custGeom") {
        if ["avLst", "gdLst", "ahLst"].iter().any(|name| {
            custom
                .child(name)
                .is_some_and(|list| list.children_elements().next().is_some())
        }) || has_nondefault_connection_sites(custom)
            || custom.child("rect").is_some_and(|rect| {
                ["l", "t", "r", "b"]
                    .into_iter()
                    .zip(["l", "t", "r", "b"])
                    .any(|(attribute, default)| rect.attr(attribute) != Some(default))
            })
        {
            return (ShapeKind::Rect, true);
        }
        style.corner_radii_pt = read_rounded_path(custom, rect).map(Box::new);
        return (ShapeKind::Rect, style.corner_radii_pt.is_none());
    }
    let Some(prst_geom) = sp_pr.child("prstGeom") else {
        return (ShapeKind::Rect, false);
    };
    let prst = prst_geom.attr("prst").unwrap_or("rect");
    let kind = match prst {
        "roundRect" | "snip1Rect" | "snip2SameRect" | "round1Rect" | "round2SameRect" => {
            // Compute border-radius from adj if present
            let adj = prst_geom
                .child("avLst")
                .and_then(|av| av.child("gd"))
                .and_then(|gd| gd.attr("fmla"))
                .and_then(|f| f.strip_prefix("val "))
                .and_then(|v| v.trim().parse::<f32>().ok())
                .unwrap_or(16_667.0);
            let min_dim = rect.width.min(rect.height).max(1.0);
            style.border_radius_pt = ((adj / OOXML_PCT_UNITS) * min_dim).clamp(0.0, min_dim * 0.5);
            ShapeKind::Rounded
        }
        "ellipse" => {
            if (rect.width - rect.height).abs() <= 1.5 {
                ShapeKind::Circle
            } else {
                ShapeKind::Ellipse
            }
        }
        "chevron" => ShapeKind::Chevron,
        "homePlate" | "pentagon" => ShapeKind::Pentagon,
        "rightArrow" => ShapeKind::Arrow,
        "triangle" | "rtTriangle" => ShapeKind::Triangle,
        "diamond" => ShapeKind::Diamond,
        "can" => ShapeKind::Cylinder,
        "hexagon" => ShapeKind::Hexagon,
        "octagon" => ShapeKind::Octagon,
        "trapezoid" => ShapeKind::Trapezoid,
        "parallelogram" => ShapeKind::Parallelogram,
        "star5" => ShapeKind::Star,
        "plus" => ShapeKind::Plus,
        "leftArrow" => ShapeKind::LeftArrow,
        "upArrow" => ShapeKind::UpArrow,
        "downArrow" => ShapeKind::DownArrow,
        "line" | "straightConnector1" => ShapeKind::Line,
        _ => ShapeKind::Rect,
    };
    let read = |name: &str, max| {
        let value: u32 = prst_geom
            .child("avLst")?
            .children_named("gd")
            .find(|guide| guide.attr("name") == Some(name))?
            .attr("fmla")?
            .strip_prefix("val ")?
            .trim()
            .parse()
            .ok()?;
        (value <= max).then_some(value)
    };
    style.preset_adjustments = match kind {
        ShapeKind::Rounded if prst == "roundRect" => [read("adj", 50_000), None],
        ShapeKind::Chevron => [read("adj", 100_000), None],
        ShapeKind::Arrow | ShapeKind::LeftArrow | ShapeKind::UpArrow | ShapeKind::DownArrow => {
            [read("adj1", 100_000), read("adj2", 100_000)]
        }
        _ => [None; 2],
    };
    (kind, false)
}

fn has_nondefault_connection_sites(custom: &XmlNode) -> bool {
    let Some(list) = custom.child("cxnLst") else {
        return false;
    };
    let sites: Vec<_> = list.children_elements().collect();
    let defaults = [
        ("hc", "t", "16200000"),
        ("l", "vc", "10800000"),
        ("hc", "b", "5400000"),
        ("r", "vc", "0"),
    ];
    sites.len() != defaults.len()
        || sites.iter().zip(defaults).any(|(site, (x, y, angle))| {
            site.local_name != "cxn"
                || site.attr("ang") != Some(angle)
                || site.child("pos").is_none_or(|position| {
                    position.attr("x") != Some(x) || position.attr("y") != Some(y)
                })
        })
}

/// Recognize the exact four-corner native shape emitted by PresentLib. Verify every path
/// command against the forward path builder before treating arbitrary custom art as CSS.
fn read_rounded_path(custom: &XmlNode, rect: Rect) -> Option<[(f32, f32); 4]> {
    let mut paths = custom.child("pathLst")?.children_named("path");
    let path = paths.next()?;
    if paths.next().is_some() {
        return None;
    }
    let width = path.attr_i64("w")?;
    let height = path.attr_i64("h")?;
    if width <= 0 || height <= 0 {
        return None;
    }
    let steps: Vec<_> = path.children_elements().collect();
    if steps.len() != 10 {
        return None;
    }
    let raw = corner_radii_emu(&steps, width, height)?;
    if !path_matches_forward_builder(&steps, raw, (width, height))? {
        return None;
    }
    Some(raw.map(|(x, y)| {
        (
            x as f32 / width as f32 * rect.width,
            y as f32 / height as f32 * rect.height,
        )
    }))
}

/// The four corner radii (EMU) encoded by the path's step end points, or `None` when out of range.
fn corner_radii_emu(steps: &[&XmlNode], width: i64, height: i64) -> Option<[(i64, i64); 4]> {
    let end = |i: usize| point(steps[i].children_named("pt").last()?);
    let raw = [
        (end(0)?.0, end(7)?.1),
        (width - end(1)?.0, end(2)?.1),
        (width - end(4)?.0, height - end(3)?.1),
        (end(5)?.0, height - end(6)?.1),
    ];
    let in_range = raw
        .iter()
        .all(|&(x, y)| x >= 0 && y >= 0 && x <= width && y <= height);
    in_range.then_some(raw)
}

/// Whether every authored step equals the step the forward path builder emits for `raw`.
///
/// `None` means a step had unparsable points (not a recognised path); `Some(false)` is a mismatch.
fn path_matches_forward_builder(
    steps: &[&XmlNode],
    raw: [(i64, i64); 4],
    (width, height): (i64, i64),
) -> Option<bool> {
    let mut computed = ComputedStyle::root_default(&presentlib_ir::Theme::default_theme());
    computed.corner_radii = raw.map(|(x, y)| {
        Some([
            Length::Pt(x as f32 / EMU_PER_PT),
            Length::Pt(y as f32 / EMU_PER_PT),
        ])
    });
    let path_rect = Rect {
        x: 0.0,
        y: 0.0,
        width: width as f32 / EMU_PER_PT,
        height: height as f32 / EMU_PER_PT,
    };
    for (actual, expected) in steps.iter().zip(rounded_path(path_rect, &computed)?) {
        let (name, coords) = match expected {
            RoundedPathStep::Move(p) => ("moveTo", vec![p]),
            RoundedPathStep::Line(p) => ("lnTo", vec![p]),
            RoundedPathStep::Cubic(a, b, c) => ("cubicBezTo", vec![a, b, c]),
            RoundedPathStep::Close => ("close", Vec::new()),
        };
        let actual_points = actual
            .children_named("pt")
            .map(point)
            .collect::<Option<Vec<_>>>()?;
        let points_match = coords.len() == actual_points.len()
            && coords
                .into_iter()
                .zip(actual_points)
                .all(|((x, y), (ax, ay))| {
                    pt_to_emu(x).abs_diff(ax) <= 2 && pt_to_emu(y).abs_diff(ay) <= 2
                });
        if actual.local_name != name || !points_match {
            return Some(false);
        }
    }
    Some(true)
}

fn point(node: &XmlNode) -> Option<(i64, i64)> {
    // Bound coordinates before subtraction when comparing an authored custom path.
    let x = node.attr_i64("x")?;
    let y = node.attr_i64("y")?;
    (x >= 0 && y >= 0).then_some((x, y))
}
