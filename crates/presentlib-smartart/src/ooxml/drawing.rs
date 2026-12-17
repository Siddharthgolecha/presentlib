//! `ppt/diagrams/drawingN.xml` (+ optional `_rels/drawingN.xml.rels`) — the pre-rendered shapes.

use std::collections::HashMap;

use presentlib_ir::units::{pt_to_emu, pt_to_hundredths};
use presentlib_ir::{Color, HAlign, RichSpan, Theme, VAlign};
use presentlib_xml::El;

use super::{NS_A, NS_DGM, solid_fill, srgb};
use crate::deterministic_guid;
use crate::layout::{
    DiagramConnector, DiagramGeom, DiagramImage, DiagramShape, SmartArtLayoutResult,
};

const NS_DSP: &str = "http://schemas.microsoft.com/office/drawing/2008/diagram";
pub(super) const NS_R: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
const NS_PACKAGE_RELS: &str = "http://schemas.openxmlformats.org/package/2006/relationships";
const REL_TYPE_IMAGE: &str =
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/image";
const REL_TYPE_HYPERLINK: &str =
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/hyperlink";

/// Shape ids up to this value are reserved for the group root.
const FIRST_SHAPE_ID: u32 = 10;
const PICTURE_MODEL_SALT: u64 = 0x111A_6E00;
/// Minimum extents so zero-sized shapes remain selectable.
const MIN_EXTENT_PT: f32 = 4.0;
const MIN_CONNECTOR_WIDTH_PT: f32 = 0.75;
const MIN_STROKE_WIDTH_PT: f32 = 0.5;
/// DrawingML expresses ratios in 1/100000ths.
const RATIO_SCALE: f32 = presentlib_ir::units::OOXML_PCT_UNITS;
/// Chevron/home-plate arrow tip depth relative to the shape width and height.
const ARROW_TIP_WIDTH_RATIO: f32 = 0.14;
const ARROW_TIP_HEIGHT_RATIO: f32 = 0.45;
const ARROW_ADJ_MIN: f32 = 0.05;
const ROUND_RECT_ADJ_MAX: f32 = 0.5;
const TRAPEZOID_ADJ_MAX: f32 = 0.45;
/// Images with a corner radius at or below this stay square.
const MIN_IMAGE_RADIUS_PT: f32 = 0.5;
/// Below this opacity a fill gets an explicit alpha channel.
const OPAQUE_THRESHOLD: f32 = 0.999;
/// Extra text inset per point of requested text offset.
const TEXT_OFFSET_INSET_FACTOR: f32 = 1.5;
/// Chevron/home-plate presets already inset their text box by the tip depth.
const ARROW_TEXT_PAD_PT: f32 = 4.0;
const TITLE_SPACE_AFTER_HUNDREDTHS: u32 = 300;
const SHADOW_ALPHA: u32 = 22_000;
const SHADOW_DIRECTION: u32 = 5_400_000;
const GRADIENT_ANGLE: u32 = 5_400_000;
const LANG: &str = "en-US";

// ---------------------------------------------------------------------------
// Relationships
// ---------------------------------------------------------------------------

struct DrawingRel {
    rid: String,
    rel_type: &'static str,
    target: String,
    external: bool,
}

#[derive(Default)]
pub(super) struct DrawingRels {
    rels: Vec<DrawingRel>,
}

impl DrawingRels {
    pub(super) fn image(&mut self, target: &str) -> String {
        self.alloc(REL_TYPE_IMAGE, target, false)
    }

    fn alloc(&mut self, rel_type: &'static str, target: &str, external: bool) -> String {
        let rid = format!("rId{}", self.rels.len() + 1);
        self.rels.push(DrawingRel {
            rid: rid.clone(),
            rel_type,
            target: target.to_string(),
            external,
        });
        rid
    }

    fn hyperlink_click(&mut self, href: &str) -> El {
        let rid = self.alloc(REL_TYPE_HYPERLINK, href, true);
        El::new("a:hlinkClick").attr("r:id", rid)
    }

