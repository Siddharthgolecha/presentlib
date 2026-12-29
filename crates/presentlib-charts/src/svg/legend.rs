//! Chart legend: entries, placement and drawing, matching the `.pptx` legend rule.

use presentlib_ir::text::xml_escape;
use presentlib_ir::{
    ChartKind, ChartSpec, Color, LegendPos, MarkerStyle, SeriesKind, Theme, TrendlineKind,
};

use super::common::{Frame, Point};
use crate::{effective_series_kind, resolve_palette, series_color, series_name};

const FONT_SIZE: f32 = crate::LEGEND_FONT_SZ as f32 / 100.0;
const SWATCH: f32 = 8.0;
const LINE_KEY: f32 = 16.0;
const SWATCH_GAP: f32 = 4.0;
const ENTRY_GAP: f32 = 12.0;
const ROW_HEIGHT: f32 = 14.0;
const EDGE_PAD: f32 = 4.0;
/// Most of a chart's width or height a side legend may take.
const MAX_SIDE_SHARE: f32 = 0.4;

struct Entry {
    label: String,
    color: Color,
    key: Key,
}

enum Key {
    Fill,
    Bubble,
    Line { marker: MarkerStyle, dashed: bool },
}

impl Entry {
    fn key_width(&self) -> f32 {
        match self.key {
            Key::Fill | Key::Bubble => SWATCH,
            Key::Line { .. } => LINE_KEY,
        }
    }

    fn width(&self, size: f32) -> f32 {
        self.key_width() + SWATCH_GAP + text_width(&self.label, size)
    }
}

fn trendline_name(kind: TrendlineKind, series: &str) -> String {
    let kind = match kind {
        TrendlineKind::Linear => "Linear",
        TrendlineKind::Exponential => "Expon.",
        TrendlineKind::Logarithmic => "Log.",
        TrendlineKind::Polynomial(_) => "Poly.",
        TrendlineKind::Power => "Power",
        TrendlineKind::MovingAverage(period) => {
            return format!("{} per. Mov. Avg. ({series})", period.max(2));
        }
    };
    format!("{kind} ({series})")
}

/// Pie and doughnut charts list slices (categories); every other chart lists series and trendlines.
fn entries(spec: &ChartSpec, theme: &Theme) -> Vec<Entry> {
    if matches!(spec.kind, ChartKind::Pie | ChartKind::Doughnut) {
        return spec
            .categories
            .iter()
            .enumerate()
            .map(|(i, name)| Entry {
                label: name.clone(),
                color: resolve_palette(theme, spec.colors.get(i).map(|c| c.as_str()), i),
                key: Key::Fill,
            })
            .collect();
    }
    let mut list = Vec::new();
    for (i, s) in spec.series.iter().enumerate() {
        let base_color = series_color(spec, theme, s, i);
        let line = if spec.uses_combo_plot() {
            effective_series_kind(spec, s) == SeriesKind::Line
        } else {
            spec.kind == ChartKind::Line
                || (spec.kind == ChartKind::Scatter && s.connect_points == Some(true))
        };
        let key = if line {
            Key::Line {
                marker: s.marker.unwrap_or(MarkerStyle::Circle),
                dashed: false,
            }
        } else if spec.kind == ChartKind::Bubble {
            Key::Bubble
        } else {
            Key::Fill
        };
        list.push(Entry {
            label: series_name(s, i),
            color: base_color,
            key,
        });
    }
    let vertical_stack = matches!(spec.legend.pos, LegendPos::Left | LegendPos::Right)
        && matches!(
            spec.kind,
            ChartKind::StackedColumn | ChartKind::StackedColumn100 | ChartKind::StackedArea
        );
    if spec.kind == ChartKind::Bar || vertical_stack {
        list.reverse();
    }
    for (i, s) in spec.series.iter().enumerate() {
        let base_color = series_color(spec, theme, s, i);
        for tl in &s.trendlines {
            let tl_color = tl
                .color
                .as_deref()
                .and_then(|c| theme.resolve_color(c))
                .unwrap_or(base_color);
            let label = tl
                .label
                .clone()
                .unwrap_or_else(|| trendline_name(tl.kind, &series_name(s, i)));
            list.push(Entry {
                label,
                color: tl_color,
                key: Key::Line {
                    marker: MarkerStyle::None,
                    dashed: tl.dashed,
                },
            });
        }
    }
    list
}

fn text_width(label: &str, size: f32) -> f32 {
    label.chars().count() as f32 * (size * 0.55)
}

fn truncate(label: &str, max_width: f32, size: f32) -> String {
    let max_chars = (max_width / (size * 0.55)).floor().max(1.0) as usize;
    if label.chars().count() <= max_chars {
        return label.to_string();
    }
    let kept: String = label.chars().take(max_chars.saturating_sub(1)).collect();
    format!("{kept}…")
}

