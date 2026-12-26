//! Resolve the numeric axes once so SVG and the editable chart use the same scale.

use presentlib_ir::{
    AxisAutoscale, AxisPos, AxisScale, ChartAxis, ChartKind, ChartSeries, ChartSpec, Color,
    ErrorBarKind, GridlineDash, GridlineStyle, Theme, TickMark,
};

#[derive(Clone, Copy)]
pub(crate) struct ValueAxis {
    pub(crate) font_size_pt: f32,
    pub(crate) min: f64,
    pub(crate) max: f64,
    pub(crate) major_unit: f64,
    pub(crate) minor_unit: f64,
    pub(crate) log_base: Option<f64>,
    pub(crate) percent: bool,
    pub(crate) visible: bool,
    pub(crate) gridlines: bool,
    pub(crate) minor_gridlines: bool,
    pub(crate) major_tick_mark: TickMark,
    pub(crate) minor_tick_mark: TickMark,
    pub(crate) autoscale: AxisAutoscale,
    pub(crate) authored_min: Option<f64>,
    pub(crate) authored_max: Option<f64>,
    pub(crate) authored_major_unit: Option<f64>,
    pub(crate) authored_minor_unit: Option<f64>,
    pub(crate) major_grid_color: Option<Color>,
    pub(crate) major_grid_width_pt: f32,
    pub(crate) major_grid_dash: GridlineDash,
    pub(crate) minor_grid_color: Option<Color>,
    pub(crate) minor_grid_width_pt: f32,
    pub(crate) minor_grid_dash: GridlineDash,
}

impl ValueAxis {
    pub(crate) fn resolve(spec: &ChartSpec, pos: AxisPos) -> Self {
        Self::resolve_with_theme(spec, pos, None)
    }

    pub(crate) fn resolve_with_theme(
        spec: &ChartSpec,
        pos: AxisPos,
        theme: Option<&Theme>,
    ) -> Self {
        let authored = spec.axes.iter().find(|axis| axis.pos == pos);
        let visible = authored.is_none_or(|axis| axis.visible);
        let (gridlines, minor_gridlines) = resolve_gridlines(spec, pos, authored, visible);
        let percent = matches!(
            spec.kind,
            ChartKind::StackedBar100 | ChartKind::StackedColumn100
        );
        let log_base = resolve_log_base(authored, percent);
        let mut extent = data_extent(spec, pos);
        if percent {
            clamp_percent_extent(&mut extent);
        }
        let AuthoredOverrides {
            min: authored_min,
            max: authored_max,
            major_unit: authored_major_unit,
            minor_unit: authored_minor_unit,
        } = AuthoredOverrides::from_axis(authored);
        let (min, max, major_unit) = if let Some(base) = log_base {
            log_bounds(extent, authored_min, authored_max, base)
        } else {
            linear_bounds(
                extent,
                authored_min,
                authored_max,
                authored_major_unit,
                percent,
            )
        };
        let minor_unit = authored_minor_unit.unwrap_or(major_unit / 5.0);
        let (major_tick_mark, minor_tick_mark) = resolve_tick_marks(authored, log_base.is_some());
        let autoscale = authored.map_or(AxisAutoscale::Locked, |a| a.autoscale);
        let (major_grid_color, major_grid_width_pt, major_grid_dash) =
            resolve_grid_style(authored.and_then(|a| a.gridline_style.as_ref()), theme, 0.6);
        let (minor_grid_color, minor_grid_width_pt, minor_grid_dash) = resolve_grid_style(
            authored.and_then(|a| a.minor_gridline_style.as_ref()),
            theme,
            0.4,
        );
        Self {
            font_size_pt: spec.typography.axis_size(pos, 8.5),
            min,
            max,
            major_unit,
            minor_unit,
            log_base,
            percent,
            visible,
            gridlines,
            minor_gridlines,
            major_tick_mark,
            minor_tick_mark,
            autoscale,
            authored_min,
            authored_max,
            authored_major_unit,
            authored_minor_unit,
            major_grid_color,
            major_grid_width_pt,
            major_grid_dash,
            minor_grid_color,
            minor_grid_width_pt,
            minor_grid_dash,
        }
    }

