//! Category-series XML: data labels, cell references, trendlines and per-series styling.

use presentlib_ir::{ChartSeries, ChartSpec, Color, ErrorBarKind, ErrorBars, Theme, TrendlineKind};
use presentlib_xml::El;

use super::elements::{flag, no_fill_line, point, series_header, solid_fill, val_el};
use crate::xlsx::{col_letter, custom_error_column};
use crate::{category_label, series_color, series_name};

/// Line widths in EMU.
const SERIES_LINE_EMU: u32 = 25_400;
const TRENDLINE_EMU: u32 = 19_050;
/// Data-label font size in 1/100 pt.
const DATA_LABEL_FONT_SZ: u32 = 1050;

/// Which of the `<c:show*>` data-label flags are switched on.
#[derive(Clone, Copy)]
pub(super) struct ShowFlags {
    pub(super) value: bool,
    pub(super) percent: bool,
}

impl ShowFlags {
    const NONE: Self = Self {
        value: false,
        percent: false,
    };

    /// The `<c:show*>` flag group that ends every data-label block.
    fn elements(self) -> [El; 5] {
        [
            val_el("c:showLegendKey", 0),
            val_el("c:showVal", flag(self.value)),
            val_el("c:showCatName", 0),
            val_el("c:showSerName", 0),
            val_el("c:showPercent", flag(self.percent)),
        ]
    }
}

pub(super) fn dlbls_el(
    show: ShowFlags,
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
            let [legend_key, _, cat, ser, pct] = ShowFlags {
                value: true,
                ..show
            }
            .elements();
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
            .children(ShowFlags::NONE.elements());
    }
    El::new("c:dLbls")
        .child_opt(num_fmt)
        .child_opt(tx_pr)
        .children(show.elements())
}

pub(super) fn cat_ref_el(categories: &[String], count: usize) -> El {
    let n = categories.len().max(count);
    let pts = (0..n).map(|i| point(i, category_label(categories, i)));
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

pub(super) fn num_ref_el(tag: &'static str, col_idx: usize, values: &[f32]) -> El {
    let col = col_letter(col_idx);
    let pts = values
        .iter()
        .enumerate()
        .filter(|(_, v)| v.is_finite())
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

pub(super) fn series_tx_ref(col_idx: usize, name: &str) -> El {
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

pub(super) fn category_series_sp_pr(color: Color, is_line: bool) -> El {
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

/// The `c:trendlineType` value of a trendline kind.
fn trendline_type_name(kind: TrendlineKind) -> &'static str {
    match kind {
        TrendlineKind::Linear => "linear",
        TrendlineKind::Exponential => "exp",
        TrendlineKind::Logarithmic => "log",
        TrendlineKind::Polynomial(_) => "poly",
        TrendlineKind::Power => "power",
        TrendlineKind::MovingAverage(_) => "movingAvg",
    }
}

/// The `<c:order>` (polynomial) or `<c:period>` (moving average) element a trendline kind needs.
fn trendline_parameter_el(kind: TrendlineKind) -> Option<El> {
    match kind {
        TrendlineKind::Polynomial(ord) => Some(val_el("c:order", ord.clamp(2, 6))),
        TrendlineKind::MovingAverage(p) => Some(val_el("c:period", p.max(2))),
        _ => None,
    }
}

pub(super) fn trendlines_els(s: &ChartSeries, series_clr: Color, theme: &Theme) -> Vec<El> {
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
            El::new("c:trendline")
                .child_opt(tl.label.as_deref().map(|lbl| El::new("c:name").text(lbl)))
                .child(El::new("c:spPr").child(line))
                .child(val_el("c:trendlineType", trendline_type_name(tl.kind)))
                .child_opt(trendline_parameter_el(tl.kind))
                .child(val_el("c:dispRSqr", flag(tl.display_r2)))
                .child(val_el("c:dispEq", flag(tl.display_eq)))
        })
        .collect()
}

pub(super) fn build_one_category_series(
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
        ShowFlags {
            value: s.show_values.unwrap_or(spec.data_labels.visible),
            percent: spec.data_labels.show_percent,
        },
        lbl_clr,
        s.format.as_deref().or(spec.data_labels.format.as_deref()),
        &s.label_points,
    );
    let marker_el = is_line.then(|| {
        let sym = s
            .marker
            .unwrap_or(presentlib_ir::MarkerStyle::Circle)
            .ooxml_val();
        let mut m = El::new("c:marker").child(val_el("c:symbol", sym));
        if sym != "none" {
            m = m.child(val_el("c:size", 5)).child(
                El::new("c:spPr")
                    .child(solid_fill(color))
                    .child(no_fill_line()),
            );
        }
        m
    });
    let col_idx = s_idx + 1;
    series_header(s_idx)
        .child(series_tx_ref(col_idx, &series_name(s, s_idx)))
        .child(category_series_sp_pr(color, is_line))
        .child_opt(marker_el)
        .child(dlbls)
        .children(trendlines_els(s, color, theme))
        .child_opt(
            s.error_bars
                .as_ref()
                .map(|bars| error_bars_el(bars, s_idx, spec.series.len())),
        )
        .child(cat_ref_el(&spec.categories, s.values.len()))
        .child(num_ref_el("c:val", col_idx, &s.values))
}

fn error_bars_el(eb: &ErrorBars, series_idx: usize, series_count: usize) -> El {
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
        let custom_col = custom_error_column(series_count, series_idx);
        el = el
            .child(num_ref_el("c:plus", custom_col, plus))
            .child(num_ref_el("c:minus", custom_col + 1, minus));
    }
    if let Some(value) = value {
        el = el.child(val_el("c:val", value));
    }
    el
}

pub(super) fn build_category_series(spec: &ChartSpec, theme: &Theme, is_line: bool) -> Vec<El> {
    spec.series
        .iter()
        .enumerate()
        .map(|(s_idx, s)| build_one_category_series(spec, theme, s_idx, s, is_line))
        .collect()
}
