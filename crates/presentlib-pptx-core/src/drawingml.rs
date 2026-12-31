//! DrawingML fragment builders shared by every shape emitter.

use crate::parts::{PackageParts, SlideRel, add_rel, office_rel_type};
use presentlib_ir::units::{OOXML_ANGLE_UNITS_PER_DEG, OOXML_PCT_UNITS, pt_to_emu};
use presentlib_ir::{AssetSource, Color, GradientCorner, GradientKind, ImageFit, Length};
use presentlib_layout::{
    LayoutNode, PlaceholderMatch, Rect, fit_background_image, image_dimensions_from_bytes,
};
use presentlib_style::{Background, BorderStyle, ComputedStyle};
use presentlib_xml::El;

/// Alpha below which a color is treated as fully opaque.
/// Smallest width/height (pt) given to a chart, diagram or table graphic frame.
pub const MIN_FRAME_EXTENT_PT: f32 = 10.0;
/// Alpha below which a color is treated as fully opaque.
const OPAQUE_EPSILON: f32 = 0.005;
/// DrawingML angle unit: 60,000ths of a degree.
const ANGLE_UNITS_PER_DEG: f32 = OOXML_ANGLE_UNITS_PER_DEG;
/// DrawingML percentage unit: 100,000ths.
const PCT_UNITS: f32 = OOXML_PCT_UNITS;

/// `<a:noFill/>`
fn no_fill_el() -> El {
    El::new("a:noFill")
}

pub fn xfrm_xml(ln: &LayoutNode) -> String {
    xfrm_xml_at(ln, ln.rect)
}

/// `<a:xfrm>` for a shape, or nothing when the shape is a template placeholder laid out in the
/// frame its layout gives it, so PowerPoint keeps inheriting the layout's position and size.
pub fn shape_xfrm_xml(ln: &LayoutNode) -> String {
    let inherits = ln
        .placeholder_match
        .as_ref()
        .is_some_and(|ph| ph.inherits_frame(ln.rect))
        && ln.style.rotate_deg.abs() <= 0.01
        && !ln.style.flip_v;
    if inherits {
        String::new()
    } else {
        xfrm_xml(ln)
    }
}

pub fn xfrm_xml_at(ln: &LayoutNode, rect: Rect) -> String {
    let x = pt_to_emu(rect.x);
    let y = pt_to_emu(rect.y);
    let cx = pt_to_emu(rect.width.max(1.0));
    let cy = pt_to_emu(rect.height.max(1.0));
    let rot = (ln.style.rotate_deg.abs() > 0.01)
        .then(|| (ln.style.rotate_deg * ANGLE_UNITS_PER_DEG).round() as i32);
    El::new("a:xfrm")
        .attr_opt("rot", rot)
        .attr_opt("flipV", ln.style.flip_v.then_some(1))
        .child(El::new("a:off").attr("x", x).attr("y", y))
        .child(El::new("a:ext").attr("cx", cx).attr("cy", cy))
        .to_xml()
}

/// `<a:schemeClr>` for a colour linked to a theme slot, `<a:srgbClr>` otherwise, with its alpha.
pub fn color_el(c: Color, extra_opacity: f32) -> El {
    let alpha = (c.a * extra_opacity).clamp(0.0, 1.0);
    let el = match c.theme {
        Some(slot) => El::new("a:schemeClr").attr("val", slot.scheme_val()),
        None => El::new("a:srgbClr").attr("val", c.to_ooxml_hex()),
    };
    if (alpha - 1.0).abs() < OPAQUE_EPSILON {
        el
    } else {
        el.child(El::new("a:alpha").attr("val", (alpha * PCT_UNITS).round() as i32))
    }
}

pub fn color_xml(c: Color, extra_opacity: f32) -> String {
    color_el(c, extra_opacity).to_xml()
}

pub fn fill_xml(bg: &Background, opacity: f32) -> String {
    fill_xml_for_rect(bg, opacity, None)
}

