use std::borrow::Cow;

use cosmic_text::{Attrs, Buffer, Family, FontSystem, Metrics, Shaping, Style, Weight, Wrap};
use presentlib_ir::text::flatten_list_items;
use presentlib_ir::{BulletItem, BulletMarker, FontResolver, RichSpan};
use presentlib_style::ComputedStyle;
use unicode_segmentation::UnicodeSegmentation;

/// Smallest font size (pt) the measurer will shape.
const MIN_MEASURE_FONT_PT: f32 = 4.0;
/// Line height is never tighter than this multiple of the font size.
const MIN_LINE_HEIGHT_RATIO: f32 = presentlib_ir::line_spacing::MIN_LINE_HEIGHT;
/// Gap between paragraphs, as a fraction of the font size.
/// Safety margin (~2% + 2pt wide, 1pt tall) that stops PowerPoint font substitution from re-wrapping.
const WIDTH_SAFETY_FACTOR: f32 = 1.02;
const WIDTH_SAFETY_PAD_PT: f32 = 2.0;
const HEIGHT_SAFETY_PAD_PT: f32 = 1.0;
/// Narrowest width (pt) a bullet's text column may shrink to.
const MIN_BULLET_TEXT_WIDTH_PT: f32 = 20.0;
/// Smallest font size (pt) autofit will pick.
const AUTOFIT_MIN_FONT_PT: f32 = 6.0;
const AUTOFIT_SEARCH_STEPS: usize = 10;

/// How a block of paragraphs is constrained while measuring.
#[derive(Debug, Clone, Copy)]
pub struct TextConstraints<'a> {
    /// Overrides the style's font size (used by autofit).
    pub font_size_override: Option<f32>,
    /// Maximum line width in points; `None` measures unconstrained.
    pub max_width_pt: Option<f32>,
    /// Whether lines may wrap at `max_width_pt`.
    pub wrap: bool,
    pub tab_stops: Option<&'a str>,
}

impl TextConstraints<'_> {
    /// Wrapping text constrained to `max_width_pt` at the style's own font size.
    pub fn wrapping(max_width_pt: Option<f32>) -> Self {
        Self {
            font_size_override: None,
            max_width_pt,
            wrap: true,
            tab_stops: None,
        }
    }
}

/// The font database and optional family resolver text is measured with.
pub(crate) struct TextMeasurer<'a> {
    pub(crate) font_system: &'a mut FontSystem,
    pub(crate) resolver: Option<&'a dyn FontResolver>,
}

/// Font metrics, constraints and family one paragraph is shaped under.
struct ParagraphShaping<'a> {
    metrics: Metrics,
    constraints: TextConstraints<'a>,
    family: &'a str,
}

/// The family text is shaped with: the requested one, or what `resolver` maps it to. The style
/// itself keeps the requested name so PPTX output names the font PowerPoint users have.
pub(crate) fn shaping_family<'a>(
    style: &'a ComputedStyle,
    resolver: Option<&dyn FontResolver>,
) -> Cow<'a, str> {
    match resolver {
        Some(resolver) => Cow::Owned(resolver.resolve(&style.font_family).actual),
        None => Cow::Borrowed(&style.font_family),
    }
}

fn base_attrs<'a>(style: &ComputedStyle, family: &'a str) -> Attrs<'a> {
    Attrs::new()
        .family(Family::Name(family))
        .weight(Weight(style.font_weight.native_numeric()))
        .style(if style.italic {
            Style::Italic
        } else {
            Style::Normal
        })
}

/// Per-span overrides layered on top of the paragraph's base attributes.
pub fn rich_span_attrs<'a>(span: &'a RichSpan, base: Attrs<'a>, metrics: Metrics) -> Attrs<'a> {
    let mut attrs = base;
    match span.bold {
        Some(true) => attrs = attrs.weight(Weight::BOLD),
        Some(false) => attrs = attrs.weight(Weight::NORMAL),
        None => {}
    }
    if let Some(italic) = span.italic {
        attrs = attrs.style(if italic { Style::Italic } else { Style::Normal });
    }
    if span.code {
        attrs = attrs.family(Family::Monospace);
    } else if let Some(family) = &span.font_family {
        attrs = attrs.family(Family::Name(family));
    }
    if span.font_size.is_some() || span.line_height_pt.is_some() {
        let size = span
            .font_size
            .unwrap_or(metrics.font_size)
            .max(MIN_MEASURE_FONT_PT);
        attrs = attrs.metrics(Metrics::new(size, span_line_pitch(span, metrics, size)));
    }
    attrs
}

fn span_line_pitch(span: &RichSpan, base: Metrics, size: f32) -> f32 {
    span.line_height_pt.map_or_else(
        || (base.line_height * size / base.font_size).max(size * MIN_LINE_HEIGHT_RATIO),
        |points| points.max(1.0),
    )
}

/// Extents of a visual line, relative to its own baseline.
#[derive(Clone, Copy, Debug)]
pub struct VisualLineBox {
    pub height: f32,
    pub baseline: f32,
    pub font_size: f32,
}

impl VisualLineBox {
    pub fn new(font_size: f32, height: f32) -> Self {
        Self {
            height,
            baseline: presentlib_ir::line_spacing::first_baseline(height, font_size),
            font_size,
        }
    }

    pub fn union(mut self, other: Self) -> Self {
        let below = (self.height - self.baseline).max(other.height - other.baseline);
        self.baseline = self.baseline.max(other.baseline);
        self.height = self.baseline + below;
        self.font_size = self.font_size.max(other.font_size);
        self
    }
}

