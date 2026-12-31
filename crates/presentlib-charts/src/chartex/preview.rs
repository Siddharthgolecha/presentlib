use std::fmt::Write;

use presentlib_ir::{ChartExKind, ChartExSpec, ChartSpec, Color, Theme};

use crate::axis::{axis_grid_color, axis_line_color};
use crate::svg::common::{Frame, Point, fmt_label, tick_text};
use crate::svg::text::ChartText;

use super::{ChartExOptions, LevelScale, entry_value, running_level};

/// SVG preview rendered from ChartEx-specific entries, including cumulative waterfall totals.
pub fn render_chartex_svg(
    spec: &ChartExSpec,
    x: f32,
    y: f32,
    width: f32,
    height: f32,
    theme: &Theme,
    out: &mut String,
) {
    let frame = Frame {
        x,
        y,
        width,
        height,
        addressable: false,
    };
    render_entries(
        spec,
        frame,
        ChartExOptions {
            show_values: true,
            ..Default::default()
        },
        &mut ChartText::new(theme, None, None),
        out,
    );
}

pub(crate) fn render_preview(
    spec: &ChartSpec,
    frame: Frame,
    text: &mut ChartText<'_>,
    out: &mut String,
) {
    if let Some(cx) = &spec.chart_ex {
        render_entries(cx, frame, spec.into(), text, out);
    }
}

fn render_entries(
    spec: &ChartExSpec,
    frame: Frame,
    options: ChartExOptions<'_>,
    text: &mut ChartText<'_>,
    out: &mut String,
) {
    if spec.entries.is_empty() || frame.width <= 0.0 || frame.height <= 0.0 {
        return;
    }
    let area = Area {
        x: frame.x,
        y: frame.y,
        w: frame.width,
        h: frame.height,
    };
    let accents = super::accents(text.theme);
    match spec.kind {
        ChartExKind::Treemap => render_treemap(spec, area, &accents, options, text, out),
        ChartExKind::Waterfall => render_waterfall(spec, area, &accents, options, text, out),
        ChartExKind::Funnel => render_funnel(spec, area, accents[0], options, text, out),
        ChartExKind::Histogram => render_histogram(spec, area, options, text, out),
        ChartExKind::BoxWhisker => render_box_whisker(spec, area, &accents, options, text, out),
        ChartExKind::Sunburst => render_sunburst(spec, area, &accents, options, text, out),
    }
}

#[derive(Clone, Copy)]
struct Area {
    x: f32,
    y: f32,
    w: f32,
    h: f32,
}

impl Area {
    fn center(self) -> (f32, f32) {
        (self.x + self.w / 2.0, self.y + self.h / 2.0)
    }

    fn fill(self, color: Color, out: &mut String) {
        self.draw_rect(color, "", out);
    }

    fn fill_tile(self, color: Color, out: &mut String) {
        self.draw_rect(color, r#" stroke="white" stroke-width="0.5""#, out);
    }

    fn draw_rect(self, color: Color, outline: &str, out: &mut String) {
        let Self { x, y, w, h } = self;
        let _ = writeln!(
            out,
            "<rect x=\"{x:.2}\" y=\"{y:.2}\" width=\"{w:.2}\" height=\"{h:.2}\" fill=\"{}\"{outline}/>",
            color.to_css()
        );
    }
}

/// Choose the higher-contrast label colour in linear sRGB.
pub(super) fn label_on_fill(fill: Color) -> Color {
    let linear = |channel: u8| {
        let srgb = f32::from(channel) / 255.0;
        if srgb <= 0.04045 {
            srgb / 12.92
        } else {
            ((srgb + 0.055) / 1.055).powf(2.4)
        }
    };
    let luminance = 0.2126 * linear(fill.r) + 0.7152 * linear(fill.g) + 0.0722 * linear(fill.b);
    if luminance >= 0.179 {
        Color::BLACK
    } else {
        Color::WHITE
    }
}

impl LevelScale {
    fn y(&self, plot: Area, level: f64) -> f32 {
        plot.y + plot.h * ((self.max - level) / (self.max - self.min)) as f32
    }

