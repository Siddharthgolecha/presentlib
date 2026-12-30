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

use presentlib_ir::{ChartKind, ChartSpec, Color, LegendPos, Theme};
use presentlib_xml::El;

use crate::xlsx::build_chart_xlsx;
use crate::{ChartError, ChartPackage};

use combo::build_combo_plot;
pub(crate) use elements::{body_typefaces, chart_text_properties};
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
pub(crate) const TITLE_FONT_SZ: u32 = 1400;
/// Pie/doughnut plot-area inset used when the legend is hidden.
const HIDDEN_LEGEND_PLOT_INSET: (&str, &str, &str, &str) = ("0.04", "0.04", "0.92", "0.92");

type TrendlineLayouts = [Vec<Option<[f32; 2]>>];

/// Build a complete OOXML chart package (`chart.xml`, `chart.xml.rels`, and embedded `.xlsx`).
pub fn build_ooxml_chart(
    spec: &ChartSpec,
    chart_idx: usize,
    theme: &Theme,
) -> Result<ChartPackage, ChartError> {
    build_ooxml_chart_with_size(spec, chart_idx, theme, [480.0, 280.0])
}

/// Build a native chart with its authored frame size in points.
pub fn build_ooxml_chart_with_size(
    spec: &ChartSpec,
    chart_idx: usize,
    theme: &Theme,
    size: [f32; 2],
) -> Result<ChartPackage, ChartError> {
    spec.validate_native_features()
        .map_err(ChartError::InvalidInput)?;
    let native_theme = crate::chart_theme(spec, theme);
    let theme = native_theme.as_ref();
    let xlsx_bytes = build_chart_xlsx(spec)?;
    let ref_plot = crate::axis::reference_plot(spec);
    let drawing_xml = ref_plot.and_then(|plot| chart_reference_drawing(spec, plot, theme, size[1]));
    let layouts = trendline_layouts(spec, theme, size);
    let chart_xml = build_chart_xml(spec, theme, drawing_xml.is_some(), &layouts);
    let chart_rels_xml = El::new("Relationships")
        .attr("xmlns", NS_PACKAGE_REL)
        .child(
            El::new("Relationship")
                .attr("Id", "rId1")
                .attr("Type", format!("{NS_REL}/package"))
                .attr("Target", format!("../embeddings/chart{chart_idx}.xlsx")),
        )
        .child_opt(drawing_xml.as_ref().map(|_| {
            El::new("Relationship")
                .attr("Id", "rId2")
                .attr("Type", format!("{NS_REL}/chartUserShapes"))
                .attr("Target", format!("drawing{chart_idx}.xml"))
        }))
        .to_document();
    Ok(ChartPackage {
        chart_xml,
        chart_rels_xml,
        xlsx_bytes,
        drawing_xml,
    })
}