    pub(crate) fn ratio(self, mut value: f64) -> f32 {
        if !value.is_finite() {
            value = self.min;
        }
        let ratio = if self.log_base.is_some() {
            let lo = self.min.ln();
            let hi = self.max.ln();
            let span = hi - lo;
            if !span.is_finite() || span <= 0.0 {
                0.0
            } else {
                (value.max(self.min).ln() - lo) / span
            }
        } else {
            let span = self.max - self.min;
            if !span.is_finite() || span <= 0.0 {
                0.0
            } else {
                (value - self.min) / span
            }
        };
        if ratio.is_finite() {
            ratio.clamp(0.0, 1.0) as f32
        } else {
            0.0
        }
    }

    /// Resolved minor interval (authored `minor-interval`, else a fifth of `major_unit`).
    pub(crate) fn minor_unit(self) -> f64 {
        self.minor_unit
    }

    pub(crate) fn major_values(self) -> impl Iterator<Item = f64> {
        let first = self.log_base.map_or(self.min, |base| {
            base.powf((self.min.log(base) - 1e-12).ceil())
        });
        (0..=512).map_while(move |i| {
            let value = self.log_base.map_or_else(
                || first + f64::from(i) * self.major_unit,
                |base| first * base.powi(i),
            );
            let tolerance = self.max.abs().max(self.min.abs()) * 1e-12;
            (value <= self.max + tolerance).then_some(value)
        })
    }

    pub(crate) fn minor_values(self) -> impl Iterator<Item = f64> {
        let minor = self.minor_unit();
        let major = self.major_unit;
        (1..=512)
            .take_while(move |&i| {
                self.log_base.is_none() && minor > 0.0 && self.min + f64::from(i) * minor < self.max
            })
            .filter(move |&i| {
                let offset = f64::from(i) * minor;
                let rem = (offset / major).fract().abs();
                rem > 1e-6 && (1.0 - rem) > 1e-6
            })
            .map(move |i| self.min + f64::from(i) * minor)
    }
}

/// Authored axis numbers after dropping non-finite (and, for units, non-positive) values.
struct AuthoredOverrides {
    min: Option<f64>,
    max: Option<f64>,
    major_unit: Option<f64>,
    minor_unit: Option<f64>,
}

impl AuthoredOverrides {
    fn from_axis(axis: Option<&ChartAxis>) -> Self {
        let value = |field: fn(&ChartAxis) -> Option<f64>, accept: fn(f64) -> bool| {
            axis.and_then(field).filter(|v| accept(*v))
        };
        Self {
            min: axis.and_then(|a| a.min).filter(|v| v.is_finite()),
            max: axis.and_then(|a| a.max).filter(|v| v.is_finite()),
            major_unit: value(|a| a.major_unit, is_finite_positive),
            minor_unit: value(|a| a.minor_unit, is_finite_positive),
        }
    }
}

fn is_finite_positive(value: f64) -> bool {
    value.is_finite() && value > 0.0
}

/// Returns `(major, minor)` gridline visibility; both require a visible axis.
fn resolve_gridlines(
    spec: &ChartSpec,
    pos: AxisPos,
    authored: Option<&ChartAxis>,
    visible: bool,
) -> (bool, bool) {
    let major = visible
        && authored.map_or_else(
            || pos == AxisPos::Left || is_horizontal_bar(spec.kind),
            |axis| axis.major_gridlines.unwrap_or(axis.gridlines),
        );
    let minor = visible && authored.is_some_and(|axis| axis.minor_gridlines == Some(true));
    (major, minor)
}

/// Log base is only honoured for authored log axes on non-percent charts.
fn resolve_log_base(authored: Option<&ChartAxis>, percent: bool) -> Option<f64> {
    authored
        .filter(|axis| axis.scale == AxisScale::Log && !percent)
        .map(|axis| {
            f64::from(axis.log_base.filter(|v| v.is_finite()).unwrap_or(10.0)).clamp(2.0, 1000.0)
        })
}

