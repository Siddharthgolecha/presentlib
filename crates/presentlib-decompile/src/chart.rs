//! OOXML `c:chartSpace` native chart parser.

use std::collections::HashMap;

use presentlib_ir::{
    AxisPos, AxisScale, ChartAxis, ChartExEntry, ChartExKind, ChartExQuartileMethod, ChartExSpec,
    ChartKind, ChartLegend, ChartSeries, ChartSpec, DataLabels, ErrorBarDirection, ErrorBarKind,
    ErrorBars, LegendPos, MarkerStyle, ReferenceLine, SeriesKind, TickMark, TrendlineKind,
    TrendlineSpec,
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
    implicit_error_direction: bool,
    smooth: bool,
    scatter_connects_points: Option<bool>,
}

pub fn parse_chart_space(
    root: &XmlNode,
    theme: &PptxTheme,
    clr_map_ovr: Option<&HashMap<String, String>>,
) -> Option<ChartSpec> {
    if root.child("chartData").is_some() {
        return parse_chartex_space(root, ColorScope { theme, clr_map_ovr });
    }
    let chart = root.child("chart")?;
    let plot_area = chart.child("plotArea")?;
    let scope = ColorScope { theme, clr_map_ovr };
    let mut plots = collect_plot_elements(plot_area);
    let ref_lines = plots
        .iter()
        .flat_map(|(_, plot)| plot.children_named("ser"))
        .filter_map(|series| decode_reference_series(series, scope))
        .collect();
    plots.retain(|(_, plot)| {
        let mut series = plot.children_named("ser").peekable();
        series.peek().is_none() || series.any(|series| !is_reference_series(series))
    });
    let (first_kind, first_el) = *plots.first()?;

    let right_ax_ids = right_value_axis_ids(plot_area);
    let is_combo = plots.len() > 1
        || (plot_area.children_named("catAx").count() > 1
            && uses_right_axis(first_el, &right_ax_ids));
    let text_defaults = root
        .child("txPr")
        .and_then(|tx| tx.child("p"))
        .and_then(|p| p.child("pPr"));

    let mut spec = ChartSpec {
        kind: if is_combo {
            ChartKind::Combo
        } else {
            first_kind
        },
        title: trimmed_title(chart),
        data_table: plot_area.child("dTable").is_some(),
        ref_lines,
        ..Default::default()
    };
    if let Some(props) = text_defaults {
        spec.rtl = matches!(props.attr("rtl"), Some("1" | "true"));
        if let Some(font) = props.child("defRPr") {
            spec.lang = font.attr("lang").map(str::to_owned);
            spec.font_family = font
                .child("latin")
                .and_then(|latin| latin.attr("typeface"))
                .filter(|family| !family.starts_with('+') && *family != theme.body_font)
                .map(str::to_owned);
        }
    }
    apply_plot_options(&mut spec, first_el, scope);
    if let Some(gap) = plots
        .iter()
        .find_map(|(_, plot)| plot.child("gapWidth")?.attr("val")?.parse::<u32>().ok())
    {
        spec.gap_width = gap;
    }
    spec.data_labels.show_percent |= plots.iter().any(|(_, plot)| {
        plot.children_named("ser").any(|series| {
            series.child("dLbls").is_some_and(|labels| {
                flag_is_set(labels, "showPercent")
                    || labels
                        .children_named("dLbl")
                        .any(|point| flag_is_set(point, "showPercent"))
            })
        })
    });
    let axes = AxisLayout {
        is_combo,
        right_ax_ids: &right_ax_ids,
    };
    spec.series = collect_ordered_series(&mut spec, &plots, axes, scope);
    spec.legend = parse_legend(chart);
    parse_axes(&mut spec, plot_area);
    Some(spec)
}

fn is_reference_series(series: &XmlNode) -> bool {
    series
        .child("extLst")
        .into_iter()
        .flat_map(|list| list.children_named("ext"))
        .any(|ext| ext.attr("uri") == Some(presentlib_ir::chart::REFERENCE_LINE_EXT_URI))
}

