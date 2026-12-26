use std::borrow::Cow;
use std::cell::RefCell;
use std::fmt::Write;

use cosmic_text::{Attrs, Buffer, Family, FontSystem, Metrics, Shaping, Wrap};
use presentlib_ir::{Color, Theme, text::xml_escape};

use super::common::{Frame, Point};

pub(crate) const SMALL_FONT: f32 = 8.5;
const DATA_LABEL_SIZE: f32 = crate::DATA_LABEL_FONT_PT as f32;
const DATA_LABEL_LINE_HEIGHT: f32 = 12.0;
const MIN_TICK_SIZE: f32 = 8.0;
const TICK_GAP: f32 = 2.0;

thread_local! {
    static FALLBACK_FONTS: RefCell<FontSystem> =
        RefCell::new(presentlib_fonts::bundled_font_system());
}

pub(crate) struct ChartText<'a> {
    pub(crate) theme: &'a Theme,
    pub(crate) fonts: Option<&'a mut FontSystem>,
    pub(crate) data_label_size: f32,
    pub(crate) category_size: f32,
    pub(crate) min_tick_size: f32,
}

#[derive(Clone, Copy)]
pub(super) enum LabelAnchor {
    Left,
    Middle,
    Right,
    Above,
}

impl<'fonts> ChartText<'fonts> {
    pub(crate) fn new(
        theme: &'fonts Theme,
        fonts: Option<&'fonts mut FontSystem>,
        spec: Option<&presentlib_ir::ChartSpec>,
    ) -> Self {
        let category_size = spec.map_or(10.0, presentlib_ir::ChartSpec::category_font_size);
        let min_tick_size = spec.map_or(MIN_TICK_SIZE, |spec| {
            if spec.typography.chart_pt.is_some()
                || spec.typography.axes_pt.iter().any(Option::is_some)
            {
                category_size
            } else {
                MIN_TICK_SIZE * spec.typography.scale
            }
        });
        Self {
            theme,
            fonts,
            data_label_size: spec.map_or(DATA_LABEL_SIZE, |spec| spec.typography.label_size()),
            category_size,
            min_tick_size,
        }
    }

    pub(super) fn draw_data_label(
        &mut self,
        value: &str,
        at: Point,
        anchor: LabelAnchor,
        frame: Frame,
        color: Color,
        out: &mut String,
    ) {
        self.draw_chart_label(value, at, anchor, frame, (color, self.data_label_size), out);
    }

