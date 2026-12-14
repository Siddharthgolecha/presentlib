//! Chart legend: entries, placement and drawing, matching the `.pptx` legend rule.

use presentlib_ir::text::xml_escape;
use presentlib_ir::{ChartKind, ChartSpec, Color, LegendPos, Theme};

use super::common::Frame;
use crate::{resolve_palette, series_color};

const FONT_SIZE: f32 = 9.0;
const CHAR_WIDTH: f32 = FONT_SIZE * 0.55;
const SWATCH: f32 = 8.0;
const SWATCH_GAP: f32 = 4.0;
const ENTRY_GAP: f32 = 12.0;
const ROW_HEIGHT: f32 = 14.0;
const EDGE_PAD: f32 = 4.0;
/// Most of a chart's width or height a side legend may take.
const MAX_SIDE_SHARE: f32 = 0.4;

struct Entry {
    label: String,
    color: Color,
    dashed_line: bool,
}

/// Whether the `.pptx` chart shows a legend: visible, with several series, trendlines, or pie/doughnut slices.
fn is_shown(spec: &ChartSpec) -> bool {
    let has_trendline = spec.series.iter().any(|s| !s.trendlines.is_empty());
    spec.legend.visible
        && (spec.series.len() > 1
            || has_trendline
            || (matches!(spec.kind, ChartKind::Pie | ChartKind::Doughnut)
                && !spec.categories.is_empty()))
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
                dashed_line: false,
            })
            .collect();
    }
    let mut list = Vec::new();
    for (i, s) in spec.series.iter().enumerate() {
        let base_color = series_color(spec, theme, s, i);
        list.push(Entry {
            label: s.name.clone(),
            color: base_color,
            dashed_line: false,
        });
        for tl in &s.trendlines {
            let tl_color = tl
                .color
                .as_deref()
                .and_then(|c| theme.resolve_color(c))
                .unwrap_or(base_color);
            let label = tl
                .label
                .clone()
                .unwrap_or_else(|| format!("Trendline ({})", s.name));
            list.push(Entry {
                label,
                color: tl_color,
                dashed_line: tl.dashed,
            });
        }
    }
    list
}

fn text_width(label: &str) -> f32 {
    label.chars().count() as f32 * CHAR_WIDTH
}

fn truncate(label: &str, max_width: f32) -> String {
    let max_chars = (max_width / CHAR_WIDTH).floor().max(1.0) as usize;
    if label.chars().count() <= max_chars {
        return label.to_string();
    }
    let kept: String = label.chars().take(max_chars.saturating_sub(1)).collect();
    format!("{kept}…")
}

fn draw_entry(entry: &Entry, label: &str, x: f32, y: f32, theme: &Theme, out: &mut String) {
    let text = theme.resolve_color("text").unwrap_or(Color::DEFAULT_TEXT);
    if entry.dashed_line {
        let mid_y = y + ROW_HEIGHT * 0.5;
        out.push_str(&format!(
            "  <line x1=\"{x:.2}\" y1=\"{mid_y:.2}\" x2=\"{:.2}\" y2=\"{mid_y:.2}\" stroke=\"{}\" stroke-width=\"1.5\" stroke-dasharray=\"3 2\"/>\n",
            x + SWATCH,
            entry.color.to_css()
        ));
    } else {
        out.push_str(&format!(
            "  <rect x=\"{x:.2}\" y=\"{:.2}\" width=\"{SWATCH:.2}\" height=\"{SWATCH:.2}\" fill=\"{}\"/>\n",
            y + (ROW_HEIGHT - SWATCH) * 0.5,
            entry.color.to_css()
        ));
    }
    out.push_str(&format!(
        "  <text x=\"{:.2}\" y=\"{:.2}\" dominant-baseline=\"central\" font-family=\"{}\" font-size=\"{FONT_SIZE}\" fill=\"{}\">{}</text>\n",
        x + SWATCH + SWATCH_GAP,
        y + ROW_HEIGHT * 0.5,
        xml_escape(&theme.body_font),
        text.to_css(),
        xml_escape(label)
    ));
}

/// Greedy left-to-right rows of entries that fit `max_width`.
fn wrap_rows(entries: &[Entry], max_width: f32) -> Vec<Vec<usize>> {
    let entry_width = |e: &Entry| SWATCH + SWATCH_GAP + text_width(&e.label);
    let mut rows = Vec::new();
    let mut current_row = Vec::new();
    let mut used = 0.0;
    for (i, e) in entries.iter().enumerate() {
        let w = entry_width(e);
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
    if !is_shown(spec) {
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
    let max_width = (frame.width - 2.0 * EDGE_PAD).max(20.0);
    let rows = wrap_rows(entries, max_width);
    let thickness = rows.len() as f32 * ROW_HEIGHT + EDGE_PAD * 1.5;
    let top = if spec.legend.pos == LegendPos::Top {
        frame.y
    } else {
        frame.y + frame.height - thickness
    };
    for (r, row) in rows.iter().enumerate() {
        let widths: Vec<f32> = row
            .iter()
            .map(|&i| SWATCH + SWATCH_GAP + text_width(&entries[i].label))
            .collect();
        let row_width = widths.iter().sum::<f32>() + ENTRY_GAP * (row.len() as f32 - 1.0);
        let mut x = (frame.x + (frame.width - row_width) * 0.5).max(frame.x + EDGE_PAD);
        let y = top + EDGE_PAD * 0.5 + r as f32 * ROW_HEIGHT;
        for (&i, w) in row.iter().zip(&widths) {
            draw_entry(&entries[i], &entries[i].label, x, y, theme, out);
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
    let widest = entries
        .iter()
        .map(|e| text_width(&e.label))
        .fold(0.0f32, f32::max);
    let thickness = (SWATCH + SWATCH_GAP + widest + 2.0 * EDGE_PAD + ENTRY_GAP * 0.5)
        .min(frame.width * MAX_SIDE_SHARE);
    let label_width = thickness - SWATCH - SWATCH_GAP - 2.0 * EDGE_PAD;
    let left = if spec.legend.pos == LegendPos::Left {
        frame.x
    } else {
        frame.x + frame.width - thickness
    };
    let block_height = entries.len() as f32 * ROW_HEIGHT;
    let top = (frame.y + (frame.height - block_height) * 0.5).max(frame.y);
    for (i, entry) in entries.iter().enumerate() {
        let label = truncate(&entry.label, label_width);
        draw_entry(
            entry,
            &label,
            left + EDGE_PAD,
            top + i as f32 * ROW_HEIGHT,
            theme,
            out,
        );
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
