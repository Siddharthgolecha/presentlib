//! Emitters for the individual shape kinds of a slide: boxes and preset geometry, text boxes,
//! bullets, math, connectors, pictures, tables, charts and SmartArt diagrams.
//!
//! [`emit_node`] is the single dispatch point over `NodeKind`.

mod charts;
mod codeblock;
mod connections;
mod embedded;
mod shapes;
mod smartart;
mod svg_png;
mod table;
mod text_body;

pub use crate::connections::reserve_shape_ids;
pub use crate::svg_png::rasterize_svg_fallback_png;
pub use crate::text_body::build_notes_tx_body;

use presentlib_ir::units::pt_to_emu;
use presentlib_ir::{Color, NodeKind};
use presentlib_layout::LayoutNode;
use presentlib_pptx_core::SlideEmitter;
use presentlib_pptx_core::drawingml::{GROUP_CLOSE_XML, group_with_properties, object_properties};
use presentlib_pptx_core::parts::{add_rel, office_rel_type};
use presentlib_style::{Background, Display};
use presentlib_xml::El;

use crate::shapes::{BulletList, ConnectorSpec};
use crate::table::TableParams;

/// Emit `ln` and its descendants into `em`.
pub fn emit_node(em: &mut SlideEmitter<'_>, ln: &LayoutNode) {
    if ln.style.display == Display::None {
        return;
    }
    let reserved = em.reserved_shape_id(ln);
    let first_id = em.next_id;

    emit_node_kind(em, ln);

    if let Some(anim) = ln.node.animate
        && (reserved.is_some() || em.next_id > first_id)
    {
        let target = if ln.node.grouped {
            first_id
        } else {
            reserved.unwrap_or(first_id)
        };
        em.animated.push((target, anim));
    }
}

fn authored_id(em: &mut SlideEmitter<'_>, ln: &LayoutNode) -> u32 {
    em.reserved_shape_id(ln).unwrap_or_else(|| em.alloc_id())
}

fn zoom_guid(seed: usize) -> String {
    format!("{{{seed:08X}-0000-4000-8000-{seed:012X}}}")
}

fn section_index(em: &SlideEmitter<'_>, name: &str) -> Option<usize> {
    let name = name.trim().strip_prefix("section:").unwrap_or(name.trim());
    em.parts
        .zoom_sections
        .iter()
        .position(|s| s.name.eq_ignore_ascii_case(name))
}

fn slide_number(em: &SlideEmitter<'_>, target: &str) -> Option<usize> {
    let key = target.trim().trim_start_matches('#').to_ascii_lowercase();
    em.slide_targets
        .get(&key)
        .copied()
        .or_else(|| em.slide_targets.get(&key.replace(' ', "-")).copied())
}

fn zoom_props(rid: &str, x: i64, y: i64, w: i64, h: i64, return_to_zoom: bool, seed: usize) -> El {
    El::new("p166:zmPr")
        .attr("id", format!("{{5A4F0001-0000-4000-8000-{seed:012X}}}"))
        .attr("returnToParent", if return_to_zoom { "1" } else { "0" })
        .child(
            El::new("a:blipFill")
                .child(El::new("a:blip").attr("r:embed", rid))
                .child(El::new("a:stretch").child(El::new("a:fillRect"))),
        )
        .child(
            El::new("a:spPr")
                .child(
                    El::new("a:xfrm")
                        .child(El::new("a:off").attr("x", x).attr("y", y))
                        .child(El::new("a:ext").attr("cx", w).attr("cy", h)),
                )
                .child(
                    El::new("a:prstGeom")
                        .attr("prst", "rect")
                        .child(El::new("a:avLst")),
                ),
        )
}

