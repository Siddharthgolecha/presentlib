//! Plot elements for the single-kind chart types (bar, line, area, radar, pie, scatter, bubble)
//! and the reference-line overlay.

use presentlib_ir::{AxisPos, ChartKind, ChartSeries, ChartSpec, Color, SeriesKind, Theme};
use presentlib_xml::El;

use crate::axis::{is_horizontal_bar, xy_point_x};

use super::axes::{axes_els, xy_axes_els};
use super::elements::{
    CAT_AXIS_ID, VAL_AXIS_ID, no_fill_line, point, rich_text_tx, series_header, solid_fill, srgb,
    val_el,
};
use super::series::{
    ShowFlags, build_category_series, build_data_labels, cat_ref_el, dlbls_el, num_ref_el,
    series_tx_ref, trendlines_els,
};
use crate::{DEFAULT_BUBBLE_SIZE, category_label, resolve_palette, series_color, series_name};

const REF_LINE_EMU: u32 = 19_050;
const BUBBLE_OUTLINE_EMU: u32 = 9_525;
/// Bubble fill opacity (75%) in 1/1000 %.
const BUBBLE_ALPHA: u32 = 75_000;
/// Marker size (pt) for scatter series.
const SCATTER_MARKER_SIZE: u32 = 7;

pub(super) fn axis_ids_pair(cat_id: u32, val_id: u32) -> [El; 2] {
    [val_el("c:axId", cat_id), val_el("c:axId", val_id)]
}

/// The category and value axis ids a plot element is bound to.
#[derive(Clone, Copy)]
pub(super) struct AxisIds {
    pub(super) cat: u32,
    pub(super) val: u32,
}

impl AxisIds {
    /// The primary axis pair.
    pub(super) const PRIMARY: Self = Self {
        cat: CAT_AXIS_ID,
        val: VAL_AXIS_ID,
    };
}

/// `<c:xChart>` plot element: leading children, series, trailing children, then axis ids.
pub(super) fn plot_chart(
    tag: &'static str,
    leading: Vec<El>,
    series: Vec<El>,
    trailing: Vec<El>,
) -> El {
    plot_chart_axes(tag, leading, series, trailing, AxisIds::PRIMARY)
}

pub(super) fn plot_chart_axes(
    tag: &'static str,
    leading: Vec<El>,
    series: Vec<El>,
    trailing: Vec<El>,
    axes: AxisIds,
) -> El {
    El::new(tag)
        .children(leading)
        .children(series)
        .children(trailing)
        .children(axis_ids_pair(axes.cat, axes.val))
}

pub(super) fn bar_grouping(kind: ChartKind) -> &'static str {
    match kind {
        ChartKind::StackedBar | ChartKind::StackedColumn => "stacked",
        ChartKind::StackedBar100 | ChartKind::StackedColumn100 => "percentStacked",
        _ => "clustered",
    }
}

pub(super) fn build_bar_plot(
    spec: &ChartSpec,
    theme: &Theme,
    layouts: &super::TrendlineLayouts,
) -> Vec<El> {
    let horizontal = is_horizontal_bar(spec.kind);
    let grouping = bar_grouping(spec.kind);
    let mut trailing = vec![val_el(
        "c:gapWidth",
        spec.gap_width.min(crate::MAX_GAP_WIDTH),
    )];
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
        build_category_series(spec, theme, SeriesKind::Column, layouts),
        trailing,
    );
    plot_with_overlay_and_axes(chart, spec, theme, axes_els(spec, theme))
}

pub(super) fn build_line_plot(
    spec: &ChartSpec,
    theme: &Theme,
    layouts: &super::TrendlineLayouts,
) -> Vec<El> {
    let chart = plot_chart(
        "c:lineChart",
        vec![val_el("c:grouping", "standard"), val_el("c:varyColors", 0)],
        build_category_series(spec, theme, SeriesKind::Line, layouts),
        Vec::new(),
    );
    plot_with_overlay_and_axes(chart, spec, theme, axes_els(spec, theme))
}

