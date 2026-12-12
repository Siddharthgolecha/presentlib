//! Matching vector SVG renderer for all 14 standard PowerPoint chart kinds.

mod bars;
mod columns;
mod combo;
mod common;
mod legend;
mod line_area;
mod radar;
mod radial;
mod xy;

use presentlib_ir::{ChartKind, ChartSpec, Theme};

use bars::render_horizontal_bars;
use columns::render_columns;
use combo::render_combo;
use common::Frame;
use line_area::render_line_area;
use radar::render_radar;
use radial::render_radial;
use xy::render_xy;

/// Render a `ChartSpec` inside `(x, y, width, height)` into SVG elements.
pub fn render_chart_svg(
    spec: &ChartSpec,
    x: f32,
    y: f32,
    width: f32,
    height: f32,
    theme: &Theme,
    out: &mut String,
) {
    let frame = legend::draw_legend(
        spec,
        Frame {
            x,
            y,
            width,
            height,
        },
        theme,
        out,
    );
    let is_combo = matches!(
        spec.kind,
        ChartKind::Combo | ChartKind::Column | ChartKind::Line | ChartKind::Area
    ) && (spec.kind == ChartKind::Combo
        || spec
            .series
            .iter()
            .any(|s| s.kind.is_some() || s.secondary_axis));
    if is_combo {
        render_combo(spec, frame, theme, out);
        return;
    }
    match spec.kind {
        ChartKind::Pie | ChartKind::Doughnut => render_radial(spec, frame, theme, out),
        ChartKind::Scatter | ChartKind::Bubble => render_xy(spec, frame, theme, out),
        ChartKind::Radar => render_radar(spec, frame, theme, out),
        ChartKind::Bar | ChartKind::StackedBar | ChartKind::StackedBar100 => {
            render_horizontal_bars(spec, frame, theme, out);
        }
        ChartKind::Line | ChartKind::Area | ChartKind::StackedArea => {
            render_line_area(spec, frame, theme, out);
        }
        ChartKind::Column
        | ChartKind::StackedColumn
        | ChartKind::StackedColumn100
        | ChartKind::Combo => render_columns(spec, frame, theme, out),
    }
}
