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