/// Like [`fill_xml`], resolving CSS corner keywords against a shape's final dimensions.
pub fn fill_xml_for_rect(bg: &Background, opacity: f32, rect: Option<Rect>) -> String {
    match bg {
        Background::Solid(c) => El::new("a:solidFill").child(color_el(*c, opacity)).to_xml(),
        Background::Gradient(g) => {
            let stops = g.stops.iter().map(|stop| {
                El::new("a:gs")
                    .attr("pos", (stop.pos * PCT_UNITS).round() as i32)
                    .child(color_el(stop.color, opacity))
            });
            let mut gf = El::new("a:gradFill").child(El::new("a:gsLst").children(stops));
            gf = match g.kind {
                GradientKind::Linear => {
                    // CSS 0deg = bottom-to-top (270 in OOXML), 90deg = left-to-right (0 in OOXML), 180deg = top-to-bottom (90 in OOXML)
                    let angle = g.corner.map_or(g.angle, |corner| {
                        let (width, height) = rect
                            .map(|r| (r.width, r.height))
                            .filter(|(w, h)| *w > 0.0 && *h > 0.0)
                            .unwrap_or((1.0, 1.0));
                        let ux = height * corner_x(corner);
                        let uy = width * corner_y(corner);
                        // CSS angles are measured clockwise from up: atan2(dx, -dy).
                        ux.atan2(-uy).to_degrees().rem_euclid(360.0)
                    });
                    let ooxml_deg = (angle - 90.0).rem_euclid(360.0);
                    let ang = (ooxml_deg * ANGLE_UNITS_PER_DEG).round() as i32;
                    gf.child(El::new("a:lin").attr("ang", ang).attr("scaled", 1))
                }
                GradientKind::Radial { cx, cy } => {
                    let l = (cx.clamp(0.0, 1.0) * PCT_UNITS).round() as i32;
                    let t = (cy.clamp(0.0, 1.0) * PCT_UNITS).round() as i32;
                    let r = ((1.0 - cx).clamp(0.0, 1.0) * PCT_UNITS).round() as i32;
                    let b = ((1.0 - cy).clamp(0.0, 1.0) * PCT_UNITS).round() as i32;
                    gf.child(
                        El::new("a:path").attr("path", "circle").child(
                            El::new("a:fillToRect")
                                .attr("l", l)
                                .attr("t", t)
                                .attr("r", r)
                                .attr("b", b),
                        ),
                    )
                }
            };
            gf.to_xml()
        }
    }
}

fn corner_x(corner: GradientCorner) -> f32 {
    match corner {
        GradientCorner::TopLeft | GradientCorner::BottomLeft => -1.0,
        GradientCorner::TopRight | GradientCorner::BottomRight => 1.0,
    }
}

fn corner_y(corner: GradientCorner) -> f32 {
    match corner {
        GradientCorner::TopLeft | GradientCorner::TopRight => -1.0,
        GradientCorner::BottomLeft | GradientCorner::BottomRight => 1.0,
    }
}

/// Embed and position a CSS background image in its node's laid-out box.
pub fn embed_background_fill(
    node: &LayoutNode,
    opacity: f32,
    assets: AssetSource<'_>,
    parts: &mut PackageParts,
    rels: &mut Vec<SlideRel>,
) -> Option<String> {
    let image = node
        .style
        .background_image
        .as_ref()
        .filter(|image| !image.src.is_empty())?;
    let part = parts.embed_image(assets, &image.src)?;
    let rid = add_rel(rels, office_rel_type("image"), part.slide_target(), false);
    let dims = image_dimensions_from_bytes(&part.bytes, &image.src);
    Some(blip_fill_xml(
        &rid,
        image.fit,
        node.style.background_position,
        opacity,
        node.rect,
        dims,
    ))
}

