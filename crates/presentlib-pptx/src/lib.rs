//! Direct OOXML `.pptx` emitter from a resolved `LayoutDeck`.

mod animations;
mod charts;
mod composites;
mod ooxml;

use std::fs::File;
use std::io::{Cursor, Write};
use std::path::Path;

use presentlib_ir::units::{pt_to_emu, pt_to_hundredths};
use presentlib_ir::{
    Animation, BulletItem, BulletMarker, Color, HAlign, NodeKind, RichSpan, ShapeKind, TextField,
    Theme, VAlign,
};
use presentlib_layout::{LayoutDeck, LayoutNode, LayoutSlide};
use presentlib_style::{Background, ComputedStyle};
use thiserror::Error;
use zip::write::SimpleFileOptions;
use zip::ZipWriter;

use crate::ooxml::xml_escape;

#[derive(Debug, Error)]
pub enum PptxError {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("ZIP error: {0}")]
    Zip(#[from] zip::result::ZipError),
}

struct MediaItem {
    zip_path: String,
    ext: String,
    bytes: Vec<u8>,
}

struct ChartPart {
    zip_path: String,
    rels_zip_path: String,
    xlsx_zip_path: String,
    xml: String,
    rels_xml: String,
    xlsx_bytes: Vec<u8>,
}

struct SlideRel {
    rid: String,
    rel_type: String,
    target: String,
    external: bool,
}

/// Write a `LayoutDeck` to a `.pptx` file on disk.
pub fn write_pptx_file(
    deck: &LayoutDeck,
    out_path: &Path,
    base_dir: Option<&Path>,
) -> Result<(), PptxError> {
    let bytes = render_pptx_bytes(deck, base_dir)?;
    if let Some(parent) = out_path.parent()
        && !parent.as_os_str().is_empty()
    {
        std::fs::create_dir_all(parent)?;
    }
    let mut f = File::create(out_path)?;
    f.write_all(&bytes)?;
    Ok(())
}

/// Render a `LayoutDeck` into in-memory `.pptx` ZIP bytes.
pub fn render_pptx_bytes(
    deck: &LayoutDeck,
    base_dir: Option<&Path>,
) -> Result<Vec<u8>, PptxError> {
    let mut media: Vec<MediaItem> = Vec::new();
    let mut chart_parts: Vec<ChartPart> = Vec::new();
    let mut rendered_slides: Vec<(String, String)> = Vec::with_capacity(deck.slides.len());

    let total_slides = deck.slides.len();
    for slide in &deck.slides {
        let (slide_xml, rels_xml) = render_slide(
            slide,
            total_slides,
            &deck.theme,
            base_dir,
            &mut media,
            &mut chart_parts,
        );
        rendered_slides.push((slide_xml, rels_xml));
    }

    let image_exts: Vec<String> = media.iter().map(|m| m.ext.clone()).collect();
    let slide_count = rendered_slides.len();
    let chart_count = chart_parts.len();

    let mut cursor = Cursor::new(Vec::new());
    {
        let mut zip = ZipWriter::new(&mut cursor);
        let opts = SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);

        let mut add_str = |path: &str, content: &str| -> Result<(), PptxError> {
            zip.start_file(path, opts)?;
            zip.write_all(content.as_bytes())?;
            Ok(())
        };

        add_str(
            "[Content_Types].xml",
            &ooxml::content_types_xml(slide_count, chart_count, &image_exts),
        )?;
        add_str("_rels/.rels", ooxml::root_rels_xml())?;
        add_str(
            "docProps/core.xml",
            &ooxml::core_props_xml(deck.title.as_deref().unwrap_or("presentlib Deck")),
        )?;
        add_str("docProps/app.xml", &ooxml::app_props_xml(slide_count))?;
        add_str(
            "ppt/presentation.xml",
            &ooxml::presentation_xml(slide_count, deck.width_pt, deck.height_pt),
        )?;
        add_str(
            "ppt/_rels/presentation.xml.rels",
            &ooxml::presentation_rels_xml(slide_count),
        )?;
        add_str("ppt/presProps.xml", ooxml::pres_props_xml())?;
        add_str("ppt/viewProps.xml", ooxml::view_props_xml())?;
        add_str("ppt/tableStyles.xml", ooxml::table_styles_xml())?;
        add_str("ppt/theme/theme1.xml", &ooxml::theme_xml(&deck.theme))?;
        add_str("ppt/slideMasters/slideMaster1.xml", ooxml::slide_master_xml())?;
        add_str(
            "ppt/slideMasters/_rels/slideMaster1.xml.rels",
            ooxml::slide_master_rels_xml(),
        )?;
        add_str("ppt/slideLayouts/slideLayout1.xml", ooxml::slide_layout_xml())?;
        add_str(
            "ppt/slideLayouts/_rels/slideLayout1.xml.rels",
            ooxml::slide_layout_rels_xml(),
        )?;

        for (idx, (sxml, rxml)) in rendered_slides.iter().enumerate() {
            let n = idx + 1;
            add_str(&format!("ppt/slides/slide{}.xml", n), sxml)?;
            add_str(&format!("ppt/slides/_rels/slide{}.xml.rels", n), rxml)?;
        }

        for c in &chart_parts {
            add_str(&c.zip_path, &c.xml)?;
            add_str(&c.rels_zip_path, &c.rels_xml)?;
        }

        for c in &chart_parts {
            zip.start_file(&c.xlsx_zip_path, opts)?;
            zip.write_all(&c.xlsx_bytes)?;
        }

        for m in &media {
            zip.start_file(&m.zip_path, opts)?;
            zip.write_all(&m.bytes)?;
        }

        zip.finish()?;
    }

    Ok(cursor.into_inner())
}

