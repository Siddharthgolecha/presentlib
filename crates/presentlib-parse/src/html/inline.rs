use std::sync::Arc;

use presentlib_ir::{
    RawElement, RawNode as DomNode, RichSpan, SourceBranch, SourceElement, TextField,
};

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
    lang: Option<String>,
    tooltip: Option<String>,
    small: bool,
    kbd: bool,
    ins: bool,
    abbr: Option<String>,
    retain_source: bool,
    source_path: Vec<SourceBranch>,
}

pub(super) fn extract_rich_paragraphs(nodes: &[DomNode]) -> Vec<Vec<RichSpan>> {
    extract_paragraphs(nodes, false)
}

pub(super) fn extract_rich_paragraphs_with_source(nodes: &[DomNode]) -> Vec<Vec<RichSpan>> {
    extract_paragraphs(nodes, true)
}

fn extract_paragraphs(nodes: &[DomNode], retain_source: bool) -> Vec<Vec<RichSpan>> {
    let mut paragraphs: Vec<Vec<RichSpan>> = vec![Vec::new()];
    let ctx = InlineCtx {
        retain_source,
        ..Default::default()
    };
    collect_inline_siblings(nodes, &ctx, &mut paragraphs, false);
    if paragraphs.iter().flatten().any(|span| span.display_math) {
        // Indentation between blocks is not an authored blank line.
        paragraphs.retain(|row| {
            row.is_empty()
                || row.iter().any(|span| {
                    span.text == "\n" || !span.text.trim_matches(is_html_whitespace).is_empty()
                })
        });
    }
    for p in &mut paragraphs {
        if retain_source {
            trim_source_spans(p);
        } else {
            trim_spans(p);
        }
    }
    while paragraphs.len() > 1 && paragraphs.first().is_some_and(Vec::is_empty) {
        paragraphs.remove(0);
    }
    while paragraphs.len() > 1 && paragraphs.last().is_some_and(Vec::is_empty) {
        paragraphs.pop();
    }
    // Keep explicit breaks until after removing the empty boundary paragraphs created by <p>.
    paragraphs
        .into_iter()
        .flat_map(|paragraph| {
            if !paragraph.iter().any(|span| span.text == "\n") {
                return vec![paragraph];
            }
            let mut lines = vec![Vec::new()];
            for span in paragraph {
                if span.text == "\n" {
                    if current_paragraph(&mut lines)
                        .iter()
                        .all(|span| span.text.trim().is_empty())
                        && !span.source_path.is_empty()
                    {
                        current_paragraph(&mut lines).push(RichSpan {
                            text: String::new(),
                            ..span
                        });
                    }
                    lines.push(Vec::new());
                } else {
                    current_paragraph(&mut lines).push(span);
                }
            }
            for line in &mut lines {
                if retain_source {
                    trim_source_spans(line);
                } else {
                    trim_spans(line);
                }
            }
            lines
        })
        .collect()
}

pub(super) fn source_siblings(nodes: &[DomNode]) -> Arc<[SourceElement]> {
    nodes
        .iter()
        .filter_map(|node| {
            let DomNode::Element(element) = node else {
                return None;
            };
            Some(SourceElement {
                tag: element.tag.clone(),
                attrs: element.attrs.clone(),
                inline_style: element
                    .attrs
                    .get("style")
                    .map_or_else(Vec::new, |style| parse_declarations(style)),
                span: element.span,
            })
        })
        .collect()
}

pub(super) fn extract_list_item_spans(
    nodes: &[DomNode],
    source_path: Vec<SourceBranch>,
) -> Vec<RichSpan> {
    let mut paragraphs = vec![Vec::new()];
    let ctx = InlineCtx {
        retain_source: true,
        source_path,
        ..Default::default()
    };
    collect_inline_siblings(nodes, &ctx, &mut paragraphs, true);
    let mut spans = paragraphs.into_iter().flatten().collect();
    trim_spans(&mut spans);
    for span in &mut spans {
        span.source_text = None;
    }
    spans
}

