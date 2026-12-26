//! Matching vector SVG renderer for all 14 standard PowerPoint chart kinds.

mod bars;
mod callouts;
pub use callouts::{ChartCalloutGeometry, chart_callout_geometry};
mod columns;
mod combo;
pub(crate) mod common;
mod error_bars;
mod extras;
mod legend;
mod line_area;
mod radar;
mod radial;
pub(crate) mod text;
mod xy;

use cosmic_text::FontSystem;
use presentlib_ir::{ChartKind, ChartSpec, Color, Theme};

use bars::render_horizontal_bars;
use columns::render_columns;
use combo::render_combo;
use common::Frame;
use line_area::render_line_area;
use radar::render_radar;
use radial::render_radial;
use text::ChartText;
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
        &mut ChartText::new(theme, None, Some(spec)),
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
        &mut ChartText::new(theme, None, Some(spec)),
        out,
    );
}

/// Render a chart using the same font database as the enclosing slide preview.
pub fn render_chart_svg_with_fonts(
    spec: &ChartSpec,
    [x, y, width, height]: [f32; 4],
    theme: &Theme,
    fonts: &mut FontSystem,
    addressable: bool,
    out: &mut String,
) {
    render_chart(
        spec,
        Frame {
            x,
            y,
            width,
            height,
            addressable,
        },
        &mut ChartText::new(theme, Some(fonts), Some(spec)),
        out,
    );
}

fn render_chart(spec: &ChartSpec, frame: Frame, text: &mut ChartText<'_>, out: &mut String) {
    let outer_frame = frame;
    let frame = draw_title(spec, frame, text, out);
    if spec.chart_ex.is_some() {
        crate::chartex::render_preview(spec, frame, text, out);
        return;
    }
    let theme = text.theme;
    let frame = legend::draw_legend(spec, frame, theme, out);
    let table_frame = frame;
    let chart_frame = frame_with_data_table(spec, frame);
    if spec.uses_combo_plot() {
        render_combo(spec, chart_frame, outer_frame, text, out);
    } else {
        match spec.kind {
            ChartKind::Pie | ChartKind::Doughnut => {
                render_radial(spec, chart_frame, outer_frame, text, out);
            }
            ChartKind::Scatter | ChartKind::Bubble => {
                render_xy(spec, chart_frame, outer_frame, text, out);
            }
            ChartKind::Radar => render_radar(spec, chart_frame, outer_frame, theme, out),
            ChartKind::Bar | ChartKind::StackedBar | ChartKind::StackedBar100 => {
                render_horizontal_bars(spec, chart_frame, outer_frame, text, out);
            }
            ChartKind::Line | ChartKind::Area | ChartKind::StackedArea => {
                render_line_area(spec, chart_frame, outer_frame, text, out);
            }
            ChartKind::Column
            | ChartKind::StackedColumn
            | ChartKind::StackedColumn100
            | ChartKind::Combo => render_columns(spec, chart_frame, outer_frame, text, out),
        }
    }
    extras::draw_extras(spec, table_frame, text, out);
    callouts::draw(spec, chart_frame, outer_frame, theme, out);
}

fn draw_title(spec: &ChartSpec, frame: Frame, text: &mut ChartText<'_>, out: &mut String) -> Frame {
    let Some(title) = spec
        .title
        .as_deref()
        .filter(|title| !title.trim().is_empty())
    else {
        return frame;
    };
    let font_size = title_font_size(spec);
    let adjusted = frame_after_title(spec, frame);
    let height = adjusted.y - frame.y;
    let color = text
        .theme
        .resolve_color("text")
        .unwrap_or(Color::DEFAULT_TEXT);
    out.push_str("  <g class=\"chart-title\">\n");
    text.draw(
        title,
        (frame.x + frame.width * 0.5, frame.y + height * 0.5),
        frame.width - 8.0,
        (height * 0.70).min(font_size),
        color,
        out,
    );
    out.push_str("  </g>\n");
    adjusted
}

fn title_font_size(spec: &ChartSpec) -> f32 {
    spec.typography.title_size(if spec.chart_ex.is_some() {
        18.0
    } else {
        crate::ooxml::TITLE_FONT_SZ as f32 / 100.0
    })
}

fn frame_after_title(spec: &ChartSpec, frame: Frame) -> Frame {
    let height = spec
        .title
        .as_deref()
        .filter(|title| !title.trim().is_empty())
        .map_or(0.0, |_| {
            (title_font_size(spec) + 10.0).min(frame.height * 0.30)
        });
    Frame {
        y: frame.y + height,
        height: frame.height - height,
        ..frame
    }
}

/// The plot coordinates used to anchor trendline labels in both chart formats.
pub(crate) fn trendline_plot(
    spec: &ChartSpec,
    [width, height]: [f32; 2],
    theme: &Theme,
) -> common::PlotArea {
    let outer = Frame {
        x: 0.0,
        y: 0.0,
        width,
        height,
        addressable: false,
    };
    if matches!(spec.kind, ChartKind::Scatter | ChartKind::Bubble)
        && let Some(area) = crate::axis::reference_plot(spec)
    {
        return common::PlotArea {
            x: area.x * width,
            y: area.y * height,
            w: area.w * width,
            h: area.h * height,
        };
    }
    let frame = frame_after_title(spec, outer);
    let frame = legend::draw_legend(spec, frame, theme, &mut String::new());
    let frame = frame_with_data_table(spec, frame);
    let (x, y, w, h) = common::plot_rect(frame, outer, spec, true);
    common::PlotArea { x, y, w, h }
}

fn frame_with_data_table(spec: &ChartSpec, frame: Frame) -> Frame {
    Frame {
        height: (frame.height - extras::table_height(spec, frame)).max(40.0),
        ..frame
    }
}
