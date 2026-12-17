//! Unified OOXML `<c:chartSpace>` generator supporting all 14 standard PowerPoint chart kinds
//! with embedded `.xlsx` workbook references so PowerPoint's "Edit Data" works natively.
//!
//! This file owns the package and chart-space frame. The pieces live in submodules:
//! `elements` (shared element helpers), `series`, `axes`, `plots` and `combo`.

mod axes;
mod combo;
mod elements;
mod plots;
mod series;

use presentlib_ir::{ChartKind, ChartSpec, LegendPos, Theme};
use presentlib_xml::El;

use crate::xlsx::build_chart_xlsx;
use crate::{ChartError, ChartPackage};

use combo::build_combo_plot;
use elements::{no_fill_line, rich_text_tx, val_el};
use plots::{
    build_area_plot, build_bar_plot, build_bubble_plot, build_line_plot, build_radar_plot,
    build_radial_plot, build_scatter_plot,
};

const NS_CHART: &str = "http://schemas.openxmlformats.org/drawingml/2006/chart";
const NS_DRAWING: &str = "http://schemas.openxmlformats.org/drawingml/2006/main";
const NS_REL: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
const NS_PACKAGE_REL: &str = "http://schemas.openxmlformats.org/package/2006/relationships";

/// Title font size in 1/100 pt.
const TITLE_FONT_SZ: u32 = 1400;
/// Pie/doughnut plot-area inset used when the legend is hidden.
const HIDDEN_LEGEND_PLOT_INSET: (&str, &str, &str, &str) = ("0.04", "0.04", "0.92", "0.92");

/// Build a complete OOXML chart package (`chart.xml`, `chart.xml.rels`, and embedded `.xlsx`).
pub fn build_ooxml_chart(
    spec: &ChartSpec,
    chart_idx: usize,
    theme: &Theme,
) -> Result<ChartPackage, ChartError> {
    spec.validate_native_features()
        .map_err(ChartError::InvalidInput)?;
    let xlsx_bytes = build_chart_xlsx(spec)?;
    let chart_xml = build_chart_xml(spec, theme);
    let chart_rels_xml = El::new("Relationships")
        .attr("xmlns", NS_PACKAGE_REL)
        .child(
            El::new("Relationship")
                .attr("Id", "rId1")
                .attr("Type", format!("{NS_REL}/package"))
                .attr("Target", format!("../embeddings/chart{chart_idx}.xlsx")),
        )
        .to_document();
    Ok(ChartPackage {
        chart_xml,
        chart_rels_xml,
        xlsx_bytes,
    })
}

fn manual_layout(x: &str, y: &str, w: &str, h: &str) -> El {
    El::new("c:layout").child(
        El::new("c:manualLayout")
            .child(val_el("c:layoutTarget", "inner"))
            .child(val_el("c:xMode", "edge"))
            .child(val_el("c:yMode", "edge"))
            .child(val_el("c:x", x))
            .child(val_el("c:y", y))
            .child(val_el("c:w", w))
            .child(val_el("c:h", h)),
    )
}

// ---------------------------------------------------------------------------
// Chart space
// ---------------------------------------------------------------------------

fn plot_area_layout(spec: &ChartSpec) -> Option<El> {
    if let Some(pa) = spec.plot_area
        && pa.x.is_finite()
        && pa.y.is_finite()
        && pa.w.is_finite()
        && pa.h.is_finite()
    {
        return Some(manual_layout(
            &format!("{:.4}", pa.x.clamp(0.0, 1.0)),
            &format!("{:.4}", pa.y.clamp(0.0, 1.0)),
            &format!("{:.4}", pa.w.clamp(0.01, 1.0)),
            &format!("{:.4}", pa.h.clamp(0.01, 1.0)),
        ));
    }
    let is_radial = matches!(spec.kind, ChartKind::Doughnut | ChartKind::Pie);
    (is_radial && !spec.legend.visible).then(|| {
        let (x, y, w, h) = HIDDEN_LEGEND_PLOT_INSET;
        manual_layout(x, y, w, h)
    })
}

