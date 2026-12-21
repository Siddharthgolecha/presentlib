//! Shape table text with the same paragraph renderer as ordinary slide text.

use presentlib_ir::{HAlign, Node, NodeKind, Spacing, TableCell, VAlign, Weight};
use presentlib_layout::{DEFAULT_TABLE_CELL_PADDING, LayoutNode, Rect, table_cell_font_size};

use super::TableStyle;
use crate::renderer::SvgRenderer;

pub(super) fn emit_cell_text(
    cell: &TableCell,
    rect: Rect,
    table: &TableStyle<'_>,
    renderer: &mut SvgRenderer<'_>,
) {
    let paragraphs = if cell.paragraphs.is_empty() {
        std::slice::from_ref(&cell.spans)
    } else {
        &cell.paragraphs
    };
    if paragraphs.iter().all(Vec::is_empty) {
        return;
    }
    let mut style = table.ln.style.clone();
    style.font_size = table_cell_font_size(paragraphs, style.font_size);
    style.line_height = style.line_height.max(1.2);
    style.font_weight = if cell.header {
        Weight::Bold
    } else {
        Weight::Regular
    };
    style.color = cell
        .text_color
        .as_deref()
        .and_then(|token| table.theme.resolve_color(token))
        .unwrap_or(style.color);
    style.text_align = cell
        .align
        .unwrap_or(if style.dir == presentlib_ir::TextDir::Rtl {
            HAlign::Right
        } else {
            HAlign::Left
        });
    style.vertical_align = cell.valign.unwrap_or(VAlign::Middle);
    let [top, right, bottom, left] = cell.padding.unwrap_or(DEFAULT_TABLE_CELL_PADDING);
    style.padding = Spacing {
        top,
        right,
        bottom,
        left,
    };
    let size = style.font_size;
    let mut node = Node::new(
        if cell.header { "th" } else { "td" },
        NodeKind::Text {
            paragraphs: Vec::new(),
            text_style: None,
            wrap: true,
            autofit: false,
        },
    );
    node.span = table.ln.node.span;
    node.id.clone_from(&table.ln.node.id);
    renderer.emit_paragraphs_svg(&LayoutNode::leaf(rect, node, style, size), paragraphs, true);
}
