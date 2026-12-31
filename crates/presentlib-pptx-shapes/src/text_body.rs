//! Text bodies and runs (`<p:txBody>`, `<a:r>`, fields, hyperlinks, inline math).
//!
//! A leaf helper of the shape emitters: nothing in here may depend on the sibling emitter
//! modules.

use std::collections::HashMap;

use presentlib_ir::text::{inline_code_font_size, span_highlight_color};
use presentlib_ir::units::{pt_to_emu, pt_to_hundredths};
use presentlib_ir::{
    Color, HAlign, NoteBlock, RichSpan, TemplateTextStyle, TextField, Theme, ThemeFont, VAlign,
    links::{format_custom_show_action, resolve_custom_show_target},
};
use presentlib_layout::LayoutNode;

use presentlib_xml::El;

use presentlib_pptx_core::SlideEmitter;
use presentlib_pptx_core::drawingml::{Insets, color_xml};
use presentlib_pptx_core::parts::{
    SlideCtx, SlideRel, add_rel, office_rel_type, resolve_slide_target,
};
use presentlib_style::{AuthoredText, TextDecoration, TextTransform};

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
    /// The theme font `font_family` refers to; written as `+mj-*` / `+mn-*` when set.
    pub font_theme: Option<ThemeFont>,
    pub math_in_title: bool,
    pub letter_spacing_pt: f32,
    pub text_transform: TextTransform,
    pub text_decoration: TextDecoration,
    pub align: HAlign,
    /// Slide position for `slidenum` / slide-count fields; `None` outside slide shapes (e.g. tables).
    pub slide: Option<SlideCtx>,
    /// Slide anchor lookup (`#slide-N` / `#SlideName`) for internal slide-jump links.
    pub slide_targets: Option<&'a HashMap<String, usize>>,
    /// Lowercase custom-show names mapped to their one-based native PowerPoint IDs.
    pub custom_show_targets: Option<&'a HashMap<String, usize>>,
    /// Text style inherited from a template placeholder; run properties equal to it are left
    /// out so PowerPoint applies the layout's values.
    pub inherited: Option<&'a TemplateTextStyle>,
    /// Properties the author declared on the node. They are written even when they equal the
    /// inherited value, so they stay put when the template changes.
    pub authored: AuthoredText,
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
            font_theme: ln.style.font_theme,
            math_in_title: matches!(
                ln.node.tag.as_str(),
                "h1" | "h2" | "h3" | "h4" | "h5" | "h6"
            ) || ln
                .placeholder_match
                .as_ref()
                .is_some_and(|ph| matches!(ph.ph_type.as_deref(), Some("title" | "ctrTitle"))),
            letter_spacing_pt: ln.style.letter_spacing,
            text_transform: ln.style.text_transform,
            text_decoration: ln.style.text_decoration,
            align: ln.style.text_align,
            slide,
            slide_targets: None,
            custom_show_targets: None,
            inherited: None,
            authored: ln.style.authored_text,
        }
    }

    fn inherits_size(&self, size_pt: f32, authored: AuthoredText) -> bool {
        !authored.has(AuthoredText::SIZE)
            && self
                .inherited
                .filter(|t| !t.font_size_from_content)
                .and_then(|t| t.font_size_pt)
                .is_some_and(|inherited| pt_to_hundredths(inherited) == pt_to_hundredths(size_pt))
    }

    fn inherits_flag(
        &self,
        value: bool,
        authored: bool,
        pick: fn(&TemplateTextStyle) -> Option<bool>,
    ) -> bool {
        !authored && self.inherited.and_then(pick) == Some(value)
    }

    fn inherits_color(&self, color: Color, authored: AuthoredText) -> bool {
        !authored.has(AuthoredText::COLOR)
            && (self.opacity - 1.0).abs() < 0.001
            && self.inherited.and_then(|t| t.color) == Some(color)
    }

    fn inherits_family(&self, family: &str, authored: AuthoredText) -> bool {
        !authored.has(AuthoredText::FAMILY)
            && self
                .inherited
                .and_then(|t| t.font_family.as_deref())
                .is_some_and(|inherited| inherited == family)
    }
}

