//! Box and preset-geometry shapes, plus the per-side border lines drawn around them.

use presentlib_ir::units::pt_to_emu;
use presentlib_ir::{RichSpan, ShapeKind};
use presentlib_layout::LayoutNode;
use presentlib_xml::El;

use crate::text_body::build_tx_body;
use presentlib_pptx_core::SlideEmitter;
use presentlib_pptx_core::drawingml::{
    effect_xml, embed_background_fill, fill_or_none, line_xml, no_fill_xml, node_name,
    object_properties, prst_geom_xml, rounded_custom_geom, shape_with_properties, solid_line_xml,
    sp_xml, styled_line_xml, xfrm_xml,
};

/// Rotation (in 60000ths of a degree) that turns a right brace into an up-pointing brace.
const BRACE_UP_ROT: i32 = 16_200_000;
/// Rotation that turns a right brace into a down-pointing brace.
const BRACE_DOWN_ROT: i32 = 5_400_000;
/// Minimum corner radius (pt) applied to rounded preset shapes.
const MIN_SHAPE_RADIUS_PT: f32 = 6.0;
/// Stroke width (pt) for braces that define no border of their own.
const BRACE_DEFAULT_STROKE_PT: f32 = 1.5;

pub(super) fn box_geometry(ln: &LayoutNode) -> String {
    rounded_custom_geom(&ln.style, ln.rect).unwrap_or_else(|| {
        let preset = if ln.style.border_radius > 0.0 {
            "roundRect"
        } else {
            "rect"
        };
        prst_geom_xml(
            preset,
            ln.style.border_radius,
            ln.rect.width,
            ln.rect.height,
        )
    })
}

fn is_brace(kind: ShapeKind) -> bool {
    matches!(
        kind,
        ShapeKind::BraceLeft | ShapeKind::BraceRight | ShapeKind::BraceUp | ShapeKind::BraceDown
    )
}

fn preset_name(kind: ShapeKind) -> &'static str {
    match kind {
        ShapeKind::Rect => "rect",
        ShapeKind::Rounded => "roundRect",
        ShapeKind::Ellipse | ShapeKind::Circle => "ellipse",
        ShapeKind::Chevron => "chevron",
        ShapeKind::Pentagon => "homePlate",
        ShapeKind::Arrow => "rightArrow",
        ShapeKind::Triangle => "triangle",
        ShapeKind::Diamond => "diamond",
        ShapeKind::Line => "line",
        ShapeKind::BraceLeft => "leftBrace",
        ShapeKind::BraceRight | ShapeKind::BraceUp | ShapeKind::BraceDown => "rightBrace",
    }
}

/// Up/down braces are right braces rotated about the node centre, so swap width and height.
fn rotated_brace_xfrm(ln: &LayoutNode, kind: ShapeKind) -> String {
    let rot = if kind == ShapeKind::BraceUp {
        BRACE_UP_ROT
    } else {
        BRACE_DOWN_ROT
    };
    let cx = ln.rect.x + ln.rect.width * 0.5;
    let cy = ln.rect.y + ln.rect.height * 0.5;
    let rx = cx - ln.rect.height * 0.5;
    let ry = cy - ln.rect.width * 0.5;
    El::new("a:xfrm")
        .attr("rot", rot)
        .child(
            El::new("a:off")
                .attr("x", pt_to_emu(rx))
                .attr("y", pt_to_emu(ry)),
        )
        .child(
            El::new("a:ext")
                .attr("cx", pt_to_emu(ln.rect.height.max(1.0)))
                .attr("cy", pt_to_emu(ln.rect.width.max(1.0))),
        )
        .to_xml()
}

fn geom_xfrm(ln: &LayoutNode, kind: ShapeKind) -> String {
    match kind {
        ShapeKind::BraceUp | ShapeKind::BraceDown => rotated_brace_xfrm(ln, kind),
        _ => xfrm_xml(ln),
    }
}

fn geom_fill(ln: &LayoutNode, kind: ShapeKind) -> String {
    if is_brace(kind) || kind == ShapeKind::Line {
        no_fill_xml()
    } else {
        fill_or_none(&ln.style)
    }
}

