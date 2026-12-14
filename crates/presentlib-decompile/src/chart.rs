//! OOXML `c:chartSpace` native chart parser.

use std::collections::HashMap;

use presentlib_ir::{
    AxisPos, ChartAxis, ChartExEntry, ChartExKind, ChartExSpec, ChartKind, ChartLegend,
    ChartSeries, ChartSpec, DataLabels, ErrorBarKind, ErrorBars, LegendPos, MarkerStyle,
    SeriesKind, TickMark, TrendlineKind, TrendlineSpec,
};

use crate::theme::{ColorScope, PptxTheme};
use crate::xml_util::XmlNode;

/// Rendering-relevant `<c:*>` boolean: `1` or `true` (any case).
fn is_truthy(value: &str) -> bool {
    value == "1" || value.eq_ignore_ascii_case("true")
}

fn flag_is_set(parent: &XmlNode, tag: &str) -> bool {
    parent
        .child(tag)
        .and_then(|n| n.attr("val"))
        .is_some_and(is_truthy)
}

fn trimmed_title(node: &XmlNode) -> Option<String> {
    node.child("title")
        .map(|t| t.text_content().trim().to_string())
        .filter(|s| !s.is_empty())
}

fn solid_fill_css(
    holder: &XmlNode,
    theme: &PptxTheme,
    clr_map_ovr: Option<&HashMap<String, String>>,
) -> Option<String> {
    holder
        .child("spPr")
        .and_then(|sp| {
            sp.child("solidFill")
                .or_else(|| sp.child("ln").and_then(|ln| ln.child("solidFill")))
        })
        .and_then(|sf| theme.resolve_color_with_map(sf, clr_map_ovr))
        .map(|c| c.to_css())
}

/// Whether the chart is a combo and which axis ids belong to the right-hand value axis.
#[derive(Clone, Copy)]
struct AxisLayout<'a> {
    is_combo: bool,
    right_ax_ids: &'a [&'a str],
}

/// Label levels, waterfall subtotal indices and kind shared by every ChartEx entry.
struct ChartExColumns<'a> {
    labels: &'a [Vec<String>],
    totals: &'a [usize],
    kind: ChartExKind,
}

/// How a series is placed within the chart: its combo kind and whether it uses the right axis.
#[derive(Clone, Copy)]
struct SeriesPlacement {
    kind: Option<SeriesKind>,
    secondary_axis: bool,
}

pub fn parse_chart_space(
    root: &XmlNode,
    theme: &PptxTheme,
    clr_map_ovr: Option<&HashMap<String, String>>,
) -> Option<ChartSpec> {
    if root.child("chartData").is_some() {
        return parse_chartex_space(root);
    }
    let chart = root.child("chart")?;
    let plot_area = chart.child("plotArea")?;
    let plots = collect_plot_elements(plot_area);
    let (first_kind, first_el) = *plots.first()?;

    let right_ax_ids = right_value_axis_ids(plot_area);
    let is_combo = plots.len() > 1
        || plots
            .iter()
            .any(|(_, el)| uses_right_axis(el, &right_ax_ids));

    let mut spec = ChartSpec {
        kind: if is_combo {
            ChartKind::Combo
        } else {
            first_kind
        },
        title: trimmed_title(chart),
        data_table: plot_area.child("dTable").is_some(),
        ..Default::default()
    };
    apply_plot_options(&mut spec, first_el);
    let scope = ColorScope { theme, clr_map_ovr };
    let axes = AxisLayout {
        is_combo,
        right_ax_ids: &right_ax_ids,
    };
    spec.series = collect_ordered_series(&mut spec, &plots, axes, scope);
    spec.legend = parse_legend(chart);
    parse_axes(&mut spec, plot_area);
    Some(spec)
}

