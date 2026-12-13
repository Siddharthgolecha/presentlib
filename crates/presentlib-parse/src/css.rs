use presentlib_ir::{
    Combinator, ComplexSelector, CompoundSelector, Declaration, FontFaceRule, PseudoClass,
    StyleRule, Stylesheet, Weight,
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

        if bytes[i] == b'@' {
            i = parse_at_rule(&cleaned, i, &mut sheet);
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
        let (block, next) = take_block(&cleaned, i + 1);
        i = next;

        let declarations = parse_declarations(block);
        let selectors = parse_selector_list(prelude);
        if selectors.is_empty() || declarations.is_empty() {
            continue;
        }

        if add_rule(&mut sheet, selectors, declarations, order) {
            order += 1;
        }
    }

    sheet
}

/// Parse the at-rule starting at `start` (`@font-face` is kept, others such as `@charset` and
/// `@import` are skipped) and return the index just past it.
fn parse_at_rule(css: &str, start: usize, sheet: &mut Stylesheet) -> usize {
    let bytes = css.as_bytes();
    let mut i = start;
    while i < bytes.len() && bytes[i] != b';' && bytes[i] != b'{' {
        i += 1;
    }
    let prelude = css[start..i].trim();
    if i < bytes.len() && bytes[i] == b'{' {
        let (block, next) = take_block(css, i + 1);
        if prelude.eq_ignore_ascii_case("@font-face")
            && let Some(ff) = parse_font_face(block)
        {
            sheet.font_faces.push(ff);
        }
        next
    } else {
        (i + 1).min(bytes.len())
    }
}

/// Record `:root` custom properties and push the remaining selectors as a rule.
///
/// Returns `true` when a rule was added (so the caller advances the source order).
fn add_rule(
    sheet: &mut Stylesheet,
    selectors: Vec<ComplexSelector>,
    declarations: Vec<Declaration>,
    order: usize,
) -> bool {
    if selectors.iter().any(|s| s.is_root()) {
        for decl in &declarations {
            if decl.name.starts_with("--") {
                sheet
                    .root_vars
                    .insert(decl.name.clone(), decl.value.clone());
            }
        }
    }
    let non_root: Vec<ComplexSelector> = selectors.into_iter().filter(|s| !s.is_root()).collect();
    if non_root.is_empty() {
        return false;
    }
    sheet.rules.push(StyleRule {
        selectors: non_root,
        declarations,
        order,
    });
    true
}

/// Read a `{ ... }` body whose opening brace precedes `start`, honouring nested braces.
///
/// Returns the text between the braces and the index just past the closing brace (or the end of
/// input when the block is unterminated).
fn take_block(css: &str, start: usize) -> (&str, usize) {
    let bytes = css.as_bytes();
    let mut depth = 1usize;
    let mut i = start;
    while i < bytes.len() {
        match bytes[i] {
            b'{' => depth += 1,
            b'}' => {
                depth -= 1;
                if depth == 0 {
                    return (&css[start..i], i + 1);
                }
            }
            _ => {}
        }
        i += 1;
    }
    (&css[start..i], i)
}

fn parse_font_face(block: &str) -> Option<FontFaceRule> {
    let decls = parse_declarations(block);
    let mut family: Option<String> = None;
    let mut src: Option<String> = None;
    let mut weight: Option<Weight> = None;
    let mut italic = false;
    let mut embed = true;

    for d in decls {
        match d.name.as_str() {
            "font-family" => {
                let clean = d.value.trim().trim_matches('"').trim_matches('\'').trim();
                if !clean.is_empty() {
                    family = Some(clean.to_string());
                }
            }
            "src" => {
                if let Some(u) = extract_css_url(&d.value) {
                    src = Some(u);
                }
            }
            "font-weight" => weight = Weight::parse(&d.value),
            "font-style" => {
                let lower = d.value.trim().to_ascii_lowercase();
                italic = lower == "italic" || lower == "oblique";
            }
            "font-embed" => {
                embed = !d.value.trim().eq_ignore_ascii_case("none");
            }
            _ => {}
        }
    }
    Some(FontFaceRule {
        family: family?,
        src: src?,
        weight,
        italic,
        embed,
    })
}

pub fn extract_css_url(raw: &str) -> Option<String> {
    let lower = raw.to_ascii_lowercase();
    let idx = lower.find("url(")?;
    let rest = &raw[idx + 4..];
    let end = rest.find(')')?;
    let inner = rest[..end]
        .trim()
        .trim_matches('"')
        .trim_matches('\'')
        .trim();
    if inner.is_empty() {
        None
    } else {
        Some(inner.to_string())
    }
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
    assemble_complex_selector(tokenize_complex_selector(input))
}