fn trendline_layouts(
    spec: &ChartSpec,
    theme: &Theme,
    size: [f32; 2],
) -> Vec<Vec<Option<[f32; 2]>>> {
    use crate::svg::common::{TREND_LABEL_RIGHT_INSET, TREND_LABEL_STEP, TREND_LABEL_TOP};

    if !spec
        .series
        .iter()
        .any(|s| s.trendlines.iter().any(|tl| tl.display_r2))
    {
        return Vec::new();
    }
    let [width, height] = size;
    let plot = crate::svg::trendline_plot(spec, size, theme);
    let font_size = crate::VALUE_AXIS_FONT_SZ as f32 / 100.0;
    let mut y = plot.y + TREND_LABEL_TOP - font_size / 2.0;
    let mut text = crate::svg::text::ChartText::new(theme, None, Some(spec));
    spec.series
        .iter()
        .map(|series| {
            let x = matches!(spec.kind, ChartKind::Scatter | ChartKind::Bubble).then(|| {
                (0..series.values.len())
                    .map(|index| crate::axis::xy_point_x(series, index))
                    .collect::<Vec<_>>()
            });
            series
                .trendlines
                .iter()
                .map(|trendline| {
                    if !trendline.display_r2 {
                        return None;
                    }
                    let r2 =
                        crate::math::trendline_r2(&series.values, x.as_deref(), trendline.kind)?;
                    let label_width = text.natural_width(&format!("R² = {r2:.4}"), font_size);
                    let left = plot.x + plot.w - TREND_LABEL_RIGHT_INSET - label_width;
                    let position = [(left / width).clamp(0.0, 1.0), (y / height).clamp(0.0, 1.0)];
                    y += TREND_LABEL_STEP;
                    Some(position)
                })
                .collect()
        })
        .collect()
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
    if let Some(pa) = crate::axis::reference_plot(spec).or(spec.plot_area)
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

fn plot_elements(spec: &ChartSpec, theme: &Theme, layouts: &TrendlineLayouts) -> Vec<El> {
    if spec.uses_combo_plot() {
        return build_combo_plot(spec, theme, layouts);
    }
    match spec.kind {
        ChartKind::Pie | ChartKind::Doughnut => build_radial_plot(spec, theme),
        ChartKind::Scatter => build_scatter_plot(spec, theme, layouts),
        ChartKind::Bubble => build_bubble_plot(spec, theme, layouts),
        ChartKind::Radar => build_radar_plot(spec, theme, layouts),
        ChartKind::Line => build_line_plot(spec, theme, layouts),
        ChartKind::Area | ChartKind::StackedArea => build_area_plot(spec, theme, layouts),
        ChartKind::Bar
        | ChartKind::Column
        | ChartKind::StackedBar
        | ChartKind::StackedColumn
        | ChartKind::StackedBar100
        | ChartKind::StackedColumn100
        | ChartKind::Combo => build_bar_plot(spec, theme, layouts),
    }
}

fn title_el(spec: &ChartSpec, theme: &Theme) -> El {
    let size = crate::font_sz(spec.typography.title_size(TITLE_FONT_SZ as f32 / 100.0));
    match &spec.title {
        Some(t) if !t.is_empty() => {
            let run =
                El::new("a:r")
                    .child(
                        El::new("a:rPr")
                            .attr("lang", spec.lang.as_deref().unwrap_or("en-US"))
                            .attr("sz", size)
                            .attr("b", 1)
                            .child_opt(spec.rtl.then(|| {
                                El::new("a:cs").attr("typeface", body_typefaces(theme)[2])
                            })),
                    )
                    .child(El::new("a:t").text(t.as_str()));
            let paragraph = El::new("a:p")
                .child(
                    El::new("a:pPr")
                        .attr("algn", "ctr")
                        .attr_opt("rtl", spec.rtl.then_some(1)),
                )
                .child(run);
            El::new("c:title")
                .child(rich_text_tx(paragraph))
                .child(val_el("c:overlay", 0))
        }
        _ => val_el("c:autoTitleDeleted", 1),
    }
}

fn legend_el(spec: &ChartSpec, theme: &Theme) -> Option<El> {
    crate::show_legend(spec).then(|| {
        let pos = match spec.legend.pos {
            LegendPos::Top => "t",
            LegendPos::Bottom => "b",
            LegendPos::Left => "l",
            LegendPos::Right => "r",
        };
        El::new("c:legend")
            .child(val_el("c:legendPos", pos))
            .children(plots::reference_series_indices(spec).map(|index| {
                El::new("c:legendEntry")
                    .child(val_el("c:idx", spec.series.len() + index))
                    .child(val_el("c:delete", 1))
            }))
            .child(val_el("c:overlay", 0))
            .child(chart_text_properties(
                "c:txPr",
                crate::font_sz(spec.typography.legend_size()),
                theme.resolve_color("text").unwrap_or(Color::DEFAULT_TEXT),
                theme,
            ))
    })
}

fn build_chart_xml(
    spec: &ChartSpec,
    theme: &Theme,
    has_drawing: bool,
    layouts: &TrendlineLayouts,
) -> String {
    let plot_area = El::new("c:plotArea")
        .child_opt(plot_area_layout(spec))
        .children(plot_elements(spec, theme, layouts));
    let chart = El::new("c:chart")
        .child(title_el(spec, theme))
        .child(plot_area)
        .child_opt(legend_el(spec, theme))
        .child(val_el("c:plotVisOnly", 1))
        .child_opt(if crate::axis::has_series_gaps(spec) {
            Some(val_el("c:dispBlanksAs", "gap"))
        } else if plots::reference_series_indices(spec).next().is_some() {
            Some(val_el("c:dispBlanksAs", "span"))
        } else {
            None
        });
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
        .child(text_defaults(spec, theme))
        .child(
            El::new("c:externalData")
                .attr("r:id", "rId1")
                .child(val_el("c:autoUpdate", 0)),
        )
        .child_opt(has_drawing.then(|| El::new("c:userShapes").attr("r:id", "rId2")))
        .to_document()
}

fn shape_anchor(from: (f32, f32), to: (f32, f32), shape: El) -> El {
    let marker = |tag, (x, y): (f32, f32)| {
        El::new(tag)
            .child(El::new("cdr:x").text(format!("{x:.6}")))
            .child(El::new("cdr:y").text(format!("{y:.6}")))
    };
    El::new("cdr:relSizeAnchor")
        .child(marker("cdr:from", from))
        .child(marker("cdr:to", to))
        .child(shape)
}

/// Native chart-relative drawing objects follow a moved or resized chart without
/// appearing in its series, worksheet, or legend.
fn chart_reference_drawing(
    spec: &ChartSpec,
    plot: presentlib_ir::PlotArea,
    theme: &Theme,
    height: f32,
) -> Option<String> {
    use crate::axis::{ValueAxis, horizontal_reference_ratio, is_horizontal_bar};
    use presentlib_ir::{AxisPos, Color};
    let x_axis = ValueAxis::resolve_with_theme(spec, AxisPos::Bottom, Some(theme));
    let y_axis = ValueAxis::resolve_with_theme(spec, AxisPos::Left, Some(theme));
    let mut drawings = Vec::new();
    let category = crate::axis::category_reference_drawing(spec);
    let inset = if category && !matches!(spec.kind, ChartKind::Area | ChartKind::StackedArea) {
        plot.w / (2.0 * crate::svg::common::category_count(spec) as f32)
    } else {
        0.0
    };
    for (index, reference) in spec.ref_lines.iter().enumerate() {
        if category && reference.axis != AxisPos::Left {
            continue;
        }
        let vertical = is_horizontal_bar(spec.kind) || reference.axis == AxisPos::Bottom;
        let Some(ratio) =
            horizontal_reference_ratio(reference, if vertical { x_axis } else { y_axis })
        else {
            continue;
        };
        let (from, to) = if vertical {
            let x = plot.x + plot.w * ratio;
            ((x, plot.y), (x, plot.y + plot.h))
        } else {
            let y = plot.y + plot.h * (1.0 - ratio);
            ((plot.x + inset, y), (plot.x + plot.w - inset, y))
        };
        let id = index * 2 + 1;
        let color = reference
            .color
            .as_deref()
            .and_then(|c| theme.resolve_color(c))
            .unwrap_or(Color::DEFAULT_MUTED);
        let fill = || El::new("a:solidFill").child(elements::srgb(color));
        let line = El::new("a:ln")
            .attr("w", 15240)
            .child(fill())
            .child_opt(reference.dashed.then(|| val_el("a:prstDash", "dash")));
        drawings.push(shape_anchor(
            from,
            to,
            El::new("cdr:cxnSp")
                .child(
                    El::new("cdr:nvCxnSpPr")
                        .child(
                            El::new("cdr:cNvPr")
                                .attr("id", id)
                                .attr("name", "Reference line")
                                .attr("descr", format!("Reference value: {}", reference.value)),
                        )
                        .child(El::new("cdr:cNvCxnSpPr")),
                )
                .child(
                    El::new("cdr:spPr")
                        .child(
                            El::new("a:prstGeom")
                                .attr("prst", "line")
                                .child(El::new("a:avLst")),
                        )
                        .child(line),
                ),
        ));
        if let Some(label) = &reference.label {
            let right = if category {
                (to.0 - 0.09).clamp(0.0, 0.82)
            } else {
                from.0.min(0.81)
            };
            let label_height = reference
                .label_size_pt
                .map_or(0.06, |size| (size * 1.4 / height.max(1.0)).clamp(0.06, 1.0));
            let top = if vertical {
                from.1
            } else {
                (from.1 - (label_height - 0.02)).max(0.0)
            }
            .min(1.0 - label_height);
            drawings.push(shape_anchor(
                (right, top),
                (right + 0.18, (top + label_height).min(1.0)),
                reference_label_shape(
                    id + 1,
                    label,
                    color,
                    category,
                    theme,
                    reference.label_size(),
                ),
            ));
        }
    }
    (!drawings.is_empty()).then(|| {
        El::new("cdr:userShapes")
            .attr(
                "xmlns:cdr",
                "http://schemas.openxmlformats.org/drawingml/2006/chartDrawing",
            )
            .attr("xmlns:a", NS_DRAWING)
            .children(drawings)
            .to_document()
    })
}

fn reference_label_shape(
    id: usize,
    label: &str,
    color: Color,
    category: bool,
    theme: &Theme,
    size: f32,
) -> El {
    let fill = || elements::solid_fill(color);
    El::new("cdr:sp")
        .child(
            El::new("cdr:nvSpPr")
                .child(
                    El::new("cdr:cNvPr")
                        .attr("id", id)
                        .attr("name", "Reference label"),
                )
                .child(El::new("cdr:cNvSpPr").attr("txBox", 1)),
        )
        .child(
            El::new("cdr:spPr")
                .child(
                    El::new("a:prstGeom")
                        .attr("prst", "rect")
                        .child(El::new("a:avLst")),
                )
                .child(El::new("a:noFill"))
                .child(no_fill_line()),
        )
        .child(
            El::new("cdr:txBody")
                .child(
                    El::new("a:bodyPr")
                        .attr("lIns", 25400)
                        .attr("tIns", 0)
                        .attr("wrap", if category { "square" } else { "none" }),
                )
                .child(
                    El::new("a:p")
                        .child_opt(category.then(|| El::new("a:pPr").attr("algn", "ctr")))
                        .child(
                            El::new("a:r")
                                .child(
                                    El::new("a:rPr")
                                        .attr("sz", crate::font_sz(size))
                                        .child(fill())
                                        .child(
                                            El::new("a:latin")
                                                .attr("typeface", body_typefaces(theme)[0]),
                                        ),
                                )
                                .child(El::new("a:t").text(label)),
                        ),
                ),
        )
}

/// Chart-wide text defaults: the deck's body font, which the SVG preview also uses. Without a
/// chart-level `<c:txPr>`, PowerPoint sets axis and legend text in its own default face.
fn text_defaults(spec: &ChartSpec, theme: &Theme) -> El {
    El::new("c:txPr")
        .child(El::new("a:bodyPr"))
        .child(El::new("a:lstStyle"))
        .child(
            El::new("a:p")
                .child(
                    El::new("a:pPr")
                        .attr_opt("rtl", spec.rtl.then_some(1))
                        .child(
                            El::new("a:defRPr")
                                .attr_opt("lang", spec.lang.as_deref())
                                .child(
                                    El::new("a:latin").attr("typeface", body_typefaces(theme)[0]),
                                )
                                .child_opt(spec.rtl.then(|| {
                                    El::new("a:cs").attr("typeface", body_typefaces(theme)[2])
                                })),
                        ),
                )
                .child(
                    El::new("a:endParaRPr").attr("lang", spec.lang.as_deref().unwrap_or("en-US")),
                ),
        )
}