fn blip_fill_xml(
    rid: &str,
    fit: ImageFit,
    position: [Length; 2],
    opacity: f32,
    rect: Rect,
    dims: Option<(u32, u32)>,
) -> String {
    let mut blip = El::new("a:blip").attr("r:embed", rid);
    if (opacity - 1.0).abs() >= OPAQUE_EPSILON {
        let amt = (opacity.clamp(0.0, 1.0) * PCT_UNITS).round() as i32;
        blip = blip.child(El::new("a:alphaModFix").attr("amt", amt));
    }

    let mut fill = El::new("a:blipFill")
        .attr("dpi", 0)
        .attr("rotWithShape", 1)
        .child(blip);
    let mut source_crop = None;
    let mut destination_crop = None;
    if let Some((width, height)) = dims
        && width > 0
        && height > 0
        && rect.width > 0.0
        && rect.height > 0.0
    {
        let image_rect = fit_background_image(rect, (width, height), fit, position);
        let visible_left = image_rect.x.max(rect.x);
        let visible_top = image_rect.y.max(rect.y);
        let visible_right = (image_rect.x + image_rect.width).min(rect.x + rect.width);
        let visible_bottom = (image_rect.y + image_rect.height).min(rect.y + rect.height);
        if visible_right > visible_left && visible_bottom > visible_top {
            let source = [
                (visible_top - image_rect.y) / image_rect.height,
                (image_rect.x + image_rect.width - visible_right) / image_rect.width,
                (image_rect.y + image_rect.height - visible_bottom) / image_rect.height,
                (visible_left - image_rect.x) / image_rect.width,
            ];
            if source.iter().any(|value| value.abs() > f32::EPSILON) {
                source_crop = Some(source);
            }
            let destination = [
                (visible_top - rect.y) / rect.height,
                (rect.x + rect.width - visible_right) / rect.width,
                (rect.y + rect.height - visible_bottom) / rect.height,
                (visible_left - rect.x) / rect.width,
            ];
            if destination.iter().any(|value| value.abs() > f32::EPSILON) {
                destination_crop = Some(destination);
            }
        } else {
            destination_crop = Some([1.0; 4]);
        }
    }
    if let Some([top, right, bottom, left]) = source_crop {
        fill = fill.child(percent_rect("a:srcRect", [top, right, bottom, left]));
    }
    let dest = destination_crop.map_or_else(
        || El::new("a:fillRect"),
        |crop| percent_rect("a:fillRect", crop),
    );
    fill.child(El::new("a:stretch").child(dest)).to_xml()
}

fn percent_rect(tag: &'static str, [top, right, bottom, left]: [f32; 4]) -> El {
    El::new(tag)
        .attr("l", (left.clamp(0.0, 1.0) * PCT_UNITS).round() as i32)
        .attr("t", (top.clamp(0.0, 1.0) * PCT_UNITS).round() as i32)
        .attr("r", (right.clamp(0.0, 1.0) * PCT_UNITS).round() as i32)
        .attr("b", (bottom.clamp(0.0, 1.0) * PCT_UNITS).round() as i32)
}

/// The node's background fill, or `<a:noFill/>` when it has none.
pub fn fill_or_none(style: &ComputedStyle) -> String {
    style
        .background
        .as_ref()
        .map(|bg| fill_xml(bg, style.opacity))
        .unwrap_or_else(no_fill_xml)
}

/// The node's fill resolved using its final layout dimensions.
pub fn fill_or_none_for_node(node: &LayoutNode) -> String {
    node.style
        .background
        .as_ref()
        .map(|bg| fill_xml_for_rect(bg, node.style.opacity, Some(node.rect)))
        .unwrap_or_else(no_fill_xml)
}

pub fn no_fill_xml() -> String {
    no_fill_el().to_xml()
}

/// `<p:bg>` element for a slide or layout root, or an empty string when it has no background.
pub fn background_xml(style: &ComputedStyle) -> String {
    background_xml_for_rect(style, None)
}

pub fn background_xml_for_rect(style: &ComputedStyle, rect: Option<Rect>) -> String {
    style
        .background
        .as_ref()
        .map(|bg| {
            let bg_pr = El::new("p:bgPr")
                .raw(fill_xml_for_rect(bg, 1.0, rect))
                .child(El::new("a:effectLst"));
            format!("    {}\n", El::new("p:bg").child(bg_pr))
        })
        .unwrap_or_default()
}

pub fn prst_dash_el(style: BorderStyle) -> Option<El> {
    match style {
        BorderStyle::Solid => None,
        BorderStyle::Dashed => Some(El::new("a:prstDash").attr("val", "dash")),
        BorderStyle::Dotted => Some(El::new("a:prstDash").attr("val", "sysDot")),
    }
}

/// `<a:ln w="…"><a:solidFill>…</a:solidFill></a:ln>` for a stroke of `width_pt` in `color`.
pub fn solid_line_xml(width_pt: f32, color: Color, opacity: f32) -> String {
    styled_line_xml(width_pt, color, BorderStyle::Solid, opacity)
}

pub fn styled_line_xml(
    width_pt: f32,
    color: Color,
    border_style: BorderStyle,
    opacity: f32,
) -> String {
    El::new("a:ln")
        .attr("w", pt_to_emu(width_pt))
        .child(El::new("a:solidFill").child(color_el(color, opacity)))
        .child_opt(prst_dash_el(border_style))
        .to_xml()
}

pub fn line_xml(style: &ComputedStyle) -> String {
    let borders = style.resolved_borders();
    if let Some(side) = borders.shared_base_border() {
        return styled_line_xml(side.width, side.color, side.style, style.opacity);
    }
    El::new("a:ln").child(no_fill_el()).to_xml()
}

