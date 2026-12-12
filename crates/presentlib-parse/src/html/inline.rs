use presentlib_ir::{RawNode as DomNode, RichSpan, TextField};

use crate::css::parse_declarations;

use super::tokenizer::decode_entities;

#[derive(Debug, Clone, Default)]
pub(super) struct InlineCtx {
    bold: Option<bool>,
    italic: Option<bool>,
    underline: Option<bool>,
    strikethrough: Option<bool>,
    color: Option<String>,
    highlight: Option<String>,
    code: bool,
    href: Option<String>,
    superscript: bool,
    subscript: bool,
}

pub(super) fn extract_rich_paragraphs(nodes: &[DomNode]) -> Vec<Vec<RichSpan>> {
    let mut paragraphs: Vec<Vec<RichSpan>> = vec![Vec::new()];
    for node in nodes {
        collect_inline_spans(node, InlineCtx::default(), &mut paragraphs);
    }
    for p in &mut paragraphs {
        trim_spans(p);
    }
    // Remove leading/trailing empty paragraphs if multiple exist
    while paragraphs.len() > 1 && paragraphs.first().is_some_and(|p| p.is_empty()) {
        paragraphs.remove(0);
    }
    while paragraphs.len() > 1 && paragraphs.last().is_some_and(|p| p.is_empty()) {
        paragraphs.pop();
    }
    paragraphs
}

/// The paragraph currently being filled; starts one if none exists yet.
fn current_paragraph(paragraphs: &mut Vec<Vec<RichSpan>>) -> &mut Vec<RichSpan> {
    if paragraphs.is_empty() {
        paragraphs.push(Vec::new());
    }
    let last = paragraphs.len() - 1;
    &mut paragraphs[last]
}

impl InlineCtx {
    /// A span carrying all of the inherited formatting.
    fn span(&self, text: String) -> RichSpan {
        RichSpan {
            text,
            bold: self.bold,
            italic: self.italic,
            underline: self.underline,
            strikethrough: self.strikethrough,
            color: self.color.clone(),
            highlight: self.highlight.clone(),
            code: self.code,
            href: self.href.clone(),
            superscript: self.superscript,
            subscript: self.subscript,
            ..Default::default()
        }
    }

    /// Context for the children of `el`: this one plus the element's own formatting.
    fn entering(&self, el: &presentlib_ir::RawElement) -> Self {
        let mut next = self.clone();
        match el.tag.as_str() {
            "b" | "strong" => next.bold = Some(true),
            "i" | "em" => next.italic = Some(true),
            "u" => next.underline = Some(true),
            "s" | "del" => next.strikethrough = Some(true),
            "code" => next.code = true,
            "mark" => next.highlight = Some(mark_background(el)),
            "sup" => next.superscript = true,
            "sub" => next.subscript = true,
            "a" => {
                if let Some(href) = el.attrs.get("href") {
                    next.href = Some(href.clone());
                }
                next.underline = Some(true);
            }
            _ => {}
        }
        if let Some(c) = el.attrs.get("color") {
            next.color = Some(c.clone());
        } else if let Some(style) = el.attrs.get("style") {
            for decl in parse_declarations(style) {
                if decl.name == "color" {
                    next.color = Some(decl.value);
                }
            }
        }
        next
    }
}

/// Highlight colour of a `<mark>`: `bg`, `background`, then an inline `background[-color]`.
fn mark_background(el: &presentlib_ir::RawElement) -> String {
    let mut bg = el
        .attrs
        .get("bg")
        .or_else(|| el.attrs.get("background"))
        .cloned();
    if bg.is_none()
        && let Some(style) = el.attrs.get("style")
    {
        for decl in parse_declarations(style) {
            if decl.name == "background" || decl.name == "background-color" {
                bg = Some(decl.value);
            }
        }
    }
    bg.unwrap_or_else(|| "mark".to_string())
}

pub(super) fn collect_inline_spans(
    node: &DomNode,
    ctx: InlineCtx,
    paragraphs: &mut Vec<Vec<RichSpan>>,
) {
    match node {
        DomNode::Text(raw) => {
            let collapsed = collapse_whitespace(raw);
            if !collapsed.is_empty() {
                current_paragraph(paragraphs).push(ctx.span(collapsed));
            }
        }
        DomNode::Element(el) => match el.tag.as_str() {
            "br" | "p" => {
                if !current_paragraph(paragraphs).is_empty() {
                    paragraphs.push(Vec::new());
                }
                if el.tag == "p" {
                    let next = ctx.entering(el);
                    for child in &el.children {
                        collect_inline_spans(child, next.clone(), paragraphs);
                    }
                    if !current_paragraph(paragraphs).is_empty() {
                        paragraphs.push(Vec::new());
                    }
                }
            }
            "m" => push_math_span(el, &ctx, paragraphs),
            "slide-number" => push_field_span(TextField::SlideNumber, &ctx, paragraphs),
            "slide-count" => push_field_span(TextField::SlideCount, &ctx, paragraphs),
            _ => {
                let next = ctx.entering(el);
                for child in &el.children {
                    collect_inline_spans(child, next.clone(), paragraphs);
                }
            }
        },
    }
}

/// Inline `<m>` formula: an italic span that also records the LaTeX source.
fn push_math_span(
    el: &presentlib_ir::RawElement,
    ctx: &InlineCtx,
    paragraphs: &mut Vec<Vec<RichSpan>>,
) {
    let latex = decode_entities(&collect_raw_text(&el.children))
        .trim()
        .to_string();
    if latex.is_empty() {
        return;
    }
    current_paragraph(paragraphs).push(RichSpan {
        text: latex.clone(),
        bold: ctx.bold,
        italic: Some(true),
        underline: ctx.underline,
        color: ctx.color.clone(),
        href: ctx.href.clone(),
        math: Some(latex),
        ..Default::default()
    });
}

/// `<slide-number/>` / `<slide-count/>`: placeholder text plus the field it stands for.
fn push_field_span(field: TextField, ctx: &InlineCtx, paragraphs: &mut Vec<Vec<RichSpan>>) {
    current_paragraph(paragraphs).push(RichSpan {
        field: Some(field),
        ..ctx.span("00".to_string())
    });
}

pub(super) fn collapse_whitespace(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut prev_ws = false;
    for ch in raw.chars() {
        if ch.is_whitespace() {
            if !prev_ws {
                out.push(' ');
                prev_ws = true;
            }
        } else {
            out.push(ch);
            prev_ws = false;
        }
    }
    out
}

pub(super) fn trim_spans(spans: &mut Vec<RichSpan>) {
    if let Some(first) = spans.first_mut() {
        first.text = first.text.trim_start().to_string();
    }
    if let Some(last) = spans.last_mut() {
        last.text = last.text.trim_end().to_string();
    }
    spans.retain(|s| !s.text.is_empty());
}

pub(super) fn collect_raw_text(nodes: &[DomNode]) -> String {
    let mut out = String::new();
    for n in nodes {
        if let DomNode::Text(t) = n {
            out.push_str(t);
        }
    }
    out
}

pub(super) fn collect_plain_text(nodes: &[DomNode]) -> String {
    let mut out = String::new();
    for n in nodes {
        match n {
            DomNode::Text(t) => out.push_str(t),
            DomNode::Element(el) => out.push_str(&collect_plain_text(&el.children)),
        }
    }
    out
}
