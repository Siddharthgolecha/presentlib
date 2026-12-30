//! Category-series XML: data labels, cell references, trendlines and per-series styling.

use presentlib_ir::{
    ChartSeries, ChartSpec, Color, ErrorBarKind, ErrorBars, SeriesKind, Theme, TrendlineKind,
};
use presentlib_xml::El;

use super::elements::{
    chart_text_properties, flag, no_fill_line, point, series_header, solid_fill, srgb, val_el,
};
use crate::xlsx::{col_letter, custom_error_column};
use crate::{category_label, series_color, series_name};

/// Line widths in EMU.
const SERIES_LINE_EMU: u32 = 25_400;
const TRENDLINE_EMU: u32 = 19_050;

/// Which of the `<c:show*>` data-label flags are switched on.
#[derive(Clone, Copy)]
pub(super) struct ShowFlags {
    pub(super) value: bool,
    pub(super) percent: bool,
}

impl ShowFlags {
    pub(super) const NONE: Self = Self {
        value: false,
        percent: false,
    };

    /// The `<c:show*>` flag group that ends every data-label block.
    pub(super) fn elements(self) -> [El; 5] {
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
    text_style: (u32, &Theme),
    show: ShowFlags,
    color: Option<Color>,
    fmt: Option<&str>,
    label_points: &[usize],
    position: Option<presentlib_ir::LineLabelPosition>,
    column: Option<(&[f64], bool)>,
) -> El {
    let point_position = |index: usize| {
        column
            .and_then(|(values, has_errors)| values.get(index).map(|value| (*value, has_errors)))
            .is_some_and(|(value, has_errors)| (has_errors || value < 0.0) && value.is_finite())
            .then_some("inBase")
    };
    let selected = label_points.iter().map(|&index| {
        (
            index,
            ShowFlags {
                value: true,
                ..show
            },
            color,
            point_position(index),
        )
    });
    let position_overrides = column
        .into_iter()
        .flat_map(|(values, _)| 0..values.len())
        .filter(|&index| {
            label_points.is_empty()
                && (show.value || show.percent)
                && point_position(index).is_some()
        })
        .map(|index| (index, show, color, point_position(index)));
    build_data_labels(
        text_style,
        if label_points.is_empty() {
            show
        } else {
            ShowFlags::NONE
        },
        color,
        fmt,
        position,
        selected.chain(position_overrides),
    )
}

fn data_label_text(color: Option<Color>, (size, theme): (u32, &Theme)) -> El {
    let [latin, east_asian, complex] = super::elements::body_typefaces(theme);
    El::new("c:txPr")
        .child(El::new("a:bodyPr"))
        .child(El::new("a:lstStyle"))
        .child(
            El::new("a:p")
                .child(
                    El::new("a:pPr").child(
                        El::new("a:defRPr")
                            .attr("sz", size)
                            .child_opt(color.map(|color| {
                                solid_fill(Color {
                                    theme: None,
                                    ..color
                                })
                            }))
                            .child(El::new("a:latin").attr("typeface", latin))
                            .child(El::new("a:ea").attr("typeface", east_asian))
                            .child(El::new("a:cs").attr("typeface", complex)),
                    ),
                )
                .child(El::new("a:endParaRPr").attr("lang", "en-US")),
        )
}

pub(super) fn build_data_labels(
    text_style: (u32, &Theme),
    show: ShowFlags,
    color: Option<Color>,
    fmt: Option<&str>,
    position: Option<presentlib_ir::LineLabelPosition>,
    points: impl IntoIterator<Item = (usize, ShowFlags, Option<Color>, Option<&'static str>)>,
) -> El {
    let tx_pr = data_label_text(color, text_style);
    let num_fmt = fmt.map(|f| {
        El::new("c:numFmt")
            .attr("formatCode", crate::native_number_format(f))
            .attr("sourceLinked", 0)
    });

    let position = position.map(|pos| val_el("c:dLblPos", pos.ooxml()));
    El::new("c:dLbls")
        .children(
            points
                .into_iter()
                .map(|(index, flags, color, point_position)| {
                    El::new("c:dLbl")
                        .child(val_el("c:idx", index))
                        .child_opt(num_fmt.clone())
                        .child(data_label_text(color, text_style))
                        .child_opt(
                            point_position
                                .map(|value| val_el("c:dLblPos", value))
                                .or_else(|| position.clone()),
                        )
                        .children(flags.elements())
                }),
        )
        .child_opt(num_fmt)
        .child(tx_pr)
        .child_opt(position)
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

pub(super) fn num_ref_el(tag: &'static str, col_idx: usize, values: &[f64]) -> El {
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

pub(super) fn trendlines_els(
    s: &ChartSeries,
    series_clr: Color,
    theme: &Theme,
    positions: Option<&Vec<Option<[f32; 2]>>>,
) -> Vec<El> {
    s.trendlines
        .iter()
        .enumerate()
        .map(|(index, tl)| {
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
                .child_opt(
                    positions
                        .and_then(|positions| positions[index])
                        .map(|[x, y]| {
                            El::new("c:trendlineLbl")
                                .child(
                                    El::new("c:layout").child(
                                        El::new("c:manualLayout")
                                            .child(val_el("c:xMode", "edge"))
                                            .child(val_el("c:yMode", "edge"))
                                            .child(val_el("c:x", format!("{x:.6}")))
                                            .child(val_el("c:y", format!("{y:.6}"))),
                                    ),
                                )
                                .child(chart_text_properties(
                                    "c:txPr",
                                    crate::VALUE_AXIS_FONT_SZ,
                                    crate::axis::axis_line_color(theme),
                                    theme,
                                ))
                        }),
                )
        })
        .collect()
}

pub(super) fn build_one_category_series(
    spec: &ChartSpec,
    theme: &Theme,
    s_idx: usize,
    s: &ChartSeries,
    kind: SeriesKind,
    layouts: &super::TrendlineLayouts,
) -> El {
    let radar = spec.kind == presentlib_ir::ChartKind::Radar;
    let is_line = kind == SeriesKind::Line && !radar;
    let color = series_color(spec, theme, s, s_idx);
    let lbl_clr = s
        .label_color
        .as_deref()
        .or(spec.data_labels.color.as_deref())
        .and_then(|c| theme.resolve_color(c));
    let dlbls = dlbls_el(
        (crate::font_sz(spec.typography.label_size()), theme),
        ShowFlags {
            value: s.show_values.unwrap_or(spec.data_labels.visible),
            percent: spec.data_labels.show_percent,
        },
        lbl_clr,
        s.format.as_deref().or(spec.data_labels.format.as_deref()),
        &s.label_points,
        if is_line || radar {
            s.point_label_position(spec)
        } else {
            None
        },
        crate::is_clustered_column(spec, s)
            .then_some((s.values.as_slice(), s.error_bars.is_some())),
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
        .child(if radar {
            El::new("c:spPr")
                .child(El::new("a:solidFill").child(srgb(color).child(val_el("a:alpha", 22000))))
                .child(
                    El::new("a:ln")
                        .attr("w", SERIES_LINE_EMU)
                        .child(solid_fill(color)),
                )
        } else {
            category_series_sp_pr(color, is_line)
        })
        .child_opt((kind == SeriesKind::Column).then(|| val_el("c:invertIfNegative", 0)))
        .child_opt(marker_el)
        .children(super::plots::radial_data_points(
            spec,
            theme,
            s.values.len().min(crate::category_point_colors(spec).len()),
        ))
        .child(dlbls)
        .children(trendlines_els(s, color, theme, layouts.get(s_idx)))
        .child_opt(s.error_bars.as_ref().map(|bars| {
            error_bars_el(
                bars,
                (kind != SeriesKind::Column).then_some("y"),
                custom_error_column(spec.series.len(), s_idx),
                bars.color
                    .as_deref()
                    .and_then(|value| theme.resolve_color(value))
                    .or_else(|| {
                        crate::is_clustered_column(spec, s)
                            .then(|| crate::column_error_color(theme, color))
                    }),
            )
        }))
        .child(cat_ref_el(&spec.categories, s.values.len()))
        .child(num_ref_el("c:val", col_idx, &s.values))
        .child_opt(is_line.then(|| val_el("c:smooth", u8::from(s.smooth))))
}

pub(super) fn error_bars_el(
    eb: &ErrorBars,
    axis: Option<&str>,
    custom_col: usize,
    color: Option<Color>,
) -> El {
    let (kind, value) = match &eb.kind {
        ErrorBarKind::Fixed { value } => ("fixedVal", Some(*value)),
        ErrorBarKind::Percentage { value } => ("percentage", Some(*value)),
        ErrorBarKind::Custom { .. } => ("cust", None),
    };
    // PowerPoint uses the implicit value axis for bars and columns. An explicit "y"
    // draws vertical error bars on horizontal bar charts in the Office editor.
    let mut el = El::new("c:errBars")
        .child_opt(axis.map(|axis| val_el("c:errDir", axis)))
        .child(val_el("c:errBarType", eb.direction.as_str()))
        .child(val_el("c:errValType", kind))
        .child(val_el("c:noEndCap", 0));
    if let ErrorBarKind::Custom { plus, minus } = &eb.kind {
        el = el
            .child_opt((!plus.is_empty()).then(|| num_ref_el("c:plus", custom_col, plus)))
            .child_opt((!minus.is_empty()).then(|| num_ref_el("c:minus", custom_col + 1, minus)));
    }
    if let Some(value) = value {
        el = el.child(val_el("c:val", value));
    }
    el.child_opt(color.map(|color| {
        El::new("c:spPr").child(El::new("a:ln").attr("w", 12700).child(solid_fill(color)))
    }))
}

pub(super) fn build_category_series(
    spec: &ChartSpec,
    theme: &Theme,
    kind: SeriesKind,
    layouts: &super::TrendlineLayouts,
) -> Vec<El> {
    spec.series
        .iter()
        .enumerate()
        .map(|(s_idx, s)| build_one_category_series(spec, theme, s_idx, s, kind, layouts))
        .collect()
}
