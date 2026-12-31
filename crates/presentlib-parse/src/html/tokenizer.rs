use std::collections::HashMap;
use std::path::Path;

use presentlib_ir::{RawElement as Element, RawNode as DomNode, SourceSpan};
use quick_xml::{Reader, events::Event};

use crate::ParseError;

pub(super) const VOID_TAGS: &[&str] = &[
    "img",
    "image",
    "hr",
    "divider",
    "br",
    "link",
    "meta",
    "spacer",
    "input",
    "source",
    "track",
    "wbr",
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

/// Deepest element nesting accepted for in-memory projects ([`crate::parse_deck_with_assets`]).
/// Every later stage recurses over the tree and a browser's WebAssembly stack is small, so
/// unbounded nesting would overflow it. Filesystem parsing uses the compiler policy’s HTML limit.
pub const MAX_ELEMENT_DEPTH: usize = 100;

pub(super) struct HtmlParser<'a> {
    src: &'a str,
    source_file: Option<&'a Path>,
    pos: usize,
    line: usize,
    col: usize,
    depth: usize,
    max_depth: usize,
    remaining: usize,
    /// Position of every ordinary text run, recorded only when a host asked for a scan.
    text_log: Option<Vec<(usize, usize, String)>>,
    source_text_log: Option<Vec<(usize, usize, String, String)>>,
    text_positions: Option<Vec<(usize, usize)>>,
    source_text_positions: Option<Vec<(usize, usize)>>,
}

impl<'a> HtmlParser<'a> {
    pub(super) fn new(src: &'a str) -> Self {
        Self {
            src,
            source_file: None,
            pos: 0,
            line: 1,
            col: 1,
            depth: 0,
            max_depth: presentlib_ir::security::limits().html_depth.min(128),
            remaining: presentlib_ir::security::limits().html_nodes,
            text_log: None,
            source_text_log: None,
            text_positions: None,
            source_text_positions: None,
        }
    }

    /// Record `(line, col, text)` of every ordinary text run (see [`Self::take_text_log`]).
    pub(super) fn with_text_log(mut self) -> Self {
        self.text_log = Some(Vec::new());
        self.text_positions = Some(Vec::new());
        self
    }

    pub(super) fn take_text_log(&mut self) -> Vec<(usize, usize, String)> {
        self.text_log.take().unwrap_or_default()
    }

    pub(super) fn take_text_positions(&mut self) -> Vec<(usize, usize)> {
        self.text_positions.take().unwrap_or_default()
    }

    pub(super) fn take_source_text_positions(&mut self) -> Vec<(usize, usize)> {
        self.source_text_positions.take().unwrap_or_default()
    }

    pub(super) fn with_source_text_log(mut self) -> Self {
        self.source_text_log = Some(Vec::new());
        self.source_text_positions = Some(Vec::new());
        self
    }

    pub(super) fn take_source_text_log(&mut self) -> Vec<(usize, usize, String, String)> {
        self.source_text_log.take().unwrap_or_default()
    }

    /// Reject elements nested deeper than `max_depth` instead of recursing without bound.
    pub(super) fn with_max_depth(mut self, max_depth: usize) -> Self {
        self.max_depth = self.max_depth.min(max_depth);
        self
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
                if self.depth >= self.max_depth {
                    return Err(ParseError::Html {
                        line: self.line,
                        col: self.col,
                        message: format!("HTML nesting exceeds {} levels", self.max_depth),
                    });
                }
                let el = self.parse_element()?;
                nodes.push(DomNode::Element(el));
            } else {
                let (line, col) = (self.line, self.col);
                let text = self.read_text();
                if !text.is_empty() {
                    if let Some(log) = &mut self.source_text_log {
                        let file = self.source_file.map_or_else(
                            || "<deck>".to_string(),
                            |path| path.display().to_string(),
                        );
                        log.push((line, col, text.clone(), file));
                    }
                    if let Some(log) = &mut self.text_log {
                        log.push((line, col, text.clone()));
                    }
                    if let Some(log) = &mut self.text_positions {
                        log.push((line, col));
                    }
                    if let Some(log) = &mut self.source_text_positions {
                        log.push((line, col));
                        nodes.push(DomNode::LocatedText {
                            text: decode_markup_entities(&text),
                            line,
                            col,
                            file: self.source_file.map(Path::to_path_buf),
                        });
                    } else {
                        nodes.push(DomNode::Text(decode_markup_entities(&text)));
                    }
                }
            }
        }
        Ok(nodes)
    }

    fn parse_element(&mut self) -> Result<Element, ParseError> {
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
            if self.depth >= self.max_depth {
                return Err(ParseError::Html {
                    line: span.line,
                    col: span.col,
                    message: format!(
                        "elements are nested more than {} levels deep",
                        self.max_depth
                    ),
                });
            }
            self.depth += 1;
            let children = self.parse_element_children(&tag, element_start, span);
            self.depth -= 1;
            children?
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
                decode_markup_entities(&self.read_attr_value())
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
            let raw = if tag == "codeblock" {
                escape_code_braces(raw)
            } else {
                raw
            };
            return Ok(vec![DomNode::Text(raw)]);
        }

        // <pre> optionally wrapping a raw-text <code> element
        if tag == "pre" {
            return self.parse_pre_children();
        }

        self.parse_nodes(Some(tag))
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
        let raw = escape_code_braces(self.read_raw_until_close("pre"));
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
            escape_code_braces(self.read_raw_until_close(&code_tag))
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