pub fn effect_xml(style: &ComputedStyle) -> String {
    if style.box_shadow.is_none() && style.inner_shadow.is_none() {
        return String::new();
    }
    let shadow = |tag, sh: presentlib_ir::Shadow| {
        let direction = sh.y.atan2(sh.x).to_degrees().rem_euclid(360.0);
        El::new(tag)
            .attr("blurRad", pt_to_emu(sh.blur.max(0.0)))
            .attr("dist", pt_to_emu(sh.x.hypot(sh.y)))
            .attr("dir", (direction * ANGLE_UNITS_PER_DEG).round() as i32)
            .child(color_el(sh.color, style.opacity))
    };
    El::new("a:effectLst")
        .child_opt(style.inner_shadow.map(|sh| shadow("a:innerShdw", sh)))
        .child_opt(
            style
                .box_shadow
                .map(|sh| shadow("a:outerShdw", sh).attr("algn", "tl")),
        )
        .to_xml()
}

/// Write an editable custom geometry for CSS corner radii.
pub fn rounded_custom_geom(style: &ComputedStyle, rect: Rect) -> Option<String> {
    use presentlib_layout::{RoundedPathStep, rounded_path};

    let local = Rect {
        x: 0.0,
        y: 0.0,
        ..rect
    };
    let steps = rounded_path(local, style)?;
    let w = pt_to_emu(rect.width.max(1.0));
    let h = pt_to_emu(rect.height.max(1.0));
    let point = |(x, y)| {
        El::new("a:pt")
            .attr("x", pt_to_emu(x))
            .attr("y", pt_to_emu(y))
    };
    let path = El::new("a:path")
        .attr("w", w)
        .attr("h", h)
        .children(steps.into_iter().map(|step| match step {
            RoundedPathStep::Move(p) => El::new("a:moveTo").child(point(p)),
            RoundedPathStep::Line(p) => El::new("a:lnTo").child(point(p)),
            RoundedPathStep::Cubic(p1, p2, p3) => {
                El::new("a:cubicBezTo").children([point(p1), point(p2), point(p3)])
            }
            RoundedPathStep::Close => El::new("a:close"),
        }));
    let connection_points = [
        ("hc", "t", "16200000"),
        ("l", "vc", "10800000"),
        ("hc", "b", "5400000"),
        ("r", "vc", "0"),
    ];
    let sites = El::new("a:cxnLst").children(connection_points.into_iter().map(|(x, y, angle)| {
        El::new("a:cxn")
            .attr("ang", angle)
            .child(El::new("a:pos").attr("x", x).attr("y", y))
    }));
    Some(
        El::new("a:custGeom")
            .child(El::new("a:avLst"))
            .child(El::new("a:gdLst"))
            .child(El::new("a:ahLst"))
            .child(sites)
            .child(
                El::new("a:rect")
                    .attr("l", "l")
                    .attr("t", "t")
                    .attr("r", "r")
                    .attr("b", "b"),
            )
            .child(El::new("a:pathLst").child(path))
            .to_xml(),
    )
}

pub fn prst_geom_xml(prst: &str, radius_pt: f32, width: f32, height: f32) -> String {
    let av_lst = if prst == "roundRect" {
        let min_side = width.min(height).max(1.0);
        let adj = ((radius_pt / min_side).clamp(0.0, 0.5) * PCT_UNITS).round() as i32;
        El::new("a:avLst").child(
            El::new("a:gd")
                .attr("name", "adj")
                .attr("fmla", format!("val {adj}")),
        )
    } else {
        El::new("a:avLst")
    };
    El::new("a:prstGeom")
        .attr("prst", prst)
        .child(av_lst)
        .to_xml()
}

/// Text-body insets in EMU, from a node's padding.
#[derive(Clone, Copy)]
pub struct Insets {
    pub left: i64,
    pub top: i64,
    pub right: i64,
    pub bottom: i64,
}

impl Insets {
    pub fn of(style: &ComputedStyle) -> Self {
        Self {
            left: pt_to_emu(style.padding.left),
            top: pt_to_emu(style.padding.top),
            right: pt_to_emu(style.padding.right),
            bottom: pt_to_emu(style.padding.bottom),
        }
    }
}