/// Size occupied by the glyphs on a visual line. An empty line uses the paragraph metrics.
pub fn shaped_line_box(run: &cosmic_text::LayoutRun<'_>, metrics: Metrics) -> VisualLineBox {
    run.glyphs
        .iter()
        .map(|glyph| {
            let height = glyph.line_height_opt.unwrap_or(metrics.line_height);
            VisualLineBox::new(glyph.font_size, height)
        })
        .reduce(VisualLineBox::union)
        .unwrap_or_else(|| VisualLineBox::new(metrics.font_size, metrics.line_height))
}

/// An explicit blank paragraph uses the font of its break or the preceding run.
pub fn empty_line_box(
    spans: &[RichSpan],
    previous: Option<&RichSpan>,
    font_size: f32,
    line_height: f32,
) -> VisualLineBox {
    let base = Metrics::new(font_size, line_height);
    let Some(span) = spans.last().or(previous) else {
        return VisualLineBox::new(font_size, line_height);
    };
    let size = span.font_size.unwrap_or(font_size).max(MIN_MEASURE_FONT_PT);
    VisualLineBox::new(size, span_line_pitch(span, base, size))
}

/// DrawingML has one line-spacing rule per paragraph. Resolve styled inline
/// boxes into that rule while keeping ordinary unstyled paragraphs unchanged.
pub fn paragraph_line_spacing(
    spans: &[RichSpan],
    style: &ComputedStyle,
    font_size: f32,
) -> Option<f32> {
    if !spans.iter().any(|span| span.line_height_pt.is_some()) {
        return None;
    }
    let pitch = measured_line_height(style, font_size);
    let base = Metrics::new(font_size, pitch);
    let line = spans
        .iter()
        .filter(|span| !span.text.is_empty())
        .map(|span| {
            let size = span.font_size.unwrap_or(font_size).max(MIN_MEASURE_FONT_PT);
            VisualLineBox::new(size, span_line_pitch(span, base, size))
        })
        .reduce(VisualLineBox::union)
        .unwrap_or_else(|| empty_line_box(spans, None, font_size, pitch));
    Some(if style.line_height_pt.is_some() {
        line.height
    } else {
        line.height / line.font_size
    })
}

/// Wrapping budget reserved for the measurement safety margin.
pub fn text_wrap_width(width: f32) -> f32 {
    // Inverting the measured width can round a glyph advance down by an ULP.
    // That is enough to wrap a word when the layout reuses the intrinsic width.
    ((width - WIDTH_SAFETY_PAD_PT) / WIDTH_SAFETY_FACTOR + 0.001).max(1.0)
}

/// Add tracking to the advance reported by the shaper.
pub fn tracked_line_width(run: &cosmic_text::LayoutRun<'_>, spacing: f32) -> f32 {
    (run.line_w + run.glyphs.len().saturating_sub(1) as f32 * spacing).max(0.0)
}

/// Shape a buffer and reflow it when positive tracking would overflow its wrap width.
/// cosmic-text 0.12 does not include tracking in its line breaker.
pub fn shape_with_tracking(
    buffer: &mut Buffer,
    fonts: &mut FontSystem,
    wrap_width: Option<f32>,
    spacing: f32,
) -> (f32, usize) {
    buffer.shape_until_scroll(fonts, false);
    let mut result = tracked_extents(buffer, spacing);
    if let Some(target) = wrap_width
        && (spacing > 0.01 || buffer.layout_runs().any(|run| run.rtl))
    {
        let mut current = target;
        for _ in 0..8 {
            let excess = result.0 - target;
            if excess <= 0.01 || current <= 1.0 {
                break;
            }
            current = (current - excess).max(1.0);
            buffer.set_size(fonts, Some(current), None);
            buffer.shape_until_scroll(fonts, false);
            result = tracked_extents(buffer, spacing);
        }
    }
    result
}

/// Keep inline equations whole if the glyph fallback splits the shaping proxy.
pub fn shape_with_atomic_math(
    buffer: &mut Buffer,
    fonts: &mut FontSystem,
    wrap_width: Option<f32>,
    spacing: f32,
    equations: &[std::ops::Range<usize>],
) -> (f32, usize) {
    let result = shape_with_tracking(buffer, fonts, wrap_width, spacing);
    let Some(width) = wrap_width.filter(|_| !equations.is_empty()) else {
        return result;
    };
    let mut offset = 0;
    let line_offsets: Vec<_> = buffer
        .lines
        .iter()
        .map(|line| {
            let start = offset;
            offset += line.text().len() + line.ending().as_str().len();
            start
        })
        .collect();
    let cuts_equation = |boundary| {
        let index = equations.partition_point(|range| range.end <= boundary);
        equations
            .get(index)
            .is_some_and(|range| range.start < boundary)
    };
    let split_math = buffer.layout_runs().any(|run| {
        let Some(start) = run.glyphs.iter().map(|glyph| glyph.start).min() else {
            return false;
        };
        let end = run
            .glyphs
            .iter()
            .map(|glyph| glyph.end)
            .max()
            .unwrap_or(start);
        let offset = line_offsets[run.line_i];
        cuts_equation(offset + start) || cuts_equation(offset + end)
    });
    if !split_math {
        return result;
    }

    buffer.set_wrap(fonts, Wrap::Word);
    buffer.set_size(fonts, Some(width), None);
    buffer.shape_until_scroll(fonts, false);
    let mut widest = 0.0f32;
    let mut lines = 0;
    for run in buffer.layout_runs() {
        let measured = tracked_line_width(&run, spacing);
        let excess = if measured > width {
            oversized_math_advance(&run, line_offsets[run.line_i], spacing, width, equations)
        } else {
            0.0
        };
        widest = widest.max(measured - excess);
        lines += 1;
    }
    (widest, lines.max(1))
}

