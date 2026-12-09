//! `NodeKind` dispatch for SVG rendering.

use presentlib_ir::{Color, ImageFit, NodeKind};
use presentlib_layout::LayoutNode;
use presentlib_style::Display;

use crate::composites::{CodeBlockParams, TableParams, emit_codeblock_svg, emit_table_svg};
use crate::escape::svg_escape;
use crate::renderer::SvgRenderer;
use crate::text::BulletList;

/// Debug-overlay colour for `show_boxes`.
const DEBUG_BOX_STROKE: &str = "#0F62FE";

fn opacity_attr(ln: &LayoutNode) -> String {
    if (ln.style.opacity - 1.0).abs() > 0.005 {
        format!(" opacity=\"{:.3}\"", ln.style.opacity)
    } else {
        String::new()
    }
}

fn image_preserve_aspect_ratio(fit: ImageFit) -> &'static str {
    match fit {
        ImageFit::Stretch => "none",
        ImageFit::Cover => "xMidYMid slice",
        ImageFit::Contain => "xMidYMid meet",
    }
}

impl SvgRenderer<'_> {
    pub(crate) fn emit_node(&mut self, ln: &LayoutNode) {
        if ln.style.display == Display::None {
            return;
        }
        let opacity = opacity_attr(ln);

        match &ln.node.kind {
            NodeKind::Row { .. }
            | NodeKind::Column { .. }
            | NodeKind::Grid { .. }
            | NodeKind::Stack { .. }
            | NodeKind::Box { .. } => self.emit_container(ln, &opacity),
            NodeKind::Text {
                paragraphs, wrap, ..
            } => {
                self.emit_backing_rect(ln, &opacity);
                self.emit_paragraphs_svg(ln, paragraphs, *wrap);
            }
            NodeKind::Bullets {
                items,
                marker,
                indent_pt,
                item_gap_pt,
            } => {
                self.emit_backing_rect(ln, &opacity);
                let list = BulletList {
                    items,
                    marker: *marker,
                    indent_pt: *indent_pt,
                    item_gap_pt: *item_gap_pt,
                };
                self.emit_bullets_svg(ln, &list);
            }
            NodeKind::Shape { shape, label } => {
                self.emit_shape(ln, *shape, &opacity);
                if let Some(paras) = label {
                    self.emit_paragraphs_svg(ln, paras, true);
                }
            }
            NodeKind::Divider { .. } => self.emit_divider(ln),
            NodeKind::Image { src, fit, .. } => self.emit_image(ln, src, *fit),
            NodeKind::Connector {
                routing,
                arrow,
                dashed,
                label,
                ..
            } => {
                let spec = crate::connector::ConnectorSpec {
                    routing: *routing,
                    arrow: *arrow,
                    dashed: *dashed,
                    label: label.as_deref(),
                };
                self.emit_connector(ln, &spec, &opacity);
            }
            NodeKind::Spacer => {}
            NodeKind::Math { latex } => {
                self.emit_backing_rect(ln, &opacity);
                self.emit_math(ln, latex);
            }
            NodeKind::CodeBlock {
                code,
                lang,
                line_numbers,
                highlight_lines,
                title,
                code_theme,
            } => {
                let params = CodeBlockParams {
                    code,
                    lang: lang.as_deref(),
                    line_numbers: *line_numbers,
                    highlight_lines,
                    title: title.as_deref(),
                    code_theme: code_theme.as_deref(),
                };
                emit_codeblock_svg(
                    ln,
                    &params,
                    self.theme,
                    &mut self.defs,
                    &mut self.def_counter,
                    &mut self.out,
                );
            }
            NodeKind::Chart(spec) => {
                presentlib_charts::render_chart_svg(
                    spec,
                    ln.rect.x,
                    ln.rect.y,
                    ln.rect.width,
                    ln.rect.height,
                    self.theme,
                    &mut self.out,
                );
            }
            NodeKind::SmartArt(spec) => self.emit_smartart(ln, spec),
            NodeKind::Table {
                rows,
                col_widths,
                borders,
                header_fill,
                zebra,
            } => {
                let params = TableParams {
                    rows,
                    col_widths,
                    borders: *borders,
                    header_fill: header_fill.as_deref(),
                    zebra: *zebra,
                };
                emit_table_svg(ln, &params, self.theme, &mut self.out);
            }
        }

        if self.opts.show_boxes && ln.node.tag != "spacer" {
            self.emit_debug_box(ln);
        }
    }

    fn emit_container(&mut self, ln: &LayoutNode, opacity: &str) {
        if ln.node.grouped {
            self.out.push_str("  <g data-group=\"true\">\n");
        }
        self.emit_backing_rect(ln, opacity);
        let mut ordered: Vec<&LayoutNode> = ln.children.iter().collect();
        ordered.sort_by_key(|c| c.style.z_index);
        for child in ordered {
            self.emit_node(child);
        }
        if ln.node.grouped {
            self.out.push_str("  </g>\n");
        }
    }

    fn emit_divider(&mut self, ln: &LayoutNode) {
        let r = ln.rect;
        let color = ln.style.border_color.unwrap_or_else(|| {
            self.theme
                .resolve_color("border")
                .unwrap_or(Color::DEFAULT_BORDER)
        });
        self.out.push_str(&format!(
            "  <rect x=\"{:.2}\" y=\"{:.2}\" width=\"{:.2}\" height=\"{:.2}\" fill=\"{}\"/>\n",
            r.x,
            r.y,
            r.width.max(0.5),
            r.height.max(0.5),
            color.to_css()
        ));
    }

    /// Cropped images are drawn oversized and clipped to the node rectangle.
    fn emit_image(&mut self, ln: &LayoutNode, src: &str, fit: ImageFit) {
        let r = ln.rect;
        if let Some([t, cr, b, l]) = ln.image_src_rect {
            self.def_counter += 1;
            let cid = format!("img-clip-{}", self.def_counter);
            let vis_w = (1.0 - l - cr).max(0.05);
            let vis_h = (1.0 - t - b).max(0.05);
            let full_w = r.width / vis_w;
            let full_h = r.height / vis_h;
            let ix = r.x - l * full_w;
            let iy = r.y - t * full_h;
            self.defs.push_str(&format!(
                "    <clipPath id=\"{cid}\"><rect x=\"{:.2}\" y=\"{:.2}\" width=\"{:.2}\" height=\"{:.2}\"/></clipPath>\n",
                r.x, r.y, r.width, r.height
            ));
            self.out.push_str(&format!(
                "  <image x=\"{ix:.2}\" y=\"{iy:.2}\" width=\"{full_w:.2}\" height=\"{full_h:.2}\" href=\"{}\" preserveAspectRatio=\"none\" clip-path=\"url(#{cid})\"/>\n",
                svg_escape(src)
            ));
        } else {
            self.out.push_str(&format!(
                "  <image x=\"{:.2}\" y=\"{:.2}\" width=\"{:.2}\" height=\"{:.2}\" href=\"{}\" preserveAspectRatio=\"{}\"/>\n",
                r.x,
                r.y,
                r.width,
                r.height,
                svg_escape(src),
                image_preserve_aspect_ratio(fit)
            ));
        }
    }

    fn emit_math(&mut self, ln: &LayoutNode, latex: &str) {
        let r = ln.rect;
        let pad = &ln.style.padding;
        presentlib_math::render_math_svg(
            latex,
            r.x + pad.left,
            r.y + pad.top,
            (r.width - pad.horizontal()).max(1.0),
            (r.height - pad.vertical()).max(1.0),
            ln.effective_font_size,
            &ln.style.color.to_css(),
            &mut self.out,
        );
    }

    fn emit_smartart(&mut self, ln: &LayoutNode, spec: &presentlib_ir::SmartArtSpec) {
        let layout = presentlib_smartart::compute_layout(
            spec,
            ln.rect.width,
            ln.rect.height,
            &crate::smartart_style(ln),
            self.theme,
        );
        presentlib_smartart::render_smartart_svg(
            spec,
            &layout,
            ln.rect.x,
            ln.rect.y,
            ln.rect.width,
            ln.rect.height,
            self.opts.base_dir.as_deref(),
            self.theme,
            &mut self.defs,
            &mut self.def_counter,
            &mut self.out,
        );
    }

    fn emit_debug_box(&mut self, ln: &LayoutNode) {
        let r = ln.rect;
        self.out.push_str(&format!(
            "  <rect x=\"{:.2}\" y=\"{:.2}\" width=\"{:.2}\" height=\"{:.2}\" fill=\"none\" stroke=\"{DEBUG_BOX_STROKE}\" stroke-width=\"0.75\" stroke-dasharray=\"3,2\" opacity=\"0.6\"/>\n",
            r.x, r.y, r.width, r.height
        ));
    }
}
