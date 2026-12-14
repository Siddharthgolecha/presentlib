use super::lang::Lang;
use super::{CodeToken, TokenKind, is_ident_cont, is_ident_start};

/// A matched token: its kind and the exclusive end offset of its text.
type Lexed = (TokenKind, usize);

/// Tokenizer for the C-like, scripting, data and SQL languages.
struct Scanner<'a> {
    src: &'a str,
    bytes: &'a [u8],
    lang: Lang,
    keywords: &'static [&'static str],
    types: &'static [&'static str],
}

pub(super) fn tokenize_general<'a>(src: &'a str, lang: Lang) -> Vec<CodeToken<'a>> {
    let scanner = Scanner {
        src,
        bytes: src.as_bytes(),
        lang,
        keywords: lang.keywords(),
        types: lang.types(),
    };
    let mut i = 0;
    let mut out = Vec::new();
    while i < src.len() {
        i = scanner.next_token(i, &mut out);
    }
    out
}

impl<'a> Scanner<'a> {
    /// Lex one token starting at `i`, push it onto `out` and return the offset after it.
    fn next_token(&self, i: usize, out: &mut Vec<CodeToken<'a>>) -> usize {
        let b = self.bytes[i];
        // JSON property keys: a string followed by `:` turns into an attribute. No other rule
        // can match `:` ahead of the generic operator rule, so this is checked first.
        if self.lang == Lang::Json && b == b':' {
            if let Some(prev) = out.last_mut()
                && prev.kind == TokenKind::String
            {
                prev.kind = TokenKind::Attribute;
            }
            out.push(CodeToken {
                kind: TokenKind::Operator,
                text: &self.src[i..i + 1],
            });
            return i + 1;
        }
        if let Some((kind, end)) = self.lex_at(i, b) {
            out.push(CodeToken {
                kind,
                text: &self.src[i..end],
            });
            return end;
        }
        // Whitespace / UTF-8 / punctuation: one character at a time.
        let ch = self.src[i..].chars().next().expect("non-empty");
        let end = i + ch.len_utf8();
        out.push(CodeToken {
            kind: TokenKind::Plain,
            text: &self.src[i..end],
        });
        end
    }

    /// The first rule that matches at `i`, in priority order.
    fn lex_at(&self, i: usize, b: u8) -> Option<Lexed> {
        self.lex_comment(i, b)
            .or_else(|| self.lex_rust_attribute(i, b))
            .or_else(|| self.lex_python_decorator(i, b))
            .or_else(|| self.lex_python_triple_string(i))
            .or_else(|| self.lex_quoted_string(i, b))
            .or_else(|| self.lex_rust_char_or_lifetime(i, b))
            .or_else(|| self.lex_number(i, b))
            .or_else(|| self.lex_word(i, b))
            .or_else(|| self.lex_operator(i, b))
    }

    fn starts_with(&self, i: usize, pat: &[u8]) -> bool {
        self.bytes[i..].starts_with(pat)
    }

    /// Offset of the next `\n` at or after `i`, or the end of input.
    fn line_end(&self, mut i: usize) -> usize {
        while i < self.bytes.len() && self.bytes[i] != b'\n' {
            i += 1;
        }
        i
    }

    fn lex_comment(&self, i: usize, b: u8) -> Option<Lexed> {
        let len = self.bytes.len();
        let lang = self.lang;
        let is_slash_lang = matches!(lang, Lang::Rust | Lang::Js | Lang::CLike);
        if (is_slash_lang || lang == Lang::Json) && i + 1 < len && self.starts_with(i, b"//") {
            return Some((TokenKind::Comment, self.line_end(i + 2)));
        }
        if (is_slash_lang || lang == Lang::Sql) && i + 1 < len && self.starts_with(i, b"/*") {
            let mut end = i + 2;
            while end + 1 < len && !(self.bytes[end] == b'*' && self.bytes[end + 1] == b'/') {
                end += 1;
            }
            return Some((TokenKind::Comment, (end + 2).min(len)));
        }
        if lang == Lang::Sql && i + 1 < len && self.starts_with(i, b"--") {
            return Some((TokenKind::Comment, self.line_end(i + 2)));
        }
        if matches!(lang, Lang::Python | Lang::Bash | Lang::YamlToml) && b == b'#' {
            return Some((TokenKind::Comment, self.line_end(i)));
        }
        None
    }

