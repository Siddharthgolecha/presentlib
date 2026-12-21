//! Combo charts: series of different kinds and axis groups in one plot area.

use crate::effective_series_kind;
use presentlib_ir::{ChartSpec, SeriesKind, Theme};
use presentlib_xml::El;

use super::axes::{axes_els, secondary_axes_els};
use super::elements::{CAT_AXIS_2_ID, VAL_AXIS_2_ID, val_el};
use super::plots::{AxisIds, build_ref_lines_overlay, plot_chart_axes};
use super::series::build_one_category_series;

/// Series kind × axis pairs in emission order; one chart element is built per non-empty pair.
pub(super) const COMBO_BUCKETS: [(SeriesKind, bool); 6] = [
    (SeriesKind::Column, false),
    (SeriesKind::Area, false),
    (SeriesKind::Line, false),
    (SeriesKind::Column, true),
    (SeriesKind::Area, true),
    (SeriesKind::Line, true),
];

/// The chart element for the series of one kind on one axis group; `None` when it has none.
pub(super) fn combo_bucket_chart(
    spec: &ChartSpec,
    theme: &Theme,
    kind: SeriesKind,
    secondary: bool,
    layouts: &super::TrendlineLayouts,
) -> Option<El> {
    let bucket: Vec<El> = spec
        .series
        .iter()
        .enumerate()
        .filter(|(_, s)| effective_series_kind(spec, s) == kind && s.secondary_axis == secondary)
        .map(|(s_idx, s)| build_one_category_series(spec, theme, s_idx, s, kind, layouts))
        .collect();
    if bucket.is_empty() {
        return None;
    }
    let axes = if secondary {
        AxisIds {
            cat: CAT_AXIS_2_ID,
            val: VAL_AXIS_2_ID,
        }
    } else {
        AxisIds::PRIMARY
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
            vec![val_el(
                "c:gapWidth",
                spec.gap_width.min(crate::MAX_GAP_WIDTH),
            )],
            axes,
        ),
        SeriesKind::Area => plot_chart_axes(
            "c:areaChart",
            vec![val_el("c:grouping", "standard"), val_el("c:varyColors", 0)],
            bucket,
            Vec::new(),
            axes,
        ),
        SeriesKind::Line => plot_chart_axes(
            "c:lineChart",
            vec![val_el("c:grouping", "standard"), val_el("c:varyColors", 0)],
            bucket,
            Vec::new(),
            axes,
        ),
    };
    Some(chart)
}

pub(super) fn build_combo_plot(
    spec: &ChartSpec,
    theme: &Theme,
    layouts: &super::TrendlineLayouts,
) -> Vec<El> {
    let has_secondary = spec.series.iter().any(|s| s.secondary_axis);
    let mut charts: Vec<El> = COMBO_BUCKETS
        .iter()
        .filter_map(|&(kind, secondary)| combo_bucket_chart(spec, theme, kind, secondary, layouts))
        .collect();

    charts.extend(build_ref_lines_overlay(spec, theme));
    charts.extend(axes_els(spec, theme));
    if has_secondary {
        charts.extend(secondary_axes_els(spec, theme));
    }
    charts
}