    pub(super) fn into_xml(self) -> Option<String> {
        if self.rels.is_empty() {
            return None;
        }
        let relationships = self.rels.into_iter().map(|rel| {
            El::new("Relationship")
                .attr("Id", rel.rid)
                .attr("Type", rel.rel_type)
                .attr("Target", rel.target)
                .attr_opt("TargetMode", rel.external.then_some("External"))
        });
        Some(
            El::new("Relationships")
                .attr("xmlns", NS_PACKAGE_RELS)
                .children(relationships)
                .to_document(),
        )
    }
}

// ---------------------------------------------------------------------------
// Drawing part
// ---------------------------------------------------------------------------

pub(super) fn build_drawing_xml(
    layout: &SmartArtLayoutResult,
    media_targets: &HashMap<String, String>,
    theme: &Theme,
) -> (String, Option<String>) {
    let mut rels = DrawingRels::default();
    let mut shapes: Vec<El> = Vec::new();
    let mut sp_id = FIRST_SHAPE_ID;

    for connector in &layout.connectors {
        sp_id += 1;
        shapes.extend(connector_shape(sp_id, connector));
    }

    for shape in &layout.shapes {
        sp_id += 1;
        shapes.push(diagram_shape(sp_id, shape, &mut rels, theme));
        if let Some(image) = &shape.image
            && let Some(target) = media_targets.get(&image.src)
        {
            sp_id += 1;
            let rid = rels.alloc(REL_TYPE_IMAGE, target, false);
            shapes.push(picture_shape(sp_id, image, &rid));
        }
    }

    let group_properties = El::new("dsp:nvGrpSpPr")
        .child(El::new("dsp:cNvPr").attr("id", 0).attr("name", ""))
        .child(El::new("dsp:cNvGrpSpPr"));
    let sp_tree = El::new("dsp:spTree")
        .child(group_properties)
        .child(El::new("dsp:grpSpPr"))
        .children(shapes);
    let drawing = El::new("dsp:drawing")
        .attr("xmlns:dgm", NS_DGM)
        .attr("xmlns:dsp", NS_DSP)
        .attr("xmlns:a", NS_A)
        .attr("xmlns:r", NS_R)
        .child(sp_tree);

    (drawing.to_document(), rels.into_xml())
}