fn geom_line(ln: &LayoutNode, kind: ShapeKind) -> String {
    if is_brace(kind) && ln.style.border_width <= 0.0 {
        let clr = ln.style.border_color.unwrap_or(ln.style.color);
        solid_line_xml(BRACE_DEFAULT_STROKE_PT, clr, ln.style.opacity)
    } else {
        line_xml(&ln.style)
    }
}

pub fn emit_box_shape(em: &mut SlideEmitter<'_>, id: u32, ln: &LayoutNode) {
    let bg_img_fill =
        embed_background_fill(ln, ln.style.opacity, em.base_dir, em.parts, &mut em.rels);
    let sp_pr = format!(
        "{xfrm}{geom}{fill}{line}{eff}",
        xfrm = xfrm_xml(ln),
        geom = box_geometry(ln),
        fill = bg_img_fill.unwrap_or_else(|| fill_or_none(&ln.style)),
        line = line_xml(&ln.style),
        eff = effect_xml(&ln.style),
    );
    let name = node_name(ln, &ln.node.tag);
    let props = if ln.node.grouped {
        El::new("p:cNvPr").attr("id", id).attr("name", name)
    } else {
        object_properties(id, name, &ln.node)
    };
    em.out.push_str(&shape_with_properties(
        props,
        false,
        ln.placeholder_match.as_ref(),
        &sp_pr,
        "",
    ));
    emit_side_borders(em, ln);
}

pub fn emit_side_borders(em: &mut SlideEmitter<'_>, ln: &LayoutNode) {
    let borders = ln.style.resolved_borders();
    if borders.is_uniform() || !borders.has_any() {
        return;
    }
    let r = ln.rect;
    let edges = [
        (borders.top, r.x, r.y, r.width, 0.0),
        (borders.right, r.x + r.width, r.y, 0.0, r.height),
        (borders.bottom, r.x, r.y + r.height, r.width, 0.0),
        (borders.left, r.x, r.y, 0.0, r.height),
    ];
    for (side_opt, x, y, w, h) in edges {
        let Some(side) = side_opt else {
            continue;
        };
        let sid = em.alloc_id();
        let xfrm = El::new("a:xfrm")
            .child(
                El::new("a:off")
                    .attr("x", pt_to_emu(x))
                    .attr("y", pt_to_emu(y)),
            )
            .child(
                El::new("a:ext")
                    .attr("cx", pt_to_emu(w.max(0.0)))
                    .attr("cy", pt_to_emu(h.max(0.0))),
            )
            .to_xml();
        let geom = r#"<a:prstGeom prst="line"><a:avLst/></a:prstGeom>"#;
        let line = styled_line_xml(side.width, side.color, side.style, ln.style.opacity);
        let sp_pr = format!("{xfrm}{geom}{line}");
        em.out
            .push_str(&sp_xml(sid, "border-side", false, &sp_pr, ""));
    }
}

pub fn emit_geom_shape(
    em: &mut SlideEmitter<'_>,
    id: u32,
    ln: &LayoutNode,
    kind: ShapeKind,
    label: Option<&[Vec<RichSpan>]>,
) {
    let sp_pr = format!(
        "{xfrm}{geom}{fill}{line}{eff}",
        xfrm = geom_xfrm(ln, kind),
        geom = if matches!(kind, ShapeKind::Rect | ShapeKind::Rounded)
            && let Some(custom) = rounded_custom_geom(&ln.style, ln.rect)
        {
            custom
        } else {
            prst_geom_xml(
                preset_name(kind),
                ln.style.border_radius.max(MIN_SHAPE_RADIUS_PT),
                ln.rect.width,
                ln.rect.height,
            )
        },
        fill = geom_fill(ln, kind),
        line = geom_line(ln, kind),
        eff = effect_xml(&ln.style),
    );
    let body = label
        .map(|paras| {
            build_tx_body(
                em,
                ln,
                paras,
                ln.style
                    .white_space
                    .is_none_or(presentlib_style::WhiteSpace::wraps),
            )
        })
        .unwrap_or_default();
    em.out.push_str(&shape_with_properties(
        object_properties(id, node_name(ln, "shape"), &ln.node),
        false,
        ln.placeholder_match.as_ref(),
        &sp_pr,
        &body,
    ));
}
