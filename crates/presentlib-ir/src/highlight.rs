//! Zero-dependency, WASM-friendly syntax tokenizer and theme palettes for `<codeblock>`.

use crate::theme::{Color, Theme};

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

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CodePalette {
    pub is_dark: bool,
    pub bg: Color,
    pub border: Color,
    pub title_bg: Color,
    pub title_text: Color,
    pub line_num: Color,
    pub highlight_bg: Color,
    pub plain: Color,
    pub keyword: Color,
    pub ty: Color,
    pub string: Color,
    pub number: Color,
    pub comment: Color,
    pub function: Color,
    pub operator: Color,
    pub attribute: Color,
    pub tag: Color,
}

impl CodePalette {
    /// Light theme (GitHub / One-Light inspired).
    pub const fn light() -> Self {
        Self {
            is_dark: false,
            bg: Color::rgb(246, 248, 250),
            border: Color::rgb(208, 215, 222),
            title_bg: Color::rgb(234, 238, 242),
            title_text: Color::rgb(87, 96, 106),
            line_num: Color::rgb(140, 149, 159),
            highlight_bg: Color::rgba(255, 243, 163, 0.55),
            plain: Color::rgb(36, 41, 47),
            keyword: Color::rgb(207, 34, 46),
            ty: Color::rgb(149, 56, 0),
            string: Color::rgb(10, 48, 105),
            number: Color::rgb(5, 80, 174),
            comment: Color::rgb(110, 119, 129),
            function: Color::rgb(130, 80, 223),
            operator: Color::rgb(5, 80, 174),
            attribute: Color::rgb(17, 99, 41),
            tag: Color::rgb(17, 99, 41),
        }
    }

    /// Dark theme (One-Dark inspired).
    pub const fn dark() -> Self {
        Self {
            is_dark: true,
            bg: Color::rgb(30, 34, 42),
            border: Color::rgb(55, 62, 75),
            title_bg: Color::rgb(39, 44, 54),
            title_text: Color::rgb(171, 178, 191),
            line_num: Color::rgb(92, 99, 112),
            highlight_bg: Color::rgba(62, 68, 81, 0.7),
            plain: Color::rgb(220, 223, 228),
            keyword: Color::rgb(198, 120, 221),
            ty: Color::rgb(229, 192, 123),
            string: Color::rgb(152, 195, 121),
            number: Color::rgb(209, 154, 102),
            comment: Color::rgb(127, 132, 142),
            function: Color::rgb(97, 175, 239),
            operator: Color::rgb(86, 182, 194),
            attribute: Color::rgb(209, 154, 102),
            tag: Color::rgb(224, 108, 117),
        }
    }

    /// Pick dark or light palette based on explicit `override_mode` (`"light"`/`"dark"`)
    /// or the deck theme background's relative luminance.
    pub fn for_theme(theme: &Theme, override_mode: Option<&str>) -> Self {
        match override_mode
            .map(|m| m.trim().to_ascii_lowercase())
            .as_deref()
        {
            Some("dark") => Self::dark(),
            Some("light") => Self::light(),
            _ => {
                let bg = theme.background;
                let lum = 0.2126 * (bg.r as f32 / 255.0)
                    + 0.7152 * (bg.g as f32 / 255.0)
                    + 0.0722 * (bg.b as f32 / 255.0);
                if lum < 0.5 {
                    Self::dark()
                } else {
                    Self::light()
                }
            }
        }
    }