fn draw_entry(entry: &Entry, label: &str, at: Point, size: f32, theme: &Theme, out: &mut String) {
    let Point { x, y } = at;
    let text = theme.resolve_color("text").unwrap_or(Color::DEFAULT_TEXT);
    let mid_y = y + ROW_HEIGHT * size / FONT_SIZE * 0.5;
    match entry.key {
        Key::Fill => out.push_str(&format!(
            "  <rect x=\"{x:.2}\" y=\"{:.2}\" width=\"{SWATCH:.2}\" height=\"{SWATCH:.2}\" fill=\"{}\"/>\n",
            mid_y - SWATCH * 0.5, entry.color.to_css()
        )),
        Key::Bubble => {
            super::line_area::draw_marker(
                MarkerStyle::Circle,
                Point::new(x + SWATCH * 0.5, mid_y),
                entry.color,
                SWATCH * 0.4,
                out,
            );
        }
        Key::Line { marker, dashed } => {
            let dash = if dashed { " stroke-dasharray=\"3 2\"" } else { "" };
            out.push_str(&format!(
                "  <line x1=\"{x:.2}\" y1=\"{mid_y:.2}\" x2=\"{:.2}\" y2=\"{mid_y:.2}\" stroke=\"{}\" stroke-width=\"1.5\"{dash}/>\n",
                x + LINE_KEY, entry.color.to_css()
            ));
            super::line_area::draw_marker(
                marker,
                Point::new(x + LINE_KEY * 0.5, mid_y),
                entry.color,
                2.5,
                out,
            );
        }
    }
    out.push_str(&format!(
        "  <text x=\"{:.2}\" y=\"{:.2}\" dominant-baseline=\"central\" font-family=\"{}\" font-size=\"{size}\" fill=\"{}\">{}</text>\n",
        x + entry.key_width() + SWATCH_GAP,
        mid_y,
        xml_escape(&theme.body_font),
        text.to_css(),
        xml_escape(label)
    ));
}

/// Greedy left-to-right rows of entries that fit `max_width`.
fn wrap_rows(entries: &[Entry], max_width: f32, size: f32) -> Vec<Vec<usize>> {
    let mut rows = Vec::new();
    let mut current_row = Vec::new();
    let mut used = 0.0;
    for (i, e) in entries.iter().enumerate() {
        let w = e.width(size);
        let needed = if used == 0.0 { w } else { used + ENTRY_GAP + w };
        if needed > max_width && used > 0.0 {
            rows.push(std::mem::take(&mut current_row));
            used = w;
        } else {
            used = needed;
        }
        current_row.push(i);
    }
    if !current_row.is_empty() {
        rows.push(current_row);
    }
    rows
}

/// Draw the legend when the chart has one, and return the frame left for the plot.
pub(super) fn draw_legend(
    spec: &ChartSpec,
    frame: Frame,
    theme: &Theme,
    out: &mut String,
) -> Frame {
    if !crate::show_legend(spec) {
        return frame;
    }
    let entries = entries(spec, theme);
    if entries.is_empty() {
        return frame;
    }
    match spec.legend.pos {
        LegendPos::Top | LegendPos::Bottom => draw_row_legend(spec, &entries, frame, theme, out),
        LegendPos::Left | LegendPos::Right => draw_column_legend(spec, &entries, frame, theme, out),
    }
}

fn draw_row_legend(
    spec: &ChartSpec,
    entries: &[Entry],
    frame: Frame,
    theme: &Theme,
    out: &mut String,
) -> Frame {
    let size = spec.typography.legend_size();
    let row_height = ROW_HEIGHT * size / FONT_SIZE;
    let max_width = (frame.width - 2.0 * EDGE_PAD).max(20.0);
    let rows = wrap_rows(entries, max_width, size);
    let thickness = rows.len() as f32 * row_height + EDGE_PAD * 1.5;
    let top = if spec.legend.pos == LegendPos::Top {
        frame.y
    } else {
        frame.y + frame.height - thickness
    };
    for (r, row) in rows.iter().enumerate() {
        let widths: Vec<f32> = row.iter().map(|&i| entries[i].width(size)).collect();
        let row_width = widths.iter().sum::<f32>() + ENTRY_GAP * (row.len() as f32 - 1.0);
        let mut x = (frame.x + (frame.width - row_width) * 0.5).max(frame.x + EDGE_PAD);
        let y = top + EDGE_PAD * 0.5 + r as f32 * row_height;
        for (&i, w) in row.iter().zip(&widths) {
            draw_entry(
                &entries[i],
                &entries[i].label,
                Point::new(x, y),
                size,
                theme,
                out,
            );
            x += w + ENTRY_GAP;
        }
    }
    if spec.legend.pos == LegendPos::Top {
        Frame {
            y: frame.y + thickness,
            height: frame.height - thickness,
            ..frame
        }
    } else {
        Frame {
            height: frame.height - thickness,
            ..frame
        }
    }
}

fn draw_column_legend(
    spec: &ChartSpec,
    entries: &[Entry],
    frame: Frame,
    theme: &Theme,
    out: &mut String,
) -> Frame {
    let size = spec.typography.legend_size();
    let row_height = ROW_HEIGHT * size / FONT_SIZE;
    let widest = entries
        .iter()
        .map(|entry| entry.width(size))
        .fold(0.0f32, f32::max);
    let thickness = (widest + 2.0 * EDGE_PAD + ENTRY_GAP * 0.5).min(frame.width * MAX_SIDE_SHARE);
    let left = if spec.legend.pos == LegendPos::Left {
        frame.x
    } else {
        frame.x + frame.width - thickness
    };
    let block_height = entries.len() as f32 * row_height;
    let top = (frame.y + (frame.height - block_height) * 0.5).max(frame.y);
    for (i, entry) in entries.iter().enumerate() {
        let label_width = thickness - entry.key_width() - SWATCH_GAP - 2.0 * EDGE_PAD;
        let label = truncate(&entry.label, label_width, size);
        let at = Point::new(left + EDGE_PAD, top + i as f32 * row_height);
        draw_entry(entry, &label, at, size, theme, out);
    }
    if spec.legend.pos == LegendPos::Left {
        Frame {
            x: frame.x + thickness,
            width: frame.width - thickness,
            ..frame
        }
    } else {
        Frame {
            width: frame.width - thickness,
            ..frame
        }
    }
}
