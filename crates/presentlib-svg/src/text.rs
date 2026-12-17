//! Text rendering: paragraphs, bullet lists and rich-span `<tspan>` markup.

use cosmic_text::{Attrs, Buffer, Family, Metrics, Shaping, Style, Weight, Wrap};
use presentlib_ir::text::flatten_bullets;
use presentlib_ir::{BulletItem, BulletMarker, Color, HAlign, RichSpan, TextField, Theme, VAlign};
use presentlib_layout::LayoutNode;
use presentlib_style::{TextDecoration, TextTransform};

use crate::escape::{FontCss, svg_escape};
use crate::renderer::{SlideCtx, SvgRenderer};

/// Font size scale applied to superscript and subscript spans.
const SCRIPT_FONT_SCALE: f32 = 0.72;
/// Baseline offset (fraction of font size) from the top of a text line.
const BASELINE_FRACTION: f32 = 0.85;
/// Minimum line height as a multiple of the font size.
const MIN_LINE_HEIGHT_FACTOR: f32 = presentlib_ir::line_spacing::MIN_LINE_HEIGHT;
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

fn resolve_span_text(span: &RichSpan, sctx: SlideCtx, transform: TextTransform) -> String {
    if let Some(latex) = &span.math {
        return presentlib_math::latex_to_inline_unicode(latex);
    }
    if let Some(field) = span.field {
        return match field {
            TextField::SlideNumber => sctx.slide_num.to_string(),
            TextField::SlideCount => sctx.slide_count.to_string(),
        };
    }
    transform.apply(&span.text)
}

