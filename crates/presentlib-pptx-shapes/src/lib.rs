//! Emitters for the individual shape kinds of a slide: boxes and preset geometry, text boxes,
//! bullets, math, connectors, pictures, tables, charts and SmartArt diagrams.
//!
//! [`emit_node`] is the single dispatch point over `NodeKind`.

mod charts;
mod codeblock;
mod embedded;
mod shapes;
mod smartart;
mod svg_png;
mod table;
mod text_body;

pub use crate::text_body::build_notes_tx_body;

use presentlib_ir::units::pt_to_emu;
use presentlib_ir::{Color, NodeKind};
use presentlib_layout::LayoutNode;
use presentlib_pptx_core::SlideEmitter;
use presentlib_pptx_core::drawingml::{GROUP_CLOSE_XML, group_with_properties, object_properties};
use presentlib_style::{Background, Display};
use std::collections::HashMap;

use crate::shapes::{BulletList, ConnectorSpec};
use crate::table::TableParams;

/// Emit `ln` and its descendants into `em`.
pub fn emit_node(em: &mut SlideEmitter<'_>, ln: &LayoutNode) {
    if ln.style.display == Display::None {
        return;
    }
    let first_id = em.next_id;

    emit_node_kind(em, ln);

    if let Some(anim) = ln.node.animate
        && em.next_id > first_id
    {
        em.animated.push((first_id, anim));
    }
}

/// Reserve IDs for every authored node before any shape is emitted, so connectors can
/// reference later shapes and shapes nested in groups with slide-local identity.
pub fn reserve_shape_ids(em: &mut SlideEmitter<'_>, nodes: &[LayoutNode]) {
    fn visit(node: &LayoutNode, ids: &mut HashMap<String, u32>, next: &mut u32) {
        if let Some(id) = node.node.id.as_ref() {
            ids.entry(id.clone()).or_insert_with(|| {
                let assigned = *next;
                *next += 1;
                assigned
            });
        }
        for child in &node.children {
            visit(child, ids, next);
        }
    }
    let mut next = 2;
    for node in nodes {
        visit(node, &mut em.shape_ids, &mut next);
    }
    em.next_id = next;
}

fn authored_id(em: &mut SlideEmitter<'_>, ln: &LayoutNode) -> u32 {
    em.node_id(ln.node.id.as_deref())
        .unwrap_or_else(|| em.alloc_id())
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
        from,
        to,
        ..
    } = &ln.node.kind
    else {
        return;
    };
    let id = authored_id(em, ln);
    let spec = ConnectorSpec {
        routing: *routing,
        arrow: *arrow,
        dashed: *dashed,
        label: label.as_deref(),
        start_shape: em.node_id(from.as_deref()),
        end_shape: em.node_id(to.as_deref()),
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
        let gid = authored_id(em, ln);
        let name = ln.node.id.as_deref().unwrap_or(&ln.node.tag);
        em.out.push_str(&group_with_properties(
            object_properties(gid, name, &ln.node),
            pt_to_emu(ln.rect.x),
            pt_to_emu(ln.rect.y),
            pt_to_emu(ln.rect.width.max(1.0)),
            pt_to_emu(ln.rect.height.max(1.0)),
        ));
    }
    if has_visible_box(ln) {
        let id = em.alloc_id();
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
