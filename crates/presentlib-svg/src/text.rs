//! Text rendering: paragraphs, bullet lists and rich-span `<tspan>` markup.

use cosmic_text::{Attrs, Buffer, Family, Metrics, Shaping, Style, Weight, Wrap};
use presentlib_ir::text::flatten_bullets;
use presentlib_ir::{BulletItem, BulletMarker, HAlign, RichSpan, TextField, Theme, VAlign};
use presentlib_layout::LayoutNode;

use crate::escape::svg_escape;
use crate::renderer::{SlideCtx, SvgRenderer};

/// Font size scale applied to superscript and subscript spans.
const SCRIPT_FONT_SCALE: f32 = 0.72;
/// Baseline offset (fraction of font size) from the top of a text line.
const BASELINE_FRACTION: f32 = 0.85;
/// Minimum line height as a multiple of the font size.
const MIN_LINE_HEIGHT_FACTOR: f32 = 1.05;
/// Narrowest wrapping width (pt) used for bullet text.
const MIN_BULLET_WIDTH_PT: f32 = 20.0;

/// A bullet list node's content and presentation.
pub(crate) struct BulletList<'a> {
    pub items: &'a [BulletItem],
    pub marker: BulletMarker,
    pub indent_pt: f32,
    pub item_gap_pt: f32,
}

/// A span's byte range within its paragraph's plain text.
type SpanRange<'a> = (usize, usize, &'a RichSpan);

fn resolve_span_text(span: &RichSpan, sctx: SlideCtx) -> String {
    if let Some(latex) = &span.math {
        return presentlib_math::latex_to_inline_unicode(latex);
    }
    if let Some(field) = span.field {
        return match field {
            TextField::SlideNumber => sctx.slide_num.to_string(),
            TextField::SlideCount => sctx.slide_count.to_string(),
        };
    }
    span.text.clone()
}

/// Concatenate a paragraph's spans into plain text, remembering each span's byte range.
fn flatten_spans<'a>(spans: &'a [RichSpan], sctx: SlideCtx) -> (String, Vec<SpanRange<'a>>) {
    let mut plain = String::new();
    let mut ranges: Vec<SpanRange<'a>> = Vec::with_capacity(spans.len());
    for sp in spans {
        let start = plain.len();
        plain.push_str(&resolve_span_text(sp, sctx));
        ranges.push((start, plain.len(), sp));
    }
    (plain, ranges)
}

fn run_byte_range(run: &cosmic_text::LayoutRun<'_>) -> (usize, usize) {
    if run.glyphs.is_empty() {
        return (0, 0);
    }
    let start = run.glyphs.iter().map(|g| g.start).min().unwrap_or(0);
    let end = run.glyphs.iter().map(|g| g.end).max().unwrap_or(0);
    let start = start.min(run.text.len());
    let mut end = end.min(run.text.len()).max(start);
    while end > start && run.text.as_bytes()[end - 1].is_ascii_whitespace() {
        end -= 1;
    }
    (start, end)
}

fn line_height(ln: &LayoutNode) -> f32 {
    let font_size = ln.effective_font_size;
    (font_size * ln.style.line_height).max(font_size * MIN_LINE_HEIGHT_FACTOR)
}

fn span_style_attrs(span: &RichSpan, theme: &Theme) -> String {
    let mut attrs = String::new();
    if let Some(b) = span.bold {
        attrs.push_str(if b {
            " font-weight=\"700\""
        } else {
            " font-weight=\"400\""
        });
    }
    if span.italic == Some(true) {
        attrs.push_str(" font-style=\"italic\"");
    }
    if span.underline == Some(true) || span.href.is_some() {
        attrs.push_str(" text-decoration=\"underline\"");
    }
    if let Some(c) = span.color.as_deref().and_then(|t| theme.resolve_color(t)) {
        attrs.push_str(&format!(" fill=\"{}\"", c.to_css()));
    } else if span.href.is_some()
        && let Some(p) = theme.resolve_color("primary")
    {
        attrs.push_str(&format!(" fill=\"{}\"", p.to_css()));
    }
    attrs
}