fn plot_elements(spec: &ChartSpec, theme: &Theme) -> Vec<El> {
    if spec.uses_combo_plot() {
        return build_combo_plot(spec, theme);
    }
    match spec.kind {
        ChartKind::Pie | ChartKind::Doughnut => build_radial_plot(spec, theme),
        ChartKind::Scatter => build_scatter_plot(spec, theme),
        ChartKind::Bubble => build_bubble_plot(spec, theme),
        ChartKind::Radar => build_radar_plot(spec, theme),
        ChartKind::Line => build_line_plot(spec, theme),
        ChartKind::Area | ChartKind::StackedArea => build_area_plot(spec, theme),
        ChartKind::Bar
        | ChartKind::Column
        | ChartKind::StackedBar
        | ChartKind::StackedColumn
        | ChartKind::StackedBar100
        | ChartKind::StackedColumn100
        | ChartKind::Combo => build_bar_plot(spec, theme),
    }
}

fn title_el(spec: &ChartSpec) -> El {
    match &spec.title {
        Some(t) if !t.is_empty() => {
            let run = El::new("a:r")
                .child(
                    El::new("a:rPr")
                        .attr("lang", "en-US")
                        .attr("sz", TITLE_FONT_SZ)
                        .attr("b", 1),
                )
                .child(El::new("a:t").text(t.as_str()));
            let paragraph = El::new("a:p")
                .child(El::new("a:pPr").attr("algn", "ctr"))
                .child(run);
            El::new("c:title")
                .child(rich_text_tx(paragraph))
                .child(val_el("c:overlay", 0))
        }
        _ => val_el("c:autoTitleDeleted", 1),
    }
}

fn legend_el(spec: &ChartSpec) -> Option<El> {
    let show_legend = spec.legend.visible
        && (spec.series.len() > 1
            || (matches!(spec.kind, ChartKind::Pie | ChartKind::Doughnut)
                && !spec.categories.is_empty()));
    show_legend.then(|| {
        let pos = match spec.legend.pos {
            LegendPos::Top => "t",
            LegendPos::Bottom => "b",
            LegendPos::Left => "l",
            LegendPos::Right => "r",
        };
        El::new("c:legend")
            .child(val_el("c:legendPos", pos))
            .child(val_el("c:overlay", 0))
    })
}

fn build_chart_xml(spec: &ChartSpec, theme: &Theme) -> String {
    let plot_area = El::new("c:plotArea")
        .child_opt(plot_area_layout(spec))
        .children(plot_elements(spec, theme));
    let chart = El::new("c:chart")
        .child(title_el(spec))
        .child(plot_area)
        .child_opt(legend_el(spec))
        .child(val_el("c:plotVisOnly", 1));
    El::new("c:chartSpace")
        .attr("xmlns:c", NS_CHART)
        .attr("xmlns:a", NS_DRAWING)
        .attr("xmlns:r", NS_REL)
        .child(val_el("c:roundedCorners", 0))
        .child(chart)
        .child(
            El::new("c:spPr")
                .child(El::new("a:noFill"))
                .child(no_fill_line()),
        )
        .child(text_defaults(theme))
        .child(
            El::new("c:externalData")
                .attr("r:id", "rId1")
                .child(val_el("c:autoUpdate", 0)),
        )
        .to_document()
}

/// Chart-wide text defaults: the deck's body font, which the SVG preview also uses. Without a
/// chart-level `<c:txPr>`, PowerPoint sets axis and legend text in its own default face.
fn text_defaults(theme: &Theme) -> El {
    El::new("c:txPr")
        .child(El::new("a:bodyPr"))
        .child(El::new("a:lstStyle"))
        .child(
            El::new("a:p")
                .child(
                    El::new("a:pPr").child(
                        El::new("a:defRPr")
                            .child(El::new("a:latin").attr("typeface", theme.body_font.clone())),
                    ),
                )
                .child(El::new("a:endParaRPr").attr("lang", "en-US")),
        )
}