/// The layout text style a node bound to a template placeholder inherits.
pub(crate) fn inherited_text(ln: &LayoutNode) -> Option<&TemplateTextStyle> {
    ln.placeholder_match
        .as_ref()
        .map(|ph| &ph.text)
        .filter(|text| !text.is_empty())
}

fn anchor_value(anchor: VAlign) -> &'static str {
    match anchor {
        VAlign::Top => "t",
        VAlign::Middle => "ctr",
        VAlign::Bottom => "b",
    }
}

pub(crate) fn drawingml_alignment(align: HAlign) -> &'static str {
    match align {
        HAlign::Left => "l",
        HAlign::Center => "ctr",
        HAlign::Right => "r",
        HAlign::Justify => "just",
    }
}

/// `<a:bodyPr>` for a node's text, like [`body_pr`]. A template placeholder leaves out the
/// wrapping, insets and anchor it inherits, and the autofit mode, so the layout's own apply.
pub(crate) fn shape_body_pr(ln: &LayoutNode, wrap: &'static str, anchor: &'static str) -> El {
    let insets = Insets::of(&ln.style);
    let Some(text) = inherited_text(ln) else {
        return body_pr(wrap, insets, anchor);
    };
    let differs = |emu: i64, side: usize| {
        text.insets_pt
            .is_none_or(|layout| (pt_to_emu(layout[side]) - emu).abs() > 127)
            .then_some(emu)
    };
    let layout_wrap = text.wrap.map(|w| if w { "square" } else { "none" });
    El::new("a:bodyPr")
        .attr_opt("wrap", (layout_wrap != Some(wrap)).then_some(wrap))
        .attr_opt("lIns", differs(insets.left, 0))
        .attr_opt("tIns", differs(insets.top, 1))
        .attr_opt("rIns", differs(insets.right, 2))
        .attr_opt("bIns", differs(insets.bottom, 3))
        .attr_opt(
            "anchor",
            (ln.style.authored_text.has(AuthoredText::VERTICAL_ALIGN)
                || text.anchor.map(anchor_value) != Some(anchor))
            .then_some(anchor),
        )
}

/// Whether a paragraph's line spacing is the one its template placeholder inherits.
fn inherits_line_spacing(ln: &LayoutNode, para: &[RichSpan]) -> bool {
    let Some(text) = inherited_text(ln) else {
        return false;
    };
    if ln.style.authored_text.has(AuthoredText::LINE_HEIGHT) {
        return false;
    }
    if presentlib_layout::paragraph_line_spacing(para, &ln.style, ln.effective_font_size).is_some()
    {
        return false;
    }
    match (ln.style.line_height_pt, text.line_spacing_pt) {
        (Some(points), Some(layout)) => pt_to_hundredths(points) == pt_to_hundredths(layout),
        (None, None) => {
            text.line_spacing_pct
                == Some(presentlib_ir::line_spacing::spc_pct_for_line_height(
                    ln.style.line_height,
                ))
        }
        _ => false,
    }
}

pub(crate) fn text_anchor(node: &LayoutNode) -> &'static str {
    anchor_value(node.style.vertical_align)
}

pub(crate) fn paragraph_align(node: &LayoutNode) -> &'static str {
    drawingml_alignment(node.style.text_align)
}

/// `algn` for a paragraph, or `None` when a template placeholder inherits the same alignment.
fn paragraph_align_attr(node: &LayoutNode) -> Option<&'static str> {
    let algn = paragraph_align(node);
    if node.style.authored_text.has(AuthoredText::ALIGN) {
        return Some(algn);
    }
    let inherited = inherited_text(node)
        .and_then(|t| t.align)
        .map(drawingml_alignment);
    (inherited != Some(algn)).then_some(algn)
}

/// Colour, weight and slant of one run once span overrides are applied to the shape defaults.
#[derive(Clone, Copy)]
struct RunFace {
    color: Color,
    bold: bool,
    italic: bool,
    /// The shape's authored properties plus those the span sets itself.
    authored: AuthoredText,
}