fn emit_zoom(
    em: &mut SlideEmitter<'_>,
    ln: &LayoutNode,
    kind: presentlib_ir::ZoomKind,
    targets: &[String],
    return_to_zoom: bool,
) {
    let first_slide = match kind {
        presentlib_ir::ZoomKind::Slide => targets.first().and_then(|t| slide_number(em, t)),
        _ => targets
            .first()
            .and_then(|t| section_index(em, t))
            .map(|i| em.parts.zoom_sections[i].start_slide + 1),
    };
    let preview = first_slide
        .and_then(|n| em.parts.zoom_previews.get(n.saturating_sub(1)))
        .cloned()
        .unwrap_or_default();
    let png = rasterize_svg_fallback_png(&preview, ln.rect.width, ln.rect.height);
    let media_target = em.parts.embed_media_bytes("png", png);
    let image_rid = add_rel(
        &mut em.rels,
        "http://schemas.openxmlformats.org/officeDocument/2006/relationships/image".into(),
        media_target,
        false,
    );
    let target_num = first_slide.unwrap_or(1);
    let slide_rid = add_rel(
        &mut em.rels,
        office_rel_type("slide"),
        format!("../slides/slide{target_num}.xml"),
        false,
    );
    let id = authored_id(em, ln);
    let pic_id = if kind == presentlib_ir::ZoomKind::Summary {
        em.alloc_id()
    } else {
        id
    };
    let x = pt_to_emu(ln.rect.x);
    let y = pt_to_emu(ln.rect.y);
    let w = pt_to_emu(ln.rect.width);
    let h = pt_to_emu(ln.rect.height);
    let name = match kind {
        presentlib_ir::ZoomKind::Slide => "Slide Zoom",
        presentlib_ir::ZoomKind::Section => "Section Zoom",
        presentlib_ir::ZoomKind::Summary => "Summary Zoom",
    };
    let pic = El::new("p:pic")
        .child(
            El::new("p:nvPicPr")
                .child(
                    El::new("p:cNvPr")
                        .attr("id", pic_id)
                        .attr("name", name)
                        .child(
                            El::new("a:hlinkClick")
                                .attr("r:id", &slide_rid)
                                .attr("action", "ppaction://hlinksldjump"),
                        ),
                )
                .child(El::new("p:cNvPicPr").child(El::new("a:picLocks").attr("noChangeAspect", 1)))
                .child(El::new("p:nvPr")),
        )
        .child(
            El::new("p:blipFill")
                .child(El::new("a:blip").attr("r:embed", &image_rid))
                .child(El::new("a:stretch").child(El::new("a:fillRect"))),
        )
        .child(
            El::new("p:spPr")
                .child(
                    El::new("a:xfrm")
                        .child(El::new("a:off").attr("x", x).attr("y", y))
                        .child(El::new("a:ext").attr("cx", w).attr("cy", h)),
                )
                .child(
                    El::new("a:prstGeom")
                        .attr("prst", "rect")
                        .child(El::new("a:avLst")),
                ),
        );
    let ns_choice = match kind {
        presentlib_ir::ZoomKind::Slide => (
            "pslz",
            "http://schemas.microsoft.com/office/powerpoint/2016/slidezoom",
            "sldZm",
        ),
        presentlib_ir::ZoomKind::Section => (
            "psez",
            "http://schemas.microsoft.com/office/powerpoint/2016/sectionzoom",
            "sectionZm",
        ),
        presentlib_ir::ZoomKind::Summary => (
            "psuz",
            "http://schemas.microsoft.com/office/powerpoint/2016/summaryzoom",
            "summaryZm",
        ),
    };
    let native = match kind {
        presentlib_ir::ZoomKind::Slide => {
            let n = target_num;
            El::new("pslz:sldZm").child(El::new("pslz:sldZmObj").attr("sldId", 255 + n).child(
                zoom_props(
                    &image_rid,
                    x,
                    y,
                    w,
                    h,
                    return_to_zoom,
                    em.sctx.slide_num * 100_000 + id as usize,
                ),
            ))
        }
        presentlib_ir::ZoomKind::Section => {
            let ix =
                section_index(em, targets.first().map(String::as_str).unwrap_or("")).unwrap_or(0);
            El::new("psez:sectionZm").child(
                El::new("psez:sectionZmObj")
                    .attr("sectionId", zoom_guid(ix + 1))
                    .child(zoom_props(
                        &image_rid,
                        x,
                        y,
                        w,
                        h,
                        return_to_zoom,
                        em.sctx.slide_num * 100_000 + id as usize,
                    )),
            )
        }
        presentlib_ir::ZoomKind::Summary => {
            let mut summary = El::new("psuz:summaryZm");
            for (target_ix, target) in targets.iter().enumerate() {
                if let Some(ix) = section_index(em, target) {
                    let section_name = em.parts.zoom_sections[ix].name.clone();
                    let start_slide = em.parts.zoom_sections[ix].start_slide;
                    let svg = em
                        .parts
                        .zoom_previews
                        .get(start_slide)
                        .map(String::as_str)
                        .unwrap_or("");
                    let png = rasterize_svg_fallback_png(svg, ln.rect.width, ln.rect.height);
                    let media = em.parts.embed_media_bytes("png", png);
                    let rid = add_rel(
                        &mut em.rels,
                        "http://schemas.openxmlformats.org/officeDocument/2006/relationships/image"
                            .into(),
                        media,
                        false,
                    );
                    let obj = El::new("psuz:summaryZmObj")
                        .attr("sectionId", zoom_guid(ix + 1))
                        .attr("title", section_name)
                        .child(zoom_props(
                            &rid,
                            x,
                            y,
                            w,
                            h,
                            return_to_zoom,
                            (em.sctx.slide_num * 100_000 + id as usize) * 100 + target_ix,
                        ));
                    summary = summary.child(obj);
                }
            }
            summary.child(El::new("psuz:gridLayout"))
        }
    };
    let fallback = if kind == presentlib_ir::ZoomKind::Summary {
        El::new("p:grpSp")
            .child(
                El::new("p:nvGrpSpPr")
                    .child(El::new("p:cNvPr").attr("id", id).attr("name", name))
                    .child(El::new("p:cNvGrpSpPr"))
                    .child(El::new("p:nvPr")),
            )
            .child(
                El::new("p:grpSpPr").child(
                    El::new("a:xfrm")
                        .child(El::new("a:off").attr("x", x).attr("y", y))
                        .child(El::new("a:ext").attr("cx", w).attr("cy", h))
                        .child(El::new("a:chOff").attr("x", x).attr("y", y))
                        .child(El::new("a:chExt").attr("cx", w).attr("cy", h)),
                ),
            )
            .child(pic)
    } else {
        pic
    };
    em.out.push_str(
        &El::new("mc:AlternateContent")
            .attr(
                "xmlns:mc",
                "http://schemas.openxmlformats.org/markup-compatibility/2006",
            )
            .attr(
                "xmlns:p166",
                "http://schemas.microsoft.com/office/powerpoint/2016/6/main",
            )
            .attr(format!("xmlns:{}", ns_choice.0), ns_choice.1)
            .child(
                El::new("mc:Choice")
                    .attr("Requires", ns_choice.0)
                    .child(native),
            )
            .child(El::new("mc:Fallback").child(fallback))
            .to_xml(),
    );
}