/// A percent axis always spans the sign range of the data: `-1..0`, `0..1` or `-1..1`.
fn clamp_percent_extent(extent: &mut Extent) {
    extent.min = if extent.min < 0.0 { -1.0 } else { 0.0 };
    extent.max = if extent.max > 0.0 || extent.min == 0.0 {
        1.0
    } else {
        0.0
    };
}

/// Returns `(major, minor)` tick marks; minor ticks default to none on log axes.
fn resolve_tick_marks(authored: Option<&ChartAxis>, log_scale: bool) -> (TickMark, TickMark) {
    let default_minor = if log_scale {
        TickMark::None
    } else {
        TickMark::Outside
    };
    (
        authored
            .and_then(|a| a.major_tick_mark)
            .unwrap_or(TickMark::Outside),
        authored
            .and_then(|a| a.minor_tick_mark)
            .unwrap_or(default_minor),
    )
}

fn resolve_grid_style(
    style: Option<&GridlineStyle>,
    theme: Option<&Theme>,
    default_width_pt: f32,
) -> (Option<Color>, f32, GridlineDash) {
    let Some(s) = style else {
        return (None, default_width_pt, GridlineDash::Solid);
    };
    let color = s.color.as_deref().and_then(|c| {
        theme
            .and_then(|t| t.resolve_color(c))
            .or_else(|| Color::from_hex(c))
    });
    let width_pt = s
        .width_pt
        .filter(|w| w.is_finite() && *w > 0.0)
        .unwrap_or(default_width_pt);
    let dash = s.dash.unwrap_or(GridlineDash::Solid);
    (color, width_pt, dash)
}

pub(crate) fn primary_vertical_axis(spec: &ChartSpec) -> AxisPos {
    if !spec.uses_combo_plot()
        && spec.axes.iter().any(|axis| axis.pos == AxisPos::Right)
        && !spec.axes.iter().any(|axis| axis.pos == AxisPos::Left)
    {
        AxisPos::Right
    } else {
        AxisPos::Left
    }
}

pub(crate) fn is_horizontal_bar(kind: ChartKind) -> bool {
    matches!(
        kind,
        ChartKind::Bar | ChartKind::StackedBar | ChartKind::StackedBar100
    )
}

pub(crate) fn category_reference_kind(kind: ChartKind) -> bool {
    matches!(
        kind,
        ChartKind::Column
            | ChartKind::StackedColumn
            | ChartKind::StackedColumn100
            | ChartKind::Line
            | ChartKind::Area
            | ChartKind::StackedArea
            | ChartKind::Combo
    )
}

pub(crate) fn has_series_gaps(spec: &ChartSpec) -> bool {
    spec.series
        .iter()
        .any(|series| series.values.iter().any(|v| !v.is_finite()))
}

/// A chart-wide span setting would join authored gaps. Use a separate
/// chart-relative segment for references when the data has gaps.
pub(crate) fn category_reference_drawing(spec: &ChartSpec) -> bool {
    category_reference_kind(spec.kind)
        && has_series_gaps(spec)
        && spec
            .ref_lines
            .iter()
            .any(|line| line.axis == AxisPos::Left && line.value.is_finite())
}

/// Charts that carry a relative reference drawing use an explicit inner plot
/// so both renderers place the drawing against the same value scale.
pub(crate) fn reference_plot(spec: &ChartSpec) -> Option<presentlib_ir::PlotArea> {
    use presentlib_ir::{LegendPos, PlotArea};
    if spec.ref_lines.is_empty()
        || !(is_horizontal_bar(spec.kind)
            || spec.kind == ChartKind::Scatter
            || category_reference_drawing(spec))
    {
        return None;
    }
    if let Some(plot) = spec.plot_area
        && plot.x.is_finite()
        && plot.y.is_finite()
        && plot.w.is_finite()
        && plot.h.is_finite()
    {
        let x = plot.x.clamp(0.0, 0.95);
        let y = plot.y.clamp(0.0, 0.95);
        return Some(PlotArea {
            x,
            y,
            w: plot.w.clamp(0.01, 1.0 - x),
            h: plot.h.clamp(0.01, 1.0 - y),
        });
    }
    let legend = spec.legend.visible.then_some(spec.legend.pos);
    let x = if legend == Some(LegendPos::Left) {
        0.30
    } else if !is_horizontal_bar(spec.kind) {
        0.12
    } else {
        0.20
    };
    let right = if legend == Some(LegendPos::Right) {
        0.79
    } else {
        0.95
    };
    let y =
        0.06 + if spec
            .title
            .as_ref()
            .is_some_and(|title| !title.trim().is_empty())
        {
            0.08
        } else {
            0.0
        } + if legend == Some(LegendPos::Top) {
            0.07
        } else {
            0.0
        };
    let bottom = if legend == Some(LegendPos::Bottom) {
        0.79
    } else {
        0.88
    };
    Some(PlotArea {
        x,
        y,
        w: right - x,
        h: bottom - y,
    })
}

