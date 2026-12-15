//! Zero-dependency, WASM-friendly syntax tokenizer and theme palettes for `<codeblock>`.

mod css;
mod general;
mod html;
mod lang;
mod palette;

pub use palette::CodePalette;

use css::tokenize_css;
use general::tokenize_general;
use html::tokenize_html;
use lang::Lang;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TokenKind {
    Plain,
    Keyword,
    Type,
    String,
    Number,
    Comment,
    Function,
    Operator,
    Attribute,
    Tag,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CodeToken<'a> {
    pub kind: TokenKind,
    pub text: &'a str,
}

/// Tokenize `code` into per-line slices of `CodeToken`.
///
/// Concatenating all token `.text` values across a line reconstructs that exact line.
pub fn highlight_code<'a>(code: &'a str, lang: Option<&str>) -> Vec<Vec<CodeToken<'a>>> {
    let lang = Lang::from_name(lang);
    if lang == Lang::Plain {
        return code
            .split('\n')
            .map(|line| {
                let line = line.strip_suffix('\r').unwrap_or(line);
                if line.is_empty() {
                    Vec::new()
                } else {
                    vec![CodeToken {
                        kind: TokenKind::Plain,
                        text: line,
                    }]
                }
            })
            .collect();
    }

    let flat = match lang {
        Lang::Html => tokenize_html(code),
        Lang::Css => tokenize_css(code),
        _ => tokenize_general(code, lang),
    };
    split_tokens_by_line(&flat)
}

fn split_tokens_by_line<'a>(tokens: &[CodeToken<'a>]) -> Vec<Vec<CodeToken<'a>>> {
    let mut lines: Vec<Vec<CodeToken<'a>>> = Vec::new();
    let mut cur_line: Vec<CodeToken<'a>> = Vec::new();
    for tok in tokens {
        let mut rest = tok.text;
        while let Some(idx) = rest.find('\n') {
            let before = &rest[..idx];
            let before = before.strip_suffix('\r').unwrap_or(before);
            if !before.is_empty() {
                push_merged(&mut cur_line, tok.kind, before);
            }
            lines.push(std::mem::take(&mut cur_line));
            rest = &rest[idx + 1..];
        }
        let tail = rest.strip_suffix('\r').unwrap_or(rest);
        if !tail.is_empty() {
            push_merged(&mut cur_line, tok.kind, tail);
        }
    }
    lines.push(cur_line);
    lines
}

pub(super) fn push_plain_char<'a>(src: &'a str, i: usize, out: &mut Vec<CodeToken<'a>>) -> usize {
    let Some(ch) = src.get(i..).and_then(|s| s.chars().next()) else {
        return src.len();
    };
    let next = i + ch.len_utf8();
    out.push(CodeToken {
        kind: TokenKind::Plain,
        text: &src[i..next],
    });
    next
}

fn push_merged<'a>(line: &mut Vec<CodeToken<'a>>, kind: TokenKind, text: &'a str) {
    line.push(CodeToken { kind, text });
}

pub(super) fn is_ident_start(b: u8) -> bool {
    b.is_ascii_alphabetic() || b == b'_'
}

