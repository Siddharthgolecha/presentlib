//! `<chart>` emission and the extracted `data.js` chart datasets.

use std::fmt::Write;

use presentlib_ir::{
    AxisPos, ChartAxis, ChartKind, ChartSeries, ChartSpec, ErrorBarDirection, ErrorBarKind,
    LegendPos, MarkerStyle, SeriesKind, TrendlineKind, TrendlineSpec,
};

use super::format::{html_attr_escape, html_text_escape};
use super::leaf::LeafParts;

pub(super) fn build_data_js(chart_js_entries: &[String]) -> String {
    let mut js = String::new();
    putln!(js, "// Extracted chart datasets from .pptx");
    for entry in chart_js_entries {
        putln!(js, "{entry}\n");
    }
    js
}

pub(super) fn format_chart_data_js(idx: usize, spec: &ChartSpec) -> String {
    let cats = serde_json::to_string(&spec.categories).unwrap_or_else(|_| "[]".into());
    let series_json: Vec<String> = spec
        .series
        .iter()
        .map(|s| {
            format!(
                "  {{ name: {}, values: {} }}",
                serde_json::to_string(&s.name).unwrap_or_else(|_| "\"\"".into()),
                serde_json::to_string(&s.values).unwrap_or_else(|_| "[]".into()),
            )
        })
        .collect();
    format!(
        "export const chart{idx}Data = {{\n  categories: {cats},\n  series: [\n{}\n  ],\n}};",
        series_json.join(",\n")
    )
}

#[allow(clippy::too_many_lines)]
pub(super) fn emit_chart(spec: &ChartSpec, parts: &LeafParts, out: &mut String) {
    let pad = parts.pad();
    push_chart_open_tag(spec, parts, &pad, out);

    if let Some(cx) = &spec.chart_ex {
        if cx.kind == presentlib_ir::ChartExKind::Histogram {
            let name = spec
                .series
                .first()
                .map_or("", |series| series.name.as_str());
            let values = cx
                .entries
                .iter()
                .map(|entry| entry.value.to_string())
                .collect::<Vec<_>>()
                .join(",");
            putln!(
                out,
                "{pad}  <series name=\"{}\" values=\"{}\"></series>",
                html_attr_escape(name),
                html_attr_escape(&values)
            );
        } else {
            for entry in &cx.entries {
                let path = if entry.path.is_empty() {
                    String::new()
                } else {
                    format!(" path=\"{}\"", html_attr_escape(&entry.path.join("/")))
                };
                putln!(
                    out,
                    "{pad}  <item label=\"{}\" value=\"{}\" total=\"{}\"{}></item>",
                    html_attr_escape(&entry.label),
                    entry.value,
                    entry.total,
                    path
                );
            }
        }
    } else if !spec.categories.is_empty() {
        putln!(
            out,
            "{pad}  <categories>{}</categories>",
            html_text_escape(
                &spec
                    .categories
                    .iter()
                    .map(|label| {
                        if label.contains([',', '"'])
                            || label.trim() != label
                            || (spec.categories.len() == 1 && label.is_empty())
                        {
                            format!("\"{}\"", label.replace('"', "\"\""))
                        } else {
                            label.clone()
                        }
                    })
                    .collect::<Vec<_>>()
                    .join(", ")
            )
        );
    }
    if spec
        .chart_ex
        .as_ref()
        .is_none_or(|cx| cx.kind != presentlib_ir::ChartExKind::Histogram)
    {
        for series in &spec.series {
            push_series(series, &pad, out);
        }
    }
    if let Some(pos) = spec.line_label_position {
        putln!(
            out,
            "{pad}  <data-labels visible=\"{}\" position=\"{}\" />",
            spec.data_labels.visible,
            pos.html()
        );
    }
    if spec.data_table {
        putln!(out, "{pad}  <data-table />");
    }
    for axis in &spec.axes {
        push_axis(axis, &pad, out);
    }
    if let Some(plot) = spec.plot_area {
        putln!(
            out,
            "{pad}  <plot-area x=\"{}\" y=\"{}\" w=\"{}\" h=\"{}\" />",
            plot.x,
            plot.y,
            plot.w,
            plot.h
        );
    }
    for line in &spec.ref_lines {
        put!(
            out,
            "{pad}  <ref-line axis=\"{}\" value=\"{}\"",
            axis_pos_name(line.axis),
            line.value
        );
        if let Some(label) = &line.label {
            put!(out, " label=\"{}\"", html_attr_escape(label));
        }
        if let Some(size) = line.label_size_pt {
            put!(out, " label-size=\"{size}pt\"");
        }
        if let Some(color) = &line.color {
            put!(out, " color=\"{}\"", html_attr_escape(color));
        }
        if line.dashed {
            put!(out, " dashed");
        }
        putln!(out, " />");
    }
    if spec.legend.visible {
        putln!(
            out,
            "{pad}  <legend visible=\"true\" pos=\"{}\"></legend>",
            legend_pos_name(spec.legend.pos)
        );
    }

    putln!(out, "{pad}</chart>");
}

