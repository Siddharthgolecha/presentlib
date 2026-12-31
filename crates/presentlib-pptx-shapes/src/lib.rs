//! Emitters for the individual shape kinds of a slide: boxes and preset geometry, text boxes,
//! bullets, math, connectors, pictures, tables, charts and SmartArt diagrams.
//!
//! [`emit_node`] is the single dispatch point over `NodeKind`.

mod chart_callouts;
mod charts;
mod codeblock;
mod connections;
mod embedded;
pub use embedded::emit_background_audio;
mod model3d;
mod native_text;
mod shapes;
mod smartart;
mod svg_fit;
mod svg_png;
pub use svg_png::{rasterize_svg_fallback_png, rasterize_svg_fallback_with_fonts};
mod table;
mod text_body;
mod widgets;
mod zoom;

pub use crate::connections::reserve_shape_ids;
pub use crate::text_body::build_notes_tx_body;

use presentlib_ir::{Color, NodeKind};
use presentlib_layout::LayoutNode;
use presentlib_pptx_core::SlideEmitter;
use presentlib_pptx_core::drawingml::{GROUP_CLOSE_XML, group_open_for_layout, object_properties};
use presentlib_style::{Background, Display};

use crate::shapes::{BulletList, ConnectorSpec};
use crate::table::TableParams;

/// Slide and layout roots paint layered backgrounds behind their slide-tree objects.
pub fn emit_root_background_layers(em: &mut SlideEmitter<'_>, root: &LayoutNode) {
    if root
        .style
        .background_image
        .as_ref()
        .is_some_and(|b| b.overlay.is_some())
    {
        let id = em.alloc_id();
        shapes::emit_box_shape(em, id, root);
    }
}

/// Emit `ln` and its descendants into `em`.
pub fn emit_node(em: &mut SlideEmitter<'_>, ln: &LayoutNode) {
    if ln.style.display == Display::None {
        return;
    }
    let reserved = em.reserved_shape_id(ln);
    let first_id = em.next_id;

    emit_node_kind(em, ln);

    if reserved.is_none() && em.next_id == first_id {
        return;
    }
    let target = if ln.is_stacking_context() {
        first_id
    } else {
        reserved.unwrap_or(first_id)
    };
    em.object_ids.insert(ln, target);

    if let Some(anim) = ln.node.animate
        && ln.style.animations.is_none()
    {
        let by_paragraph = ln
            .node
            .attrs
            .get("animate-by")
            .is_some_and(|v| v == "paragraph");
        let paragraphs = if by_paragraph && !ln.node.grouped {
            match &ln.node.kind {
                NodeKind::Text { paragraphs, .. } => Some(paragraphs.len()),
                NodeKind::Bullets { items, .. } => Some(bullet_count(items)),
                _ => None,
            }
        } else {
            None
        };
        em.animated.push(presentlib_pptx_core::AnimatedShape {
            id: target,
            animation: anim,
            click_group: ln
                .node
                .attrs
                .get("animate-group")
                .filter(|name| !name.is_empty())
                .cloned(),
            paragraphs: paragraphs.filter(|count| *count > 1),
        });
    }
}

fn bullet_count(items: &[presentlib_ir::BulletItem]) -> usize {
    items
        .iter()
        .map(|item| 1 + bullet_count(&item.children))
        .sum()
}

fn authored_id(em: &mut SlideEmitter<'_>, ln: &LayoutNode) -> u32 {
    em.reserved_shape_id(ln).unwrap_or_else(|| em.alloc_id())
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
        NodeKind::Bullets { .. } => emit_bullets_node(em, ln),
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
        NodeKind::Model3d {
            src,
            poster,
            rotation,
            view,
        } => {
            model3d::emit(em, ln, src, poster, *rotation, view.clone());
        }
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
        } => zoom::emit_zoom(em, ln, *kind, targets, *return_to_zoom),
        NodeKind::Progress { value, max } => widgets::emit_progress(em, ln, *value, *max),
        NodeKind::Meter { .. } => emit_meter_node(em, ln),
        NodeKind::Checkbox { checked, label } => widgets::emit_checkbox(em, ln, *checked, label),
        NodeKind::Fieldset { legend, .. } => {
            widgets::emit_fieldset(em, ln, legend.as_deref(), emit_node);
        }
    }
}

fn emit_bullets_node(em: &mut SlideEmitter<'_>, ln: &LayoutNode) {
    let NodeKind::Bullets {
        items,
        marker,
        indent_pt,
        item_gap_pt,
        start,
        reversed,
        list_type,
    } = &ln.node.kind
    else {
        return;
    };
    let id = authored_id(em, ln);
    let list = BulletList {
        items,
        marker: *marker,
        indent_pt: *indent_pt,
        item_gap_pt: *item_gap_pt,
        start: *start,
        reversed: *reversed,
        list_type: *list_type,
    };
    shapes::emit_bullets_shape(em, id, ln, &list);
}

fn emit_meter_node(em: &mut SlideEmitter<'_>, ln: &LayoutNode) {
    let NodeKind::Meter {
        value,
        min,
        max,
        low,
        high,
        optimum,
    } = &ln.node.kind
    else {
        return;
    };
    let meter = widgets::MeterParams {
        value: *value,
        min: *min,
        max: *max,
        low: *low,
        high: *high,
        optimum: *optimum,
    };
    widgets::emit_meter(em, ln, meter);
}

fn emit_media_node(em: &mut SlideEmitter<'_>, ln: &LayoutNode) {
    let NodeKind::Media {
        kind,
        src,
        poster,
        autoplay,
        loop_playback,
        muted,
        caption_placement,
        tracks,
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
            caption_placement: *caption_placement,
            tracks,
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
        caption,
        footer_row_count,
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
        caption: caption.as_deref(),
        footer_row_count: *footer_row_count,
    };
    table::emit_table(em, ln, &params);
}

/// Layout containers become a `<p:grpSp>` (when `grouped`) wrapping an optional backing box.
fn emit_container(em: &mut SlideEmitter<'_>, ln: &LayoutNode) {
    let prev_link = ln.node.href.as_ref().map(|href| {
        em.active_link
            .replace((href.clone(), ln.node.tooltip.clone()))
    });
    let grouped = ln.node.grouped
        || ((ln.has_z_index_context() || ln.transform_context) && ln.placeholder_match.is_none());
    if grouped {
        let gid = em.alloc_id();
        let fallback = if ln.node.grouped {
            ln.node.tag.as_str()
        } else {
            "CSS stacking context"
        };
        let name = ln.node.id.as_deref().unwrap_or(fallback);
        em.out.push_str(&group_open_for_layout(
            object_properties(gid, name, &ln.node),
            ln,
        ));
    }
    if has_visible_box(ln) || ln.placeholder_match.is_some() || em.reserved_shape_id(ln).is_some() {
        let id = authored_id(em, ln);
        shapes::emit_box_shape(em, id, ln);
    }
    for child in LayoutNode::paint_order(&ln.children) {
        emit_node(em, child);
    }
    if grouped {
        em.out.push_str(GROUP_CLOSE_XML);
    }
    if let Some(prev) = prev_link {
        em.active_link = prev;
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
    let filled = divider_layout_node(ln, color);
    shapes::emit_box_shape(em, id, &filled);
}

fn divider_layout_node(ln: &LayoutNode, color: Color) -> LayoutNode {
    let mut filled = ln.clone();
    filled.style.background = Some(Background::Solid(color));
    filled.style.border_width = 0.0;
    filled.style.border_sides = Default::default();
    filled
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
