//! DrawingML fragment builders shared by every shape emitter.

use presentlib_ir::Color;
use presentlib_ir::text::xml_escape;
use presentlib_ir::units::pt_to_emu;
use presentlib_layout::LayoutNode;
use presentlib_style::{Background, ComputedStyle};

const NO_FILL: &str = "<a:noFill/>";

pub(crate) fn xfrm_xml(ln: &LayoutNode) -> String {
    let x = pt_to_emu(ln.rect.x);
    let y = pt_to_emu(ln.rect.y);
    let cx = pt_to_emu(ln.rect.width.max(1.0));
    let cy = pt_to_emu(ln.rect.height.max(1.0));
    let rot = if ln.style.rotate_deg.abs() > 0.01 {
        format!(
            " rot=\"{}\"",
            (ln.style.rotate_deg * 60000.0).round() as i32
        )
    } else {
        String::new()
    };
    format!("<a:xfrm{rot}><a:off x=\"{x}\" y=\"{y}\"/><a:ext cx=\"{cx}\" cy=\"{cy}\"/></a:xfrm>")
}

pub(crate) fn color_xml(c: Color, extra_opacity: f32) -> String {
    let alpha = (c.a * extra_opacity).clamp(0.0, 1.0);
    if (alpha - 1.0).abs() < 0.005 {
        format!("<a:srgbClr val=\"{}\"/>", c.to_ooxml_hex())
    } else {
        let a_val = (alpha * 100000.0).round() as i32;
        format!(
            "<a:srgbClr val=\"{}\"><a:alpha val=\"{}\"/></a:srgbClr>",
            c.to_ooxml_hex(),
            a_val
        )
    }
}

pub(crate) fn fill_xml(bg: &Background, opacity: f32) -> String {
    match bg {
        Background::Solid(c) => format!("<a:solidFill>{}</a:solidFill>", color_xml(*c, opacity)),
        Background::Gradient(g) => {
            // CSS 0deg = bottom-to-top (270 in OOXML), 90deg = left-to-right (0 in OOXML), 180deg = top-to-bottom (90 in OOXML)
            let ooxml_deg = (g.angle - 90.0).rem_euclid(360.0);
            let ang = (ooxml_deg * 60000.0).round() as i32;
            let mut s = String::from("<a:gradFill><a:gsLst>");
            for stop in &g.stops {
                let pos = (stop.pos * 100000.0).round() as i32;
                s.push_str(&format!(
                    "<a:gs pos=\"{}\">{}</a:gs>",
                    pos,
                    color_xml(stop.color, opacity)
                ));
            }
            s.push_str(&format!(
                "</a:gsLst><a:lin ang=\"{}\" scaled=\"1\"/></a:gradFill>",
                ang
            ));
            s
        }
    }
}

/// The node's background fill, or `<a:noFill/>` when it has none.
pub(crate) fn fill_or_none(style: &ComputedStyle) -> String {
    style
        .background
        .as_ref()
        .map(|bg| fill_xml(bg, style.opacity))
        .unwrap_or_else(|| NO_FILL.to_string())
}

pub(crate) fn no_fill_xml() -> String {
    NO_FILL.to_string()
}

/// `<p:bg>` element for a slide or layout root, or an empty string when it has no background.
pub(crate) fn background_xml(style: &ComputedStyle) -> String {
    style
        .background
        .as_ref()
        .map(|bg| {
            format!(
                "    <p:bg><p:bgPr>{}<a:effectLst/></p:bgPr></p:bg>\n",
                fill_xml(bg, 1.0)
            )
        })
        .unwrap_or_default()
}

pub(crate) fn line_xml(style: &ComputedStyle) -> String {
    if style.border_width > 0.0
        && let Some(c) = style.border_color
    {
        let w = pt_to_emu(style.border_width);
        return format!(
            "<a:ln w=\"{}\"><a:solidFill>{}</a:solidFill></a:ln>",
            w,
            color_xml(c, style.opacity)
        );
    }
    "<a:ln><a:noFill/></a:ln>".to_string()
}