/// Concatenate a paragraph's spans into plain text, remembering each span's byte range.
fn flatten_spans<'a>(
    spans: &'a [RichSpan],
    sctx: SlideCtx,
    transform: TextTransform,
) -> (String, Vec<SpanRange<'a>>) {
    let mut plain = String::new();
    let mut ranges: Vec<SpanRange<'a>> = Vec::with_capacity(spans.len());
    for sp in spans {
        let start = plain.len();
        plain.push_str(&resolve_span_text(sp, sctx, transform));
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
    let font_size = if ln.effective_font_size.is_finite() {
        ln.effective_font_size.clamp(0.5, 2000.0)
    } else {
        12.0
    };
    let lh = ln
        .style
        .line_height_at(font_size)
        .max(font_size * MIN_LINE_HEIGHT_FACTOR);
    if lh.is_finite() {
        lh.clamp(1.0, 4000.0)
    } else {
        font_size * MIN_LINE_HEIGHT_FACTOR
    }
}

fn span_highlight_color(span: &RichSpan, theme: &Theme) -> Option<Color> {
    if let Some(hl) = &span.highlight {
        if hl.eq_ignore_ascii_case("mark") {
            let bg = theme.background;
            let lum = 0.2126 * (bg.r as f32 / 255.0)
                + 0.7152 * (bg.g as f32 / 255.0)
                + 0.0722 * (bg.b as f32 / 255.0);
            return Some(if lum < 0.5 {
                Color::rgb(102, 85, 0)
            } else {
                Color::rgb(255, 243, 163)
            });
        }
        return theme.resolve_color(hl).or(Some(Color::rgb(255, 243, 163)));
    }
    if span.code {
        return Some(
            theme
                .resolve_color("surface")
                .unwrap_or(Color::rgb(240, 242, 245)),
        );
    }
    None
}

fn span_style_attrs(span: &RichSpan, theme: &Theme, font: FontCss<'_>, font_size: f32) -> String {
    let mut attrs = String::new();
    if let Some(b) = span.bold {
        attrs.push_str(if b {
            " font-weight=\"700\""
        } else {
            " font-weight=\"400\""
        });
    }
    if let Some(italic) = span.italic {
        attrs.push_str(if italic {
            " font-style=\"italic\""
        } else {
            " font-style=\"normal\""
        });
    }
    let has_ul = span.underline == Some(true) || span.href.is_some();
    let has_strike = span.strikethrough == Some(true);
    match (has_ul, has_strike) {
        (true, true) => attrs.push_str(" text-decoration=\"underline line-through\""),
        (true, false) => attrs.push_str(" text-decoration=\"underline\""),
        (false, true) => attrs.push_str(" text-decoration=\"line-through\""),
        (false, false) => {}
    }
    if span.code {
        attrs.push_str(&format!(
            " font-family=\"{}\" font-size=\"{:.2}\"",
            font.family(&theme.mono_font),
            (font_size * 0.92).max(6.0)
        ));
    }
    if !span.code {
        if let Some(family) = &span.font_family {
            attrs.push_str(&format!(" font-family=\"{}\"", font.family(family)));
        }
        if let Some(size) = span.font_size
            && !span.subscript
            && !span.superscript
        {
            attrs.push_str(&format!(" font-size=\"{size:.2}\""));
        }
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

fn glyph_font_ranges<'a>(
    run: &cosmic_text::LayoutRun<'_>,
    fonts: &'a cosmic_text::fontdb::Database,
) -> Vec<(std::ops::Range<usize>, &'a str)> {
    let Some(first) = run.glyphs.first() else {
        return Vec::new();
    };
    if run
        .glyphs
        .iter()
        .all(|glyph| glyph.font_id == first.font_id)
    {
        return Vec::new();
    }
    let mut glyphs: Vec<_> = run.glyphs.iter().collect();
    glyphs.sort_unstable_by_key(|glyph| (glyph.start, glyph.end));
    let mut families: Vec<(std::ops::Range<usize>, &str)> = Vec::new();
    for glyph in glyphs {
        let Some(family) = fonts
            .face(glyph.font_id)
            .and_then(|face| face.families.first())
            .map(|(family, _)| family.as_str())
        else {
            continue;
        };
        if let Some((last_range, last_family)) = families.last_mut() {
            if glyph.start < last_range.end {
                continue;
            }
            if *last_family == family {
                last_range.end = glyph.end;
                continue;
            }
        }
        families.push((glyph.start..glyph.end, family));
    }
    families
}

struct LineCluster {
    word: usize,
    text: String,
    x: f32,
    width: f32,
    range: (usize, usize),
}

fn motion_clusters(
    run: &cosmic_text::LayoutRun<'_>,
    plain: &str,
    tracking: f32,
) -> Vec<LineCluster> {
    use unicode_segmentation::UnicodeSegmentation;

    let words: Vec<_> = plain
        .unicode_word_indices()
        .map(|(start, word)| start..start + word.len())
        .collect();
    let mut clusters: Vec<LineCluster> = Vec::new();
    let mut last = None;
    for (index, glyph) in run.glyphs.iter().enumerate() {
        let x = glyph.x + index as f32 * tracking;
        let Some(text) = plain
            .get(glyph.start..glyph.end)
            .filter(|text| !text.trim().is_empty())
        else {
            continue;
        };
        let range = (glyph.start, glyph.end);
        if last == Some(range)
            && let Some(cluster) = clusters.last_mut()
        {
            let right = (cluster.x + cluster.width).max(x + glyph.w);
            cluster.x = cluster.x.min(x);
            cluster.width = right - cluster.x;
            continue;
        }
        let word = words.partition_point(|word| word.end <= glyph.start);
        clusters.push(LineCluster {
            word,
            text: text.into(),
            x,
            width: glyph.w,
            range,
        });
        last = Some(range);
    }
    clusters
}

struct ShapedLine {
    markup: String,
    line_w: f32,
    highlights: Vec<(f32, f32, Color)>,
    clusters: Vec<LineCluster>,
    marked_text: Vec<String>,
    /// Plain text of the line, kept only while a wrap report is collected.
    text: String,
    /// The line continues the one before it after a soft wrap, not after an authored break.
    wrapped: bool,
}

/// What `<tspan>` styling depends on besides the span itself.
#[derive(Clone, Copy)]
struct TspanStyle<'a> {
    ln: &'a LayoutNode,
    theme: &'a Theme,
    font: FontCss<'a>,
    glyph_fonts: &'a [(std::ops::Range<usize>, &'a str)],
}