fn right_value_axis_ids(plot_area: &XmlNode) -> Vec<&str> {
    plot_area
        .children_named("valAx")
        .filter(|ax| ax.child("axPos").and_then(|p| p.attr("val")) == Some("r"))
        .filter_map(|ax| ax.child("axId").and_then(|id| id.attr("val")))
        .collect()
}

fn uses_right_axis(chart_el: &XmlNode, right_ax_ids: &[&str]) -> bool {
    chart_el
        .children_named("axId")
        .any(|id| id.attr("val").is_some_and(|v| right_ax_ids.contains(&v)))
}

/// Series kind a plot contributes when the chart is a combo.
fn combo_series_kind(plot_kind: ChartKind) -> SeriesKind {
    match plot_kind {
        ChartKind::Line => SeriesKind::Line,
        ChartKind::Area | ChartKind::StackedArea => SeriesKind::Area,
        _ => SeriesKind::Column,
    }
}

/// Build the series of every plot, ordered by `c:order` (falling back to `c:idx`).
fn collect_ordered_series(
    spec: &mut ChartSpec,
    plots: &[(ChartKind, &XmlNode)],
    axes: AxisLayout<'_>,
    scope: ColorScope<'_>,
) -> Vec<ChartSeries> {
    let mut ordered_series: Vec<(usize, ChartSeries)> = Vec::new();
    for (plot_kind, chart_el) in plots {
        let placement = SeriesPlacement {
            kind: axes.is_combo.then(|| combo_series_kind(*plot_kind)),
            secondary_axis: uses_right_axis(chart_el, axes.right_ax_ids),
        };
        for ser in chart_el.children_named("ser") {
            let order = ser
                .child("order")
                .or_else(|| ser.child("idx"))
                .and_then(|n| n.attr_i64("val"))
                .unwrap_or(ordered_series.len() as i64)
                .max(0) as usize;
            let series = build_series(spec, ser, placement, scope);
            ordered_series.push((order, series));
        }
    }
    ordered_series.sort_by_key(|(ord, _)| *ord);
    ordered_series.into_iter().map(|(_, s)| s).collect()
}

fn parse_error_bars(ser: &XmlNode) -> Option<ErrorBars> {
    let bars = ser.child("errBars")?;
    if bars.child("errDir").and_then(|n| n.attr("val")) != Some("y") {
        return None;
    }
    let both_directions = match bars.child("errBarType").and_then(|n| n.attr("val")) {
        Some("both") => true,
        Some("plus") => false,
        _ => return None,
    };
    let kind = match bars.child("errValType").and_then(|n| n.attr("val"))? {
        "fixedVal" => ErrorBarKind::Fixed {
            value: bars.child("val")?.attr_f32("val")?,
        },
        "percentage" => ErrorBarKind::Percentage {
            value: bars.child("val")?.attr_f32("val")?,
        },
        "cust" => ErrorBarKind::Custom {
            plus: bars
                .child("plus")
                .map(extract_num_cache)
                .unwrap_or_default(),
            minus: bars
                .child("minus")
                .map(extract_num_cache)
                .unwrap_or_default(),
        },
        _ => return None,
    };
    Some(ErrorBars {
        kind,
        both_directions,
    })
}

/// Parse native MS-ODRAWXML ChartEx cached dimensions and waterfall subtotal indices.
fn parse_chartex_space(root: &XmlNode) -> Option<ChartSpec> {
    let data = root.child("chartData")?.children_named("data").next()?;
    let labels = chartex_label_levels(data.child("strDim")?)?;
    let values = chartex_values(data.child("numDim")?.child("lvl")?)?;
    let layout = root
        .child("chart")?
        .child("plotArea")?
        .child("plotAreaRegion")?
        .child("series")?;
    let kind = chartex_kind(layout.attr("layoutId")?)?;
    let totals = chartex_subtotal_indices(layout);
    let columns = ChartExColumns {
        labels: &labels,
        totals: &totals,
        kind,
    };
    let entries = values
        .iter()
        .enumerate()
        .map(|(i, &value)| chartex_entry(i, value, &columns))
        .collect();
    Some(ChartSpec {
        title: chartex_title(root),
        chart_ex: Some(ChartExSpec { kind, entries }),
        ..Default::default()
    })
}