pub(crate) fn effect_xml(style: &ComputedStyle) -> String {
    let Some(sh) = style.box_shadow else {
        return String::new();
    };
    let blur = pt_to_emu(sh.blur.max(0.0));
    let dist = pt_to_emu((sh.x * sh.x + sh.y * sh.y).sqrt());
    let dir_deg = sh.y.atan2(sh.x).to_degrees().rem_euclid(360.0);
    let dir = (dir_deg * 60000.0).round() as i32;
    format!(
        "<a:effectLst><a:outerShdw blurRad=\"{}\" dist=\"{}\" dir=\"{}\" algn=\"tl\">{}</a:outerShdw></a:effectLst>",
        blur,
        dist,
        dir,
        color_xml(sh.color, style.opacity)
    )
}

pub(crate) fn prst_geom_xml(prst: &str, radius_pt: f32, width: f32, height: f32) -> String {
    if prst == "roundRect" {
        let min_side = width.min(height).max(1.0);
        let adj = ((radius_pt / min_side).clamp(0.0, 0.5) * 100000.0).round() as i32;
        format!(
            "<a:prstGeom prst=\"roundRect\"><a:avLst><a:gd name=\"adj\" fmla=\"val {}\"/></a:avLst></a:prstGeom>",
            adj
        )
    } else {
        format!("<a:prstGeom prst=\"{}\"><a:avLst/></a:prstGeom>", prst)
    }
}

/// The `lIns tIns rIns bIns` attribute run for `<a:bodyPr>`, from the node's padding.
pub(crate) fn body_insets_attrs(style: &ComputedStyle) -> String {
    format!(
        "lIns=\"{}\" tIns=\"{}\" rIns=\"{}\" bIns=\"{}\"",
        pt_to_emu(style.padding.left),
        pt_to_emu(style.padding.top),
        pt_to_emu(style.padding.right),
        pt_to_emu(style.padding.bottom)
    )
}

/// A complete `<p:sp>` element. `body` is a pre-rendered `<p:txBody>` (or empty).
pub(crate) fn sp_xml(id: u32, name: &str, text_box: bool, sp_pr: &str, body: &str) -> String {
    let c_nv_sp_pr = if text_box {
        "<p:cNvSpPr txBox=\"1\"/>"
    } else {
        "<p:cNvSpPr/>"
    };
    format!(
        "      <p:sp>\n        <p:nvSpPr><p:cNvPr id=\"{id}\" name=\"{name}\"/>{c_nv_sp_pr}<p:nvPr/></p:nvSpPr>\n        <p:spPr>{sp_pr}</p:spPr>\n{body}      </p:sp>\n",
        name = xml_escape(name),
    )
}

/// Opening tag of a `<p:grpSp>` whose child coordinate space equals its own extents.
pub(crate) fn group_open_xml(id: u32, name: &str, x: i64, y: i64, cx: i64, cy: i64) -> String {
    format!(
        "      <p:grpSp>\n        <p:nvGrpSpPr><p:cNvPr id=\"{id}\" name=\"{}\"/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr>\n        <p:grpSpPr><a:xfrm><a:off x=\"{x}\" y=\"{y}\"/><a:ext cx=\"{cx}\" cy=\"{cy}\"/><a:chOff x=\"{x}\" y=\"{y}\"/><a:chExt cx=\"{cx}\" cy=\"{cy}\"/></a:xfrm></p:grpSpPr>\n",
        xml_escape(name)
    )
}

/// `<a:prstGeom>` for a plain rectangle.
pub(crate) const RECT_GEOM: &str = "<a:prstGeom prst=\"rect\"><a:avLst/></a:prstGeom>";

/// The node's `id` attribute, falling back to `fallback` when unset.
pub(crate) fn node_name<'a>(ln: &'a LayoutNode, fallback: &'a str) -> &'a str {
    ln.node.id.as_deref().unwrap_or(fallback)
}