/// `<a:rPr>` for a run, with the shared color/font children and optional hyperlink.
fn run_properties(style: &RunStyle<'_>, face: RunFace, extra: RunPropsExtra<'_>) -> El {
    let font_size_pt = extra.font_size_override.unwrap_or(style.font_size_pt);
    let font_family = extra.font_family_override.unwrap_or(style.font_family);
    let mut authored = face.authored;
    if extra.font_size_override.is_some() {
        authored.record("font-size");
    }
    if extra.font_family_override.is_some() {
        authored.record("font-family");
    }
    let spc = (style.letter_spacing_pt.abs() > 0.01)
        .then(|| (style.letter_spacing_pt * 100.0).round() as i32);
    let lang = extra.lang.unwrap_or("en-US");
    let mut rpr = El::new("a:rPr")
        .attr("lang", lang)
        .attr_opt(
            "sz",
            (!style.inherits_size(font_size_pt, authored)).then(|| pt_to_hundredths(font_size_pt)),
        )
        .attr_opt(
            "b",
            (!style.inherits_flag(face.bold, authored.has(AuthoredText::WEIGHT), |t| t.bold))
                .then_some(u8::from(face.bold)),
        )
        .attr_opt(
            "i",
            (!style.inherits_flag(face.italic, authored.has(AuthoredText::ITALIC), |t| {
                t.italic
            }))
            .then_some(u8::from(face.italic)),
        )
        .attr_opt("u", extra.underline.then_some("sng"))
        .attr_opt("strike", extra.strikethrough.then_some("sngStrike"))
        .attr_opt("baseline", extra.baseline)
        .attr_opt("spc", spc)
        .attr("dirty", 0)
        .child_opt(
            (!style.inherits_color(face.color, authored))
                .then(|| El::new("a:solidFill").raw(color_xml(face.color, style.opacity))),
        );
    if let Some(hl) = extra.highlight {
        rpr = rpr.child(El::new("a:highlight").raw(color_xml(hl, 1.0)));
    }
    if !style.inherits_family(font_family, authored) {
        let theme_font = if extra.font_family_override.is_some() {
            extra.font_theme_override
        } else {
            style.font_theme
        };
        rpr = rpr.children(typeface_children(font_family, theme_font));
    }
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
    let el = El::new("a:endParaRPr")
        .attr("lang", lang.unwrap_or("en-US"))
        .attr_opt(
            "sz",
            (!style.inherits_size(style.font_size_pt, style.authored))
                .then(|| pt_to_hundredths(style.font_size_pt)),
        )
        .attr_opt(
            "b",
            (!style.inherits_flag(style.bold, style.authored.has(AuthoredText::WEIGHT), |t| {
                t.bold
            }))
            .then_some(u8::from(style.bold)),
        )
        .attr_opt(
            "i",
            (!style.inherits_flag(
                style.italic,
                style.authored.has(AuthoredText::ITALIC),
                |t| t.italic,
            ))
            .then_some(u8::from(style.italic)),
        )
        .attr("dirty", 0);
    if style.inherits_family(style.font_family, style.authored) {
        return el;
    }
    el.children(typeface_children(style.font_family, style.font_theme))
}

/// `<a:latin>`, `<a:ea>` and `<a:cs>` for a run's face.
///
/// DrawingML selects a font by script. Carry the requested family for East Asian and
/// complex-script runs as well as Latin; applications can still substitute a font if that
/// family lacks the required glyphs. A theme font is written as its `+mj-*` / `+mn-*`
/// reference, so the text follows the theme when its fonts change.
fn typeface_children(family: &str, theme_font: Option<ThemeFont>) -> [El; 3] {
    let [latin, ea, cs] = match theme_font {
        Some(font) => font.typefaces(),
        None => [family; 3],
    };
    [
        El::new("a:latin").attr("typeface", latin),
        El::new("a:ea").attr("typeface", ea),
        El::new("a:cs").attr("typeface", cs),
    ]
}