    pub fn color_for(&self, kind: TokenKind) -> Color {
        match kind {
            TokenKind::Plain => self.plain,
            TokenKind::Keyword => self.keyword,
            TokenKind::Type => self.ty,
            TokenKind::String => self.string,
            TokenKind::Number => self.number,
            TokenKind::Comment => self.comment,
            TokenKind::Function => self.function,
            TokenKind::Operator => self.operator,
            TokenKind::Attribute => self.attribute,
            TokenKind::Tag => self.tag,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Lang {
    Rust,
    Python,
    Js,
    Html,
    Css,
    Json,
    Bash,
    Sql,
    YamlToml,
    CLike,
    Plain,
}

impl Lang {
    fn from_name(raw: Option<&str>) -> Self {
        let Some(name) = raw else {
            return Self::Plain;
        };
        match name.trim().to_ascii_lowercase().as_str() {
            "rust" | "rs" => Self::Rust,
            "python" | "py" | "python3" => Self::Python,
            "javascript" | "js" | "jsx" | "typescript" | "ts" | "tsx" | "mjs" => Self::Js,
            "html" | "htm" | "xml" | "svg" => Self::Html,
            "css" | "scss" | "pcss" => Self::Css,
            "json" | "jsonc" => Self::Json,
            "bash" | "sh" | "shell" | "zsh" => Self::Bash,
            "sql" | "postgres" | "sqlite" => Self::Sql,
            "yaml" | "yml" | "toml" => Self::YamlToml,
            "go" | "golang" | "c" | "cpp" | "c++" | "java" => Self::CLike,
            _ => Self::Plain,
        }
    }

    fn keywords(self) -> &'static [&'static str] {
        match self {
            Self::Rust => &[
                "as", "async", "await", "break", "const", "continue", "crate", "dyn", "else",
                "enum", "extern", "false", "fn", "for", "if", "impl", "in", "let", "loop", "match",
                "mod", "move", "mut", "pub", "ref", "return", "self", "Self", "static", "struct",
                "super", "trait", "true", "type", "unsafe", "use", "where", "while",
            ],
            Self::Python => &[
                "False", "None", "True", "and", "as", "assert", "async", "await", "break", "class",
                "continue", "def", "del", "elif", "else", "except", "finally", "for", "from",
                "global", "if", "import", "in", "is", "lambda", "nonlocal", "not", "or", "pass",
                "raise", "return", "try", "while", "with", "yield", "match", "case",
            ],
            Self::Js => &[
                "as",
                "async",
                "await",
                "break",
                "case",
                "catch",
                "class",
                "const",
                "continue",
                "debugger",
                "default",
                "delete",
                "do",
                "else",
                "enum",
                "export",
                "extends",
                "false",
                "finally",
                "for",
                "from",
                "function",
                "if",
                "implements",
                "import",
                "in",
                "instanceof",
                "interface",
                "let",
                "new",
                "null",
                "of",
                "package",
                "private",
                "protected",
                "public",
                "return",
                "static",
                "super",
                "switch",
                "this",
                "throw",
                "true",
                "try",
                "type",
                "typeof",
                "undefined",
                "var",
                "void",
                "while",
                "with",
                "yield",
            ],
            Self::Bash => &[
                "if", "then", "else", "elif", "fi", "for", "while", "until", "do", "done", "case",
                "esac", "in", "function", "select", "return", "exit", "export", "local", "echo",
                "cd", "true", "false",
            ],
            Self::Sql => &[
                "SELECT", "FROM", "WHERE", "INSERT", "INTO", "VALUES", "UPDATE", "SET", "DELETE",
                "CREATE", "TABLE", "ALTER", "DROP", "JOIN", "INNER", "LEFT", "RIGHT", "OUTER",
                "ON", "GROUP", "BY", "ORDER", "ASC", "DESC", "HAVING", "LIMIT", "OFFSET", "AS",
                "AND", "OR", "NOT", "NULL", "IS", "IN", "EXISTS", "DISTINCT", "COUNT", "SUM",
                "AVG", "MIN", "MAX", "CASE", "WHEN", "THEN", "ELSE", "END", "PRIMARY", "KEY",
            ],
            Self::YamlToml => &["true", "false", "null", "yes", "no"],
            Self::Json => &["true", "false", "null"],
            Self::CLike => &[
                "auto",
                "break",
                "case",
                "chan",
                "class",
                "const",
                "continue",
                "default",
                "defer",
                "do",
                "else",
                "enum",
                "export",
                "extends",
                "false",
                "final",
                "for",
                "func",
                "go",
                "goto",
                "if",
                "implements",
                "import",
                "interface",
                "map",
                "namespace",
                "new",
                "nil",
                "null",
                "package",
                "private",
                "protected",
                "public",
                "range",
                "return",
                "select",
                "sizeof",
                "static",
                "struct",
                "switch",
                "this",
                "throw",
                "true",
                "try",
                "type",
                "typedef",
                "using",
                "var",
                "void",
                "while",
            ],
            Self::Css => &[
                "important",
                "from",
                "to",
                "and",
                "not",
                "or",
                "solid",
                "dashed",
                "dotted",
                "none",
                "auto",
            ],
            Self::Html | Self::Plain => &[],
        }
    }

    fn types(self) -> &'static [&'static str] {
        match self {
            Self::Rust => &[
                "bool", "char", "str", "u8", "u16", "u32", "u64", "u128", "usize", "i8", "i16",
                "i32", "i64", "i128", "isize", "f32", "f64", "String", "Vec", "Option", "Result",
                "Box", "Rc", "Arc", "HashMap", "HashSet", "Some", "None", "Ok", "Err",
            ],
            Self::Python => &[
                "int",
                "float",
                "str",
                "bool",
                "list",
                "dict",
                "tuple",
                "set",
                "bytes",
                "object",
                "Exception",
                "ValueError",
                "TypeError",
            ],
            Self::Js => &[
                "string",
                "number",
                "boolean",
                "object",
                "any",
                "unknown",
                "never",
                "Array",
                "Promise",
                "Record",
                "Partial",
                "Map",
                "Set",
                "Date",
                "Error",
                "Uint8Array",
            ],
            Self::Sql => &[
                "INT",
                "INTEGER",
                "BIGINT",
                "SMALLINT",
                "TEXT",
                "VARCHAR",
                "CHAR",
                "BOOLEAN",
                "BOOL",
                "FLOAT",
                "DOUBLE",
                "DECIMAL",
                "NUMERIC",
                "DATE",
                "TIMESTAMP",
                "JSON",
                "JSONB",
                "UUID",
            ],
            Self::CLike => &[
                "int", "int8", "int16", "int32", "int64", "uint", "uint8", "uint16", "uint32",
                "uint64", "float", "float32", "float64", "double", "char", "bool", "boolean",
                "string", "String", "size_t", "error", "byte", "rune",
            ],
            _ => &[],
        }
    }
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
    let mut lines: Vec<Vec<CodeToken<'a>>> = vec![Vec::new()];
    for tok in tokens {
        let mut rest = tok.text;
        while let Some(idx) = rest.find('\n') {
            let before = &rest[..idx];
            let before = before.strip_suffix('\r').unwrap_or(before);
            if !before.is_empty() {
                push_merged(lines.last_mut().expect("non-empty lines"), tok.kind, before);
            }
            lines.push(Vec::new());
            rest = &rest[idx + 1..];
        }
        let tail = rest.strip_suffix('\r').unwrap_or(rest);
        if !tail.is_empty() {
            push_merged(lines.last_mut().expect("non-empty lines"), tok.kind, tail);
        }
    }
    lines
}

fn push_merged<'a>(line: &mut Vec<CodeToken<'a>>, kind: TokenKind, text: &'a str) {
    line.push(CodeToken { kind, text });
}

