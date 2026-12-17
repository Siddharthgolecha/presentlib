use std::borrow::Cow;

use cosmic_text::{Attrs, Buffer, Family, FontSystem, Metrics, Shaping, Style, Weight, Wrap};
use presentlib_ir::text::flatten_bullets;
use presentlib_ir::{BulletItem, BulletMarker, FontResolver, RichSpan};
use presentlib_style::ComputedStyle;

/// Smallest font size (pt) the measurer will shape.
const MIN_MEASURE_FONT_PT: f32 = 4.0;
/// Line height is never tighter than this multiple of the font size.
const MIN_LINE_HEIGHT_RATIO: f32 = presentlib_ir::line_spacing::MIN_LINE_HEIGHT;
/// Gap between paragraphs, as a fraction of the font size.
const PARAGRAPH_GAP_RATIO: f32 = 0.35;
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
pub struct TextConstraints {
    /// Overrides the style's font size (used by autofit).
    pub font_size_override: Option<f32>,
    /// Maximum line width in points; `None` measures unconstrained.
    pub max_width_pt: Option<f32>,
    /// Whether lines may wrap at `max_width_pt`.
    pub wrap: bool,
}

impl TextConstraints {
    /// Wrapping text constrained to `max_width_pt` at the style's own font size.
    pub fn wrapping(max_width_pt: Option<f32>) -> Self {
        Self {
            font_size_override: None,
            max_width_pt,
            wrap: true,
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
    constraints: TextConstraints,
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
        .weight(Weight(style.font_weight.numeric()))
        .style(if style.italic {
            Style::Italic
        } else {
            Style::Normal
        })
}

/// Per-span overrides layered on top of the paragraph's base attributes.
pub fn rich_span_attrs<'a>(span: &'a RichSpan, base: Attrs<'a>, line_height: f32) -> Attrs<'a> {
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
    if let Some(size) = span.font_size {
        attrs = attrs.metrics(Metrics::new(size.max(MIN_MEASURE_FONT_PT), line_height));
    }
    attrs
}

/// Wrapping budget reserved for the measurement safety margin.
pub fn text_wrap_width(width: f32) -> f32 {
    ((width - WIDTH_SAFETY_PAD_PT) / WIDTH_SAFETY_FACTOR).max(1.0)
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
        && spacing > 0.01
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

pub(crate) struct TextFitBounds {
    pub width: f32,
    pub height: f32,
    pub columns: usize,
    pub wrap: bool,
}

impl TextFitBounds {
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
    style
        .line_height_at(font_size)
        .max(font_size * MIN_LINE_HEIGHT_RATIO)
}

impl TextMeasurer<'_> {
    /// Shape one non-empty paragraph, returning `(widest_line_pt, line_count)`.
    fn shape_paragraph(
        &mut self,
        para: &[RichSpan],
        style: &ComputedStyle,
        shaping: &ParagraphShaping<'_>,
    ) -> (f32, usize) {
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
        // Reserve the same width safety margin used in the returned measurement.
        // Otherwise a wrapped line can fit in the shaper but overflow after padding.
        let wrap_width = constraints.max_width_pt.map(|w| {
            if constraints.wrap {
                text_wrap_width(w)
            } else {
                w
            }
        });
        buffer.set_size(font_system, wrap_width, None);

        let base = base_attrs(style, family);
        let transformed: Vec<String> = para
            .iter()
            .map(|span| style.text_transform.apply(&span.text))
            .collect();
        let rich: Vec<(&str, Attrs<'_>)> = para
            .iter()
            .zip(&transformed)
            .map(|(span, txt)| {
                (
                    txt.as_str(),
                    rich_span_attrs(span, base, metrics.line_height),
                )
            })
            .collect();
        buffer.set_rich_text(font_system, rich, base, Shaping::Advanced);
        shape_with_tracking(
            &mut buffer,
            font_system,
            wrap_width.filter(|_| constraints.wrap),
            style.letter_spacing,
        )
    }

    /// Measure rich-text paragraphs, returning `(width_pt, height_pt)`.
    pub(crate) fn measure_paragraphs(
        &mut self,
        paragraphs: &[Vec<RichSpan>],
        style: &ComputedStyle,
        constraints: TextConstraints,
    ) -> (f32, f32) {
        let font_size = constraints
            .font_size_override
            .unwrap_or(style.font_size)
            .max(MIN_MEASURE_FONT_PT);
        let line_height = measured_line_height(style, font_size);

        if paragraphs.is_empty() {
            return (0.0, line_height);
        }

        let family = shaping_family(style, self.resolver);
        let shaping = ParagraphShaping {
            metrics: Metrics::new(font_size, line_height),
            constraints,
            family: &family,
        };
        let mut total_w = 0.0f32;
        let mut total_h = 0.0f32;

        for (idx, para) in paragraphs.iter().enumerate() {
            if para.iter().all(|span| span.text.is_empty()) {
                total_h += line_height;
                continue;
            }
            let (para_w, line_count) = self.shape_paragraph(para, style, &shaping);
            total_w = total_w.max(para_w);
            total_h += line_count as f32 * line_height;
            if idx + 1 < paragraphs.len()
                && !style
                    .white_space
                    .is_some_and(presentlib_style::WhiteSpace::preserves_breaks)
            {
                total_h += font_size * PARAGRAPH_GAP_RATIO;
            }
        }

        (
            total_w * WIDTH_SAFETY_FACTOR + WIDTH_SAFETY_PAD_PT,
            total_h + HEIGHT_SAFETY_PAD_PT,
        )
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
        let mut flat: Vec<(usize, &[RichSpan])> = Vec::new();
        flatten_bullets(items, 0, &mut flat);
        if flat.is_empty() {
            return (0.0, 0.0);
        }

        let marker_pad = match marker {
            BulletMarker::None => 0.0,
            _ => indent_pt,
        };

        let mut total_w = 0.0f32;
        let mut total_h = 0.0f32;
        for (idx, (depth, spans)) in flat.iter().enumerate() {
            let left_indent = marker_pad + (*depth as f32) * indent_pt;
            let avail = max_width_pt.map(|w| (w - left_indent).max(MIN_BULLET_TEXT_WIDTH_PT));
            let constraints = TextConstraints::wrapping(avail);
            let (w, h) = self.measure_paragraphs(&[spans.to_vec()], style, constraints);
            total_w = total_w.max(w + left_indent);
            total_h += h;
            if idx + 1 < flat.len() {
                total_h += item_gap_pt;
            }
        }
        (total_w, total_h)
    }

    /// Binary-search a smaller font size so text fits within `(max_width, max_height)`.
    pub(crate) fn autofit_columns(
        &mut self,
        paragraphs: &[Vec<RichSpan>],
        style: &ComputedStyle,
        bounds: &TextFitBounds,
    ) -> f32 {
        let constraints = TextConstraints {
            font_size_override: None,
            max_width_pt: Some(bounds.width),
            wrap: bounds.wrap,
        };
        let fits = |w: f32, h: f32, font_size| {
            w <= bounds.width && h <= bounds.available_height(style, font_size)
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

#[cfg(test)]
mod tests {
    use super::*;
    use presentlib_ir::Theme;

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
                    wrap: false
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