    pub(super) fn draw_chart_label(
        &mut self,
        value: &str,
        at: Point,
        anchor: LabelAnchor,
        frame: Frame,
        (color, size): (Color, f32),
        out: &mut String,
    ) {
        let line_height = DATA_LABEL_LINE_HEIGHT * size / DATA_LABEL_SIZE;
        let value = value.split_ascii_whitespace().collect::<Vec<_>>().join(" ");
        if value.is_empty() || frame.width <= 0.0 || frame.height <= 0.0 {
            return;
        }
        // Native labels wrap within roughly 18% of the chart width in PowerPoint for Mac.
        let wrap_width = (frame.width * 0.18).max(size).min(frame.width);
        let mut layout = |width| {
            let mut lines = Vec::new();
            let width = self.layout(&value, size, Some(width), |buffer| {
                let mut widest = 0.0f32;
                for run in buffer.layout_runs() {
                    let start = run.glyphs.iter().map(|glyph| glyph.start).min();
                    let end = run.glyphs.iter().map(|glyph| glyph.end).max();
                    if let Some((start, end)) = start.zip(end) {
                        lines.push((start, end));
                        widest = widest.max(run.line_w);
                    }
                }
                widest
            });
            (lines, width)
        };
        let (mut lines, mut width) = layout(wrap_width);
        if lines.len() as f32 * line_height > frame.height {
            (lines, width) = layout(frame.width);
        }
        if lines.is_empty() {
            return;
        }

        let (offset, align) = match anchor {
            LabelAnchor::Left => (0.0, "start"),
            LabelAnchor::Middle | LabelAnchor::Above => (width * 0.5, "middle"),
            LabelAnchor::Right => (width, "end"),
        };
        let margin = ((frame.width - width) * 0.5).clamp(0.0, 4.0);
        let min_x = frame.x + margin;
        let max_x = (frame.x + frame.width - width - margin).max(min_x);
        let left = (at.x - offset).clamp(min_x, max_x);
        let line_offset = (lines.len() - 1) as f32 * line_height * 0.5;
        let min_y = frame.y + size * 0.5;
        let max_y = (frame.y + frame.height - size * 0.5 - 2.0 * line_offset).max(min_y);
        let center_y = if matches!(anchor, LabelAnchor::Above) {
            at.y - line_offset
        } else {
            at.y
        };
        let first_y = (center_y - line_offset).clamp(min_y, max_y);
        let (x, align) = if lines.len() > 1 {
            (left + width * 0.5, "middle")
        } else {
            (left + offset, align)
        };
        let _ = write!(
            out,
            "  <text x=\"{x:.2}\" y=\"{first_y:.2}\" text-anchor=\"{align}\" dominant-baseline=\"central\" font-family=\"{}\" font-size=\"{size}\" fill=\"{}\">",
            xml_escape(&self.theme.body_font),
            color.to_css(),
        );
        if lines.len() == 1 {
            out.push_str(&xml_escape(&value));
        } else {
            for (index, (start, end)) in lines.into_iter().enumerate() {
                let y = first_y + index as f32 * line_height;
                let _ = write!(
                    out,
                    "<tspan x=\"{x:.2}\" y=\"{y:.2}\">{}</tspan>",
                    xml_escape(value[start..end].trim_matches(' ')),
                );
            }
        }
        out.push_str("</text>\n");
    }

    pub(crate) fn draw(
        &mut self,
        value: &str,
        center: (f32, f32),
        width: f32,
        size: f32,
        color: Color,
        out: &mut String,
    ) {
        if value.is_empty() || width <= 0.0 || size <= 0.0 {
            return;
        }
        // SVG collapses whitespace in these single-line labels.
        let value = value.split_ascii_whitespace().collect::<Vec<_>>().join(" ");
        if value.is_empty() {
            return;
        }
        let natural_width = self.natural_width(&value, size);
        let size = if natural_width > width {
            size * width / natural_width
        } else {
            size
        };
        let (x, y) = center;
        let _ = writeln!(
            out,
            "    <text x=\"{x:.2}\" y=\"{y:.2}\" text-anchor=\"middle\" dominant-baseline=\"central\" font-family=\"{}\" font-size=\"{size:.3}\" fill=\"{}\">{}</text>",
            xml_escape(&self.theme.body_font),
            color.to_css(),
            xml_escape(&value),
        );
    }

    /// Treemap labels keep their font size and wrap inside the tile.
    pub(crate) fn draw_tile_label(
        &mut self,
        value: &str,
        (x, y, width, height): (f32, f32, f32, f32),
        size: f32,
        color: Color,
        out: &mut String,
    ) {
        let inset = 3.0;
        let pitch = size * 1.15;
        let available_width = width - 2.0 * inset;
        let max_lines = ((height - 2.0 * inset) / pitch) as usize;
        if available_width < size || max_lines == 0 {
            return;
        }
        let lines = self.layout(value, size, Some(available_width), |buffer| {
            buffer
                .layout_runs()
                .take(max_lines)
                .filter_map(|run| {
                    let start = run.glyphs.iter().map(|glyph| glyph.start).min()?;
                    let end = run.glyphs.iter().map(|glyph| glyph.end).max()?;
                    (run.line_w <= available_width).then(|| run.text[start..end].trim())
                })
                .map(str::to_owned)
                .collect::<Vec<_>>()
        });
        let x = x + inset;
        let top = y + height - inset - pitch * lines.len() as f32;
        for (i, line) in lines.iter().enumerate() {
            let y = top + pitch * (i as f32 + 0.5);
            let _ = writeln!(
                out,
                "    <text x=\"{x:.2}\" y=\"{y:.2}\" dominant-baseline=\"central\" font-family=\"{}\" font-size=\"{size}\" fill=\"{}\">{}</text>",
                xml_escape(&self.theme.body_font),
                color.to_css(),
                xml_escape(line),
            );
        }
    }