/// Split a complex selector on whitespace and `>` combinators (outside parentheses).
///
/// Each part carries the combinator that precedes it (`None` for the first part).
fn tokenize_complex_selector(input: &str) -> Vec<(Option<Combinator>, String)> {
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
    parts
}

/// Parse each tokenized part as a compound selector and join them into a complex selector.
fn assemble_complex_selector(parts: Vec<(Option<Combinator>, String)>) -> Option<ComplexSelector> {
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
                let cls = take_ident(&chars, &mut i);
                if !cls.is_empty() {
                    sel.classes.push(cls);
                }
            }
            '#' => {
                i += 1;
                let id = take_ident(&chars, &mut i);
                if !id.is_empty() {
                    sel.id = Some(id);
                }
            }
            ':' => {
                i += 1;
                let name = take_ident(&chars, &mut i);
                let arg = take_paren_arg(&chars, &mut i);
                sel.pseudos
                    .extend(parse_pseudo_class(&name, arg.as_deref()));
            }
            '*' => {
                sel.tag = Some("*".to_string());
                i += 1;
            }
            c if is_ident_char(c) => {
                let tag = take_ident(&chars, &mut i);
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

/// Consume the run of identifier characters starting at `*i` and return it.
fn take_ident(chars: &[char], i: &mut usize) -> String {
    let start = *i;
    while *i < chars.len() && is_ident_char(chars[*i]) {
        *i += 1;
    }
    chars[start..*i].iter().collect()
}

/// Consume a `(...)` argument at `*i`, if present, and return its text.
///
/// An unterminated argument runs to the end of the input.
fn take_paren_arg(chars: &[char], i: &mut usize) -> Option<String> {
    if *i >= chars.len() || chars[*i] != '(' {
        return None;
    }
    *i += 1;
    let start = *i;
    while *i < chars.len() && chars[*i] != ')' {
        *i += 1;
    }
    let arg: String = chars[start..*i].iter().collect();
    if *i < chars.len() {
        *i += 1;
    }
    Some(arg)
}

/// Map a pseudo-class name (and optional argument) to a supported `PseudoClass`.
///
/// Unsupported names and invalid `nth-child` arguments yield `None`.
fn parse_pseudo_class(name: &str, arg: Option<&str>) -> Option<PseudoClass> {
    match name.to_ascii_lowercase().as_str() {
        "root" => Some(PseudoClass::Root),
        "first-child" => Some(PseudoClass::FirstChild),
        "last-child" => Some(PseudoClass::LastChild),
        "nth-child" => arg
            .and_then(|a| a.trim().parse::<usize>().ok())
            .map(PseudoClass::NthChild),
        _ => None,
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

    #[test]
    fn parses_font_face_rules() {
        let css = r#"
            @font-face {
                font-family: "Brand Sans";
                src: url("fonts/BrandSans-Bold.ttf") format("truetype");
                font-weight: bold;
                font-style: italic;
            }
            @font-face {
                font-family: 'Local Only';
                src: url('fonts/Local.otf');
                font-embed: none;
            }
        "#;
        let sheet = parse_stylesheet(css);
        assert_eq!(sheet.font_faces.len(), 2);
        assert_eq!(sheet.font_faces[0].family, "Brand Sans");
        assert_eq!(sheet.font_faces[0].src, "fonts/BrandSans-Bold.ttf");
        assert_eq!(sheet.font_faces[0].weight, Some(Weight::Bold));
        assert!(sheet.font_faces[0].italic);
        assert!(sheet.font_faces[0].embed);

        assert_eq!(sheet.font_faces[1].family, "Local Only");
        assert!(!sheet.font_faces[1].embed);
    }

    #[test]
    fn take_block_handles_nesting_and_unterminated_input() {
        assert_eq!(take_block("a{b}c", 2), ("b", 4));
        assert_eq!(take_block("x{a{b}c}d", 2), ("a{b}c", 8));
        assert_eq!(take_block("x{abc", 2), ("abc", 5));
    }

    fn compound(
        tag: Option<&str>,
        id: Option<&str>,
        classes: &[&str],
        pseudos: Vec<PseudoClass>,
    ) -> CompoundSelector {
        CompoundSelector {
            tag: tag.map(str::to_string),
            id: id.map(str::to_string),
            classes: classes.iter().map(|c| c.to_string()).collect(),
            pseudos,
        }
    }

    fn only_tag(tag: &str) -> CompoundSelector {
        compound(Some(tag), None, &[], vec![])
    }

    #[test]
    fn compound_selector_parses_tag_class_and_id() {
        assert_eq!(
            parse_compound_selector("H1.title.big#main"),
            Some(compound(
                Some("h1"),
                Some("main"),
                &["title", "big"],
                vec![]
            ))
        );
        assert_eq!(
            parse_compound_selector(".cls"),
            Some(compound(None, None, &["cls"], vec![]))
        );
        assert_eq!(
            parse_compound_selector("#id"),
            Some(compound(None, Some("id"), &[], vec![]))
        );
    }

    #[test]
    fn compound_selector_parses_universal_selector() {
        assert_eq!(parse_compound_selector("*"), Some(only_tag("*")));
    }

    #[test]
    fn compound_selector_parses_pseudo_classes() {
        assert_eq!(
            parse_compound_selector(":root"),
            Some(compound(None, None, &[], vec![PseudoClass::Root]))
        );
        assert_eq!(
            parse_compound_selector("li:first-child"),
            Some(compound(
                Some("li"),
                None,
                &[],
                vec![PseudoClass::FirstChild]
            ))
        );
        assert_eq!(
            parse_compound_selector("li:LAST-child"),
            Some(compound(
                Some("li"),
                None,
                &[],
                vec![PseudoClass::LastChild]
            ))
        );
        assert_eq!(
            parse_compound_selector("li:nth-child(2)"),
            Some(compound(
                Some("li"),
                None,
                &[],
                vec![PseudoClass::NthChild(2)]
            ))
        );
        assert_eq!(
            parse_compound_selector("li:nth-child( 3 )"),
            Some(compound(
                Some("li"),
                None,
                &[],
                vec![PseudoClass::NthChild(3)]
            ))
        );
    }

    #[test]
    fn compound_selector_ignores_unsupported_or_invalid_pseudo_classes() {
        assert_eq!(parse_compound_selector(":hover"), None);
        assert_eq!(parse_compound_selector("a:hover"), Some(only_tag("a")));
        assert_eq!(
            parse_compound_selector("a:nth-child(odd)"),
            Some(only_tag("a"))
        );
        assert_eq!(parse_compound_selector("a:nth-child"), Some(only_tag("a")));
    }

    #[test]
    fn compound_selector_handles_unterminated_args_and_empty_input() {
        assert_eq!(
            parse_compound_selector("a:nth-child(2"),
            Some(compound(
                Some("a"),
                None,
                &[],
                vec![PseudoClass::NthChild(2)]
            ))
        );
        assert_eq!(parse_compound_selector(""), None);
        assert_eq!(parse_compound_selector("."), None);
        assert_eq!(parse_compound_selector("#"), None);
    }

    #[test]
    fn complex_selector_parses_descendant_and_child_combinators() {
        let descendant = parse_complex_selector("section p").unwrap();
        assert_eq!(descendant.head, only_tag("section"));
        assert_eq!(
            descendant.rest,
            vec![(Combinator::Descendant, only_tag("p"))]
        );

        let child = parse_complex_selector("section>p").unwrap();
        assert_eq!(child.head, only_tag("section"));
        assert_eq!(child.rest, vec![(Combinator::Child, only_tag("p"))]);

        let spaced = parse_complex_selector("a  >  b c").unwrap();
        assert_eq!(spaced.head, only_tag("a"));
        assert_eq!(
            spaced.rest,
            vec![
                (Combinator::Child, only_tag("b")),
                (Combinator::Descendant, only_tag("c")),
            ]
        );
    }

    #[test]
    fn complex_selector_keeps_whitespace_and_combinators_inside_parens() {
        let spaced_arg = parse_complex_selector("li:nth-child( 2 ) a").unwrap();
        assert_eq!(
            spaced_arg.head,
            compound(Some("li"), None, &[], vec![PseudoClass::NthChild(2)])
        );
        assert_eq!(
            spaced_arg.rest,
            vec![(Combinator::Descendant, only_tag("a"))]
        );

        let combinator_arg = parse_complex_selector("li:nth-child(2 > 3) a").unwrap();
        assert_eq!(combinator_arg.head, only_tag("li"));
        assert_eq!(
            combinator_arg.rest,
            vec![(Combinator::Descendant, only_tag("a"))]
        );
    }

    #[test]
    fn complex_selector_rejects_empty_and_combinator_only_input() {
        assert_eq!(parse_complex_selector(""), None);
        assert_eq!(parse_complex_selector(">"), None);
        assert_eq!(parse_complex_selector("a > :hover"), None);
    }

    #[test]
    fn selector_list_splits_on_top_level_commas() {
        let list = parse_selector_list("h1, .a > b:nth-child(2), :root");
        assert_eq!(list.len(), 3);
        assert_eq!(list[0].head, only_tag("h1"));
        assert_eq!(list[1].head, compound(None, None, &["a"], vec![]));
        assert_eq!(
            list[1].rest,
            vec![(
                Combinator::Child,
                compound(Some("b"), None, &[], vec![PseudoClass::NthChild(2)])
            )]
        );
        assert!(list[2].is_root());
    }
}
