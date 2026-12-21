use std::fmt::Write;

use presentlib_ir::text::xml_escape;
use presentlib_ir::{ChartSeries, Color, Theme};

use super::common::{close_mark, open_mark};
use crate::axis::error_amount;

/// Draw above the series marks and join the same animation build part.
pub(super) struct ErrorBars {
    svg: String,
    stroke: String,
    horizontal: bool,
    addressable: bool,
}

impl ErrorBars {
    pub(super) fn new(theme: &Theme, addressable: bool, horizontal: bool) -> Self {
        Self {
            svg: String::new(),
            stroke: theme
                .resolve_color("text")
                .unwrap_or(Color::DEFAULT_TEXT)
                .to_css(),
            horizontal,
            addressable,
        }
    }

    pub(super) fn point(
        &mut self,
        (series_index, series): (usize, &ChartSeries),
        index: usize,
        cross: f32,
        value: f32,
        divisor: f32,
        scale: impl Fn(f64) -> f32,
    ) {
        let Some(bars) = &series.error_bars else {
            return;
        };
        if !series
            .values
            .get(index)
            .is_some_and(|value| value.is_finite())
        {
            return;
        }
        if !divisor.is_finite() || divisor <= 0.0 {
            return;
        }
        let (plus, minus) = error_amount(series, index);
        let value = f64::from(value);
        let divisor = f64::from(divisor);
        let high = scale(value + plus / divisor);
        let low = scale(
            value
                - if bars.both_directions {
                    minus / divisor
                } else {
                    0.0
                },
        );
        if ![cross, high, low].into_iter().all(f32::is_finite) {
            return;
        }
        let (cap_min, cap_max) = (cross - 3.5, cross + 3.5);
        let mut path = if self.horizontal {
            format!("M{high:.2},{cross:.2} H{low:.2} M{high:.2},{cap_min:.2} V{cap_max:.2}")
        } else {
            format!("M{cross:.2},{high:.2} V{low:.2} M{cap_min:.2},{high:.2} H{cap_max:.2}")
        };
        if bars.both_directions {
            if self.horizontal {
                let _ = write!(path, " M{low:.2},{cap_min:.2} V{cap_max:.2}");
            } else {
                let _ = write!(path, " M{cap_min:.2},{low:.2} H{cap_max:.2}");
            }
        }
        open_mark(&mut self.svg, self.addressable, series_index, Some(index));
        let _ = writeln!(
            self.svg,
            "  <path class=\"chart-error-bar\" data-series=\"{}\" data-point=\"{index}\" d=\"{path}\" fill=\"none\" stroke=\"{}\" stroke-width=\"1\"/>",
            xml_escape(&series.name),
            self.stroke
        );
        close_mark(&mut self.svg, self.addressable);
    }

    pub(super) fn append(self, out: &mut String) {
        out.push_str(&self.svg);
    }
}