const MAX_CHARTEX_POINTS: usize = 10_000;
const MAX_CHARTEX_LEVELS: usize = 32;

/// One label vector per `<cx:lvl>`, indexed by point position.
fn chartex_label_levels(string_dim: &XmlNode) -> Option<Vec<Vec<String>>> {
    let mut labels = Vec::new();
    let mut total_points = 0usize;
    for level in string_dim.children_named("lvl").take(MAX_CHARTEX_LEVELS) {
        let remaining = MAX_CHARTEX_POINTS.saturating_sub(total_points);
        let pt_count = (level.attr_i64("ptCount").unwrap_or(0).max(0) as usize).min(remaining);
        total_points += pt_count;
        let mut vals = vec![String::new(); pt_count];
        for pt in level.children_named("pt") {
            let i = pt.attr_i64("idx")?.max(0) as usize;
            if i < vals.len() {
                vals[i] = pt.text_content();
            }
        }
        labels.push(vals);
        if total_points >= MAX_CHARTEX_POINTS {
            break;
        }
    }
    Some(labels)
}

fn chartex_values(numeric: &XmlNode) -> Option<Vec<f32>> {
    let pt_count =
        (numeric.attr_i64("ptCount").unwrap_or(0).max(0) as usize).min(MAX_CHARTEX_POINTS);
    let mut values = vec![0.0; pt_count];
    for pt in numeric.children_named("pt") {
        let i = pt.attr_i64("idx")?.max(0) as usize;
        if i < values.len() {
            values[i] = pt.text_content().parse().ok()?;
        }
    }
    Some(values)
}

fn chartex_kind(layout_id: &str) -> Option<ChartExKind> {
    match layout_id {
        "waterfall" => Some(ChartExKind::Waterfall),
        "funnel" => Some(ChartExKind::Funnel),
        "treemap" => Some(ChartExKind::Treemap),
        _ => None,
    }
}

fn chartex_title(root: &XmlNode) -> Option<String> {
    root.child("chart")
        .and_then(|chart| chart.child("title"))
        .and_then(|title| title.child("tx"))
        .and_then(|tx| tx.child("txData"))
        .and_then(|data| data.child("v"))
        .map(XmlNode::text_content)
}

fn chartex_subtotal_indices(layout: &XmlNode) -> Vec<usize> {
    layout
        .child("layoutPr")
        .into_iter()
        .flat_map(|p| p.child("subtotals"))
        .flat_map(|s| s.children_named("idx"))
        .filter_map(|n| n.attr_i64("val").map(|v| v.max(0) as usize))
        .collect()
}

fn chartex_entry(index: usize, value: f32, columns: &ChartExColumns<'_>) -> ChartExEntry {
    let path = columns
        .labels
        .iter()
        .rev()
        .filter_map(|level| level.get(index).cloned())
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>();
    let label = path
        .last()
        .cloned()
        .unwrap_or_else(|| format!("Item {}", index + 1));
    ChartExEntry {
        label,
        value,
        total: columns.totals.contains(&index),
        path: if columns.kind == ChartExKind::Treemap {
            path
        } else {
            Vec::new()
        },
    }
}