fn collect_inline_siblings(
    nodes: &[DomNode],
    ctx: &InlineCtx,
    paragraphs: &mut Vec<Vec<RichSpan>>,
    skip_lists: bool,
) {
    let siblings = ctx.retain_source.then(|| source_siblings(nodes));
    let mut element_index = 0;
    for node in nodes {
        let source = if matches!(node, DomNode::Element(_)) {
            let index = element_index;
            element_index += 1;
            siblings.as_ref().map(|siblings| SourceBranch {
                index,
                siblings: siblings.clone(),
            })
        } else {
            None
        };
        if !(skip_lists
            && matches!(node, DomNode::Element(el) if matches!(el.tag.as_str(), "ul" | "ol")))
        {
            collect_inline_span(node, ctx, source, paragraphs);
        }
    }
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
            lang: self.lang.clone(),
            tooltip: self.tooltip.clone(),
            small: self.small,
            kbd: self.kbd,
            ins: self.ins,
            abbr: self.abbr.clone(),
            source_path: self.source_path.clone(),
            ..Default::default()
        }
    }

    /// Context for the children of `el`: this one plus the element's own formatting.
    fn entering(&self, el: &RawElement, source: Option<SourceBranch>) -> Self {
        let mut next = self.clone();
        next.source_path.extend(source);
        match el.tag.as_str() {
            "b" | "strong" => next.bold = Some(true),
            "i" | "em" | "cite" | "var" => next.italic = Some(true),
            "u" => next.underline = Some(true),
            "ins" => {
                next.underline = Some(true);
                next.ins = true;
            }
            "s" | "del" => next.strikethrough = Some(true),
            "code" | "samp" => next.code = true,
            "kbd" => {
                next.code = true;
                next.kbd = true;
                if next.highlight.is_none() {
                    next.highlight = Some("surface".to_string());
                }
            }
            "small" => next.small = true,
            "abbr" => {
                next.underline = Some(true);
                if let Some(title) = el.attrs.get("title") {
                    next.abbr = Some(title.clone());
                    next.tooltip = Some(title.clone());
                }
            }
            "mark" => next.highlight = Some(mark_background(el)),
            "sup" => next.superscript = true,
            "sub" => next.subscript = true,
            "a" => {
                if let Some(href) = el.attrs.get("href") {
                    next.href = Some(href.clone());
                }
                if let Some(title) = el.attrs.get("title") {
                    next.tooltip = Some(title.clone());
                }
                next.underline = Some(true);
            }
            _ => {}
        }
        if let Some(lang) = el.attrs.get("lang") {
            next.lang = Some(lang.clone());
        }
        if let Some(title) = el.attrs.get("title")
            && next.tooltip.is_none()
        {
            next.tooltip = Some(title.clone());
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
fn mark_background(el: &RawElement) -> String {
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

fn collect_inline_span(
    node: &DomNode,
    ctx: &InlineCtx,
    source: Option<SourceBranch>,
    paragraphs: &mut Vec<Vec<RichSpan>>,
) {
    match node {
        DomNode::Text(raw) | DomNode::LocatedText { text: raw, .. } => {
            let collapsed = collapse_inline_whitespace(raw);
            if !collapsed.is_empty() {
                let mut span = ctx.span(collapsed);
                if ctx.retain_source {
                    span.source_text = Some(raw.replace("\r\n", "\n").replace('\r', "\n"));
                }
                current_paragraph(paragraphs).push(span);
            }
        }
        DomNode::Element(el) => {
            let next = ctx.entering(el, source);
            match el.tag.as_str() {
                "br" => current_paragraph(paragraphs).push(RichSpan {
                    soft_break: el.attrs.contains_key("soft"),
                    ..next.span("\n".to_owned())
                }),
                "p" => {
                    if !current_paragraph(paragraphs).is_empty() {
                        paragraphs.push(Vec::new());
                    }
                    collect_inline_siblings(&el.children, &next, paragraphs, false);
                    if !current_paragraph(paragraphs).is_empty() {
                        paragraphs.push(Vec::new());
                    }
                }
                "wbr" => {
                    current_paragraph(paragraphs).push(next.span("\u{200B}".to_string()));
                }
                "q" => {
                    current_paragraph(paragraphs).push(next.span("\u{201C}".to_string()));
                    collect_inline_siblings(&el.children, &next, paragraphs, false);
                    current_paragraph(paragraphs).push(next.span("\u{201D}".to_string()));
                }
                "math" => {
                    if !current_paragraph(paragraphs).is_empty() {
                        paragraphs.push(Vec::new());
                    }
                    push_math_span(el, &next, paragraphs);
                    if !current_paragraph(paragraphs).is_empty() {
                        paragraphs.push(Vec::new());
                    }
                }
                "m" => push_math_span(el, &next, paragraphs),
                "slide-number" => push_field_span(TextField::SlideNumber, &next, paragraphs),
                "slide-count" => push_field_span(TextField::SlideCount, &next, paragraphs),
                _ => collect_inline_siblings(&el.children, &next, paragraphs, false),
            }
        }
    }
}

/// Inline `<m>` formula: an italic span that also records the LaTeX source.
fn push_math_span(el: &RawElement, ctx: &InlineCtx, paragraphs: &mut Vec<Vec<RichSpan>>) {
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
        display_math: el.tag == "math",
        font_size: el
            .attrs
            .get("size")
            .and_then(|size| size.trim_end_matches("pt").parse::<f32>().ok())
            .filter(|size| size.is_finite() && *size > 0.0),
        source_path: ctx.source_path.clone(),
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

pub(super) fn is_html_whitespace(ch: char) -> bool {
    matches!(ch, ' ' | '\t' | '\n' | '\u{c}' | '\r')
}

/// Collapse HTML document white space (space, tab, line feed, form feed, carriage return).
/// Other Unicode spaces, such as U+00A0, are content and are kept as written.
pub(super) fn collapse_whitespace(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut prev_ws = false;
    for ch in raw.chars() {
        if is_html_whitespace(ch) {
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

/// Tabs on the same source line are content. Tabs in source indentation are whitespace.
fn collapse_inline_whitespace(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut whitespace = String::new();
    let flush = |out: &mut String, whitespace: &mut String| {
        if whitespace.contains(['\n', '\r']) {
            out.push(' ');
        } else if whitespace.contains('\t') {
            out.extend(whitespace.chars().filter(|&ch| ch == '\t'));
        } else if !whitespace.is_empty() {
            out.push(' ');
        }
        whitespace.clear();
    };
    for ch in raw.chars() {
        if is_html_whitespace(ch) {
            whitespace.push(ch);
        } else {
            flush(&mut out, &mut whitespace);
            out.push(ch);
        }
    }
    flush(&mut out, &mut whitespace);
    out
}

pub(super) fn trim_source_spans(spans: &mut [RichSpan]) {
    for span in spans.iter_mut() {
        span.text = span
            .text
            .trim_start_matches(|ch| is_html_whitespace(ch) && !matches!(ch, '\t' | '\n'))
            .to_string();
        if !span.text.is_empty() {
            break;
        }
    }
    for span in spans.iter_mut().rev() {
        span.text = span
            .text
            .trim_end_matches(|ch| is_html_whitespace(ch) && !matches!(ch, '\t' | '\n'))
            .to_string();
        if !span.text.is_empty() {
            break;
        }
    }
}

pub(super) fn trim_spans(spans: &mut Vec<RichSpan>) {
    if let Some(first) = spans.first_mut() {
        first.text = first
            .text
            .trim_start_matches(|ch| is_html_whitespace(ch) && !matches!(ch, '\t' | '\n'))
            .to_string();
    }
    if let Some(last) = spans.last_mut() {
        last.text = last
            .text
            .trim_end_matches(|ch| is_html_whitespace(ch) && !matches!(ch, '\t' | '\n'))
            .to_string();
    }
    spans.retain(|s| !s.text.is_empty());
}

pub(super) fn collect_raw_text(nodes: &[DomNode]) -> String {
    let mut out = String::new();
    for n in nodes {
        match n {
            DomNode::Text(t) | DomNode::LocatedText { text: t, .. } => out.push_str(t),
            DomNode::Element(_) => {}
        }
    }
    out
}

pub(super) fn collect_plain_text(nodes: &[DomNode]) -> String {
    let mut out = String::new();
    for n in nodes {
        match n {
            DomNode::Text(t) | DomNode::LocatedText { text: t, .. } => out.push_str(t),
            DomNode::Element(el) => out.push_str(&collect_plain_text(&el.children)),
        }
    }
    out
}
