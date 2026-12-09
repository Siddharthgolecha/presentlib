//! Emitters for nodes backed by extra package parts: pictures, charts and SmartArt diagrams.

use std::collections::HashMap;

use presentlib_ir::{ChartSpec, SmartArtSpec};
use presentlib_layout::LayoutNode;

use crate::charts::chart_graphic_frame_xml;
use crate::emitter::SlideEmitter;
use crate::parts::{ChartPart, DiagramPart, add_rel, diagram_drawing_rel_type, office_rel_type};
use crate::smartart::smartart_graphic_frame_xml;

/// Corner radius (pt) SmartArt shapes use when the node does not set one.
const SMARTART_DEFAULT_RADIUS_PT: f32 = 6.0;

/// Relationship ids for the four SmartArt parts the graphic frame references.
struct DiagramRids {
    data: String,
    layout: String,
    quick_style: String,
    colors: String,
    drawing: String,
}

fn smartart_style_ctx(ln: &LayoutNode) -> presentlib_smartart::SmartArtStyleCtx {
    let style = &ln.style;
    let gap_pt = if style.column_gap > 0.0 {
        Some(style.column_gap)
    } else if style.row_gap > 0.0 {
        Some(style.row_gap)
    } else {
        None
    };
    presentlib_smartart::SmartArtStyleCtx {
        font_family: style.font_family.clone(),
        font_size_pt: style.font_size,
        text_color: style.color,
        border_radius_pt: if style.border_radius > 0.0 {
            style.border_radius
        } else {
            SMARTART_DEFAULT_RADIUS_PT
        },
        gap_pt,
    }
}

impl SlideEmitter<'_> {
    /// Embed a local image and emit a `<p:pic>`; silently skipped when the file is unreadable.
    pub(crate) fn emit_image(&mut self, ln: &LayoutNode, src: &str) {
        if src.is_empty() {
            return;
        }
        let Some(target) = self.parts.embed_media(self.base_dir, src) else {
            return;
        };
        let rid = add_rel(&mut self.rels, office_rel_type("image"), target, false);
        let id = self.alloc_id();
        self.emit_picture(id, ln, &rid);
    }

    /// Build a native chart part (with embedded workbook) and emit its graphic frame.
    pub(crate) fn emit_chart(&mut self, ln: &LayoutNode, spec: &ChartSpec) {
        let chart_idx = self.parts.charts.len() + 1;
        let Ok(pkg) = presentlib_charts::build_ooxml_chart(spec, chart_idx, self.theme) else {
            return;
        };
        self.parts.charts.push(ChartPart {
            zip_path: format!("ppt/charts/chart{chart_idx}.xml"),
            rels_zip_path: format!("ppt/charts/_rels/chart{chart_idx}.xml.rels"),
            xlsx_zip_path: format!("ppt/embeddings/chart{chart_idx}.xlsx"),
            xml: pkg.chart_xml,
            rels_xml: pkg.chart_rels_xml,
            xlsx_bytes: pkg.xlsx_bytes,
        });
        let rid = add_rel(
            &mut self.rels,
            office_rel_type("chart"),
            format!("../charts/chart{chart_idx}.xml"),
            false,
        );
        let cid = self.alloc_id();
        self.out
            .push_str(&chart_graphic_frame_xml(cid, "chart", ln.rect, &rid));
    }

    /// Lay out a SmartArt diagram, register its five parts and emit its graphic frame.
    pub(crate) fn emit_smartart(&mut self, ln: &LayoutNode, spec: &SmartArtSpec) {
        let diagram_idx = self.parts.diagrams.len() + 1;
        let layout = presentlib_smartart::compute_layout(
            spec,
            ln.rect.width,
            ln.rect.height,
            &smartart_style_ctx(ln),
            self.theme,
        );

        let rids = self.add_diagram_rels(diagram_idx);

        // Embed any local images referenced by SmartArt items into ppt/media/.
        let mut media_targets = HashMap::new();
        for src in layout.image_sources() {
            if let Some(target) = self.parts.embed_media(self.base_dir, &src) {
                media_targets.insert(src, target);
            }
        }

        let pkg = presentlib_smartart::build_ooxml_smartart(
            spec,
            &layout,
            ln.rect.width,
            ln.rect.height,
            &rids.drawing,
            &media_targets,
            self.theme,
        );
        self.parts.diagrams.push(DiagramPart {
            index: diagram_idx,
            data_xml: pkg.data_xml,
            layout_xml: pkg.layout_xml,
            colors_xml: pkg.colors_xml,
            quick_style_xml: pkg.quick_style_xml,
            drawing_xml: pkg.drawing_xml,
            drawing_rels_xml: pkg.drawing_rels_xml,
        });

        let gid = self.alloc_id();
        self.out.push_str(&smartart_graphic_frame_xml(
            gid,
            &format!("SmartArt {diagram_idx}"),
            ln.rect,
            &rids.data,
            &rids.layout,
            &rids.quick_style,
            &rids.colors,
        ));
    }

    fn add_diagram_rels(&mut self, idx: usize) -> DiagramRids {
        let mut add =
            |rel_type: String, target: String| add_rel(&mut self.rels, rel_type, target, false);
        DiagramRids {
            data: add(
                office_rel_type("diagramData"),
                format!("../diagrams/data{idx}.xml"),
            ),
            layout: add(
                office_rel_type("diagramLayout"),
                format!("../diagrams/layout{idx}.xml"),
            ),
            quick_style: add(
                office_rel_type("diagramQuickStyle"),
                format!("../diagrams/quickStyle{idx}.xml"),
            ),
            colors: add(
                office_rel_type("diagramColors"),
                format!("../diagrams/colors{idx}.xml"),
            ),
            drawing: add(
                diagram_drawing_rel_type(),
                format!("../diagrams/drawing{idx}.xml"),
            ),
        }
    }
}
