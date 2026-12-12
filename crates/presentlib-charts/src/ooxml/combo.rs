//! Combo charts: series of different kinds and axis groups in one plot area.

use presentlib_ir::{ChartKind, ChartSeries, ChartSpec, SeriesKind, Theme};
use presentlib_xml::El;

use super::axes::{axes_els, secondary_axes_els};
use super::elements::{
    CAT_AXIS_2_ID, CAT_AXIS_ID, MAX_GAP_WIDTH, VAL_AXIS_2_ID, VAL_AXIS_ID, val_el,
};
use super::plots::{build_ref_lines_overlay, plot_chart_axes};
use super::series::build_one_category_series;

pub(super) fn is_combo_chart(spec: &ChartSpec) -> bool {
    matches!(
        spec.kind,
        ChartKind::Combo | ChartKind::Column | ChartKind::Line | ChartKind::Area
    ) && (spec.kind == ChartKind::Combo
        || spec
            .series
            .iter()
            .any(|s| s.kind.is_some() || s.secondary_axis))
}

pub(super) fn effective_series_kind(spec: &ChartSpec, s: &ChartSeries) -> SeriesKind {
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

pub(super) fn build_combo_plot(spec: &ChartSpec, theme: &Theme) -> Vec<El> {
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