/// `<tspan>` markup for the part of each span that falls on the line `[line_start, line_end)`.
fn build_line_tspans(
    (line_start, line_end): (usize, usize),
    spans_with_ranges: &[SpanRange<'_>],
    plain: &str,
    TspanStyle {
        ln,
        theme,
        font,
        glyph_fonts,
    }: TspanStyle<'_>,
) -> String {
    let mut out = String::new();
    for (s_start, s_end, span) in spans_with_ranges {
        let lo = line_start.max(*s_start);
        let hi = line_end.min(*s_end);
        if lo >= hi {
            continue;
        }
        let mut attrs = span_style_attrs(span, theme, font, ln.effective_font_size);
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
        let text = if glyph_fonts.is_empty() {
            svg_escape(plain.get(lo..hi).unwrap_or_default())
        } else {
            let mut chunks = String::new();
            let mut at = lo;
            for (range, family) in glyph_fonts {
                let start = lo.max(range.start);
                let end = hi.min(range.end);
                if start >= end {
                    continue;
                }
                chunks.push_str(&svg_escape(plain.get(at..start).unwrap_or_default()));
                chunks.push_str(&format!(
                    "<tspan font-family=\"{}\">{}</tspan>",
                    svg_escape(family),
                    svg_escape(plain.get(start..end).unwrap_or_default())
                ));
                at = end;
            }
            chunks.push_str(&svg_escape(plain.get(at..hi).unwrap_or_default()));
            chunks
        };
        let tspan = wrap_in_tspan(&attrs, &text);
        if let Some(href) = span
            .href
            .as_deref()
            .filter(|href| presentlib_ir::security::safe_hyperlink(href))
        {
            out.push_str(&format!("<a href=\"{}\">{tspan}</a>", svg_escape(href)));
        } else {
            out.push_str(&tspan);
        }
    }
    out
}

fn collect_line_highlights(
    run: &cosmic_text::LayoutRun<'_>,
    spans_with_ranges: &[SpanRange<'_>],
    theme: &Theme,
) -> Vec<(f32, f32, Color)> {
    let mut rects = Vec::new();
    for &(s_start, s_end, span) in spans_with_ranges {
        let Some(clr) = span_highlight_color(span, theme) else {
            continue;
        };
        let mut min_x = f32::INFINITY;
        let mut max_x = f32::NEG_INFINITY;
        for g in run.glyphs {
            if g.end > s_start && g.start < s_end {
                min_x = min_x.min(g.x);
                max_x = max_x.max(g.x + g.w);
            }
        }
        if min_x.is_finite() && max_x > min_x {
            rects.push((min_x, max_x - min_x, clr));
        }
    }
    rects
}

#[derive(Clone, Copy)]
struct LineShapeConfig {
    width: f32,
    wrap: bool,
    italic: bool,
}

fn emit_line_highlights(
    out: &mut String,
    highlights: &[(f32, f32, Color)],
    left_x: f32,
    top_y: f32,
    font_size: f32,
) {
    for &(hx, hw, clr) in highlights {
        out.push_str(&format!(
            "  <rect x=\"{:.2}\" y=\"{:.2}\" width=\"{:.2}\" height=\"{:.2}\" rx=\"2\" fill=\"{}\"/>\n",
            left_x + hx - 1.5,
            top_y,
            hw + 3.0,
            font_size * 1.15,
            clr.to_css()
        ));
    }
}

/// How far to move line tops so glyphs drawn at [`BASELINE_FRACTION`] land on the first baseline
/// PowerPoint uses for this pitch.
fn baseline_shift(line_h: f32, font_size: f32) -> f32 {
    presentlib_ir::line_spacing::first_baseline(line_h, font_size) - font_size * BASELINE_FRACTION
}

fn compute_vertical_start_y(ln: &LayoutNode, inner_h: f32, total_text_h: f32) -> f32 {
    match ln.style.vertical_align {
        VAlign::Middle => {
            ln.rect.y + ln.style.padding.top + ((inner_h - total_text_h) / 2.0).max(0.0)
        }
        VAlign::Bottom => ln.rect.y + ln.style.padding.top + (inner_h - total_text_h).max(0.0),
        VAlign::Top => ln.rect.y + ln.style.padding.top,
    }
}

fn format_bullet_prefix(marker: BulletMarker, idx: usize) -> String {
    match marker {
        BulletMarker::Bullet => "•".to_string(),
        BulletMarker::Dash => "–".to_string(),
        BulletMarker::Number => format!("{}.", idx + 1),
        BulletMarker::None => String::new(),
    }
}

fn configured_bullet(ln: &LayoutNode, index: usize) -> Option<String> {
    use presentlib_ir::OrderedListType;
    let attrs = &ln.node.attrs;
    if let Some(style) = attrs.get("numbering") {
        let kind = match style.as_str() {
            "decimal" | "decimal-paren" => Some(OrderedListType::Decimal),
            "lower-alpha" => Some(OrderedListType::LowerAlpha),
            "upper-alpha" => Some(OrderedListType::UpperAlpha),
            "lower-roman" => Some(OrderedListType::LowerRoman),
            "upper-roman" => Some(OrderedListType::UpperRoman),
            _ => None,
        };
        if let Some(kind) = kind {
            let start = attrs
                .get("numbering-start")
                .and_then(|v| v.parse::<i32>().ok())
                .filter(|n| (1..=32767).contains(n))
                .unwrap_or(1);
            let number = start.saturating_add(index as i32);
            return Some(if style == "decimal-paren" {
                format!("{number})")
            } else {
                presentlib_ir::native_shape::format_ordered_marker(number, kind)
            });
        }
    }
    let mark = attrs.get("bullet-char")?;
    if mark == "none" {
        return Some(String::new());
    }
    (mark.chars().count() == 1 && !mark.chars().any(char::is_control)).then(|| mark.clone())
}

impl SvgRenderer<'_> {
    /// Shape `plain` at `width` and return one markup string per visual line.
    fn shape_lines(
        &mut self,
        ln: &LayoutNode,
        plain: &str,
        ranges: &[SpanRange<'_>],
        config: LineShapeConfig,
    ) -> Vec<ShapedLine> {
        if !ln.effective_font_size.is_finite() || ln.effective_font_size <= 0.0 {
            return Vec::new();
        }
        if !plain.contains(['\n', '\r']) {
            return self.shape_single_line(ln, plain, ranges, config);
        }
        let mut out = Vec::new();
        let mut line_start = 0usize;
        for segment in plain.split('\n') {
            let line_len = segment.strip_suffix('\r').map_or(segment.len(), str::len);
            let line_end = line_start + line_len;
            let line_str = &plain[line_start..line_end];
            if line_str.is_empty() {
                out.push(ShapedLine {
                    markup: String::new(),
                    line_w: 0.0,
                    highlights: Vec::new(),
                    clusters: Vec::new(),
                    marked_text: Vec::new(),
                    text: String::new(),
                    wrapped: false,
                });
            } else {
                let line_ranges: Vec<SpanRange<'_>> = ranges
                    .iter()
                    .filter_map(|&(s_start, s_end, span)| {
                        let lo = s_start.max(line_start);
                        let hi = s_end.min(line_end);
                        (lo < hi).then_some((lo - line_start, hi - line_start, span))
                    })
                    .collect();
                out.extend(self.shape_single_line(ln, line_str, &line_ranges, config));
            }
            line_start += segment.len() + 1;
        }
        out
    }

    fn shape_single_line(
        &mut self,
        ln: &LayoutNode,
        plain: &str,
        ranges: &[SpanRange<'_>],
        config: LineShapeConfig,
    ) -> Vec<ShapedLine> {
        let font_size = ln.effective_font_size.clamp(0.5, 2000.0);
        let lh = line_height(ln);
        let font = self.font_css();
        let family = self.fonts.as_ref().map_or_else(
            || font.shaping_family(&ln.style.font_family),
            |fonts| presentlib_ir::FontResolver::resolve(fonts, &ln.style.font_family).actual,
        );
        let fs = &mut *self.font_system;
        let mut buf = Buffer::new(fs, Metrics::new(font_size, lh));
        buf.set_wrap(
            fs,
            if config.wrap {
                Wrap::WordOrGlyph
            } else {
                Wrap::None
            },
        );
        let width = if config.wrap && ln.style.letter_spacing > 0.01 {
            presentlib_layout::text_wrap_width(config.width)
        } else {
            config.width
        };
        buf.set_size(fs, Some(width), None);
        let mut attrs = Attrs::new()
            .family(Family::Name(&family))
            .weight(Weight(ln.style.font_weight.numeric()));
        if config.italic {
            attrs = attrs.style(Style::Italic);
        } else {
            attrs = attrs.style(Style::Normal);
        }
        if !ranges.is_empty() {
            let spans = ranges.iter().map(|(start, end, span)| {
                (
                    plain.get(*start..*end).unwrap_or_default(),
                    presentlib_layout::rich_span_attrs(span, attrs, lh),
                )
            });
            buf.set_rich_text(fs, spans, attrs, Shaping::Advanced);
        } else {
            buf.set_text(fs, plain, attrs, Shaping::Advanced);
        }
        presentlib_layout::shape_with_tracking(
            &mut buf,
            fs,
            config.wrap.then_some(width),
            ln.style.letter_spacing,
        );
        let capture = self.split_text
            || self
                .motion
                .as_ref()
                .is_some_and(|motion| motion.active.is_some());
        let report = self.wraps.is_some();
        buf.layout_runs()
            .enumerate()
            .map(|(index, run)| {
                let range = run_byte_range(&run);
                let glyph_fonts = glyph_font_ranges(&run, fs.db());
                let style = TspanStyle {
                    ln,
                    theme: self.theme,
                    font,
                    glyph_fonts: &glyph_fonts,
                };
                let clusters = if capture {
                    motion_clusters(&run, plain, ln.style.letter_spacing)
                } else {
                    Vec::new()
                };
                let marked_text = if self.split_text {
                    clusters
                        .iter()
                        .map(|cluster| build_line_tspans(cluster.range, ranges, plain, style))
                        .collect()
                } else {
                    Vec::new()
                };
                ShapedLine {
                    markup: build_line_tspans(range, ranges, plain, style),
                    line_w: presentlib_layout::tracked_line_width(&run, ln.style.letter_spacing),
                    highlights: collect_line_highlights(&run, ranges, self.theme),
                    clusters,
                    marked_text,
                    text: if report {
                        plain.get(range.0..range.1).unwrap_or_default().to_owned()
                    } else {
                        String::new()
                    },
                    wrapped: index > 0,
                }
            })
            .collect()
    }

    /// Add one [`crate::TextWrap`] for each authored line that the shaper wrapped.
    fn record_wraps<'l>(&mut self, ln: &LayoutNode, lines: impl Iterator<Item = &'l ShapedLine>) {
        let mut groups: Vec<Vec<String>> = Vec::new();
        for line in lines {
            match groups.last_mut() {
                Some(group) if line.wrapped => group.push(line.text.trim().to_owned()),
                _ => groups.push(vec![line.text.trim().to_owned()]),
            }
        }
        let slide = self.sctx.slide_num;
        let Some(report) = self.wraps.as_mut() else {
            return;
        };
        report.extend(
            groups
                .into_iter()
                .filter(|group| group.len() > 1)
                .map(|lines| crate::TextWrap {
                    slide,
                    node_id: ln.node.id.clone(),
                    span: ln.node.span,
                    tag: ln.node.tag.clone(),
                    lines,
                }),
        );
    }

    fn shape_paragraph_lines(
        &mut self,
        ln: &LayoutNode,
        paragraphs: &[Vec<RichSpan>],
        inner_w: f32,
        wrap: bool,
    ) -> Vec<ShapedLine> {
        let mut lines = Vec::new();
        let config = LineShapeConfig {
            width: inner_w,
            wrap,
            italic: ln.style.italic,
        };
        for para in paragraphs {
            let (plain, ranges) = flatten_spans(para, self.sctx, ln.style.text_transform);
            if plain.is_empty() {
                lines.push(ShapedLine {
                    markup: String::new(),
                    line_w: 0.0,
                    highlights: Vec::new(),
                    clusters: Vec::new(),
                    marked_text: Vec::new(),
                    text: String::new(),
                    wrapped: false,
                });
                continue;
            }
            lines.extend(self.shape_lines(ln, &plain, &ranges, config));
        }
        lines
    }

    pub(crate) fn emit_paragraphs_svg(
        &mut self,
        ln: &LayoutNode,
        paragraphs: &[Vec<RichSpan>],
        wrap: bool,
    ) {
        let flow = presentlib_ir::native_text::TextFlow::from_attrs(&ln.node.attrs);
        if let Some(angle) = flow.rotation {
            self.emit_rotated_paragraphs(ln, paragraphs, wrap, angle);
            return;
        }

        let font_size = ln.effective_font_size;
        let line_h = line_height(ln);
        let inner_x = ln.rect.x + ln.style.padding.left + flow.margin;
        let inner_h = (ln.rect.height - ln.style.padding.vertical()).max(1.0);
        let inner_w = flow
            .column_width(ln.rect.width - ln.style.padding.horizontal())
            .max(1.0);
        let lines_per_col = flow.lines_per_column(inner_h, line_h);

        let (anchor, text_x) = match ln.style.text_align {
            HAlign::Center => ("middle", inner_x + inner_w / 2.0),
            HAlign::Right => ("end", inner_x + inner_w),
            _ => ("start", inner_x),
        };
        let mut lines = Vec::new();
        for (idx, para) in paragraphs.iter().enumerate() {
            let with_marker = configured_bullet(ln, idx)
                .filter(|marker| !marker.is_empty())
                .map(|marker| {
                    let mut spans = Vec::with_capacity(para.len() + 1);
                    spans.push(RichSpan::plain(format!("{marker} ")));
                    spans.extend_from_slice(para);
                    spans
                });
            let para = with_marker.as_ref().unwrap_or(para);
            lines.extend(
                self.shape_paragraph_lines(ln, std::slice::from_ref(para), inner_w, wrap)
                    .into_iter()
                    .enumerate()
                    .map(|(line, shaped)| (idx, line, shaped)),
            );
        }
        if self.wraps.is_some() {
            self.record_wraps(ln, lines.iter().map(|(_, _, line)| line));
        }
        let total_text_h = presentlib_ir::line_spacing::text_block_height(
            lines.len().min(lines_per_col),
            line_h,
            font_size,
        );
        let start_y =
            compute_vertical_start_y(ln, inner_h, total_text_h) + baseline_shift(line_h, font_size);

        let font_style = if ln.style.italic { "italic" } else { "normal" };
        let extra_text_attrs = text_style_extra_attrs(ln);
        for (i, (paragraph_index, paragraph_line, line)) in lines.iter().enumerate() {
            let column = (i / lines_per_col).min(flow.columns - 1);
            let dx = column as f32 * (inner_w + flow.gap)
                + if *paragraph_line == 0 {
                    flow.indent
                } else {
                    0.0
                };
            let top_y = start_y + ((i - column * lines_per_col) as f32) * line_h;
            let line_left_x = match ln.style.text_align {
                HAlign::Center => inner_x + (inner_w - line.line_w) * 0.5,
                HAlign::Right => inner_x + (inner_w - line.line_w),
                _ => inner_x,
            };
            if self.active_animation {
                self.out
                    .push_str(&format!("<g data-pl-paragraph=\"{paragraph_index}\">"));
            }
            emit_line_highlights(
                &mut self.out,
                &line.highlights,
                line_left_x + dx,
                top_y,
                font_size,
            );
            if let Some(capture) = &mut self.motion {
                let word_base = capture
                    .active
                    .as_ref()
                    .and_then(|object| object.clusters.iter().map(|c| c.word).max())
                    .map_or(0, |last| last + 1);
                for cluster in &line.clusters {
                    capture.push_cluster(crate::playback::TextCluster {
                        text: cluster.text.clone(),
                        word: word_base + cluster.word,
                        bounds: presentlib_layout::Rect {
                            x: line_left_x + dx + cluster.x,
                            y: top_y,
                            width: cluster.width,
                            height: line_h,
                        },
                    });
                }
            }
            let baseline_y = top_y + font_size * BASELINE_FRACTION;
            let style = format!(
                "font-family=\"{}\" font-size=\"{:.2}\" font-weight=\"{}\" font-style=\"{font_style}\" fill=\"{}\"{extra_text_attrs}",
                self.font_css().family(&ln.style.font_family),
                font_size,
                ln.style.font_weight.numeric(),
                ln.style.color.to_css(),
            );
            if self.split_text && !line.marked_text.is_empty() {
                emit_marked_text(
                    &mut self.out,
                    line,
                    (line_left_x + dx, baseline_y),
                    &style,
                    *paragraph_index,
                );
            } else {
                self.out.push_str(&format!(
                    "  <text x=\"{:.2}\" y=\"{baseline_y:.2}\" text-anchor=\"{anchor}\" {style}>{}</text>\n",
                    text_x + dx, line.markup
                ));
            }
            if self.active_animation {
                self.out.push_str("</g>");
            }
        }
    }

    fn emit_rotated_paragraphs(
        &mut self,
        ln: &LayoutNode,
        paragraphs: &[Vec<RichSpan>],
        wrap: bool,
        angle: i32,
    ) {
        let cx = ln.rect.x + ln.rect.width / 2.0;
        let cy = ln.rect.y + ln.rect.height / 2.0;
        let mut rotated = ln.clone();
        rotated.node.attrs.remove("text-writing");
        rotated.rect.x = cx - ln.rect.height / 2.0;
        rotated.rect.y = cy - ln.rect.width / 2.0;
        rotated.rect.width = ln.rect.height;
        rotated.rect.height = ln.rect.width;
        self.out.push_str(&format!(
            r#"<g transform="rotate({angle} {cx:.2} {cy:.2})">"#
        ));
        self.emit_paragraphs_svg(&rotated, paragraphs, wrap);
        self.out.push_str("</g>\n");
    }

    pub(crate) fn emit_bullets_svg(&mut self, ln: &LayoutNode, list: &BulletList<'_>) {
        let mut flat: Vec<(usize, &[RichSpan])> = Vec::new();
        flatten_bullets(list.items, 0, &mut flat);

        let font_size = ln.effective_font_size;
        let line_h = line_height(ln);
        let mut cur_y = ln.rect.y + ln.style.padding.top + baseline_shift(line_h, font_size);
        let base_x = ln.rect.x + ln.style.padding.left;
        let inner_w = (ln.rect.width - ln.style.padding.horizontal()).max(MIN_BULLET_WIDTH_PT);

        for (idx, (depth, spans)) in flat.iter().enumerate() {
            if self.active_animation {
                self.out
                    .push_str(&format!("<g data-pl-paragraph=\"{idx}\">"));
            }
            let point_attr = |key: &str| {
                ln.node
                    .attrs
                    .get(key)
                    .and_then(|value| {
                        value
                            .strip_suffix("pt")
                            .unwrap_or(value)
                            .parse::<f32>()
                            .ok()
                    })
                    .filter(|value| value.is_finite())
            };
            let left_indent =
                point_attr("paragraph-margin").unwrap_or(list.indent_pt * (*depth as f32 + 1.0));
            let bullet_x = if let Some(hanging) = point_attr("hanging-indent") {
                base_x + left_indent - hanging
            } else {
                base_x + (*depth as f32) * list.indent_pt
            };
            let text_x = base_x + left_indent;
            let prefix = configured_bullet(ln, idx)
                .unwrap_or_else(|| format_bullet_prefix(list.marker, idx));
            if !prefix.is_empty() {
                self.out.push_str(&format!(
                    "  <text x=\"{:.2}\" y=\"{:.2}\" font-family=\"{}\" font-size=\"{:.2}\" fill=\"{}\">{}</text>\n",
                    bullet_x,
                    cur_y + font_size * BASELINE_FRACTION,
                    self.font_css().family(&ln.style.font_family),
                    font_size,
                    ln.style.color.to_css(),
                    svg_escape(&prefix)
                ));
            }

            let (plain, ranges) = flatten_spans(spans, self.sctx, ln.style.text_transform);
            let width = (inner_w - left_indent).max(MIN_BULLET_WIDTH_PT);
            let config = LineShapeConfig {
                width,
                wrap: true,
                italic: false,
            };
            let lines = self.shape_lines(ln, &plain, &ranges, config);
            let extra_text_attrs = text_style_extra_attrs(ln);
            for (line_count, line) in lines.iter().enumerate() {
                let top_y = cur_y + (line_count as f32) * line_h;
                emit_line_highlights(&mut self.out, &line.highlights, text_x, top_y, font_size);
                let baseline_y = top_y + font_size * BASELINE_FRACTION;
                let style = format!(
                    "font-family=\"{}\" font-size=\"{:.2}\" font-weight=\"{}\" fill=\"{}\"{extra_text_attrs}",
                    self.font_css().family(&ln.style.font_family),
                    font_size,
                    ln.style.font_weight.numeric(),
                    ln.style.color.to_css(),
                );
                if self.split_text && !line.marked_text.is_empty() {
                    emit_marked_text(&mut self.out, line, (text_x, baseline_y), &style, idx);
                } else {
                    self.out.push_str(&format!(
                        "  <text x=\"{text_x:.2}\" y=\"{baseline_y:.2}\" {style}>{}</text>\n",
                        line.markup
                    ));
                }
            }
            cur_y += (lines.len().max(1) as f32) * line_h + list.item_gap_pt;
            if self.active_animation {
                self.out.push_str("</g>");
            }
        }
    }
}

fn emit_marked_text(
    out: &mut String,
    line: &ShapedLine,
    (left, baseline): (f32, f32),
    style: &str,
    paragraph: usize,
) {
    for (cluster, markup) in line.clusters.iter().zip(&line.marked_text) {
        let x = left + cluster.x;
        out.push_str(&format!(
            "<g data-pl-word=\"{paragraph}:{}\" data-pl-character=\"{paragraph}:{}\"><text x=\"{x:.2}\" y=\"{baseline:.2}\" {style}>{markup}</text></g>",
            cluster.word, cluster.range.0
        ));
    }
}

fn text_style_extra_attrs(ln: &LayoutNode) -> String {
    let mut s = String::new();
    if ln.style.white_space.is_some_and(|space| {
        matches!(
            space,
            presentlib_style::WhiteSpace::Pre | presentlib_style::WhiteSpace::PreWrap
        )
    }) {
        s.push_str(" xml:space=\"preserve\"");
    }
    if ln.style.letter_spacing.abs() > 0.01 {
        s.push_str(&format!(
            " letter-spacing=\"{:.2}\"",
            ln.style.letter_spacing
        ));
    }
    match ln.style.text_decoration {
        TextDecoration::Underline => s.push_str(" text-decoration=\"underline\""),
        TextDecoration::LineThrough => s.push_str(" text-decoration=\"line-through\""),
        TextDecoration::None => {}
    }
    s
}
