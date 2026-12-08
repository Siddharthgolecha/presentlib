//! Fast (<5ms) exact-layout SVG renderer from `LayoutDeck` for `presentlib dev` and previews.

mod composites;

use cosmic_text::{Attrs, Buffer, Family, FontSystem, Metrics, Shaping, Style, Weight, Wrap};
use presentlib_ir::{
    BulletItem, BulletMarker, Color, HAlign, NodeKind, RichSpan, ShapeKind, TextField, Theme,
    VAlign,
};
use presentlib_layout::{LayoutDeck, LayoutNode, LayoutSlide};
use presentlib_style::Background;

#[derive(Clone, Copy)]
struct SlideCtx {
    slide_num: usize,
    slide_count: usize,
}

#[derive(Debug, Clone, Copy, Default)]
pub struct SvgOptions {
    /// Draw dashed layout bounding-box overlays and tag names for debugging.
    pub show_boxes: bool,
}

/// Render every slide in a `LayoutDeck` into standalone SVG strings.
pub fn render_deck_svgs(deck: &LayoutDeck, opts: SvgOptions) -> Vec<String> {
    let mut font_system = FontSystem::new();
    render_deck_svgs_with_fonts(deck, &mut font_system, opts)
}

/// Like [`render_deck_svgs`], reusing an existing `cosmic_text::FontSystem` for sub-5ms rebuilds.
pub fn render_deck_svgs_with_fonts(
    deck: &LayoutDeck,
    font_system: &mut FontSystem,
    opts: SvgOptions,
) -> Vec<String> {
    let total = deck.slides.len();
    deck.slides
        .iter()
        .map(|slide| render_slide_svg_with_count(slide, total, &deck.theme, font_system, opts))
        .collect()
}

/// Render a single `LayoutSlide` into an SVG string.
pub fn render_slide_svg(
    slide: &LayoutSlide,
    theme: &Theme,
    font_system: &mut FontSystem,
    opts: SvgOptions,
) -> String {
    render_slide_svg_with_count(slide, slide.index + 1, theme, font_system, opts)
}

fn render_slide_svg_with_count(
    slide: &LayoutSlide,
    slide_count: usize,
    theme: &Theme,
    font_system: &mut FontSystem,
    opts: SvgOptions,
) -> String {
    let sctx = SlideCtx {
        slide_num: slide.index + 1,
        slide_count,
    };
    let mut defs = String::new();
    let mut body = String::new();
    let mut def_counter = 0usize;

    // Slide background
    if let Some(bg) = &slide.root.style.background {
        let fill = svg_fill(bg, &mut defs, &mut def_counter);
        body.push_str(&format!(
            "  <rect x=\"0\" y=\"0\" width=\"{}\" height=\"{}\" fill=\"{}\"/>\n",
            slide.width_pt, slide.height_pt, fill
        ));
    }

    for child in &slide.root.children {
        emit_svg_node(
            child,
            sctx,
            theme,
            font_system,
            opts,
            &mut defs,
            &mut def_counter,
            &mut body,
        );
    }

    format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 {w} {h}\" width=\"{w}\" height=\"{h}\">\n  <defs>\n{defs}  </defs>\n{body}</svg>\n",
        w = slide.width_pt,
        h = slide.height_pt,
        defs = defs,
        body = body
    )
}