/// Stands in for a `{` written as a character reference (`&#123;`, `&#x7b;` or `&lbrace;`) in text or
/// an attribute value, so template expansion never reads it as part of a `{{ expr }}`. The parser turns
/// it back into `{` once expansion is done ([`restore_literal_braces`]). U+FDD0 is a noncharacter that
/// Unicode reserves for internal use.
const LITERAL_OPEN_BRACE: char = '\u{FDD0}';

fn escape_code_braces(raw: String) -> String {
    // Code block text is decoded only after template expansion. Block attributes still expand.
    if raw.contains("{{") {
        raw.replace("{{", "&#123;&#123;")
    } else {
        raw
    }
}

/// Decode supported named and numeric character references once.
pub(super) fn decode_entities(s: &str) -> String {
    decode_with_open_brace(s, '{')
}

/// Like [`decode_entities`], for markup that template expansion reads: an encoded `{` stays literal.
fn decode_markup_entities(s: &str) -> String {
    decode_with_open_brace(s, LITERAL_OPEN_BRACE)
}

/// Turn the braces that [`decode_markup_entities`] set aside back into `{`, in text and attribute values.
pub(super) fn restore_literal_braces(nodes: &mut [DomNode]) {
    let restore = |s: &mut String| {
        if s.contains(LITERAL_OPEN_BRACE) {
            *s = s.replace(LITERAL_OPEN_BRACE, "{");
        }
    };
    let mut pending: Vec<&mut DomNode> = nodes.iter_mut().collect();
    while let Some(node) = pending.pop() {
        match node {
            DomNode::Text(text) | DomNode::LocatedText { text, .. } => restore(text),
            DomNode::Element(el) => {
                el.attrs.values_mut().for_each(restore);
                pending.extend(el.children.iter_mut());
            }
        }
    }
}

fn decode_with_open_brace(s: &str, open_brace: char) -> String {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some((text, candidate)) = rest.split_once('&') {
        out.push_str(text);
        let end = candidate
            .bytes()
            .take_while(|byte| byte.is_ascii_alphanumeric() || *byte == b'#')
            .count();
        if let Some(tail) = candidate[end..].strip_prefix(';')
            && let Some(ch) = entity_character(&candidate[..end])
        {
            out.push(if ch == '{' { open_brace } else { ch });
            rest = tail;
        } else {
            out.push('&');
            rest = candidate;
        }
    }
    out.push_str(rest);
    out
}

fn entity_character(entity: &str) -> Option<char> {
    Some(match entity {
        "amp" => '&',
        "lt" => '<',
        "gt" => '>',
        "quot" => '"',
        "apos" => '\'',
        "nbsp" => '\u{a0}',
        "mdash" => '—',
        "ndash" => '–',
        "ge" => '≥',
        "le" => '≤',
        "lbrace" | "lcub" => '{',
        "rbrace" | "rcub" => '}',
        _ => return numeric_entity(entity.strip_prefix('#')?),
    })
}

fn numeric_entity(digits: &str) -> Option<char> {
    // HTML assigns Windows-1252 meanings to numeric references for these legacy values.
    const LEGACY: [char; 32] = [
        '€', '\u{81}', '‚', 'ƒ', '„', '…', '†', '‡', 'ˆ', '‰', 'Š', '‹', 'Œ', '\u{8d}', 'Ž',
        '\u{8f}', '\u{90}', '‘', '’', '“', '”', '•', '–', '—', '˜', '™', 'š', '›', 'œ', '\u{9d}',
        'ž', 'Ÿ',
    ];
    let (digits, radix) = digits
        .strip_prefix(['x', 'X'])
        .map_or((digits, 10), |hex| (hex, 16));
    if digits.is_empty() || !digits.chars().all(|ch| ch.is_digit(radix)) {
        return None;
    }
    let value = u32::from_str_radix(digits, radix).unwrap_or(u32::MAX);
    let ch = match value {
        0x80..=0x9f => LEGACY[(value - 0x80) as usize],
        // The emitted slide and preview XML must only contain XML 1.0 characters.
        0x0..=0x8 | 0x0b..=0x0c | 0x0e..=0x1f | 0xfffe..=0xffff => char::REPLACEMENT_CHARACTER,
        _ => char::from_u32(value).unwrap_or(char::REPLACEMENT_CHARACTER),
    };
    Some(ch)
}