pub(crate) fn horizontal_reference_ratio(
    reference: &presentlib_ir::ReferenceLine,
    axis: ValueAxis,
) -> Option<f32> {
    let value = reference.value;
    (value.is_finite() && (axis.min..=axis.max).contains(&value))
        .then(|| axis.ratio(reference.value))
}

pub(crate) fn xy_point_x(series: &ChartSeries, index: usize) -> f64 {
    series
        .x_values
        .get(index)
        .copied()
        .unwrap_or((index + 1) as f64)
}

pub(crate) fn error_amount(
    bars: Option<&presentlib_ir::ErrorBars>,
    point: f64,
    index: usize,
) -> (f64, f64) {
    let Some(bars) = bars else { return (0.0, 0.0) };
    let (plus, minus) = match &bars.kind {
        ErrorBarKind::Fixed { value } => (*value, *value),
        ErrorBarKind::Percentage { value } => {
            let amount = point.abs() * *value / 100.0;
            (amount, amount)
        }
        ErrorBarKind::Custom { plus, minus } => (
            plus.get(index).copied().unwrap_or_default(),
            minus.get(index).copied().unwrap_or_default(),
        ),
    };
    (
        if bars.direction.includes_plus() {
            plus
        } else {
            0.0
        },
        if bars.direction.includes_minus() {
            minus
        } else {
            0.0
        },
    )
}

pub(crate) fn axis_grid_color(theme: &Theme) -> Color {
    theme
        .resolve_color("border")
        .unwrap_or(Color::DEFAULT_BORDER)
}

pub(crate) fn axis_line_color(theme: &Theme) -> Color {
    theme.resolve_color("muted").unwrap_or(Color::DEFAULT_MUTED)
}

struct Extent {
    min: f64,
    max: f64,
    smallest_positive: f64,
}

impl Extent {
    fn include(&mut self, value: f64) {
        if value.is_finite() {
            self.min = self.min.min(value);
            self.max = self.max.max(value);
            if value > 0.0 {
                self.smallest_positive = self.smallest_positive.min(value);
            }
        }
    }
}

fn data_extent(spec: &ChartSpec, pos: AxisPos) -> Extent {
    let mut extent = Extent {
        min: 0.0,
        max: 0.0,
        smallest_positive: f64::INFINITY,
    };
    let xy = matches!(spec.kind, ChartKind::Scatter | ChartKind::Bubble);
    let stacked = matches!(
        spec.kind,
        ChartKind::StackedArea | ChartKind::StackedBar | ChartKind::StackedColumn
    );
    let mut totals = Vec::<[f64; 2]>::new();
    let secondary = spec.uses_combo_plot();
    for series in &spec.series {
        if secondary && series.secondary_axis != (pos == AxisPos::Right) {
            continue;
        }
        if stacked && totals.len() < series.values.len() {
            totals.resize(series.values.len(), [0.0; 2]);
        }
        for (index, &value) in series.values.iter().enumerate() {
            if stacked && value.is_finite() {
                let end = &mut totals[index][usize::from(value >= 0.0)];
                *end += value;
                extend_error_bounds(
                    &mut extent,
                    series.error_bars.as_ref(),
                    (index, value),
                    *end,
                );
            } else if xy && pos == AxisPos::Bottom {
                let x = xy_point_x(series, index);
                extent.include(x);
                if value.is_finite() {
                    extend_error_bounds(&mut extent, series.x_error_bars.as_ref(), (index, x), x);
                }
            } else {
                extent.include(value);
                if !xy || xy_point_x(series, index).is_finite() {
                    extend_error_bounds(
                        &mut extent,
                        series.error_bars.as_ref(),
                        (index, value),
                        value,
                    );
                }
            }
        }
    }
    for [negative, positive] in totals {
        extent.include(negative);
        extent.include(positive);
    }
    // A reference line is part of the numeric plot in PowerPoint.
    for line in &spec.ref_lines {
        if line.axis == pos {
            extent.include(line.value);
        }
    }
    extent
}