#[allow(clippy::too_many_arguments)]
fn emit_svg_node(
    ln: &LayoutNode,
    sctx: SlideCtx,
    theme: &Theme,
    font_system: &mut FontSystem,
    opts: SvgOptions,
    defs: &mut String,
    def_counter: &mut usize,
    out: &mut String,
) {
    if ln.style.display == presentlib_style::Display::None {
        return;
    }

    let r = ln.rect;
    let opacity_attr = if (ln.style.opacity - 1.0).abs() > 0.005 {
        format!(" opacity=\"{:.3}\"", ln.style.opacity)
    } else {
        String::new()
    };

    match &ln.node.kind {
        NodeKind::Row { .. }
        | NodeKind::Column { .. }
        | NodeKind::Grid { .. }
        | NodeKind::Stack { .. }
        | NodeKind::Box { .. } => {
            if ln.node.grouped {
                out.push_str("  <g data-group=\"true\">\n");
            }
            if ln.style.background.is_some()
                || (ln.style.border_width > 0.0 && ln.style.border_color.is_some())
            {
                emit_rect(ln, &opacity_attr, defs, def_counter, out);
            }
            for child in &ln.children {
                emit_svg_node(child, sctx, theme, font_system, opts, defs, def_counter, out);
            }
            if ln.node.grouped {
                out.push_str("  </g>\n");
            }
        }
        NodeKind::Text {
            paragraphs, wrap, ..
        } => {
            if ln.style.background.is_some()
                || (ln.style.border_width > 0.0 && ln.style.border_color.is_some())
            {
                emit_rect(ln, &opacity_attr, defs, def_counter, out);
            }
            emit_paragraphs_svg(ln, paragraphs, *wrap, sctx, theme, font_system, out);
        }
        NodeKind::Bullets {
            items,
            marker,
            indent_pt,
            item_gap_pt,
        } => {
            if ln.style.background.is_some()
                || (ln.style.border_width > 0.0 && ln.style.border_color.is_some())
            {
                emit_rect(ln, &opacity_attr, defs, def_counter, out);
            }
            emit_bullets_svg(
                ln,
                items,
                *marker,
                *indent_pt,
                *item_gap_pt,
                sctx,
                theme,
                font_system,
                out,
            );
        }
        NodeKind::Shape { shape, label } => {
            let fill = ln
                .style
                .background
                .as_ref()
                .map(|bg| svg_fill(bg, defs, def_counter))
                .unwrap_or_else(|| "none".to_string());
            let stroke = stroke_attrs(&ln.style);
            match shape {
                ShapeKind::Ellipse | ShapeKind::Circle => {
                    out.push_str(&format!(
                        "  <ellipse cx=\"{:.2}\" cy=\"{:.2}\" rx=\"{:.2}\" ry=\"{:.2}\" fill=\"{fill}\"{stroke}{opacity_attr}/>\n",
                        r.x + r.width / 2.0,
                        r.y + r.height / 2.0,
                        r.width / 2.0,
                        r.height / 2.0
                    ));
                }
                ShapeKind::Diamond => {
                    let pts = format!(
                        "{:.2},{:.2} {:.2},{:.2} {:.2},{:.2} {:.2},{:.2}",
                        r.x + r.width / 2.0,
                        r.y,
                        r.x + r.width,
                        r.y + r.height / 2.0,
                        r.x + r.width / 2.0,
                        r.y + r.height,
                        r.x,
                        r.y + r.height / 2.0
                    );
                    out.push_str(&format!(
                        "  <polygon points=\"{pts}\" fill=\"{fill}\"{stroke}{opacity_attr}/>\n"
                    ));
                }
                ShapeKind::Triangle => {
                    let pts = format!(
                        "{:.2},{:.2} {:.2},{:.2} {:.2},{:.2}",
                        r.x + r.width / 2.0,
                        r.y,
                        r.x + r.width,
                        r.y + r.height,
                        r.x,
                        r.y + r.height
                    );
                    out.push_str(&format!(
                        "  <polygon points=\"{pts}\" fill=\"{fill}\"{stroke}{opacity_attr}/>\n"
                    ));
                }
                _ => {
                    let rx = if *shape == ShapeKind::Rounded {
                        ln.style.border_radius.max(6.0)
                    } else {
                        ln.style.border_radius
                    };
                    out.push_str(&format!(
                        "  <rect x=\"{:.2}\" y=\"{:.2}\" width=\"{:.2}\" height=\"{:.2}\" rx=\"{:.2}\" fill=\"{fill}\"{stroke}{opacity_attr}/>\n",
                        r.x, r.y, r.width, r.height, rx
                    ));
                }
            }
            if let Some(paras) = label {
                emit_paragraphs_svg(ln, paras, true, sctx, theme, font_system, out);
            }
        }
        NodeKind::Divider { .. } => {
            let color = ln
                .style
                .border_color
                .unwrap_or_else(|| theme.resolve_color("border").unwrap_or(Color::rgb(224, 224, 224)));
            out.push_str(&format!(
                "  <rect x=\"{:.2}\" y=\"{:.2}\" width=\"{:.2}\" height=\"{:.2}\" fill=\"{}\"/>\n",
                r.x,
                r.y,
                r.width.max(0.5),
                r.height.max(0.5),
                color.to_css()
            ));
        }
        NodeKind::Image { src, .. } => {
            out.push_str(&format!(
                "  <image x=\"{:.2}\" y=\"{:.2}\" width=\"{:.2}\" height=\"{:.2}\" href=\"{}\" preserveAspectRatio=\"xMidYMid meet\"/>\n",
                r.x,
                r.y,
                r.width,
                r.height,
                svg_escape(src)
            ));
        }
        NodeKind::Spacer => {}
        NodeKind::Math { latex } => {
            if ln.style.background.is_some()
                || (ln.style.border_width > 0.0 && ln.style.border_color.is_some())
            {
                emit_rect(ln, &opacity_attr, defs, def_counter, out);
            }
            presentlib_math::render_math_svg(
                latex,
                r.x + ln.style.padding.left,
                r.y + ln.style.padding.top,
                (r.width - ln.style.padding.horizontal()).max(1.0),
                (r.height - ln.style.padding.vertical()).max(1.0),
                ln.effective_font_size,
                &ln.style.color.to_css(),
                out,
            );
        }
        NodeKind::Chart(spec) => {
            presentlib_charts::render_chart_svg(
                spec,
                ln.rect.x,
                ln.rect.y,
                ln.rect.width,
                ln.rect.height,
                theme,
                out,
            );
        }
        NodeKind::Table {
            rows,
            col_widths,
            borders,
            header_fill,
            zebra,
        } => {
            composites::emit_table_svg(
                ln,
                rows,
                col_widths,
                *borders,
                header_fill.as_deref(),
                *zebra,
                theme,
                out,
            );
        }
    }

    if opts.show_boxes && ln.node.tag != "spacer" {
        out.push_str(&format!(
            "  <rect x=\"{:.2}\" y=\"{:.2}\" width=\"{:.2}\" height=\"{:.2}\" fill=\"none\" stroke=\"#0F62FE\" stroke-width=\"0.75\" stroke-dasharray=\"3,2\" opacity=\"0.6\"/>\n",
            r.x, r.y, r.width, r.height
        ));
    }
}

