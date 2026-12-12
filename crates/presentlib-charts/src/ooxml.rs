//! Unified OOXML `<c:chartSpace>` generator supporting all 14 standard PowerPoint chart kinds
//! with embedded `.xlsx` workbook references so PowerPoint's "Edit Data" works natively.

use presentlib_ir::{
    AxisPos, AxisScale, ChartAxis, ChartKind, ChartSeries, ChartSpec, Color, ErrorBarKind,
    LegendPos, SeriesKind, Theme, TrendlineKind,
};
use presentlib_xml::El;

use crate::xlsx::{build_chart_xlsx, col_letter};
use crate::{ChartError, ChartPackage, resolve_palette, series_color};

const NS_CHART: &str = "http://schemas.openxmlformats.org/drawingml/2006/chart";
const NS_DRAWING: &str = "http://schemas.openxmlformats.org/drawingml/2006/main";
const NS_REL: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
const NS_PACKAGE_REL: &str = "http://schemas.openxmlformats.org/package/2006/relationships";

/// Axis ids shared by every plot and the axes that reference them.
const CAT_AXIS_ID: u32 = 1001;
const VAL_AXIS_ID: u32 = 1002;
const VAL_AXIS_2_ID: u32 = 1003;
const CAT_AXIS_2_ID: u32 = 1004;

/// Line widths in EMU.
const SERIES_LINE_EMU: u32 = 25_400;
const REF_LINE_EMU: u32 = 19_050;
const TRENDLINE_EMU: u32 = 19_050;
const BUBBLE_OUTLINE_EMU: u32 = 9_525;
/// Bubble fill opacity (75%) in 1/1000 %.
const BUBBLE_ALPHA: u32 = 75_000;
/// Marker size (pt) for scatter series.
const SCATTER_MARKER_SIZE: u32 = 7;
/// Default bubble size when a series defines none.
const DEFAULT_BUBBLE_SIZE: f32 = 10.0;
/// Maximum bar gap width PowerPoint accepts.
const MAX_GAP_WIDTH: u32 = 500;
/// Font sizes in 1/100 pt.
const TITLE_FONT_SZ: u32 = 1400;
const AXIS_TITLE_FONT_SZ: u32 = 1000;
const DATA_LABEL_FONT_SZ: u32 = 1050;
/// Pie/doughnut plot-area inset used when the legend is hidden.
const HIDDEN_LEGEND_PLOT_INSET: (&str, &str, &str, &str) = ("0.04", "0.04", "0.92", "0.92");