/// Position and size of a shape in points.
#[derive(Clone, Copy)]
struct Frame {
    x: f32,
    y: f32,
    w: f32,
    h: f32,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Flip {
    None,
    Vertical,
}

fn xfrm(flip: Flip, frame: Frame) -> El {
    El::new("a:xfrm")
        .attr_opt("flipV", (flip == Flip::Vertical).then_some(1))
        .child(
            El::new("a:off")
                .attr("x", pt_to_emu(frame.x))
                .attr("y", pt_to_emu(frame.y)),
        )
        .child(
            El::new("a:ext")
                .attr("cx", pt_to_emu(frame.w.max(MIN_EXTENT_PT)))
                .attr("cy", pt_to_emu(frame.h.max(MIN_EXTENT_PT))),
        )
}

fn ratio_to_adj(ratio: f32, min: f32, max: f32) -> i64 {
    (ratio.clamp(min, max) * RATIO_SCALE).round() as i64
}

/// `<a:prstGeom prst="…">` with an optional single `adj` guide.
fn preset_geometry(prst: &'static str, adj: Option<i64>) -> El {
    let mut av_lst = El::new("a:avLst");
    if let Some(adj) = adj {
        av_lst = av_lst.child(
            El::new("a:gd")
                .attr("name", "adj")
                .attr("fmla", format!("val {adj}")),
        );
    }
    El::new("a:prstGeom").attr("prst", prst).child(av_lst)
}

fn round_rect_geometry(radius_pt: f32, w: f32, h: f32) -> El {
    preset_geometry("roundRect", Some(round_rect_adj(radius_pt, w, h)))
}

fn round_rect_adj(radius_pt: f32, w: f32, h: f32) -> i64 {
    ratio_to_adj(radius_pt / w.min(h).max(1.0), 0.0, ROUND_RECT_ADJ_MAX)
}

/// Tip depth of a chevron or home-plate step `w` × `h` points, as its `adj` guide: 1/100,000ths of
/// the shorter side.
pub(super) fn arrow_tip_adj(w: f32, h: f32) -> i64 {
    let tip = (w * ARROW_TIP_WIDTH_RATIO).min(h * ARROW_TIP_HEIGHT_RATIO);
    let min_dim = w.min(h).max(1.0);
    ratio_to_adj(tip / min_dim, ARROW_ADJ_MIN, ROUND_RECT_ADJ_MAX)
}

fn shape_geometry(shape: &DiagramShape) -> El {
    let (preset, adjustment) = native_preset(shape.geom, shape.w, shape.h);
    preset_geometry(preset, adjustment)
}

pub(super) fn native_preset(geometry: DiagramGeom, w: f32, h: f32) -> (&'static str, Option<i64>) {
    match geometry {
        DiagramGeom::Rect => ("rect", None),
        DiagramGeom::RoundRect { radius_pt } => {
            ("roundRect", Some(round_rect_adj(radius_pt, w, h)))
        }
        DiagramGeom::Chevron => ("chevron", Some(arrow_tip_adj(w, h))),
        DiagramGeom::HomePlate => ("homePlate", Some(arrow_tip_adj(w, h))),
        DiagramGeom::Ellipse => ("ellipse", None),
        DiagramGeom::Triangle | DiagramGeom::InvertedTriangle => ("triangle", None),
        DiagramGeom::Trapezoid {
            top_inset_ratio: inset,
        }
        | DiagramGeom::InvertedTrapezoid {
            bottom_inset_ratio: inset,
        } => {
            let scale = w / w.min(h).max(1.0);
            (
                "trapezoid",
                Some(ratio_to_adj(inset * scale, 0.0, TRAPEZOID_ADJ_MAX * scale)),
            )
        }
        DiagramGeom::RightArrow => ("rightArrow", None),
    }
}

fn shape_flip(geom: DiagramGeom) -> Flip {
    match geom {
        DiagramGeom::InvertedTriangle | DiagramGeom::InvertedTrapezoid { .. } => Flip::Vertical,
        _ => Flip::None,
    }
}

fn shape_fill(shape: &DiagramShape) -> El {
    if let Some((top, bottom)) = shape.fill_gradient {
        let stops = El::new("a:gsLst")
            .child(El::new("a:gs").attr("pos", 0).child(srgb(top)))
            .child(
                El::new("a:gs")
                    .attr("pos", RATIO_SCALE as u32)
                    .child(srgb(bottom)),
            );
        let direction = El::new("a:lin")
            .attr("ang", GRADIENT_ANGLE)
            .attr("scaled", 1);
        return El::new("a:gradFill").child(stops).child(direction);
    }
    let mut color = srgb(shape.fill);
    if shape.fill_opacity < OPAQUE_THRESHOLD {
        let alpha = (shape.fill_opacity.clamp(0.0, 1.0) * RATIO_SCALE).round() as i64;
        color = color.child(El::new("a:alpha").attr("val", alpha));
    }
    El::new("a:solidFill").child(color)
}

fn outline(stroke: Option<(Color, f32)>) -> El {
    match stroke {
        Some((color, width)) => El::new("a:ln")
            .attr("w", pt_to_emu(width.max(MIN_STROKE_WIDTH_PT)))
            .child(solid_fill(color)),
        None => El::new("a:ln").child(El::new("a:noFill")),
    }
}

fn shadow_effect(shadow: (f32, f32, f32)) -> El {
    let (dx, dy, blur) = shadow;
    let dist = pt_to_emu((dx * dx + dy * dy).sqrt().max(1.0));
    let blur_radius = pt_to_emu(blur.max(1.0));
    let color = El::new("a:srgbClr")
        .attr("val", "000000")
        .child(El::new("a:alpha").attr("val", SHADOW_ALPHA));
    El::new("a:effectLst").child(
        El::new("a:outerShdw")
            .attr("blurRad", blur_radius)
            .attr("dist", dist)
            .attr("dir", SHADOW_DIRECTION)
            .attr("algn", "ctr")
            .attr("rotWithShape", 0)
            .child(color),
    )
}

fn vertical_anchor(align: VAlign) -> &'static str {
    match align {
        VAlign::Top => "t",
        VAlign::Middle => "ctr",
        VAlign::Bottom => "b",
    }
}