fn decode_reference_series(series: &XmlNode, scope: ColorScope<'_>) -> Option<ReferenceLine> {
    if !is_reference_series(series) {
        return None;
    }
    let value: f64 = series
        .child("val")?
        .child("numLit")?
        .child("pt")?
        .child("v")?
        .text_content()
        .parse()
        .ok()?;
    let label_body = series
        .child("dLbls")
        .and_then(|labels| labels.child("dLbl"))
        .and_then(|label| label.child("tx"));
    let label = label_body.map(XmlNode::text_content);
    let dashed = series
        .child("spPr")
        .and_then(|props| props.child("ln"))
        .and_then(|line| line.child("prstDash"))
        .and_then(|dash| dash.attr("val"))
        == Some("dash");
    value.is_finite().then(|| ReferenceLine {
        axis: AxisPos::Left,
        value,
        label,
        label_size_pt: label_body.and_then(reference_label_size),
        dashed,
        color: solid_fill_css(series, scope.theme, scope.clr_map_ovr),
    })
}

fn reference_label_size(body: &XmlNode) -> Option<f32> {
    let size = body
        .find_descendant("rPr")?
        .attr("sz")?
        .parse::<u32>()
        .ok()?;
    (size != 850).then_some(size as f32 / 100.0)
}

pub(super) fn manual_inner_plot(chart: &XmlNode) -> Option<presentlib_ir::PlotArea> {
    let layout = chart
        .child("chart")?
        .child("plotArea")?
        .child("layout")?
        .child("manualLayout")?;
    if layout.child("layoutTarget")?.attr("val")? != "inner" {
        return None;
    }
    let read = |field| {
        layout
            .child(field)?
            .attr_f32("val")
            .filter(|v| v.is_finite())
    };
    Some(presentlib_ir::PlotArea {
        x: read("x")?,
        y: read("y")?,
        w: read("w")?,
        h: read("h")?,
    })
}