fn is_ident_start(b: u8) -> bool {
    b.is_ascii_alphabetic() || b == b'_'
}

fn is_ident_cont(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_'
}

fn tokenize_general<'a>(src: &'a str, lang: Lang) -> Vec<CodeToken<'a>> {
    let bytes = src.as_bytes();
    let len = bytes.len();
    let mut i = 0;
    let mut out = Vec::new();
    let keywords = lang.keywords();
    let types = lang.types();

    while i < len {
        let b = bytes[i];

        // Comments
        if matches!(lang, Lang::Rust | Lang::Js | Lang::CLike | Lang::Json)
            && i + 1 < len
            && bytes[i] == b'/'
            && bytes[i + 1] == b'/'
        {
            let start = i;
            i += 2;
            while i < len && bytes[i] != b'\n' {
                i += 1;
            }
            out.push(CodeToken {
                kind: TokenKind::Comment,
                text: &src[start..i],
            });
            continue;
        }
        if matches!(lang, Lang::Rust | Lang::Js | Lang::CLike | Lang::Sql)
            && i + 1 < len
            && bytes[i] == b'/'
            && bytes[i + 1] == b'*'
        {
            let start = i;
            i += 2;
            while i + 1 < len && !(bytes[i] == b'*' && bytes[i + 1] == b'/') {
                i += 1;
            }
            i = (i + 2).min(len);
            out.push(CodeToken {
                kind: TokenKind::Comment,
                text: &src[start..i],
            });
            continue;
        }
        if lang == Lang::Sql && i + 1 < len && bytes[i] == b'-' && bytes[i + 1] == b'-' {
            let start = i;
            i += 2;
            while i < len && bytes[i] != b'\n' {
                i += 1;
            }
            out.push(CodeToken {
                kind: TokenKind::Comment,
                text: &src[start..i],
            });
            continue;
        }
        if matches!(lang, Lang::Python | Lang::Bash | Lang::YamlToml) && b == b'#' {
            let start = i;
            while i < len && bytes[i] != b'\n' {
                i += 1;
            }
            out.push(CodeToken {
                kind: TokenKind::Comment,
                text: &src[start..i],
            });
            continue;
        }

        // Rust attributes #[...] and #![...]
        if lang == Lang::Rust
            && b == b'#'
            && (src[i..].starts_with("#[") || src[i..].starts_with("#!["))
        {
            let start = i;
            while i < len && bytes[i] != b']' && bytes[i] != b'\n' {
                i += 1;
            }
            if i < len && bytes[i] == b']' {
                i += 1;
            }
            out.push(CodeToken {
                kind: TokenKind::Attribute,
                text: &src[start..i],
            });
            continue;
        }

        // Python decorators @...
        if lang == Lang::Python && b == b'@' {
            let start = i;
            i += 1;
            while i < len && (is_ident_cont(bytes[i]) || bytes[i] == b'.') {
                i += 1;
            }
            out.push(CodeToken {
                kind: TokenKind::Attribute,
                text: &src[start..i],
            });
            continue;
        }

        // Triple-quoted Python strings
        if lang == Lang::Python && (src[i..].starts_with("\"\"\"") || src[i..].starts_with("'''")) {
            let quote = &src[i..i + 3];
            let start = i;
            i += 3;
            while i + 3 <= len && &src[i..i + 3] != quote {
                if bytes[i] == b'\\' && i + 1 < len {
                    i += 2;
                } else {
                    i += 1;
                }
            }
            i = (i + 3).min(len);
            out.push(CodeToken {
                kind: TokenKind::String,
                text: &src[start..i],
            });
            continue;
        }

        // Quoted strings ("..." or '...' or `...`)
        if b == b'"'
            || (b == b'\'' && lang != Lang::Rust)
            || (b == b'`' && matches!(lang, Lang::Js | Lang::Bash | Lang::CLike))
        {
            let quote = b;
            let start = i;
            i += 1;
            while i < len {
                if bytes[i] == b'\\' && i + 1 < len {
                    i += 2;
                } else if bytes[i] == quote {
                    i += 1;
                    break;
                } else if bytes[i] == b'\n' && quote != b'`' {
                    break;
                } else {
                    i += 1;
                }
            }
            out.push(CodeToken {
                kind: TokenKind::String,
                text: &src[start..i],
            });
            continue;
        }

        // Rust char literals / lifetimes
        if lang == Lang::Rust && b == b'\'' {
            let start = i;
            if i + 2 < len && bytes[i + 1] == b'\\' {
                let mut j = i + 3;
                while j < len && bytes[j] != b'\'' && bytes[j] != b'\n' && j - start < 8 {
                    j += 1;
                }
                if j < len && bytes[j] == b'\'' {
                    i = j + 1;
                    out.push(CodeToken {
                        kind: TokenKind::String,
                        text: &src[start..i],
                    });
                    continue;
                }
            } else if i + 2 < len && bytes[i + 2] == b'\'' && bytes[i + 1] != b'\n' {
                i += 3;
                out.push(CodeToken {
                    kind: TokenKind::String,
                    text: &src[start..i],
                });
                continue;
            }
            i += 1;
            while i < len && is_ident_cont(bytes[i]) {
                i += 1;
            }
            out.push(CodeToken {
                kind: TokenKind::Type,
                text: &src[start..i],
            });
            continue;
        }

        // Numbers
        if b.is_ascii_digit() {
            let start = i;
            if b == b'0'
                && i + 1 < len
                && matches!(bytes[i + 1], b'x' | b'X' | b'b' | b'B' | b'o' | b'O')
            {
                i += 2;
                while i < len && (bytes[i].is_ascii_hexdigit() || bytes[i] == b'_') {
                    i += 1;
                }
            } else {
                while i < len && (bytes[i].is_ascii_digit() || bytes[i] == b'_') {
                    i += 1;
                }
                if i + 1 < len && bytes[i] == b'.' && bytes[i + 1].is_ascii_digit() {
                    i += 1;
                    while i < len && (bytes[i].is_ascii_digit() || bytes[i] == b'_') {
                        i += 1;
                    }
                }
                if i < len && matches!(bytes[i], b'e' | b'E') {
                    i += 1;
                    if i < len && matches!(bytes[i], b'+' | b'-') {
                        i += 1;
                    }
                    while i < len && bytes[i].is_ascii_digit() {
                        i += 1;
                    }
                }
            }
            // Optional Rust numeric suffix
            if lang == Lang::Rust && i < len && is_ident_start(bytes[i]) {
                while i < len && is_ident_cont(bytes[i]) {
                    i += 1;
                }
            }
            out.push(CodeToken {
                kind: TokenKind::Number,
                text: &src[start..i],
            });
            continue;
        }

        // Identifiers / keywords / functions / JSON & YAML keys
        if is_ident_start(b) || (lang == Lang::Bash && b == b'$') {
            let start = i;
            if b == b'$' {
                i += 1;
            }
            while i < len
                && (is_ident_cont(bytes[i]) || (lang == Lang::YamlToml && bytes[i] == b'-'))
            {
                i += 1;
            }
            let word = &src[start..i];
            let mut look = i;
            while look < len && bytes[look] == b' ' {
                look += 1;
            }
            let is_call = look < len && bytes[look] == b'(';
            let is_macro = lang == Lang::Rust && i < len && bytes[i] == b'!';
            let is_yaml_key = lang == Lang::YamlToml
                && look < len
                && (bytes[look] == b':' || bytes[look] == b'=');

            let kind = if b == b'$' {
                TokenKind::Attribute
            } else if lang == Lang::Sql {
                let upper = word.to_ascii_uppercase();
                if is_call {
                    TokenKind::Function
                } else if keywords.contains(&upper.as_str()) {
                    TokenKind::Keyword
                } else if types.contains(&upper.as_str()) {
                    TokenKind::Type
                } else {
                    TokenKind::Plain
                }
            } else if keywords.contains(&word) {
                TokenKind::Keyword
            } else if types.contains(&word) {
                TokenKind::Type
            } else if is_yaml_key {
                TokenKind::Attribute
            } else if is_call || is_macro {
                if is_macro {
                    i += 1;
                }
                TokenKind::Function
            } else if word.chars().next().is_some_and(|c| c.is_ascii_uppercase())
                && word.chars().any(|c| c.is_ascii_lowercase())
            {
                TokenKind::Type
            } else {
                TokenKind::Plain
            };
            out.push(CodeToken {
                kind,
                text: &src[start..i],
            });
            continue;
        }

        // JSON property keys: "..." followed by :
        if lang == Lang::Json && b == b':' {
            if let Some(prev) = out.last_mut()
                && prev.kind == TokenKind::String
            {
                prev.kind = TokenKind::Attribute;
            }
            out.push(CodeToken {
                kind: TokenKind::Operator,
                text: &src[i..i + 1],
            });
            i += 1;
            continue;
        }

        // Operators / punctuation
        if matches!(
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
        ) {
            out.push(CodeToken {
                kind: TokenKind::Operator,
                text: &src[i..i + 1],
            });
            i += 1;
            continue;
        }

        // Whitespace / UTF-8 / punctuation
        let ch = src[i..].chars().next().expect("non-empty");
        let next = i + ch.len_utf8();
        out.push(CodeToken {
            kind: TokenKind::Plain,
            text: &src[i..next],
        });
        i = next;
    }
    out
}