fn paragraph_alignment(align: HAlign) -> &'static str {
    match align {
        HAlign::Left => "l",
        HAlign::Center => "ctr",
        HAlign::Right => "r",
        HAlign::Justify => "just",
    }
}

/// Left/right/top/bottom text insets in EMU.
fn text_insets(shape: &DiagramShape) -> [i64; 4] {
    let (pad_left, pad_right) = match shape.geom {
        DiagramGeom::Chevron | DiagramGeom::HomePlate => (ARROW_TEXT_PAD_PT, ARROW_TEXT_PAD_PT),
        _ => (shape.pad_x, shape.pad_x),
    };
    let inset = |pad: f32, offset: f32| {
        pt_to_emu((pad + offset.max(0.0) * TEXT_OFFSET_INSET_FACTOR).max(0.0))
    };
    [
        inset(pad_left, shape.text_offset_x),
        inset(pad_right, -shape.text_offset_x),
        inset(shape.pad_y, shape.text_offset_y),
        inset(shape.pad_y, -shape.text_offset_y),
    ]
}

fn diagram_shape(id: u32, shape: &DiagramShape, rels: &mut DrawingRels, theme: &Theme) -> El {
    let shape_hlink = shape
        .href
        .as_deref()
        .filter(|href| !href.starts_with('#') && presentlib_ir::security::safe_hyperlink(href))
        .map(|href| rels.hyperlink_click(href));
    let [left, right, top, bottom] = text_insets(shape);
    let body_pr = El::new("a:bodyPr")
        .attr("wrap", "square")
        .attr("lIns", left)
        .attr("rIns", right)
        .attr("tIns", top)
        .attr("bIns", bottom)
        .attr("anchor", vertical_anchor(shape.v_align));

    let sp_pr = El::new("dsp:spPr")
        .child(xfrm(
            shape_flip(shape.geom),
            Frame {
                x: shape.x,
                y: shape.y,
                w: shape.w,
                h: shape.h,
            },
        ))
        .child(shape_geometry(shape))
        .child(shape_fill(shape))
        .child(outline(shape.stroke))
        .child_opt(shape.shadow.map(shadow_effect));
    let tx_body = El::new("dsp:txBody")
        .child(body_pr)
        .child(El::new("a:lstStyle"))
        .children(shape_paragraphs(shape, rels, theme));

    El::new("dsp:sp")
        .attr("modelId", &shape.model_id)
        .child(
            El::new("dsp:nvSpPr")
                .child(
                    El::new("dsp:cNvPr")
                        .attr("id", id)
                        .attr("name", &shape.name)
                        .child_opt(shape_hlink),
                )
                .child(El::new("dsp:cNvSpPr")),
        )
        .child(sp_pr)
        .child(tx_body)
}

struct RunStyle<'a> {
    size: i32,
    default_bold: bool,
    default_color: Color,
    font_family: &'a str,
}

fn shape_paragraphs(shape: &DiagramShape, rels: &mut DrawingRels, theme: &Theme) -> Vec<El> {
    let align = paragraph_alignment(shape.h_align);
    let body_size = pt_to_hundredths(shape.font_size_pt);
    let run_style = |size: i32, default_bold: bool| RunStyle {
        size,
        default_bold,
        default_color: shape.text_color,
        font_family: &shape.font_family,
    };
    let mut paragraphs = Vec::new();

    if !shape.title.is_empty() {
        let mut p_pr = El::new("a:pPr").attr("algn", align);
        if !shape.body.is_empty() {
            p_pr = p_pr.child(
                El::new("a:spcAft")
                    .child(El::new("a:spcPts").attr("val", TITLE_SPACE_AFTER_HUNDREDTHS)),
            );
        }
        let style = run_style(pt_to_hundredths(shape.title_size_pt), true);
        paragraphs.push(El::new("a:p").child(p_pr).children(text_runs(
            &shape.title,
            &style,
            rels,
            theme,
        )));
    }

    let style = run_style(body_size, false);
    for para in &shape.body {
        paragraphs.push(
            El::new("a:p")
                .child(El::new("a:pPr").attr("algn", align))
                .children(text_runs(para, &style, rels, theme)),
        );
    }

    if paragraphs.is_empty() {
        paragraphs.push(
            El::new("a:p")
                .child(El::new("a:pPr").attr("algn", align))
                .child(
                    El::new("a:endParaRPr")
                        .attr("lang", LANG)
                        .attr("sz", body_size),
                ),
        );
    }
    paragraphs
}