/// Doughnut hole, bar gap, first pie slice angle and chart-level data labels.
fn apply_plot_options(spec: &mut ChartSpec, chart_el: &XmlNode) {
    if let Some(hole) = chart_el.child("holeSize").and_then(|h| h.attr_i64("val")) {
        spec.hole_pct = (hole as u32).clamp(10, 90);
    }
    if let Some(gap) = chart_el.child("gapWidth").and_then(|g| g.attr_i64("val")) {
        spec.gap_width = gap.max(0) as u32;
    }
    if let Some(ang) = chart_el
        .child("firstSliceAng")
        .and_then(|a| a.attr_i64("val"))
    {
        spec.first_angle = (ang.rem_euclid(360)) as u32;
    }
    if let Some(dlbls) = chart_el.child("dLbls") {
        let show_pct = flag_is_set(dlbls, "showPercent");
        spec.data_labels = DataLabels {
            visible: flag_is_set(dlbls, "showVal") || show_pct,
            color: None,
            show_percent: show_pct,
            format: dlbls
                .child("numFmt")
                .and_then(|n| n.attr("formatCode"))
                .map(String::from),
        };
    }
}

fn parse_trendlines(ser: &XmlNode, scope: ColorScope<'_>) -> Vec<TrendlineSpec> {
    ser.children_named("trendline")
        .map(|tl| {
            let order = tl
                .child("order")
                .and_then(|n| n.attr_i64("val"))
                .unwrap_or(2)
                .clamp(2, 6) as u32;
            let period = tl
                .child("period")
                .and_then(|n| n.attr_i64("val"))
                .unwrap_or(2)
                .max(2) as u32;
            let kind = match tl.child("trendlineType").and_then(|n| n.attr("val")) {
                Some("exp") => TrendlineKind::Exponential,
                Some("log") => TrendlineKind::Logarithmic,
                Some("poly") => TrendlineKind::Polynomial(order),
                Some("power") => TrendlineKind::Power,
                Some("movingAvg") => TrendlineKind::MovingAverage(period),
                _ => TrendlineKind::Linear,
            };
            let ln = tl.child("spPr").and_then(|sp| sp.child("ln"));
            let color = ln
                .and_then(|l| l.child("solidFill"))
                .and_then(|sf| scope.theme.resolve_color_with_map(sf, scope.clr_map_ovr))
                .map(|c| c.to_css());
            let dashed = ln.is_none_or(|l| l.child("prstDash").is_some());
            TrendlineSpec {
                kind,
                color,
                dashed,
                label: tl
                    .child("name")
                    .map(|n| n.text_content().trim().to_string())
                    .filter(|s| !s.is_empty()),
                display_eq: flag_is_set(tl, "dispEq"),
                display_r2: flag_is_set(tl, "dispRSqr"),
            }
        })
        .collect()
}

fn build_series(
    spec: &mut ChartSpec,
    ser: &XmlNode,
    placement: SeriesPlacement,
    scope: ColorScope<'_>,
) -> ChartSeries {
    let ColorScope { theme, clr_map_ovr } = scope;
    if spec.categories.is_empty()
        && let Some(cat) = ser.child("cat")
    {
        spec.categories = extract_str_cache(cat);
    }
    // Per-point colors for pie/doughnut come from the first series that has any.
    if spec.colors.is_empty() {
        let point_colors: Vec<String> = ser
            .children_named("dPt")
            .filter_map(|dpt| solid_fill_css(dpt, theme, clr_map_ovr))
            .collect();
        if !point_colors.is_empty() {
            spec.colors = point_colors;
        }
    }
    let numbers = |tag: &str| ser.child(tag).map(extract_num_cache).unwrap_or_default();
    ChartSeries {
        name: ser
            .child("tx")
            .and_then(extract_tx_name)
            .unwrap_or_default(),
        color: solid_fill_css(ser, theme, clr_map_ovr),
        values: ser
            .child("val")
            .or_else(|| ser.child("yVal"))
            .map(extract_num_cache)
            .unwrap_or_default(),
        x_values: numbers("xVal"),
        sizes: numbers("bubbleSize"),
        show_values: None,
        label_color: None,
        format: None,
        label_points: Vec::new(),
        kind: placement.kind,
        secondary_axis: placement.secondary_axis,
        trendlines: parse_trendlines(ser, scope),
        error_bars: parse_error_bars(ser),
        marker: ser
            .child("marker")
            .and_then(|m| m.child("symbol"))
            .and_then(|s| s.attr("val"))
            .and_then(MarkerStyle::parse),
    }
}