    fn draw_axis(&self, plot: Area, options: ChartExOptions<'_>, theme: &Theme, out: &mut String) {
        let Area { x, y, w, h } = plot;
        let axis = axis_line_color(theme).to_css();
        let grid = axis_grid_color(theme).to_css();
        if options.axis.is_none_or(|axis| axis.visible) {
            let _ = writeln!(
                out,
                "<path class=\"waterfall-axis\" d=\"M{x:.2},{y:.2} v{h:.2}\" stroke=\"{axis}\" stroke-width=\"0.6\"/>"
            );
        }
        let count = (((self.max - self.min) / self.step) + 1e-9).floor() as usize;
        for i in 0..=count {
            let value = self.min + self.step * i as f64;
            let tick_y = self.y(plot, value);
            let zero = value.abs() < self.step * 1e-6;
            let color = if zero { &axis } else { &grid };
            if options.axis.is_none_or(|axis| axis.gridlines) {
                let _ = writeln!(
                    out,
                    "<path d=\"M{x:.2},{tick_y:.2} h{w:.2}\" stroke=\"{color}\" stroke-width=\"0.6\"/>"
                );
            }
            if options.axis.is_none_or(|axis| axis.visible) {
                let label = if !zero && (value.abs() >= 1e6 || value.abs() < 0.001) {
                    format!("{value:.1e}")
                } else {
                    fmt_label(value, options.format)
                };
                tick_text(
                    Point::new(x - 3.0, tick_y),
                    "end",
                    &label,
                    options.axis_size(
                        options
                            .axis
                            .map_or(presentlib_ir::AxisPos::Left, |axis| axis.pos),
                    ),
                    theme,
                    out,
                );
            }
        }
    }
}

fn render_waterfall(
    spec: &ChartExSpec,
    area: Area,
    accents: &[Color; 6],
    options: ChartExOptions<'_>,
    text: &mut ChartText<'_>,
    out: &mut String,
) {
    let category_size = options.axis_size(presentlib_ir::AxisPos::Bottom);
    let label_size = options.label_size(8.5);
    let left = (36.0 * options.axis_size(presentlib_ir::AxisPos::Left) / 8.5).min(area.w * 0.25);
    let top = (14.0 * label_size / 8.5).min(area.h * 0.12);
    let bottom = (19.0 * category_size / 8.5).min(area.h * 0.17);
    let plot_width = area.w - left - 4.0_f32.min(area.w * 0.05);
    let group = plot_width / spec.entries.len() as f32;
    let stagger = bottom >= category_size * 2.0
        && spec
            .entries
            .iter()
            .any(|entry| text.natural_width(&entry.label, category_size) > group - 2.0);
    let bottom = bottom + if stagger { category_size } else { 0.0 };
    let plot = Area {
        x: area.x + left,
        y: area.y + top,
        w: plot_width,
        h: area.h - top - bottom,
    };
    let label_color = text
        .theme
        .resolve_color("text")
        .unwrap_or(Color::DEFAULT_TEXT);
    let value_color = options
        .label_color
        .and_then(|color| text.theme.resolve_color(color));
    let connector_color = axis_line_color(text.theme).to_css();
    // The native ChartEx catScaling gapWidth is 0.5 times the bar width.
    let bar_w = group / 1.5;
    let gap = group - bar_w;
    let scale = LevelScale::new(spec, options);
    out.push_str("<g class=\"chartex waterfall\">\n");
    scale.draw_axis(plot, options, text.theme, out);
    let mut level = 0.0;
    for (i, entry) in spec.entries.iter().enumerate() {
        let value = entry_value(entry);
        let start = if entry.total { 0.0 } else { level };
        level = running_level(level, entry);
        // Accent 1 is the first series colour, followed by decrease and total.
        let color = if entry.total {
            accents[2]
        } else if value < 0.0 {
            accents[1]
        } else {
            accents[0]
        };
        let x = plot.x + group * i as f32 + gap / 2.0;
        let y = scale.y(plot, start.max(level).clamp(scale.min, scale.max));
        let h = scale.y(plot, start.min(level).clamp(scale.min, scale.max)) - y;
        Area { x, y, w: bar_w, h }.fill(color, out);
        let center = x + bar_w / 2.0;
        if options.show_values && entry.value.is_finite() && h > 0.0 {
            text.draw(
                &fmt_label(entry.value, options.format),
                (
                    center,
                    if value < 0.0 {
                        y + h + top / 2.0
                    } else {
                        y - top / 2.0
                    },
                ),
                group - 2.0,
                label_size.min(top),
                value_color.unwrap_or(label_color),
                out,
            );
        }
        let (label_y, label_width) = if stagger {
            (
                plot.y + plot.h + category_size * if i % 2 == 0 { 2.25 } else { 1.0 },
                (2.0 * group - 2.0).min(2.0 * (center - area.x).min(area.x + area.w - center)),
            )
        } else {
            (plot.y + plot.h + bottom / 2.0, group - 2.0)
        };
        text.draw(
            &entry.label,
            (center, label_y),
            label_width,
            category_size.min(bottom),
            label_color,
            out,
        );
        if i + 1 < spec.entries.len() && (scale.min..=scale.max).contains(&level) {
            let right = x + bar_w;
            let y = scale.y(plot, level);
            let _ = writeln!(
                out,
                "<path class=\"waterfall-connector\" d=\"M{right:.2},{y:.2} h{gap:.2}\" stroke=\"{connector_color}\" stroke-width=\"0.6\"/>"
            );
        }
    }
    out.push_str("</g>\n");
}

fn render_funnel(
    spec: &ChartExSpec,
    area: Area,
    color: Color,
    options: ChartExOptions<'_>,
    text: &mut ChartText<'_>,
    out: &mut String,
) {
    let margin = (area.h * 0.05).min(10.0);
    let area = Area {
        y: area.y + margin,
        h: area.h - 2.0 * margin,
        ..area
    };
    let categories_w = area.w * 0.28;
    let plot_w = area.w - categories_w;
    let category_size = options.axis_size(presentlib_ir::AxisPos::Left);
    let label_size = options.label_size(8.5);
    let max = spec
        .entries
        .iter()
        .map(|entry| entry_value(entry).abs())
        .fold(0.0, f64::max);
    let row_h = area.h / spec.entries.len() as f32;
    let label_color = text
        .theme
        .resolve_color("text")
        .unwrap_or(Color::DEFAULT_TEXT);
    out.push_str("<g class=\"chartex funnel\">\n");
    for (i, entry) in spec.entries.iter().enumerate() {
        let width = if max > 0.0 {
            plot_w * (entry_value(entry).abs() / max) as f32
        } else {
            0.0
        };
        let bar = Area {
            x: area.x + categories_w + (plot_w - width) / 2.0,
            y: area.y + row_h * i as f32,
            w: width,
            h: row_h * 0.94,
        };
        bar.fill(color, out);
        let (_, center_y) = bar.center();
        text.draw(
            &entry.label,
            (area.x + categories_w / 2.0, center_y),
            categories_w - 4.0,
            category_size,
            label_color,
            out,
        );
        if options.show_values && entry.value.is_finite() && bar.h >= label_size {
            let label = fmt_label(entry.value, options.format);
            if text.natural_width(&label, label_size) > width - 2.0 {
                continue;
            }
            text.draw(
                &label,
                bar.center(),
                width - 2.0,
                label_size,
                options
                    .label_color
                    .and_then(|value| text.theme.resolve_color(value))
                    .unwrap_or_else(|| label_on_fill(color)),
                out,
            );
        }
    }
    out.push_str("</g>\n");
}

fn render_treemap(
    spec: &ChartExSpec,
    area: Area,
    accents: &[Color; 6],
    options: ChartExOptions<'_>,
    text: &mut ChartText<'_>,
    out: &mut String,
) {
    let pad_x = (area.w * 0.025).min(6.0);
    let pad_y = (area.h * 0.04).min(6.0);
    let area = Area {
        x: area.x + pad_x,
        y: area.y + pad_y,
        w: area.w - 2.0 * pad_x,
        h: area.h - 2.0 * pad_y,
    };
    let root = super::TreemapNode::from_spec(spec);
    out.push_str("<g class=\"chartex treemap\">\n");
    root.draw_children(area, accents, None, options, text, out);
    out.push_str("</g>\n");
}

fn render_histogram(
    spec: &ChartExSpec,
    area: Area,
    options: ChartExOptions<'_>,
    text: &mut ChartText<'_>,
    out: &mut String,
) {
    let bins = super::histogram_bins(spec);
    if bins.is_empty() {
        return;
    }
    let left = 34.0_f32.min(area.w * 0.2);
    let bottom = 26.0_f32.min(area.h * 0.22);
    let plot = Area {
        x: area.x + left,
        y: area.y + 8.0,
        w: area.w - left - 8.0,
        h: area.h - bottom - 8.0,
    };
    if plot.w <= 0.0 || plot.h <= 0.0 {
        return;
    }
    let max_count = bins.iter().map(|bin| bin.count).max().unwrap_or(1).max(1);
    let max = max_count as f64;
    let step = super::nice_unit(max / 4.0);
    let top = (max / step).ceil() * step;
    let grid = axis_grid_color(text.theme).to_css();
    let axis = axis_line_color(text.theme).to_css();
    out.push_str("<g class=\"chartex histogram\">\n");
    let ticks = (top / step).floor() as usize;
    for index in 0..=ticks {
        let value = index as f64 * step;
        let y = plot.y + plot.h * (1.0 - (value / top) as f32);
        let color = if index == 0 { &axis } else { &grid };
        let _ = writeln!(
            out,
            "<path class=\"histogram-grid\" d=\"M{:.2},{y:.2} h{:.2}\" stroke=\"{color}\" stroke-width=\"0.6\"/>",
            plot.x, plot.w
        );
        tick_text(
            Point::new(plot.x - 4.0, y),
            "end",
            &fmt_label(value, options.format),
            options.axis_size(presentlib_ir::AxisPos::Left),
            text.theme,
            out,
        );
    }
    let bar_width = plot.w / bins.len() as f32;
    let color = super::accents(text.theme)[0].to_css();
    for (index, bin) in bins.iter().enumerate() {
        let height = plot.h * (bin.count as f64 / top) as f32;
        let x = plot.x + index as f32 * bar_width;
        let y = plot.y + plot.h - height;
        let _ = writeln!(
            out,
            "<rect class=\"histogram-bin\" data-lower=\"{}\" data-upper=\"{}\" data-count=\"{}\" x=\"{x:.2}\" y=\"{y:.2}\" width=\"{:.2}\" height=\"{height:.2}\" fill=\"{color}\" stroke=\"white\" stroke-width=\"0.5\"/>",
            bin.lower,
            bin.upper,
            bin.count,
            (bar_width - 0.5).max(0.0)
        );
        if bin.count > 0 && bar_width >= 13.0 {
            tick_text(
                Point::new(x + bar_width / 2.0, y - 3.0),
                "middle",
                &bin.count.to_string(),
                options.label_size(8.5),
                text.theme,
                out,
            );
        }
    }
    let label_step = bins.len().div_ceil(8).max(1);
    for index in (0..bins.len()).step_by(label_step) {
        let label = trim_number(bins[index].lower);
        tick_text(
            Point::new(plot.x + index as f32 * bar_width, plot.y + plot.h + 12.0),
            "middle",
            &label,
            options.axis_size(presentlib_ir::AxisPos::Bottom),
            text.theme,
            out,
        );
    }
    tick_text(
        Point::new(plot.x + plot.w, plot.y + plot.h + 12.0),
        "middle",
        &trim_number(bins.last().unwrap().upper),
        options.axis_size(presentlib_ir::AxisPos::Bottom),
        text.theme,
        out,
    );
    out.push_str("</g>\n");
}

#[allow(clippy::too_many_lines)]
fn render_box_whisker(
    spec: &ChartExSpec,
    area: Area,
    accents: &[Color; 6],
    options: ChartExOptions<'_>,
    text: &mut ChartText<'_>,
    out: &mut String,
) {
    // Box summaries are generated by Office from the raw observations. The SVG preview
    // uses the same inclusive/exclusive quartile convention and 1.5-IQR whiskers.
    let mut groups = Vec::<(String, Vec<f64>)>::new();
    let mut group_indices = std::collections::HashMap::<String, usize>::new();
    for entry in &spec.entries {
        let index = if let Some(&index) = group_indices.get(&entry.label) {
            index
        } else {
            let index = groups.len();
            group_indices.insert(entry.label.clone(), index);
            groups.push((entry.label.clone(), Vec::new()));
            index
        };
        groups[index].1.push(entry.value);
    }
    if groups.is_empty() {
        return;
    }
    let summaries: Vec<_> = groups
        .iter()
        .filter_map(|(name, values)| box_summary(name, values, spec.quartile_method))
        .collect();
    if summaries.is_empty() {
        return;
    }
    let min = summaries
        .iter()
        .flat_map(|summary| {
            std::iter::once(summary.whisker_low).chain(summary.outliers.iter().copied())
        })
        .fold(f64::INFINITY, f64::min);
    let max = summaries
        .iter()
        .flat_map(|summary| {
            std::iter::once(summary.whisker_high).chain(summary.outliers.iter().copied())
        })
        .fold(f64::NEG_INFINITY, f64::max);
    let span = (max - min).max(1.0);
    let pad = span * 0.08;
    let (bound_min, bound_max) = options.bounds();
    let min = bound_min.unwrap_or(min - pad);
    let max = bound_max.unwrap_or(max + pad);
    let left = 42.0_f32.min(area.w * 0.2);
    let plot = Area {
        x: area.x + left,
        y: area.y + 8.0,
        w: area.w - left - 8.0,
        h: area.h - 34.0,
    };
    if plot.w <= 0.0 || plot.h <= 0.0 {
        return;
    }
    let axis_color = axis_line_color(text.theme).to_css();
    let grid_color = axis_grid_color(text.theme).to_css();
    let color = accents[0].to_css();
    out.push_str("<g class=\"chartex box-whisker\">\n");
    let x_for = |index: usize| plot.x + (index as f32 + 0.5) * plot.w / summaries.len() as f32;
    let y_for = |value: f64| plot.y + plot.h * ((max - value) / (max - min)) as f32;
    let step = options
        .axis
        .and_then(|axis| axis.major_unit)
        .filter(|step| step.is_finite() && *step > 0.0)
        .unwrap_or_else(|| super::nice_unit((max - min) / 5.0));
    let first_tick = (min / step).ceil() * step;
    let last_tick = (max / step).floor() * step;
    if options.axis.is_none_or(|axis| axis.gridlines) {
        let mut value = first_tick;
        while value <= last_tick {
            let y = y_for(value);
            let _ = writeln!(
                out,
                "<path class=\"box-whisker-grid\" d=\"M{:.2},{y:.2} h{:.2}\" stroke=\"{grid_color}\" stroke-width=\"0.6\"/>",
                plot.x, plot.w
            );
            value += step;
        }
    }
    if options.axis.is_none_or(|axis| axis.visible) {
        let mut value = first_tick;
        while value <= last_tick {
            let y = y_for(value);
            tick_text(
                Point::new(plot.x - 4.0, y),
                "end",
                &fmt_label(value, options.format),
                options.axis_size(presentlib_ir::AxisPos::Left),
                text.theme,
                out,
            );
            value += step;
        }
    }
    for (index, summary) in summaries.iter().enumerate() {
        let x = x_for(index);
        let low = y_for(summary.whisker_low);
        let q1 = y_for(summary.q1);
        let median = y_for(summary.median);
        let q3 = y_for(summary.q3);
        let high = y_for(summary.whisker_high);
        let width = (plot.w / summaries.len() as f32 * 0.5).clamp(6.0, 42.0);
        let _ = writeln!(
            out,
            "<path class=\"box-whisker-stem\" d=\"M{x:.2},{high:.2} V{low:.2} M{:.2},{high:.2} h{:.2} M{:.2},{low:.2} h{:.2}\" stroke=\"{axis_color}\" fill=\"none\"/>",
            x - width / 4.0,
            width / 2.0,
            x - width / 4.0,
            width / 2.0
        );
        let _ = writeln!(
            out,
            "<rect class=\"box-whisker-box\" data-sample=\"{}\" data-q1=\"{}\" data-median=\"{}\" data-q3=\"{}\" x=\"{:.2}\" y=\"{q3:.2}\" width=\"{width:.2}\" height=\"{:.2}\" fill=\"{color}\" fill-opacity=\"0.35\" stroke=\"{color}\"/>",
            xml_attr(summary.name),
            summary.q1,
            summary.median,
            summary.q3,
            x - width / 2.0,
            (q1 - q3).abs()
        );
        let _ = writeln!(
            out,
            "<path class=\"box-whisker-median\" d=\"M{:.2},{median:.2} h{width:.2}\" stroke=\"{axis_color}\" stroke-width=\"1.2\"/>",
            x - width / 2.0
        );
        for value in &summary.outliers {
            let y = y_for(*value);
            let _ = writeln!(
                out,
                "<circle class=\"box-whisker-outlier\" data-value=\"{value}\" cx=\"{x:.2}\" cy=\"{y:.2}\" r=\"2.2\" fill=\"{color}\"/>"
            );
        }
        let label_y = plot.y + plot.h + 13.0;
        let _ = writeln!(
            out,
            "<text class=\"box-whisker-sample\" x=\"{x:.2}\" y=\"{label_y:.2}\" text-anchor=\"middle\" font-size=\"9\">{}</text>",
            xml_text(summary.name)
        );
    }
    out.push_str("</g>\n");
}

struct BoxSummary<'a> {
    name: &'a str,
    q1: f64,
    median: f64,
    q3: f64,
    whisker_low: f64,
    whisker_high: f64,
    outliers: Vec<f64>,
}