#[derive(Clone, Copy)]
struct SlideCtx {
    slide_num: usize,
    slide_count: usize,
}

fn render_slide(
    slide: &LayoutSlide,
    slide_count: usize,
    theme: &Theme,
    base_dir: Option<&Path>,
    media: &mut Vec<MediaItem>,
    chart_parts: &mut Vec<ChartPart>,
) -> (String, String) {
    let sctx = SlideCtx {
        slide_num: slide.index + 1,
        slide_count,
    };
    let mut rels = vec![SlideRel {
        rid: "rId1".to_string(),
        rel_type: "http://schemas.openxmlformats.org/officeDocument/2006/relationships/slideLayout"
            .to_string(),
        target: "../slideLayouts/slideLayout1.xml".to_string(),
        external: false,
    }];

    let mut sp_tree = String::new();
    let mut next_shape_id = 2u32;
    let mut animated_shapes: Vec<(u32, Animation)> = Vec::new();

    for child in &slide.root.children {
        emit_node(
            child,
            sctx,
            theme,
            base_dir,
            media,
            chart_parts,
            &mut rels,
            &mut next_shape_id,
            &mut animated_shapes,
            &mut sp_tree,
        );
    }

    let bg_xml = slide
        .root
        .style
        .background
        .as_ref()
        .map(|bg| format!("    <p:bg><p:bgPr>{}<a:effectLst/></p:bgPr></p:bg>\n", fill_xml(bg, 1.0)))
        .unwrap_or_default();

    let slide_name = slide
        .name
        .as_deref()
        .map(|n| format!(" name=\"{}\"", xml_escape(n)))
        .unwrap_or_default();

    let transition_xml = animations::transition_xml(slide.transition);
    let timing_xml = animations::timing_xml(&animated_shapes);

    let slide_xml = format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<p:sld xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main">
  <p:cSld{name}>
{bg}    <p:spTree>
      <p:nvGrpSpPr>
        <p:cNvPr id="1" name=""/>
        <p:cNvGrpSpPr/>
        <p:nvPr/>
      </p:nvGrpSpPr>
      <p:grpSpPr>
        <a:xfrm>
          <a:off x="0" y="0"/>
          <a:ext cx="0" cy="0"/>
          <a:chOff x="0" y="0"/>
          <a:chExt cx="0" cy="0"/>
        </a:xfrm>
      </p:grpSpPr>
{shapes}    </p:spTree>
  </p:cSld>
  <p:clrMapOvr><a:masterClrMapping/></p:clrMapOvr>
{transition}{timing}</p:sld>
"#,
        name = slide_name,
        bg = bg_xml,
        shapes = sp_tree,
        transition = transition_xml,
        timing = timing_xml
    );

    let mut rels_xml = String::from(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
"#,
    );
    for rel in &rels {
        let mode = if rel.external {
            " TargetMode=\"External\""
        } else {
            ""
        };
        rels_xml.push_str(&format!(
            "  <Relationship Id=\"{}\" Type=\"{}\" Target=\"{}\"{}/>\n",
            rel.rid,
            rel.rel_type,
            xml_escape(&rel.target),
            mode
        ));
    }
    rels_xml.push_str("</Relationships>\n");

    (slide_xml, rels_xml)
}