pub(super) fn build_area_plot(
    spec: &ChartSpec,
    theme: &Theme,
    layouts: &super::TrendlineLayouts,
) -> Vec<El> {
    let grouping = if spec.kind == ChartKind::StackedArea {
        "stacked"
    } else {
        "standard"
    };
    let chart = plot_chart(
        "c:areaChart",
        vec![val_el("c:grouping", grouping), val_el("c:varyColors", 0)],
        build_category_series(spec, theme, SeriesKind::Area, layouts),
        Vec::new(),
    );
    plot_with_overlay_and_axes(chart, spec, theme, axes_els(spec, theme))
}

fn data_table_el() -> El {
    El::new("c:dTable")
        .child(val_el("c:showHorzBorder", 1))
        .child(val_el("c:showVertBorder", 1))
        .child(val_el("c:showOutline", 1))
        .child(val_el("c:showKeys", 1))
}

/// The main plot and optional overlays, followed by axes and the optional data table.
pub(super) fn plot_with_overlay_and_axes(
    chart: El,
    spec: &ChartSpec,
    theme: &Theme,
    axes: Vec<El>,
) -> Vec<El> {
    let mut out = vec![chart];
    out.extend(build_ref_lines_overlay(spec, theme));
    out.extend(axes);
    out.extend(spec.data_table.then(data_table_el));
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
    let cat_pts = (0..n_cats).map(|i| point(i, category_label(&spec.categories, i)));
    let val_pts = [0, n_cats - 1]
        .into_iter()
        .take(n_cats.min(2))
        .map(|i| point(i, rl.value.to_string()));
    let line = El::new("a:ln")
        .attr("w", REF_LINE_EMU)
        .child(solid_fill(color))
        .child_opt(rl.dashed.then(|| val_el("a:prstDash", "dash")));
    let label = rl.label.as_deref().map(|label| {
        let endpoint = if spec.rtl { 0 } else { n_cats - 1 };
        let paragraph = El::new("a:p").child(
            El::new("a:r")
                .child(super::elements::label_run(
                    "a:rPr",
                    crate::font_sz(rl.label_size()),
                    color,
                    theme,
                ))
                .child(El::new("a:t").text(label)),
        );
        El::new("c:dLbls")
            .child(
                El::new("c:dLbl")
                    .child(val_el("c:idx", endpoint))
                    .child(rich_text_tx(paragraph))
                    .child(val_el("c:dLblPos", "t"))
                    .children(ShowFlags::NONE.elements()),
            )
            .children(ShowFlags::NONE.elements())
    });
    series_header(idx)
        .child(
            El::new("c:tx").child(El::new("c:v").text(rl.label.as_deref().unwrap_or("Reference"))),
        )
        .child(El::new("c:spPr").child(line))
        .child(El::new("c:marker").child(val_el("c:symbol", "none")))
        .child_opt(label)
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
        .child(val_el("c:smooth", 0))
        .child(
            El::new("c:extLst").child(
                El::new("c:ext")
                    .attr("uri", presentlib_ir::chart::REFERENCE_LINE_EXT_URI)
                    .child(
                        El::new("pl:referenceLine")
                            .attr("xmlns:pl", "https://presentlib.com/ooxml"),
                    ),
            ),
        )
}

pub(super) fn reference_series_indices(spec: &ChartSpec) -> impl Iterator<Item = usize> {
    let has_overlay = crate::axis::category_reference_kind(spec.kind)
        && !crate::axis::category_reference_drawing(spec);
    spec.ref_lines
        .iter()
        .enumerate()
        .filter_map(move |(index, reference)| {
            (has_overlay && reference.axis == AxisPos::Left && reference.value.is_finite())
                .then_some(index)
        })
}

