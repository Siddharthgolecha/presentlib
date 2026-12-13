//! Resolve the numeric axes once so SVG and the editable chart use the same scale.

use presentlib_ir::{
    AxisPos, AxisScale, ChartKind, ChartSeries, ChartSpec, Color, ErrorBarKind, Theme,
};

#[derive(Clone, Copy)]
pub(crate) struct ValueAxis {
    pub(crate) min: f64,
    pub(crate) max: f64,
    pub(crate) major_unit: f64,
    pub(crate) log_base: Option<f64>,
    pub(crate) percent: bool,
    pub(crate) visible: bool,
    pub(crate) gridlines: bool,
}

impl ValueAxis {
    pub(crate) fn resolve(spec: &ChartSpec, pos: AxisPos) -> Self {
        let authored = spec.axes.iter().find(|axis| axis.pos == pos);
        let visible = authored.is_none_or(|axis| axis.visible);
        let gridlines = visible
            && authored.map_or_else(
                || pos == AxisPos::Left || is_horizontal_bar(spec.kind),
                |axis| axis.gridlines,
            );
        let percent = matches!(
            spec.kind,
            ChartKind::StackedBar100 | ChartKind::StackedColumn100
        );
        let log_base = authored
            .filter(|axis| axis.scale == AxisScale::Log && !percent)
            .map(|axis| {
                f64::from(axis.log_base.filter(|v| v.is_finite()).unwrap_or(10.0))
                    .clamp(2.0, 1000.0)
            });
        let mut extent = data_extent(spec, pos);
        if percent {
            extent.min = if extent.min < 0.0 { -1.0 } else { 0.0 };
            extent.max = if extent.max > 0.0 || extent.min == 0.0 {
                1.0
            } else {
                0.0
            };
        }
        let authored_min = authored
            .and_then(|axis| axis.min)
            .map(f64::from)
            .filter(|v| v.is_finite());
        let authored_max = authored
            .and_then(|axis| axis.max)
            .map(f64::from)
            .filter(|v| v.is_finite());
        let (min, max, major_unit) = if let Some(base) = log_base {
            log_bounds(extent, authored_min, authored_max, base)
        } else {
            linear_bounds(extent, authored_min, authored_max, percent)
        };
        Self {
            min,
            max,
            major_unit,
            log_base,
            percent,
            visible,
            gridlines,
        }
    }

    pub(crate) fn ratio(self, value: f32) -> f32 {
        self.ratio_f64(f64::from(value))
    }

    pub(crate) fn ratio_f64(self, mut value: f64) -> f32 {
        if !value.is_finite() {
            value = self.min;
        }
        let ratio = if self.log_base.is_some() {
            (value.max(self.min).ln() - self.min.ln()) / (self.max.ln() - self.min.ln())
        } else {
            (value - self.min) / (self.max - self.min)
        };
        ratio.clamp(0.0, 1.0) as f32
    }

    /// A fifth of a major interval, with the major marks drawn separately.
    pub(crate) fn minor_unit(self) -> f64 {
        self.major_unit / 5.0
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
        (1..=512)
            .take_while(move |&i| {
                self.log_base.is_none() && self.min + f64::from(i) * self.minor_unit() < self.max
            })
            .filter(move |i| i % 5 != 0)
            .map(move |i| self.min + f64::from(i) * self.minor_unit())
    }
}

pub(crate) fn is_horizontal_bar(kind: ChartKind) -> bool {
    matches!(
        kind,
        ChartKind::Bar | ChartKind::StackedBar | ChartKind::StackedBar100
    )
}

pub(crate) fn xy_point_x(series: &ChartSeries, index: usize) -> f32 {
    series
        .x_values
        .get(index)
        .copied()
        .unwrap_or((index + 1) as f32)
}

pub(crate) fn error_amount(series: &ChartSeries, index: usize) -> (f32, f32) {
    match series.error_bars.as_ref().map(|bars| &bars.kind) {
        Some(ErrorBarKind::Fixed { value }) => (*value, *value),
        Some(ErrorBarKind::Percentage { value }) => {
            let amount =
                series.values.get(index).copied().unwrap_or_default().abs() * value / 100.0;
            (amount, amount)
        }
        Some(ErrorBarKind::Custom { plus, minus }) => (
            plus.get(index).copied().unwrap_or_default(),
            minus.get(index).copied().unwrap_or_default(),
        ),
        None => (0.0, 0.0),
    }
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
                totals[index][usize::from(value >= 0.0)] += f64::from(value);
            } else if xy && pos == AxisPos::Bottom {
                extent.include(f64::from(xy_point_x(series, index)));
            } else {
                let value = f64::from(value);
                extent.include(value);
                if let Some(bars) = &series.error_bars {
                    let (plus, minus) = error_amount(series, index);
                    extent.include(value + f64::from(plus));
                    if bars.both_directions {
                        extent.include(value - f64::from(minus));
                    }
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
            extent.include(f64::from(line.value));
        }
    }
    extent
}

fn linear_bounds(
    extent: Extent,
    min: Option<f64>,
    max: Option<f64>,
    percent: bool,
) -> (f64, f64, f64) {
    let low = min.unwrap_or(extent.min);
    let high = max.unwrap_or(extent.max);
    let span = if high > low {
        high - low
    } else {
        low.abs().max(high.abs()).max(1.0)
    };
    let unit = if percent && min.is_none() && max.is_none() {
        0.25
    } else {
        nice_unit(span / 5.0)
    };
    let low = min.unwrap_or_else(|| (low / unit).floor() * unit);
    let high = max.unwrap_or_else(|| (high / unit).ceil() * unit);
    if low < high {
        (low, high, unit)
    } else if min.is_some() && max.is_none() {
        (low, low + unit * 5.0, unit)
    } else if min.is_none() && max.is_some() {
        (high - unit * 5.0, high, unit)
    } else {
        (low, low + unit * 5.0, unit)
    }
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

fn nice_unit(value: f64) -> f64 {
    let magnitude = 10.0_f64.powf(value.log10().floor());
    for multiple in [1.0, 2.0, 2.5, 5.0] {
        if value <= multiple * magnitude * (1.0 + 1e-12) {
            return multiple * magnitude;
        }
    }
    10.0 * magnitude
}