    /// Rust attributes `#[...]` and `#![...]`.
    fn lex_rust_attribute(&self, i: usize, b: u8) -> Option<Lexed> {
        if self.lang != Lang::Rust
            || b != b'#'
            || !(self.starts_with(i, b"#[") || self.starts_with(i, b"#!["))
        {
            return None;
        }
        let len = self.bytes.len();
        let mut end = i;
        while end < len && self.bytes[end] != b']' && self.bytes[end] != b'\n' {
            end += 1;
        }
        if end < len && self.bytes[end] == b']' {
            end += 1;
        }
        Some((TokenKind::Attribute, end))
    }

    /// Python decorators `@name.attr`.
    fn lex_python_decorator(&self, i: usize, b: u8) -> Option<Lexed> {
        if self.lang != Lang::Python || b != b'@' {
            return None;
        }
        let mut end = i + 1;
        while end < self.bytes.len() && (is_ident_cont(self.bytes[end]) || self.bytes[end] == b'.')
        {
            end += 1;
        }
        Some((TokenKind::Attribute, end))
    }

    /// Python `"""..."""` and `'''...'''` strings.
    fn lex_python_triple_string(&self, i: usize) -> Option<Lexed> {
        if self.lang != Lang::Python
            || !(self.starts_with(i, b"\"\"\"") || self.starts_with(i, b"'''"))
        {
            return None;
        }
        let len = self.bytes.len();
        let quote = &self.bytes[i..i + 3];
        let mut end = i + 3;
        while end + 3 <= len && &self.bytes[end..end + 3] != quote {
            if self.bytes[end] == b'\\' && end + 1 < len {
                end += 1 + self.src[end + 1..].chars().next().map_or(0, char::len_utf8);
            } else {
                end += 1;
            }
        }
        Some((TokenKind::String, (end + 3).min(len)))
    }

    /// `"..."`, `'...'` and `` `...` `` strings (single quotes are lifetimes/chars in Rust).
    fn lex_quoted_string(&self, i: usize, b: u8) -> Option<Lexed> {
        let is_quote = b == b'"'
            || (b == b'\'' && self.lang != Lang::Rust)
            || (b == b'`' && matches!(self.lang, Lang::Js | Lang::Bash | Lang::CLike));
        if !is_quote {
            return None;
        }
        let len = self.bytes.len();
        let mut end = i + 1;
        while end < len {
            if self.bytes[end] == b'\\' && end + 1 < len {
                end += 1 + self.src[end + 1..].chars().next().map_or(0, char::len_utf8);
            } else if self.bytes[end] == b {
                end += 1;
                break;
            } else if self.bytes[end] == b'\n' && b != b'`' {
                break;
            } else {
                end += 1;
            }
        }
        Some((TokenKind::String, end))
    }

    /// Rust `'x'` / `'\n'` char literals, falling back to `'a` lifetimes.
    fn lex_rust_char_or_lifetime(&self, i: usize, b: u8) -> Option<Lexed> {
        if self.lang != Lang::Rust || b != b'\'' {
            return None;
        }
        let bytes = self.bytes;
        let len = bytes.len();
        if i + 2 < len && bytes[i + 1] == b'\\' {
            let mut j = i + 3;
            while j < len && bytes[j] != b'\'' && bytes[j] != b'\n' && j - i < 8 {
                j += 1;
            }
            if j < len && bytes[j] == b'\'' {
                return Some((TokenKind::String, j + 1));
            }
        } else if i + 2 < len && bytes[i + 2] == b'\'' && bytes[i + 1] != b'\n' {
            return Some((TokenKind::String, i + 3));
        }
        let mut end = i + 1;
        while end < len && is_ident_cont(bytes[end]) {
            end += 1;
        }
        Some((TokenKind::Type, end))
    }