pub(super) fn build_ref_lines_overlay(spec: &ChartSpec, theme: &Theme) -> Option<El> {
    let n_cats = spec
        .categories
        .len()
        .max(
            spec.series
                .iter()
                .map(|s| s.values.len())
                .max()
                .unwrap_or(1),
        )
        .max(1);
    let series: Vec<_> = reference_series_indices(spec)
        .map(|idx| ref_line_series(spec, theme, idx, n_cats))
        .collect();
    if series.is_empty() {
        return None;
    }
    Some(plot_chart(
        "c:lineChart",
        vec![val_el("c:grouping", "standard"), val_el("c:varyColors", 0)],
        series,
        Vec::new(),
    ))
}

pub(super) fn build_radar_plot(
    spec: &ChartSpec,
    theme: &Theme,
    layouts: &super::TrendlineLayouts,
) -> Vec<El> {
    let chart = plot_chart(
        "c:radarChart",
        vec![val_el("c:radarStyle", "filled"), val_el("c:varyColors", 0)],
        build_category_series(spec, theme, SeriesKind::Line, layouts),
        Vec::new(),
    );
    let mut out = vec![chart];
    out.extend(axes_els(spec, theme));
    out
}

/// One palette-coloured `c:dPt` per slice.
pub(super) fn radial_data_points(spec: &ChartSpec, theme: &Theme, count: usize) -> Vec<El> {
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

pub(super) fn radial_data_labels(
    spec: &ChartSpec,
    theme: &Theme,
    series: Option<&ChartSeries>,
) -> El {
    let color = series
        .and_then(|sr| sr.label_color.as_deref())
        .or(spec.data_labels.color.as_deref())
        .and_then(|c| theme.resolve_color(c));
    let show = ShowFlags {
        value: series
            .and_then(|sr| sr.show_values)
            .unwrap_or(spec.data_labels.visible),
        percent: spec.data_labels.show_percent,
    };
    let format = series
        .and_then(|sr| sr.format.as_deref())
        .or(spec.data_labels.format.as_deref());
    let selected = series.map(|sr| sr.label_points.as_slice()).unwrap_or(&[]);
    if color.is_some() || (!show.value && !show.percent && selected.is_empty()) {
        return dlbls_el(
            (crate::font_sz(spec.typography.label_size()), theme),
            show,
            color,
            format,
            selected,
            None,
            None,
        );
    }
    let points = series
        .into_iter()
        .flat_map(|series| series.values.iter().copied().enumerate())
        .filter(|(_, value)| value.is_finite() && *value > 0.0)
        .filter(|(index, _)| selected.is_empty() || selected.contains(index))
        .map(|(index, _)| {
            let fill = resolve_palette(theme, spec.colors.get(index).map(String::as_str), index);
            let flags = ShowFlags {
                value: show.value || !selected.is_empty(),
                ..show
            };
            (index, flags, Some(crate::contrasting_text(fill)), None)
        });
    build_data_labels(
        (crate::font_sz(spec.typography.label_size()), theme),
        if selected.is_empty() {
            show
        } else {
            ShowFlags {
                value: false,
                percent: false,
            }
        },
        None,
        format,
        None,
        points,
    )
}

/// Chart tag and the elements that follow the series (start angle, doughnut hole).
pub(super) fn radial_tail(spec: &ChartSpec) -> (&'static str, Vec<El>) {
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

pub(super) fn build_radial_plot(spec: &ChartSpec, theme: &Theme) -> Vec<El> {
    let series = spec.series.first();
    let values: &[f64] = series.map(|sr| sr.values.as_slice()).unwrap_or(&[]);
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

fn xy_series_x(series: &ChartSeries) -> Vec<f64> {
    (0..series.values.len())
        .map(|index| xy_point_x(series, index))
        .collect()
}

pub(super) fn build_scatter_plot(
    spec: &ChartSpec,
    theme: &Theme,
    layouts: &super::TrendlineLayouts,
) -> Vec<El> {
    let series = spec
        .series
        .iter()
        .enumerate()
        .map(|(s_idx, s)| {
            let color = series_color(spec, theme, s, s_idx);
            let base_col = s_idx * 2;
            let symbol = s
                .marker
                .unwrap_or(presentlib_ir::MarkerStyle::Circle)
                .ooxml_val();
            let mut marker = El::new("c:marker").child(val_el("c:symbol", symbol));
            if symbol != "none" {
                marker = marker.child(val_el("c:size", SCATTER_MARKER_SIZE)).child(
                    El::new("c:spPr")
                        .child(solid_fill(color))
                        .child(no_fill_line()),
                );
            }
            series_header(s_idx)
                .child(series_tx_ref(base_col + 1, &series_name(s, s_idx)))
                .child(El::new("c:spPr").child(if s.scatter_connects_points() {
                    El::new("a:ln").child(solid_fill(color))
                } else {
                    no_fill_line()
                }))
                .child(marker)
                .child_opt(
                    (s.show_values.unwrap_or(spec.data_labels.visible)
                        || !s.label_points.is_empty())
                    .then(|| {
                        dlbls_el(
                            (crate::font_sz(spec.typography.label_size()), theme),
                            ShowFlags {
                                value: s.show_values.unwrap_or(spec.data_labels.visible),
                                percent: false,
                            },
                            s.label_color
                                .as_deref()
                                .or(spec.data_labels.color.as_deref())
                                .and_then(|c| theme.resolve_color(c)),
                            s.format.as_deref().or(spec.data_labels.format.as_deref()),
                            &s.label_points,
                            Some(
                                s.point_label_position(spec)
                                    .unwrap_or(presentlib_ir::LineLabelPosition::Above),
                            ),
                            None,
                        )
                    }),
                )
                .children(trendlines_els(s, color, theme, layouts.get(s_idx)))
                .children(
                    [(true, "x", &s.x_error_bars), (false, "y", &s.error_bars)]
                        .into_iter()
                        .filter_map(|(horizontal, axis, bars)| {
                            let bars = bars.as_ref()?;
                            Some(super::series::error_bars_el(
                                bars,
                                Some(axis),
                                crate::xlsx::scatter_error_column(
                                    spec.series.len(),
                                    s_idx,
                                    horizontal,
                                ),
                                bars.color
                                    .as_deref()
                                    .and_then(|value| theme.resolve_color(value)),
                            ))
                        }),
                )
                .child(num_ref_el("c:xVal", base_col, &xy_series_x(s)))
                .child(num_ref_el("c:yVal", base_col + 1, &s.values))
                .child(val_el("c:smooth", u8::from(s.smooth)))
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
    out.extend(xy_axes_els(spec, theme));
    out
}

pub(super) fn build_bubble_plot(
    spec: &ChartSpec,
    theme: &Theme,
    layouts: &super::TrendlineLayouts,
) -> Vec<El> {
    let series = spec
        .series
        .iter()
        .enumerate()
        .map(|(s_idx, s)| {
            let color = series_color(spec, theme, s, s_idx);
            let sizes: Vec<f64> = if !s.sizes.is_empty() {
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
                .child_opt(
                    (s.show_values.unwrap_or(spec.data_labels.visible)
                        || !s.label_points.is_empty())
                    .then(|| {
                        dlbls_el(
                            (crate::font_sz(spec.typography.label_size()), theme),
                            ShowFlags {
                                value: s.show_values.unwrap_or(spec.data_labels.visible),
                                percent: false,
                            },
                            crate::svg::common::series_label_color(spec, s, theme),
                            s.format.as_deref().or(spec.data_labels.format.as_deref()),
                            &s.label_points,
                            s.point_label_position(spec),
                            None,
                        )
                    }),
                )
                .children(trendlines_els(s, color, theme, layouts.get(s_idx)))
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
    out.extend(xy_axes_els(spec, theme));
    out
}