/// The preview scales a wider-than-line equation to the available width. Its
/// shaping proxy should not by itself make the measured line overflow.
fn oversized_math_advance(
    run: &cosmic_text::LayoutRun<'_>,
    offset: usize,
    tracking: f32,
    width: f32,
    equations: &[std::ops::Range<usize>],
) -> f32 {
    let Some(first) = run.glyphs.iter().map(|glyph| offset + glyph.start).min() else {
        return 0.0;
    };
    let last = run
        .glyphs
        .iter()
        .map(|glyph| offset + glyph.end)
        .max()
        .unwrap_or(first);
    let start = equations.partition_point(|range| range.start < first);
    equations[start..]
        .iter()
        .take_while(|range| range.end <= last)
        .map(|range| {
            let (left, right) = run
                .glyphs
                .iter()
                .enumerate()
                .filter(|(_, glyph)| range.contains(&(offset + glyph.start)))
                .fold(
                    (f32::INFINITY, f32::NEG_INFINITY),
                    |(left, right), (idx, glyph)| {
                        let x = glyph.x + idx as f32 * tracking;
                        (left.min(x), right.max(x + glyph.w))
                    },
                );
            (right - left - width).max(0.0)
        })
        .sum()
}

fn tracked_extents(buffer: &Buffer, spacing: f32) -> (f32, usize) {
    let mut widest = 0.0f32;
    let mut line_count = 0usize;
    for run in buffer.layout_runs() {
        widest = widest.max(tracked_line_width(&run, spacing));
        line_count += 1;
    }
    (widest, line_count.max(1))
}

/// Marker and spacing of a bullet list.
#[derive(Debug, Clone, Copy)]
pub struct BulletMetrics {
    pub marker: BulletMarker,
    pub indent_pt: f32,
    pub item_gap_pt: f32,
}

pub(crate) struct TextFitBounds<'a> {
    pub width: f32,
    pub height: f32,
    pub columns: usize,
    pub wrap: bool,
    pub tab_stops: Option<&'a str>,
}

fn clamped_measure_fits(
    text: &mut TextMeasurer<'_>,
    paragraphs: &[Vec<RichSpan>],
    style: &ComputedStyle,
    constraints: TextConstraints<'_>,
    width: f32,
    max_lines: usize,
) -> bool {
    let (measured_width, _, lines) = text.measure_text_lines(paragraphs, style, constraints, None);
    lines <= max_lines && measured_width <= width
}

fn span_truncation_units(span: &RichSpan) -> usize {
    if span.math.is_some() || span.field.is_some() {
        usize::from(!span.text.is_empty() || span.math.is_some() || span.field.is_some())
    } else {
        span.text.graphemes(true).count()
    }
}

fn truncation_units(paragraphs: &[Vec<RichSpan>]) -> usize {
    let content = paragraphs
        .iter()
        .map(|paragraph| {
            if paragraph
                .iter()
                .all(|span| span.text.is_empty() && span.math.is_none() && span.field.is_none())
            {
                1
            } else {
                paragraph.iter().map(span_truncation_units).sum()
            }
        })
        .sum::<usize>();
    content.saturating_add(paragraphs.len().saturating_sub(1))
}

fn prefix_paragraphs(paragraphs: &[Vec<RichSpan>], mut remaining: usize) -> Vec<Vec<RichSpan>> {
    let mut prefix = Vec::new();
    for (paragraph_index, paragraph) in paragraphs.iter().enumerate() {
        if paragraph_index > 0 {
            if remaining == 0 {
                break;
            }
            remaining -= 1;
        }
        let blank = paragraph
            .iter()
            .all(|span| span.text.is_empty() && span.math.is_none() && span.field.is_none());
        if blank {
            if remaining == 0 {
                break;
            }
            remaining -= 1;
            prefix.push(paragraph.clone());
            continue;
        }

        let mut visible = Vec::new();
        let mut stopped = false;
        for span in paragraph {
            let units = span_truncation_units(span);
            if units <= remaining {
                visible.push(span.clone());
                remaining -= units;
                continue;
            }
            if remaining > 0 && span.math.is_none() && span.field.is_none() {
                let end = span
                    .text
                    .grapheme_indices(true)
                    .take(remaining)
                    .map(|(start, grapheme)| start + grapheme.len())
                    .last()
                    .unwrap_or(0);
                let mut partial = span.clone();
                partial.text.truncate(end);
                visible.push(partial);
            }
            stopped = true;
            break;
        }
        prefix.push(visible);
        if stopped {
            break;
        }
    }
    if prefix.is_empty() {
        prefix.push(Vec::new());
    }
    prefix
}

fn append_ellipsis(paragraphs: &mut Vec<Vec<RichSpan>>) {
    if let Some(span) = paragraphs
        .iter_mut()
        .rev()
        .flat_map(|paragraph| paragraph.iter_mut().rev())
        .find(|span| !span.text.is_empty() && span.math.is_none() && span.field.is_none())
    {
        span.text.push('…');
    } else if let Some(paragraph) = paragraphs.last_mut() {
        paragraph.push(RichSpan::plain("…"));
    } else {
        paragraphs.push(vec![RichSpan::plain("…")]);
    }
}

impl TextFitBounds<'_> {
    pub fn available_height(&self, style: &ComputedStyle, font_size: f32) -> f32 {
        if self.columns == 1 {
            return self.height;
        }
        let line_height = measured_line_height(style, font_size);
        (self.height / line_height).floor() * line_height * self.columns as f32
    }
}

fn measured_line_height(style: &ComputedStyle, font_size: f32) -> f32 {
    let font_size = font_size.max(MIN_MEASURE_FONT_PT);
    style.line_height_at(font_size).max(0.01)
}