fn text_runs(
    spans: &[RichSpan],
    style: &RunStyle<'_>,
    rels: &mut DrawingRels,
    theme: &Theme,
) -> Vec<El> {
    spans
        .iter()
        .map(|span| text_run(span, style, rels, theme))
        .collect()
}

fn text_run(span: &RichSpan, style: &RunStyle<'_>, rels: &mut DrawingRels, theme: &Theme) -> El {
    if span.text == "\n" {
        return El::new("a:br").child(El::new("a:rPr").attr("lang", LANG).attr("sz", style.size));
    }
    let color = span
        .color
        .as_deref()
        .and_then(|c| theme.resolve_color(c))
        .unwrap_or(style.default_color);
    let underline = span
        .underline
        .unwrap_or(span.href.is_some())
        .then_some("sng");
    let hyperlink = span
        .href
        .as_deref()
        .filter(|href| !href.starts_with('#') && presentlib_ir::security::safe_hyperlink(href))
        .map(|href| rels.hyperlink_click(href));
    let r_pr = El::new("a:rPr")
        .attr("lang", LANG)
        .attr("sz", style.size)
        .attr("b", u8::from(span.bold.unwrap_or(style.default_bold)))
        .attr("i", u8::from(span.italic.unwrap_or(false)))
        .attr_opt("u", underline)
        .attr("dirty", 0)
        .child(solid_fill(color))
        .child(El::new("a:latin").attr("typeface", style.font_family))
        .child_opt(hyperlink);
    El::new("a:r")
        .child(r_pr)
        .child(El::new("a:t").text(span.text.as_str()))
}

fn picture_shape(id: u32, image: &DiagramImage, rid: &str) -> El {
    let geometry = if image.circular {
        preset_geometry("ellipse", None)
    } else if image.radius_pt > MIN_IMAGE_RADIUS_PT {
        round_rect_geometry(image.radius_pt, image.w, image.h)
    } else {
        preset_geometry("rect", None)
    };
    let sp_pr = El::new("dsp:spPr")
        .child(xfrm(
            Flip::None,
            Frame {
                x: image.x,
                y: image.y,
                w: image.w,
                h: image.h,
            },
        ))
        .child(geometry)
        .child(image_fill(rid))
        .child(El::new("a:ln").child(El::new("a:noFill")));
    El::new("dsp:sp")
        .attr(
            "modelId",
            deterministic_guid(PICTURE_MODEL_SALT, u64::from(id)),
        )
        .child(
            El::new("dsp:nvSpPr")
                .child(
                    El::new("dsp:cNvPr")
                        .attr("id", id)
                        .attr("name", format!("Picture {id}")),
                )
                .child(El::new("dsp:cNvSpPr")),
        )
        .child(sp_pr)
}

pub(super) fn image_fill(relationship: &str) -> El {
    El::new("a:blipFill")
        .attr("rotWithShape", 1)
        .child(El::new("a:blip").attr("r:embed", relationship))
        .child(El::new("a:stretch").child(El::new("a:fillRect")))
}

/// Axis-aligned bounds `(min_x, min_y, max_x, max_y)` of a point list.
fn point_bounds(points: &[(f32, f32)]) -> (f32, f32, f32, f32) {
    let (mut min_x, mut min_y) = (f32::INFINITY, f32::INFINITY);
    let (mut max_x, mut max_y) = (f32::NEG_INFINITY, f32::NEG_INFINITY);
    for &(px, py) in points {
        min_x = min_x.min(px);
        min_y = min_y.min(py);
        max_x = max_x.max(px);
        max_y = max_y.max(py);
    }
    (min_x, min_y, max_x, max_y)
}