    /// Fit category labels using their actual neighbours. An automatic interval is
    /// uniform in category order, including when empty labels appear in the data.
    pub(super) fn draw_horizontal_ticks(
        &mut self,
        ticks: &[(f32, &str)],
        edges: (f32, f32),
        y: f32,
        interval: Option<usize>,
        uniform: bool,
        out: &mut String,
    ) {
        // A uniform axis can overhang its endpoint slightly. Only neighbouring ticks
        // constrain the point size, as they would on the native chart.
        let edges = if uniform {
            (f32::NEG_INFINITY, f32::INFINITY)
        } else {
            edges
        };
        let interval = interval.unwrap_or_else(|| self.automatic_tick_interval(ticks, edges));
        let ticks: Vec<_> = ticks
            .iter()
            .copied()
            .step_by(interval)
            .filter(|(_, label)| !label.is_empty())
            .collect();
        let font_size = if uniform {
            self.uniform_tick_size(&ticks)
        } else {
            self.category_size
        };
        let widths = self.horizontal_tick_widths(&ticks, edges, font_size);
        let muted = self
            .theme
            .resolve_color("muted")
            .unwrap_or(Color::DEFAULT_MUTED);
        for ((x, label), width) in ticks.into_iter().zip(widths) {
            let (label, size) = if uniform {
                (
                    self.abbreviate_tick(label, font_size, width),
                    font_size.to_string(),
                )
            } else {
                self.fit_tick(label, font_size, width)
            };
            let _ = writeln!(
                out,
                "  <text x=\"{x:.2}\" y=\"{y:.2}\" text-anchor=\"middle\" font-family=\"{}\" font-size=\"{size}\" fill=\"{}\">{}</text>",
                xml_escape(&self.theme.body_font),
                muted.to_css(),
                xml_escape(&label)
            );
        }
    }

    fn uniform_tick_size(&mut self, ticks: &[(f32, &str)]) -> f32 {
        let widths: Vec<f32> = ticks
            .iter()
            .map(|(_, label)| self.natural_width(label, self.category_size))
            .collect();
        let size = ticks.windows(2).zip(widths.windows(2)).fold(
            self.category_size,
            |size, (pair, widths)| {
                let space = ((pair[1].0 - pair[0].0).abs() - TICK_GAP).max(0.5);
                size.min(self.category_size * 2.0 * space / (widths[0] + widths[1]))
            },
        );
        // Round down so fitting does not shave an extra fraction off a single label.
        ((size * 100.0).floor() / 100.0).max(self.min_tick_size)
    }

    fn automatic_tick_interval(&mut self, ticks: &[(f32, &str)], edges: (f32, f32)) -> usize {
        let labels: Vec<_> = ticks
            .iter()
            .map(|&(x, label)| {
                (!label.is_empty()).then(|| {
                    let width = self.natural_width(label, self.category_size) * self.min_tick_size
                        / self.category_size;
                    (x, width.min(edge_width(x, edges)) / 2.0)
                })
            })
            .collect();
        (1..=labels.len())
            .find(|&interval| {
                let mut previous = None;
                for &(x, half) in labels.iter().step_by(interval).flatten() {
                    if let Some((last_x, last_half)) = previous
                        && f32::abs(x - last_x) + 0.05 < half + last_half + TICK_GAP
                    {
                        return false;
                    }
                    previous = Some((x, half));
                }
                true
            })
            .unwrap_or(1)
    }