#[allow(clippy::too_many_arguments)]
fn emit_node(
    ln: &LayoutNode,
    sctx: SlideCtx,
    theme: &Theme,
    base_dir: Option<&Path>,
    media: &mut Vec<MediaItem>,
    chart_parts: &mut Vec<ChartPart>,
    rels: &mut Vec<SlideRel>,
    next_id: &mut u32,
    animated: &mut Vec<(u32, Animation)>,
    out: &mut String,
) {
    if ln.style.display == presentlib_style::Display::None {
        return;
    }

    let first_id = *next_id;

    match &ln.node.kind {
        NodeKind::Row { .. }
        | NodeKind::Column { .. }
        | NodeKind::Grid { .. }
        | NodeKind::Stack { .. }
        | NodeKind::Box { .. } => {
            if ln.node.grouped {
                let gid = alloc_id(next_id);
                let gname = ln.node.id.as_deref().unwrap_or(&ln.node.tag);
                let gx = pt_to_emu(ln.rect.x);
                let gy = pt_to_emu(ln.rect.y);
                let gw = pt_to_emu(ln.rect.width.max(1.0));
                let gh = pt_to_emu(ln.rect.height.max(1.0));
                out.push_str(&format!(
                    "      <p:grpSp>\n        <p:nvGrpSpPr><p:cNvPr id=\"{gid}\" name=\"{}\"/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr>\n        <p:grpSpPr><a:xfrm><a:off x=\"{gx}\" y=\"{gy}\"/><a:ext cx=\"{gw}\" cy=\"{gh}\"/><a:chOff x=\"{gx}\" y=\"{gy}\"/><a:chExt cx=\"{gw}\" cy=\"{gh}\"/></a:xfrm></p:grpSpPr>\n",
                    xml_escape(gname)
                ));
                if ln.style.background.is_some()
                    || (ln.style.border_width > 0.0 && ln.style.border_color.is_some())
                {
                    let id = alloc_id(next_id);
                    emit_box_shape(id, ln, None, theme, rels, out);
                }
                for child in &ln.children {
                    emit_node(
                        child,
                        sctx,
                        theme,
                        base_dir,
                        media,
                        chart_parts,
                        rels,
                        next_id,
                        animated,
                        out,
                    );
                }
                out.push_str("      </p:grpSp>\n");
            } else {
                if ln.style.background.is_some()
                    || (ln.style.border_width > 0.0 && ln.style.border_color.is_some())
                {
                    let id = alloc_id(next_id);
                    emit_box_shape(id, ln, None, theme, rels, out);
                }
                for child in &ln.children {
                    emit_node(
                        child,
                        sctx,
                        theme,
                        base_dir,
                        media,
                        chart_parts,
                        rels,
                        next_id,
                        animated,
                        out,
                    );
                }
            }
        }
        NodeKind::Text {
            paragraphs, wrap, ..
        } => {
            let id = alloc_id(next_id);
            emit_text_shape(id, ln, paragraphs, *wrap, sctx, theme, rels, out);
        }
        NodeKind::Bullets {
            items,
            marker,
            indent_pt,
            item_gap_pt,
        } => {
            let id = alloc_id(next_id);
            emit_bullets_shape(
                id,
                ln,
                items,
                *marker,
                *indent_pt,
                *item_gap_pt,
                sctx,
                theme,
                rels,
                out,
            );
        }
        NodeKind::Shape { shape, label } => {
            let id = alloc_id(next_id);
            emit_geom_shape(id, ln, *shape, label.as_deref(), sctx, theme, rels, out);
        }
        NodeKind::Divider { .. } => {
            let id = alloc_id(next_id);
            let color = ln
                .style
                .border_color
                .unwrap_or_else(|| theme.resolve_color("border").unwrap_or(Color::rgb(224, 224, 224)));
            let mut style = ln.style.clone();
            style.background = Some(Background::Solid(color));
            style.border_width = 0.0;
            let mut copy = ln.clone();
            copy.style = style;
            emit_box_shape(id, &copy, None, theme, rels, out);
        }
        NodeKind::Image { src, .. } => {
            if !src.is_empty() {
                let path = match base_dir {
                    Some(dir) => dir.join(src),
                    None => Path::new(src).to_path_buf(),
                };
                if let Ok(bytes) = std::fs::read(&path) {
                    let ext = path
                        .extension()
                        .and_then(|e| e.to_str())
                        .unwrap_or("png")
                        .to_ascii_lowercase();
                    let media_idx = media.len() + 1;
                    let zip_path = format!("ppt/media/image{}.{}", media_idx, ext);
                    let target = format!("../media/image{}.{}", media_idx, ext);
                    media.push(MediaItem {
                        zip_path,
                        ext,
                        bytes,
                    });
                    let rid = format!("rId{}", rels.len() + 1);
                    rels.push(SlideRel {
                        rid: rid.clone(),
                        rel_type: "http://schemas.openxmlformats.org/officeDocument/2006/relationships/image".to_string(),
                        target,
                        external: false,
                    });
                    let id = alloc_id(next_id);
                    emit_picture(id, ln, &rid, out);
                }
            }
        }
        NodeKind::Spacer => {}
        NodeKind::Math { latex } => {
            let id = alloc_id(next_id);
            emit_math_shape(id, ln, latex, out);
        }
        NodeKind::Chart(spec) => {
            let chart_idx = chart_parts.len() + 1;
            if let Ok(pkg) = presentlib_charts::build_ooxml_chart(spec, chart_idx, theme) {
                chart_parts.push(ChartPart {
                    zip_path: format!("ppt/charts/chart{chart_idx}.xml"),
                    rels_zip_path: format!("ppt/charts/_rels/chart{chart_idx}.xml.rels"),
                    xlsx_zip_path: format!("ppt/embeddings/chart{chart_idx}.xlsx"),
                    xml: pkg.chart_xml,
                    rels_xml: pkg.chart_rels_xml,
                    xlsx_bytes: pkg.xlsx_bytes,
                });
                let rid = format!("rId{}", rels.len() + 1);
                rels.push(SlideRel {
                    rid: rid.clone(),
                    rel_type:
                        "http://schemas.openxmlformats.org/officeDocument/2006/relationships/chart"
                            .to_string(),
                    target: format!("../charts/chart{chart_idx}.xml"),
                    external: false,
                });
                let cid = alloc_id(next_id);
                out.push_str(&charts::chart_graphic_frame_xml(cid, "chart", ln.rect, &rid));
            }
        }
        NodeKind::Table {
            rows,
            col_widths,
            borders,
            header_fill,
            zebra,
        } => {
            composites::emit_table(
                next_id,
                ln,
                rows,
                col_widths,
                *borders,
                header_fill.as_deref(),
                *zebra,
                theme,
                out,
            );
        }
    }

    if let Some(anim) = ln.node.animate
        && *next_id > first_id
    {
        animated.push((first_id, anim));
    }
}