fn script_shift_attrs(span: &RichSpan, font_size: f32) -> Option<String> {
    let shift = if span.superscript {
        "super"
    } else if span.subscript {
        "sub"
    } else {
        return None;
    };
    Some(format!(
        " baseline-shift=\"{shift}\" font-size=\"{:.2}\"",
        font_size * SCRIPT_FONT_SCALE
    ))
}

fn wrap_in_tspan(attrs: &str, inner: &str) -> String {
    if attrs.is_empty() {
        inner.to_string()
    } else {
        format!("<tspan{attrs}>{inner}</tspan>")
    }
}

/// `<tspan>` markup for the part of each span that falls on the line `[line_start, line_end)`.
fn build_line_tspans(
    line_start: usize,
    line_end: usize,
    spans_with_ranges: &[SpanRange<'_>],
    plain: &str,
    ln: &LayoutNode,
    theme: &Theme,
) -> String {
    let mut out = String::new();
    for (s_start, s_end, span) in spans_with_ranges {
        let lo = line_start.max(*s_start);
        let hi = line_end.min(*s_end);
        if lo >= hi {
            continue;
        }
        let mut attrs = span_style_attrs(span, theme);
        if let Some(latex) = &span.math
            && lo == *s_start
            && hi == *s_end
        {
            let math_markup =
                presentlib_math::latex_to_inline_svg_tspans(latex, ln.effective_font_size);
            out.push_str(&wrap_in_tspan(&attrs, &math_markup));
            continue;
        }
        if span.italic.is_none() && span.math.is_some() {
            attrs.push_str(" font-style=\"italic\"");
        }
        if let Some(shift) = script_shift_attrs(span, ln.effective_font_size) {
            attrs.push_str(&shift);
        }
        out.push_str(&wrap_in_tspan(&attrs, &svg_escape(&plain[lo..hi])));
    }
    out
}

impl SvgRenderer<'_> {
    /// Shape `plain` at `width` and return one markup string per visual line.
    fn shape_lines(
        &mut self,
        ln: &LayoutNode,
        plain: &str,
        ranges: &[SpanRange<'_>],
        width: f32,
        wrap: bool,
        italic: bool,
    ) -> Vec<String> {
        let font_size = ln.effective_font_size;
        let fs = &mut *self.font_system;
        let mut buf = Buffer::new(fs, Metrics::new(font_size, line_height(ln)));
        buf.set_wrap(fs, if wrap { Wrap::WordOrGlyph } else { Wrap::None });
        buf.set_size(fs, Some(width), None);
        let mut attrs = Attrs::new()
            .family(Family::Name(&ln.style.font_family))
            .weight(Weight(ln.style.font_weight.numeric()));
        if italic {
            attrs = attrs.style(Style::Italic);
        } else {
            attrs = attrs.style(Style::Normal);
        }
        buf.set_text(fs, plain, attrs, Shaping::Advanced);
        buf.shape_until_scroll(fs, false);
        buf.layout_runs()
            .map(|run| {
                let (ls, le) = run_byte_range(&run);
                build_line_tspans(ls, le, ranges, plain, ln, self.theme)
            })
            .collect()
    }

    pub(crate) fn emit_paragraphs_svg(
        &mut self,
        ln: &LayoutNode,
        paragraphs: &[Vec<RichSpan>],
        wrap: bool,
    ) {
        let font_size = ln.effective_font_size;
        let line_h = line_height(ln);
        let inner_x = ln.rect.x + ln.style.padding.left;
        let inner_w = (ln.rect.width - ln.style.padding.horizontal()).max(1.0);
        let inner_h = (ln.rect.height - ln.style.padding.vertical()).max(1.0);

        let (anchor, text_x) = match ln.style.text_align {
            HAlign::Center => ("middle", inner_x + inner_w / 2.0),
            HAlign::Right => ("end", inner_x + inner_w),
            _ => ("start", inner_x),
        };

        let mut lines: Vec<String> = Vec::new();
        for para in paragraphs {
            let (plain, ranges) = flatten_spans(para, self.sctx);
            if plain.is_empty() {
                lines.push(String::new());
                continue;
            }
            lines.extend(self.shape_lines(ln, &plain, &ranges, inner_w, wrap, ln.style.italic));
        }

        let total_text_h = lines.len() as f32 * line_h;
        let start_y = match ln.style.vertical_align {
            VAlign::Middle => {
                ln.rect.y + ln.style.padding.top + ((inner_h - total_text_h) / 2.0).max(0.0)
            }
            VAlign::Bottom => ln.rect.y + ln.style.padding.top + (inner_h - total_text_h).max(0.0),
            VAlign::Top => ln.rect.y + ln.style.padding.top,
        };

        let font_style = if ln.style.italic { "italic" } else { "normal" };
        for (i, line_markup) in lines.iter().enumerate() {
            let baseline_y = start_y + (i as f32) * line_h + font_size * BASELINE_FRACTION;
            self.out.push_str(&format!(
                "  <text x=\"{:.2}\" y=\"{:.2}\" text-anchor=\"{anchor}\" font-family=\"{}\" font-size=\"{:.2}\" font-weight=\"{}\" font-style=\"{font_style}\" fill=\"{}\">{line_markup}</text>\n",
                text_x,
                baseline_y,
                svg_escape(&ln.style.font_family),
                font_size,
                ln.style.font_weight.numeric(),
                ln.style.color.to_css()
            ));
        }
    }

    pub(crate) fn emit_bullets_svg(&mut self, ln: &LayoutNode, list: &BulletList<'_>) {
        let mut flat: Vec<(usize, &[RichSpan])> = Vec::new();
        flatten_bullets(list.items, 0, &mut flat);

        let font_size = ln.effective_font_size;
        let line_h = line_height(ln);
        let mut cur_y = ln.rect.y + ln.style.padding.top;
        let base_x = ln.rect.x + ln.style.padding.left;
        let inner_w = (ln.rect.width - ln.style.padding.horizontal()).max(MIN_BULLET_WIDTH_PT);

        for (idx, (depth, spans)) in flat.iter().enumerate() {
            let left_indent = list.indent_pt * (*depth as f32 + 1.0);
            let bullet_x = base_x + (*depth as f32) * list.indent_pt;
            let text_x = base_x + left_indent;
            let prefix = match list.marker {
                BulletMarker::Bullet => "•".to_string(),
                BulletMarker::Dash => "–".to_string(),
                BulletMarker::Number => format!("{}.", idx + 1),
                BulletMarker::None => String::new(),
            };
            if !prefix.is_empty() {
                self.out.push_str(&format!(
                    "  <text x=\"{:.2}\" y=\"{:.2}\" font-family=\"{}\" font-size=\"{:.2}\" fill=\"{}\">{}</text>\n",
                    bullet_x,
                    cur_y + font_size * BASELINE_FRACTION,
                    svg_escape(&ln.style.font_family),
                    font_size,
                    ln.style.color.to_css(),
                    svg_escape(&prefix)
                ));
            }

            let (plain, ranges) = flatten_spans(spans, self.sctx);
            let width = (inner_w - left_indent).max(MIN_BULLET_WIDTH_PT);
            let lines = self.shape_lines(ln, &plain, &ranges, width, true, false);
            for (line_count, line_markup) in lines.iter().enumerate() {
                let baseline_y =
                    cur_y + (line_count as f32) * line_h + font_size * BASELINE_FRACTION;
                self.out.push_str(&format!(
                    "  <text x=\"{:.2}\" y=\"{:.2}\" font-family=\"{}\" font-size=\"{:.2}\" font-weight=\"{}\" fill=\"{}\">{line_markup}</text>\n",
                    text_x,
                    baseline_y,
                    svg_escape(&ln.style.font_family),
                    font_size,
                    ln.style.font_weight.numeric(),
                    ln.style.color.to_css()
                ));
            }
            cur_y += (lines.len().max(1) as f32) * line_h + list.item_gap_pt;
        }
    }
}