    /// Adjacent ticks can share space when one label is shorter.
    pub(super) fn horizontal_tick_widths(
        &mut self,
        ticks: &[(f32, &str)],
        edges: (f32, f32),
        size: f32,
    ) -> Vec<f32> {
        let widths: Vec<_> = ticks
            .iter()
            .map(|&(x, label)| self.natural_width(label, size).min(edge_width(x, edges)))
            .collect();
        let mut budgets = widths.clone();
        for i in 0..ticks.len().saturating_sub(1) {
            let spacing = (ticks[i + 1].0 - ticks[i].0).abs();
            let room = 2.0 * (spacing - TICK_GAP).max(0.5);
            let total = widths[i] + widths[i + 1];
            if total > room {
                let scale = room / total;
                budgets[i] = budgets[i].min(widths[i] * scale);
                budgets[i + 1] = budgets[i + 1].min(widths[i + 1] * scale);
            }
        }
        budgets
    }

    /// Preserve the default tick size when it fits. Abbreviate before the text gets too small.
    pub(super) fn fit_tick<'a>(
        &mut self,
        value: &'a str,
        size: f32,
        width: f32,
    ) -> (Cow<'a, str>, String) {
        let natural = self.natural_width(value, size);
        if natural <= width + 0.05 {
            return (Cow::Borrowed(value), size.to_string());
        }
        let fitted = size * width / natural;
        let readable = size.min(self.min_tick_size);
        if fitted >= readable {
            return (Cow::Borrowed(value), format!("{fitted:.2}"));
        }
        (
            self.abbreviate_tick(value, readable, width),
            readable.to_string(),
        )
    }

    pub(super) fn abbreviate_tick<'a>(
        &mut self,
        value: &'a str,
        size: f32,
        width: f32,
    ) -> Cow<'a, str> {
        if self.natural_width(value, size) <= width + 0.05 {
            return Cow::Borrowed(value);
        }
        if self.natural_width("…", size) > width {
            return Cow::Borrowed("");
        }
        let ends: Vec<_> = value.char_indices().map(|(byte, _)| byte).collect();
        let count = ends.partition_point(|&byte| {
            let label = format!("{}…", value[..byte].trim_end());
            self.natural_width(&label, size) <= width
        });
        let end = ends[count.saturating_sub(1)];
        Cow::Owned(format!("{}…", value[..end].trim_end()))
    }

    /// Measure a category label in the same face used to draw it.
    pub(crate) fn natural_width(&mut self, value: &str, size: f32) -> f32 {
        self.layout(value, size, None, |buffer| {
            buffer
                .layout_runs()
                .map(|run| run.line_w)
                .fold(0.0, f32::max)
        })
    }

    fn layout<T>(
        &mut self,
        value: &str,
        size: f32,
        wrap_width: Option<f32>,
        read: impl FnOnce(&Buffer) -> T,
    ) -> T {
        let family = self
            .theme
            .body_font
            .split(',')
            .next()
            .unwrap_or("sans-serif");
        let family = family.trim().trim_matches(['\'', '"']);
        let measure = |fonts: &mut FontSystem| {
            let mut buffer = Buffer::new(fonts, Metrics::new(size, size));
            if let Some(width) = wrap_width {
                buffer.set_wrap(fonts, Wrap::WordOrGlyph);
                buffer.set_size(fonts, Some(width), None);
            }
            buffer.set_text(
                fonts,
                value,
                Attrs::new().family(Family::Name(family)),
                Shaping::Advanced,
            );
            read(&buffer)
        };
        match self.fonts.as_deref_mut() {
            Some(fonts) => measure(fonts),
            None => FALLBACK_FONTS.with(|fonts| measure(&mut fonts.borrow_mut())),
        }
    }
}

fn edge_width(x: f32, edges: (f32, f32)) -> f32 {
    (2.0 * (x - edges.0).min(edges.1 - x)).max(1.0)
}