    fn lex_number(&self, i: usize, b: u8) -> Option<Lexed> {
        if !b.is_ascii_digit() {
            return None;
        }
        let bytes = self.bytes;
        let len = bytes.len();
        let mut end = i;
        if b == b'0'
            && i + 1 < len
            && matches!(bytes[i + 1], b'x' | b'X' | b'b' | b'B' | b'o' | b'O')
        {
            end += 2;
            while end < len && (bytes[end].is_ascii_hexdigit() || bytes[end] == b'_') {
                end += 1;
            }
        } else {
            end = self.skip_digits(end);
            if end + 1 < len && bytes[end] == b'.' && bytes[end + 1].is_ascii_digit() {
                end = self.skip_digits(end + 1);
            }
            if end < len && matches!(bytes[end], b'e' | b'E') {
                end += 1;
                if end < len && matches!(bytes[end], b'+' | b'-') {
                    end += 1;
                }
                while end < len && bytes[end].is_ascii_digit() {
                    end += 1;
                }
            }
        }
        // Optional Rust numeric suffix such as `u8` or `f32`.
        if self.lang == Lang::Rust && end < len && is_ident_start(bytes[end]) {
            while end < len && is_ident_cont(bytes[end]) {
                end += 1;
            }
        }
        Some((TokenKind::Number, end))
    }

    /// Skip a run of decimal digits and `_` separators.
    fn skip_digits(&self, mut i: usize) -> usize {
        while i < self.bytes.len() && (self.bytes[i].is_ascii_digit() || self.bytes[i] == b'_') {
            i += 1;
        }
        i
    }

    /// Identifiers: keywords, types, calls, macros, YAML/TOML keys and Bash `$vars`.
    fn lex_word(&self, i: usize, b: u8) -> Option<Lexed> {
        let is_bash_var = self.lang == Lang::Bash && b == b'$';
        if !(is_ident_start(b) || is_bash_var) {
            return None;
        }
        let bytes = self.bytes;
        let len = bytes.len();
        let mut end = i;
        if b == b'$' {
            end += 1;
        }
        while end < len
            && (is_ident_cont(bytes[end]) || (self.lang == Lang::YamlToml && bytes[end] == b'-'))
        {
            end += 1;
        }
        let word = &self.src[i..end];
        let mut look = end;
        while look < len && bytes[look] == b' ' {
            look += 1;
        }
        let is_call = look < len && bytes[look] == b'(';
        let is_macro = self.lang == Lang::Rust && end < len && bytes[end] == b'!';
        let is_yaml_key = self.lang == Lang::YamlToml
            && look < len
            && (bytes[look] == b':' || bytes[look] == b'=');

        if b == b'$' {
            return Some((TokenKind::Attribute, end));
        }
        if self.lang == Lang::Sql {
            return Some((self.classify_sql_word(word, is_call), end));
        }
        if self.keywords.contains(&word) {
            return Some((TokenKind::Keyword, end));
        }
        if self.types.contains(&word) {
            return Some((TokenKind::Type, end));
        }
        if is_yaml_key {
            return Some((TokenKind::Attribute, end));
        }
        if is_call || is_macro {
            // The `!` of a macro invocation belongs to the token.
            return Some((TokenKind::Function, if is_macro { end + 1 } else { end }));
        }
        if looks_like_type_name(word) {
            return Some((TokenKind::Type, end));
        }
        Some((TokenKind::Plain, end))
    }

    /// SQL keywords and types are case-insensitive.
    fn classify_sql_word(&self, word: &str, is_call: bool) -> TokenKind {
        let upper = word.to_ascii_uppercase();
        if is_call {
            TokenKind::Function
        } else if self.keywords.contains(&upper.as_str()) {
            TokenKind::Keyword
        } else if self.types.contains(&upper.as_str()) {
            TokenKind::Type
        } else {
            TokenKind::Plain
        }
    }

    fn lex_operator(&self, i: usize, b: u8) -> Option<Lexed> {
        matches!(
            b,
            b'=' | b'+'
                | b'-'
                | b'*'
                | b'/'
                | b'%'
                | b'<'
                | b'>'
                | b'!'
                | b'&'
                | b'|'
                | b'^'
                | b':'
                | b'?'
        )
        .then_some((TokenKind::Operator, i + 1))
    }
}

/// `PascalCase`-style names: start with an uppercase letter and contain a lowercase one.
fn looks_like_type_name(word: &str) -> bool {
    word.chars().next().is_some_and(|c| c.is_ascii_uppercase())
        && word.chars().any(|c| c.is_ascii_lowercase())
}
