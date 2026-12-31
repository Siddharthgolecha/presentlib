//! Text rendering: paragraphs, bullet lists and rich-span `<tspan>` markup.

use cosmic_text::{Attrs, Buffer, Family, Metrics, Shaping, Style, Weight, Wrap};
use presentlib_ir::text::flatten_list_items;
use presentlib_ir::text::{inline_code_font_size, span_highlight_color};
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
    pub start: i32,
    pub reversed: bool,
    pub list_type: presentlib_ir::OrderedListType,
}

/// A span's byte range within its paragraph's plain text.
type SpanRange<'a> = (usize, usize, &'a RichSpan);

fn set_line_text(
    buffer: &mut Buffer,
    font_system: &mut cosmic_text::FontSystem,
    plain: &str,
    ranges: &[SpanRange<'_>],
    attrs: Attrs<'_>,
    metrics: Metrics,
) {
    if ranges.is_empty() {
        buffer.set_text(font_system, plain, attrs, Shaping::Advanced);
    } else {
        let spans = ranges.iter().map(|(start, end, span)| {
            (
                plain.get(*start..*end).unwrap_or_default(),
                presentlib_layout::rich_span_attrs(span, attrs, metrics),
            )
        });
        buffer.set_rich_text(font_system, spans, attrs, Shaping::Advanced);
    }
}

fn resolve_span_text(span: &RichSpan, sctx: SlideCtx, transform: TextTransform) -> String {
    if let Some(latex) = &span.math {
        return presentlib_math::inline_math_for_shaping(latex);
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
    let lh = ln.style.line_height_at(font_size);
    if lh.is_finite() {
        lh.clamp(0.01, 4000.0)
    } else {
        font_size * MIN_LINE_HEIGHT_FACTOR
    }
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
            inline_code_font_size(font_size)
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
    for (index, glyph) in glyphs.iter().enumerate() {
        // Keep neutral spaces in the neighbouring script's font so the rasterizer
        // can shape a continuous RTL run across word boundaries.
        let font_id = if run.rtl
            && run
                .text
                .get(glyph.start..glyph.end)
                .is_some_and(|text| text.chars().all(char::is_whitespace))
        {
            index
                .checked_sub(1)
                .and_then(|i| glyphs.get(i))
                .or_else(|| glyphs.get(index + 1))
                .map_or(glyph.font_id, |neighbour| neighbour.font_id)
        } else {
            glyph.font_id
        };
        let Some(family) = fonts
            .face(font_id)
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

#[derive(Default)]
struct ShapedLine {
    font_family: Option<String>,
    positioned_runs: Vec<PositionedRun>,
    markup: String,
    line_w: f32,
    highlights: Vec<(f32, f32, Color)>,
    clusters: Vec<LineCluster>,
    marked_text: Vec<String>,
    /// Plain text of the line, kept only while a wrap report is collected.
    text: String,
    /// The line continues the one before it after a soft wrap, not after an authored break.
    wrapped: bool,
    line_box: Option<presentlib_layout::VisualLineBox>,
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
            let math_markup = presentlib_math::latex_to_inline_svg_tspans_with_fonts(
                latex,
                span.font_size.unwrap_or(ln.effective_font_size),
                (
                    span.font_family.as_deref().unwrap_or(&ln.style.font_family),
                    &presentlib_math::svg_math_font(theme.math_font.as_deref()),
                ),
            );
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
        let tspan = if let Some(title) = &span.abbr {
            format!(
                "<tspan{attrs}><title>{}</title>{text}</tspan>",
                svg_escape(title)
            )
        } else {
            wrap_in_tspan(&attrs, &text)
        };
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

/// usvg shapes a whole text chunk for each span before merging the results. Split
/// mixed-font LTR chunks so missing glyphs cannot replace the surrounding font.
enum PositionedRun {
    Text {
        x: f32,
        rtl: bool,
        family: String,
        markup: String,
    },
    Math {
        x: f32,
        markup: String,
    },
}

fn adjust_position(x: f32, advance_adjustments: &[(f32, f32)]) -> f32 {
    x - advance_adjustments
        .iter()
        .filter_map(|&(end, extra)| (x >= end - 0.001).then_some(extra))
        .sum::<f32>()
}

fn adjust_line_geometry(
    highlights: &mut [(f32, f32, Color)],
    clusters: &mut [LineCluster],
    advance_adjustments: &[(f32, f32)],
) {
    for (x, width, _) in highlights {
        let right = adjust_position(*x + *width, advance_adjustments);
        *x = adjust_position(*x, advance_adjustments);
        *width = right - *x;
    }
    for cluster in clusters {
        cluster.x = adjust_position(cluster.x, advance_adjustments);
    }
}

fn glyph_bounds(
    run: &cosmic_text::LayoutRun<'_>,
    origin: f32,
    tracking: f32,
    lo: usize,
    hi: usize,
) -> Option<(f32, f32, bool)> {
    let mut glyphs = run
        .glyphs
        .iter()
        .enumerate()
        .filter(|(_, glyph)| glyph.start >= lo && glyph.start < hi);
    let (index, first) = glyphs.next()?;
    let x = first.x + index as f32 * tracking;
    let (left, right) = glyphs.fold((x, x + first.w), |(left, right), (index, glyph)| {
        let x = glyph.x + index as f32 * tracking;
        (left.min(x), right.max(x + glyph.w))
    });
    Some((left - origin, right - origin, first.level.is_rtl()))
}

fn shape_line_buffer(
    fs: &mut cosmic_text::FontSystem,
    ln: &LayoutNode,
    plain: &str,
    ranges: &[SpanRange<'_>],
    config: LineShapeConfig,
    family: &str,
    metrics: Metrics,
) -> Buffer {
    let mut buf = Buffer::new(fs, metrics);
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
    let attrs = Attrs::new()
        .family(Family::Name(family))
        .weight(Weight(ln.style.font_weight.native_numeric()))
        .style(if config.italic {
            Style::Italic
        } else {
            Style::Normal
        });
    set_line_text(&mut buf, fs, plain, ranges, attrs, metrics);
    let equations: Vec<_> = ranges
        .iter()
        .filter_map(|&(lo, hi, span)| (span.math.is_some() && lo < hi).then_some(lo..hi))
        .collect();
    presentlib_layout::shape_with_atomic_math(
        &mut buf,
        fs,
        config.wrap.then_some(width),
        ln.style.letter_spacing,
        &equations,
    );
    buf
}

fn paragraph_geometry(
    ln: &LayoutNode,
    flow: presentlib_ir::native_text::TextFlow,
) -> (f32, f32, f32, f32, bool, &'static str, f32) {
    let inner_x = ln.rect.x + ln.style.padding.left + flow.margin;
    let inner_h = (ln.rect.height - ln.style.padding.vertical()).max(1.0);
    let inner_w = flow
        .column_width(ln.rect.width - ln.style.padding.horizontal())
        .max(1.0);
    let wrap_w = flow
        .column_width(
            ln.text_content_width
                .unwrap_or(ln.rect.width - ln.style.padding.horizontal()),
        )
        .max(1.0);

    let rtl = ln.style.dir == presentlib_ir::TextDir::Rtl;
    let (anchor, text_x) = match ln.style.text_align {
        HAlign::Center => ("middle", inner_x + inner_w / 2.0),
        HAlign::Right => ("end", inner_x + inner_w),
        _ => ("start", inner_x),
    };
    (inner_x, inner_h, inner_w, wrap_w, rtl, anchor, text_x)
}

fn first_line_indent_x(indent: f32, align: HAlign, rtl: bool) -> f32 {
    let offset = if rtl { -indent } else { indent };
    match align {
        HAlign::Center => offset * 0.5,
        HAlign::Right if rtl => offset,
        HAlign::Left if !rtl => offset,
        HAlign::Justify => offset,
        _ => 0.0,
    }
}

fn split_positioned_runs(
    run: &cosmic_text::LayoutRun<'_>,
    (start, end): (usize, usize),
    ranges: &[SpanRange<'_>],
    plain: &str,
    style: TspanStyle<'_>,
    math_width_limit: Option<f32>,
) -> (Vec<PositionedRun>, Vec<(f32, f32)>) {
    let equations: Vec<_> = ranges
        .iter()
        .filter(|(lo, hi, span)| *lo >= start && *hi <= end && span.math.is_some())
        .collect();
    if style.glyph_fonts.len() < 2 && equations.is_empty() {
        return (Vec::new(), Vec::new());
    }
    let origin = run
        .glyphs
        .iter()
        .map(|glyph| glyph.x)
        .fold(f32::INFINITY, f32::min);
    let bounds = |lo, hi| glyph_bounds(run, origin, style.ln.style.letter_spacing, lo, hi);
    let mut out = Vec::new();
    let mut text_start = start;
    let mut advance_adjustments = Vec::new();
    for (lo, hi, span) in equations
        .into_iter()
        .copied()
        .map(|(lo, hi, span)| (lo, hi, Some(span)))
        .chain(std::iter::once((end, end, None)))
    {
        let mut push_text = |a: usize, b: usize, family: &str| {
            let Some(segment) = plain.get(a..b) else {
                return;
            };
            let trimmed = segment.trim_matches(|ch: char| ch.is_ascii_whitespace());
            if trimmed.is_empty() {
                return;
            }
            let a = b - segment
                .trim_start_matches(|ch: char| ch.is_ascii_whitespace())
                .len();
            let b = a + trimmed.len();
            if let Some((left, right, rtl)) = bounds(a, b) {
                let markup = build_line_tspans(
                    (a, b),
                    ranges,
                    plain,
                    TspanStyle {
                        glyph_fonts: &[],
                        ..style
                    },
                );
                out.push(PositionedRun::Text {
                    x: if rtl { (left + right) * 0.5 } else { left },
                    rtl,
                    family: style.font.family(family),
                    markup,
                });
            }
        };
        if style.glyph_fonts.is_empty() {
            push_text(text_start, lo, &style.ln.style.font_family);
        } else {
            for (bytes, family) in style.glyph_fonts {
                push_text(text_start.max(bytes.start), lo.min(bytes.end), family);
            }
        }
        if let Some(span) = span
            && let Some(latex) = &span.math
            && let Some((left, right, _)) = bounds(lo, hi)
        {
            let link = span
                .href
                .as_deref()
                .filter(|href| presentlib_ir::security::safe_hyperlink(href));
            let color = span
                .color
                .as_deref()
                .and_then(|value| style.theme.resolve_color(value))
                .or_else(|| link.and_then(|_| style.theme.resolve_color("primary")))
                .unwrap_or(style.ln.style.color);
            let mut markup = String::new();
            if let Some(href) = link {
                markup.push_str(&format!("<a href=\"{}\">", svg_escape(href)));
            }
            let shaped_advance = right - left;
            let available = math_width_limit.map_or(f32::INFINITY, |width| {
                let original_width =
                    presentlib_layout::tracked_line_width(run, style.ln.style.letter_spacing);
                let corrected_width = adjust_position(original_width, &advance_adjustments);
                (width - corrected_width + shaped_advance).max(shaped_advance.min(width))
            });
            let advance = presentlib_math::render_inline_math_svg_with_fonts(
                latex,
                (0.0, 0.0),
                available,
                span.font_size.unwrap_or(style.ln.effective_font_size),
                &color.to_css(),
                (
                    span.font_family
                        .as_deref()
                        .unwrap_or(&style.ln.style.font_family),
                    &presentlib_math::svg_math_font(style.theme.math_font.as_deref()),
                ),
                &mut markup,
            );
            if link.is_some() {
                markup.push_str("</a>");
            }
            if advance > 0.0 && (advance - shaped_advance).abs() > 0.01 {
                advance_adjustments.push((right, shaped_advance - advance));
            }
            out.push(PositionedRun::Math { x: left, markup });
        }
        text_start = hi;
    }
    for positioned in &mut out {
        let x = match positioned {
            PositionedRun::Math { x, .. } | PositionedRun::Text { x, .. } => x,
        };
        *x = adjust_position(*x, &advance_adjustments);
    }
    (out, advance_adjustments)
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

/// Measure the box positions and the visible height of the first text column.
fn place_lines(
    lines: &[(usize, usize, ShapedLine)],
    columns: usize,
    inner_h: f32,
    base: presentlib_layout::VisualLineBox,
) -> (Vec<(usize, f32)>, f32) {
    let mut column = 0;
    let mut offset = 0.0;
    let mut first_height = 0.0;
    let positions = lines
        .iter()
        .map(|(_, _, line)| {
            let metrics = line.line_box.unwrap_or(base);
            if offset > 0.0 && column + 1 < columns && offset + metrics.height > inner_h + 0.001 {
                column += 1;
                offset = 0.0;
            }
            let placement = (column, offset + metrics.baseline);
            if column == 0 {
                first_height = placement.1
                    + metrics.font_size * presentlib_ir::line_spacing::LAST_LINE_DESCENT;
            }
            offset += metrics.height;
            placement
        })
        .collect();
    (positions, first_height)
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

fn format_bullet_prefix(
    marker: BulletMarker,
    number: i32,
    list_type: presentlib_ir::OrderedListType,
) -> String {
    match marker {
        BulletMarker::Bullet => "•".to_string(),
        BulletMarker::Dash => "–".to_string(),
        BulletMarker::Number => {
            presentlib_ir::native_shape::format_ordered_marker(number, list_type)
        }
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

fn prepend_paragraph_bullet(
    ln: &LayoutNode,
    index: usize,
    para: &[RichSpan],
) -> Option<Vec<RichSpan>> {
    let marker = configured_bullet(ln, index).filter(|marker| !marker.is_empty())?;
    let mut spans = Vec::with_capacity(para.len() + 1);
    spans.push(RichSpan {
        font_family: presentlib_ir::native_shape::bullet_font_family(&marker).map(str::to_owned),
        ..RichSpan::plain(format!("{marker} "))
    });
    spans.extend_from_slice(para);
    Some(spans)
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
            if plain.contains('\t') {
                let stops = ln
                    .node
                    .attrs
                    .get("tab-stops")
                    .and_then(|value| presentlib_ir::native_text::tab_stops(value))
                    .unwrap_or_default();
                return self.shape_tabbed_line(ln, plain, ranges, config, &stops);
            }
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
                    font_family: None,
                    positioned_runs: Vec::new(),
                    line_w: 0.0,
                    highlights: Vec::new(),
                    clusters: Vec::new(),
                    marked_text: Vec::new(),
                    text: String::new(),
                    wrapped: false,
                    line_box: None,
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
                out.extend(self.shape_lines(ln, line_str, &line_ranges, config));
            }
            line_start += segment.len() + 1;
        }
        out
    }

    fn shape_tabbed_line(
        &mut self,
        ln: &LayoutNode,
        plain: &str,
        ranges: &[SpanRange<'_>],
        config: LineShapeConfig,
        stops: &[(f32, &str)],
    ) -> Vec<ShapedLine> {
        let shape = LineShapeConfig {
            wrap: false,
            ..config
        };
        let mut result = ShapedLine::default();
        let mut start = 0;
        let mut cursor = 0.0;
        let mut pending_offset = 0.0;
        for (index, segment) in plain.split('\t').enumerate() {
            let end = start + segment.len();
            let segment_ranges: Vec<_> = ranges
                .iter()
                .filter_map(|&(lo, hi, span)| {
                    let lo = lo.max(start);
                    let hi = hi.min(end);
                    (lo < hi).then(|| (lo - start, hi - start, span))
                })
                .collect();
            let line = self
                .shape_single_line(ln, segment, &segment_ranges, shape)
                .into_iter()
                .next();
            let width = line.as_ref().map_or(0.0, |line| line.line_w);
            let offset = if index == 0 {
                0.0
            } else {
                presentlib_ir::native_text::tab_offset(stops, cursor, width, || {
                    segment.split_once('.').map_or(width, |(left, _)| {
                        let mut ranges = segment_ranges.clone();
                        ranges.retain_mut(|(start, end, _)| {
                            *end = (*end).min(left.len());
                            *start < *end
                        });
                        self.shape_single_line(ln, left, &ranges, shape)
                            .first()
                            .map_or(0.0, |line| line.line_w)
                    })
                })
            };
            pending_offset += offset;
            if let Some(line) = line.filter(|line| !line.markup.is_empty()) {
                if let Some(metrics) = line.line_box {
                    result.line_box = Some(
                        result
                            .line_box
                            .map_or(metrics, |previous| previous.union(metrics)),
                    );
                }
                result.markup.push_str(&format!(
                    "<tspan dx=\"{pending_offset:.2}\">{}</tspan>",
                    line.markup
                ));
                pending_offset = 0.0;
            }
            cursor += offset + width;
            start = end + 1;
        }
        result.line_w = cursor;
        result.text = plain.to_owned();
        vec![result]
    }

    fn record_inline_math_wraps(
        &mut self,
        ln: &LayoutNode,
        ranges: &[SpanRange<'_>],
        font_size: f32,
        width: f32,
    ) {
        if let Some(report) = &mut self.wraps {
            for (_, _, span) in ranges {
                let Some(latex) = &span.math else {
                    continue;
                };
                let Some(before_break) = presentlib_math::inline_math_before_wrap(
                    latex,
                    span.font_size.unwrap_or(font_size),
                    span.font_family.as_deref().unwrap_or(&ln.style.font_family),
                    width,
                ) else {
                    continue;
                };
                if report.iter().any(|entry| {
                    entry.node_id == ln.node.id
                        && entry.span == ln.node.span
                        && entry
                            .inline_math
                            .as_ref()
                            .is_some_and(|math| math.latex == *latex)
                }) {
                    continue;
                }
                report.push(crate::TextWrap {
                    slide: self.sctx.slide_num,
                    node_id: ln.node.id.clone(),
                    span: ln.node.span,
                    tag: ln.node.placeholder.as_ref().map_or_else(
                        || format!("<{}>", ln.node.tag),
                        |slot| format!("placeholder '{slot}'"),
                    ),
                    is_title: false,
                    inline_math: Some(crate::InlineMathWrap {
                        latex: latex.clone(),
                        before_break,
                    }),
                    lines: Vec::new(),
                });
            }
        }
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
        if config.wrap {
            self.record_inline_math_wraps(ln, ranges, font_size, config.width);
        }
        let font = self.font_css();
        let family = self.fonts.as_ref().map_or_else(
            || font.shaping_family(&ln.style.font_family),
            |fonts| presentlib_ir::FontResolver::resolve(fonts, &ln.style.font_family).actual,
        );
        let fs = &mut *self.font_system;
        let metrics = Metrics::new(font_size, lh);
        let buf = shape_line_buffer(fs, ln, plain, ranges, config, &family, metrics);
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
                // Keep the explicit bidi controls and the RTL text in the same SVG font run.
                let whole_line_family = match glyph_fonts.as_slice() {
                    [(span, family)] if run.rtl && span.start <= range.0 && span.end >= range.1 => {
                        Some(*family)
                    }
                    _ => None,
                };
                let style = TspanStyle {
                    ln,
                    theme: self.theme,
                    font,
                    glyph_fonts: if whole_line_family.is_some() {
                        &[]
                    } else {
                        &glyph_fonts
                    },
                };
                let mut clusters = if capture {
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
                let (positioned_runs, advance_adjustments) = if self.split_text {
                    (Vec::new(), Vec::new())
                } else {
                    split_positioned_runs(
                        &run,
                        range,
                        ranges,
                        plain,
                        style,
                        config.wrap.then_some(config.width),
                    )
                };
                let mut highlights = collect_line_highlights(&run, ranges, self.theme);
                adjust_line_geometry(&mut highlights, &mut clusters, &advance_adjustments);
                ShapedLine {
                    markup: build_line_tspans(range, ranges, plain, style),
                    font_family: whole_line_family.map(str::to_owned),
                    positioned_runs,
                    line_w: adjust_position(
                        presentlib_layout::tracked_line_width(&run, ln.style.letter_spacing),
                        &advance_adjustments,
                    ),
                    highlights,
                    clusters,
                    marked_text,
                    text: if report {
                        plain.get(range.0..range.1).unwrap_or_default().to_owned()
                    } else {
                        String::new()
                    },
                    wrapped: index > 0,
                    line_box: Some(presentlib_layout::shaped_line_box(&run, metrics)),
                }
            })
            .collect()
    }

    /// Add one [`crate::TextWrap`] for each authored line that the shaper wrapped.
    fn record_wraps<'l>(&mut self, ln: &LayoutNode, lines: impl Iterator<Item = &'l ShapedLine>) {
        // A diagram-generated decision node wraps within the preset's native
        // text rectangle. The shape itself has no authored line to edit.
        if ln.node.span.is_none()
            && matches!(
                ln.node.kind,
                presentlib_ir::NodeKind::Shape {
                    shape: presentlib_ir::ShapeKind::Diamond,
                    ..
                }
            )
        {
            return;
        }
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
                    is_title: matches!(
                        ln.node.tag.as_str(),
                        "h1" | "h2" | "h3" | "h4" | "h5" | "h6"
                    ) || ln.placeholder_match.as_ref().is_some_and(|ph| {
                        matches!(ph.ph_type.as_deref(), Some("title" | "ctrTitle"))
                    }),
                    inline_math: None,
                    lines,
                }),
        );
    }

    fn shape_paragraphs(
        &mut self,
        ln: &LayoutNode,
        paragraphs: &[Vec<RichSpan>],
        config: LineShapeConfig,
    ) -> Vec<(usize, usize, ShapedLine)> {
        let mut lines = Vec::new();
        let mut previous = None;
        for (index, authored) in paragraphs.iter().enumerate() {
            if let [span] = authored.as_slice()
                && span.display_math
                && let Some(latex) = &span.math
            {
                let size = span.font_size.unwrap_or(ln.effective_font_size);
                let (width, height) = presentlib_math::measure_math_with_text_font(
                    latex,
                    size,
                    span.font_family.as_deref().unwrap_or(&ln.style.font_family),
                );
                let mut metrics = presentlib_layout::VisualLineBox::new(size, height.max(size));
                metrics.baseline += span.math_margin_top_pt;
                metrics.height += span.math_margin_top_pt + span.math_margin_bottom_pt;
                lines.push((
                    index,
                    0,
                    ShapedLine {
                        line_w: width,
                        line_box: Some(metrics),
                        ..ShapedLine::default()
                    },
                ));
                previous = Some(span);
                continue;
            }
            let marker = prepend_paragraph_bullet(ln, index, authored);
            let para = marker.as_ref().unwrap_or(authored);
            let (plain, ranges) = flatten_spans(para, self.sctx, ln.style.text_transform);
            if plain.is_empty() {
                lines.push((
                    index,
                    0,
                    ShapedLine {
                        line_box: Some(presentlib_layout::empty_line_box(
                            para,
                            previous,
                            ln.effective_font_size,
                            line_height(ln),
                        )),
                        ..ShapedLine::default()
                    },
                ));
                continue;
            }
            previous = authored.last();
            lines.extend(
                self.shape_lines(ln, &plain, &ranges, config)
                    .into_iter()
                    .enumerate()
                    .map(|(line, shaped)| (index, line, shaped)),
            );
        }
        lines
    }

    fn capture_line_clusters(&mut self, line: &ShapedLine, x: f32, y: f32, height: f32) {
        if let Some(capture) = &mut self.motion {
            let word_base = capture
                .active
                .as_ref()
                .and_then(|object| object.clusters.iter().map(|cluster| cluster.word).max())
                .map_or(0, |last| last + 1);
            for cluster in &line.clusters {
                capture.push_cluster(crate::playback::TextCluster {
                    text: cluster.text.clone(),
                    word: word_base + cluster.word,
                    bounds: presentlib_layout::Rect {
                        x: x + cluster.x,
                        y,
                        width: cluster.width,
                        height,
                    },
                });
            }
        }
    }

    #[allow(clippy::too_many_lines)]
    pub(crate) fn emit_paragraphs_svg(
        &mut self,
        ln: &LayoutNode,
        paragraphs: &[Vec<RichSpan>],
        wrap: bool,
    ) {
        let paragraphs = ln.visible_text.as_deref().unwrap_or(paragraphs);
        let wrap = if ln.style.text_overflow == presentlib_style::TextOverflow::Ellipsis {
            false
        } else {
            wrap
        };
        let flow = presentlib_ir::native_text::TextFlow::from_attrs(&ln.node.attrs);
        if let Some(angle) = flow.rotation {
            self.emit_rotated_paragraphs(ln, paragraphs, wrap, angle);
            return;
        }

        let font_size = ln.effective_font_size;
        let line_h = line_height(ln);
        let (inner_x, inner_h, inner_w, wrap_w, rtl, anchor, text_x) = paragraph_geometry(ln, flow);
        let lines = self.shape_paragraphs(
            ln,
            paragraphs,
            LineShapeConfig {
                width: wrap_w,
                wrap,
                italic: ln.style.italic,
            },
        );
        if self.wraps.is_some() {
            self.record_wraps(ln, lines.iter().map(|(_, _, line)| line));
        }
        let base = presentlib_layout::VisualLineBox::new(font_size, line_h);
        let (positions, total_text_h) = place_lines(&lines, flow.columns, inner_h, base);
        let start_y = compute_vertical_start_y(ln, inner_h, total_text_h);

        let font_style = if ln.style.italic { "italic" } else { "normal" };
        let extra_text_attrs = text_style_extra_attrs(ln);
        for ((paragraph_index, paragraph_line, line), (column, baseline)) in
            lines.iter().zip(positions)
        {
            let dx = column as f32 * (inner_w + flow.gap)
                + if *paragraph_line == 0 {
                    first_line_indent_x(flow.indent, ln.style.text_align, rtl)
                } else {
                    0.0
                };
            if let [span] = paragraphs[*paragraph_index].as_slice()
                && span.display_math
                && let Some(latex) = &span.math
                && let Some(metrics) = line.line_box
            {
                presentlib_math::render_math_svg_with_fonts(
                    &presentlib_math::MathSvgParams {
                        latex,
                        x: inner_x + dx,
                        y: start_y + baseline - metrics.baseline + span.math_margin_top_pt,
                        width: inner_w,
                        height: metrics.height
                            - span.math_margin_top_pt
                            - span.math_margin_bottom_pt,
                        font_size_pt: span.font_size.unwrap_or(font_size),
                        color_css: &ln.style.color.to_css(),
                    },
                    ln.style.text_align,
                    (
                        span.font_family.as_deref().unwrap_or(&ln.style.font_family),
                        &presentlib_math::svg_math_font(self.theme.math_font.as_deref()),
                    ),
                    &mut self.out,
                );
                continue;
            }
            let baseline_y = start_y + baseline;
            let top_y = baseline_y - font_size * BASELINE_FRACTION;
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
            self.capture_line_clusters(
                line,
                line_left_x + dx,
                top_y,
                line.line_box.unwrap_or(base).height,
            );
            let style = format!(
                "font-size=\"{font_size:.2}\" font-weight=\"{}\" font-style=\"{font_style}\" fill=\"{}\"{extra_text_attrs}",
                ln.style.font_weight.native_numeric(),
                ln.style.color.to_css(),
            );
            let family = self
                .font_css()
                .family(line.font_family.as_deref().unwrap_or(&ln.style.font_family));
            let base_style = format!("font-family=\"{family}\" {style}");
            if !line.positioned_runs.is_empty() {
                emit_positioned_runs(&mut self.out, line, (line_left_x + dx, baseline_y), &style);
            } else if self.split_text && !line.marked_text.is_empty() {
                emit_marked_text(
                    &mut self.out,
                    line,
                    (line_left_x + dx, baseline_y),
                    &base_style,
                    *paragraph_index,
                );
            } else {
                let x = if rtl {
                    line_left_x + line.line_w / 2.0
                } else {
                    text_x
                };
                self.out.push_str(&paragraph_line_markup(
                    line,
                    (x + dx, baseline_y),
                    anchor,
                    &base_style,
                    rtl,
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
        rotated.text_content_width = None;
        rotated.rect.height = ln.rect.width;
        self.out.push_str(&format!(
            r#"<g transform="rotate({angle} {cx:.2} {cy:.2})">"#
        ));
        self.emit_paragraphs_svg(&rotated, paragraphs, wrap);
        self.out.push_str("</g>\n");
    }

    pub(crate) fn emit_bullets_svg(&mut self, ln: &LayoutNode, list: &BulletList<'_>) {
        let flat = flatten_list_items(list.items, list.indent_pt, list.item_gap_pt);
        let mut number = if list.reversed && !ln.node.attrs.contains_key("start") {
            list.items.len() as i32
        } else {
            list.start
        };

        let list_ln = ln;
        let mut cur_y = ln.rect.y + ln.style.padding.top;
        let base_x = ln.rect.x + ln.style.padding.left;
        let inner_w = (ln.rect.width - ln.style.padding.horizontal()).max(MIN_BULLET_WIDTH_PT);

        let mut top_index = 0;
        for (idx, row) in flat.into_iter().enumerate() {
            let presentlib_ir::text::ListRow {
                depth,
                item,
                margin,
                indent,
                gap,
            } = row;
            // A nested level of a placeholder list takes the template's size for that level.
            let nested =
                presentlib_layout::nested_list_font_size(&list_ln.style, depth).map(|size| {
                    let mut row_ln = list_ln.clone();
                    row_ln.effective_font_size *= size / list_ln.style.font_size.max(0.01);
                    row_ln.style.font_size = size;
                    row_ln
                });
            let ln = nested.as_ref().unwrap_or(list_ln);
            let font_size = ln.effective_font_size;
            let line_h = line_height(ln);
            let base = presentlib_layout::VisualLineBox::new(font_size, line_h);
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
            let left_indent = point_attr("paragraph-margin").unwrap_or(margin);
            let bullet_x = if let Some(hanging) = point_attr("hanging-indent") {
                base_x + left_indent - hanging
            } else {
                base_x + left_indent - indent
            };
            let text_x = base_x + left_indent;
            let prefix = if depth == 0 {
                number = item.value.unwrap_or(number);
                let prefix = configured_bullet(ln, top_index)
                    .unwrap_or_else(|| format_bullet_prefix(list.marker, number, list.list_type));
                number = number.saturating_add(if list.reversed { -1 } else { 1 });
                top_index += 1;
                prefix
            } else if let Some(custom) = item.nested_bullet_char.as_deref() {
                if custom == "none" {
                    String::new()
                } else {
                    custom.to_owned()
                }
            } else {
                format_bullet_prefix(
                    item.nested_marker.unwrap_or(list.marker),
                    item.nested_number.unwrap_or(1),
                    item.nested_list_type.unwrap_or(list.list_type),
                )
            };
            let (plain, ranges) = flatten_spans(&item.spans, self.sctx, ln.style.text_transform);
            let width = (inner_w - left_indent).max(MIN_BULLET_WIDTH_PT);
            let config = LineShapeConfig {
                width,
                wrap: true,
                italic: false,
            };
            let lines = self.shape_lines(ln, &plain, &ranges, config);
            if !prefix.is_empty() {
                let first = lines.first().and_then(|line| line.line_box).unwrap_or(base);
                self.emit_list_marker(ln, &prefix, bullet_x, cur_y + first.baseline);
            }

            let extra_text_attrs = text_style_extra_attrs(ln);
            for line in &lines {
                let metrics = line.line_box.unwrap_or(base);
                let baseline_y = cur_y + metrics.baseline;
                let top_y = baseline_y - font_size * BASELINE_FRACTION;
                cur_y += metrics.height;
                emit_line_highlights(&mut self.out, &line.highlights, text_x, top_y, font_size);
                let style = format!(
                    "font-size=\"{font_size:.2}\" font-weight=\"{}\" fill=\"{}\"{extra_text_attrs}",
                    ln.style.font_weight.native_numeric(),
                    ln.style.color.to_css(),
                );
                if !line.positioned_runs.is_empty() {
                    emit_positioned_runs(&mut self.out, line, (text_x, baseline_y), &style);
                } else {
                    let family = self
                        .font_css()
                        .family(line.font_family.as_deref().unwrap_or(&ln.style.font_family));
                    let style = format!("font-family=\"{family}\" {style}");
                    if self.split_text && !line.marked_text.is_empty() {
                        emit_marked_text(&mut self.out, line, (text_x, baseline_y), &style, idx);
                    } else {
                        self.out.push_str(&format!(
                            "  <text x=\"{text_x:.2}\" y=\"{baseline_y:.2}\" {style}>{}</text>\n",
                            line.markup
                        ));
                    }
                }
            }
            cur_y += if lines.is_empty() { line_h + gap } else { gap };
            if self.active_animation {
                self.out.push_str("</g>");
            }
        }
    }

    fn emit_list_marker(&mut self, ln: &LayoutNode, mark: &str, x: f32, y: f32) {
        let family =
            presentlib_ir::native_shape::bullet_font_family(mark).unwrap_or(&ln.style.font_family);
        self.out.push_str(&format!(
            "  <text x=\"{x:.2}\" y=\"{y:.2}\" font-family=\"{}\" font-size=\"{:.2}\" fill=\"{}\">{}</text>\n",
            self.font_css().family(family),
            ln.effective_font_size,
            ln.style.color.to_css(),
            svg_escape(mark),
        ));
    }
}

fn emit_positioned_runs(
    out: &mut String,
    line: &ShapedLine,
    (left, baseline): (f32, f32),
    style: &str,
) {
    for run in &line.positioned_runs {
        match run {
            PositionedRun::Text {
                x,
                rtl,
                family,
                markup,
            } => {
                let x = left + x;
                let (attrs, leading, trailing) = if *rtl {
                    (
                        " text-anchor=\"middle\" direction=\"rtl\" unicode-bidi=\"embed\"",
                        "&#x202B;",
                        "&#x202C;",
                    )
                } else {
                    ("", "", "")
                };
                out.push_str(&format!(
                    "  <text x=\"{x:.2}\" y=\"{baseline:.2}\" font-family=\"{family}\"{attrs} {style}>{leading}{markup}{trailing}</text>\n"
                ));
            }
            PositionedRun::Math { x, markup } => {
                let x = left + x;
                out.push_str(&format!(
                    "<g transform=\"translate({x:.2} {baseline:.2})\">{markup}</g>\n"
                ));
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

/// Use a direction-independent anchor. The rasterizer supplies an LTR bidi base,
/// so explicitly embed RTL text to keep neutral punctuation at the trailing edge.
fn paragraph_line_markup(
    line: &ShapedLine,
    (x, y): (f32, f32),
    anchor: &str,
    style: &str,
    rtl: bool,
) -> String {
    let (anchor, direction, begin, end) = if rtl {
        (
            "middle",
            " direction=\"rtl\" unicode-bidi=\"embed\"",
            "&#x202B;",
            "&#x202C;",
        )
    } else {
        (anchor, "", "", "")
    };
    format!(
        "  <text x=\"{x:.2}\" y=\"{y:.2}\" text-anchor=\"{anchor}\" {style}{direction}>{begin}{}{end}</text>\n",
        line.markup
    )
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

#[cfg(test)]
mod text_indent_tests {
    use super::first_line_indent_x;
    use presentlib_ir::HAlign;

    #[test]
    fn first_line_indent_follows_the_text_start_edge_and_alignment() {
        assert_eq!(first_line_indent_x(12.0, HAlign::Left, false), 12.0);
        assert_eq!(first_line_indent_x(12.0, HAlign::Right, false), 0.0);
        assert_eq!(first_line_indent_x(12.0, HAlign::Center, false), 6.0);
        assert_eq!(first_line_indent_x(12.0, HAlign::Right, true), -12.0);
    }
}
