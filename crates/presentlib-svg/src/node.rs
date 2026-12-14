//! `NodeKind` dispatch for SVG rendering.

use presentlib_ir::{Color, ImageFit, MediaKind, NodeKind, TableCellOverlay};
use presentlib_layout::{LayoutNode, table_cell_rectangles_with_heights};
use presentlib_style::{Background, Display};

use crate::composites::{CodeBlockParams, TableParams, emit_codeblock_svg, emit_table_svg};
use crate::escape::{base64_encode, svg_escape};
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

/// Numerical parameters and thresholds for `<meter>` widget rendering.
struct MeterParams {
    value: f32,
    min: f32,
    max: f32,
    low: Option<f32>,
    high: Option<f32>,
    optimum: Option<f32>,
}

impl MeterParams {
    fn ratio(&self) -> f32 {
        ((self.value - self.min) / (self.max - self.min).max(1e-6)).clamp(0.0, 1.0)
    }
}

impl SvgRenderer<'_> {
    pub(crate) fn emit_node(&mut self, ln: &LayoutNode) {
        if ln.style.display == Display::None {
            return;
        }
        let opacity = opacity_attr(ln);

        let link_href = ln
            .node
            .href
            .as_deref()
            .filter(|h| presentlib_ir::security::safe_hyperlink(h));
        if let Some(href) = link_href {
            self.out
                .push_str(&format!(r#"<a href="{}">"#, svg_escape(href)));
            if let Some(title) = ln.node.tooltip.as_deref() {
                self.out
                    .push_str(&format!("<title>{}</title>", svg_escape(title)));
            }
        }
        let semantics = if ln.node.is_decorative() {
            Some(String::from(r#"<g aria-hidden="true">"#))
        } else {
            ln.node.alt_text().map(|description| {
                format!(r#"<g role="img" aria-label="{}">"#, svg_escape(description))
            })
        };
        if let Some(start) = &semantics {
            self.out.push_str(start);
        }
        let transformed = ln.style.rotate_deg.abs() > 0.01 || ln.style.flip_v;
        if transformed {
            let r = ln.image_content_rect.unwrap_or(ln.rect);
            let cx = r.x + r.width / 2.0;
            let cy = r.y + r.height / 2.0;
            let flip = if ln.style.flip_v { -1 } else { 1 };
            self.out.push_str(&format!(
                r#"<g transform="translate({cx:.4} {cy:.4}) rotate({:.4}) scale(1 {flip}) translate({:.4} {:.4})">"#,
                ln.style.rotate_deg, -cx, -cy,
            ));
        }
        self.emit_node_kind(ln, &opacity);
        if transformed {
            self.out.push_str("</g>");
        }
        if semantics.is_some() {
            self.out.push_str("</g>");
        }
        if link_href.is_some() {
            self.out.push_str("</a>");
        }

        if self.opts.show_boxes && ln.node.tag != "spacer" {
            self.emit_debug_box(ln);
        }
    }

    fn emit_node_kind(&mut self, ln: &LayoutNode, opacity: &str) {
        match &ln.node.kind {
            NodeKind::Row { .. }
            | NodeKind::Column { .. }
            | NodeKind::Grid { .. }
            | NodeKind::Stack { .. }
            | NodeKind::Box { .. }
            | NodeKind::Diagram { .. } => self.emit_container(ln, opacity),
            NodeKind::Text {
                paragraphs, wrap, ..
            } => {
                self.emit_backing_rect(ln, opacity);
                self.emit_paragraphs_svg(ln, paragraphs, *wrap);
            }
            NodeKind::Bullets { .. } => self.emit_bullets_node(ln, opacity),
            NodeKind::Shape { shape, label } => {
                self.emit_shape(ln, *shape, opacity);
                if let Some(paras) = label {
                    self.emit_paragraphs_svg(
                        ln,
                        paras,
                        ln.style
                            .white_space
                            .is_none_or(presentlib_style::WhiteSpace::wraps),
                    );
                }
            }
            NodeKind::Divider { .. } => self.emit_divider(ln),
            NodeKind::Image { src, fit, .. } => self.emit_image(ln, src, *fit),
            NodeKind::Svg { raw_svg, .. } => {
                self.emit_inline_svg(ln, raw_svg, opacity);
            }
            NodeKind::Icon { name, stroke_width } => {
                self.emit_icon(ln, name, *stroke_width, opacity);
            }
            NodeKind::Media {
                kind, src, poster, ..
            } => {
                self.emit_media(ln, *kind, src, poster.as_deref(), opacity);
            }
            NodeKind::Connector { .. } => self.emit_connector_node(ln, opacity),
            NodeKind::Spacer => {}
            NodeKind::Math { latex } => {
                self.emit_backing_rect(ln, opacity);
                self.emit_math(ln, latex);
            }
            NodeKind::CodeBlock { .. } => self.emit_code_block_node(ln),
            NodeKind::Chart(spec) => self.emit_chart(ln, spec),
            NodeKind::SmartArt(spec) => self.emit_smartart(ln, spec),
            NodeKind::Table { .. } => self.emit_table_node(ln),
            NodeKind::Zoom { kind, targets, .. } => self.emit_zoom(ln, *kind, targets, opacity),
            NodeKind::Progress { value, max } => self.emit_progress_svg(ln, *value, *max, opacity),
            NodeKind::Meter {
                value,
                min,
                max,
                low,
                high,
                optimum,
            } => {
                let params = MeterParams {
                    value: *value,
                    min: *min,
                    max: *max,
                    low: *low,
                    high: *high,
                    optimum: *optimum,
                };
                self.emit_meter_svg(ln, &params, opacity);
            }
            NodeKind::Checkbox { checked, label } => {
                self.emit_checkbox_svg(ln, *checked, label, opacity);
            }
            NodeKind::Fieldset { legend, .. } => {
                self.emit_fieldset_svg(ln, legend.as_deref(), opacity);
            }
        }
    }

    fn resolve_bar_track_color(&self, ln: &LayoutNode) -> Color {
        match &ln.style.background {
            Some(Background::Solid(c)) => *c,
            _ => self
                .theme
                .resolve_color("surface")
                .unwrap_or(Color::rgb(230, 233, 238)),
        }
    }

    fn resolve_meter_color(&self, params: &MeterParams) -> Color {
        let green = self
            .theme
            .resolve_color("green")
            .unwrap_or(Color::rgb(25, 128, 56));
        let orange = self
            .theme
            .resolve_color("orange")
            .unwrap_or(Color::rgb(255, 131, 43));
        let red = self
            .theme
            .resolve_color("red")
            .unwrap_or(Color::rgb(218, 30, 40));
        let in_low = params.low.is_some_and(|l| params.value < l);
        let in_high = params.high.is_some_and(|h| params.value > h);
        match params.optimum {
            Some(opt) if params.low.is_some_and(|l| opt < l) => {
                if in_low {
                    green
                } else if in_high {
                    red
                } else {
                    orange
                }
            }
            Some(opt) if params.high.is_some_and(|h| opt > h) => {
                if in_high {
                    green
                } else if in_low {
                    red
                } else {
                    orange
                }
            }
            _ => {
                if in_low || in_high {
                    orange
                } else {
                    green
                }
            }
        }
    }

    fn emit_progress_svg(&mut self, ln: &LayoutNode, value: Option<f32>, max: f32, opacity: &str) {
        let ratio = value
            .map(|v| (v / max.max(1e-6)).clamp(0.0, 1.0))
            .unwrap_or(0.35);
        let fill = ln
            .style
            .accent_color
            .or_else(|| self.theme.resolve_color("primary"))
            .unwrap_or(Color::DEFAULT_PRIMARY);
        let track = self.resolve_bar_track_color(ln);
        self.emit_bar_widget_svg(ln, ratio, track, fill, opacity);
    }

    fn emit_meter_svg(&mut self, ln: &LayoutNode, params: &MeterParams, opacity: &str) {
        let ratio = params.ratio();
        let fill = ln
            .style
            .accent_color
            .unwrap_or_else(|| self.resolve_meter_color(params));
        let track = self.resolve_bar_track_color(ln);
        self.emit_bar_widget_svg(ln, ratio, track, fill, opacity);
    }

    fn emit_bar_widget_svg(
        &mut self,
        ln: &LayoutNode,
        ratio: f32,
        track: Color,
        fill: Color,
        opacity: &str,
    ) {
        let r = ln.rect;
        let rx = if ln.style.border_radius > 0.0 {
            ln.style.border_radius.min(r.height * 0.5)
        } else {
            (r.height * 0.5).min(6.0)
        };
        self.out.push_str(&format!(
            r#"<rect x="{:.2}" y="{:.2}" width="{:.2}" height="{:.2}" rx="{rx:.2}" fill="{}"{opacity}/>"#,
            r.x,
            r.y,
            r.width.max(1.0),
            r.height.max(1.0),
            track.to_css(),
        ));
        let fw = r.width * ratio;
        if fw > 0.5 {
            self.out.push_str(&format!(
                r#"<rect x="{:.2}" y="{:.2}" width="{:.2}" height="{:.2}" rx="{rx:.2}" fill="{}"{opacity}/>"#,
                r.x,
                r.y,
                fw,
                r.height.max(1.0),
                fill.to_css(),
            ));
        }
    }

    fn emit_checkbox_svg(
        &mut self,
        ln: &LayoutNode,
        checked: bool,
        label: &[presentlib_ir::RichSpan],
        opacity: &str,
    ) {
        let r = ln.rect;
        let box_size = 12.0f32.min(r.height.max(8.0));
        let box_y = r.y + ((r.height - box_size) / 2.0).max(0.0);
        let primary = ln
            .style
            .accent_color
            .or_else(|| self.theme.resolve_color("primary"))
            .unwrap_or(Color::DEFAULT_PRIMARY);
        let border = self
            .theme
            .resolve_color("border")
            .unwrap_or(Color::DEFAULT_BORDER);
        let rx = if ln.style.border_radius > 0.0 {
            ln.style.border_radius.min(box_size * 0.5)
        } else {
            2.2
        };
        let fill = if checked {
            primary.to_css()
        } else {
            self.theme.background.to_css()
        };
        let stroke = if checked {
            primary.to_css()
        } else {
            border.to_css()
        };
        self.out.push_str(&format!(
            r#"<rect x="{:.2}" y="{:.2}" width="{box_size:.2}" height="{box_size:.2}" rx="{rx:.2}" fill="{fill}" stroke="{stroke}" stroke-width="1.2"{opacity}/>"#,
            r.x, box_y
        ));
        if checked {
            self.out.push_str(&format!(
                r##"<text x="{:.2}" y="{:.2}" font-size="9" font-weight="700" fill="#FFFFFF" text-anchor="middle" dominant-baseline="central">✓</text>"##,
                r.x + box_size * 0.5,
                box_y + box_size * 0.52,
            ));
        }
        if !label.is_empty() {
            let mut lbl_ln = ln.clone();
            lbl_ln.rect.x = r.x + box_size + 6.0;
            lbl_ln.rect.width = (r.width - box_size - 6.0).max(10.0);
            let paras = [label.to_vec()];
            self.emit_paragraphs_svg(&lbl_ln, &paras, true);
        }
    }

    fn emit_fieldset_svg(
        &mut self,
        ln: &LayoutNode,
        legend: Option<&[presentlib_ir::RichSpan]>,
        opacity: &str,
    ) {
        let r = ln.rect;
        let y_off = if legend.is_some() { 6.0 } else { 0.0 };
        let border = ln
            .style
            .border_color
            .or_else(|| self.theme.resolve_color("border"))
            .unwrap_or(Color::DEFAULT_BORDER);
        let bw = if ln.style.border_width > 0.0 {
            ln.style.border_width
        } else {
            1.0
        };
        self.out.push_str(&format!(
            r#"<rect x="{:.2}" y="{:.2}" width="{:.2}" height="{:.2}" rx="4" fill="none" stroke="{}" stroke-width="{bw:.2}"{opacity}/>"#,
            r.x,
            r.y + y_off,
            r.width.max(1.0),
            (r.height - y_off).max(1.0),
            border.to_css(),
        ));
        if let Some(spans) = legend
            && !spans.is_empty()
        {
            let text_len: usize = spans.iter().map(|s| s.text.chars().count()).sum();
            let lw = ((text_len as f32) * 7.2 + 12.0).clamp(32.0, (r.width - 20.0).max(32.0));
            self.out.push_str(&format!(
                r#"<rect x="{:.2}" y="{:.2}" width="{lw:.2}" height="14" fill="{}"/>"#,
                r.x + 10.0,
                r.y,
                self.theme.background.to_css(),
            ));
            let mut leg_ln = ln.clone();
            leg_ln.rect.x = r.x + 14.0;
            leg_ln.rect.y = r.y;
            leg_ln.rect.width = lw - 8.0;
            leg_ln.rect.height = 14.0;
            let paras = [spans.to_vec()];
            self.emit_paragraphs_svg(&leg_ln, &paras, false);
        }
        for child in &ln.children {
            self.emit_node(child);
        }
    }

    fn emit_bullets_node(&mut self, ln: &LayoutNode, opacity: &str) {
        let NodeKind::Bullets {
            items,
            marker,
            indent_pt,
            item_gap_pt,
            ..
        } = &ln.node.kind
        else {
            return;
        };
        self.emit_backing_rect(ln, opacity);
        let list = BulletList {
            items,
            marker: *marker,
            indent_pt: *indent_pt,
            item_gap_pt: *item_gap_pt,
        };
        self.emit_bullets_svg(ln, &list);
    }

    fn emit_connector_node(&mut self, ln: &LayoutNode, opacity: &str) {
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
        let spec = crate::connector::ConnectorSpec {
            routing: *routing,
            arrow: *arrow,
            dashed: *dashed,
            label: label.as_deref(),
        };
        self.emit_connector(ln, &spec, opacity);
    }

    fn emit_code_block_node(&mut self, ln: &LayoutNode) {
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
        self.emit_code_block(ln, &params);
    }

    fn emit_table_node(&mut self, ln: &LayoutNode) {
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
        let mut table_ln = ln.clone();
        let has_caption = caption.as_ref().is_some_and(|p| !p.is_empty());
        let caption_bottom = ln.style.caption_side == presentlib_style::CaptionSide::Bottom;
        if has_caption {
            if !caption_bottom {
                table_ln.rect.y += 22.0;
            }
            table_ln.rect.height = (table_ln.rect.height - 22.0).max(20.0);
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
        if let Some(cap_paras) = caption
            && !cap_paras.is_empty()
        {
            let mut cap_ln = ln.clone();
            cap_ln.rect.height = 18.0;
            if caption_bottom {
                cap_ln.rect.y = table_ln.rect.y + table_ln.rect.height + 4.0;
            }
            cap_ln.style.font_size = (ln.style.font_size * 0.85).max(10.0);
            self.emit_paragraphs_svg(&cap_ln, cap_paras, true);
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
                        let mut child = ln.clone();
                        child.rect = rect;
                        child.node = (**node).clone();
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
                }
            }
        }
    }

    fn emit_code_block(&mut self, ln: &LayoutNode, params: &CodeBlockParams<'_>) {
        emit_codeblock_svg(
            ln,
            params,
            self.theme,
            self.font_css(),
            &mut self.defs,
            &mut self.def_counter,
            &mut self.out,
        );
    }

    fn emit_chart(&mut self, ln: &LayoutNode, spec: &presentlib_ir::ChartSpec) {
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

    /// Cropped or rounded images use an SVG `<clipPath>`.
    fn emit_image(&mut self, ln: &LayoutNode, src: &str, fit: ImageFit) {
        let Some(src) = self.opts.asset_source().image_data_url(src) else {
            return;
        };
        let r = ln.image_content_rect.unwrap_or(ln.rect);
        if r.width <= 0.0 || r.height <= 0.0 {
            return;
        }
        let fit = if ln.image_content_rect.is_some() {
            ImageFit::Stretch
        } else {
            fit
        };
        let rx = if ln.style.border_radius > 0.0 {
            ln.style.border_radius.min(r.width.min(r.height) * 0.5)
        } else {
            0.0
        };
        let corner = crate::paint::corner_path(ln, r);
        if let Some([t, cr, b, l]) = ln.image_src_rect {
            self.def_counter += 1;
            let cid = format!("img-clip-{}", self.def_counter);
            let vis_w = (1.0 - l - cr).max(0.05);
            let vis_h = (1.0 - t - b).max(0.05);
            let full_w = r.width / vis_w;
            let full_h = r.height / vis_h;
            let ix = r.x - l * full_w;
            let iy = r.y - t * full_h;
            if let Some(path) = &corner {
                self.defs.push_str(&format!(
                    "    <clipPath id=\"{cid}\"><path d=\"{path}\"/></clipPath>\n"
                ));
            } else {
                self.defs.push_str(&format!(
                "    <clipPath id=\"{cid}\"><rect x=\"{:.2}\" y=\"{:.2}\" width=\"{:.2}\" height=\"{:.2}\" rx=\"{rx:.2}\"/></clipPath>\n",
                r.x, r.y, r.width, r.height
            ));
            }
            self.out.push_str(&format!(
                "  <image x=\"{ix:.2}\" y=\"{iy:.2}\" width=\"{full_w:.2}\" height=\"{full_h:.2}\" href=\"{}\" preserveAspectRatio=\"none\" clip-path=\"url(#{cid})\"/>\n",
                svg_escape(&src)
            ));
        } else if rx > 0.0 || corner.is_some() {
            self.def_counter += 1;
            let cid = format!("img-clip-{}", self.def_counter);
            if let Some(path) = &corner {
                self.defs.push_str(&format!(
                    "    <clipPath id=\"{cid}\"><path d=\"{path}\"/></clipPath>\n"
                ));
            } else {
                self.defs.push_str(&format!(
                "    <clipPath id=\"{cid}\"><rect x=\"{:.2}\" y=\"{:.2}\" width=\"{:.2}\" height=\"{:.2}\" rx=\"{rx:.2}\"/></clipPath>\n",
                r.x, r.y, r.width, r.height
            ));
            }
            self.out.push_str(&format!(
                "  <image x=\"{:.2}\" y=\"{:.2}\" width=\"{:.2}\" height=\"{:.2}\" href=\"{}\" preserveAspectRatio=\"{}\" clip-path=\"url(#{cid})\"/>\n",
                r.x,
                r.y,
                r.width,
                r.height,
                svg_escape(&src),
                image_preserve_aspect_ratio(fit)
            ));
        } else {
            self.out.push_str(&format!(
                "  <image x=\"{:.2}\" y=\"{:.2}\" width=\"{:.2}\" height=\"{:.2}\" href=\"{}\" preserveAspectRatio=\"{}\"/>\n",
                r.x,
                r.y,
                r.width,
                r.height,
                svg_escape(&src),
                image_preserve_aspect_ratio(fit)
            ));
        }
    }

    fn emit_inline_svg(&mut self, ln: &LayoutNode, raw_svg: &str, opacity: &str) {
        let r = ln.rect;
        if !presentlib_ir::security::safe_svg(raw_svg) {
            return;
        }
        // Browsers render an SVG referenced by <image> in image mode, which
        // disables scripts and keeps authored markup outside Studio's DOM.
        let data = base64_encode(raw_svg.as_bytes());
        self.out.push_str(&format!(
            "  <image x=\"{:.2}\" y=\"{:.2}\" width=\"{:.2}\" height=\"{:.2}\" href=\"data:image/svg+xml;base64,{data}\"{opacity}/>\n",
            r.x, r.y, r.width, r.height
        ));
    }

    fn emit_icon(&mut self, ln: &LayoutNode, name: &str, stroke_width: f32, opacity: &str) {
        let Some(inner) = presentlib_ir::icons::icon_svg_inner(name) else {
            return;
        };
        let r = ln.rect;
        self.out.push_str(&format!(
            "  <svg x=\"{:.2}\" y=\"{:.2}\" width=\"{:.2}\" height=\"{:.2}\" viewBox=\"0 0 24 24\" fill=\"none\" stroke=\"{}\" stroke-width=\"{stroke_width:.2}\" stroke-linecap=\"round\" stroke-linejoin=\"round\"{opacity}>{inner}</svg>\n",
            r.x,
            r.y,
            r.width,
            r.height,
            ln.style.color.to_css()
        ));
    }

    fn emit_media(
        &mut self,
        ln: &LayoutNode,
        kind: MediaKind,
        src: &str,
        poster: Option<&str>,
        opacity: &str,
    ) {
        let r = ln.rect;
        if let Some(p) = poster.and_then(|src| self.opts.asset_source().image_data_url(src)) {
            self.out.push_str(&format!(
                "  <image x=\"{:.2}\" y=\"{:.2}\" width=\"{:.2}\" height=\"{:.2}\" href=\"{}\" preserveAspectRatio=\"xMidYMid slice\"{opacity}/>\n",
                r.x, r.y, r.width, r.height, svg_escape(&p)
            ));
        } else {
            let fill = match kind {
                MediaKind::Video => "#18202e",
                MediaKind::Audio => "#202938",
            };
            self.out.push_str(&format!(
                "  <rect x=\"{:.2}\" y=\"{:.2}\" width=\"{:.2}\" height=\"{:.2}\" rx=\"6\" fill=\"{fill}\"{opacity}/>\n",
                r.x, r.y, r.width, r.height
            ));
        }
        let cx = r.x + r.width * 0.5;
        let cy = r.y + r.height * 0.5;
        let rad = (r.width.min(r.height) * 0.16).clamp(10.0, 24.0);
        self.out.push_str(&format!(
            "  <circle cx=\"{cx:.2}\" cy=\"{cy:.2}\" r=\"{rad:.2}\" fill=\"rgba(255,255,255,0.22)\"/>\n"
        ));
        self.out.push_str(&format!(
            "  <polygon points=\"{:.2},{:.2} {:.2},{:.2} {:.2},{:.2}\" fill=\"#ffffff\"/>\n",
            cx - rad * 0.25,
            cy - rad * 0.4,
            cx + rad * 0.45,
            cy,
            cx - rad * 0.25,
            cy + rad * 0.4,
        ));
        let label = src.rsplit('/').next().unwrap_or(src);
        if !label.is_empty() && r.height >= 40.0 {
            self.out.push_str(&format!(
                "  <text x=\"{:.2}\" y=\"{:.2}\" fill=\"#d0d7e2\" font-family=\"sans-serif\" font-size=\"9\" text-anchor=\"middle\">{}</text>\n",
                cx,
                r.y + r.height - 8.0,
                svg_escape(label)
            ));
        }
    }

    fn emit_math(&mut self, ln: &LayoutNode, latex: &str) {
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

    fn emit_smartart(&mut self, ln: &LayoutNode, spec: &presentlib_ir::SmartArtSpec) {
        let layout = presentlib_smartart::compute_layout(
            spec,
            ln.rect.width,
            ln.rect.height,
            &crate::smartart_style(ln),
            self.theme,
        );
        presentlib_smartart::render_smartart_svg_with_params(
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

    fn emit_debug_box(&mut self, ln: &LayoutNode) {
        let r = ln.rect;
        self.out.push_str(&format!(
            "  <rect x=\"{:.2}\" y=\"{:.2}\" width=\"{:.2}\" height=\"{:.2}\" fill=\"none\" stroke=\"{DEBUG_BOX_STROKE}\" stroke-width=\"0.75\" stroke-dasharray=\"3,2\" opacity=\"0.6\"/>\n",
            r.x, r.y, r.width, r.height
        ));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use presentlib_layout::layout_deck;
    use presentlib_parse::parse_deck_str;
    use presentlib_style::style_deck;

    #[test]
    fn meter_ratio_calculation_and_clamping() {
        let params = MeterParams {
            value: 75.0,
            min: 0.0,
            max: 100.0,
            low: Some(25.0),
            high: Some(75.0),
            optimum: Some(50.0),
        };
        assert!((params.ratio() - 0.75).abs() < 1e-5);

        let over = MeterParams {
            value: 150.0,
            min: 0.0,
            max: 100.0,
            low: None,
            high: None,
            optimum: None,
        };
        assert!((over.ratio() - 1.0).abs() < 1e-5);

        let under = MeterParams {
            value: -10.0,
            min: 0.0,
            max: 100.0,
            low: None,
            high: None,
            optimum: None,
        };
        assert!((under.ratio() - 0.0).abs() < 1e-5);
    }

    #[test]
    fn renders_meter_and_progress_widgets_to_svg() {
        let html = r#"
        <deck>
          <slide>
            <progress value="50" max="100" />
            <meter value="80" min="0" max="100" low="30" high="70" optimum="90" />
            <meter value="20" min="0" max="100" low="30" high="70" optimum="10" />
            <meter value="85" min="0" max="100" low="30" high="70" optimum="10" />
          </slide>
        </deck>
        "#;
        let deck = parse_deck_str(html, None).unwrap();
        let laid = layout_deck(&style_deck(&deck));
        let svgs = crate::render_deck_svgs(&laid, crate::SvgOptions::default());
        assert_eq!(svgs.len(), 1);
        let svg = &svgs[0];
        assert!(svg.contains("<rect"));
        // Resolved theme green (#198038) and red (#fa4d56)
        assert!(svg.to_ascii_lowercase().contains("#198038"));
        assert!(svg.to_ascii_lowercase().contains("#fa4d56"));
    }
}