fn emit_rect(
    ln: &LayoutNode,
    opacity_attr: &str,
    defs: &mut String,
    def_counter: &mut usize,
    out: &mut String,
) {
    let r = ln.rect;
    let fill = ln
        .style
        .background
        .as_ref()
        .map(|bg| svg_fill(bg, defs, def_counter))
        .unwrap_or_else(|| "none".to_string());
    let stroke = stroke_attrs(&ln.style);
    out.push_str(&format!(
        "  <rect x=\"{:.2}\" y=\"{:.2}\" width=\"{:.2}\" height=\"{:.2}\" rx=\"{:.2}\" fill=\"{fill}\"{stroke}{opacity_attr}/>\n",
        r.x, r.y, r.width, r.height, ln.style.border_radius
    ));
}

fn stroke_attrs(style: &presentlib_style::ComputedStyle) -> String {
    if style.border_width > 0.0
        && let Some(c) = style.border_color
    {
        format!(
            " stroke=\"{}\" stroke-width=\"{:.2}\"",
            c.to_css(),
            style.border_width
        )
    } else {
        String::new()
    }
}

fn svg_fill(bg: &Background, defs: &mut String, counter: &mut usize) -> String {
    match bg {
        Background::Solid(c) => c.to_css(),
        Background::Gradient(g) => {
            *counter += 1;
            let id = format!("grad_{}", *counter);
            let rad = (g.angle - 90.0).to_radians();
            let x1 = 50.0 - 50.0 * rad.cos();
            let y1 = 50.0 - 50.0 * rad.sin();
            let x2 = 50.0 + 50.0 * rad.cos();
            let y2 = 50.0 + 50.0 * rad.sin();
            defs.push_str(&format!(
                "    <linearGradient id=\"{id}\" x1=\"{x1:.1}%\" y1=\"{y1:.1}%\" x2=\"{x2:.1}%\" y2=\"{y2:.1}%\">\n"
            ));
            for stop in &g.stops {
                defs.push_str(&format!(
                    "      <stop offset=\"{:.1}%\" stop-color=\"{}\"/>\n",
                    stop.pos * 100.0,
                    stop.color.to_css()
                ));
            }
            defs.push_str("    </linearGradient>\n");
            format!("url(#{})", id)
        }
    }
}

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