/// Optional `<a:rPr>` attributes and children that only some runs carry.
#[derive(Default)]
struct RunPropsExtra<'a> {
    underline: bool,
    strikethrough: bool,
    baseline: Option<i32>,
    highlight: Option<Color>,
    font_family_override: Option<&'a str>,
    font_theme_override: Option<ThemeFont>,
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
            .child(El::new("a:t").text(slide.display_slide_num.to_string()))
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
    custom_show_targets: Option<&HashMap<String, usize>>,
    rels: &mut Vec<SlideRel>,
) -> (Option<String>, Option<String>) {
    let Some(href) = href.filter(|href| presentlib_ir::security::safe_hyperlink(href)) else {
        return (None, None);
    };
    if let Some(targets) = custom_show_targets
        && let Some((show_id, show_and_return)) = resolve_custom_show_target(href, targets)
    {
        return (
            Some(String::new()),
            Some(format_custom_show_action(show_id, show_and_return)),
        );
    }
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
        return (Some(rid), Some("ppaction://hlinksldjump".into()));
    }
    if href.starts_with('#') {
        return (None, None);
    }
    let rid = add_rel(rels, office_rel_type("hyperlink"), href.to_string(), true);
    (Some(rid), None)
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

pub(crate) fn math_text_typeface<'a>(
    style: &RunStyle<'a>,
    theme: &Theme,
    explicit: Option<&'a str>,
) -> &'a str {
    if let Some(family) = explicit {
        return family;
    }
    if let Some(font) = style.font_theme {
        return font.typefaces()[0];
    }
    if !style.authored.has(AuthoredText::FAMILY) {
        if style.math_in_title && style.font_family == theme.heading_font {
            return ThemeFont::Major.typefaces()[0];
        }
        if style.font_family == theme.body_font {
            return ThemeFont::Minor.typefaces()[0];
        }
        if style.font_family == theme.heading_font {
            return ThemeFont::Major.typefaces()[0];
        }
    }
    style.font_family
}

