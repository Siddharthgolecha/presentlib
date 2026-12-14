use super::{CodeToken, TokenKind, is_ident_cont, is_ident_start};

pub(super) fn tokenize_html<'a>(src: &'a str) -> Vec<CodeToken<'a>> {
    let mut i = 0;
    let mut out = Vec::new();
    let mut in_tag = false;

    while i < src.len() {
        if src[i..].starts_with("<!--") {
            i = lex_comment(src, i, &mut out);
        } else if !in_tag && src.as_bytes()[i] == b'<' {
            in_tag = true;
            i = lex_tag_open(src, i, &mut out);
        } else if in_tag {
            let (next, still_in_tag) = lex_inside_tag(src, i, &mut out);
            i = next;
            in_tag = still_in_tag;
        } else {
            i = push_plain_char(src, i, &mut out);
        }
    }
    out
}

fn is_tag_name_byte(b: u8) -> bool {
    is_ident_cont(b) || b == b'-' || b == b':'
}

/// `<!-- ... -->`; an unterminated comment runs to the end of input.
fn lex_comment<'a>(src: &'a str, start: usize, out: &mut Vec<CodeToken<'a>>) -> usize {
    let bytes = src.as_bytes();
    let len = bytes.len();
    let mut i = start + 4;
    while i + 3 <= len && &bytes[i..i + 3] != b"-->" {
        i += 1;
    }
    i = (i + 3).min(len);
    out.push(CodeToken {
        kind: TokenKind::Comment,
        text: &src[start..i],
    });
    i
}

/// `<` or `</` followed by the tag name.
fn lex_tag_open<'a>(src: &'a str, start: usize, out: &mut Vec<CodeToken<'a>>) -> usize {
    let bytes = src.as_bytes();
    let len = bytes.len();
    let mut i = start + 1;
    if i < len && bytes[i] == b'/' {
        i += 1;
    }
    out.push(CodeToken {
        kind: TokenKind::Operator,
        text: &src[start..i],
    });
    let name_start = i;
    while i < len && is_tag_name_byte(bytes[i]) {
        i += 1;
    }
    if i > name_start {
        out.push(CodeToken {
            kind: TokenKind::Tag,
            text: &src[name_start..i],
        });
    }
    i
}

/// One token inside a tag; returns the next offset and whether the tag is still open.
fn lex_inside_tag<'a>(src: &'a str, i: usize, out: &mut Vec<CodeToken<'a>>) -> (usize, bool) {
    let bytes = src.as_bytes();
    let len = bytes.len();
    let b = bytes[i];
    if b == b'>' || (b == b'/' && i + 1 < len && bytes[i + 1] == b'>') {
        let end = if b == b'/' { i + 2 } else { i + 1 };
        out.push(CodeToken {
            kind: TokenKind::Operator,
            text: &src[i..end],
        });
        return (end, false);
    }
    if b == b'"' || b == b'\'' {
        let mut end = i + 1;
        while end < len && bytes[end] != b {
            end += 1;
        }
        end = (end + 1).min(len);
        out.push(CodeToken {
            kind: TokenKind::String,
            text: &src[i..end],
        });
        return (end, true);
    }
    if is_ident_start(b) {
        let mut end = i;
        while end < len && is_tag_name_byte(bytes[end]) {
            end += 1;
        }
        out.push(CodeToken {
            kind: TokenKind::Attribute,
            text: &src[i..end],
        });
        return (end, true);
    }
    if b == b'=' {
        out.push(CodeToken {
            kind: TokenKind::Operator,
            text: &src[i..i + 1],
        });
        return (i + 1, true);
    }
    (push_plain_char(src, i, out), true)
}

/// Emit the single character at `i` as plain text.
fn push_plain_char<'a>(src: &'a str, i: usize, out: &mut Vec<CodeToken<'a>>) -> usize {
    let ch = src[i..].chars().next().expect("non-empty");
    let next = i + ch.len_utf8();
    out.push(CodeToken {
        kind: TokenKind::Plain,
        text: &src[i..next],
    });
    next
}