fn emit_node_kind(em: &mut SlideEmitter<'_>, ln: &LayoutNode) {
    match &ln.node.kind {
        NodeKind::Row { .. }
        | NodeKind::Column { .. }
        | NodeKind::Grid { .. }
        | NodeKind::Stack { .. }
        | NodeKind::Box { .. }
        | NodeKind::Diagram { .. } => emit_container(em, ln),
        NodeKind::Text {
            paragraphs, wrap, ..
        } => {
            let id = authored_id(em, ln);
            shapes::emit_text_shape(em, id, ln, paragraphs, *wrap);
        }
        NodeKind::Bullets {
            items,
            marker,
            indent_pt,
            item_gap_pt,
        } => {
            let id = authored_id(em, ln);
            let list = BulletList {
                items,
                marker: *marker,
                indent_pt: *indent_pt,
                item_gap_pt: *item_gap_pt,
            };
            shapes::emit_bullets_shape(em, id, ln, &list);
        }
        NodeKind::Shape { shape, label } => {
            let id = authored_id(em, ln);
            shapes::emit_geom_shape(em, id, ln, *shape, label.as_deref());
        }
        NodeKind::Divider { .. } => emit_divider(em, ln),
        NodeKind::Image { src, .. } => embedded::emit_image(em, ln, src),
        NodeKind::Svg { raw_svg, .. } => embedded::emit_svg(em, ln, raw_svg),
        NodeKind::Icon { name, stroke_width } => {
            embedded::emit_icon(em, ln, name, *stroke_width);
        }
        NodeKind::Media { .. } => emit_media_node(em, ln),
        NodeKind::Connector { .. } => emit_connector_node(em, ln),
        NodeKind::Spacer => {}
        NodeKind::Math { latex } => {
            let id = authored_id(em, ln);
            shapes::emit_math_shape(em, id, ln, latex);
        }
        NodeKind::CodeBlock { .. } => emit_code_block_node(em, ln),
        NodeKind::Chart(spec) => embedded::emit_chart(em, ln, spec),
        NodeKind::SmartArt(spec) => embedded::emit_smartart(em, ln, spec),
        NodeKind::Table { .. } => emit_table_node(em, ln),
        NodeKind::Zoom {
            kind,
            targets,
            return_to_zoom,
        } => emit_zoom(em, ln, *kind, targets, *return_to_zoom),
    }
}