/// Render one rich-text span as a run, field, or inline OMML math.
pub(crate) fn build_rich_run_xml(
    span: &RichSpan,
    style: &RunStyle<'_>,
    theme: &Theme,
    rels: &mut Vec<SlideRel>,
) -> String {
    if span.text == "\n" && span.field.is_none() && span.math.is_none() {
        let props = El::new("a:rPr").attr_opt(
            "sz",
            Some(pt_to_hundredths(
                span.font_size.unwrap_or(style.font_size_pt),
            )),
        );
        return El::new("a:br").child(props).to_xml();
    }
    let color = span
        .color
        .as_deref()
        .and_then(|c| theme.resolve_color(c))
        .unwrap_or(style.color);

    if let Some(latex) = &span.math {
        let render = if span.display_math {
            presentlib_math::latex_to_omml_display_with_fonts
        } else {
            presentlib_math::latex_to_omml_inline_with_fonts
        };
        return render(
            latex,
            span.font_size.unwrap_or(style.font_size_pt),
            &color.to_ooxml_hex(),
            style.align,
            (
                span.font_theme.map_or_else(
                    || math_text_typeface(style, theme, span.font_family.as_deref()),
                    |role| role.typefaces()[0],
                ),
                theme.math_font.as_deref().unwrap_or("Cambria Math"),
            ),
        );
    }

    let mut authored = style.authored;
    for (set, name) in [
        (span.color.is_some(), "color"),
        (span.bold.is_some(), "font-weight"),
        (span.italic.is_some(), "font-style"),
        (span.font_size.is_some(), "font-size"),
        (span.font_family.is_some(), "font-family"),
    ] {
        if set {
            authored.record(name);
        }
    }
    let face = RunFace {
        color,
        bold: span.bold.unwrap_or(style.bold),
        italic: span.italic.unwrap_or(style.italic),
        authored,
    };

    if let (Some(field), Some(slide)) = (span.field, style.slide) {
        return field_run_xml(field, slide, style, face);
    }

    let (rid, action) = hyperlink_rel(
        span.href.as_deref(),
        style.slide_targets,
        style.custom_show_targets,
        rels,
    );
    let highlight = span_highlight_color(span, theme);
    let (font_family_override, font_size_override) = if span.code {
        (
            Some(theme.mono_font.as_str()),
            Some(inline_code_font_size(style.font_size_pt)),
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
        font_theme_override: if span.code { None } else { span.font_theme },
        font_size_override,
        hyperlink_rid: rid.as_deref(),
        hyperlink_action: action.as_deref(),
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
    build_run_xml_at_level(em, span, ln, 0)
}

/// A run of a list paragraph at `depth`. A nested level of a list bound to a placeholder is
/// compared with the layout's style for that level, so the sizes it inherits are left out.
pub(crate) fn build_run_xml_at_level(
    em: &mut SlideEmitter<'_>,
    span: &RichSpan,
    ln: &LayoutNode,
    depth: usize,
) -> String {
    let mut style = RunStyle::for_node(ln, Some(em.sctx));
    style.slide_targets = Some(em.slide_targets);
    style.custom_show_targets = Some(em.custom_show_targets);
    style.inherited = inherited_text(ln);
    if depth > 0
        && let Some(level) = ln
            .placeholder_match
            .as_ref()
            .and_then(|ph| ph.levels.get(depth - 1))
    {
        style.inherited = Some(level);
        if let Some(size) = presentlib_layout::nested_list_font_size(&ln.style, depth) {
            style.font_size_pt = ln.effective_font_size * size / ln.style.font_size.max(0.01);
        }
    }
    build_rich_run_xml(span, &style, em.theme, &mut em.rels)
}

pub(crate) fn build_tx_body(
    em: &mut SlideEmitter<'_>,
    ln: &LayoutNode,
    paragraphs: &[Vec<RichSpan>],
    wrap: bool,
) -> String {
    let paragraphs = ln.visible_text.as_deref().unwrap_or(paragraphs);
    let wrap = if ln.style.text_overflow == presentlib_style::TextOverflow::Ellipsis {
        false
    } else {
        wrap
    };
    let mut tx_body = El::new("p:txBody")
        .child(crate::native_text::apply_body(
            shape_body_pr(ln, if wrap { "square" } else { "none" }, text_anchor(ln)),
            ln,
        ))
        .child(El::new("a:lstStyle"));

    // The layout writer moves the style of this empty run into the placeholder's list style.
    let placeholder_prompt;
    let paragraphs = if paragraphs.iter().all(Vec::is_empty)
        && ln
            .placeholder_match
            .as_ref()
            .is_some_and(presentlib_layout::PlaceholderMatch::is_declared)
    {
        placeholder_prompt = [vec![RichSpan::plain("")]];
        &placeholder_prompt
    } else {
        paragraphs
    };
    if paragraphs.is_empty() {
        return tx_body
            .child(
                El::new("a:p")
                    .child(base_paragraph_properties(ln))
                    .child(El::new("a:endParaRPr").attr("lang", paragraph_language(ln))),
            )
            .to_xml();
    }

    let mut previous_nonblank_end = None;
    for (index, para) in paragraphs.iter().enumerate() {
        let blank = para.iter().all(|span| span.text.is_empty());
        let end_span = para.last().or(previous_nonblank_end);
        let spacing_spans = if blank {
            end_span.map_or(&[][..], std::slice::from_ref)
        } else {
            para.as_slice()
        };
        let properties = paragraph_properties(ln, para, spacing_spans, index);
        let runs = paragraph_runs(em, ln, para);
        let end_mark = blank.then(|| blank_paragraph_end(em, ln, end_span));
        tx_body = tx_body.child(
            El::new("a:p")
                .child(properties)
                .raw(runs)
                .child_opt(end_mark),
        );
        if !blank {
            previous_nonblank_end = para.last();
        }
    }
    tx_body.to_xml()
}

fn base_paragraph_properties(ln: &LayoutNode) -> El {
    El::new("a:pPr")
        .attr_opt("algn", paragraph_align_attr(ln))
        .attr_opt(
            "rtl",
            (ln.style.dir == presentlib_ir::TextDir::Rtl).then_some(1),
        )
}

fn paragraph_language(ln: &LayoutNode) -> &str {
    ln.style.lang.as_deref().unwrap_or("en-US")
}

fn paragraph_properties(
    ln: &LayoutNode,
    para: &[RichSpan],
    spacing_spans: &[RichSpan],
    index: usize,
) -> El {
    let properties = crate::native_text::apply_indent(base_paragraph_properties(ln), ln, None);
    let properties = if let Some(equation) = para.first().filter(|span| span.display_math) {
        // Zero explicitly overrides the template's paragraph spacing.
        properties
            .child(El::new("a:lnSpc").child(El::new("a:spcPct").attr("val", 100000)))
            .child(paragraph_space("a:spcBef", equation.math_margin_top_pt))
            .child(paragraph_space("a:spcAft", equation.math_margin_bottom_pt))
    } else {
        properties.child_opt(
            small_paragraph_spacing(spacing_spans, ln.effective_font_size).or_else(|| {
                (!inherits_line_spacing(ln, para))
                    .then(|| mixed_line_spacing(&ln.style, para, ln.effective_font_size))
            }),
        )
    };
    properties
        .child_opt(crate::native_text::paragraph_bullet_font(ln))
        .child_opt(crate::native_text::bullet(
            ln,
            paragraph_bullet_default(ln),
            index == 0,
        ))
        .child_opt(crate::native_text::tabs(ln))
}

fn paragraph_runs(em: &mut SlideEmitter<'_>, ln: &LayoutNode, para: &[RichSpan]) -> String {
    para.iter()
        .map(|span| {
            if span.lang.is_none() && ln.style.lang.is_some() {
                let mut with_lang = span.clone();
                with_lang.lang.clone_from(&ln.style.lang);
                build_run_xml(em, &with_lang, ln)
            } else {
                build_run_xml(em, span, ln)
            }
        })
        .collect()
}

fn blank_paragraph_end(em: &SlideEmitter<'_>, ln: &LayoutNode, span: Option<&RichSpan>) -> El {
    let mut style = RunStyle::for_node(ln, Some(em.sctx));
    style.inherited = inherited_text(ln);
    style.font_size_pt = span
        .and_then(|span| span.font_size)
        .unwrap_or(style.font_size_pt);
    end_paragraph_properties(&style, Some(paragraph_language(ln)))
}

fn paragraph_space(tag: &'static str, points: f32) -> El {
    El::new(tag).child(El::new("a:spcPts").attr("val", pt_to_hundredths(points)))
}

/// Keep the computed pitch on a paragraph made entirely of smaller runs. A relative rule
/// would apply the host's font metrics again. Mixed-size paragraphs retain a relative rule.
fn small_paragraph_spacing(spans: &[RichSpan], base_size: f32) -> Option<El> {
    let first = spans.first()?;
    let size = first.font_size?;
    let pitch = first.line_height_pt?;
    (size < base_size
        && spans
            .iter()
            .all(|span| span.font_size == Some(size) && span.line_height_pt == Some(pitch)))
    .then(|| El::new("a:lnSpc").child(El::new("a:spcPts").attr("val", pt_to_hundredths(pitch))))
}

/// `<a:buNone/>` for a paragraph (not a list item) in a content placeholder: the template's body
/// style usually has bullets, and a paragraph has none.
fn paragraph_bullet_default(ln: &LayoutNode) -> Option<El> {
    let ph = ln.placeholder_match.as_ref()?;
    let bulleted = match ph.ph_type.as_deref() {
        None => true,
        Some(kind) => !matches!(kind, "title" | "ctrTitle" | "ftr" | "sldNum" | "dt" | "hdr"),
    };
    bulleted.then(|| El::new("a:buNone"))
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
        return El::new("a:lnSpc")
            .child(El::new("a:spcPts").attr("val", pt_to_hundredths(points.max(1.0))));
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
        font_theme: None,
        math_in_title: false,
        letter_spacing_pt: 0.0,
        text_transform: TextTransform::None,
        text_decoration: TextDecoration::None,
        align: HAlign::Left,
        slide: None,
        slide_targets: None,
        custom_show_targets: None,
        inherited: None,
        authored: AuthoredText::default(),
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
