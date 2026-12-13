use std::borrow::Cow;

use cosmic_text::{Attrs, Buffer, Family, FontSystem, Metrics, Shaping, Style, Weight, Wrap};
use presentlib_ir::text::flatten_bullets;
use presentlib_ir::{BulletItem, BulletMarker, FontResolver, RichSpan};
use presentlib_style::ComputedStyle;

/// Smallest font size (pt) the measurer will shape.
const MIN_MEASURE_FONT_PT: f32 = 4.0;
/// Line height is never tighter than this multiple of the font size.
const MIN_LINE_HEIGHT_RATIO: f32 = 1.05;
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
fn span_attrs<'a>(span: &RichSpan, base: Attrs<'a>) -> Attrs<'a> {
    let mut attrs = base;
    match span.bold {
        Some(true) => attrs = attrs.weight(Weight::BOLD),
        Some(false) => attrs = attrs.weight(Weight::NORMAL),
        None => {}
    }
    if span.italic == Some(true) {
        attrs = attrs.style(Style::Italic);
    }
    attrs
}

/// Shape one non-empty paragraph, returning `(widest_line_pt, line_count)`.
fn shape_paragraph(
    font_system: &mut FontSystem,
    para: &[RichSpan],
    style: &ComputedStyle,
    metrics: Metrics,
    constraints: &TextConstraints,
    family: &str,
) -> (f32, usize) {
    let mut buffer = Buffer::new(font_system, metrics);
    buffer.set_wrap(
        font_system,
        if constraints.wrap {
            Wrap::WordOrGlyph
        } else {
            Wrap::None
        },
    );
    buffer.set_size(font_system, constraints.max_width_pt, None);

    let base = base_attrs(style, family);
    let transformed: Vec<String> = para
        .iter()
        .map(|span| style.text_transform.apply(&span.text))
        .collect();
    let rich: Vec<(&str, Attrs<'_>)> = para
        .iter()
        .zip(&transformed)
        .map(|(span, txt)| (txt.as_str(), span_attrs(span, base)))
        .collect();
    buffer.set_rich_text(font_system, rich, base, Shaping::Advanced);
    buffer.shape_until_scroll(font_system, false);

    let mut widest = 0.0f32;
    let mut line_count = 0usize;
    for run in buffer.layout_runs() {
        let extra = if style.letter_spacing.abs() > 0.01 {
            (run.glyphs.len().saturating_sub(1) as f32) * style.letter_spacing
        } else {
            0.0
        };
        widest = widest.max((run.line_w + extra).max(0.0));
        line_count += 1;
    }
    (widest, line_count.max(1))
}

/// Measure rich-text paragraphs, returning `(width_pt, height_pt)`.
pub fn measure_paragraphs(
    font_system: &mut FontSystem,
    paragraphs: &[Vec<RichSpan>],
    style: &ComputedStyle,
    constraints: TextConstraints,
    resolver: Option<&dyn FontResolver>,
) -> (f32, f32) {
    let font_size = constraints
        .font_size_override
        .unwrap_or(style.font_size)
        .max(MIN_MEASURE_FONT_PT);
    let line_height = (font_size * style.line_height).max(font_size * MIN_LINE_HEIGHT_RATIO);

    if paragraphs.is_empty() {
        return (0.0, line_height);
    }

    let metrics = Metrics::new(font_size, line_height);
    let family = shaping_family(style, resolver);
    let mut total_w = 0.0f32;
    let mut total_h = 0.0f32;

    for (idx, para) in paragraphs.iter().enumerate() {
        if para.iter().all(|span| span.text.is_empty()) {
            total_h += line_height;
            continue;
        }
        let (para_w, line_count) =
            shape_paragraph(font_system, para, style, metrics, &constraints, &family);
        total_w = total_w.max(para_w);
        total_h += line_count as f32 * line_height;
        if idx + 1 < paragraphs.len() {
            total_h += font_size * PARAGRAPH_GAP_RATIO;
        }
    }

    (
        total_w * WIDTH_SAFETY_FACTOR + WIDTH_SAFETY_PAD_PT,
        total_h + HEIGHT_SAFETY_PAD_PT,
    )
}

/// Marker and spacing of a bullet list.
#[derive(Debug, Clone, Copy)]
pub struct BulletMetrics {
    pub marker: BulletMarker,
    pub indent_pt: f32,
    pub item_gap_pt: f32,
}

/// Measure a bullet list (including nested sub-bullets) at an optional max width.
pub fn measure_bullets(
    font_system: &mut FontSystem,
    items: &[BulletItem],
    bullets: BulletMetrics,
    style: &ComputedStyle,
    max_width_pt: Option<f32>,
    resolver: Option<&dyn FontResolver>,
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
        let (w, h) =
            measure_paragraphs(font_system, &[spans.to_vec()], style, constraints, resolver);
        total_w = total_w.max(w + left_indent);
        total_h += h;
        if idx + 1 < flat.len() {
            total_h += item_gap_pt;
        }
    }
    (total_w, total_h)
}

/// Binary-search a smaller font size so text fits within `(max_width, max_height)`.
pub fn autofit_font_size(
    font_system: &mut FontSystem,
    paragraphs: &[Vec<RichSpan>],
    style: &ComputedStyle,
    max_width: f32,
    max_height: f32,
    wrap: bool,
    resolver: Option<&dyn FontResolver>,
) -> f32 {
    let constraints = TextConstraints {
        font_size_override: None,
        max_width_pt: Some(max_width),
        wrap,
    };
    let (_, h) = measure_paragraphs(font_system, paragraphs, style, constraints, resolver);
    if h <= max_height {
        return style.font_size;
    }
    let mut lo = AUTOFIT_MIN_FONT_PT;
    let mut hi = style.font_size;
    for _ in 0..AUTOFIT_SEARCH_STEPS {
        let mid = (lo + hi) * 0.5;
        let trial = TextConstraints {
            font_size_override: Some(mid),
            ..constraints
        };
        let (_, mh) = measure_paragraphs(font_system, paragraphs, style, trial, resolver);
        if mh <= max_height {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    lo
}