fn tokenize_html<'a>(src: &'a str) -> Vec<CodeToken<'a>> {
    let bytes = src.as_bytes();
    let len = bytes.len();
    let mut i = 0;
    let mut out = Vec::new();
    let mut in_tag = false;

    while i < len {
        if src[i..].starts_with("<!--") {
            let start = i;
            i += 4;
            while i + 3 <= len && &src[i..i + 3] != "-->" {
                i += 1;
            }
            i = (i + 3).min(len);
            out.push(CodeToken {
                kind: TokenKind::Comment,
                text: &src[start..i],
            });
            continue;
        }
        if !in_tag && bytes[i] == b'<' {
            in_tag = true;
            let start = i;
            i += 1;
            if i < len && bytes[i] == b'/' {
                i += 1;
            }
            out.push(CodeToken {
                kind: TokenKind::Operator,
                text: &src[start..i],
            });
            let tstart = i;
            while i < len && (is_ident_cont(bytes[i]) || bytes[i] == b'-' || bytes[i] == b':') {
                i += 1;
            }
            if i > tstart {
                out.push(CodeToken {
                    kind: TokenKind::Tag,
                    text: &src[tstart..i],
                });
            }
            continue;
        }
        if in_tag {
            let b = bytes[i];
            if b == b'>' || (b == b'/' && i + 1 < len && bytes[i + 1] == b'>') {
                let end = if b == b'/' { i + 2 } else { i + 1 };
                out.push(CodeToken {
                    kind: TokenKind::Operator,
                    text: &src[i..end],
                });
                i = end;
                in_tag = false;
                continue;
            }
            if b == b'"' || b == b'\'' {
                let quote = b;
                let start = i;
                i += 1;
                while i < len && bytes[i] != quote {
                    i += 1;
                }
                i = (i + 1).min(len);
                out.push(CodeToken {
                    kind: TokenKind::String,
                    text: &src[start..i],
                });
                continue;
            }
            if is_ident_start(b) {
                let start = i;
                while i < len && (is_ident_cont(bytes[i]) || bytes[i] == b'-' || bytes[i] == b':') {
                    i += 1;
                }
                out.push(CodeToken {
                    kind: TokenKind::Attribute,
                    text: &src[start..i],
                });
                continue;
            }
            if b == b'=' {
                out.push(CodeToken {
                    kind: TokenKind::Operator,
                    text: &src[i..i + 1],
                });
                i += 1;
                continue;
            }
        }
        let ch = src[i..].chars().next().expect("non-empty");
        let next = i + ch.len_utf8();
        out.push(CodeToken {
            kind: TokenKind::Plain,
            text: &src[i..next],
        });
        i = next;
    }
    out
}