fn box_summary<'a>(
    name: &'a str,
    values: &[f64],
    method: presentlib_ir::ChartExQuartileMethod,
) -> Option<BoxSummary<'a>> {
    if values.is_empty() || values.iter().any(|value| !value.is_finite()) {
        return None;
    }
    let mut sorted = values.to_vec();
    sorted.sort_by(f64::total_cmp);
    let q1 = quartile(&sorted, 0.25, method);
    let median = quartile(&sorted, 0.5, method);
    let q3 = quartile(&sorted, 0.75, method);
    let iqr = q3 - q1;
    let low_fence = q1 - 1.5 * iqr;
    let high_fence = q3 + 1.5 * iqr;
    let whisker_low = sorted.iter().copied().find(|value| *value >= low_fence)?;
    let whisker_high = sorted
        .iter()
        .copied()
        .rev()
        .find(|value| *value <= high_fence)?;
    Some(BoxSummary {
        name,
        q1,
        median,
        q3,
        whisker_low,
        whisker_high,
        outliers: sorted
            .into_iter()
            .filter(|value| *value < low_fence || *value > high_fence)
            .collect(),
    })
}

fn quartile(sorted: &[f64], fraction: f64, method: presentlib_ir::ChartExQuartileMethod) -> f64 {
    let position = match method {
        presentlib_ir::ChartExQuartileMethod::Inclusive => (sorted.len() - 1) as f64 * fraction,
        presentlib_ir::ChartExQuartileMethod::Exclusive => {
            (sorted.len() + 1) as f64 * fraction - 1.0
        }
    }
    .clamp(0.0, (sorted.len() - 1) as f64);
    let lower = position.floor() as usize;
    let upper = position.ceil() as usize;
    sorted[lower] + (sorted[upper] - sorted[lower]) * (position - lower as f64)
}

