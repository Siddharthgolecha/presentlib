use std::collections::HashMap;

use presentlib_ir::units::EMU_PER_PT;
use presentlib_ir::{Color, Shadow, ShapeKind};
use presentlib_layout::Rect;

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

    if let Some(xfrm) = sp_pr.child("xfrm")
        && let Some(rot) = xfrm.attr_f32("rot")
    {
        style.rotate_deg = rot / 60_000.0;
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

    if let Some(eff) = sp_pr.child("effectLst")
        && let Some(shdw) = eff.child("outerShdw")
    {
        let blur_pt = shdw
            .attr_i64("blurRad")
            .map(|v| v as f32 / EMU_PER_PT)
            .unwrap_or(6.0);
        let dist_pt = shdw
            .attr_i64("dist")
            .map(|v| v as f32 / EMU_PER_PT)
            .unwrap_or(2.0);
        let dir_rad = shdw
            .attr_f32("dir")
            .map(|v| (v / 60_000.0).to_radians())
            .unwrap_or(std::f32::consts::FRAC_PI_2);
        let color = theme
            .resolve_color_with_map(shdw, clr_map_ovr)
            .unwrap_or_else(|| Color::rgba(0, 0, 0, 0.2));
        style.box_shadow = Some(Shadow {
            x: dist_pt * dir_rad.cos(),
            y: dist_pt * dir_rad.sin(),
            blur: blur_pt,
            color,
        });
    }

    style
}

pub(super) fn detect_shape_kind(
    sp_pr: Option<&XmlNode>,
    style: &mut ElementStyle,
    rect: Rect,
) -> (ShapeKind, bool) {
    let Some(sp_pr) = sp_pr else {
        return (ShapeKind::Rect, false);
    };
    if sp_pr.child("custGeom").is_some() {
        return (ShapeKind::Rect, true);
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
            style.border_radius_pt = ((adj / 100_000.0) * min_dim).clamp(0.0, min_dim * 0.5);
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
        "rightArrow" | "leftArrow" | "upArrow" | "downArrow" => ShapeKind::Arrow,
        "triangle" | "rtTriangle" => ShapeKind::Triangle,
        "diamond" => ShapeKind::Diamond,
        "line" | "straightConnector1" => ShapeKind::Line,
        _ => ShapeKind::Rect,
    };
    (kind, false)
}
