//! Matching vector SVG renderer for all 14 standard PowerPoint chart kinds.

mod bars;
mod callouts;
pub use callouts::{ChartCalloutGeometry, chart_callout_geometry};
mod columns;
mod combo;
mod common;
mod extras;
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
    render_chart(
        spec,
        Frame {
            x,
            y,
            width,
            height,
            addressable: false,
        },
        theme,
        out,
    );
}

/// Presentation artwork adds stable data marks for control by the slide timeline.
pub fn render_animated_chart_svg(
    spec: &ChartSpec,
    [x, y, width, height]: [f32; 4],
    theme: &Theme,
    out: &mut String,
) {
    render_chart(
        spec,
        Frame {
            x,
            y,
            width,
            height,
            addressable: true,
        },
        theme,
        out,
    );
}

fn render_chart(spec: &ChartSpec, frame: Frame, theme: &Theme, out: &mut String) {
    if let Some(cx) = &spec.chart_ex {
        crate::render_chartex_svg(cx, frame.x, frame.y, frame.width, frame.height, theme, out);
        return;
    }
    let frame = legend::draw_legend(spec, frame, theme, out);
    let table_frame = frame;
    let chart_frame = frame_with_data_table(spec, frame);
    if spec.uses_combo_plot() {
        render_combo(spec, chart_frame, theme, out);
    } else {
        match spec.kind {
            ChartKind::Pie | ChartKind::Doughnut => render_radial(spec, chart_frame, theme, out),
            ChartKind::Scatter | ChartKind::Bubble => render_xy(spec, chart_frame, theme, out),
            ChartKind::Radar => render_radar(spec, chart_frame, theme, out),
            ChartKind::Bar | ChartKind::StackedBar | ChartKind::StackedBar100 => {
                render_horizontal_bars(spec, chart_frame, theme, out);
            }
            ChartKind::Line | ChartKind::Area | ChartKind::StackedArea => {
                render_line_area(spec, chart_frame, theme, out);
            }
            ChartKind::Column
            | ChartKind::StackedColumn
            | ChartKind::StackedColumn100
            | ChartKind::Combo => render_columns(spec, chart_frame, theme, out),
        }
    }
    extras::draw_extras(spec, chart_frame, table_frame, theme, out);
    callouts::draw(spec, chart_frame, theme, out);
}

fn frame_with_data_table(spec: &ChartSpec, frame: Frame) -> Frame {
    Frame {
        height: (frame.height - extras::table_height(spec, frame)).max(40.0),
        ..frame
    }
}