impl TextMeasurer<'_> {
    pub(crate) fn clamp_paragraphs(
        &mut self,
        paragraphs: &[Vec<RichSpan>],
        style: &ComputedStyle,
        max_lines: usize,
        constraints: TextConstraints<'_>,
    ) -> Option<Vec<Vec<RichSpan>>> {
        let width = constraints.max_width_pt?;
        let (full_width, _, full_lines) =
            self.measure_text_lines(paragraphs, style, constraints, None);
        if full_lines <= max_lines && full_width <= width {
            return None;
        }

        let total_units = truncation_units(paragraphs);
        let mut low = 0;
        let mut high = total_units;
        while low < high {
            let middle = low + (high - low).div_ceil(2);
            let mut candidate = prefix_paragraphs(paragraphs, middle);
            append_ellipsis(&mut candidate);
            if clamped_measure_fits(self, &candidate, style, constraints, width, max_lines) {
                low = middle;
            } else {
                high = middle - 1;
            }
        }

        let mut candidate = prefix_paragraphs(paragraphs, low);
        append_ellipsis(&mut candidate);
        if !clamped_measure_fits(self, &candidate, style, constraints, width, max_lines) {
            return Some(vec![vec![RichSpan::plain("")]]);
        }
        Some(candidate)
    }

    /// Shape a paragraph and optionally collect each visible line’s largest text size.
    fn shape_paragraph(
        &mut self,
        para: &[RichSpan],
        style: &ComputedStyle,
        shaping: &ParagraphShaping<'_>,
        line_sizes: Option<&mut Vec<f32>>,
    ) -> (f32, f32, usize) {
        let font_system = &mut *self.font_system;
        let ParagraphShaping {
            metrics,
            constraints,
            family,
        } = *shaping;
        let mut buffer = Buffer::new(font_system, metrics);
        buffer.set_wrap(
            font_system,
            if constraints.wrap {
                Wrap::WordOrGlyph
            } else {
                Wrap::None
            },
        );
        // Positive tracking needs a little headroom because it is applied after shaping.
        let wrap_width = constraints.max_width_pt.map(|w| {
            if constraints.wrap && style.letter_spacing > 0.01 {
                text_wrap_width(w)
            } else {
                w
            }
        });
        buffer.set_size(font_system, wrap_width, None);

        let base = base_attrs(style, family);
        let transformed: Vec<String> = para
            .iter()
            .map(|span| {
                span.math.as_deref().map_or_else(
                    || style.text_transform.apply(&span.text),
                    presentlib_math::inline_math_for_shaping,
                )
            })
            .collect();
        let rich: Vec<(&str, Attrs<'_>)> = para
            .iter()
            .zip(&transformed)
            .map(|(span, txt)| (txt.as_str(), rich_span_attrs(span, base, metrics)))
            .collect();
        buffer.set_rich_text(font_system, rich, base, Shaping::Advanced);
        let mut offset = 0;
        let equations: Vec<_> = para
            .iter()
            .zip(&transformed)
            .filter_map(|(span, text)| {
                let start = offset;
                offset += text.len();
                (span.math.is_some() && start < offset).then_some(start..offset)
            })
            .collect();
        let (width, count) = shape_with_atomic_math(
            &mut buffer,
            font_system,
            wrap_width.filter(|_| constraints.wrap),
            style.letter_spacing,
            &equations,
        );
        if let Some(line_sizes) = line_sizes {
            line_sizes.extend(buffer.layout_runs().filter_map(|run| {
                run.glyphs
                    .iter()
                    .filter(|glyph| {
                        run.text
                            .get(glyph.start..glyph.end)
                            .is_some_and(|text| text.chars().any(|ch| !ch.is_whitespace()))
                    })
                    .map(|glyph| glyph.font_size)
                    .reduce(f32::max)
            }));
        }
        let height = if para
            .iter()
            .any(|span| span.font_size.is_some() || span.line_height_pt.is_some())
        {
            buffer
                .layout_runs()
                .map(|run| shaped_line_box(&run, metrics).height)
                .sum::<f32>()
        } else {
            count as f32 * metrics.line_height
        };
        (
            width,
            if count == 0 {
                metrics.line_height
            } else {
                height
            },
            count.max(1),
        )
    }

    fn shape_tabbed_paragraph(
        &mut self,
        para: &[RichSpan],
        style: &ComputedStyle,
        shaping: &ParagraphShaping<'_>,
        stops: &[(f32, &str)],
        mut line_sizes: Option<&mut Vec<f32>>,
    ) -> (f32, f32, usize) {
        let mut line = vec![Vec::new()];
        let mut widest: f32 = 0.0;
        let mut height = 0.0;
        let mut lines = 0;
        let mut finish = |fields: &[Vec<RichSpan>]| {
            let (w, line_height, count) = if fields.len() == 1 {
                self.shape_paragraph(&fields[0], style, shaping, line_sizes.as_deref_mut())
            } else {
                let unwrapped = ParagraphShaping {
                    constraints: TextConstraints {
                        wrap: false,
                        ..shaping.constraints
                    },
                    ..*shaping
                };
                let mut cursor = 0.0;
                let mut height = shaping.metrics.line_height;
                let mut field_sizes = Vec::new();
                for (index, field) in fields.iter().enumerate() {
                    let (width, field_height, _) = self.shape_paragraph(
                        field,
                        style,
                        &unwrapped,
                        line_sizes.as_ref().map(|_| &mut field_sizes),
                    );
                    height = height.max(field_height);
                    if index > 0 {
                        cursor +=
                            presentlib_ir::native_text::tab_offset(stops, cursor, width, || {
                                let mut before_decimal = Vec::new();
                                for span in field {
                                    if let Some((prefix, _)) = span.text.split_once('.') {
                                        before_decimal.push(RichSpan {
                                            text: prefix.to_owned(),
                                            ..span.clone()
                                        });
                                        return self
                                            .shape_paragraph(
                                                &before_decimal,
                                                style,
                                                &unwrapped,
                                                None,
                                            )
                                            .0;
                                    }
                                    before_decimal.push(span.clone());
                                }
                                width
                            });
                    }
                    cursor += width;
                }
                if let Some(sizes) = line_sizes.as_deref_mut() {
                    sizes.extend(field_sizes.into_iter().reduce(f32::max));
                }
                (cursor, height, 1)
            };
            widest = widest.max(w);
            height += line_height;
            lines += count;
        };
        for span in para {
            for (index, segment) in span.text.split('\n').enumerate() {
                if index > 0 {
                    finish(&line);
                    line = vec![Vec::new()];
                }
                for (part, field) in segment.split('\t').enumerate() {
                    if part > 0 {
                        line.push(Vec::new());
                    }
                    if !field.is_empty() {
                        line.last_mut()
                            .expect("line always has a field")
                            .push(RichSpan {
                                text: field.trim_end_matches('\r').to_owned(),
                                ..span.clone()
                            });
                    }
                }
            }
        }
        finish(&line);
        (widest, height, lines)
    }

    /// Measure rich-text paragraphs, returning `(width_pt, height_pt)`.
    pub(crate) fn measure_paragraphs(
        &mut self,
        paragraphs: &[Vec<RichSpan>],
        style: &ComputedStyle,
        constraints: TextConstraints<'_>,
    ) -> (f32, f32) {
        let (width, height, _) = self.measure_text(paragraphs, style, constraints);
        (width, height)
    }

    /// Measure at the min-content width: the widest unbreakable text segment.
    pub(crate) fn measure_min_content(
        &mut self,
        paragraphs: &[Vec<RichSpan>],
        style: &ComputedStyle,
        constraints: TextConstraints<'_>,
    ) -> (f32, f32) {
        if !constraints.wrap {
            return self.measure_paragraphs(
                paragraphs,
                style,
                TextConstraints {
                    max_width_pt: None,
                    ..constraints
                },
            );
        }

        let unwrapped = TextConstraints {
            max_width_pt: None,
            wrap: false,
            ..constraints
        };
        let mut min_content_width = 0.0_f32;
        for paragraph in paragraphs {
            let mut word = Vec::new();
            for span in paragraph {
                if span.display_math {
                    if !word.is_empty() {
                        min_content_width = min_content_width
                            .max(self.measure_paragraphs(&[word.clone()], style, unwrapped).0);
                        word.clear();
                    }
                    min_content_width = min_content_width.max(
                        self.measure_paragraphs(&[vec![span.clone()]], style, unwrapped)
                            .0,
                    );
                    continue;
                }
                if span.math.is_some() {
                    word.push(span.clone());
                    continue;
                }
                let mut start = 0;
                for (index, ch) in span.text.char_indices() {
                    if ch.is_whitespace() {
                        if start < index {
                            word.push(RichSpan {
                                text: span.text[start..index].to_owned(),
                                ..span.clone()
                            });
                        }
                        if !word.is_empty() {
                            min_content_width = min_content_width
                                .max(self.measure_paragraphs(&[word.clone()], style, unwrapped).0);
                            word.clear();
                        }
                        start = index + ch.len_utf8();
                    }
                }
                if start < span.text.len() {
                    word.push(RichSpan {
                        text: span.text[start..].to_owned(),
                        ..span.clone()
                    });
                }
            }
            if !word.is_empty() {
                min_content_width =
                    min_content_width.max(self.measure_paragraphs(&[word], style, unwrapped).0);
            }
        }

        let (_, height) = self.measure_paragraphs(
            paragraphs,
            style,
            TextConstraints {
                max_width_pt: Some(min_content_width.max(1.0)),
                wrap: true,
                ..constraints
            },
        );
        (min_content_width, height)
    }

    /// Measure the text and count visual lines at its resolved wrapping width.
    pub(crate) fn measure_text(
        &mut self,
        paragraphs: &[Vec<RichSpan>],
        style: &ComputedStyle,
        constraints: TextConstraints<'_>,
    ) -> (f32, f32, usize) {
        self.measure_text_lines(paragraphs, style, constraints, None)
    }

    pub(crate) fn measure_text_lines(
        &mut self,
        paragraphs: &[Vec<RichSpan>],
        style: &ComputedStyle,
        constraints: TextConstraints<'_>,
        mut line_sizes: Option<&mut Vec<f32>>,
    ) -> (f32, f32, usize) {
        let font_size = constraints
            .font_size_override
            .unwrap_or(style.font_size)
            .max(MIN_MEASURE_FONT_PT);
        let line_height = measured_line_height(style, font_size);

        if paragraphs.is_empty() {
            return (0.0, line_height, 0);
        }

        let family = shaping_family(style, self.resolver);
        let shaping = ParagraphShaping {
            metrics: Metrics::new(font_size, line_height),
            constraints,
            family: &family,
        };
        let stops = constraints
            .tab_stops
            .and_then(presentlib_ir::native_text::tab_stops)
            .unwrap_or_default();
        let mut total_w = 0.0f32;
        let mut total_h = 0.0f32;
        let mut lines = 0;
        let mut previous = None;

        for para in paragraphs {
            if let [span] = para.as_slice()
                && span.display_math
                && let Some(latex) = &span.math
            {
                let size = span.font_size.unwrap_or(font_size);
                let (width, height) = presentlib_math::measure_math_with_text_font(
                    latex,
                    size,
                    span.font_family.as_deref().unwrap_or(&style.font_family),
                );
                total_w = total_w.max(width);
                total_h += span.math_margin_top_pt + height.max(size) + span.math_margin_bottom_pt;
                lines += 1;
                if let Some(sizes) = line_sizes.as_deref_mut() {
                    sizes.push(size);
                }
                previous = Some(span);
                continue;
            }
            if para.iter().all(|span| span.text.is_empty()) {
                total_h += empty_line_box(para, previous, font_size, line_height).height;
                lines += 1;
                continue;
            }
            let (para_w, para_h, count) = if para.iter().any(|span| span.text.contains('\t')) {
                self.shape_tabbed_paragraph(
                    para,
                    style,
                    &shaping,
                    &stops,
                    line_sizes.as_deref_mut(),
                )
            } else {
                self.shape_paragraph(para, style, &shaping, line_sizes.as_deref_mut())
            };
            total_w = total_w.max(para_w);
            total_h += para_h;
            lines += count;
            previous = para.last();
        }

        (
            total_w * WIDTH_SAFETY_FACTOR + WIDTH_SAFETY_PAD_PT,
            total_h + HEIGHT_SAFETY_PAD_PT,
            lines,
        )
    }

    /// Add shared SVG and native soft breaks to an eligible short heading.
    pub(crate) fn balance_heading(
        &mut self,
        span: &RichSpan,
        style: &ComputedStyle,
        width: f32,
        constraints: TextConstraints<'_>,
    ) -> Result<Vec<RichSpan>, &'static str> {
        if span.text.len() > 240 {
            return Err("the heading is longer than the 240-byte balance limit");
        }
        let words = heading_word_ranges(&span.text);
        if !(2..=18).contains(&words.len()) {
            return Err("balanced headings must contain 2 to 18 words");
        }

        let safe_width = text_wrap_width(width);
        let wrapping = TextConstraints {
            max_width_pt: Some(safe_width),
            wrap: true,
            ..constraints
        };
        let (_, _, line_count) =
            self.measure_text_lines(&[vec![span.clone()]], style, wrapping, None);
        if !(2..=3).contains(&line_count) {
            return Err("balanced headings must resolve to two or three lines");
        }

        // Shape each possible phrase once. Candidate partitions then use a small width table
        // instead of repeatedly invoking the font shaper for the same words.
        let unwrapped = TextConstraints {
            max_width_pt: None,
            wrap: false,
            ..constraints
        };
        let mut widths = vec![vec![f32::INFINITY; words.len() + 1]; words.len()];
        for start in 0..words.len() {
            for end in start + 1..=words.len() {
                let text = &span.text[words[start].start..words[end - 1].end];
                let phrase = RichSpan {
                    text: text.to_owned(),
                    ..span.clone()
                };
                let measured = self
                    .measure_text_lines(&[vec![phrase]], style, unwrapped, None)
                    .0;
                widths[start][end] = text_wrap_width(measured);
            }
        }

        let mut best_score = f32::INFINITY;
        let mut best_cuts = None;
        if line_count == 2 {
            for (cut, suffix) in widths.iter().enumerate().take(words.len()).skip(1) {
                let parts = [widths[0][cut], suffix[words.len()]];
                consider_balance(
                    &parts,
                    safe_width,
                    &mut best_score,
                    &mut best_cuts,
                    vec![cut],
                );
            }
        } else {
            for first in 1..words.len() - 1 {
                for second in first + 1..words.len() {
                    let parts = [
                        widths[0][first],
                        widths[first][second],
                        widths[second][words.len()],
                    ];
                    consider_balance(
                        &parts,
                        safe_width,
                        &mut best_score,
                        &mut best_cuts,
                        vec![first, second],
                    );
                }
            }
        }
        let cuts = best_cuts.ok_or("no balanced two- or three-line break fits the text box")?;
        let mut output = Vec::with_capacity(cuts.len() * 2 + 1);
        let mut start = 0;
        for cut in cuts {
            let byte = words[cut].start;
            output.push(RichSpan {
                text: span.text[start..byte].to_owned(),
                ..span.clone()
            });
            output.push(RichSpan {
                text: "\n".to_owned(),
                ..span.clone()
            });
            start = byte;
        }
        output.push(RichSpan {
            text: span.text[start..].to_owned(),
            ..span.clone()
        });
        Ok(output)
    }

    /// Measure a bullet list (including nested sub-bullets) at an optional max width.
    pub(crate) fn measure_bullets(
        &mut self,
        items: &[BulletItem],
        bullets: BulletMetrics,
        style: &ComputedStyle,
        max_width_pt: Option<f32>,
    ) -> (f32, f32) {
        let BulletMetrics {
            marker,
            indent_pt,
            item_gap_pt,
        } = bullets;
        let flat = flatten_list_items(items, indent_pt, item_gap_pt);
        if flat.is_empty() {
            return (0.0, 0.0);
        }

        let mut total_w = 0.0f32;
        let mut total_h = 0.0f32;
        for (idx, row) in flat.iter().enumerate() {
            let left_indent = if row.item.nested_marker.unwrap_or(marker) == BulletMarker::None {
                row.margin - row.indent
            } else {
                row.margin
            };
            let spans = &row.item.spans;
            let avail = max_width_pt.map(|w| (w - left_indent).max(MIN_BULLET_TEXT_WIDTH_PT));
            let constraints = TextConstraints::wrapping(avail);
            let nested = nested_list_font_size(style, row.depth).map(|size| ComputedStyle {
                font_size: size,
                ..style.clone()
            });
            let row_style = nested.as_ref().unwrap_or(style);
            let (w, h) = self.measure_paragraphs(&[spans.to_vec()], row_style, constraints);
            total_w = total_w.max(w + left_indent);
            total_h += h;
            if idx + 1 < flat.len() {
                total_h += row.gap;
            }
        }
        (total_w, total_h)
    }

    /// Binary-search a smaller font size so text fits within `(max_width, max_height)`.
    pub(crate) fn autofit_columns(
        &mut self,
        paragraphs: &[Vec<RichSpan>],
        style: &ComputedStyle,
        bounds: &TextFitBounds<'_>,
    ) -> f32 {
        let constraints = TextConstraints {
            font_size_override: None,
            max_width_pt: Some(if bounds.wrap && style.letter_spacing <= 0.01 {
                text_wrap_width(bounds.width)
            } else {
                bounds.width
            }),
            wrap: bounds.wrap,
            tab_stops: bounds.tab_stops,
        };
        let fits = |w: f32, h: f32, font_size| {
            w <= bounds.width + 0.002 && h <= bounds.available_height(style, font_size)
        };
        let (w, h) = self.measure_paragraphs(paragraphs, style, constraints);
        if fits(w, h, style.font_size) {
            return style.font_size;
        }
        let mut lo = AUTOFIT_MIN_FONT_PT.min(style.font_size);
        let mut hi = style.font_size;
        for _ in 0..AUTOFIT_SEARCH_STEPS {
            let mid = (lo + hi) * 0.5;
            let trial = TextConstraints {
                font_size_override: Some(mid),
                ..constraints
            };
            let (mw, mh) = self.measure_paragraphs(paragraphs, style, trial);
            if fits(mw, mh, mid) {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        lo
    }
}

fn heading_word_ranges(text: &str) -> Vec<std::ops::Range<usize>> {
    let mut words = Vec::new();
    let mut start = None;
    for (index, ch) in text.char_indices() {
        if ch.is_whitespace() {
            if let Some(word_start) = start.take() {
                words.push(word_start..index);
            }
        } else if start.is_none() {
            start = Some(index);
        }
    }
    if let Some(word_start) = start {
        words.push(word_start..text.len());
    }
    words
}

fn consider_balance(
    widths: &[f32],
    max_width: f32,
    best_score: &mut f32,
    best_cuts: &mut Option<Vec<usize>>,
    cuts: Vec<usize>,
) {
    if widths
        .iter()
        .any(|width| !width.is_finite() || *width > max_width)
    {
        return;
    }
    let mean = widths.iter().sum::<f32>() / widths.len() as f32;
    let score = widths
        .iter()
        .map(|width| (width - mean).powi(2))
        .sum::<f32>();
    if score < *best_score {
        *best_score = score;
        *best_cuts = Some(cuts);
    }
}

/// The font size of a nested list row at `depth` (0 for the first level) when it differs from
/// the list's own: the template's size for that paragraph level, for a list bound to a
/// placeholder that does not set its own size.
pub fn nested_list_font_size(style: &ComputedStyle, depth: usize) -> Option<f32> {
    let size = *style.list_level_font_sizes.get(depth.checked_sub(1)?)?;
    ((size - style.font_size).abs() > 0.01 && size > 0.0).then_some(size)
}

#[cfg(test)]
mod tests {
    use super::*;
    use presentlib_ir::Theme;

    #[test]
    fn clamped_prefixes_keep_graphemes_and_run_formatting() {
        let source = vec![vec![RichSpan {
            bold: Some(true),
            ..RichSpan::plain("A👩‍🔬B")
        }]];
        let mut prefix = prefix_paragraphs(&source, 2);
        append_ellipsis(&mut prefix);
        assert_eq!(prefix[0][0].text, "A👩‍🔬…");
        assert_eq!(prefix[0][0].bold, Some(true));
    }

    #[test]
    fn heading_balancer_adds_soft_breaks_without_changing_source_words() {
        let mut fonts = FontSystem::new();
        let mut text = TextMeasurer {
            font_system: &mut fonts,
            resolver: None,
        };
        let mut style = ComputedStyle::root_default(&Theme::default_theme());
        style.font_family = "monospace".into();
        style.font_size = 16.0;
        let source = "alpha bravo charlie delta echo foxtrot golf hotel";
        let span = RichSpan::plain(source);
        let full_width = text
            .measure_paragraphs(
                &[vec![span.clone()]],
                &style,
                TextConstraints::wrapping(None),
            )
            .0;
        let balanced = text
            .balance_heading(
                &span,
                &style,
                full_width * 0.43,
                TextConstraints::wrapping(None),
            )
            .expect("the short title should balance into two or three lines");
        assert_eq!(
            balanced
                .iter()
                .map(|part| part.text.as_str())
                .collect::<String>()
                .replace('\n', ""),
            source
        );
        assert_eq!(
            balanced.iter().filter(|part| part.text == "\n").count() + 1,
            3
        );
    }

    #[test]
    fn display_math_margins_increase_only_the_paragraph_height() {
        let mut fonts = FontSystem::new();
        let mut text = TextMeasurer {
            font_system: &mut fonts,
            resolver: None,
        };
        let style = ComputedStyle::root_default(&Theme::default_theme());
        let mut equation = RichSpan {
            math: Some("x".into()),
            display_math: true,
            ..RichSpan::plain("x")
        };
        let mut measure =
            |span| text.measure_paragraphs(&[vec![span]], &style, TextConstraints::wrapping(None));
        let (width, height) = measure(equation.clone());
        equation.math_margin_top_pt = 7.0;
        equation.math_margin_bottom_pt = 9.0;
        let (spaced_width, spaced_height) = measure(equation);
        assert_eq!(spaced_width, width);
        assert!((spaced_height - height - 16.0).abs() < 0.001);
    }

    #[test]
    fn larger_inline_run_expands_only_its_visual_line() {
        let mut fonts = FontSystem::new();
        let mut text = TextMeasurer {
            font_system: &mut fonts,
            resolver: None,
        };
        let mut style = ComputedStyle::root_default(&Theme::default_theme());
        style.font_size = 10.0;
        style.line_height = 1.3;
        let tall = RichSpan {
            font_size: Some(24.0),
            line_height_pt: Some(25.2),
            ..RichSpan::plain("225")
        };
        let (_, single) = text.measure_paragraphs(
            &[vec![tall.clone()]],
            &style,
            TextConstraints::wrapping(None),
        );
        let (width, _) = text.measure_paragraphs(
            &[vec![RichSpan::plain("following")]],
            &style,
            TextConstraints::wrapping(None),
        );
        let (_, wrapped) = text.measure_paragraphs(
            &[vec![tall, RichSpan::plain(" following")]],
            &style,
            TextConstraints::wrapping(Some(width.max(56.0))),
        );
        assert!(single >= 25.2, "tall line measured {single}");
        assert!(
            (wrapped - single - 13.0).abs() < 0.01,
            "measured {single} and {wrapped}"
        );
    }

    #[test]
    fn small_lines_in_a_large_placeholder_use_their_own_metrics() {
        let mut fonts = presentlib_fonts::bundled_font_system();
        let mut text = TextMeasurer {
            font_system: &mut fonts,
            resolver: None,
        };
        let mut style = ComputedStyle::root_default(&Theme::default_theme());
        style.font_size = 86.0;
        style.line_height = 1.0;
        let small = RichSpan {
            font_size: Some(28.0),
            line_height_pt: Some(28.0),
            ..RichSpan::plain("Small")
        };
        let title = vec![RichSpan::plain("Title")];
        let constraints = TextConstraints::wrapping(None);
        let (_, tall_height, _) =
            text.measure_text(std::slice::from_ref(&title), &style, constraints);
        let (_, mixed_height, lines) = text.measure_text(
            &[title, vec![small.clone()], vec![], vec![small]],
            &style,
            constraints,
        );
        assert_eq!(lines, 4);
        assert!(
            (mixed_height - tall_height - 84.0).abs() < 0.01,
            "{mixed_height}, {tall_height}"
        );
    }

    #[test]
    fn semibold_wraps_at_the_same_width_as_bold() {
        let mut fonts = FontSystem::new();
        let mut text = TextMeasurer {
            font_system: &mut fonts,
            resolver: None,
        };
        let mut style = ComputedStyle::root_default(&Theme::default_theme());
        style.font_size = 14.0;
        let paragraphs = [vec![RichSpan::plain(
            "Each browser job runs three browsers in turn",
        )]];
        let (width, unwrapped) =
            text.measure_paragraphs(&paragraphs, &style, TextConstraints::wrapping(None));
        let bounds = TextConstraints::wrapping(Some(width * 0.8));
        style.font_weight = presentlib_ir::Weight::Bold;
        let bold = text.measure_paragraphs(&paragraphs, &style, bounds);
        style.font_weight = presentlib_ir::Weight::SemiBold;
        assert_eq!(text.measure_paragraphs(&paragraphs, &style, bounds), bold);
        assert!(bold.1 > unwrapped);
    }

    #[test]
    fn autofit_shrinks_when_single_line_is_too_wide() {
        let mut fonts = FontSystem::new();
        let mut text = TextMeasurer {
            font_system: &mut fonts,
            resolver: None,
        };
        let mut style = ComputedStyle::root_default(&Theme::default_theme());
        style.font_size = 36.0;
        let paragraphs = vec![vec![RichSpan::plain("Wide heading")]];
        let (width, _) = text.measure_paragraphs(
            &paragraphs,
            &style,
            TextConstraints {
                font_size_override: None,
                max_width_pt: None,
                wrap: false,
                tab_stops: None,
            },
        );
        let fitted = text.autofit_columns(
            &paragraphs,
            &style,
            &TextFitBounds {
                width: width * 0.7,
                height: 200.0,
                columns: 1,
                wrap: false,
                tab_stops: None,
            },
        );
        assert!(fitted < style.font_size);
        let (measured, _) = text.measure_paragraphs(
            &paragraphs,
            &style,
            TextConstraints {
                font_size_override: Some(fitted),
                max_width_pt: None,
                wrap: false,
                tab_stops: None,
            },
        );
        assert!(measured <= width * 0.7);
    }

    #[test]
    fn autofit_does_not_enlarge_text_below_the_search_floor() {
        let mut fonts = FontSystem::new();
        let mut text = TextMeasurer {
            font_system: &mut fonts,
            resolver: None,
        };
        let mut style = ComputedStyle::root_default(&Theme::default_theme());
        style.font_size = 5.0;
        let paragraphs = vec![vec![RichSpan::plain("Cannot fit")]];
        assert_eq!(
            text.autofit_columns(
                &paragraphs,
                &style,
                &TextFitBounds {
                    width: 1.0,
                    height: 1.0,
                    columns: 1,
                    wrap: false,
                    tab_stops: None,
                }
            ),
            5.0
        );
    }

    #[test]
    fn positive_tracking_reflows_wrapped_text() {
        let mut fonts = FontSystem::new();
        let mut text = TextMeasurer {
            font_system: &mut fonts,
            resolver: None,
        };
        let mut style = ComputedStyle::root_default(&Theme::default_theme());
        style.font_size = 20.0;
        let paragraphs = vec![vec![RichSpan::plain("AAA AAA AAA")]];
        let (width, untracked_height) =
            text.measure_paragraphs(&paragraphs, &style, TextConstraints::wrapping(None));
        style.letter_spacing = 8.0;
        let (_, tracked_height) = text.measure_paragraphs(
            &paragraphs,
            &style,
            TextConstraints::wrapping(Some(width + 1.0)),
        );
        assert!(tracked_height > untracked_height);
    }
}
