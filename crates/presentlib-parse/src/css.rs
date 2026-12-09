use presentlib_ir::{
    Combinator, ComplexSelector, CompoundSelector, Declaration, PseudoClass, StyleRule, Stylesheet,
};

/// Parse a CSS stylesheet string into a `Stylesheet` AST.
pub fn parse_stylesheet(input: &str) -> Stylesheet {
    let cleaned = strip_comments(input);
    let mut sheet = Stylesheet::default();
    let mut order = 0usize;

    let bytes = cleaned.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        // Skip whitespace
        while i < bytes.len() && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        if i >= bytes.len() {
            break;
        }

        // Skip @-rules for now (e.g. @charset, @import) cleanly
        if bytes[i] == b'@' {
            while i < bytes.len() && bytes[i] != b';' && bytes[i] != b'{' {
                i += 1;
            }
            if i < bytes.len() && bytes[i] == b'{' {
                let mut depth = 1usize;
                i += 1;
                while i < bytes.len() && depth > 0 {
                    if bytes[i] == b'{' {
                        depth += 1;
                    } else if bytes[i] == b'}' {
                        depth -= 1;
                    }
                    i += 1;
                }
            } else if i < bytes.len() {
                i += 1;
            }
            continue;
        }

        // Read selector prelude until '{'
        let sel_start = i;
        while i < bytes.len() && bytes[i] != b'{' {
            i += 1;
        }
        if i >= bytes.len() {
            break;
        }
        let prelude = cleaned[sel_start..i].trim();
        i += 1; // skip '{'

        // Read block until matching '}'
        let block_start = i;
        let mut depth = 1usize;
        while i < bytes.len() && depth > 0 {
            if bytes[i] == b'{' {
                depth += 1;
            } else if bytes[i] == b'}' {
                depth -= 1;
                if depth == 0 {
                    break;
                }
            }
            i += 1;
        }
        let block = &cleaned[block_start..i];
        if i < bytes.len() && bytes[i] == b'}' {
            i += 1;
        }

        let declarations = parse_declarations(block);
        let selectors = parse_selector_list(prelude);
        if selectors.is_empty() || declarations.is_empty() {
            continue;
        }

        // Extract :root custom properties
        if selectors.iter().any(|s| s.is_root()) {
            for decl in &declarations {
                if decl.name.starts_with("--") {
                    sheet
                        .root_vars
                        .insert(decl.name.clone(), decl.value.clone());
                }
            }
        }

        let non_root: Vec<ComplexSelector> =
            selectors.into_iter().filter(|s| !s.is_root()).collect();
        if !non_root.is_empty() {
            sheet.rules.push(StyleRule {
                selectors: non_root,
                declarations,
                order,
            });
            order += 1;
        }
    }

    sheet
}

/// Parse semicolon-separated CSS declarations (also used for inline `style="..."`).
pub fn parse_declarations(block: &str) -> Vec<Declaration> {
    let cleaned = strip_comments(block);
    let mut out = Vec::new();
    for raw_decl in split_top_level(&cleaned, ';') {
        let decl = raw_decl.trim();
        if decl.is_empty() {
            continue;
        }
        let Some((name, val)) = decl.split_once(':') else {
            continue;
        };
        let name = name.trim();
        let name = if name.starts_with("--") {
            name.to_string()
        } else {
            name.to_ascii_lowercase()
        };
        let mut value = val.trim().to_string();
        let mut important = false;
        if let Some(stripped) = value.strip_suffix("!important") {
            value = stripped.trim().to_string();
            important = true;
        }
        if !name.is_empty() && !value.is_empty() {
            out.push(Declaration {
                name,
                value,
                important,
            });
        }
    }
    out
}

fn parse_selector_list(input: &str) -> Vec<ComplexSelector> {
    split_top_level(input, ',')
        .into_iter()
        .filter_map(|s| parse_complex_selector(s.trim()))
        .collect()
}

fn parse_complex_selector(input: &str) -> Option<ComplexSelector> {
    if input.is_empty() {
        return None;
    }
    // Tokenize by whitespace and '>' combinator
    let mut parts: Vec<(Option<Combinator>, String)> = Vec::new();
    let mut current = String::new();
    let mut pending_comb: Option<Combinator> = None;
    let mut paren_depth = 0usize;

    for ch in input.chars() {
        match ch {
            '(' => {
                paren_depth += 1;
                current.push(ch);
            }
            ')' => {
                paren_depth = paren_depth.saturating_sub(1);
                current.push(ch);
            }
            '>' if paren_depth == 0 => {
                if !current.is_empty() {
                    parts.push((pending_comb.take(), std::mem::take(&mut current)));
                }
                pending_comb = Some(Combinator::Child);
            }
            c if c.is_ascii_whitespace() && paren_depth == 0 => {
                if !current.is_empty() {
                    parts.push((pending_comb.take(), std::mem::take(&mut current)));
                    pending_comb = Some(Combinator::Descendant);
                }
            }
            _ => current.push(ch),
        }
    }
    if !current.is_empty() {
        parts.push((pending_comb.take(), current));
    }

    if parts.is_empty() {
        return None;
    }

    let mut iter = parts.into_iter();
    let (_, first_raw) = iter.next()?;
    let head = parse_compound_selector(&first_raw)?;
    let mut rest = Vec::new();
    for (comb, raw) in iter {
        let compound = parse_compound_selector(&raw)?;
        rest.push((comb.unwrap_or(Combinator::Descendant), compound));
    }
    Some(ComplexSelector { head, rest })
}

