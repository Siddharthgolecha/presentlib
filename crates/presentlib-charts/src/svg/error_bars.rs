use std::fmt::Write;

use presentlib_ir::text::xml_escape;
use presentlib_ir::{ChartSeries, Color, Theme};

use super::common::{close_mark, open_mark};
use crate::axis::error_amount;

/// Draw above the series marks and join the same animation build part.
pub(super) struct ErrorBars<'theme> {
    svg: String,
    theme: &'theme Theme,
    column_color: Option<Color>,
    horizontal: bool,
    addressable: bool,
}

impl<'theme> ErrorBars<'theme> {
    pub(super) fn new(theme: &'theme Theme, addressable: bool, horizontal: bool) -> Self {
        Self {
            svg: String::new(),
            theme,
            column_color: None,
            horizontal,
            addressable,
        }
    }

    pub(super) fn set_column_color(&mut self, color: Option<Color>) {
        self.column_color = color.map(|color| crate::column_error_color(self.theme, color));
    }

    pub(super) fn point(
        &mut self,
        (series_index, series): (usize, &ChartSeries),
        index: usize,
        cross: f32,
        value: f64,
        divisor: f64,
        scale: impl Fn(f64) -> f32,
    ) {
        let Some(&point) = series.values.get(index).filter(|point| point.is_finite()) else {
            return;
        };
        self.axis_point(
            (series_index, &series.name),
            series.error_bars.as_ref(),
            (index, point),
            (cross, value, divisor),
            scale,
        );
    }

    pub(super) fn axis_point(
        &mut self,
        (series_index, series_name): (usize, &str),
        bars: Option<&presentlib_ir::ErrorBars>,
        (index, point): (usize, f64),
        (cross, value, divisor): (f32, f64, f64),
        scale: impl Fn(f64) -> f32,
    ) {
        let Some(bars) = bars else { return };
        if !divisor.is_finite() || divisor <= 0.0 {
            return;
        }
        let (plus, minus) = error_amount(Some(bars), point, index);
        if !plus.is_finite() || !minus.is_finite() {
            return;
        }
        let high = scale(value + plus / divisor);
        let low = scale(value - minus / divisor);
        if ![cross, high, low].into_iter().all(f32::is_finite) {
            return;
        }
        let (cap_min, cap_max) = (cross - 3.5, cross + 3.5);
        let mut path = if self.horizontal {
            format!("M{high:.2},{cross:.2} H{low:.2}")
        } else {
            format!("M{cross:.2},{high:.2} V{low:.2}")
        };
        for (included, end) in [
            (bars.direction.includes_plus(), high),
            (bars.direction.includes_minus(), low),
        ] {
            if included {
                if self.horizontal {
                    let _ = write!(path, " M{end:.2},{cap_min:.2} V{cap_max:.2}");
                } else {
                    let _ = write!(path, " M{cap_min:.2},{end:.2} H{cap_max:.2}");
                }
            }
        }
        open_mark(&mut self.svg, self.addressable, series_index, Some(index));
        let stroke = bars
            .color
            .as_deref()
            .and_then(|value| self.theme.resolve_color(value))
            .or(self.column_color)
            .or_else(|| self.theme.resolve_color("text"))
            .unwrap_or(Color::DEFAULT_TEXT)
            .to_css();
        let _ = writeln!(
            self.svg,
            "  <path class=\"chart-error-bar\" data-series=\"{}\" data-point=\"{index}\" d=\"{path}\" fill=\"none\" stroke=\"{}\" stroke-width=\"1\"/>",
            xml_escape(series_name),
            stroke
        );
        close_mark(&mut self.svg, self.addressable);
    }

    pub(super) fn append(self, out: &mut String) {
        out.push_str(&self.svg);
    }
}