fn render_sunburst(
    spec: &ChartExSpec,
    area: Area,
    accents: &[Color; 6],
    options: ChartExOptions<'_>,
    text: &mut ChartText<'_>,
    out: &mut String,
) {
    let root = super::TreemapNode::from_spec(spec);
    let center = (area.x + area.w / 2.0, area.y + area.h / 2.0);
    let radius = (area.w.min(area.h) / 2.0 - 5.0).max(0.0);
    let depth = super::chart_ex_depth(spec).max(1);
    if radius <= 0.0 || root.value <= 0.0 {
        return;
    }
    out.push_str("<g class=\"chartex sunburst\">\n");
    draw_sunburst_level(
        &root,
        0.0,
        std::f64::consts::TAU,
        0,
        depth,
        radius / depth as f32,
        center,
        accents,
        None,
        options,
        text,
        out,
    );
    out.push_str("</g>\n");
}

#[allow(clippy::too_many_arguments)]
fn draw_sunburst_level(
    node: &super::TreemapNode,
    start: f64,
    end: f64,
    depth: usize,
    max_depth: usize,
    ring: f32,
    center: (f32, f32),
    accents: &[Color; 6],
    parent_color: Option<Color>,
    options: ChartExOptions<'_>,
    text: &mut ChartText<'_>,
    out: &mut String,
) {
    if depth >= max_depth || node.value <= 0.0 {
        return;
    }
    let mut children: Vec<_> = node.children.iter().collect();
    children.sort_by_key(|(_, child)| child.order);
    let mut cursor = start;
    let inner = depth as f32 * ring;
    let outer = inner + ring;
    for (name, child) in children.into_iter().filter(|(_, child)| child.value > 0.0) {
        let span = (end - start) * child.value / node.value;
        let next = (cursor + span).min(end);
        let color = super::treemap_color(accents, parent_color, child.order);
        if let Some(path) = sunburst_segment(center, inner, outer, cursor, next) {
            let _ = writeln!(
                out,
                "<path class=\"sunburst-segment\" data-path=\"{}\" data-value=\"{}\" d=\"{path}\" fill=\"{}\" stroke=\"white\" stroke-width=\"0.7\"/>",
                xml_attr(name),
                child.value,
                color.to_css()
            );
            if next - cursor > 0.16 {
                let angle = (cursor + next) / 2.0 - std::f64::consts::FRAC_PI_2;
                let r = (inner + outer) / 2.0;
                let x = center.0 + r * angle.cos() as f32;
                let y = center.1 + r * angle.sin() as f32;
                let label = if options.show_values && child.children.is_empty() {
                    format!("{} · {}", name, fmt_label(child.value, options.format))
                } else {
                    name.clone()
                };
                text.draw_tile_label(
                    &label,
                    (x - ring * 0.4, y - ring * 0.22, ring * 0.8, ring * 0.44),
                    options.label_size(8.0),
                    label_on_fill(color),
                    out,
                );
            }
        }
        draw_sunburst_level(
            child,
            cursor,
            next,
            depth + 1,
            max_depth,
            ring,
            center,
            accents,
            Some(color),
            options,
            text,
            out,
        );
        cursor = next;
    }
}

