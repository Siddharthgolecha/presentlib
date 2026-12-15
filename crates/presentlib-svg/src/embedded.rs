//! Nodes whose body is produced by a dedicated content renderer: tables, code blocks, charts,
//! SmartArt and math.

use presentlib_ir::{NodeKind, TableCellOverlay};
use presentlib_layout::{LayoutNode, Rect, table_cell_rectangles_with_heights};
use presentlib_style::{Background, CaptionSide};

use crate::codeblock::CodeBlockParams;
use crate::renderer::SvgRenderer;
use crate::table::{TableParams, emit_table_svg};

/// Height reserved for a table caption, including its gap to the grid.
const TABLE_CAPTION_RESERVED_PT: f32 = 22.0;
/// Height of the caption text box.
const TABLE_CAPTION_HEIGHT_PT: f32 = 18.0;

impl SvgRenderer<'_> {
    pub(crate) fn emit_code_block_node(&mut self, ln: &LayoutNode) {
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
        let params = CodeBlockParams {
            code,
            lang: lang.as_deref(),
            line_numbers: *line_numbers,
            highlight_lines,
            title: title.as_deref(),
            code_theme: code_theme.as_deref(),
        };
        self.emit_codeblock_svg(ln, &params);
    }

    pub(crate) fn emit_table_node(&mut self, ln: &LayoutNode) {
        let NodeKind::Table {
            rows,
            col_widths,
            borders,
            header_fill,
            zebra,
            caption,
            ..
        } = &ln.node.kind
        else {
            return;
        };
        let caption = caption.as_deref().filter(|paras| !paras.is_empty());
        let caption_bottom = ln.style.caption_side == CaptionSide::Bottom;
        let mut table_ln = ln.clone();
        if caption.is_some() {
            if !caption_bottom {
                table_ln.rect.y += TABLE_CAPTION_RESERVED_PT;
            }
            table_ln.rect.height = (table_ln.rect.height - TABLE_CAPTION_RESERVED_PT).max(20.0);
        }
        let params = TableParams {
            rows,
            col_widths,
            borders: *borders,
            header_fill: header_fill.as_deref(),
            zebra: *zebra,
        };
        emit_table_svg(
            &table_ln,
            &params,
            self.theme,
            self.font_css(),
            &mut self.out,
        );
        if let Some(paragraphs) = caption {
            self.emit_table_caption(ln, &table_ln, paragraphs, caption_bottom);
        }
        let geometry = table_cell_rectangles_with_heights(
            rows,
            col_widths,
            table_ln.rect,
            &table_ln.table_row_heights_pt,
        );
        for (ri, row) in rows.iter().enumerate() {
            for (ci, cell) in row.iter().enumerate() {
                let Some(rect) = geometry.get(ri).and_then(|r| r.get(ci)).copied().flatten() else {
                    continue;
                };
                for overlay in &cell.overlays {
                    if let TableCellOverlay::Visual { node } = overlay {
                        self.emit_visual_overlay(ln, rect, node);
                    }
                }
            }
        }
    }

    fn emit_table_caption(
        &mut self,
        ln: &LayoutNode,
        table_ln: &LayoutNode,
        paragraphs: &[Vec<presentlib_ir::RichSpan>],
        caption_bottom: bool,
    ) {
        let mut cap_ln = ln.clone();
        cap_ln.rect.height = TABLE_CAPTION_HEIGHT_PT;
        if caption_bottom {
            cap_ln.rect.y = table_ln.rect.y + table_ln.rect.height + 4.0;
        }
        cap_ln.style.font_size = (ln.style.font_size * 0.85).max(10.0);
        self.emit_paragraphs_svg(&cap_ln, paragraphs, true);
    }

    /// Draw a node embedded in a table cell, inheriting the table's style but filling `rect`.
    fn emit_visual_overlay(&mut self, table: &LayoutNode, rect: Rect, node: &presentlib_ir::Node) {
        let mut child = table.clone();
        child.rect = rect;
        child.node = node.clone();
        child.children.clear();
        let visual_fill = node
            .attrs
            .get("bg")
            .map(String::as_str)
            .or_else(|| node.attrs.get("background").map(String::as_str))
            .or_else(|| {
                matches!(&node.kind, NodeKind::Shape { .. })
                    .then(|| node.attrs.get("color").map(String::as_str))
                    .flatten()
            })
            .and_then(|c| self.theme.resolve_color(c));
        child.style.background = visual_fill.map(Background::Solid);
        if let Some(color) = node
            .attrs
            .get("color")
            .and_then(|c| self.theme.resolve_color(c))
        {
            child.style.color = color;
        }
        self.emit_node(&child);
    }

    pub(crate) fn emit_chart(&mut self, ln: &LayoutNode, spec: &presentlib_ir::ChartSpec) {
        // Charts print `theme.body_font` as-is, so give them the resolved stack.
        let resolved;
        let theme = if let Some(resolver) = self.opts.font_resolver.as_deref() {
            let mut themed = self.theme.clone();
            themed.body_font = resolver.resolve(&themed.body_font).css_stack();
            resolved = themed;
            &resolved
        } else {
            self.theme
        };
        if self.active_animation {
            presentlib_charts::render_animated_chart_svg(
                spec,
                [ln.rect.x, ln.rect.y, ln.rect.width, ln.rect.height],
                theme,
                &mut self.out,
            );
            return;
        }
        presentlib_charts::render_chart_svg(
            spec,
            ln.rect.x,
            ln.rect.y,
            ln.rect.width,
            ln.rect.height,
            theme,
            &mut self.out,
        );
    }

    pub(crate) fn emit_math(&mut self, ln: &LayoutNode, latex: &str) {
        let r = ln.rect;
        let pad = &ln.style.padding;
        presentlib_math::render_math_svg_with_params(
            &presentlib_math::MathSvgParams {
                latex,
                x: r.x + pad.left,
                y: r.y + pad.top,
                width: (r.width - pad.horizontal()).max(1.0),
                height: (r.height - pad.vertical()).max(1.0),
                font_size_pt: ln.effective_font_size,
                color_css: &ln.style.color.to_css(),
            },
            &mut self.out,
        );
    }

    pub(crate) fn emit_smartart(&mut self, ln: &LayoutNode, spec: &presentlib_ir::SmartArtSpec) {
        let layout = presentlib_smartart::compute_layout(
            spec,
            ln.rect.width,
            ln.rect.height,
            &crate::smartart_style(ln),
            self.theme,
        );
        let render = if self.active_animation {
            presentlib_smartart::render_animated_smartart_svg
        } else {
            presentlib_smartart::render_smartart_svg_with_params
        };
        render(
            &presentlib_smartart::SmartArtSvgParams {
                spec,
                layout: &layout,
                x: ln.rect.x,
                y: ln.rect.y,
                width: ln.rect.width,
                height: ln.rect.height,
                base_dir: self.opts.base_dir.as_deref(),
                assets: self.opts.asset_source(),
                font_resolver: self.opts.font_resolver.as_deref(),
                theme: self.theme,
            },
            &mut self.defs,
            &mut self.def_counter,
            &mut self.out,
        );
    }
}
