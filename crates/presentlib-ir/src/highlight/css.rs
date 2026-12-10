use super::lang::Lang;
use super::{CodeToken, TokenKind, is_ident_cont, is_ident_start};

pub(super) fn tokenize_css<'a>(src: &'a str) -> Vec<CodeToken<'a>> {
    let bytes = src.as_bytes();
    let len = bytes.len();
    let mut i = 0;
    let mut out = Vec::new();
    let mut in_block = false;

    while i < len {
        let b = bytes[i];
        let lexed = if i + 1 < len && b == b'/' && bytes[i + 1] == b'*' {
            Some(lex_comment(src, i))
        } else if b == b'{' || b == b'}' {
            in_block = b == b'{';
            Some((TokenKind::Plain, i + 1))
        } else if b == b'"' || b == b'\'' {
            Some(lex_string(src, i))
        } else if !in_block && (b == b'.' || b == b'#' || b == b':' || is_ident_start(b)) {
            Some(lex_selector(src, i))
        } else if in_block && (is_ident_start(b) || b == b'-') {
            Some(lex_property_or_value(src, i))
        } else if in_block && (b.is_ascii_digit() || is_hex_color_start(bytes, i)) {
            Some(lex_number(src, i))
        } else {
            None
        };
        match lexed {
            Some((kind, end)) => {
                out.push(CodeToken {
                    kind,
                    text: &src[i..end],
                });
                i = end;
            }
            None => {
                let ch = src[i..].chars().next().expect("non-empty");
                let next = i + ch.len_utf8();
                out.push(CodeToken {
                    kind: TokenKind::Plain,
                    text: &src[i..next],
                });
                i = next;
            }
        }
    }
    out
}

fn is_hex_color_start(bytes: &[u8], i: usize) -> bool {
    bytes[i] == b'#' && i + 1 < bytes.len() && bytes[i + 1].is_ascii_hexdigit()
}

/// `/* ... */`; an unterminated comment runs to the end of input.
fn lex_comment(src: &str, start: usize) -> (TokenKind, usize) {
    let bytes = src.as_bytes();
    let len = bytes.len();
    let mut i = start + 2;
    while i + 1 < len && !(bytes[i] == b'*' && bytes[i + 1] == b'/') {
        i += 1;
    }
    (TokenKind::Comment, (i + 2).min(len))
}

fn lex_string(src: &str, start: usize) -> (TokenKind, usize) {
    let bytes = src.as_bytes();
    let len = bytes.len();
    let quote = bytes[start];
    let mut i = start + 1;
    while i < len && bytes[i] != quote {
        if bytes[i] == b'\\' && i + 1 < len {
            i += 2;
        } else {
            i += 1;
        }
    }
    (TokenKind::String, (i + 1).min(len))
}

/// Selectors outside a rule body: `.class` and `#id` are highlighted as functions.
fn lex_selector(src: &str, start: usize) -> (TokenKind, usize) {
    let bytes = src.as_bytes();
    let first = bytes[start];
    let end = skip_dashed_ident(bytes, start + 1);
    let kind = if first == b'.' || first == b'#' {
        TokenKind::Function
    } else {
        TokenKind::Tag
    };
    (kind, end)
}

/// Inside a rule body: a property name, function, keyword or bare value word.
fn lex_property_or_value(src: &str, start: usize) -> (TokenKind, usize) {
    let bytes = src.as_bytes();
    let len = bytes.len();
    let end = skip_dashed_ident(bytes, start + 1);
    let word = &src[start..end];
    let mut look = end;
    while look < len && bytes[look] == b' ' {
        look += 1;
    }
    let kind = if look < len && bytes[look] == b':' {
        TokenKind::Attribute
    } else if look < len && bytes[look] == b'(' {
        TokenKind::Function
    } else if Lang::Css.keywords().contains(&word) {
        TokenKind::Keyword
    } else {
        TokenKind::Plain
    };
    (kind, end)
}

/// Numbers with units and `#rrggbb` colours.
fn lex_number(src: &str, start: usize) -> (TokenKind, usize) {
    let bytes = src.as_bytes();
    let len = bytes.len();
    let mut i = start + 1;
    while i < len
        && (bytes[i].is_ascii_hexdigit()
            || bytes[i] == b'.'
            || bytes[i].is_ascii_alphabetic()
            || bytes[i] == b'%')
    {
        i += 1;
    }
    (TokenKind::Number, i)
}

/// Advance over identifier characters and `-`.
fn skip_dashed_ident(bytes: &[u8], mut i: usize) -> usize {
    while i < bytes.len() && (is_ident_cont(bytes[i]) || bytes[i] == b'-') {
        i += 1;
    }
    i
}
