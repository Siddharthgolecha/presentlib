//! Text bodies and runs (`<p:txBody>`, `<a:r>`, fields, hyperlinks, inline math).
//!
//! A leaf helper of the shape emitters: nothing in here may depend on the sibling emitter
//! modules.

use std::collections::HashMap;

use presentlib_ir::units::pt_to_hundredths;
use presentlib_ir::{Color, HAlign, NoteBlock, RichSpan, TextField, Theme, VAlign};
use presentlib_layout::LayoutNode;

use presentlib_xml::El;

use presentlib_pptx_core::SlideEmitter;
use presentlib_pptx_core::drawingml::{Insets, color_xml};
use presentlib_pptx_core::parts::{
    SlideCtx, SlideRel, add_rel, office_rel_type, resolve_slide_target,
};
use presentlib_style::{TextDecoration, TextTransform};

/// Fixed id PowerPoint uses for slide-number fields.
const SLIDE_NUMBER_FIELD_ID: &str = "{B6F15528-F159-4107-2D40-2645B0B1B221}";
/// `baseline` offsets for superscript / subscript runs.
const SUPERSCRIPT_BASELINE: i32 = 30_000;
const SUBSCRIPT_BASELINE: i32 = -25_000;

/// Defaults a run inherits from the shape (or table cell) that contains it.
pub(crate) struct RunStyle<'a> {
    pub font_size_pt: f32,
    pub bold: bool,
    pub italic: bool,
    pub color: Color,
    pub opacity: f32,
    pub font_family: &'a str,
    pub letter_spacing_pt: f32,
    pub text_transform: TextTransform,
    pub text_decoration: TextDecoration,
    pub align: HAlign,
    /// Slide position for `slidenum` / slide-count fields; `None` outside slide shapes (e.g. tables).
    pub slide: Option<SlideCtx>,
    /// Slide anchor lookup (`#slide-N` / `#SlideName`) for internal slide-jump links.
    pub slide_targets: Option<&'a HashMap<String, usize>>,
}

impl<'a> RunStyle<'a> {
    pub fn for_node(ln: &'a LayoutNode, slide: Option<SlideCtx>) -> Self {
        Self {
            font_size_pt: ln.effective_font_size,
            bold: ln.style.font_weight.is_bold(),
            italic: ln.style.italic,
            color: ln.style.color,
            opacity: ln.style.opacity,
            font_family: &ln.style.font_family,
            letter_spacing_pt: ln.style.letter_spacing,
            text_transform: ln.style.text_transform,
            text_decoration: ln.style.text_decoration,
            align: ln.style.text_align,
            slide,
            slide_targets: None,
        }
    }
}

fn text_anchor(node: &LayoutNode) -> &'static str {
    match node.style.vertical_align {
        VAlign::Top => "t",
        VAlign::Middle => "ctr",
        VAlign::Bottom => "b",
    }
}

pub(crate) fn paragraph_align(node: &LayoutNode) -> &'static str {
    drawingml_alignment(node.style.text_align)
}

pub(crate) fn drawingml_alignment(align: HAlign) -> &'static str {
    match align {
        HAlign::Left => "l",
        HAlign::Center => "ctr",
        HAlign::Right => "r",
        HAlign::Justify => "just",
    }
}

/// Colour, weight and slant of one run once span overrides are applied to the shape defaults.
#[derive(Clone, Copy)]
struct RunFace {
    color: Color,
    bold: bool,
    italic: bool,
}

/// `<a:rPr>` for a run, with the shared color/font children and optional hyperlink.
fn run_properties(style: &RunStyle<'_>, face: RunFace, extra: RunPropsExtra<'_>) -> El {
    let font_size_pt = extra.font_size_override.unwrap_or(style.font_size_pt);
    let font_family = extra.font_family_override.unwrap_or(style.font_family);
    let spc = (style.letter_spacing_pt.abs() > 0.01)
        .then(|| (style.letter_spacing_pt * 100.0).round() as i32);
    let lang = extra.lang.unwrap_or("en-US");
    let mut rpr = El::new("a:rPr")
        .attr("lang", lang)
        .attr("sz", pt_to_hundredths(font_size_pt))
        .attr("b", u8::from(face.bold))
        .attr("i", u8::from(face.italic))
        .attr_opt("u", extra.underline.then_some("sng"))
        .attr_opt("strike", extra.strikethrough.then_some("sngStrike"))
        .attr_opt("baseline", extra.baseline)
        .attr_opt("spc", spc)
        .attr("dirty", 0)
        .child(El::new("a:solidFill").raw(color_xml(face.color, style.opacity)));
    if let Some(hl) = extra.highlight {
        rpr = rpr.child(El::new("a:highlight").raw(color_xml(hl, 1.0)));
    }
    // DrawingML selects a font by script. Carry the requested family for
    // East Asian and complex-script runs as well as Latin; applications can
    // still substitute a font if that family lacks the required glyphs.
    rpr = rpr
        .child(El::new("a:latin").attr("typeface", font_family))
        .child(El::new("a:ea").attr("typeface", font_family))
        .child(El::new("a:cs").attr("typeface", font_family));
    if let Some(rid) = extra.hyperlink_rid {
        rpr = rpr.child(
            El::new("a:hlinkClick")
                .attr("r:id", rid)
                .attr_opt("action", extra.hyperlink_action)
                .attr_opt("tooltip", extra.hyperlink_tooltip),
        );
    }
    if let Some(title) = extra.abbr {
        rpr = rpr.child(El::new("a:hlinkMouseOver").attr("tooltip", title));
    }
    rpr
}