fn emit_media_node(em: &mut SlideEmitter<'_>, ln: &LayoutNode) {
    let NodeKind::Media {
        kind,
        src,
        poster,
        autoplay,
        loop_playback,
        muted,
    } = &ln.node.kind
    else {
        return;
    };
    embedded::emit_media(
        em,
        &embedded::MediaInputs {
            ln,
            kind: *kind,
            src,
            poster: poster.as_deref(),
            autoplay: *autoplay,
            loop_playback: *loop_playback,
            muted: *muted,
        },
    );
}

fn emit_connector_node(em: &mut SlideEmitter<'_>, ln: &LayoutNode) {
    let NodeKind::Connector {
        routing,
        arrow,
        dashed,
        label,
        ..
    } = &ln.node.kind
    else {
        return;
    };
    let id = authored_id(em, ln);
    let [start, end] = em.connections(ln);
    let spec = ConnectorSpec {
        routing: *routing,
        arrow: *arrow,
        dashed: *dashed,
        label: label.as_deref(),
        start,
        end,
    };
    shapes::emit_connector_shape(em, id, ln, &spec);
}

fn emit_code_block_node(em: &mut SlideEmitter<'_>, ln: &LayoutNode) {
    let NodeKind::CodeBlock {
        code,
        lang,
        line_numbers,
        highlight_lines,
        title,
        code_theme,
    } = &ln.node.kind
    else {
        return;
    };
    let params = codeblock::CodeBlockParams {
        code,
        lang: lang.as_deref(),
        line_numbers: *line_numbers,
        highlight_lines,
        title: title.as_deref(),
        code_theme: code_theme.as_deref(),
    };
    codeblock::emit_codeblock(em, ln, &params);
}

fn emit_table_node(em: &mut SlideEmitter<'_>, ln: &LayoutNode) {
    let NodeKind::Table {
        rows,
        col_widths,
        borders,
        header_fill,
        zebra,
    } = &ln.node.kind
    else {
        return;
    };
    let params = TableParams {
        rows,
        col_widths,
        borders: *borders,
        header_fill: header_fill.as_deref(),
        zebra: *zebra,
    };
    table::emit_table(em, ln, &params);
}

/// Layout containers become a `<p:grpSp>` (when `grouped`) wrapping an optional backing box.
fn emit_container(em: &mut SlideEmitter<'_>, ln: &LayoutNode) {
    if ln.node.grouped {
        let gid = em.alloc_id();
        let name = ln.node.id.as_deref().unwrap_or(&ln.node.tag);
        em.out.push_str(&group_with_properties(
            object_properties(gid, name, &ln.node),
            pt_to_emu(ln.rect.x),
            pt_to_emu(ln.rect.y),
            pt_to_emu(ln.rect.width.max(1.0)),
            pt_to_emu(ln.rect.height.max(1.0)),
        ));
    }
    if has_visible_box(ln) || em.reserved_shape_id(ln).is_some() {
        let id = authored_id(em, ln);
        shapes::emit_box_shape(em, id, ln);
    }
    let mut ordered: Vec<&LayoutNode> = ln.children.iter().collect();
    ordered.sort_by_key(|c| c.style.z_index);
    for child in ordered {
        emit_node(em, child);
    }
    if ln.node.grouped {
        em.out.push_str(GROUP_CLOSE_XML);
    }
}

/// A divider is a borderless box filled with the border colour.
fn emit_divider(em: &mut SlideEmitter<'_>, ln: &LayoutNode) {
    let id = authored_id(em, ln);
    let color = ln.style.border_color.unwrap_or_else(|| {
        em.theme
            .resolve_color("border")
            .unwrap_or(Color::DEFAULT_BORDER)
    });
    let mut filled = ln.clone();
    filled.style.background = Some(Background::Solid(color));
    filled.style.border_width = 0.0;
    filled.style.border_sides = Default::default();
    shapes::emit_box_shape(em, id, &filled);
}

fn has_visible_box(ln: &LayoutNode) -> bool {
    ln.style.background.is_some()
        || ln
            .style
            .background_image
            .as_ref()
            .is_some_and(|b| !b.src.is_empty())
        || ln.style.resolved_borders().has_any()
}
