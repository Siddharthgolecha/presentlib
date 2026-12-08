use cosmic_text::{Attrs, Buffer, Family, FontSystem, Metrics, Shaping, Style, Weight, Wrap};
use presentlib_ir::{BulletItem, BulletMarker, RichSpan};
use presentlib_style::ComputedStyle;

/// Measure rich-text paragraphs at an optional max width (in points), returning `(width_pt, height_pt)`.
pub fn measure_paragraphs(
    font_system: &mut FontSystem,
    paragraphs: &[Vec<RichSpan>],
    style: &ComputedStyle,
    font_size_override: Option<f32>,
    max_width_pt: Option<f32>,
    wrap: bool,
) -> (f32, f32) {
    let font_size = font_size_override.unwrap_or(style.font_size).max(4.0);
    let line_height = (font_size * style.line_height).max(font_size * 1.05);

    if paragraphs.is_empty() {
        return (0.0, line_height);
    }

    let mut total_w = 0.0f32;
    let mut total_h = 0.0f32;

    for (idx, para) in paragraphs.iter().enumerate() {
        let plain: String = para.iter().map(|s| s.text.as_str()).collect();
        if plain.is_empty() {
            total_h += line_height;
            continue;
        }
        let metrics = Metrics::new(font_size, line_height);
        let mut buffer = Buffer::new(font_system, metrics);
        buffer.set_wrap(
            font_system,
            if wrap { Wrap::WordOrGlyph } else { Wrap::None },
        );
        buffer.set_size(font_system, max_width_pt, None);

        let base_attrs = Attrs::new()
            .family(Family::Name(&style.font_family))
            .weight(Weight(style.font_weight.numeric()))
            .style(if style.italic {
                Style::Italic
            } else {
                Style::Normal
            });

        let rich: Vec<(&str, Attrs)> = para
            .iter()
            .map(|span| {
                let mut a = base_attrs;
                if let Some(true) = span.bold {
                    a = a.weight(Weight::BOLD);
                } else if let Some(false) = span.bold {
                    a = a.weight(Weight::NORMAL);
                }
                if let Some(true) = span.italic {
                    a = a.style(Style::Italic);
                }
                (span.text.as_str(), a)
            })
            .collect();

        buffer.set_rich_text(font_system, rich, base_attrs, Shaping::Advanced);
        buffer.shape_until_scroll(font_system, false);

        let mut para_w = 0.0f32;
        let mut line_count = 0usize;
        for run in buffer.layout_runs() {
            para_w = para_w.max(run.line_w);
            line_count += 1;
        }
        let line_count = line_count.max(1);
        total_w = total_w.max(para_w);
        total_h += line_count as f32 * line_height;
        if idx + 1 < paragraphs.len() {
            total_h += font_size * 0.35;
        }
    }

    // Small safety margin (~2%) to prevent PowerPoint font-substitution rounding wraps
    (total_w * 1.02 + 2.0, total_h + 1.0)
}

/// Measure a bullet list (including nested sub-bullets) at an optional max width.
pub fn measure_bullets(
    font_system: &mut FontSystem,
    items: &[BulletItem],
    marker: BulletMarker,
    indent_pt: f32,
    item_gap_pt: f32,
    style: &ComputedStyle,
    max_width_pt: Option<f32>,
) -> (f32, f32) {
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
        let avail = max_width_pt.map(|w| (w - left_indent).max(20.0));
        let (w, h) = measure_paragraphs(
            font_system,
            &[spans.to_vec()],
            style,
            None,
            avail,
            true,
        );
        total_w = total_w.max(w + left_indent);
        total_h += h;
        if idx + 1 < flat.len() {
            total_h += item_gap_pt;
        }
    }
    (total_w, total_h)
}

fn flatten_bullets<'a>(items: &'a [BulletItem], depth: usize, out: &mut Vec<(usize, &'a [RichSpan])>) {
    for item in items {
        out.push((depth, &item.spans));
        if !item.children.is_empty() {
            flatten_bullets(&item.children, depth + 1, out);
        }
    }
}

/// Binary-search a smaller font size so text fits within `(max_width, max_height)`.
pub fn autofit_font_size(
    font_system: &mut FontSystem,
    paragraphs: &[Vec<RichSpan>],
    style: &ComputedStyle,
    max_width: f32,
    max_height: f32,
    wrap: bool,
) -> f32 {
    let (_, h) = measure_paragraphs(font_system, paragraphs, style, None, Some(max_width), wrap);
    if h <= max_height {
        return style.font_size;
    }
    let mut lo = 6.0f32;
    let mut hi = style.font_size;
    for _ in 0..10 {
        let mid = (lo + hi) * 0.5;
        let (_, mh) =
            measure_paragraphs(font_system, paragraphs, style, Some(mid), Some(max_width), wrap);
        if mh <= max_height {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    lo
}