fn alloc_id(next_id: &mut u32) -> u32 {
    let id = *next_id;
    *next_id += 1;
    id
}

fn xfrm_xml(ln: &LayoutNode) -> String {
    let x = pt_to_emu(ln.rect.x);
    let y = pt_to_emu(ln.rect.y);
    let cx = pt_to_emu(ln.rect.width.max(1.0));
    let cy = pt_to_emu(ln.rect.height.max(1.0));
    let rot = if ln.style.rotate_deg.abs() > 0.01 {
        format!(" rot=\"{}\"", (ln.style.rotate_deg * 60000.0).round() as i32)
    } else {
        String::new()
    };
    format!(
        "<a:xfrm{rot}><a:off x=\"{x}\" y=\"{y}\"/><a:ext cx=\"{cx}\" cy=\"{cy}\"/></a:xfrm>"
    )
}

fn color_xml(c: Color, extra_opacity: f32) -> String {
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

fn fill_xml(bg: &Background, opacity: f32) -> String {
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

fn line_xml(style: &ComputedStyle) -> String {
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

fn effect_xml(style: &ComputedStyle) -> String {
    if let Some(sh) = style.box_shadow {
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
    } else {
        String::new()
    }
}

fn prst_geom_xml(prst: &str, radius_pt: f32, width: f32, height: f32) -> String {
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

fn emit_box_shape(
    id: u32,
    ln: &LayoutNode,
    tx_body: Option<&str>,
    _theme: &Theme,
    _rels: &mut Vec<SlideRel>,
    out: &mut String,
) {
    let prst = if ln.style.border_radius > 0.0 {
        "roundRect"
    } else {
        "rect"
    };
    let fill = ln
        .style
        .background
        .as_ref()
        .map(|bg| fill_xml(bg, ln.style.opacity))
        .unwrap_or_else(|| "<a:noFill/>".to_string());
    let name = ln.node.id.as_deref().unwrap_or(&ln.node.tag);
    out.push_str(&format!(
        "      <p:sp>\n        <p:nvSpPr><p:cNvPr id=\"{id}\" name=\"{name}\"/><p:cNvSpPr/><p:nvPr/></p:nvSpPr>\n        <p:spPr>{xfrm}{geom}{fill}{line}{eff}</p:spPr>\n{body}      </p:sp>\n",
        id = id,
        name = xml_escape(name),
        xfrm = xfrm_xml(ln),
        geom = prst_geom_xml(prst, ln.style.border_radius, ln.rect.width, ln.rect.height),
        fill = fill,
        line = line_xml(&ln.style),
        eff = effect_xml(&ln.style),
        body = tx_body.unwrap_or("")
    ));
}

#[allow(clippy::too_many_arguments)]
fn emit_geom_shape(
    id: u32,
    ln: &LayoutNode,
    kind: ShapeKind,
    label: Option<&[Vec<RichSpan>]>,
    sctx: SlideCtx,
    theme: &Theme,
    rels: &mut Vec<SlideRel>,
    out: &mut String,
) {
    let prst = match kind {
        ShapeKind::Rect => "rect",
        ShapeKind::Rounded => "roundRect",
        ShapeKind::Ellipse | ShapeKind::Circle => "ellipse",
        ShapeKind::Chevron => "chevron",
        ShapeKind::Pentagon => "homePlate",
        ShapeKind::Arrow => "rightArrow",
        ShapeKind::Triangle => "triangle",
        ShapeKind::Diamond => "diamond",
        ShapeKind::Line => "line",
    };
    let fill = ln
        .style
        .background
        .as_ref()
        .map(|bg| fill_xml(bg, ln.style.opacity))
        .unwrap_or_else(|| "<a:noFill/>".to_string());
    let body = label
        .map(|paras| build_tx_body(ln, paras, true, sctx, theme, rels))
        .unwrap_or_default();
    let name = ln.node.id.as_deref().unwrap_or("shape");
    out.push_str(&format!(
        "      <p:sp>\n        <p:nvSpPr><p:cNvPr id=\"{id}\" name=\"{name}\"/><p:cNvSpPr/><p:nvPr/></p:nvSpPr>\n        <p:spPr>{xfrm}{geom}{fill}{line}{eff}</p:spPr>\n{body}      </p:sp>\n",
        id = id,
        name = xml_escape(name),
        xfrm = xfrm_xml(ln),
        geom = prst_geom_xml(prst, ln.style.border_radius.max(6.0), ln.rect.width, ln.rect.height),
        fill = fill,
        line = line_xml(&ln.style),
        eff = effect_xml(&ln.style),
        body = body
    ));
}

#[allow(clippy::too_many_arguments)]
fn emit_text_shape(
    id: u32,
    ln: &LayoutNode,
    paragraphs: &[Vec<RichSpan>],
    wrap: bool,
    sctx: SlideCtx,
    theme: &Theme,
    rels: &mut Vec<SlideRel>,
    out: &mut String,
) {
    let tx_body = build_tx_body(ln, paragraphs, wrap, sctx, theme, rels);
    let prst = if ln.style.border_radius > 0.0 {
        "roundRect"
    } else {
        "rect"
    };
    let fill = ln
        .style
        .background
        .as_ref()
        .map(|bg| fill_xml(bg, ln.style.opacity))
        .unwrap_or_else(|| "<a:noFill/>".to_string());
    let name = ln.node.id.as_deref().unwrap_or(&ln.node.tag);
    out.push_str(&format!(
        "      <p:sp>\n        <p:nvSpPr><p:cNvPr id=\"{id}\" name=\"{name}\"/><p:cNvSpPr txBox=\"1\"/><p:nvPr/></p:nvSpPr>\n        <p:spPr>{xfrm}{geom}{fill}{line}{eff}</p:spPr>\n{body}      </p:sp>\n",
        id = id,
        name = xml_escape(name),
        xfrm = xfrm_xml(ln),
        geom = prst_geom_xml(prst, ln.style.border_radius, ln.rect.width, ln.rect.height),
        fill = fill,
        line = line_xml(&ln.style),
        eff = effect_xml(&ln.style),
        body = tx_body
    ));
}

fn emit_math_shape(id: u32, ln: &LayoutNode, latex: &str, out: &mut String) {
    let omml = presentlib_math::latex_to_omml_display(
        latex,
        ln.effective_font_size,
        &ln.style.color.to_ooxml_hex(),
    );
    let fill = ln
        .style
        .background
        .as_ref()
        .map(|bg| fill_xml(bg, ln.style.opacity))
        .unwrap_or_else(|| "<a:noFill/>".to_string());
    let l_ins = pt_to_emu(ln.style.padding.left);
    let t_ins = pt_to_emu(ln.style.padding.top);
    let r_ins = pt_to_emu(ln.style.padding.right);
    let b_ins = pt_to_emu(ln.style.padding.bottom);
    out.push_str(&format!(
        "      <p:sp>\n        <p:nvSpPr><p:cNvPr id=\"{id}\" name=\"math\"/><p:cNvSpPr txBox=\"1\"/><p:nvPr/></p:nvSpPr>\n        <p:spPr>{xfrm}<a:prstGeom prst=\"rect\"><a:avLst/></a:prstGeom>{fill}{line}</p:spPr>\n        <p:txBody>\n          <a:bodyPr wrap=\"square\" lIns=\"{l_ins}\" tIns=\"{t_ins}\" rIns=\"{r_ins}\" bIns=\"{b_ins}\" anchor=\"ctr\"><a:noAutofit/></a:bodyPr>\n          <a:lstStyle/>\n          <a:p><a:pPr algn=\"ctr\"/>{omml}</a:p>\n        </p:txBody>\n      </p:sp>\n",
        xfrm = xfrm_xml(ln),
        fill = fill,
        line = line_xml(&ln.style),
    ));
}

fn build_tx_body(
    ln: &LayoutNode,
    paragraphs: &[Vec<RichSpan>],
    wrap: bool,
    sctx: SlideCtx,
    theme: &Theme,
    rels: &mut Vec<SlideRel>,
) -> String {
    let wrap_attr = if wrap { "square" } else { "none" };
    let anchor = match ln.style.vertical_align {
        VAlign::Top => "t",
        VAlign::Middle => "ctr",
        VAlign::Bottom => "b",
    };
    let l_ins = pt_to_emu(ln.style.padding.left);
    let t_ins = pt_to_emu(ln.style.padding.top);
    let r_ins = pt_to_emu(ln.style.padding.right);
    let b_ins = pt_to_emu(ln.style.padding.bottom);

    let algn = match ln.style.text_align {
        HAlign::Left => "l",
        HAlign::Center => "ctr",
        HAlign::Right => "r",
        HAlign::Justify => "just",
    };
    let ln_spc_pct = (ln.style.line_height * 100000.0).round() as i32;

    let mut s = format!(
        "        <p:txBody>\n          <a:bodyPr wrap=\"{wrap_attr}\" lIns=\"{l_ins}\" tIns=\"{t_ins}\" rIns=\"{r_ins}\" bIns=\"{b_ins}\" anchor=\"{anchor}\"><a:noAutofit/></a:bodyPr>\n          <a:lstStyle/>\n"
    );

    if paragraphs.is_empty() {
        s.push_str(&format!(
            "          <a:p><a:pPr algn=\"{algn}\"/><a:endParaRPr lang=\"en-US\"/></a:p>\n"
        ));
    } else {
        for para in paragraphs {
            s.push_str(&format!(
                "          <a:p><a:pPr algn=\"{algn}\"><a:lnSpc><a:spcPct val=\"{ln_spc_pct}\"/></a:lnSpc></a:pPr>"
            ));
            for span in para {
                s.push_str(&build_run_xml(span, ln, sctx, theme, rels));
            }
            s.push_str("</a:p>\n");
        }
    }
    s.push_str("        </p:txBody>\n");
    s
}

#[allow(clippy::too_many_arguments)]
fn emit_bullets_shape(
    id: u32,
    ln: &LayoutNode,
    items: &[BulletItem],
    marker: BulletMarker,
    indent_pt: f32,
    item_gap_pt: f32,
    sctx: SlideCtx,
    theme: &Theme,
    rels: &mut Vec<SlideRel>,
    out: &mut String,
) {
    let mut flat: Vec<(usize, &[RichSpan])> = Vec::new();
    flatten_bullets(items, 0, &mut flat);

    let l_ins = pt_to_emu(ln.style.padding.left);
    let t_ins = pt_to_emu(ln.style.padding.top);
    let r_ins = pt_to_emu(ln.style.padding.right);
    let b_ins = pt_to_emu(ln.style.padding.bottom);
    let ln_spc_pct = (ln.style.line_height * 100000.0).round() as i32;
    let spc_aft = pt_to_hundredths(item_gap_pt);

    let mut body = format!(
        "        <p:txBody>\n          <a:bodyPr wrap=\"square\" lIns=\"{l_ins}\" tIns=\"{t_ins}\" rIns=\"{r_ins}\" bIns=\"{b_ins}\" anchor=\"t\"><a:noAutofit/></a:bodyPr>\n          <a:lstStyle/>\n"
    );

    for (depth, spans) in flat {
        let mar_l = pt_to_emu(indent_pt * (depth as f32 + 1.0));
        let indent = -pt_to_emu(indent_pt * 0.75);
        let bu_xml = match marker {
            BulletMarker::Bullet => "<a:buChar char=\"•\"/>",
            BulletMarker::Dash => "<a:buChar char=\"–\"/>",
            BulletMarker::Number => "<a:buAutoNum type=\"arabicPeriod\"/>",
            BulletMarker::None => "<a:buNone/>",
        };
        body.push_str(&format!(
            "          <a:p><a:pPr lvl=\"{depth}\" marL=\"{mar_l}\" indent=\"{indent}\"><a:lnSpc><a:spcPct val=\"{ln_spc_pct}\"/></a:lnSpc><a:spcAft><a:spcPts val=\"{spc_aft}\"/></a:spcAft>{bu_xml}</a:pPr>"
        ));
        for span in spans {
            body.push_str(&build_run_xml(span, ln, sctx, theme, rels));
        }
        body.push_str("</a:p>\n");
    }
    body.push_str("        </p:txBody>\n");

    let fill = ln
        .style
        .background
        .as_ref()
        .map(|bg| fill_xml(bg, ln.style.opacity))
        .unwrap_or_else(|| "<a:noFill/>".to_string());
    let name = ln.node.id.as_deref().unwrap_or("bullets");
    out.push_str(&format!(
        "      <p:sp>\n        <p:nvSpPr><p:cNvPr id=\"{id}\" name=\"{name}\"/><p:cNvSpPr txBox=\"1\"/><p:nvPr/></p:nvSpPr>\n        <p:spPr>{xfrm}<a:prstGeom prst=\"rect\"><a:avLst/></a:prstGeom>{fill}{line}</p:spPr>\n{body}      </p:sp>\n",
        id = id,
        name = xml_escape(name),
        xfrm = xfrm_xml(ln),
        fill = fill,
        line = line_xml(&ln.style),
        body = body
    ));
}

fn flatten_bullets<'a>(items: &'a [BulletItem], depth: usize, out: &mut Vec<(usize, &'a [RichSpan])>) {
    for item in items {
        out.push((depth, &item.spans));
        if !item.children.is_empty() {
            flatten_bullets(&item.children, depth + 1, out);
        }
    }
}

fn build_run_xml(
    span: &RichSpan,
    ln: &LayoutNode,
    sctx: SlideCtx,
    theme: &Theme,
    rels: &mut Vec<SlideRel>,
) -> String {
    let color = span
        .color
        .as_deref()
        .and_then(|c| theme.resolve_color(c))
        .unwrap_or(ln.style.color);

    if let Some(latex) = &span.math {
        return presentlib_math::latex_to_omml_inline(
            latex,
            ln.effective_font_size,
            &color.to_ooxml_hex(),
        );
    }

    let sz = pt_to_hundredths(ln.effective_font_size);
    let bold = span.bold.unwrap_or_else(|| ln.style.font_weight.is_bold());
    let italic = span.italic.unwrap_or(ln.style.italic);
    let underline = if span.underline.unwrap_or(false) {
        " u=\"sng\""
    } else {
        ""
    };
    let baseline = if span.superscript {
        " baseline=\"30000\""
    } else if span.subscript {
        " baseline=\"-25000\""
    } else {
        ""
    };

    if let Some(field) = span.field {
        let rpr = format!(
            "<a:rPr lang=\"en-US\" sz=\"{sz}\" b=\"{}\" i=\"{}\" dirty=\"0\"><a:solidFill>{}</a:solidFill><a:latin typeface=\"{}\"/></a:rPr>",
            if bold { "1" } else { "0" },
            if italic { "1" } else { "0" },
            color_xml(color, ln.style.opacity),
            xml_escape(&ln.style.font_family),
        );
        return match field {
            TextField::SlideNumber => format!(
                "<a:fld id=\"{{B6F15528-F159-4107-2D40-2645B0B1B221}}\" type=\"slidenum\">{rpr}<a:t>{}</a:t></a:fld>",
                sctx.slide_num
            ),
            TextField::SlideCount => format!("<a:r>{rpr}<a:t>{}</a:t></a:r>", sctx.slide_count),
        };
    }

    let hlink = if let Some(href) = &span.href {
        let rid = format!("rId{}", rels.len() + 1);
        rels.push(SlideRel {
            rid: rid.clone(),
            rel_type: "http://schemas.openxmlformats.org/officeDocument/2006/relationships/hyperlink"
                .to_string(),
            target: href.clone(),
            external: true,
        });
        format!("<a:hlinkClick r:id=\"{}\"/>", rid)
    } else {
        String::new()
    };

    format!(
        "<a:r><a:rPr lang=\"en-US\" sz=\"{sz}\" b=\"{b}\" i=\"{i}\"{u}{bl} dirty=\"0\"><a:solidFill>{clr}</a:solidFill><a:latin typeface=\"{font}\"/>{hlink}</a:rPr><a:t>{text}</a:t></a:r>",
        sz = sz,
        b = if bold { "1" } else { "0" },
        i = if italic { "1" } else { "0" },
        u = underline,
        bl = baseline,
        clr = color_xml(color, ln.style.opacity),
        font = xml_escape(&ln.style.font_family),
        hlink = hlink,
        text = xml_escape(&span.text)
    )
}

fn emit_picture(id: u32, ln: &LayoutNode, rid: &str, out: &mut String) {
    let name = ln.node.id.as_deref().unwrap_or("image");
    out.push_str(&format!(
        "      <p:pic>\n        <p:nvPicPr><p:cNvPr id=\"{id}\" name=\"{name}\"/><p:cNvPicPr><a:picLocks noChangeAspect=\"1\"/></p:cNvPicPr><p:nvPr/></p:nvPicPr>\n        <p:blipFill><a:blip r:embed=\"{rid}\"/><a:stretch><a:fillRect/></a:stretch></p:blipFill>\n        <p:spPr>{xfrm}<a:prstGeom prst=\"rect\"><a:avLst/></a:prstGeom></p:spPr>\n      </p:pic>\n",
        id = id,
        name = xml_escape(name),
        rid = rid,
        xfrm = xfrm_xml(ln)
    ));
}

#[cfg(test)]
mod tests {
    use super::*;
    use presentlib_layout::layout_deck;
    use presentlib_parse::parse_deck_str;
    use presentlib_style::style_deck;
    use std::io::Read;

    #[test]
    fn emits_valid_pptx_zip_archive() {
        let html = r#"
        <deck title="Test Deck" theme="default">
          <slide name="Slide 1" padding="24pt" gap="12pt">
            <h1>Hello <b>presentlib</b></h1>
            <p>Native OOXML from Rust.</p>
          </slide>
        </deck>
        "#;
        let deck = parse_deck_str(html, None).unwrap();
        let styled = style_deck(&deck);
        let laid = layout_deck(&styled);
        let bytes = render_pptx_bytes(&laid, None).unwrap();

        let mut archive = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
        assert!(archive.by_name("[Content_Types].xml").is_ok());
        assert!(archive.by_name("ppt/presentation.xml").is_ok());
        let mut slide1 = archive.by_name("ppt/slides/slide1.xml").unwrap();
        let mut xml = String::new();
        slide1.read_to_string(&mut xml).unwrap();
        assert!(xml.contains("Hello "));
        assert!(xml.contains("presentlib"));
        assert!(xml.contains("Native OOXML from Rust."));
    }
}