fn push_chart_open_tag(spec: &ChartSpec, parts: &LeafParts, pad: &str, out: &mut String) {
    put!(
        out,
        "{pad}<chart kind=\"{}\"{}{}",
        spec.chart_ex
            .as_ref()
            .map(|cx| match cx.kind {
                presentlib_ir::ChartExKind::Waterfall => "waterfall",
                presentlib_ir::ChartExKind::Funnel => "funnel",
                presentlib_ir::ChartExKind::Treemap => "treemap",
                presentlib_ir::ChartExKind::Histogram => "histogram",
                presentlib_ir::ChartExKind::BoxWhisker => "box-whisker",
                presentlib_ir::ChartExKind::Sunburst => "sunburst",
            })
            .unwrap_or_else(|| chart_kind_name(spec.kind)),
        parts.class_attr(),
        parts.object_attrs
    );
    if spec.rtl {
        put!(out, " dir=\"rtl\"");
    }
    if let Some(lang) = &spec.lang {
        put!(out, " lang=\"{}\"", html_attr_escape(lang));
    }
    if let Some(family) = &spec.font_family {
        let font = family.replace('\\', r"\\").replace('"', r#"\""#);
        put!(
            out,
            " style=\"{}\"",
            html_attr_escape(&format!("font-family: \"{font}\""))
        );
    }
    if let Some(title) = &spec.title {
        put!(out, " title=\"{}\"", html_attr_escape(title));
    }
    if spec.chart_ex.is_some() && !spec.data_labels.visible {
        put!(out, " show-values=\"false\"");
    }
    if let Some(cx) = &spec.chart_ex {
        if let Some(width) = cx.bin_width {
            put!(out, " bin-width=\"{width}\"");
        }
        if cx.quartile_method == presentlib_ir::ChartExQuartileMethod::Exclusive {
            put!(out, " quartile-method=\"exclusive\"");
        }
    }
    if !spec.colors.is_empty() {
        put!(
            out,
            " colors=\"{}\"",
            html_attr_escape(&spec.colors.join(","))
        );
    }
    if spec.gap_width != ChartSpec::default().gap_width {
        put!(out, " gap-width=\"{}\"", spec.gap_width);
    }
    if let Some(format) = &spec.data_labels.format {
        put!(out, " format=\"{}\"", html_attr_escape(format));
    }
    if let Some(color) = &spec.data_labels.color {
        put!(out, " label-color=\"{}\"", html_attr_escape(color));
    }
    if !spec.legend.visible {
        put!(out, " show-legend=\"false\"");
    }
    if spec.data_labels.visible {
        put!(out, " show-values=\"true\"");
    }
    if spec.data_labels.show_percent {
        put!(out, " show-percent=\"true\"");
    }
    putln!(out, ">");
}

fn push_series(ser: &ChartSeries, pad: &str, out: &mut String) {
    push_series_open_tag(ser, pad, out);
    if ser.trendlines.is_empty() && ser.error_bars.is_none() && ser.x_error_bars.is_none() {
        putln!(out, "></series>");
        return;
    }
    putln!(out, ">");
    for tl in &ser.trendlines {
        push_trendline(tl, pad, out);
    }
    if let Some(error_bars) = &ser.error_bars {
        push_error_bars(error_bars, false, pad, out);
    }
    if let Some(error_bars) = &ser.x_error_bars {
        push_error_bars(error_bars, true, pad, out);
    }
    putln!(out, "{pad}  </series>");
}

/// Writes `<series ...` attributes without the closing `>`.
fn push_series_open_tag(ser: &ChartSeries, pad: &str, out: &mut String) {
    put!(
        out,
        "{pad}  <series name=\"{}\"",
        html_attr_escape(&ser.name)
    );
    if ser.smooth {
        out.push_str(r#" smooth="true""#);
    }
    if let Some(connect) = ser.connect_points {
        put!(out, " connect-points=\"{connect}\"");
    }
    if let Some(marker) = ser.marker.filter(|&marker| marker != MarkerStyle::Circle) {
        put!(out, r#" marker="{}""#, marker.ooxml_val());
    }
    if let Some(kind) = ser.kind {
        put!(out, " kind=\"{}\"", series_kind_name(kind));
    }
    if ser.secondary_axis {
        put!(out, " axis=\"right\"");
    }
    if let Some(c) = &ser.color {
        put!(out, " color=\"{}\"", html_attr_escape(c));
    }
    if let Some(show_values) = ser.show_values {
        put!(out, " show-values=\"{show_values}\"");
    }
    if let Some(format) = &ser.format {
        put!(out, " format=\"{}\"", html_attr_escape(format));
    }
    if let Some(color) = &ser.label_color {
        put!(out, " label-color=\"{}\"", html_attr_escape(color));
    }
    if let Some(position) = ser.label_position {
        put!(out, " label-position=\"{}\"", position.html());
    }
    if !ser.label_points.is_empty() {
        let indices = ser
            .label_points
            .iter()
            .map(usize::to_string)
            .collect::<Vec<_>>()
            .join(",");
        put!(out, " label-points=\"{indices}\"");
    }
    for (attr, values) in [
        ("values", &ser.values),
        ("x", &ser.x_values),
        ("sizes", &ser.sizes),
    ] {
        if !values.is_empty() {
            put!(
                out,
                " {attr}=\"{}\"",
                values
                    .iter()
                    .map(|v| if v.is_finite() {
                        v.to_string()
                    } else {
                        String::new()
                    })
                    .collect::<Vec<_>>()
                    .join(",")
            );
        }
    }
}

fn push_trendline(tl: &TrendlineSpec, pad: &str, out: &mut String) {
    put!(out, "{pad}    <trendline");
    push_trendline_type(tl.kind, out);
    if let Some(c) = &tl.color {
        put!(out, " color=\"{}\"", html_attr_escape(c));
    }
    if !tl.dashed {
        put!(out, " dashed=\"false\"");
    }
    if let Some(lbl) = &tl.label {
        put!(out, " label=\"{}\"", html_attr_escape(lbl));
    }
    if tl.display_eq {
        put!(out, " display-eq=\"true\"");
    }
    if tl.display_r2 {
        put!(out, " display-r2=\"true\"");
    }
    putln!(out, " />");
}

fn push_trendline_type(kind: TrendlineKind, out: &mut String) {
    match kind {
        TrendlineKind::Linear => {
            put!(out, " type=\"linear\"");
        }
        TrendlineKind::Exponential => {
            put!(out, " type=\"exponential\"");
        }
        TrendlineKind::Logarithmic => {
            put!(out, " type=\"logarithmic\"");
        }
        TrendlineKind::Polynomial(o) => {
            put!(out, " type=\"polynomial\" order=\"{o}\"");
        }
        TrendlineKind::Power => {
            put!(out, " type=\"power\"");
        }
        TrendlineKind::MovingAverage(p) => {
            put!(out, " type=\"moving-average\" period=\"{p}\"");
        }
    }
}

fn series_kind_name(kind: SeriesKind) -> &'static str {
    match kind {
        SeriesKind::Column => "column",
        SeriesKind::Line => "line",
        SeriesKind::Area => "area",
    }
}

fn join_chart_values(values: &[f64]) -> String {
    values
        .iter()
        .map(|value| {
            if value.is_finite() {
                value.to_string()
            } else {
                String::new()
            }
        })
        .collect::<Vec<_>>()
        .join(",")
}

fn push_error_bars(bars: &presentlib_ir::ErrorBars, x_axis: bool, pad: &str, out: &mut String) {
    put!(out, "{pad}    <error-bars");
    if x_axis {
        put!(out, " axis=\"x\"");
    }
    match &bars.kind {
        ErrorBarKind::Fixed { value } => {
            put!(out, " type=\"fixed\" value=\"{}\"", value);
        }
        ErrorBarKind::Percentage { value } => {
            put!(out, " type=\"percentage\" value=\"{}\"", value);
        }
        ErrorBarKind::Custom { plus, minus } => {
            put!(
                out,
                " type=\"custom\" plus=\"{}\" minus=\"{}\"",
                join_chart_values(plus),
                join_chart_values(minus)
            );
        }
    }
    if bars.direction != ErrorBarDirection::Both {
        put!(out, " direction=\"{}\"", bars.direction.as_str());
    }
    if let Some(color) = &bars.color {
        put!(out, " color=\"{}\"", html_attr_escape(color));
    }
    putln!(out, " />");
}

fn push_axis(ax: &ChartAxis, pad: &str, out: &mut String) {
    put!(
        out,
        "{pad}  <axis pos=\"{}\" visible=\"{}\" gridlines=\"{}\"",
        axis_pos_name(ax.pos),
        ax.visible,
        ax.gridlines
    );
    if let Some(t) = &ax.title {
        put!(out, " title=\"{}\"", html_attr_escape(t));
    }
    if let Some(format) = &ax.format {
        put!(out, " format=\"{}\"", html_attr_escape(format));
    }
    if ax.scale == presentlib_ir::AxisScale::Log {
        put!(out, " scale=\"log\"");
        if let Some(base) = ax.log_base {
            put!(out, " log-base=\"{base}\"");
        }
    }
    if ax.autoscale == presentlib_ir::AxisAutoscale::Auto {
        put!(out, " autoscale=\"auto\"");
    }
    if let Some(mn) = ax.min {
        put!(out, " min=\"{}\"", mn);
    }
    if let Some(mx) = ax.max {
        put!(out, " max=\"{}\"", mx);
    }
    if let Some(interval) = ax.label_interval {
        put!(out, " label-interval=\"{interval}\"");
    }
    if let Some(mu) = ax.major_unit {
        put!(out, " major-interval=\"{mu}\"");
    }
    if let Some(miu) = ax.minor_unit {
        put!(out, " minor-interval=\"{miu}\"");
    }
    if let Some(tm) = ax.major_tick_mark
        && tm != presentlib_ir::TickMark::None
    {
        put!(out, " tick-direction=\"{}\"", tm.html_name());
    }
    if let Some(mtm) = ax.minor_tick_mark
        && mtm != presentlib_ir::TickMark::None
    {
        put!(out, " minor-tick-direction=\"{}\"", mtm.html_name());
    }
    if ax.minor_gridlines == Some(true) {
        put!(out, " minor-gridlines=\"true\"");
    }
    putln!(out, "></axis>");
}

fn chart_kind_name(kind: ChartKind) -> &'static str {
    match kind {
        ChartKind::Bar => "bar",
        ChartKind::Column => "column",
        ChartKind::StackedBar => "stacked-bar",
        ChartKind::StackedColumn => "stacked-column",
        ChartKind::StackedBar100 => "stacked-bar-100",
        ChartKind::StackedColumn100 => "stacked-column-100",
        ChartKind::Line => "line",
        ChartKind::Area => "area",
        ChartKind::StackedArea => "stacked-area",
        ChartKind::Pie => "pie",
        ChartKind::Doughnut => "doughnut",
        ChartKind::Scatter => "scatter",
        ChartKind::Bubble => "bubble",
        ChartKind::Radar => "radar",
        ChartKind::Combo => "combo",
    }
}

fn axis_pos_name(pos: AxisPos) -> &'static str {
    match pos {
        AxisPos::Bottom => "bottom",
        AxisPos::Left => "left",
        AxisPos::Top => "top",
        AxisPos::Right => "right",
    }
}

fn legend_pos_name(pos: LegendPos) -> &'static str {
    match pos {
        LegendPos::Top => "top",
        LegendPos::Bottom => "bottom",
        LegendPos::Left => "left",
        LegendPos::Right => "right",
    }
}