/// `<a:endParaRPr>` with the size, weight and face of the paragraph's runs.
///
/// Without it the paragraph mark keeps PowerPoint's default size of 18 pt. The mark sets the
/// height of an empty paragraph, so an empty table cell would make its row taller than the
/// layout planned, and every row below it would move down.
pub(crate) fn end_paragraph_properties(style: &RunStyle<'_>, lang: Option<&str>) -> El {
    El::new("a:endParaRPr")
        .attr("lang", lang.unwrap_or("en-US"))
        .attr("sz", pt_to_hundredths(style.font_size_pt))
        .attr("b", u8::from(style.bold))
        .attr("i", u8::from(style.italic))
        .attr("dirty", 0)
        .child(El::new("a:latin").attr("typeface", style.font_family))
        .child(El::new("a:ea").attr("typeface", style.font_family))
        .child(El::new("a:cs").attr("typeface", style.font_family))
}

/// Optional `<a:rPr>` attributes and children that only some runs carry.
#[derive(Default)]
struct RunPropsExtra<'a> {
    underline: bool,
    strikethrough: bool,
    baseline: Option<i32>,
    highlight: Option<Color>,
    font_family_override: Option<&'a str>,
    font_size_override: Option<f32>,
    hyperlink_rid: Option<&'a str>,
    hyperlink_action: Option<&'a str>,
    hyperlink_tooltip: Option<&'a str>,
    abbr: Option<&'a str>,
    lang: Option<&'a str>,
}

/// A `slidenum` field or a literal slide-count run, styled like a normal run.
fn field_run_xml(field: TextField, slide: SlideCtx, style: &RunStyle<'_>, face: RunFace) -> String {
    let rpr = run_properties(style, face, RunPropsExtra::default());
    match field {
        TextField::SlideNumber => El::new("a:fld")
            .attr("id", SLIDE_NUMBER_FIELD_ID)
            .attr("type", "slidenum")
            .child(rpr)
            .child(El::new("a:t").text(slide.slide_num.to_string()))
            .to_xml(),
        TextField::SlideCount => El::new("a:r")
            .child(rpr)
            .child(El::new("a:t").text(slide.slide_count.to_string()))
            .to_xml(),
    }
}

/// Registers an external hyperlink or internal slide-jump relationship and returns `(rId, Option<action>)`.
fn hyperlink_rel(
    href: Option<&str>,
    slide_targets: Option<&HashMap<String, usize>>,
    rels: &mut Vec<SlideRel>,
) -> (Option<String>, Option<&'static str>) {
    let Some(href) = href.filter(|href| presentlib_ir::security::safe_hyperlink(href)) else {
        return (None, None);
    };
    if href.trim_start().starts_with('#')
        && let Some(targets) = slide_targets
        && let Some(slide_num) = resolve_slide_target(href, targets)
    {
        let rid = add_rel(
            rels,
            office_rel_type("slide"),
            format!("slide{slide_num}.xml"),
            false,
        );
        return (Some(rid), Some("ppaction://hlinksldjump"));
    }
    if href.starts_with('#') {
        return (None, None);
    }
    let rid = add_rel(rels, office_rel_type("hyperlink"), href.to_string(), true);
    (Some(rid), None)
}

fn default_mark_highlight(theme: &Theme) -> Color {
    let bg = theme.background;
    let lum = 0.2126 * (bg.r as f32 / 255.0)
        + 0.7152 * (bg.g as f32 / 255.0)
        + 0.0722 * (bg.b as f32 / 255.0);
    if lum < 0.5 {
        Color::rgb(102, 85, 0)
    } else {
        Color::rgb(255, 243, 163)
    }
}

