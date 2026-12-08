//! OOXML `c:chartSpace` native chart parser.

use std::collections::HashMap;

use presentlib_ir::{
    AxisPos, ChartAxis, ChartKind, ChartLegend, ChartSeries, ChartSpec, DataLabels, LegendPos,
};

use crate::theme::PptxTheme;
use crate::xml_util::XmlNode;

pub fn parse_chart_space(
    root: &XmlNode,
    theme: &PptxTheme,
    clr_map_ovr: Option<&HashMap<String, String>>,
) -> Option<ChartSpec> {
    let chart = root.child("chart")?;
    let plot_area = chart.child("plotArea")?;

    let title = chart
        .child("title")
        .map(|t| t.text_content().trim().to_string())
        .filter(|s| !s.is_empty());

    // Find chart plot element
    let (kind, chart_el) = detect_chart_kind(plot_area)?;

    let mut spec = ChartSpec {
        kind,
        title,
        ..Default::default()
    };

    // Hole size for doughnut
    if let Some(hole) = chart_el
        .child("holeSize")
        .and_then(|h| h.attr_i64("val"))
    {
        spec.hole_pct = (hole as u32).clamp(10, 90);
    }
    if let Some(gap) = chart_el
        .child("gapWidth")
        .and_then(|g| g.attr_i64("val"))
    {
        spec.gap_width = gap.max(0) as u32;
    }
    if let Some(ang) = chart_el
        .child("firstSliceAng")
        .and_then(|a| a.attr_i64("val"))
    {
        spec.first_angle = (ang.rem_euclid(360)) as u32;
    }

    // Data labels at chart level
    if let Some(dlbls) = chart_el.child("dLbls") {
        let show_val = dlbls
            .child("showVal")
            .and_then(|n| n.attr("val"))
            .is_some_and(|v| v == "1" || v.eq_ignore_ascii_case("true"));
        let show_pct = dlbls
            .child("showPercent")
            .and_then(|n| n.attr("val"))
            .is_some_and(|v| v == "1" || v.eq_ignore_ascii_case("true"));
        let format = dlbls
            .child("numFmt")
            .and_then(|n| n.attr("formatCode"))
            .map(String::from);
        spec.data_labels = DataLabels {
            visible: show_val || show_pct,
            color: None,
            show_percent: show_pct,
            format,
        };
    }

    // Series
    for ser in chart_el.children_named("ser") {
        let name = ser
            .child("tx")
            .and_then(extract_tx_name)
            .unwrap_or_default();

        if spec.categories.is_empty()
            && let Some(cat) = ser.child("cat")
        {
            spec.categories = extract_str_cache(cat);
        }

        let values = ser
            .child("val")
            .or_else(|| ser.child("yVal"))
            .map(extract_num_cache)
            .unwrap_or_default();

        let x_values = ser
            .child("xVal")
            .map(extract_num_cache)
            .unwrap_or_default();

        let sizes = ser
            .child("bubbleSize")
            .map(extract_num_cache)
            .unwrap_or_default();

        let color = ser
            .child("spPr")
            .and_then(|sp| sp.child("solidFill"))
            .and_then(|sf| theme.resolve_color_with_map(sf, clr_map_ovr))
            .map(|c| c.to_css());

        // Per-point colors for pie/doughnut
        if spec.colors.is_empty() {
            let dpts: Vec<String> = ser
                .children_named("dPt")
                .filter_map(|dpt| {
                    dpt.child("spPr")
                        .and_then(|sp| sp.child("solidFill"))
                        .and_then(|sf| theme.resolve_color_with_map(sf, clr_map_ovr))
                        .map(|c| c.to_css())
                })
                .collect();
            if !dpts.is_empty() {
                spec.colors = dpts;
            }
        }

        spec.series.push(ChartSeries {
            name,
            color,
            values,
            x_values,
            sizes,
            show_values: None,
            label_color: None,
            format: None,
        });
    }

    // Legend
    if let Some(leg) = chart.child("legend") {
        let pos = match leg.child("legendPos").and_then(|p| p.attr("val")) {
            Some("t") => LegendPos::Top,
            Some("l") => LegendPos::Left,
            Some("r") => LegendPos::Right,
            _ => LegendPos::Bottom,
        };
        spec.legend = ChartLegend { visible: true, pos };
    } else {
        spec.legend = ChartLegend {
            visible: false,
            pos: LegendPos::Bottom,
        };
    }

    // Axes
    for ax_tag in ["catAx", "valAx", "dateAx"] {
        for ax in plot_area.children_named(ax_tag) {
            let pos = match ax.child("axPos").and_then(|p| p.attr("val")) {
                Some("b") => AxisPos::Bottom,
                Some("t") => AxisPos::Top,
                Some("r") => AxisPos::Right,
                _ => AxisPos::Left,
            };
            let visible = !ax
                .child("delete")
                .and_then(|d| d.attr("val"))
                .is_some_and(|v| v == "1" || v.eq_ignore_ascii_case("true"));
            let gridlines = ax.child("majorGridlines").is_some();
            let title = ax
                .child("title")
                .map(|t| t.text_content().trim().to_string())
                .filter(|s| !s.is_empty());
            let min = ax
                .child("scaling")
                .and_then(|s| s.child("min"))
                .and_then(|m| m.attr_f32("val"));
            let max = ax
                .child("scaling")
                .and_then(|s| s.child("max"))
                .and_then(|m| m.attr_f32("val"));

            spec.axes.push(ChartAxis {
                pos,
                title,
                visible,
                gridlines,
                min,
                max,
            });
        }
    }

    Some(spec)
}

