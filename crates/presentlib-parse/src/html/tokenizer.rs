use std::collections::HashMap;
use std::path::Path;

use presentlib_ir::{RawElement as Element, RawNode as DomNode, SourceSpan};
use quick_xml::{Reader, events::Event};

use crate::ParseError;

const MAX_HTML_DEPTH: usize = 128;

pub(super) const VOID_TAGS: &[&str] = &[
    "img",
    "image",
    "hr",
    "divider",
    "br",
    "link",
    "meta",
    "spacer",
    "slot",
    "include",
    "slide-number",
    "slide-count",
    "connector",
    "ref-line",
    "trendline",
    "icon",
];

// ---------------------------------------------------------------------------
// Lenient HTML/Slide Tokenizer & Recursive-Descent Parser
// ---------------------------------------------------------------------------

pub(super) struct HtmlParser<'a> {
    src: &'a str,
    source_file: Option<&'a Path>,
    pos: usize,
    line: usize,
    col: usize,
    remaining: usize,
}

impl<'a> HtmlParser<'a> {
    pub(super) fn new(src: &'a str) -> Self {
        Self {
            src,
            source_file: None,
            pos: 0,
            line: 1,
            col: 1,
            remaining: presentlib_ir::security::limits().html_nodes,
        }
    }

    pub(super) fn from_file(src: &'a str, source_file: &'a Path) -> Self {
        Self {
            source_file: Some(source_file),
            ..Self::new(src)
        }
    }