pub(super) fn is_ident_cont(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_'
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::Theme;

    fn joined(lines: &[Vec<CodeToken<'_>>]) -> String {
        lines
            .iter()
            .map(|l| l.iter().map(|t| t.text).collect::<String>())
            .collect::<Vec<_>>()
            .join("\n")
    }

    #[test]
    fn highlights_rust_and_preserves_text() {
        let src = "fn main() {\n    let x: Vec<u32> = vec![1, 2]; // ok\n    println!(\"hi\");\n}";
        let lines = highlight_code(src, Some("rust"));
        assert_eq!(lines.len(), 4);
        assert_eq!(joined(&lines), src);
        assert!(
            lines[0]
                .iter()
                .any(|t| t.kind == TokenKind::Keyword && t.text == "fn")
        );
        assert!(
            lines[0]
                .iter()
                .any(|t| t.kind == TokenKind::Function && t.text == "main")
        );
        assert!(
            lines[1]
                .iter()
                .any(|t| t.kind == TokenKind::Type && t.text == "Vec")
        );
        assert!(
            lines[1]
                .iter()
                .any(|t| t.kind == TokenKind::Comment && t.text == "// ok")
        );
        assert!(
            lines[2]
                .iter()
                .any(|t| t.kind == TokenKind::Function && t.text == "println!")
        );
        assert!(
            lines[2]
                .iter()
                .any(|t| t.kind == TokenKind::String && t.text == "\"hi\"")
        );
    }

    #[test]
    fn highlights_python() {
        let py = highlight_code("@dec\ndef f(x: int):\n    return \"ok\" # c", Some("py"));
        assert!(
            py[0]
                .iter()
                .any(|t| t.kind == TokenKind::Attribute && t.text == "@dec")
        );
        assert!(
            py[1]
                .iter()
                .any(|t| t.kind == TokenKind::Keyword && t.text == "def")
        );
    }

    #[test]
    fn highlights_javascript() {
        let js = highlight_code("const x = `hi`; // note", Some("ts"));
        assert!(
            js[0]
                .iter()
                .any(|t| t.kind == TokenKind::Keyword && t.text == "const")
        );
        assert!(
            js[0]
                .iter()
                .any(|t| t.kind == TokenKind::String && t.text == "`hi`")
        );
    }

    #[test]
    fn highlights_html() {
        let html = highlight_code("<div class=\"box\">Hi</div>", Some("html"));
        assert!(
            html[0]
                .iter()
                .any(|t| t.kind == TokenKind::Tag && t.text == "div")
        );
        assert!(
            html[0]
                .iter()
                .any(|t| t.kind == TokenKind::Attribute && t.text == "class")
        );
        assert!(
            html[0]
                .iter()
                .any(|t| t.kind == TokenKind::String && t.text == "\"box\"")
        );
    }

    #[test]
    fn highlights_css() {
        let css = highlight_code(".card { padding: 12pt; color: #0F62FE; }", Some("css"));
        assert!(
            css[0]
                .iter()
                .any(|t| t.kind == TokenKind::Function && t.text == ".card")
        );
        assert!(
            css[0]
                .iter()
                .any(|t| t.kind == TokenKind::Attribute && t.text == "padding")
        );
    }

    #[test]
    fn highlights_json() {
        let json = highlight_code("{\"ok\": true, \"n\": 42}", Some("json"));
        assert!(
            json[0]
                .iter()
                .any(|t| t.kind == TokenKind::Attribute && t.text == "\"ok\"")
        );
        assert!(
            json[0]
                .iter()
                .any(|t| t.kind == TokenKind::Keyword && t.text == "true")
        );
        assert!(
            json[0]
                .iter()
                .any(|t| t.kind == TokenKind::Number && t.text == "42")
        );
    }

    #[test]
    fn highlights_sql() {
        let sql = highlight_code("select count(*) from users where id = 1;", Some("sql"));
        assert!(
            sql[0]
                .iter()
                .any(|t| t.kind == TokenKind::Keyword && t.text == "select")
        );
        assert!(
            sql[0]
                .iter()
                .any(|t| t.kind == TokenKind::Function && t.text == "count")
        );
    }

    #[test]
    fn highlights_bash() {
        let bash = highlight_code("export PATH=$HOME/bin # path", Some("sh"));
        assert!(
            bash[0]
                .iter()
                .any(|t| t.kind == TokenKind::Keyword && t.text == "export")
        );
        assert!(
            bash[0]
                .iter()
                .any(|t| t.kind == TokenKind::Attribute && t.text == "$HOME")
        );
    }

    #[test]
    fn highlights_yaml() {
        let yaml = highlight_code("version: 2\nenabled: true", Some("yaml"));
        assert!(
            yaml[0]
                .iter()
                .any(|t| t.kind == TokenKind::Attribute && t.text == "version")
        );
        assert!(
            yaml[1]
                .iter()
                .any(|t| t.kind == TokenKind::Keyword && t.text == "true")
        );
    }

    #[test]
    fn highlights_plain_text() {
        let plain = highlight_code("hello world", None);
        assert_eq!(plain[0][0].kind, TokenKind::Plain);
    }

    #[test]
    fn selects_palette_by_theme_and_override() {
        let light = Theme::default_theme();
        let dark = Theme::dark();
        assert!(!CodePalette::for_theme(&light, None).is_dark);
        assert!(CodePalette::for_theme(&dark, None).is_dark);
        assert!(CodePalette::for_theme(&light, Some("dark")).is_dark);
        assert!(!CodePalette::for_theme(&dark, Some("light")).is_dark);
    }

    #[test]
    fn multibyte_utf8_in_html_comments_and_python_triple_strings_does_not_panic() {
        let html = "<!-- € 🎉 café --><div>ok</div>";
        assert_eq!(joined(&highlight_code(html, Some("html"))), html);
        let py = "s = \"\"\"€ 🎉 \\€ café\"\"\"\nt = '''€ 🎉'''";
        assert_eq!(joined(&highlight_code(py, Some("python"))), py);
    }
}