/// Build a complete OOXML chart package (`chart.xml`, `chart.xml.rels`, and embedded `.xlsx`).
pub fn build_ooxml_chart(
    spec: &ChartSpec,
    chart_idx: usize,
    theme: &Theme,
) -> Result<ChartPackage, ChartError> {
    validate_chart_features(spec)?;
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

fn validate_chart_features(spec: &ChartSpec) -> Result<(), ChartError> {
    let category_chart = matches!(
        spec.kind,
        ChartKind::Bar
            | ChartKind::Column
            | ChartKind::StackedBar
            | ChartKind::StackedColumn
            | ChartKind::StackedBar100
            | ChartKind::StackedColumn100
            | ChartKind::Line
            | ChartKind::Area
            | ChartKind::StackedArea
    );
    if spec.data_table && !category_chart {
        return Err(ChartError::InvalidInput(
            "data-table is supported only on category bar, column, line, and area charts".into(),
        ));
    }
    for (series_idx, series) in spec.series.iter().enumerate() {
        let Some(bars) = &series.error_bars else {
            continue;
        };
        if !category_chart && spec.kind != ChartKind::Combo {
            return Err(ChartError::InvalidInput(format!(
                "error-bars are unsupported for {:?} charts (series {})",
                spec.kind,
                series_idx + 1
            )));
        }
        let valid = |v: &f32| v.is_finite() && *v >= 0.0;
        let values_ok = match &bars.kind {
            ErrorBarKind::Fixed { value } | ErrorBarKind::Percentage { value } => valid(value),
            ErrorBarKind::Custom { plus, minus } => {
                plus.len() == series.values.len()
                    && minus.len() == series.values.len()
                    && plus.iter().all(valid)
                    && minus.iter().all(valid)
            }
        };
        if !values_ok {
            return Err(ChartError::InvalidInput(format!(
                "error-bar values for series {} must be finite and nonnegative; custom plus/minus arrays must match the series value count",
                series_idx + 1
            )));
        }
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Small element helpers
// ---------------------------------------------------------------------------

/// `<tag val="…"/>`
fn val_el(tag: &'static str, val: impl std::fmt::Display) -> El {
    El::new(tag).attr("val", val)
}

fn srgb(color: Color) -> El {
    El::new("a:srgbClr").attr("val", color.to_ooxml_hex())
}

fn solid_fill(color: Color) -> El {
    El::new("a:solidFill").child(srgb(color))
}

fn no_fill_line() -> El {
    El::new("a:ln").child(El::new("a:noFill"))
}

fn flag(on: bool) -> u8 {
    u8::from(on)
}

/// `<c:pt idx="i"><c:v>text</c:v></c:pt>`
fn point(idx: usize, text: impl Into<String>) -> El {
    El::new("c:pt")
        .attr("idx", idx)
        .child(El::new("c:v").text(text))
}

fn series_name(s: &ChartSeries, idx: usize) -> String {
    if s.name.is_empty() {
        format!("Series {}", idx + 1)
    } else {
        s.name.clone()
    }
}

/// Series header shared by every `<c:ser>`: `<c:idx/>` and `<c:order/>`.
fn series_header(idx: usize) -> El {
    El::new("c:ser")
        .child(val_el("c:idx", idx))
        .child(val_el("c:order", idx))
}

fn axis_ids_pair(cat_id: u32, val_id: u32) -> [El; 2] {
    [val_el("c:axId", cat_id), val_el("c:axId", val_id)]
}

fn axis_pos_code(pos: AxisPos) -> &'static str {
    match pos {
        AxisPos::Left => "l",
        AxisPos::Bottom => "b",
        AxisPos::Top => "t",
        AxisPos::Right => "r",
    }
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
    if let Some(pa) = spec.plot_area {
        return Some(manual_layout(
            &format!("{:.4}", pa.x),
            &format!("{:.4}", pa.y),
            &format!("{:.4}", pa.w),
            &format!("{:.4}", pa.h),
        ));
    }
    let is_radial = matches!(spec.kind, ChartKind::Doughnut | ChartKind::Pie);
    (is_radial && !spec.legend.visible).then(|| {
        let (x, y, w, h) = HIDDEN_LEGEND_PLOT_INSET;
        manual_layout(x, y, w, h)
    })
}

fn is_combo_chart(spec: &ChartSpec) -> bool {
    matches!(
        spec.kind,
        ChartKind::Combo | ChartKind::Column | ChartKind::Line | ChartKind::Area
    ) && (spec.kind == ChartKind::Combo
        || spec
            .series
            .iter()
            .any(|s| s.kind.is_some() || s.secondary_axis))
}

fn plot_elements(spec: &ChartSpec, theme: &Theme) -> Vec<El> {
    if is_combo_chart(spec) {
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

/// `<c:tx><c:rich>…</c:rich></c:tx>` around one paragraph.
fn rich_text_tx(paragraph: El) -> El {
    El::new("c:tx").child(
        El::new("c:rich")
            .child(El::new("a:bodyPr"))
            .child(El::new("a:lstStyle"))
            .child(paragraph),
    )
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
        .child(
            El::new("c:externalData")
                .attr("r:id", "rId1")
                .child(val_el("c:autoUpdate", 0)),
        )
        .to_document()
}

// ---------------------------------------------------------------------------
// Data labels, references, series
// ---------------------------------------------------------------------------

/// The `<c:show*>` flag group that ends every data-label block.
fn show_flags(show_val: bool, show_pct: bool) -> [El; 5] {
    [
        val_el("c:showLegendKey", 0),
        val_el("c:showVal", flag(show_val)),
        val_el("c:showCatName", 0),
        val_el("c:showSerName", 0),
        val_el("c:showPercent", flag(show_pct)),
    ]
}

fn dlbls_el(
    show_val: bool,
    show_pct: bool,
    color: Option<Color>,
    fmt: Option<&str>,
    label_points: &[usize],
) -> El {
    let tx_pr = color.map(|c| {
        El::new("c:txPr")
            .child(El::new("a:bodyPr"))
            .child(El::new("a:lstStyle"))
            .child(
                El::new("a:p")
                    .child(
                        El::new("a:pPr").child(
                            El::new("a:defRPr")
                                .attr("sz", DATA_LABEL_FONT_SZ)
                                .child(solid_fill(c)),
                        ),
                    )
                    .child(El::new("a:endParaRPr").attr("lang", "en-US")),
            )
    });
    let num_fmt = fmt.map(|f| {
        El::new("c:numFmt")
            .attr("formatCode", f)
            .attr("sourceLinked", 0)
    });

    if !label_points.is_empty() {
        let per_point = label_points.iter().map(|&idx| {
            let [legend_key, _, cat, ser, pct] = show_flags(true, show_pct);
            El::new("c:dLbl")
                .child(val_el("c:idx", idx))
                .child_opt(num_fmt.clone())
                .child_opt(tx_pr.clone())
                .child(legend_key)
                .child(val_el("c:showVal", 1))
                .child(cat)
                .child(ser)
                .child(pct)
        });
        return El::new("c:dLbls")
            .children(per_point)
            .child_opt(num_fmt)
            .child_opt(tx_pr)
            .children(show_flags(false, false));
    }
    El::new("c:dLbls")
        .child_opt(num_fmt)
        .child_opt(tx_pr)
        .children(show_flags(show_val, show_pct))
}

fn cat_ref_el(categories: &[String], count: usize) -> El {
    let n = categories.len().max(count);
    let pts = (0..n).map(|i| {
        let label = categories
            .get(i)
            .cloned()
            .unwrap_or_else(|| format!("Item {}", i + 1));
        point(i, label)
    });
    El::new("c:cat").child(
        El::new("c:strRef")
            .child(El::new("c:f").text(format!("Sheet1!$A$2:$A${}", n + 1)))
            .child(
                El::new("c:strCache")
                    .child(val_el("c:ptCount", n))
                    .children(pts),
            ),
    )
}

fn num_ref_el(tag: &'static str, col_idx: usize, values: &[f32]) -> El {
    let col = col_letter(col_idx);
    let pts = values
        .iter()
        .enumerate()
        .map(|(i, v)| point(i, v.to_string()));
    El::new(tag).child(
        El::new("c:numRef")
            .child(El::new("c:f").text(format!("Sheet1!${col}$2:${col}${}", values.len() + 1)))
            .child(
                El::new("c:numCache")
                    .child(El::new("c:formatCode").text("General"))
                    .child(val_el("c:ptCount", values.len()))
                    .children(pts),
            ),
    )
}

fn series_tx_ref(col_idx: usize, name: &str) -> El {
    let col = col_letter(col_idx);
    El::new("c:tx").child(
        El::new("c:strRef")
            .child(El::new("c:f").text(format!("Sheet1!${col}$1")))
            .child(
                El::new("c:strCache")
                    .child(val_el("c:ptCount", 1))
                    .child(point(0, name)),
            ),
    )
}

fn category_series_sp_pr(color: Color, is_line: bool) -> El {
    if is_line {
        El::new("c:spPr").child(
            El::new("a:ln")
                .attr("w", SERIES_LINE_EMU)
                .child(solid_fill(color)),
        )
    } else {
        El::new("c:spPr")
            .child(solid_fill(color))
            .child(no_fill_line())
    }
}

fn trendlines_els(s: &ChartSeries, series_clr: Color, theme: &Theme) -> Vec<El> {
    s.trendlines
        .iter()
        .map(|tl| {
            let color = tl
                .color
                .as_deref()
                .and_then(|c| theme.resolve_color(c))
                .unwrap_or(series_clr);
            let line = El::new("a:ln")
                .attr("w", TRENDLINE_EMU)
                .child(solid_fill(color))
                .child_opt(tl.dashed.then(|| val_el("a:prstDash", "dash")));
            let type_val = match tl.kind {
                TrendlineKind::Linear => "linear",
                TrendlineKind::Exponential => "exp",
                TrendlineKind::Logarithmic => "log",
                TrendlineKind::Polynomial(_) => "poly",
                TrendlineKind::Power => "power",
                TrendlineKind::MovingAverage(_) => "movingAvg",
            };
            let order_el = match tl.kind {
                TrendlineKind::Polynomial(ord) => Some(val_el("c:order", ord.clamp(2, 6))),
                _ => None,
            };
            let period_el = match tl.kind {
                TrendlineKind::MovingAverage(p) => Some(val_el("c:period", p.max(2))),
                _ => None,
            };
            El::new("c:trendline")
                .child_opt(tl.label.as_deref().map(|lbl| El::new("c:name").text(lbl)))
                .child(El::new("c:spPr").child(line))
                .child(val_el("c:trendlineType", type_val))
                .child_opt(order_el)
                .child_opt(period_el)
                .child(val_el("c:dispRSqr", flag(tl.display_r2)))
                .child(val_el("c:dispEq", flag(tl.display_eq)))
        })
        .collect()
}

fn build_one_category_series(
    spec: &ChartSpec,
    theme: &Theme,
    s_idx: usize,
    s: &ChartSeries,
    is_line: bool,
) -> El {
    let color = series_color(spec, theme, s, s_idx);
    let lbl_clr = s
        .label_color
        .as_deref()
        .or(spec.data_labels.color.as_deref())
        .and_then(|c| theme.resolve_color(c));
    let dlbls = dlbls_el(
        s.show_values.unwrap_or(spec.data_labels.visible),
        spec.data_labels.show_percent,
        lbl_clr,
        s.format.as_deref().or(spec.data_labels.format.as_deref()),
        &s.label_points,
    );
    let col_idx = s_idx + 1;
    series_header(s_idx)
        .child(series_tx_ref(col_idx, &series_name(s, s_idx)))
        .child(category_series_sp_pr(color, is_line))
        .child(dlbls)
        .children(trendlines_els(s, color, theme))
        .child_opt(
            s.error_bars
                .as_ref()
                .map(|eb| error_bars_el(eb, s_idx, spec.series.len())),
        )
        .child(cat_ref_el(&spec.categories, s.values.len()))
        .child(num_ref_el("c:val", col_idx, &s.values))
}

fn custom_error_ref(tag: &'static str, col_idx: usize, values: &[f32]) -> El {
    let col = col_letter(col_idx);
    let pts = values
        .iter()
        .enumerate()
        .map(|(i, value)| point(i, value.to_string()));
    El::new(tag).child(
        El::new("c:numRef")
            .child(El::new("c:f").text(format!("Sheet1!${col}$2:${col}${}", values.len() + 1)))
            .child(
                El::new("c:numCache")
                    .child(El::new("c:formatCode").text("General"))
                    .child(val_el("c:ptCount", values.len()))
                    .children(pts),
            ),
    )
}

fn error_bars_el(eb: &presentlib_ir::ErrorBars, series_idx: usize, series_count: usize) -> El {
    let direction = if eb.both_directions { "both" } else { "plus" };
    let (kind, value) = match &eb.kind {
        ErrorBarKind::Fixed { value } => ("fixedVal", Some(*value)),
        ErrorBarKind::Percentage { value } => ("percentage", Some(*value)),
        ErrorBarKind::Custom { .. } => ("cust", None),
    };
    let mut el = El::new("c:errBars")
        .child(val_el("c:errDir", "y"))
        .child(val_el("c:errBarType", direction))
        .child(val_el("c:errValType", kind))
        .child(val_el("c:noEndCap", 0));
    if let ErrorBarKind::Custom { plus, minus } = &eb.kind {
        let custom_col = series_count + 1 + series_idx * 2;
        el = el
            .child(custom_error_ref("c:plus", custom_col, plus))
            .child(custom_error_ref("c:minus", custom_col + 1, minus));
    }
    if let Some(value) = value {
        el = el.child(val_el("c:val", value));
    }
    el
}

fn build_category_series(spec: &ChartSpec, theme: &Theme, is_line: bool) -> Vec<El> {
    spec.series
        .iter()
        .enumerate()
        .map(|(s_idx, s)| build_one_category_series(spec, theme, s_idx, s, is_line))
        .collect()
}

// ---------------------------------------------------------------------------
// Axes
// ---------------------------------------------------------------------------

fn find_axis(axes: &[ChartAxis], pos: AxisPos) -> Option<&ChartAxis> {
    axes.iter().find(|a| a.pos == pos)
}

fn is_deleted(axis: Option<&ChartAxis>) -> u8 {
    flag(axis.is_some_and(|a| !a.visible))
}

fn log_base_el(axis: Option<&ChartAxis>) -> Option<El> {
    axis.filter(|a| a.scale == AxisScale::Log)
        .map(|a| val_el("c:logBase", a.log_base.unwrap_or(10.0)))
}

fn axis_title_el(axis: Option<&ChartAxis>) -> Option<El> {
    let title = axis.and_then(|a| a.title.as_deref())?;
    let paragraph = El::new("a:p").child(
        El::new("a:r")
            .child(
                El::new("a:rPr")
                    .attr("lang", "en-US")
                    .attr("sz", AXIS_TITLE_FONT_SZ),
            )
            .child(El::new("a:t").text(title)),
    );
    Some(
        El::new("c:title")
            .child(rich_text_tx(paragraph))
            .child(val_el("c:overlay", 0)),
    )
}

/// The tail every axis shares: label position and crossing.
fn axis_tail(el: El, cross_ax: u32) -> El {
    el.child(val_el("c:tickLblPos", "nextTo"))
        .child(val_el("c:crossAx", cross_ax))
        .child(val_el("c:crosses", "autoZero"))
}

fn orientation() -> El {
    val_el("c:orientation", "minMax")
}

fn major_gridlines(axis: Option<&ChartAxis>) -> Option<El> {
    axis.is_none_or(|a| a.gridlines)
        .then(|| El::new("c:majorGridlines"))
}

fn axes_els(spec: &ChartSpec, horizontal_bars: bool) -> Vec<El> {
    let (cat_pos, val_pos) = if horizontal_bars {
        (AxisPos::Left, AxisPos::Bottom)
    } else {
        (AxisPos::Bottom, AxisPos::Left)
    };
    let cat_ax = find_axis(&spec.axes, cat_pos);
    let val_ax = find_axis(&spec.axes, val_pos);

    let val_scaling = El::new("c:scaling")
        .child_opt(log_base_el(val_ax))
        .child(orientation())
        .child_opt(val_ax.and_then(|a| a.max).map(|m| val_el("c:max", m)))
        .child_opt(val_ax.and_then(|a| a.min).map(|m| val_el("c:min", m)));

    let cat = El::new("c:catAx")
        .child(val_el("c:axId", CAT_AXIS_ID))
        .child(El::new("c:scaling").child(orientation()))
        .child(val_el("c:delete", is_deleted(cat_ax)))
        .child(val_el("c:axPos", axis_pos_code(cat_pos)))
        .child_opt(axis_title_el(cat_ax));
    let val = El::new("c:valAx")
        .child(val_el("c:axId", VAL_AXIS_ID))
        .child(val_scaling)
        .child(val_el("c:delete", is_deleted(val_ax)))
        .child(val_el("c:axPos", axis_pos_code(val_pos)))
        .child_opt(major_gridlines(val_ax))
        .child_opt(axis_title_el(val_ax));
    vec![axis_tail(cat, VAL_AXIS_ID), axis_tail(val, CAT_AXIS_ID)]
}

fn xy_axes_els(spec: &ChartSpec) -> Vec<El> {
    let x_ax = find_axis(&spec.axes, AxisPos::Bottom);
    let y_ax = find_axis(&spec.axes, AxisPos::Left);
    let x = El::new("c:valAx")
        .child(val_el("c:axId", CAT_AXIS_ID))
        .child(
            El::new("c:scaling")
                .child_opt(log_base_el(x_ax))
                .child(orientation()),
        )
        .child(val_el("c:delete", is_deleted(x_ax)))
        .child(val_el("c:axPos", "b"));
    let y = El::new("c:valAx")
        .child(val_el("c:axId", VAL_AXIS_ID))
        .child(
            El::new("c:scaling")
                .child_opt(log_base_el(y_ax))
                .child(orientation()),
        )
        .child(val_el("c:delete", is_deleted(y_ax)))
        .child(val_el("c:axPos", "l"))
        .child_opt(major_gridlines(y_ax));
    vec![axis_tail(x, VAL_AXIS_ID), axis_tail(y, CAT_AXIS_ID)]
}

// ---------------------------------------------------------------------------
// Plots
// ---------------------------------------------------------------------------

/// `<c:xChart>` plot element: leading children, series, trailing children, then axis ids.
fn plot_chart(tag: &'static str, leading: Vec<El>, series: Vec<El>, trailing: Vec<El>) -> El {
    plot_chart_axes(tag, leading, series, trailing, CAT_AXIS_ID, VAL_AXIS_ID)
}

fn plot_chart_axes(
    tag: &'static str,
    leading: Vec<El>,
    series: Vec<El>,
    trailing: Vec<El>,
    cat_id: u32,
    val_id: u32,
) -> El {
    El::new(tag)
        .children(leading)
        .children(series)
        .children(trailing)
        .children(axis_ids_pair(cat_id, val_id))
}

fn secondary_axes_els(spec: &ChartSpec) -> Vec<El> {
    let right_ax = find_axis(&spec.axes, AxisPos::Right);
    let val_scaling = El::new("c:scaling")
        .child_opt(log_base_el(right_ax))
        .child(orientation())
        .child_opt(right_ax.and_then(|a| a.max).map(|m| val_el("c:max", m)))
        .child_opt(right_ax.and_then(|a| a.min).map(|m| val_el("c:min", m)));

    let cat2 = El::new("c:catAx")
        .child(val_el("c:axId", CAT_AXIS_2_ID))
        .child(El::new("c:scaling").child(orientation()))
        .child(val_el("c:delete", 1))
        .child(val_el("c:axPos", "t"))
        .child(val_el("c:tickLblPos", "none"))
        .child(val_el("c:crossAx", VAL_AXIS_2_ID))
        .child(val_el("c:crosses", "max"));

    let mut val2 = El::new("c:valAx")
        .child(val_el("c:axId", VAL_AXIS_2_ID))
        .child(val_scaling)
        .child(val_el("c:delete", is_deleted(right_ax)))
        .child(val_el("c:axPos", "r"));
    if right_ax.is_some_and(|a| a.gridlines) {
        val2 = val2.child(El::new("c:majorGridlines"));
    }
    val2 = val2
        .child_opt(axis_title_el(right_ax))
        .child(val_el("c:tickLblPos", "nextTo"))
        .child(val_el("c:crossAx", CAT_AXIS_2_ID))
        .child(val_el("c:crosses", "max"));
    vec![cat2, val2]
}

fn effective_series_kind(spec: &ChartSpec, s: &ChartSeries) -> SeriesKind {
    if let Some(k) = s.kind {
        return k;
    }
    match spec.kind {
        ChartKind::Line => SeriesKind::Line,
        ChartKind::Area => SeriesKind::Area,
        ChartKind::Combo if s.secondary_axis => SeriesKind::Line,
        _ => SeriesKind::Column,
    }
}

/// Series kind × axis pairs in emission order; one chart element is built per non-empty pair.
const COMBO_BUCKETS: [(SeriesKind, bool); 6] = [
    (SeriesKind::Column, false),
    (SeriesKind::Area, false),
    (SeriesKind::Line, false),
    (SeriesKind::Column, true),
    (SeriesKind::Area, true),
    (SeriesKind::Line, true),
];

/// The chart element for the series of one kind on one axis group; `None` when it has none.
fn combo_bucket_chart(
    spec: &ChartSpec,
    theme: &Theme,
    kind: SeriesKind,
    secondary: bool,
) -> Option<El> {
    let is_line = kind == SeriesKind::Line;
    let bucket: Vec<El> = spec
        .series
        .iter()
        .enumerate()
        .filter(|(_, s)| effective_series_kind(spec, s) == kind && s.secondary_axis == secondary)
        .map(|(s_idx, s)| build_one_category_series(spec, theme, s_idx, s, is_line))
        .collect();
    if bucket.is_empty() {
        return None;
    }
    let (cat_id, val_id) = if secondary {
        (CAT_AXIS_2_ID, VAL_AXIS_2_ID)
    } else {
        (CAT_AXIS_ID, VAL_AXIS_ID)
    };
    let chart = match kind {
        SeriesKind::Column => plot_chart_axes(
            "c:barChart",
            vec![
                val_el("c:barDir", "col"),
                val_el("c:grouping", "clustered"),
                val_el("c:varyColors", 0),
            ],
            bucket,
            vec![val_el("c:gapWidth", spec.gap_width.min(MAX_GAP_WIDTH))],
            cat_id,
            val_id,
        ),
        SeriesKind::Area => plot_chart_axes(
            "c:areaChart",
            vec![val_el("c:grouping", "standard"), val_el("c:varyColors", 0)],
            bucket,
            Vec::new(),
            cat_id,
            val_id,
        ),
        SeriesKind::Line => plot_chart_axes(
            "c:lineChart",
            vec![val_el("c:grouping", "standard"), val_el("c:varyColors", 0)],
            bucket,
            Vec::new(),
            cat_id,
            val_id,
        ),
    };
    Some(chart)
}

fn build_combo_plot(spec: &ChartSpec, theme: &Theme) -> Vec<El> {
    let has_secondary = spec.series.iter().any(|s| s.secondary_axis);
    let mut charts: Vec<El> = COMBO_BUCKETS
        .iter()
        .filter_map(|&(kind, secondary)| combo_bucket_chart(spec, theme, kind, secondary))
        .collect();

    charts.extend(build_ref_lines_overlay(spec, theme));
    charts.extend(axes_els(spec, false));
    if has_secondary {
        charts.extend(secondary_axes_els(spec));
    }
    charts
}

fn is_horizontal_bar(kind: ChartKind) -> bool {
    matches!(
        kind,
        ChartKind::Bar | ChartKind::StackedBar | ChartKind::StackedBar100
    )
}

fn bar_grouping(kind: ChartKind) -> &'static str {
    match kind {
        ChartKind::StackedBar | ChartKind::StackedColumn => "stacked",
        ChartKind::StackedBar100 | ChartKind::StackedColumn100 => "percentStacked",
        _ => "clustered",
    }
}

fn build_bar_plot(spec: &ChartSpec, theme: &Theme) -> Vec<El> {
    let horizontal = is_horizontal_bar(spec.kind);
    let grouping = bar_grouping(spec.kind);
    let mut trailing = vec![val_el("c:gapWidth", spec.gap_width.min(MAX_GAP_WIDTH))];
    if grouping != "clustered" {
        trailing.push(val_el("c:overlap", 100));
    }
    let chart = plot_chart(
        "c:barChart",
        vec![
            val_el("c:barDir", if horizontal { "bar" } else { "col" }),
            val_el("c:grouping", grouping),
            val_el("c:varyColors", 0),
        ],
        build_category_series(spec, theme, false),
        trailing,
    );
    plot_with_overlay_and_axes(chart, spec, theme, axes_els(spec, horizontal))
}

fn build_line_plot(spec: &ChartSpec, theme: &Theme) -> Vec<El> {
    let chart = plot_chart(
        "c:lineChart",
        vec![val_el("c:grouping", "standard"), val_el("c:varyColors", 0)],
        build_category_series(spec, theme, true),
        Vec::new(),
    );
    plot_with_overlay_and_axes(chart, spec, theme, axes_els(spec, false))
}

fn build_area_plot(spec: &ChartSpec, theme: &Theme) -> Vec<El> {
    let grouping = if spec.kind == ChartKind::StackedArea {
        "stacked"
    } else {
        "standard"
    };
    let chart = plot_chart(
        "c:areaChart",
        vec![val_el("c:grouping", grouping), val_el("c:varyColors", 0)],
        build_category_series(spec, theme, false),
        Vec::new(),
    );
    plot_with_overlay_and_axes(chart, spec, theme, axes_els(spec, false))
}

fn data_table_el() -> El {
    El::new("c:dTable")
        .child(val_el("c:showHorzBorder", 1))
        .child(val_el("c:showVertBorder", 1))
        .child(val_el("c:showOutline", 1))
        .child(val_el("c:showKeys", 1))
}

/// The main plot, then the reference-line overlay (if any), then the axes.
fn plot_with_overlay_and_axes(
    chart: El,
    spec: &ChartSpec,
    theme: &Theme,
    axes: Vec<El>,
) -> Vec<El> {
    let mut out = vec![chart];
    out.extend(build_ref_lines_overlay(spec, theme));
    if spec.data_table
        && matches!(
            spec.kind,
            ChartKind::Bar
                | ChartKind::Column
                | ChartKind::StackedBar
                | ChartKind::StackedColumn
                | ChartKind::StackedBar100
                | ChartKind::StackedColumn100
                | ChartKind::Line
                | ChartKind::Area
                | ChartKind::StackedArea
        )
    {
        out.push(data_table_el());
    }
    out.extend(axes);
    out
}

fn ref_line_series(spec: &ChartSpec, theme: &Theme, r_idx: usize, n_cats: usize) -> El {
    let rl = &spec.ref_lines[r_idx];
    let idx = spec.series.len() + r_idx;
    let color = rl
        .color
        .as_deref()
        .and_then(|c| theme.resolve_color(c))
        .unwrap_or(Color::DEFAULT_MUTED);
    let cat_pts = (0..n_cats).map(|i| {
        let label = spec
            .categories
            .get(i)
            .cloned()
            .unwrap_or_else(|| format!("Item {}", i + 1));
        point(i, label)
    });
    let val_pts = (0..n_cats).map(|i| point(i, rl.value.to_string()));
    let line = El::new("a:ln")
        .attr("w", REF_LINE_EMU)
        .child(solid_fill(color))
        .child_opt(rl.dashed.then(|| val_el("a:prstDash", "dash")));
    series_header(idx)
        .child(
            El::new("c:tx").child(El::new("c:v").text(rl.label.as_deref().unwrap_or("Reference"))),
        )
        .child(El::new("c:spPr").child(line))
        .child(El::new("c:marker").child(val_el("c:symbol", "none")))
        .child(
            El::new("c:cat").child(
                El::new("c:strLit")
                    .child(val_el("c:ptCount", n_cats))
                    .children(cat_pts),
            ),
        )
        .child(
            El::new("c:val").child(
                El::new("c:numLit")
                    .child(El::new("c:formatCode").text("General"))
                    .child(val_el("c:ptCount", n_cats))
                    .children(val_pts),
            ),
        )
}

fn build_ref_lines_overlay(spec: &ChartSpec, theme: &Theme) -> Option<El> {
    if spec.ref_lines.is_empty() {
        return None;
    }
    let n_cats = spec.categories.len().max(
        spec.series
            .iter()
            .map(|s| s.values.len())
            .max()
            .unwrap_or(1),
    );
    let series = (0..spec.ref_lines.len())
        .map(|r_idx| ref_line_series(spec, theme, r_idx, n_cats))
        .collect();
    Some(plot_chart(
        "c:lineChart",
        vec![val_el("c:grouping", "standard"), val_el("c:varyColors", 0)],
        series,
        Vec::new(),
    ))
}

fn build_radar_plot(spec: &ChartSpec, theme: &Theme) -> Vec<El> {
    let chart = plot_chart(
        "c:radarChart",
        vec![val_el("c:radarStyle", "marker"), val_el("c:varyColors", 0)],
        build_category_series(spec, theme, true),
        Vec::new(),
    );
    let mut out = vec![chart];
    out.extend(axes_els(spec, false));
    out
}

/// One palette-coloured `c:dPt` per slice.
fn radial_data_points(spec: &ChartSpec, theme: &Theme, count: usize) -> Vec<El> {
    (0..count)
        .map(|i| {
            let color = resolve_palette(theme, spec.colors.get(i).map(|c| c.as_str()), i);
            El::new("c:dPt").child(val_el("c:idx", i)).child(
                El::new("c:spPr")
                    .child(solid_fill(color))
                    .child(no_fill_line()),
            )
        })
        .collect()
}

fn radial_data_labels(spec: &ChartSpec, theme: &Theme, series: Option<&ChartSeries>) -> El {
    let label_color = series
        .and_then(|sr| sr.label_color.as_deref())
        .or(spec.data_labels.color.as_deref())
        .and_then(|c| theme.resolve_color(c))
        .or(Some(Color::WHITE));
    dlbls_el(
        series
            .and_then(|sr| sr.show_values)
            .unwrap_or(spec.data_labels.visible),
        spec.data_labels.show_percent,
        label_color,
        spec.data_labels.format.as_deref(),
        series.map(|sr| sr.label_points.as_slice()).unwrap_or(&[]),
    )
}

/// Chart tag and the elements that follow the series (start angle, doughnut hole).
fn radial_tail(spec: &ChartSpec) -> (&'static str, Vec<El>) {
    let first_slice = val_el("c:firstSliceAng", spec.first_angle % 360);
    if spec.kind == ChartKind::Doughnut {
        (
            "c:doughnutChart",
            vec![
                first_slice,
                val_el("c:holeSize", spec.hole_pct.clamp(10, 90)),
            ],
        )
    } else {
        ("c:pieChart", vec![first_slice])
    }
}

fn build_radial_plot(spec: &ChartSpec, theme: &Theme) -> Vec<El> {
    let series = spec.series.first();
    let values: &[f32] = series.map(|sr| sr.values.as_slice()).unwrap_or(&[]);
    let ser = series_header(0)
        .children(radial_data_points(spec, theme, values.len()))
        .child(radial_data_labels(spec, theme, series))
        .child(cat_ref_el(&spec.categories, values.len()))
        .child(num_ref_el("c:val", 1, values));
    let (tag, trailing) = radial_tail(spec);
    vec![
        El::new(tag)
            .child(val_el("c:varyColors", 1))
            .child(ser)
            .children(trailing),
    ]
}

fn xy_series_x(s: &ChartSeries) -> Vec<f32> {
    if !s.x_values.is_empty() {
        s.x_values.clone()
    } else {
        (1..=s.values.len()).map(|i| i as f32).collect()
    }
}

fn build_scatter_plot(spec: &ChartSpec, theme: &Theme) -> Vec<El> {
    let series = spec
        .series
        .iter()
        .enumerate()
        .map(|(s_idx, s)| {
            let color = series_color(spec, theme, s, s_idx);
            let base_col = s_idx * 2;
            let marker = El::new("c:marker")
                .child(val_el("c:symbol", "circle"))
                .child(val_el("c:size", SCATTER_MARKER_SIZE))
                .child(
                    El::new("c:spPr")
                        .child(solid_fill(color))
                        .child(no_fill_line()),
                );
            series_header(s_idx)
                .child(series_tx_ref(base_col + 1, &series_name(s, s_idx)))
                .child(El::new("c:spPr").child(no_fill_line()))
                .child(marker)
                .child(num_ref_el("c:xVal", base_col, &xy_series_x(s)))
                .child(num_ref_el("c:yVal", base_col + 1, &s.values))
        })
        .collect();
    let chart = plot_chart(
        "c:scatterChart",
        vec![
            val_el("c:scatterStyle", "lineMarker"),
            val_el("c:varyColors", 0),
        ],
        series,
        Vec::new(),
    );
    let mut out = vec![chart];
    out.extend(xy_axes_els(spec));
    out
}

fn build_bubble_plot(spec: &ChartSpec, theme: &Theme) -> Vec<El> {
    let series = spec
        .series
        .iter()
        .enumerate()
        .map(|(s_idx, s)| {
            let color = series_color(spec, theme, s, s_idx);
            let sizes: Vec<f32> = if !s.sizes.is_empty() {
                s.sizes.clone()
            } else {
                vec![DEFAULT_BUBBLE_SIZE; s.values.len()]
            };
            let base_col = s_idx * 3;
            let sp_pr = El::new("c:spPr")
                .child(
                    El::new("a:solidFill")
                        .child(srgb(color).child(val_el("a:alpha", BUBBLE_ALPHA))),
                )
                .child(
                    El::new("a:ln")
                        .attr("w", BUBBLE_OUTLINE_EMU)
                        .child(solid_fill(color)),
                );
            series_header(s_idx)
                .child(series_tx_ref(base_col + 1, &series_name(s, s_idx)))
                .child(sp_pr)
                .child(num_ref_el("c:xVal", base_col, &xy_series_x(s)))
                .child(num_ref_el("c:yVal", base_col + 1, &s.values))
                .child(num_ref_el("c:bubbleSize", base_col + 2, &sizes))
        })
        .collect();
    let chart = plot_chart(
        "c:bubbleChart",
        vec![val_el("c:varyColors", 0)],
        series,
        vec![val_el("c:bubbleScale", 100)],
    );
    let mut out = vec![chart];
    out.extend(xy_axes_els(spec));
    out
}
