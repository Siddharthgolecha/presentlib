use presentlib_ir::{Node, NodeKind, RawElement as Element, RawNode as DomNode};

use super::super::inline::collect_raw_text;
use super::super::tokenizer::decode_entities;
use super::{attr_flag, build_ir_node};

pub(super) fn lower_codeblock(el: &Element) -> Node {
    let inner_code = el.children.iter().find_map(|c| match c {
        DomNode::Element(ce) if ce.tag == "code" => Some(ce),
        _ => None,
    });
    let raw = if let Some(ce) = inner_code {
        collect_raw_text(&ce.children)
    } else {
        collect_raw_text(&el.children)
    };
    let code = dedent_code(&decode_entities(&raw));
    let lang = extract_code_lang(el).or_else(|| inner_code.and_then(extract_code_lang));
    let line_numbers = attr_flag(el, "line-numbers") || attr_flag(el, "line_numbers");
    let highlight_lines = el
        .attrs
        .get("highlight")
        .or_else(|| el.attrs.get("highlight-lines"))
        .map(|s| parse_highlight_lines(s))
        .unwrap_or_default();
    let title = el.attrs.get("title").cloned();
    let code_theme = el
        .attrs
        .get("theme")
        .or_else(|| el.attrs.get("code-theme"))
        .cloned();

    build_ir_node(
        el,
        "codeblock",
        NodeKind::CodeBlock {
            code,
            lang,
            line_numbers,
            highlight_lines,
            title,
            code_theme,
        },
    )
}

fn extract_code_lang(el: &Element) -> Option<String> {
    if let Some(l) = el.attrs.get("lang").or_else(|| el.attrs.get("language")) {
        let t = l.trim();
        if !t.is_empty() {
            return Some(t.to_string());
        }
    }
    if let Some(cls) = el.attrs.get("class") {
        for tok in cls.split_whitespace() {
            if let Some(rest) = tok
                .strip_prefix("language-")
                .or_else(|| tok.strip_prefix("lang-"))
                && !rest.is_empty()
            {
                return Some(rest.to_string());
            }
        }
    }
    None
}

fn parse_highlight_lines(raw: &str) -> Vec<usize> {
    let mut lines = Vec::new();
    for part in raw.split(',').map(str::trim).filter(|s| !s.is_empty()) {
        if lines.len() >= 1000 {
            break;
        }
        if let Some((a, b)) = part.split_once('-')
            && let (Ok(start), Ok(end)) = (a.trim().parse::<usize>(), b.trim().parse::<usize>())
            && start > 0
            && end >= start
        {
            for n in start..=end.min(start.saturating_add(500)) {
                if lines.len() >= 1000 {
                    break;
                }
                if !lines.contains(&n) {
                    lines.push(n);
                }
            }
        } else if let Ok(n) = part.parse::<usize>()
            && n > 0
            && !lines.contains(&n)
        {
            lines.push(n);
        }
    }
    lines
}

fn dedent_code(raw: &str) -> String {
    let normalized = raw.replace("\r\n", "\n");
    let lines: Vec<&str> = normalized.split('\n').collect();
    let Some(start) = lines.iter().position(|l| !l.trim().is_empty()) else {
        return String::new();
    };
    let end = lines
        .iter()
        .rposition(|l| !l.trim().is_empty())
        .unwrap_or(start);
    let lines = &lines[start..=end];
    let min_indent = lines
        .iter()
        .filter(|l| !l.trim().is_empty())
        .map(|l| l.bytes().take_while(|b| *b == b' ' || *b == b'\t').count())
        .min()
        .unwrap_or(0);
    lines
        .iter()
        .copied()
        .map(|l| {
            if l.len() >= min_indent && !l.trim().is_empty() {
                &l[min_indent..]
            } else if l.trim().is_empty() {
                ""
            } else {
                l
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
}