/// `<a:custGeom>` polyline through `points`, relative to `origin`, with a `(width, height)` EMU extent.
fn polyline_geometry(points: &[(f32, f32)], origin: (f32, f32), extent: (i64, i64)) -> El {
    let (min_x, min_y) = origin;
    let (width, height) = extent;
    let path_commands = points.iter().enumerate().map(|(idx, &(px, py))| {
        let point = El::new("a:pt")
            .attr("x", pt_to_emu(px - min_x))
            .attr("y", pt_to_emu(py - min_y));
        let command = if idx == 0 { "a:moveTo" } else { "a:lnTo" };
        El::new(command).child(point)
    });
    let path = El::new("a:path")
        .attr("w", width)
        .attr("h", height)
        .attr("fill", "none")
        .children(path_commands);
    El::new("a:custGeom")
        .child(El::new("a:avLst"))
        .child(El::new("a:gdLst"))
        .child(El::new("a:ahLst"))
        .child(El::new("a:cxnLst"))
        .child(
            El::new("a:rect")
                .attr("l", 0)
                .attr("t", 0)
                .attr("r", "r")
                .attr("b", "b"),
        )
        .child(El::new("a:pathLst").child(path))
}

fn connector_line(connector: &DiagramConnector) -> El {
    let tail_end = connector.arrow_end.then(|| {
        El::new("a:tailEnd")
            .attr("type", "triangle")
            .attr("w", "med")
            .attr("len", "med")
    });
    El::new("a:ln")
        .attr(
            "w",
            pt_to_emu(connector.width_pt.max(MIN_CONNECTOR_WIDTH_PT)),
        )
        .child(solid_fill(connector.color))
        .child_opt(tail_end)
}

fn connector_shape(id: u32, connector: &DiagramConnector) -> Option<El> {
    if connector.points.len() < 2 {
        return None;
    }
    let (min_x, min_y, max_x, max_y) = point_bounds(&connector.points);
    let width = pt_to_emu((max_x - min_x).max(1.0));
    let height = pt_to_emu((max_y - min_y).max(1.0));
    let geometry = polyline_geometry(&connector.points, (min_x, min_y), (width, height));
    let transform = El::new("a:xfrm")
        .child(
            El::new("a:off")
                .attr("x", pt_to_emu(min_x))
                .attr("y", pt_to_emu(min_y)),
        )
        .child(El::new("a:ext").attr("cx", width).attr("cy", height));
    let sp_pr = El::new("dsp:spPr")
        .child(transform)
        .child(geometry)
        .child(El::new("a:noFill"))
        .child(connector_line(connector));
    Some(
        El::new("dsp:sp")
            // Static connectors only need a model ID in the reconstructed layout. PowerPoint
            // attempts to bind matching cached paths to its data model and can repair the slide.
            .attr_opt(
                "modelId",
                connector
                    .animation_address
                    .map(|_| connector.model_id.as_str()),
            )
            .child(
                El::new("dsp:nvSpPr")
                    .child(
                        El::new("dsp:cNvPr")
                            .attr("id", id)
                            .attr("name", "Connector"),
                    )
                    .child(El::new("dsp:cNvSpPr")),
            )
            .child(sp_pr),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::DiagramAddress;

    #[test]
    fn cached_connectors_only_bind_to_model_ids_for_builds() {
        let mut connector = DiagramConnector {
            model_id: deterministic_guid(1, 0),
            points: vec![(30.0, 45.0), (30.0, 10.0)],
            color: Color::DEFAULT_TEXT,
            width_pt: 1.5,
            arrow_end: true,
            animation_address: None,
        };
        let static_xml = connector_shape(11, &connector).unwrap().to_xml();
        assert!(!static_xml.contains("modelId"));
        assert!(static_xml.contains("<a:custGeom>"));
        assert!(static_xml.contains(r#"<a:tailEnd type="triangle""#));

        connector.animation_address = Some(DiagramAddress {
            item: 1,
            level: 1,
            branch: 1,
        });
        let animated_xml = connector_shape(11, &connector).unwrap().to_xml();
        assert!(animated_xml.contains(&format!(r#"modelId="{}""#, connector.model_id)));
    }
}