    fn rest(&self) -> &'a str {
        &self.src[self.pos..]
    }

    fn is_eof(&self) -> bool {
        self.pos >= self.src.len()
    }

    fn peek(&self) -> Option<char> {
        self.rest().chars().next()
    }

    fn bump(&mut self) -> Option<char> {
        let ch = self.peek()?;
        self.pos += ch.len_utf8();
        if ch == '\n' {
            self.line += 1;
            self.col = 1;
        } else {
            self.col += 1;
        }
        Some(ch)
    }

    fn starts_with(&self, s: &str) -> bool {
        self.rest().starts_with(s)
    }

    fn starts_with_ignore_ascii_case(&self, s: &str) -> bool {
        self.rest()
            .get(..s.len())
            .is_some_and(|prefix| prefix.eq_ignore_ascii_case(s))
    }

    fn skip_ws(&mut self) {
        while let Some(c) = self.peek() {
            if c.is_whitespace() {
                self.bump();
            } else {
                break;
            }
        }
    }

    pub(super) fn parse_nodes(
        &mut self,
        stop_tag: Option<&str>,
    ) -> Result<Vec<DomNode>, ParseError> {
        self.parse_nodes_at_depth(stop_tag, 0)
    }

    fn parse_nodes_at_depth(
        &mut self,
        stop_tag: Option<&str>,
        depth: usize,
    ) -> Result<Vec<DomNode>, ParseError> {
        let mut nodes = Vec::new();
        while !self.is_eof() {
            if self.starts_with("<!--") {
                self.skip_comment();
                continue;
            }
            if self.starts_with_ignore_ascii_case("<!doctype") {
                self.skip_until('>');
                continue;
            }
            if self.starts_with("</") {
                let save_pos = self.pos;
                let save_line = self.line;
                let save_col = self.col;
                self.bump(); // <
                self.bump(); // /
                self.skip_ws();
                let close_name = self.read_ident().to_ascii_lowercase();
                self.skip_until('>');
                if stop_tag.is_some_and(|t| t == close_name) {
                    return Ok(nodes);
                }
                // Unmatched closing tag: if we have a stop_tag, restore so parent can match, else ignore
                if stop_tag.is_some() {
                    self.pos = save_pos;
                    self.line = save_line;
                    self.col = save_col;
                    return Ok(nodes);
                }
                continue;
            }
            self.remaining = self
                .remaining
                .checked_sub(1)
                .ok_or_else(|| ParseError::Html {
                    line: self.line,
                    col: self.col,
                    message: "HTML input exceeds the configured node limit".into(),
                })?;
            if self.starts_with("<") {
                let max_depth = presentlib_ir::security::limits()
                    .html_depth
                    .min(MAX_HTML_DEPTH);
                if depth >= max_depth {
                    return Err(ParseError::Html {
                        line: self.line,
                        col: self.col,
                        message: format!("HTML nesting exceeds {max_depth} elements"),
                    });
                }
                let el = self.parse_element(depth + 1)?;
                nodes.push(DomNode::Element(el));
            } else {
                let text = self.read_text();
                if !text.is_empty() {
                    nodes.push(DomNode::Text(decode_entities(&text)));
                }
            }
        }
        Ok(nodes)
    }

    fn parse_element(&mut self, depth: usize) -> Result<Element, ParseError> {
        let element_start = self.pos;
        let span = SourceSpan {
            line: self.line,
            col: self.col,
        };
        self.bump(); // '<'
        let tag = self.read_ident().to_ascii_lowercase();
        if tag.is_empty() {
            return Err(ParseError::Html {
                line: span.line,
                col: span.col,
                message: "expected tag name after '<'".to_string(),
            });
        }

        let (attrs, self_closing) = self.parse_attributes();

        let children = if self_closing || VOID_TAGS.contains(&tag.as_str()) {
            Vec::new()
        } else {
            self.parse_element_children(&tag, element_start, span, depth)?
        };

        Ok(self.make_element(tag, attrs, children, span))
    }

    fn make_element(
        &self,
        tag: String,
        attrs: HashMap<String, String>,
        children: Vec<DomNode>,
        span: SourceSpan,
    ) -> Element {
        Element {
            tag,
            attrs,
            children,
            span,
            source_file: self.source_file.map(Path::to_path_buf),
        }
    }

    fn parse_attributes(&mut self) -> (HashMap<String, String>, bool) {
        let mut attrs = HashMap::new();
        let mut self_closing = false;

        loop {
            self.skip_ws();
            if self.is_eof() {
                break;
            }
            if self.starts_with("/>") {
                self.bump();
                self.bump();
                self_closing = true;
                break;
            }
            if self.starts_with(">") {
                self.bump();
                break;
            }
            let name = self.read_attr_name().to_ascii_lowercase();
            if name.is_empty() {
                self.bump();
                continue;
            }
            self.skip_ws();
            let value = if self.starts_with("=") {
                self.bump();
                self.skip_ws();
                decode_entities(&self.read_attr_value())
            } else {
                String::new()
            };
            attrs.insert(name, value);
        }

        (attrs, self_closing)
    }

    fn parse_element_children(
        &mut self,
        tag: &str,
        element_start: usize,
        span: SourceSpan,
        depth: usize,
    ) -> Result<Vec<DomNode>, ParseError> {
        // Preserve raw SVG markup, including nested viewports and XML comments.
        // Other raw-text elements use ordinary HTML closing-tag rules.
        if matches!(
            tag,
            "style" | "script" | "math" | "m" | "codeblock" | "svg" | "diagram"
        ) {
            let raw = if tag == "svg" {
                self.read_svg_body(element_start, span)?
            } else {
                self.read_raw_until_close(tag)
            };
            return Ok(vec![DomNode::Text(raw)]);
        }

        // <pre> optionally wrapping a raw-text <code> element
        if tag == "pre" {
            return self.parse_pre_children();
        }

        self.parse_nodes_at_depth(Some(tag), depth)
    }

    fn parse_pre_children(&mut self) -> Result<Vec<DomNode>, ParseError> {
        let save_pos = self.pos;
        let save_line = self.line;
        let save_col = self.col;
        self.skip_ws();
        if self.is_at_code_tag() {
            let code_el = self.parse_pre_wrapped_code();
            return Ok(vec![DomNode::Element(code_el)]);
        }
        self.pos = save_pos;
        self.line = save_line;
        self.col = save_col;
        let raw = self.read_raw_until_close("pre");
        Ok(vec![DomNode::Text(raw)])
    }

    fn is_at_code_tag(&self) -> bool {
        self.starts_with_ignore_ascii_case("<code")
            && self.rest()[5..]
                .chars()
                .next()
                .is_some_and(|c| c.is_whitespace() || c == '>' || c == '/')
    }

    fn parse_pre_wrapped_code(&mut self) -> Element {
        let code_span = SourceSpan {
            line: self.line,
            col: self.col,
        };
        self.bump(); // '<'
        let code_tag = self.read_ident().to_ascii_lowercase();
        let (code_attrs, self_closing) = self.parse_attributes();
        let raw = if self_closing {
            String::new()
        } else {
            self.read_raw_until_close(&code_tag)
        };
        self.skip_ws();
        if self.starts_with_ignore_ascii_case("</pre") {
            self.skip_until('>');
        }
        self.make_element(code_tag, code_attrs, vec![DomNode::Text(raw)], code_span)
    }

    fn read_svg_body(
        &mut self,
        element_start: usize,
        span: SourceSpan,
    ) -> Result<String, ParseError> {
        let source = &self.src[element_start..];
        let mut reader = Reader::from_str(source);
        let error = |message: String| ParseError::Html {
            line: span.line,
            col: span.col,
            message: format!("invalid inline SVG: {message}"),
        };
        let Event::Start(start) = reader.read_event().map_err(|e| error(e.to_string()))? else {
            return Err(error("expected an opening SVG tag".into()));
        };
        let inner = reader
            .read_to_end(start.name())
            .map_err(|e| error(e.to_string()))?;
        let end = element_start + reader.buffer_position() as usize;
        while self.pos < end {
            self.bump();
        }
        Ok(source[inner.start as usize..inner.end as usize].to_owned())
    }

    fn read_raw_until_close(&mut self, tag: &str) -> String {
        let start = self.pos;
        let close_needle = format!("</{tag}");
        while !self.is_eof() {
            if self.starts_with_ignore_ascii_case(&close_needle) {
                let end = self.pos;
                self.skip_until('>');
                return self.src[start..end].to_string();
            }
            self.bump();
        }
        self.src[start..].to_string()
    }

    fn read_ident(&mut self) -> String {
        let start = self.pos;
        while let Some(c) = self.peek() {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' || c == ':' {
                self.bump();
            } else {
                break;
            }
        }
        self.src[start..self.pos].to_string()
    }

    fn read_attr_name(&mut self) -> String {
        let start = self.pos;
        while let Some(c) = self.peek() {
            if !c.is_whitespace() && c != '=' && c != '>' && c != '/' {
                self.bump();
            } else {
                break;
            }
        }
        self.src[start..self.pos].to_string()
    }

    fn read_attr_value(&mut self) -> String {
        if let Some(quote @ ('"' | '\'')) = self.peek() {
            self.bump();
            let start = self.pos;
            while let Some(c) = self.peek() {
                if c == quote {
                    let end = self.pos;
                    self.bump();
                    return self.src[start..end].to_string();
                }
                self.bump();
            }
            self.src[start..self.pos].to_string()
        } else {
            let start = self.pos;
            while let Some(c) = self.peek() {
                if !c.is_whitespace() && c != '>' && c != '/' {
                    self.bump();
                } else {
                    break;
                }
            }
            self.src[start..self.pos].to_string()
        }
    }

    fn read_text(&mut self) -> String {
        let start = self.pos;
        while let Some(c) = self.peek() {
            if c == '<' {
                break;
            }
            self.bump();
        }
        self.src[start..self.pos].to_string()
    }

    fn skip_comment(&mut self) {
        for _ in 0..4 {
            self.bump();
        }
        while !self.is_eof() {
            if self.starts_with("-->") {
                for _ in 0..3 {
                    self.bump();
                }
                return;
            }
            self.bump();
        }
    }

    fn skip_until(&mut self, target: char) {
        while let Some(c) = self.bump() {
            if c == target {
                return;
            }
        }
    }
}

pub(super) fn decode_entities(s: &str) -> String {
    s.replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&apos;", "'")
        .replace("&nbsp;", " ")
        .replace("&mdash;", "—")
        .replace("&ndash;", "–")
        .replace("&ge;", "≥")
        .replace("&le;", "≤")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_excessively_nested_html() {
        let src = format!(
            "{}content{}",
            "<box>".repeat(MAX_HTML_DEPTH + 1),
            "</box>".repeat(MAX_HTML_DEPTH + 1)
        );
        assert!(matches!(
            HtmlParser::new(&src).parse_nodes(None),
            Err(ParseError::Html { message, .. }) if message.contains("nesting")
        ));
    }

    #[test]
    fn permits_ordinary_nested_html() {
        let src = format!("{}text{}", "<box>".repeat(16), "</box>".repeat(16));
        assert!(HtmlParser::new(&src).parse_nodes(None).is_ok());
    }
}