/// Nonvisual drawing properties for an authored object.
pub fn object_properties(id: u32, name: &str, node: &presentlib_ir::Node) -> El {
    object_properties_with_layout(id, name, node, None, false)
}

/// Presentlib records authored absolute layout in the DrawingML extension list.
pub const ABSOLUTE_LAYOUT_EXT_URI: &str = "{4C26FD85-7D7E-4C8A-8B3B-CC9F8C1E7AC0}";

pub(crate) fn object_properties_with_layout(
    id: u32,
    name: &str,
    node: &presentlib_ir::Node,
    link: Option<El>,
    absolute: bool,
) -> El {
    let name = node
        .morph_id()
        .map_or(std::borrow::Cow::Borrowed(name), |id| {
            std::borrow::Cow::Owned(format!("!!{id}"))
        });
    let decorative = node.is_decorative();
    let props = El::new("p:cNvPr")
        .attr("id", id)
        .attr("name", name)
        .attr_opt("descr", (!decorative).then(|| node.alt_text()).flatten())
        .child_opt(link);
    if !decorative && !absolute {
        return props;
    }
    props.child(
        El::new("a:extLst")
            .child_opt(decorative.then(|| {
                El::new("a:ext")
                    .attr("uri", "{C183D7F6-B498-43B3-948B-1728B52AA6E4}")
                    .child(
                        El::new("adec:decorative")
                            .attr(
                                "xmlns:adec",
                                "http://schemas.microsoft.com/office/drawing/2017/decorative",
                            )
                            .attr("val", "1"),
                    )
            }))
            .child_opt(absolute.then(|| {
                El::new("a:ext")
                    .attr("uri", ABSOLUTE_LAYOUT_EXT_URI)
                    .child(El::new("pl:absolute").attr("xmlns:pl", "https://presentlib.com/ooxml"))
            })),
    )
}

/// `<p:graphicFrame>` placing `graphic_data` (`<a:graphicData>` content) at `rect`.
pub fn graphic_frame_xml(
    id: u32,
    name: &str,
    rect: Rect,
    locks: Option<El>,
    graphic_data: El,
) -> String {
    graphic_frame_with_properties(
        El::new("p:cNvPr").attr("id", id).attr("name", name),
        rect,
        locks,
        graphic_data,
    )
}

pub fn graphic_frame_with_properties(
    props: El,
    rect: Rect,
    locks: Option<El>,
    graphic_data: El,
) -> String {
    graphic_frame_with_placeholder(props, rect, locks, graphic_data, None)
}

pub fn graphic_frame_with_placeholder(
    props: El,
    rect: Rect,
    locks: Option<El>,
    graphic_data: El,
    placeholder: Option<&PlaceholderMatch>,
) -> String {
    let x = pt_to_emu(rect.x);
    let y = pt_to_emu(rect.y);
    let cx = pt_to_emu(rect.width.max(MIN_FRAME_EXTENT_PT));
    let cy = pt_to_emu(rect.height.max(MIN_FRAME_EXTENT_PT));
    let nv = El::new("p:nvGraphicFramePr")
        .child(props)
        .child(El::new("p:cNvGraphicFramePr").child_opt(locks))
        .child(nv_pr_with_placeholder(placeholder));
    El::new("p:graphicFrame")
        .child(nv)
        .child(
            El::new("p:xfrm")
                .child(El::new("a:off").attr("x", x).attr("y", y))
                .child(El::new("a:ext").attr("cx", cx).attr("cy", cy)),
        )
        .child(El::new("a:graphic").child(graphic_data))
        .to_xml()
}

/// `<p:nvPr>`, optionally containing `<p:ph type="..." idx="..."/>` for corporate template placeholders.
pub fn nv_pr_with_placeholder(placeholder: Option<&PlaceholderMatch>) -> El {
    let Some(ph) = placeholder else {
        return El::new("p:nvPr");
    };
    let ph_el = El::new("p:ph")
        .attr_opt("type", ph.ph_type.as_deref())
        .attr_opt("idx", ph.ph_idx.as_deref());
    El::new("p:nvPr").child(ph_el)
}

/// A complete `<p:sp>` element. `body` is a pre-rendered `<p:txBody>` (or empty).
pub fn sp_xml(id: u32, name: &str, text_box: bool, sp_pr: &str, body: &str) -> String {
    shape_with_properties(
        El::new("p:cNvPr").attr("id", id).attr("name", name),
        text_box,
        None,
        sp_pr,
        body,
    )
}