fn sunburst_segment(
    center: (f32, f32),
    inner: f32,
    outer: f32,
    start: f64,
    end: f64,
) -> Option<String> {
    if end <= start || outer <= inner || end - start >= std::f64::consts::TAU {
        return None;
    }
    let point = |radius: f32, angle: f64| {
        let angle = angle - std::f64::consts::FRAC_PI_2;
        (
            center.0 + radius * angle.cos() as f32,
            center.1 + radius * angle.sin() as f32,
        )
    };
    let (ox1, oy1) = point(outer, start);
    let (ox2, oy2) = point(outer, end);
    let large = u8::from(end - start > std::f64::consts::PI);
    let mut path =
        format!("M{ox1:.2},{oy1:.2} A{outer:.2},{outer:.2} 0 {large},1 {ox2:.2},{oy2:.2}");
    if inner == 0.0 {
        path.push_str(&format!(" L{:.2},{:.2} Z", center.0, center.1));
    } else {
        let (ix2, iy2) = point(inner, end);
        let (ix1, iy1) = point(inner, start);
        path.push_str(&format!(
            " L{ix2:.2},{iy2:.2} A{inner:.2},{inner:.2} 0 {large},0 {ix1:.2},{iy1:.2} Z"
        ));
    }
    Some(path)
}

