//! Text bodies and runs (`<p:txBody>`, `<a:r>`, fields, hyperlinks, inline math).

use presentlib_ir::text::xml_escape;
use presentlib_ir::units::pt_to_hundredths;
use presentlib_ir::{Color, HAlign, RichSpan, TextField, Theme, VAlign};
use presentlib_layout::LayoutNode;

use crate::drawingml::{body_insets_attrs, color_xml};
use crate::emitter::SlideEmitter;
use crate::parts::{SlideCtx, SlideRel, add_rel, office_rel_type};

/// Defaults a run inherits from the shape (or table cell) that contains it.
pub(crate) struct RunStyle<'a> {
    pub font_size_pt: f32,
    pub bold: bool,
    pub italic: bool,
    pub color: Color,
    pub opacity: f32,
    pub font_family: &'a str,
    /// Slide position for `slidenum` / slide-count fields; `None` outside slide shapes (e.g. tables).
    pub slide: Option<SlideCtx>,
}

impl<'a> RunStyle<'a> {
    pub(crate) fn for_node(ln: &'a LayoutNode, slide: Option<SlideCtx>) -> Self {
        Self {
            font_size_pt: ln.effective_font_size,
            bold: ln.style.font_weight.is_bold(),
            italic: ln.style.italic,
            color: ln.style.color,
            opacity: ln.style.opacity,
            font_family: &ln.style.font_family,
            slide,
        }
    }
}

fn bold_italic_attrs(bold: bool, italic: bool) -> (&'static str, &'static str) {
    (if bold { "1" } else { "0" }, if italic { "1" } else { "0" })
}

fn text_anchor(node: &LayoutNode) -> &'static str {
    match node.style.vertical_align {
        VAlign::Top => "t",
        VAlign::Middle => "ctr",
        VAlign::Bottom => "b",
    }
}

fn paragraph_align(node: &LayoutNode) -> &'static str {
    match node.style.text_align {
        HAlign::Left => "l",
        HAlign::Center => "ctr",
        HAlign::Right => "r",
        HAlign::Justify => "just",
    }
}

/// A `slidenum` field or a literal slide-count run, styled like a normal run.
fn field_run_xml(
    field: TextField,
    slide: SlideCtx,
    style: &RunStyle<'_>,
    color: Color,
    bold: bool,
    italic: bool,
) -> String {
    let (b, i) = bold_italic_attrs(bold, italic);
    let rpr = format!(
        "<a:rPr lang=\"en-US\" sz=\"{sz}\" b=\"{b}\" i=\"{i}\" dirty=\"0\"><a:solidFill>{}</a:solidFill><a:latin typeface=\"{}\"/></a:rPr>",
        color_xml(color, style.opacity),
        xml_escape(style.font_family),
        sz = pt_to_hundredths(style.font_size_pt),
    );
    match field {
        TextField::SlideNumber => format!(
            "<a:fld id=\"{{B6F15528-F159-4107-2D40-2645B0B1B221}}\" type=\"slidenum\">{rpr}<a:t>{}</a:t></a:fld>",
            slide.slide_num
        ),
        TextField::SlideCount => format!("<a:r>{rpr}<a:t>{}</a:t></a:r>", slide.slide_count),
    }
}

/// `<a:hlinkClick>` for a span's `href`, registering the external relationship it points at.
fn hyperlink_xml(href: Option<&str>, rels: &mut Vec<SlideRel>) -> String {
    match href {
        Some(href) => {
            let rid = add_rel(rels, office_rel_type("hyperlink"), href.to_string(), true);
            format!("<a:hlinkClick r:id=\"{rid}\"/>")
        }
        None => String::new(),
    }
}

fn underline_attr(span: &RichSpan) -> &'static str {
    if span.underline.unwrap_or(false) {
        " u=\"sng\""
    } else {
        ""
    }
}

fn baseline_attr(span: &RichSpan) -> &'static str {
    if span.superscript {
        " baseline=\"30000\""
    } else if span.subscript {
        " baseline=\"-25000\""
    } else {
        ""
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
        return presentlib_math::latex_to_omml_inline(
            latex,
            style.font_size_pt,
            &color.to_ooxml_hex(),
        );
    }

    let bold = span.bold.unwrap_or(style.bold);
    let italic = span.italic.unwrap_or(style.italic);

    if let (Some(field), Some(slide)) = (span.field, style.slide) {
        return field_run_xml(field, slide, style, color, bold, italic);
    }

    let (b, i) = bold_italic_attrs(bold, italic);
    let hlink = hyperlink_xml(span.href.as_deref(), rels);
    format!(
        "<a:r><a:rPr lang=\"en-US\" sz=\"{sz}\" b=\"{b}\" i=\"{i}\"{u}{bl} dirty=\"0\"><a:solidFill>{clr}</a:solidFill><a:latin typeface=\"{font}\"/>{hlink}</a:rPr><a:t>{text}</a:t></a:r>",
        sz = pt_to_hundredths(style.font_size_pt),
        u = underline_attr(span),
        bl = baseline_attr(span),
        clr = color_xml(color, style.opacity),
        font = xml_escape(style.font_family),
        text = xml_escape(&span.text)
    )
}

impl SlideEmitter<'_> {
    /// A run styled by the shape that contains it.
    pub(crate) fn build_run_xml(&mut self, span: &RichSpan, ln: &LayoutNode) -> String {
        let style = RunStyle::for_node(ln, Some(self.sctx));
        build_rich_run_xml(span, &style, self.theme, &mut self.rels)
    }

    pub(crate) fn build_tx_body(
        &mut self,
        ln: &LayoutNode,
        paragraphs: &[Vec<RichSpan>],
        wrap: bool,
    ) -> String {
        let wrap_attr = if wrap { "square" } else { "none" };
        let anchor = text_anchor(ln);
        let insets = body_insets_attrs(&ln.style);
        let algn = paragraph_align(ln);
        let ln_spc_pct = (ln.style.line_height * 100000.0).round() as i32;

        let mut s = format!(
            "        <p:txBody>\n          <a:bodyPr wrap=\"{wrap_attr}\" {insets} anchor=\"{anchor}\"><a:noAutofit/></a:bodyPr>\n          <a:lstStyle/>\n"
        );

        if paragraphs.is_empty() {
            s.push_str(&format!(
                "          <a:p><a:pPr algn=\"{algn}\"/><a:endParaRPr lang=\"en-US\"/></a:p>\n"
            ));
        } else {
            for para in paragraphs {
                s.push_str(&format!(
                    "          <a:p><a:pPr algn=\"{algn}\"><a:lnSpc><a:spcPct val=\"{ln_spc_pct}\"/></a:lnSpc></a:pPr>"
                ));
                for span in para {
                    s.push_str(&self.build_run_xml(span, ln));
                }
                s.push_str("</a:p>\n");
            }
        }
        s.push_str("        </p:txBody>\n");
        s
    }
}