pub fn shape_with_properties(
    props: El,
    text_box: bool,
    placeholder: Option<&PlaceholderMatch>,
    sp_pr: &str,
    body: &str,
) -> String {
    let mut c_nv_sp_pr = El::new("p:cNvSpPr");
    // PowerPoint writes placeholders without `txBox`: the layout slot says what the shape is.
    if text_box && placeholder.is_none() {
        c_nv_sp_pr = c_nv_sp_pr.attr("txBox", 1);
    }
    El::new("p:sp")
        .child(
            El::new("p:nvSpPr")
                .child(props)
                .child(c_nv_sp_pr)
                .child(nv_pr_with_placeholder(placeholder)),
        )
        .child(El::new("p:spPr").raw(sp_pr))
        .raw(body)
        .to_xml()
}

/// Opening tag of a `<p:grpSp>` spanning `rect`, whose child coordinate space equals its own
/// extents.
///
/// The element is left unclosed; close it with [`GROUP_CLOSE_XML`].
pub fn group_open_for_rect(props: El, rect: Rect) -> String {
    group_with_properties(
        props,
        pt_to_emu(rect.x),
        pt_to_emu(rect.y),
        pt_to_emu(rect.width.max(1.0)),
        pt_to_emu(rect.height.max(1.0)),
    )
}

/// Like [`group_open_for_rect`], with the group's extents given in EMU.
pub fn group_with_properties(props: El, x: i64, y: i64, cx: i64, cy: i64) -> String {
    group_with_transform(props, (x, y), (x, y), (cx, cy), (cx, cy), None)
}

pub fn group_open_for_layout(props: El, layout: &LayoutNode) -> String {
    let rect = layout.rect;
    let Some(rotation) = layout.group_rotation else {
        return group_open_for_rect(props, rect);
    };
    let (dx, dy) = rotation.offset;
    let angle = (rotation.degrees * ANGLE_UNITS_PER_DEG).round() as i32;
    let child_width = pt_to_emu(rect.width.max(1.0));
    let child_height = pt_to_emu(rect.height.max(1.0));
    let scale = rotation.scale;
    let width = pt_to_emu((rect.width * scale).max(1.0));
    let height = pt_to_emu((rect.height * scale).max(1.0));
    group_with_transform(
        props,
        (
            pt_to_emu(rect.x + dx - rect.width * (scale - 1.0) * 0.5),
            pt_to_emu(rect.y + dy - rect.height * (scale - 1.0) * 0.5),
        ),
        (pt_to_emu(rect.x), pt_to_emu(rect.y)),
        (width, height),
        (child_width, child_height),
        (angle != 0).then_some(angle),
    )
}

fn group_with_transform(
    props: El,
    (x, y): (i64, i64),
    (child_x, child_y): (i64, i64),
    (cx, cy): (i64, i64),
    (child_cx, child_cy): (i64, i64),
    angle: Option<i32>,
) -> String {
    let off = || El::new("a:off").attr("x", x).attr("y", y);
    let ext = || El::new("a:ext").attr("cx", cx).attr("cy", cy);
    let xfrm = El::new("a:xfrm")
        .attr_opt("rot", angle)
        .child(off())
        .child(ext())
        .child(El::new("a:chOff").attr("x", child_x).attr("y", child_y))
        .child(El::new("a:chExt").attr("cx", child_cx).attr("cy", child_cy));
    let nv = El::new("p:nvGrpSpPr")
        .child(props)
        .child(El::new("p:cNvGrpSpPr"))
        .child(El::new("p:nvPr"));
    let open = El::new("p:grpSp")
        .child(nv)
        .child(El::new("p:grpSpPr").child(xfrm))
        .to_xml();
    // Strip the closing tag so children can be appended before `GROUP_CLOSE_XML`.
    open.strip_suffix(GROUP_CLOSE_XML)
        .unwrap_or(&open)
        .to_string()
}

/// Closing tag matching [`group_open_for_rect`] and [`group_with_properties`].
pub const GROUP_CLOSE_XML: &str = "</p:grpSp>";

/// `<a:prstGeom>` for a plain rectangle.
pub const RECT_GEOM: &str = r#"<a:prstGeom prst="rect"><a:avLst/></a:prstGeom>"#;

/// The node's `id` attribute, falling back to `fallback` when unset.
pub fn node_name<'a>(ln: &'a LayoutNode, fallback: &'a str) -> &'a str {
    ln.node.id.as_deref().unwrap_or(fallback)
}