pub(super) fn reference_lines(drawing: &XmlNode, scope: ColorScope<'_>) -> Vec<ReferenceLine> {
    let anchors: Vec<_> = drawing.children_named("relSizeAnchor").collect();
    anchors
        .iter()
        .enumerate()
        .filter_map(|(index, anchor)| {
            let connector = anchor.child("cxnSp")?;
            let props = connector.child("nvCxnSpPr")?.child("cNvPr")?;
            if props.attr("name") != Some("Reference line") {
                return None;
            }
            let value: f64 = props
                .attr("descr")?
                .strip_prefix("Reference value: ")?
                .parse()
                .ok()?;
            if !value.is_finite() {
                return None;
            }
            let id = props.attr_i64("id")?;
            let label_body = anchors.get(index + 1).and_then(|next| {
                let shape = next.child("sp")?;
                let props = shape.child("nvSpPr")?.child("cNvPr")?;
                (props.attr("name") == Some("Reference label")
                    && props.attr_i64("id") == id.checked_add(1))
                .then_some(shape.child("txBody")?)
            });
            let dashed = connector
                .child("spPr")
                .and_then(|pr| pr.child("ln"))
                .and_then(|line| line.child("prstDash"))
                .and_then(|dash| dash.attr("val"))
                == Some("dash");
            Some(ReferenceLine {
                axis: if anchor
                    .child("from")
                    .and_then(|p| p.child("y"))
                    .map(XmlNode::text_content)
                    == anchor
                        .child("to")
                        .and_then(|p| p.child("y"))
                        .map(XmlNode::text_content)
                {
                    AxisPos::Left
                } else {
                    AxisPos::Bottom
                },
                value,
                label: label_body.map(XmlNode::text_content),
                label_size_pt: label_body.and_then(reference_label_size),
                dashed,
                color: solid_fill_css(connector, scope.theme, scope.clr_map_ovr),
            })
        })
        .collect()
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
            secondary_axis: axes.is_combo && uses_right_axis(chart_el, axes.right_ax_ids),
            // PowerPoint omits errDir on bar-chart series. Their value axis is implicit,
            // including horizontal bars and the column portion of a combo chart.
            implicit_error_direction: chart_el.local_name == "barChart",
            scatter_connects_points: (*plot_kind == ChartKind::Scatter).then(|| {
                matches!(
                    chart_el
                        .child("scatterStyle")
                        .and_then(|style| style.attr("val")),
                    Some("line" | "lineMarker" | "smooth" | "smoothMarker")
                )
            }),
            smooth: matches!(chart_el.local_name.as_str(), "lineChart" | "scatterChart")
                && chart_el
                    .child("smooth")
                    .is_some_and(|value| value.attr("val").is_none_or(is_truthy)),
        };
        for ser in chart_el
            .children_named("ser")
            .filter(|series| !is_reference_series(series))
        {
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

fn parse_error_bars(
    ser: &XmlNode,
    axis: &str,
    implicit_direction: bool,
    scope: ColorScope<'_>,
) -> Option<ErrorBars> {
    let bars = ser
        .children_named("errBars")
        .find(|bars| match bars.child("errDir") {
            Some(direction) => direction.attr("val") == Some(axis),
            None => implicit_direction && axis == "y",
        })?;
    let direction = ErrorBarDirection::parse(bars.child("errBarType")?.attr("val")?)?;
    let kind = match bars.child("errValType").and_then(|n| n.attr("val"))? {
        "fixedVal" => ErrorBarKind::Fixed {
            value: bars.child("val")?.attr("val")?.parse().ok()?,
        },
        "percentage" => ErrorBarKind::Percentage {
            value: bars.child("val")?.attr("val")?.parse().ok()?,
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
        direction,
        color: solid_fill_css(bars, scope.theme, scope.clr_map_ovr),
    })
}

/// Parse native MS-ODRAWXML ChartEx cached dimensions and waterfall subtotal indices.
fn parse_chartex_space(root: &XmlNode, scope: ColorScope<'_>) -> Option<ChartSpec> {
    let data = root.child("chartData")?.children_named("data").next()?;
    let layout = root
        .child("chart")?
        .child("plotArea")?
        .child("plotAreaRegion")?
        .child("series")?;
    let kind = chartex_kind(layout.attr("layoutId")?)?;
    let labels = data
        .child("strDim")
        .and_then(chartex_label_levels)
        .unwrap_or_default();
    let numeric_dim = data.child("numDim")?;
    let numeric = numeric_dim.child("lvl")?;
    let values = chartex_values(numeric)?;
    let plot = root.child("chart")?.child("plotArea")?;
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
    let data_labels = layout.child("dataLabels");
    let format = data_labels
        .and_then(|labels| labels.child("numFmt"))
        .and_then(|fmt| fmt.attr("formatCode"))
        .or_else(|| numeric.attr("formatCode"))
        .filter(|code| !code.eq_ignore_ascii_case("General"))
        .map(str::to_owned);
    let value_axis = plot.children_named("axis").find_map(|axis| {
        let scaling = axis.child("valScaling")?;
        Some(ChartAxis {
            min: scaling.attr("min").and_then(|v| v.parse().ok()),
            max: scaling.attr("max").and_then(|v| v.parse().ok()),
            major_unit: scaling
                .attr("majorUnit")
                .and_then(|value| value.parse().ok()),
            visible: !axis.attr("hidden").is_some_and(is_truthy)
                && axis.child("tickLabels").is_some(),
            gridlines: axis.child("majorGridlines").is_some(),
            ..ChartAxis::default()
        })
    });
    let bin_width = layout
        .child("layoutPr")
        .and_then(|properties| properties.child("binning"))
        .and_then(|binning| binning.child("binSize"))
        .and_then(|size| match size.attr("val") {
            Some(value) => value.trim().parse::<f64>().ok(),
            None => size.text_content().trim().parse::<f64>().ok(),
        });
    let quartile_method = match layout
        .child("layoutPr")
        .and_then(|properties| properties.child("statistics"))
        .and_then(|statistics| statistics.attr("quartileMethod"))
    {
        Some("exclusive") => ChartExQuartileMethod::Exclusive,
        _ => ChartExQuartileMethod::Inclusive,
    };
    let series_name = layout
        .child("tx")
        .and_then(|tx| tx.child("txData"))
        .and_then(|data| data.child("v"))
        .map(XmlNode::text_content)
        .unwrap_or_default();
    Some(ChartSpec {
        title: chartex_title(root),
        axes: value_axis.into_iter().collect(),
        data_labels: DataLabels {
            visible: data_labels
                .and_then(|labels| labels.child("visibility"))
                .is_some_and(|visible| matches!(visible.attr("value"), Some("1" | "true"))),
            format,
            color: data_labels.and_then(|labels| label_color(labels, scope)),
            ..Default::default()
        },
        series: vec![ChartSeries {
            name: series_name,
            values: if kind == ChartExKind::Histogram {
                values.clone()
            } else {
                Vec::new()
            },
            ..Default::default()
        }],
        chart_ex: Some(ChartExSpec {
            kind,
            entries,
            bin_width,
            quartile_method,
        }),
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

fn chartex_values(numeric: &XmlNode) -> Option<Vec<f64>> {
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
        // ChartEx histograms use clusteredColumn with CT_Binning properties.
        "clusteredColumn" => Some(ChartExKind::Histogram),
        "boxWhisker" => Some(ChartExKind::BoxWhisker),
        "sunburst" => Some(ChartExKind::Sunburst),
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

fn chartex_entry(index: usize, value: f64, columns: &ChartExColumns<'_>) -> ChartExEntry {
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
        path: if matches!(columns.kind, ChartExKind::Treemap | ChartExKind::Sunburst) {
            path
        } else {
            Vec::new()
        },
    }
}

/// Doughnut hole, bar gap, first pie slice angle and chart-level data labels.
fn apply_plot_options(spec: &mut ChartSpec, chart_el: &XmlNode, scope: ColorScope<'_>) {
    if let Some(hole) = chart_el.child("holeSize").and_then(|h| h.attr_i64("val")) {
        spec.hole_pct = (hole as u32).clamp(10, 90);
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
            visible: flag_is_set(dlbls, "showVal"),
            color: label_color(dlbls, scope),
            show_percent: show_pct,
            format: dlbls
                .child("numFmt")
                .and_then(|n| n.attr("formatCode"))
                .map(String::from),
        };
    }
}

fn label_color(labels: &XmlNode, scope: ColorScope<'_>) -> Option<String> {
    let fill = labels.child("txPr")?.find_descendant("solidFill")?;
    scope
        .theme
        .resolve_color_with_map(fill, scope.clr_map_ovr)
        .map(|color| color.to_css())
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
    let labels = ser.child("dLbls");
    let visibility = labels
        .and_then(|node| node.child("showVal"))
        .and_then(|node| node.attr("val"))
        .map(is_truthy);
    let label_points = labels
        .filter(|_| visibility != Some(true))
        .into_iter()
        .flat_map(|node| node.children_named("dLbl"))
        .filter(|node| !flag_is_set(node, "delete"))
        .filter(|node| flag_is_set(node, "showVal") || flag_is_set(node, "showPercent"))
        .filter_map(|node| node.child("idx")?.attr("val")?.parse().ok())
        .collect();
    let marker = ser
        .child("marker")
        .and_then(|marker| marker.child("symbol"))
        .and_then(|symbol| symbol.attr("val"))
        .and_then(MarkerStyle::parse);
    let connect_points = placement
        .scatter_connects_points
        .map(|default| {
            ser.child("spPr")
                .and_then(|style| style.child("ln"))
                .map_or(default, |line| line.child("noFill").is_none())
        })
        .filter(|&connect| connect != (marker == Some(MarkerStyle::None)));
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
        show_values: visibility.filter(|&visible| visible || spec.data_labels.visible),
        label_color: labels.and_then(|labels| label_color(labels, scope)),
        label_position: labels
            .and_then(|labels| {
                labels
                    .child("dLblPos")
                    .or_else(|| labels.child("dLbl")?.child("dLblPos"))
            })
            .and_then(|position| presentlib_ir::LineLabelPosition::parse(position.attr("val")?)),
        format: labels
            .and_then(|labels| labels.child("numFmt"))
            .and_then(|format| format.attr("formatCode"))
            .map(str::to_owned),
        label_points,
        kind: placement.kind,
        secondary_axis: placement.secondary_axis,
        trendlines: parse_trendlines(ser, scope),
        error_bars: parse_error_bars(ser, "y", placement.implicit_error_direction, scope),
        x_error_bars: parse_error_bars(ser, "x", false, scope),
        smooth: ser.child("smooth").map_or(placement.smooth, |value| {
            value.attr("val").is_none_or(is_truthy)
        }),
        marker,
        connect_points,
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
                    .and_then(|m| m.attr("val")?.parse().ok())
            };
            let log_base = ax
                .child("scaling")
                .and_then(|scaling| scaling.child("logBase"))
                .and_then(|base| base.attr_f32("val"));
            let unit = |name| {
                ax.child(name)
                    .and_then(|unit| unit.attr("val")?.parse().ok())
            };
            let computed = ax
                .child("extLst")
                .and_then(|list| {
                    list.children_named("ext").find(|ext| {
                        ext.attr("uri") == Some(presentlib_ir::chart::COMPUTED_AXIS_EXT_URI)
                    })
                })
                .and_then(|ext| ext.child("computedAxis"));
            let was_computed = |key| computed.and_then(|marker| marker.attr(key)) == Some("1");
            let (min, max) = (scaling_bound("min"), scaling_bound("max"));
            let major_unit = unit("majorUnit");
            let minor_unit = unit("minorUnit");
            let autoscale = if ax_tag == "valAx"
                && computed.is_none()
                && (min.is_none() || max.is_none() || (log_base.is_none() && major_unit.is_none()))
            {
                presentlib_ir::AxisAutoscale::Auto
            } else {
                presentlib_ir::AxisAutoscale::Locked
            };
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
                min: min.filter(|_| !was_computed("min")),
                max: max.filter(|_| !was_computed("max")),
                autoscale,
                scale: if log_base.is_some() {
                    AxisScale::Log
                } else {
                    AxisScale::Linear
                },
                log_base,
                format: ax.child("numFmt")
                    .filter(|fmt| !fmt.attr("sourceLinked").is_some_and(is_truthy))
                    .and_then(|fmt| fmt.attr("formatCode"))
                    .filter(|code| !matches!(*code, "0%" if matches!(spec.kind, ChartKind::StackedBar100 | ChartKind::StackedColumn100)))
                    .map(str::to_owned),
                major_unit: major_unit.filter(|_| !was_computed("majorUnit")),
                label_interval: ax
                    .child("tickLblSkip")
                    .and_then(|skip| skip.attr("val")?.parse().ok()),
                minor_unit: minor_unit.filter(|_| !was_computed("minorUnit")),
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

fn extract_num_cache(container: &XmlNode) -> Vec<f64> {
    let cache = container
        .find_descendant("numCache")
        .or_else(|| container.find_descendant("numLit"));
    let Some(cache) = cache else {
        return Vec::new();
    };
    let limit = presentlib_ir::security::compile_options()
        .limits
        .template_nodes;
    let mut values = vec![
        f64::NAN;
        cache
            .child("ptCount")
            .and_then(|count| count.attr_i64("val"))
            .and_then(|count| usize::try_from(count).ok())
            .unwrap_or(0)
            .min(limit)
    ];
    for pt in cache.children_named("pt") {
        let Some(index) = pt
            .attr_i64("idx")
            .and_then(|i| usize::try_from(i).ok())
            .filter(|&i| i < limit)
        else {
            continue;
        };
        if index >= values.len() {
            values.resize(index + 1, f64::NAN);
        }
        if let Some(value) = pt
            .child("v")
            .and_then(|v| v.text_content().trim().parse().ok())
        {
            values[index] = value;
        }
    }
    values
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parsed_histogram_bin_width(bin_size: &str) -> Option<f64> {
        let xml = format!(
            r#"<chartSpace>
              <chartData><data id="0"><numDim type="val"><lvl ptCount="1"><pt idx="0">3</pt></lvl></numDim></data></chartData>
              <chart><plotArea><plotAreaRegion><series layoutId="clusteredColumn">
                <dataId val="0"/><layoutPr><binning>{bin_size}</binning></layoutPr>
              </series></plotAreaRegion></plotArea></chart>
            </chartSpace>"#
        );
        let root = crate::xml_util::parse_xml(&xml).unwrap();
        parse_chart_space(&root, &PptxTheme::default(), None)
            .and_then(|spec| spec.chart_ex)
            .and_then(|spec| spec.bin_width)
    }

    #[test]
    fn chartex_histogram_bin_size_prefers_val_and_reads_legacy_text() {
        assert_eq!(
            parsed_histogram_bin_width(r#"<binSize val="2.5"/>"#),
            Some(2.5)
        );
        assert_eq!(
            parsed_histogram_bin_width("<binSize>1.25</binSize>"),
            Some(1.25)
        );
        assert_eq!(
            parsed_histogram_bin_width(r#"<binSize val="2.5">1.25</binSize>"#),
            Some(2.5)
        );
    }

    #[test]
    fn a_single_right_log_axis_stays_primary() {
        let xml = r#"<chartSpace><chart><plotArea>
          <barChart><barDir val="col"/><ser/><axId val="1"/><axId val="2"/></barChart>
          <catAx><axId val="1"/><axPos val="b"/></catAx>
          <valAx><axId val="2"/><axPos val="r"/>
            <scaling><logBase val="10"/><min val="0.001"/><max val="0.01"/></scaling>
          </valAx>
        </plotArea></chart></chartSpace>"#;
        let root = crate::xml_util::parse_xml(xml).unwrap();
        let spec = parse_chart_space(&root, &PptxTheme::default(), None).unwrap();
        assert_eq!(spec.kind, ChartKind::Column);
        assert!(!spec.series[0].secondary_axis);
        let axis = spec
            .axes
            .iter()
            .find(|axis| axis.pos == AxisPos::Right)
            .unwrap();
        assert_eq!((axis.scale, axis.log_base), (AxisScale::Log, Some(10.0)));
        assert_eq!((axis.min, axis.max), (Some(0.001), Some(0.01)));
    }

    #[test]
    fn powerpoint_bar_series_recover_error_bars_with_an_implicit_direction() {
        let theme = PptxTheme::default();
        let parse = |direction, implicit_direction| {
            let xml = format!(
                r#"<ser><errBars>{direction}<errBarType val="both"/>
                <errValType val="fixedVal"/><val val="2"/></errBars></ser>"#
            );
            let series = crate::xml_util::parse_xml(&xml).unwrap();
            parse_error_bars(
                &series,
                "y",
                implicit_direction,
                ColorScope {
                    theme: &theme,
                    clr_map_ovr: None,
                },
            )
        };
        assert!(parse("", true).is_some());
        assert!(parse("", false).is_none());
        assert!(parse(r#"<errDir val="x"/>"#, true).is_none());
        assert!(parse(r#"<errDir val="y"/>"#, false).is_some());
    }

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
