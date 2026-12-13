//! OOXML `c:chartSpace` native chart parser.

use std::collections::HashMap;

use presentlib_ir::{
    AxisPos, ChartAxis, ChartExEntry, ChartExKind, ChartExSpec, ChartKind, ChartLegend,
    ChartSeries, ChartSpec, DataLabels, ErrorBarKind, ErrorBars, LegendPos, SeriesKind,
    TrendlineKind, TrendlineSpec,
};

use crate::theme::PptxTheme;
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

    let right_ax_ids: Vec<&str> = plot_area
        .children_named("valAx")
        .filter(|ax| ax.child("axPos").and_then(|p| p.attr("val")) == Some("r"))
        .filter_map(|ax| ax.child("axId").and_then(|id| id.attr("val")))
        .collect();

    let is_combo = plots.len() > 1
        || plots.iter().any(|(_, el)| {
            el.children_named("axId")
                .any(|id| id.attr("val").is_some_and(|v| right_ax_ids.contains(&v)))
        });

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
    let mut ordered_series: Vec<(usize, ChartSeries)> = Vec::new();
    for (plot_kind, chart_el) in &plots {
        let ser_kind = is_combo.then_some(match plot_kind {
            ChartKind::Line => SeriesKind::Line,
            ChartKind::Area | ChartKind::StackedArea => SeriesKind::Area,
            _ => SeriesKind::Column,
        });
        let secondary = chart_el
            .children_named("axId")
            .any(|id| id.attr("val").is_some_and(|v| right_ax_ids.contains(&v)));
        for ser in chart_el.children_named("ser") {
            let order = ser
                .child("order")
                .or_else(|| ser.child("idx"))
                .and_then(|n| n.attr_i64("val"))
                .unwrap_or(ordered_series.len() as i64)
                .max(0) as usize;
            let s = build_series(&mut spec, ser, ser_kind, secondary, theme, clr_map_ovr);
            ordered_series.push((order, s));
        }
    }
    ordered_series.sort_by_key(|(ord, _)| *ord);
    spec.series = ordered_series.into_iter().map(|(_, s)| s).collect();
    spec.legend = parse_legend(chart);
    parse_axes(&mut spec, plot_area);
    Some(spec)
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
    let string_dim = data.child("strDim")?;
    let mut labels = Vec::new();
    for level in string_dim.children_named("lvl") {
        let mut vals = vec![String::new(); level.attr_i64("ptCount").unwrap_or(0).max(0) as usize];
        for pt in level.children_named("pt") {
            let i = pt.attr_i64("idx")?.max(0) as usize;
            if i < vals.len() {
                vals[i] = pt.text_content();
            }
        }
        labels.push(vals);
    }
    let numeric = data.child("numDim")?.child("lvl")?;
    let mut values = vec![0.0; numeric.attr_i64("ptCount").unwrap_or(0).max(0) as usize];
    for pt in numeric.children_named("pt") {
        let i = pt.attr_i64("idx")?.max(0) as usize;
        if i < values.len() {
            values[i] = pt.text_content().parse().ok()?;
        }
    }
    let layout = root
        .child("chart")?
        .child("plotArea")?
        .child("plotAreaRegion")?
        .child("series")?;
    let kind = match layout.attr("layoutId")? {
        "waterfall" => ChartExKind::Waterfall,
        "funnel" => ChartExKind::Funnel,
        "treemap" => ChartExKind::Treemap,
        _ => return None,
    };
    let title = root
        .child("chart")
        .and_then(|chart| chart.child("title"))
        .and_then(|title| title.child("tx"))
        .and_then(|tx| tx.child("txData"))
        .and_then(|data| data.child("v"))
        .map(XmlNode::text_content);
    let totals: Vec<usize> = layout
        .child("layoutPr")
        .into_iter()
        .flat_map(|p| p.child("subtotals"))
        .flat_map(|s| s.children_named("idx"))
        .filter_map(|n| n.attr_i64("val").map(|v| v.max(0) as usize))
        .collect();
    let entries = values
        .iter()
        .enumerate()
        .map(|(i, &value)| {
            let path = labels
                .iter()
                .rev()
                .filter_map(|level| level.get(i).cloned())
                .filter(|s| !s.is_empty())
                .collect::<Vec<_>>();
            let label = path
                .last()
                .cloned()
                .unwrap_or_else(|| format!("Item {}", i + 1));
            ChartExEntry {
                label,
                value,
                total: totals.contains(&i),
                path: if kind == ChartExKind::Treemap {
                    path
                } else {
                    Vec::new()
                },
            }
        })
        .collect();
    Some(ChartSpec {
        title,
        chart_ex: Some(ChartExSpec { kind, entries }),
        ..Default::default()
    })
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

fn parse_trendlines(
    ser: &XmlNode,
    theme: &PptxTheme,
    clr_map_ovr: Option<&HashMap<String, String>>,
) -> Vec<TrendlineSpec> {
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
                .and_then(|sf| theme.resolve_color_with_map(sf, clr_map_ovr))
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
    kind: Option<SeriesKind>,
    secondary_axis: bool,
    theme: &PptxTheme,
    clr_map_ovr: Option<&HashMap<String, String>>,
) -> ChartSeries {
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
        kind,
        secondary_axis,
        trendlines: parse_trendlines(ser, theme, clr_map_ovr),
        error_bars: parse_error_bars(ser),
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
            spec.axes.push(ChartAxis {
                pos,
                title: trimmed_title(ax),
                visible: !flag_is_set(ax, "delete"),
                gridlines: ax.child("majorGridlines").is_some(),
                min: scaling_bound("min"),
                max: scaling_bound("max"),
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