fn parse_compound_selector(input: &str) -> Option<CompoundSelector> {
    if input.is_empty() {
        return None;
    }
    let mut sel = CompoundSelector::default();
    let chars: Vec<char> = input.chars().collect();
    let mut i = 0;

    while i < chars.len() {
        match chars[i] {
            '.' => {
                i += 1;
                let start = i;
                while i < chars.len() && is_ident_char(chars[i]) {
                    i += 1;
                }
                let cls: String = chars[start..i].iter().collect();
                if !cls.is_empty() {
                    sel.classes.push(cls);
                }
            }
            '#' => {
                i += 1;
                let start = i;
                while i < chars.len() && is_ident_char(chars[i]) {
                    i += 1;
                }
                let id: String = chars[start..i].iter().collect();
                if !id.is_empty() {
                    sel.id = Some(id);
                }
            }
            ':' => {
                i += 1;
                let start = i;
                while i < chars.len() && is_ident_char(chars[i]) {
                    i += 1;
                }
                let name: String = chars[start..i].iter().collect();
                let mut arg = None;
                if i < chars.len() && chars[i] == '(' {
                    i += 1;
                    let arg_start = i;
                    while i < chars.len() && chars[i] != ')' {
                        i += 1;
                    }
                    arg = Some(chars[arg_start..i].iter().collect::<String>());
                    if i < chars.len() && chars[i] == ')' {
                        i += 1;
                    }
                }
                match name.to_ascii_lowercase().as_str() {
                    "root" => sel.pseudos.push(PseudoClass::Root),
                    "first-child" => sel.pseudos.push(PseudoClass::FirstChild),
                    "last-child" => sel.pseudos.push(PseudoClass::LastChild),
                    "nth-child" => {
                        if let Some(Ok(n)) = arg.as_deref().map(|a| a.trim().parse::<usize>()) {
                            sel.pseudos.push(PseudoClass::NthChild(n));
                        }
                    }
                    _ => {}
                }
            }
            '*' => {
                sel.tag = Some("*".to_string());
                i += 1;
            }
            c if is_ident_char(c) => {
                let start = i;
                while i < chars.len() && is_ident_char(chars[i]) {
                    i += 1;
                }
                let tag: String = chars[start..i].iter().collect();
                sel.tag = Some(tag.to_ascii_lowercase());
            }
            _ => {
                i += 1;
            }
        }
    }

    if sel.tag.is_none() && sel.id.is_none() && sel.classes.is_empty() && sel.pseudos.is_empty() {
        None
    } else {
        Some(sel)
    }
}

fn is_ident_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '-' || c == '_'
}

fn strip_comments(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let bytes = input.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if i + 1 < bytes.len() && bytes[i] == b'/' && bytes[i + 1] == b'*' {
            i += 2;
            while i + 1 < bytes.len() && !(bytes[i] == b'*' && bytes[i + 1] == b'/') {
                i += 1;
            }
            i = (i + 2).min(bytes.len());
        } else {
            // `i` always sits on a char boundary, so a next char exists while `i < len`.
            let Some(ch) = input[i..].chars().next() else {
                break;
            };
            out.push(ch);
            i += ch.len_utf8();
        }
    }
    out
}

fn split_top_level(input: &str, sep: char) -> Vec<&str> {
    let mut out = Vec::new();
    let mut start = 0;
    let mut paren = 0usize;
    let mut quote: Option<char> = None;

    for (idx, ch) in input.char_indices() {
        if let Some(q) = quote {
            if ch == q {
                quote = None;
            }
            continue;
        }
        match ch {
            '"' | '\'' => quote = Some(ch),
            '(' => paren += 1,
            ')' => paren = paren.saturating_sub(1),
            c if c == sep && paren == 0 => {
                out.push(&input[start..idx]);
                start = idx + ch.len_utf8();
            }
            _ => {}
        }
    }
    out.push(&input[start..]);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_root_vars_and_rules() {
        let css = r#"
            /* comment */
            :root {
                --accent: #0F62FE;
                --pad: 20pt;
            }
            slide > .header h1.title {
                font-size: 36pt;
                color: var(--accent) !important;
            }
        "#;
        let sheet = parse_stylesheet(css);
        assert_eq!(sheet.root_vars.get("--accent").unwrap(), "#0F62FE");
        assert_eq!(sheet.rules.len(), 1);
        let rule = &sheet.rules[0];
        assert_eq!(rule.selectors[0].head.tag.as_deref(), Some("slide"));
        assert_eq!(rule.selectors[0].rest.len(), 2);
        assert_eq!(rule.selectors[0].rest[0].0, Combinator::Child);
        assert_eq!(rule.selectors[0].rest[1].0, Combinator::Descendant);
        assert_eq!(rule.declarations.len(), 2);
        assert!(rule.declarations[1].important);
    }
}