fn trim_number(value: f64) -> String {
    value.to_string()
}

fn xml_attr(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('"', "&quot;")
        .replace('<', "&lt;")
}

fn xml_text(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

/// Partition siblings into strips, minimizing the worst aspect ratio in each strip.
fn squarify(weights: &[f64], mut area: Area, target_ratio: f64) -> Vec<Area> {
    let mut remaining: f64 = weights.iter().sum();
    let mut tiles = Vec::with_capacity(weights.len());
    let mut start = 0;
    while start < weights.len() && area.w > 0.0 && area.h > 0.0 && remaining > 0.0 {
        let vertical_strip = area.w >= area.h;
        let short = f64::from(area.w.min(area.h));
        let factor = f64::from(area.w) * f64::from(area.h) / remaining;
        let worst = |sum: f64, smallest: f64| {
            let ratio = (sum * factor / short).powi(2) / target_ratio;
            (weights[start] * factor / ratio).max(ratio / (smallest * factor))
        };
        let mut end = start + 1;
        let mut sum = weights[start];
        while let Some(&next) = weights.get(end) {
            if worst(sum + next, next) > worst(sum, weights[end - 1]) {
                break;
            }
            sum += next;
            end += 1;
        }
        let thickness = if vertical_strip { area.w } else { area.h } * (sum / remaining) as f32;
        let mut offset = 0.0;
        for &weight in &weights[start..end] {
            let length = (short * weight / sum) as f32;
            tiles.push(if vertical_strip {
                Area {
                    y: area.y + offset,
                    w: thickness,
                    h: length,
                    ..area
                }
            } else {
                Area {
                    x: area.x + offset,
                    w: length,
                    h: thickness,
                    ..area
                }
            });
            offset += length;
        }
        if vertical_strip {
            area.x += thickness;
            area.w -= thickness;
        } else {
            area.y += thickness;
            area.h -= thickness;
        }
        remaining -= sum;
        start = end;
    }
    tiles
}

impl super::TreemapNode {
    fn draw_children(
        &self,
        area: Area,
        accents: &[Color; 6],
        parent_color: Option<Color>,
        options: ChartExOptions<'_>,
        text: &mut ChartText<'_>,
        out: &mut String,
    ) {
        #[allow(
            clippy::approx_constant,
            reason = "Keep the rounded layout target used by existing previews"
        )]
        const NARROW_TILE_RATIO: f64 = 1.618_034;

        let mut children: Vec<_> = self
            .children
            .iter()
            .filter(|(_, child)| child.value > 0.0)
            .collect();
        children.sort_by(|(_, a), (_, b)| {
            b.value
                .total_cmp(&a.value)
                .then_with(|| a.order.cmp(&b.order))
        });
        let weights: Vec<_> = children.iter().map(|(_, child)| child.value).collect();
        // Wide groups favour square tiles. Narrow groups and the overall chart
        // favour keeping near-equal neighbours in the same strip.
        let target_ratio = if parent_color.is_none() || area.w < area.h {
            NARROW_TILE_RATIO
        } else {
            1.0
        };
        for ((name, child), tile) in
            children
                .into_iter()
                .zip(squarify(&weights, area, target_ratio))
        {
            if tile.w <= 0.0 || tile.h <= 0.0 {
                continue;
            }
            let color = super::treemap_color(accents, parent_color, child.order);
            tile.fill_tile(color, out);
            if child.children.is_empty() {
                let label = if options.show_values {
                    // Wrap before the separator so it stays with the value.
                    format!("{name} ·\u{a0}{}", fmt_label(child.value, options.format))
                } else {
                    name.to_owned()
                };
                text.draw_tile_label(
                    &label,
                    (tile.x, tile.y, tile.w, tile.h),
                    options.label_size(super::TREEMAP_LABEL_FONT_SZ as f32 / 100.0),
                    options
                        .label_color
                        .and_then(|value| text.theme.resolve_color(value))
                        .unwrap_or_else(|| label_on_fill(color)),
                    out,
                );
            } else {
                let header = 20.0_f32.min(tile.h);
                text.draw_tile_label(
                    name,
                    (tile.x, tile.y, tile.w, header),
                    options.label_size(super::TREEMAP_BANNER_FONT_SZ as f32 / 100.0),
                    Color::DEFAULT_TEXT,
                    out,
                );
                if tile.h > header {
                    child.draw_children(
                        Area {
                            y: tile.y + header,
                            h: tile.h - header,
                            ..tile
                        },
                        accents,
                        Some(color),
                        options,
                        text,
                        out,
                    );
                }
            }
        }
    }
}