fn tokenize_css<'a>(src: &'a str) -> Vec<CodeToken<'a>> {
    let bytes = src.as_bytes();
    let len = bytes.len();
    let mut i = 0;
    let mut out = Vec::new();
    let mut in_block = false;

    while i < len {
        let b = bytes[i];
        if i + 1 < len && b == b'/' && bytes[i + 1] == b'*' {
            let start = i;
            i += 2;
            while i + 1 < len && !(bytes[i] == b'*' && bytes[i + 1] == b'/') {
                i += 1;
            }
            i = (i + 2).min(len);
            out.push(CodeToken {
                kind: TokenKind::Comment,
                text: &src[start..i],
            });
            continue;
        }
        if b == b'{' {
            in_block = true;
            out.push(CodeToken {
                kind: TokenKind::Plain,
                text: &src[i..i + 1],
            });
            i += 1;
            continue;
        }
        if b == b'}' {
            in_block = false;
            out.push(CodeToken {
                kind: TokenKind::Plain,
                text: &src[i..i + 1],
            });
            i += 1;
            continue;
        }
        if b == b'"' || b == b'\'' {
            let quote = b;
            let start = i;
            i += 1;
            while i < len && bytes[i] != quote {
                if bytes[i] == b'\\' && i + 1 < len {
                    i += 2;
                } else {
                    i += 1;
                }
            }
            i = (i + 1).min(len);
            out.push(CodeToken {
                kind: TokenKind::String,
                text: &src[start..i],
            });
            continue;
        }
        if !in_block && (b == b'.' || b == b'#' || b == b':' || is_ident_start(b)) {
            let start = i;
            i += 1;
            while i < len && (is_ident_cont(bytes[i]) || bytes[i] == b'-') {
                i += 1;
            }
            out.push(CodeToken {
                kind: if b == b'.' || b == b'#' {
                    TokenKind::Function
                } else {
                    TokenKind::Tag
                },
                text: &src[start..i],
            });
            continue;
        }
        if in_block && (is_ident_start(b) || b == b'-') {
            let start = i;
            i += 1;
            while i < len && (is_ident_cont(bytes[i]) || bytes[i] == b'-') {
                i += 1;
            }
            let word = &src[start..i];
            let mut look = i;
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
            out.push(CodeToken { kind, text: word });
            continue;
        }
        if in_block
            && (b.is_ascii_digit()
                || (b == b'#' && i + 1 < len && bytes[i + 1].is_ascii_hexdigit()))
        {
            let start = i;
            i += 1;
            while i < len
                && (bytes[i].is_ascii_hexdigit()
                    || bytes[i] == b'.'
                    || bytes[i].is_ascii_alphabetic()
                    || bytes[i] == b'%')
            {
                i += 1;
            }
            out.push(CodeToken {
                kind: TokenKind::Number,
                text: &src[start..i],
            });
            continue;
        }
        let ch = src[i..].chars().next().expect("non-empty");
        let next = i + ch.len_utf8();
        out.push(CodeToken {
            kind: TokenKind::Plain,
            text: &src[i..next],
        });
        i = next;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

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
    fn highlights_python_js_html_css_json_sql_bash_yaml() {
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
}