fn build_line_tspans(
    line_start: usize,
    line_end: usize,
    spans_with_ranges: &[(usize, usize, &RichSpan)],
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
        let slice = &plain[lo..hi];
        let mut attrs = String::new();
        if let Some(b) = span.bold {
            attrs.push_str(if b {
                " font-weight=\"700\""
            } else {
                " font-weight=\"400\""
            });
        }
        if span.italic == Some(true) || span.math.is_some() {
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
        if span.superscript {
            attrs.push_str(&format!(
                " baseline-shift=\"super\" font-size=\"{:.2}\"",
                ln.effective_font_size * 0.72
            ));
        } else if span.subscript {
            attrs.push_str(&format!(
                " baseline-shift=\"sub\" font-size=\"{:.2}\"",
                ln.effective_font_size * 0.72
            ));
        }
        if attrs.is_empty() {
            out.push_str(&svg_escape(slice));
        } else {
            out.push_str(&format!("<tspan{attrs}>{}</tspan>", svg_escape(slice)));
        }
    }
    out
}

#[allow(clippy::too_many_arguments)]
fn emit_paragraphs_svg(
    ln: &LayoutNode,
    paragraphs: &[Vec<RichSpan>],
    wrap: bool,
    sctx: SlideCtx,
    theme: &Theme,
    font_system: &mut FontSystem,
    out: &mut String,
) {
    let font_size = ln.effective_font_size;
    let line_height = (font_size * ln.style.line_height).max(font_size * 1.05);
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
        let mut plain = String::new();
        let mut ranges: Vec<(usize, usize, &RichSpan)> = Vec::with_capacity(para.len());
        for sp in para {
            let start = plain.len();
            plain.push_str(&resolve_span_text(sp, sctx));
            let end = plain.len();
            ranges.push((start, end, sp));
        }
        if plain.is_empty() {
            lines.push(String::new());
            continue;
        }
        let mut buf = Buffer::new(font_system, Metrics::new(font_size, line_height));
        buf.set_wrap(
            font_system,
            if wrap { Wrap::WordOrGlyph } else { Wrap::None },
        );
        buf.set_size(font_system, Some(inner_w), None);
        let attrs = Attrs::new()
            .family(Family::Name(&ln.style.font_family))
            .weight(Weight(ln.style.font_weight.numeric()))
            .style(if ln.style.italic {
                Style::Italic
            } else {
                Style::Normal
            });
        buf.set_text(font_system, &plain, attrs, Shaping::Advanced);
        buf.shape_until_scroll(font_system, false);
        for run in buf.layout_runs() {
            let (ls, le) = run_byte_range(&run);
            lines.push(build_line_tspans(ls, le, &ranges, &plain, ln, theme));
        }
    }

    let total_text_h = lines.len() as f32 * line_height;
    let start_y = match ln.style.vertical_align {
        VAlign::Middle => ln.rect.y + ln.style.padding.top + ((inner_h - total_text_h) / 2.0).max(0.0),
        VAlign::Bottom => ln.rect.y + ln.style.padding.top + (inner_h - total_text_h).max(0.0),
        VAlign::Top => ln.rect.y + ln.style.padding.top,
    };

    let font_style = if ln.style.italic { "italic" } else { "normal" };
    for (i, line_markup) in lines.iter().enumerate() {
        let baseline_y = start_y + (i as f32) * line_height + font_size * 0.85;
        out.push_str(&format!(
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

#[allow(clippy::too_many_arguments)]
fn emit_bullets_svg(
    ln: &LayoutNode,
    items: &[BulletItem],
    marker: BulletMarker,
    indent_pt: f32,
    item_gap_pt: f32,
    sctx: SlideCtx,
    theme: &Theme,
    font_system: &mut FontSystem,
    out: &mut String,
) {
    let mut flat: Vec<(usize, &[RichSpan])> = Vec::new();
    flatten_bullets(items, 0, &mut flat);

    let font_size = ln.effective_font_size;
    let line_height = (font_size * ln.style.line_height).max(font_size * 1.05);
    let mut cur_y = ln.rect.y + ln.style.padding.top;
    let base_x = ln.rect.x + ln.style.padding.left;
    let inner_w = (ln.rect.width - ln.style.padding.horizontal()).max(20.0);

    for (idx, (depth, spans)) in flat.iter().enumerate() {
        let left_indent = indent_pt * (*depth as f32 + 1.0);
        let bullet_x = base_x + (*depth as f32) * indent_pt;
        let text_x = base_x + left_indent;
        let prefix = match marker {
            BulletMarker::Bullet => "•".to_string(),
            BulletMarker::Dash => "–".to_string(),
            BulletMarker::Number => format!("{}.", idx + 1),
            BulletMarker::None => String::new(),
        };
        if !prefix.is_empty() {
            out.push_str(&format!(
                "  <text x=\"{:.2}\" y=\"{:.2}\" font-family=\"{}\" font-size=\"{:.2}\" fill=\"{}\">{}</text>\n",
                bullet_x,
                cur_y + font_size * 0.85,
                svg_escape(&ln.style.font_family),
                font_size,
                ln.style.color.to_css(),
                svg_escape(&prefix)
            ));
        }

        let mut plain = String::new();
        let mut ranges: Vec<(usize, usize, &RichSpan)> = Vec::with_capacity(spans.len());
        for sp in *spans {
            let start = plain.len();
            plain.push_str(&resolve_span_text(sp, sctx));
            let end = plain.len();
            ranges.push((start, end, sp));
        }

        let mut buf = Buffer::new(font_system, Metrics::new(font_size, line_height));
        buf.set_wrap(font_system, Wrap::WordOrGlyph);
        buf.set_size(font_system, Some((inner_w - left_indent).max(20.0)), None);
        let attrs = Attrs::new()
            .family(Family::Name(&ln.style.font_family))
            .weight(Weight(ln.style.font_weight.numeric()));
        buf.set_text(font_system, &plain, attrs, Shaping::Advanced);
        buf.shape_until_scroll(font_system, false);

        let mut line_count = 0usize;
        for run in buf.layout_runs() {
            let (ls, le) = run_byte_range(&run);
            let line_markup = build_line_tspans(ls, le, &ranges, &plain, ln, theme);
            let baseline_y = cur_y + (line_count as f32) * line_height + font_size * 0.85;
            out.push_str(&format!(
                "  <text x=\"{:.2}\" y=\"{:.2}\" font-family=\"{}\" font-size=\"{:.2}\" font-weight=\"{}\" fill=\"{}\">{line_markup}</text>\n",
                text_x,
                baseline_y,
                svg_escape(&ln.style.font_family),
                font_size,
                ln.style.font_weight.numeric(),
                ln.style.color.to_css()
            ));
            line_count += 1;
        }
        cur_y += (line_count.max(1) as f32) * line_height + item_gap_pt;
    }
}

fn flatten_bullets<'a>(items: &'a [BulletItem], depth: usize, out: &mut Vec<(usize, &'a [RichSpan])>) {
    for item in items {
        out.push((depth, &item.spans));
        if !item.children.is_empty() {
            flatten_bullets(&item.children, depth + 1, out);
        }
    }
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

pub(crate) fn svg_escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}

#[cfg(test)]
mod tests {
    use super::*;
    use presentlib_layout::layout_deck;
    use presentlib_parse::parse_deck_str;
    use presentlib_style::style_deck;

    #[test]
    fn renders_svg_from_layout_deck() {
        let html = r#"
        <deck title="SVG Test">
          <slide padding="24pt">
            <h1>Hello SVG</h1>
          </slide>
        </deck>
        "#;
        let deck = parse_deck_str(html, None).unwrap();
        let styled = style_deck(&deck);
        let laid = layout_deck(&styled);
        let svgs = render_deck_svgs(&laid, SvgOptions::default());
        assert_eq!(svgs.len(), 1);
        assert!(svgs[0].contains("<svg"));
        assert!(svgs[0].contains("Hello SVG"));
    }

    #[test]
    fn renders_rich_tspans_math_and_slide_fields() {
        let html = r##"
        <deck title="Rich SVG">
          <footer><p><slide-number /> / <slide-count /></p></footer>
          <slide padding="24pt">
            <p>Normal <b>Bold</b> <i>Italic</i> <span color="#FF0000">Red</span> <m>x^2</m></p>
            <math>\frac{a}{b}</math>
          </slide>
        </deck>
        "##;
        let deck = parse_deck_str(html, None).unwrap();
        let styled = style_deck(&deck);
        let laid = layout_deck(&styled);
        let svgs = render_deck_svgs(&laid, SvgOptions::default());
        assert_eq!(svgs.len(), 1);
        let svg = &svgs[0];
        assert!(svg.contains("<tspan"));
        assert!(svg.contains("font-weight=\"700\""));
        assert!(svg.contains("font-style=\"italic\""));
        assert!(svg.to_ascii_lowercase().contains("#ff0000"));
        assert!(svg.contains("1 / 1"));
    }
}