fn detect_chart_kind(plot_area: &XmlNode) -> Option<(ChartKind, &XmlNode)> {
    for child in plot_area.children_elements() {
        let grouping = child.child("grouping").and_then(|g| g.attr("val"));
        match child.local_name.as_str() {
            "barChart" | "bar3DChart" => {
                let is_bar = child
                    .child("barDir")
                    .and_then(|d| d.attr("val"))
                    .is_some_and(|v| v == "bar");
                let kind = match (is_bar, grouping) {
                    (true, Some("stacked")) => ChartKind::StackedBar,
                    (true, Some("percentStacked")) => ChartKind::StackedBar100,
                    (true, _) => ChartKind::Bar,
                    (false, Some("stacked")) => ChartKind::StackedColumn,
                    (false, Some("percentStacked")) => ChartKind::StackedColumn100,
                    (false, _) => ChartKind::Column,
                };
                return Some((kind, child));
            }
            "lineChart" | "line3DChart" => return Some((ChartKind::Line, child)),
            "areaChart" | "area3DChart" => {
                let kind = if matches!(grouping, Some("stacked") | Some("percentStacked")) {
                    ChartKind::StackedArea
                } else {
                    ChartKind::Area
                };
                return Some((kind, child));
            }
            "pieChart" | "pie3DChart" => return Some((ChartKind::Pie, child)),
            "doughnutChart" => return Some((ChartKind::Doughnut, child)),
            "scatterChart" => return Some((ChartKind::Scatter, child)),
            "bubbleChart" => return Some((ChartKind::Bubble, child)),
            "radarChart" => return Some((ChartKind::Radar, child)),
            _ => {}
        }
    }
    None
}

fn extract_tx_name(tx: &XmlNode) -> Option<String> {
    if let Some(v) = tx.child("v") {
        let s = v.text_content().trim().to_string();
        if !s.is_empty() {
            return Some(s);
        }
    }
    if let Some(pt) = tx.find_descendant("pt")
        && let Some(v) = pt.child("v")
    {
        let s = v.text_content().trim().to_string();
        if !s.is_empty() {
            return Some(s);
        }
    }
    None
}

fn extract_str_cache(container: &XmlNode) -> Vec<String> {
    let cache = container
        .find_descendant("strCache")
        .or_else(|| container.find_descendant("numCache"))
        .or_else(|| container.find_descendant("strLit"))
        .or_else(|| container.find_descendant("numLit"));
    let Some(cache) = cache else {
        return Vec::new();
    };
    let mut pts: Vec<(usize, String)> = cache
        .children_named("pt")
        .filter_map(|pt| {
            let idx = pt.attr_i64("idx").unwrap_or(0).max(0) as usize;
            let val = pt.child("v")?.text_content().trim().to_string();
            Some((idx, val))
        })
        .collect();
    pts.sort_by_key(|(idx, _)| *idx);
    pts.into_iter().map(|(_, v)| v).collect()
}

fn extract_num_cache(container: &XmlNode) -> Vec<f32> {
    let cache = container
        .find_descendant("numCache")
        .or_else(|| container.find_descendant("numLit"));
    let Some(cache) = cache else {
        return Vec::new();
    };
    let mut pts: Vec<(usize, f32)> = cache
        .children_named("pt")
        .filter_map(|pt| {
            let idx = pt.attr_i64("idx").unwrap_or(0).max(0) as usize;
            let val = pt.child("v")?.text_content().trim().parse::<f32>().ok()?;
            Some((idx, val))
        })
        .collect();
    pts.sort_by_key(|(idx, _)| *idx);
    pts.into_iter().map(|(_, v)| v).collect()
}