fn extend_error_bounds(
    extent: &mut Extent,
    bars: Option<&presentlib_ir::ErrorBars>,
    (index, point): (usize, f64),
    center: f64,
) {
    let (plus, minus) = error_amount(bars, point, index);
    extent.include(center + plus);
    extent.include(center - minus);
}

fn linear_bounds(
    extent: Extent,
    min: Option<f64>,
    max: Option<f64>,
    authored_major_unit: Option<f64>,
    percent: bool,
) -> (f64, f64, f64) {
    let min = min.filter(|v| v.is_finite());
    let max = max.filter(|v| v.is_finite());
    let authored_major_unit = authored_major_unit.filter(|v| v.is_finite() && *v > 0.0);
    let low = min.unwrap_or(extent.min);
    let high = max.unwrap_or(extent.max);
    let raw_span = if high > low {
        high - low
    } else {
        low.abs().max(high.abs()).max(1.0)
    };
    let span = if raw_span.is_finite() && raw_span > 0.0 {
        raw_span
    } else {
        1.0
    };
    let mut unit = authored_major_unit.unwrap_or_else(|| {
        if percent && min.is_none() && max.is_none() {
            0.25
        } else {
            nice_unit(span / 5.0)
        }
    });
    if !unit.is_finite() || unit <= 0.0 {
        unit = nice_unit(span / 5.0);
    }
    let mut low = min.unwrap_or_else(|| (low / unit).floor() * unit);
    let mut high = max.unwrap_or_else(|| (high / unit).ceil() * unit);
    if !low.is_finite() || !high.is_finite() {
        return (0.0, 1.0, 0.2);
    }
    if low >= high {
        if min.is_some() && max.is_none() {
            high = low + unit * 5.0;
        } else if min.is_none() && max.is_some() {
            low = high - unit * 5.0;
        } else {
            high = low + unit * 5.0;
        }
    }
    if !low.is_finite() || !high.is_finite() || low >= high {
        let fallback_unit = nice_unit(low.abs().max(1.0) / 5.0).max(1.0);
        unit = fallback_unit;
        high = if (low + fallback_unit * 5.0) > low {
            low + fallback_unit * 5.0
        } else {
            return (0.0, 1.0, 0.2);
        };
    }
    (low, high, unit)
}

fn log_bounds(extent: Extent, min: Option<f64>, max: Option<f64>, base: f64) -> (f64, f64, f64) {
    let min = min.filter(|v| *v > 0.0);
    let max = max.filter(|v| *v > 0.0);
    let smallest = extent.smallest_positive.min(1.0);
    let low = min.unwrap_or_else(|| base.powf(smallest.log(base).floor()));
    let high = max.unwrap_or_else(|| base.powf(extent.max.max(low).log(base).ceil()));
    if low < high {
        (low, high, 0.0)
    } else if min.is_none() && max.is_some() {
        (high / base, high, 0.0)
    } else {
        (low, low * base, 0.0)
    }
}

pub(crate) fn nice_unit(value: f64) -> f64 {
    let magnitude = 10.0_f64.powf(value.log10().floor());
    for multiple in [1.0, 2.0, 2.5, 5.0] {
        if value <= multiple * magnitude * (1.0 + 1e-12) {
            return multiple * magnitude;
        }
    }
    10.0 * magnitude
}