fn resolve_highlight_color(span: &RichSpan, theme: &Theme) -> Option<Color> {
    if let Some(hl) = &span.highlight {
        if hl.eq_ignore_ascii_case("mark") {
            return Some(default_mark_highlight(theme));
        }
        return theme
            .resolve_color(hl)
            .or_else(|| Some(default_mark_highlight(theme)));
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

/// `baseline` attribute value (1/1000 %) for super/subscript spans.
fn baseline_offset(span: &RichSpan) -> Option<i32> {
    if span.superscript {
        Some(SUPERSCRIPT_BASELINE)
    } else if span.subscript {
        Some(SUBSCRIPT_BASELINE)
    } else {
        None
    }
}

/// Render one rich-text span as a run, field, or inline OMML math.
pub(crate) fn build_rich_run_xml(
    span: &RichSpan,
    style: &RunStyle<'_>,
    theme: &Theme,
    rels: &mut Vec<SlideRel>,
) -> String {
    let color = span
        .color
        .as_deref()
        .and_then(|c| theme.resolve_color(c))
        .unwrap_or(style.color);

    if let Some(latex) = &span.math {
        return presentlib_math::latex_to_omml_inline_aligned(
            latex,
            span.font_size.unwrap_or(style.font_size_pt),
            &color.to_ooxml_hex(),
            style.align,
        );
    }

    let face = RunFace {
        color,
        bold: span.bold.unwrap_or(style.bold),
        italic: span.italic.unwrap_or(style.italic),
    };

    if let (Some(field), Some(slide)) = (span.field, style.slide) {
        return field_run_xml(field, slide, style, face);
    }

    let (rid, action) = hyperlink_rel(span.href.as_deref(), style.slide_targets, rels);
    let highlight = resolve_highlight_color(span, theme);
    let (font_family_override, font_size_override) = if span.code {
        (
            Some(theme.mono_font.as_str()),
            Some((style.font_size_pt * 0.92).max(6.0)),
        )
    } else if span.small {
        (
            span.font_family.as_deref(),
            Some(
                span.font_size
                    .unwrap_or((style.font_size_pt * 0.85).max(6.0)),
            ),
        )
    } else {
        (span.font_family.as_deref(), span.font_size)
    };
    let extra = RunPropsExtra {
        underline: span
            .underline
            .unwrap_or(span.ins || style.text_decoration == TextDecoration::Underline),
        strikethrough: span
            .strikethrough
            .unwrap_or(style.text_decoration == TextDecoration::LineThrough),
        baseline: baseline_offset(span),
        highlight,
        font_family_override,
        font_size_override,
        hyperlink_rid: rid.as_deref(),
        hyperlink_action: action,
        hyperlink_tooltip: span.tooltip.as_deref(),
        abbr: span.abbr.as_deref(),
        lang: span.lang.as_deref(),
    };
    let text = style.text_transform.apply(&span.text);
    El::new("a:r")
        .child(run_properties(style, face, extra))
        .child(El::new("a:t").text(&text))
        .to_xml()
}

/// `<a:bodyPr>` with the node's insets, anchor and no autofit.
pub(crate) fn body_pr(wrap: &str, insets: Insets, anchor: &str) -> El {
    El::new("a:bodyPr")
        .attr("wrap", wrap)
        .attr("lIns", insets.left)
        .attr("tIns", insets.top)
        .attr("rIns", insets.right)
        .attr("bIns", insets.bottom)
        .attr("anchor", anchor)
        .child(El::new("a:noAutofit"))
}

/// A run styled by the shape that contains it.
pub(crate) fn build_run_xml(em: &mut SlideEmitter<'_>, span: &RichSpan, ln: &LayoutNode) -> String {
    let mut style = RunStyle::for_node(ln, Some(em.sctx));
    style.slide_targets = Some(em.slide_targets);
    build_rich_run_xml(span, &style, em.theme, &mut em.rels)
}

pub(crate) fn build_tx_body(
    em: &mut SlideEmitter<'_>,
    ln: &LayoutNode,
    paragraphs: &[Vec<RichSpan>],
    wrap: bool,
) -> String {
    let algn = paragraph_align(ln);

    let mut tx_body = El::new("p:txBody")
        .child(crate::native_text::apply_body(
            body_pr(
                if wrap { "square" } else { "none" },
                Insets::of(&ln.style),
                text_anchor(ln),
            ),
            ln,
        ))
        .child(El::new("a:lstStyle"));

    let rtl = ln.style.dir == presentlib_ir::TextDir::Rtl;
    let default_lang = ln.style.lang.as_deref().unwrap_or("en-US");
    if paragraphs.is_empty() {
        tx_body = tx_body.child(
            El::new("a:p")
                .child(
                    El::new("a:pPr")
                        .attr("algn", algn)
                        .attr_opt("rtl", rtl.then_some(1)),
                )
                .child(El::new("a:endParaRPr").attr("lang", default_lang)),
        );
    } else {
        for (index, para) in paragraphs.iter().enumerate() {
            let ppr = crate::native_text::apply_indent(
                El::new("a:pPr")
                    .attr("algn", algn)
                    .attr_opt("rtl", rtl.then_some(1)),
                ln,
                None,
            )
            .child(mixed_line_spacing(&ln.style, para, ln.effective_font_size))
            .child_opt(crate::native_text::paragraph_bullet_font(ln))
            .child_opt(crate::native_text::bullet(ln, None, index == 0))
            .child_opt(crate::native_text::tabs(ln));
            let runs: String = para
                .iter()
                .map(|span| {
                    if span.lang.is_none() && ln.style.lang.is_some() {
                        let mut with_lang = span.clone();
                        with_lang.lang.clone_from(&ln.style.lang);
                        build_run_xml(em, &with_lang, ln)
                    } else {
                        build_run_xml(em, span, ln)
                    }
                })
                .collect();
            tx_body = tx_body.child(El::new("a:p").child(ppr).raw(runs));
        }
    }
    tx_body.to_xml()
}

pub(crate) fn mixed_line_spacing(
    style: &presentlib_style::ComputedStyle,
    para: &[RichSpan],
    font_size: f32,
) -> El {
    presentlib_layout::paragraph_line_spacing(para, style, font_size).map_or_else(
        || styled_line_spacing(style),
        |spacing| {
            if style.line_height_pt.is_some() {
                El::new("a:lnSpc").child(El::new("a:spcPts").attr("val", pt_to_hundredths(spacing)))
            } else {
                line_spacing(spacing)
            }
        },
    )
}

/// `<a:lnSpc>` for the style's `line-height`: exact points, or a multiplier scaled to PowerPoint's
/// single spacing so lines keep the pitch the layout gave them.
pub(crate) fn styled_line_spacing(style: &presentlib_style::ComputedStyle) -> El {
    if let Some(points) = style.line_height_pt {
        return El::new("a:lnSpc").child(El::new("a:spcPts").attr("val", pt_to_hundredths(points)));
    }
    line_spacing(style.line_height)
}

/// `<a:lnSpc><a:spcPct val="…"/></a:lnSpc>` for a CSS `line-height` multiplier.
pub(crate) fn line_spacing(line_height: f32) -> El {
    El::new("a:lnSpc").child(El::new("a:spcPct").attr(
        "val",
        presentlib_ir::line_spacing::spc_pct_for_line_height(line_height),
    ))
}

/// Build `<a:txBody>` for a slide's speaker notes placeholder from rich note blocks.
pub fn build_notes_tx_body(
    blocks: &[NoteBlock],
    theme: &Theme,
    rels: &mut Vec<SlideRel>,
) -> String {
    let style = RunStyle {
        font_size_pt: 12.0,
        bold: false,
        italic: false,
        color: Color::BLACK,
        opacity: 1.0,
        font_family: &theme.body_font,
        letter_spacing_pt: 0.0,
        text_transform: TextTransform::None,
        text_decoration: TextDecoration::None,
        align: HAlign::Left,
        slide: None,
        slide_targets: None,
    };
    let mut tx_body = El::new("p:txBody")
        .child(El::new("a:bodyPr"))
        .child(El::new("a:lstStyle"));

    if blocks.is_empty() {
        tx_body =
            tx_body.child(El::new("a:p").child(El::new("a:endParaRPr").attr("lang", "en-US")));
        return tx_body.to_xml();
    }

    for block in blocks {
        match block {
            NoteBlock::Paragraph(spans) => {
                let runs: String = spans
                    .iter()
                    .map(|sp| build_rich_run_xml(sp, &style, theme, rels))
                    .collect();
                tx_body = tx_body.child(
                    El::new("a:p")
                        .child(El::new("a:pPr").attr("algn", "l"))
                        .raw(runs),
                );
            }
            NoteBlock::List { ordered, items } => {
                for item_spans in items {
                    let bullet = if *ordered {
                        El::new("a:buAutoNum").attr("type", "arabicPeriod")
                    } else {
                        El::new("a:buChar").attr("char", "•")
                    };
                    let ppr = El::new("a:pPr")
                        .attr("algn", "l")
                        .attr("marL", 228_600)
                        .attr("indent", -228_600)
                        .child(bullet);
                    let runs: String = item_spans
                        .iter()
                        .map(|sp| build_rich_run_xml(sp, &style, theme, rels))
                        .collect();
                    tx_body = tx_body.child(El::new("a:p").child(ppr).raw(runs));
                }
            }
        }
    }
    tx_body.to_xml()
}