fn parse_legend(chart: &XmlNode) -> ChartLegend {
    match chart.child("legend") {
        Some(leg) => {
            let pos = match leg.child("legendPos").and_then(|p| p.attr("val")) {
                Some("t") => LegendPos::Top,
                Some("l") => LegendPos::Left,
                Some("r") => LegendPos::Right,
                _ => LegendPos::Bottom,
            };
            ChartLegend { visible: true, pos }
        }
        None => ChartLegend {
            visible: false,
            pos: LegendPos::Bottom,
        },
    }
}

fn parse_axes(spec: &mut ChartSpec, plot_area: &XmlNode) {
    for ax_tag in ["catAx", "valAx", "dateAx"] {
        for ax in plot_area.children_named(ax_tag) {
            let pos = match ax.child("axPos").and_then(|p| p.attr("val")) {
                Some("b") => AxisPos::Bottom,
                Some("t") => AxisPos::Top,
                Some("r") => AxisPos::Right,
                _ => AxisPos::Left,
            };
            let scaling_bound = |tag: &str| {
                ax.child("scaling")
                    .and_then(|s| s.child(tag))
                    .and_then(|m| m.attr_f32("val"))
            };
            let major_unit = ax.child("majorUnit").and_then(|m| m.attr_f32("val"));
            let minor_unit = ax.child("minorUnit").and_then(|m| m.attr_f32("val"));
            let major_tick_mark = ax
                .child("majorTickMark")
                .and_then(|t| t.attr("val"))
                .and_then(TickMark::parse);
            let minor_tick_mark = ax
                .child("minorTickMark")
                .and_then(|t| t.attr("val"))
                .and_then(TickMark::parse);
            let has_major_grid = ax.child("majorGridlines").is_some();
            let has_minor_grid = ax.child("minorGridlines").is_some();
            spec.axes.push(ChartAxis {
                pos,
                title: trimmed_title(ax),
                visible: !flag_is_set(ax, "delete"),
                gridlines: has_major_grid,
                min: scaling_bound("min"),
                max: scaling_bound("max"),
                major_unit,
                minor_unit,
                major_tick_mark,
                minor_tick_mark,
                major_gridlines: Some(has_major_grid),
                minor_gridlines: has_minor_grid.then_some(true),
                ..Default::default()
            });
        }
    }
}

fn collect_plot_elements(plot_area: &XmlNode) -> Vec<(ChartKind, &XmlNode)> {
    let mut plots = Vec::new();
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
                plots.push((kind, child));
            }
            "lineChart" | "line3DChart" => plots.push((ChartKind::Line, child)),
            "areaChart" | "area3DChart" => {
                let kind = if matches!(grouping, Some("stacked") | Some("percentStacked")) {
                    ChartKind::StackedArea
                } else {
                    ChartKind::Area
                };
                plots.push((kind, child));
            }
            "pieChart" | "pie3DChart" => plots.push((ChartKind::Pie, child)),
            "doughnutChart" => plots.push((ChartKind::Doughnut, child)),
            "scatterChart" => plots.push((ChartKind::Scatter, child)),
            "bubbleChart" => plots.push((ChartKind::Bubble, child)),
            "radarChart" => plots.push((ChartKind::Radar, child)),
            _ => {}
        }
    }
    plots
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chartex_label_levels_bounds_total_points_across_many_levels() {
        let levels = r#"<lvl ptCount="10000"/>"#.repeat(500);
        let xml = format!("<strDim>{levels}</strDim>");
        let doc = crate::xml_util::parse_xml(&xml).unwrap();
        let out = chartex_label_levels(&doc).unwrap();
        let total: usize = out.iter().map(Vec::len).sum();
        assert!(out.len() <= MAX_CHARTEX_LEVELS);
        assert!(total <= MAX_CHARTEX_POINTS);
    }
}
