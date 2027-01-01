//! Cascade through source-only inline and table elements, then apply native run/cell styles.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use presentlib_ir::{
    BulletMarker, Color, GeneratedSide, Node, NodeKind, OrderedListType, RichSpan, SourceBranch,
    SourceElement, TableCell,
};

use crate::cascade::StyleCtx;
use crate::selectors::{AncestorRef, NodeSite, SiblingPos};
use crate::{
    Background, ComputedStyle, Display, ListStyleType, StyledNode, TextDecoration, WhiteSpace,
};

const MAX_DECK_GENERATED_BYTES: usize = 4 * 1024 * 1024;

/// Share one selector-facing sibling list for every original HTML parent.
#[derive(Default)]
pub(crate) struct SourceNodes(RefCell<HashMap<*const SourceElement, Rc<[Node]>>>);

impl SourceNodes {
    fn for_branch(&self, branch: &SourceBranch) -> Rc<[Node]> {
        let key = branch.siblings.as_ptr();
        self.0
            .borrow_mut()
            .entry(key)
            .or_insert_with(|| branch.siblings.iter().map(synthetic_node).collect())
            .clone()
    }
}

#[derive(Clone, Default)]
struct TextOverrides {
    color: bool,
    weight: bool,
    italic: bool,
    decoration: bool,
    family: bool,
    size: bool,
    line_height: bool,
    fill: bool,
    paint: Option<Background>,
    alignment: bool,
    vertical: bool,
    border: bool,
    padding: bool,
}

impl TextOverrides {
    fn record(&mut self, name: &str) {
        match name {
            "color" => self.color = true,
            "font-weight" => self.weight = true,
            "font-style" => self.italic = true,
            "font-family" | "font" => self.family = true,
            "font-size" => self.size = true,
            "line-height" => self.line_height = true,
            "text-decoration" => self.decoration = true,
            "background" | "background-color" => self.fill = true,
            "text-align" => self.alignment = true,
            "vertical-align" => self.vertical = true,
            "border" | "border-color" => self.border = true,
            p if p == "padding" || p.starts_with("padding-") => self.padding = true,
            _ => {}
        }
    }
}

pub(crate) fn style_native_text(
    kind: &mut NodeKind,
    ancestors: &[AncestorRef<'_>],
    base: &ComputedStyle,
    cx: StyleCtx<'_>,
) {
    match kind {
        NodeKind::Text {
            paragraphs, wrap, ..
        } => {
            if let Some(whitespace) = base.white_space {
                *wrap = whitespace.wraps();
            }
            style_paragraphs(paragraphs, ancestors, base, TextOverrides::default(), cx);
        }
        NodeKind::Shape {
            label: Some(paragraphs),
            ..
        } => {
            style_paragraphs(paragraphs, ancestors, base, TextOverrides::default(), cx);
        }
        NodeKind::Bullets {
            items,
            marker,
            list_type,
            ..
        } => {
            if let Some(lst) = base.list_style_type {
                apply_list_style_type(lst, marker, list_type);
            }
            style_bullet_items(items, ancestors, base, cx);
        }
        NodeKind::Table { rows, caption, .. } => {
            for cell in rows
                .iter_mut()
                .flatten()
                .filter(|c| !c.merged_h && !c.merged_v)
            {
                style_cell(cell, ancestors, base, cx);
            }
            if let Some(paras) = caption {
                style_synthetic_child_text("caption", paras, ancestors, base, cx);
            }
        }
        NodeKind::Fieldset {
            legend: Some(spans),
            ..
        } => {
            let mut paras = vec![std::mem::take(spans)];
            style_synthetic_child_text("legend", &mut paras, ancestors, base, cx);
            if let Some(first) = paras.into_iter().next() {
                *spans = first;
            }
        }
        NodeKind::Checkbox { label, .. } => {
            apply_spans(label, ancestors, base, TextOverrides::default(), cx);
        }
        _ => {}
    }
}

fn apply_list_style_type(
    lst: ListStyleType,
    marker: &mut BulletMarker,
    list_type: &mut OrderedListType,
) {
    match lst {
        ListStyleType::None => *marker = BulletMarker::None,
        ListStyleType::Disc => *marker = BulletMarker::Bullet,
        ListStyleType::Dash => *marker = BulletMarker::Dash,
        ListStyleType::Decimal => {
            *marker = BulletMarker::Number;
            *list_type = OrderedListType::Decimal;
        }
        ListStyleType::LowerAlpha => {
            *marker = BulletMarker::Number;
            *list_type = OrderedListType::LowerAlpha;
        }
        ListStyleType::UpperAlpha => {
            *marker = BulletMarker::Number;
            *list_type = OrderedListType::UpperAlpha;
        }
        ListStyleType::LowerRoman => {
            *marker = BulletMarker::Number;
            *list_type = OrderedListType::LowerRoman;
        }
        ListStyleType::UpperRoman => {
            *marker = BulletMarker::Number;
            *list_type = OrderedListType::UpperRoman;
        }
    }
}

fn style_synthetic_child_text(
    tag: &str,
    paras: &mut Vec<Vec<RichSpan>>,
    ancestors: &[AncestorRef<'_>],
    base: &ComputedStyle,
    cx: StyleCtx<'_>,
) {
    let syn = Node::new(tag, NodeKind::Spacer);
    let siblings = [syn];
    let pos = SiblingPos {
        index: 0,
        siblings: &siblings,
    };
    let mut style = ComputedStyle::inherit_from(base);
    let mut set = TextOverrides::default();
    let scoped = cx.cascade(
        NodeSite {
            node: &siblings[0],
            ancestors,
            pos,
        },
        &mut style,
        base,
        base.font_size,
        |name| {
            set.record(name);
        },
    );
    let child_cx = StyleCtx {
        vars: scoped.as_ref().unwrap_or(cx.vars),
        ..cx
    };
    let mut chain = ancestors.to_vec();
    chain.push(AncestorRef {
        node: &siblings[0],
        pos,
    });
    style_paragraphs(paras, &chain, &style, set, child_cx);
}

fn style_bullet_items(
    items: &mut [presentlib_ir::BulletItem],
    ancestors: &[AncestorRef<'_>],
    base: &ComputedStyle,
    cx: StyleCtx<'_>,
) {
    for item in items {
        apply_spans(
            &mut item.spans,
            ancestors,
            base,
            TextOverrides::default(),
            cx,
        );
        style_bullet_items(&mut item.children, ancestors, base, cx);
    }
}

fn synthetic_node(src: &SourceElement) -> Node {
    let mut node = Node::new(&src.tag, NodeKind::Spacer);
    node.attrs = src.attrs.clone();
    node.id = src.attrs.get("id").cloned();
    node.inline_style = src.inline_style.clone();
    node.span = Some(src.span);
    if let Some(classes) = src.attrs.get("class") {
        node.classes = classes
            .split_ascii_whitespace()
            .map(str::to_owned)
            .collect();
    }
    node
}

struct PathCursor<'a> {
    ancestors: &'a [AncestorRef<'a>],
    base: &'a ComputedStyle,
    cx: StyleCtx<'a>,
    overrides: TextOverrides,
}

fn visit_path<'a, Output>(
    path: &[SourceBranch],
    cursor: PathCursor<'a>,
    done: impl FnOnce(&[AncestorRef<'_>], &ComputedStyle, StyleCtx<'_>, TextOverrides, bool) -> Output,
) -> Output {
    let PathCursor {
        ancestors,
        base,
        cx,
        mut overrides,
    } = cursor;
    let Some((branch, remaining)) = path.split_first() else {
        return done(ancestors, base, cx, overrides, false);
    };
    let siblings = cx.source_nodes.for_branch(branch);
    let Some(node) = siblings.get(branch.index) else {
        return done(ancestors, base, cx, overrides, false);
    };
    let pos = SiblingPos {
        index: branch.index,
        siblings: &siblings,
    };
    let mut style = ComputedStyle::inherit_from(base);
    let mut own_fill = node.attrs.contains_key("background") || node.attrs.contains_key("bg");
    if node.attrs.contains_key("color") {
        overrides.color = true;
    }
    let scope = cx.cascade(
        NodeSite {
            node,
            ancestors,
            pos,
        },
        &mut style,
        base,
        base.font_size,
        |name| {
            own_fill |= matches!(name, "background" | "background-color");
            overrides.record(name);
        },
    );
    if own_fill {
        overrides.fill = true;
        if style.background.is_some() {
            overrides.paint = style.background.clone();
        }
    }
    let cx = StyleCtx {
        vars: scope.as_ref().unwrap_or(cx.vars),
        ..cx
    };
    let mut chain = ancestors.to_vec();
    chain.push(AncestorRef { node, pos });
    if style.display == Display::None {
        return done(&chain, &style, cx, overrides, true);
    }
    visit_path(
        remaining,
        PathCursor {
            ancestors: &chain,
            base: &style,
            cx,
            overrides,
        },
        done,
    )
}

fn style_cell(
    cell: &mut TableCell,
    ancestors: &[AncestorRef<'_>],
    base: &ComputedStyle,
    cx: StyleCtx<'_>,
) {
    let path = std::mem::take(&mut cell.source_path);
    visit_path(
        &path,
        PathCursor {
            ancestors,
            base,
            cx,
            overrides: TextOverrides::default(),
        },
        |chain, style, cx, set, _hidden| {
            if set.fill {
                cell.fill = Some(solid_color(&set.paint).unwrap_or_else(transparent));
            }
            if set.color {
                cell.text_color = Some(style.color.to_css());
            }
            if set.border {
                cell.border_color = style.border_color.map(|color| color.to_css());
            }
            if set.alignment {
                cell.align = Some(style.text_align);
            }
            if set.vertical {
                cell.valign = Some(style.vertical_align);
            }
            if set.padding && style.padding_lengths.iter().all(Option::is_none) {
                let p = style.padding;
                cell.padding = Some([p.top, p.right, p.bottom, p.left]);
            }
            if cell.paragraphs.is_empty() {
                apply_spans(&mut cell.spans, chain, style, set, cx);
            } else {
                style_paragraphs(&mut cell.paragraphs, chain, style, set, cx);
                cell.spans = cell.paragraphs.iter().flatten().cloned().collect();
            }
        },
    );
}

fn solid_color(background: &Option<Background>) -> Option<String> {
    match background {
        Some(Background::Solid(color)) => Some(color.to_css()),
        _ => None,
    }
}

fn transparent() -> String {
    Color::TRANSPARENT.to_css()
}

fn style_paragraphs(
    paragraphs: &mut Vec<Vec<RichSpan>>,
    ancestors: &[AncestorRef<'_>],
    base: &ComputedStyle,
    set: TextOverrides,
    cx: StyleCtx<'_>,
) {
    if paragraphs.is_empty() {
        return;
    }
    for paragraph in paragraphs.iter_mut() {
        apply_spans(paragraph, ancestors, base, set.clone(), cx);
    }
    if paragraphs
        .iter()
        .flatten()
        .any(|span| !span.soft_break && span.text.contains('\n'))
    {
        let original = std::mem::take(paragraphs);
        for paragraph in original {
            let mut line = Vec::new();
            for span in paragraph {
                if span.soft_break {
                    line.push(span);
                    continue;
                }
                for (i, text) in span.text.split('\n').enumerate() {
                    if i > 0 {
                        paragraphs.push(std::mem::take(&mut line));
                    }
                    if !text.is_empty() {
                        line.push(RichSpan {
                            text: text.to_owned(),
                            ..span.clone()
                        });
                    }
                }
            }
            paragraphs.push(line);
        }
    }
}

fn apply_spans(
    spans: &mut Vec<RichSpan>,
    ancestors: &[AncestorRef<'_>],
    base: &ComputedStyle,
    set: TextOverrides,
    cx: StyleCtx<'_>,
) {
    spans.retain_mut(|span| {
        let path = std::mem::take(&mut span.source_path);
        visit_path(
            &path,
            PathCursor {
                ancestors,
                base,
                cx,
                overrides: set.clone(),
            },
            |_, style, _, applied, hidden| {
                if hidden {
                    return false;
                }
                if applied.color {
                    span.color = Some(style.color.to_css());
                }
                if applied.weight {
                    span.bold = Some(style.font_weight.is_bold());
                }
                if applied.italic {
                    span.italic = Some(style.italic);
                }
                if applied.decoration {
                    span.underline = Some(style.text_decoration == TextDecoration::Underline);
                    span.strikethrough = Some(style.text_decoration == TextDecoration::LineThrough);
                }
                if applied.family {
                    span.font_family = Some(style.font_family.clone());
                    span.font_theme = style.font_theme;
                    span.font_fallbacks.clone_from(&style.font_fallbacks);
                }
                if applied.size {
                    span.font_size = Some(style.font_size);
                }
                if span.display_math {
                    span.math_margin_top_pt = style.margin.top.max(0.0);
                    span.math_margin_bottom_pt = style.margin.bottom.max(0.0);
                }
                if applied.line_height || applied.size {
                    span.line_height_pt = Some(style.line_height_at(style.font_size));
                }
                if let Some(source) = span.source_text.take() {
                    match style.white_space {
                        Some(WhiteSpace::Pre | WhiteSpace::PreWrap) => {
                            span.text = if span.text.contains('\t') {
                                source
                            } else {
                                source.replace('\t', "    ")
                            };
                        }
                        Some(WhiteSpace::PreLine) => {
                            span.text = source
                                .split('\n')
                                .map(|line| {
                                    line.split_ascii_whitespace().collect::<Vec<_>>().join(" ")
                                })
                                .collect::<Vec<_>>()
                                .join("\n");
                        }
                        _ => {}
                    }
                }
                !span.text.is_empty() || (span.source_text.is_none() && applied.size)
            },
        )
    });
    // A native soft break takes the preceding run's size unless it declares its own.
    let mut previous = (None, None);
    for span in spans {
        if span.text == "\n" {
            span.font_size = span.font_size.or(previous.0);
            span.line_height_pt = span.line_height_pt.or(previous.1);
        } else if !span.text.is_empty() {
            previous = (span.font_size, span.line_height_pt);
        }
    }
}

pub(crate) fn insert_generated_text(
    site: NodeSite<'_>,
    base: &ComputedStyle,
    cx: StyleCtx<'_>,
    side: GeneratedSide,
    kind: &mut NodeKind,
    children: &mut Vec<StyledNode>,
) {
    if base.display == Display::None
        || !matches!(
            kind,
            NodeKind::Text { .. }
                | NodeKind::Row { .. }
                | NodeKind::Column { .. }
                | NodeKind::Grid { .. }
                | NodeKind::Stack { .. }
                | NodeKind::Box { .. }
        )
    {
        return;
    }
    let gen_cx = StyleCtx {
        generated: Some(side),
        ..cx
    };
    let mut style = ComputedStyle::inherit_from(base);
    gen_cx.cascade(site, &mut style, base, base.font_size, |_| {});
    let Some(content) = style
        .generated_content
        .take()
        .filter(|_| style.display != Display::None)
    else {
        return;
    };
    if cx.count {
        cx.counters
            .borrow_mut()
            .apply(&style.counter_reset, &style.counter_increment);
    }
    let Some(Some(text)) =
        generated_value(&content, site.node, |name| cx.counters.borrow().value(name))
    else {
        return;
    };
    let next_bytes = cx.generated_bytes.get().saturating_add(text.len());
    if next_bytes <= MAX_DECK_GENERATED_BYTES && !text.is_empty() {
        cx.generated_bytes.set(next_bytes);
        append_generated_content(kind, children, text, style, side == GeneratedSide::Before);
    }
}

fn append_generated_content(
    kind: &mut NodeKind,
    children: &mut Vec<StyledNode>,
    text: String,
    style: ComputedStyle,
    before: bool,
) {
    if let NodeKind::Text { paragraphs, .. } = kind {
        let span = RichSpan {
            text,
            color: Some(style.color.to_css()),
            font_family: Some(style.font_family),
            font_theme: style.font_theme,
            font_fallbacks: style.font_fallbacks,
            font_size: Some(style.font_size),
            bold: Some(style.font_weight.is_bold()),
            italic: Some(style.italic),
            underline: Some(style.text_decoration == TextDecoration::Underline),
            strikethrough: Some(style.text_decoration == TextDecoration::LineThrough),
            ..Default::default()
        };
        if before {
            if paragraphs.is_empty() {
                paragraphs.push(Vec::new());
            }
            paragraphs[0].insert(0, span);
        } else if let Some(last) = paragraphs.last_mut() {
            last.push(span);
        } else {
            paragraphs.push(vec![span]);
        }
    } else {
        let generated = StyledNode {
            node: Node::new(
                if before { "before" } else { "after" },
                NodeKind::Text {
                    paragraphs: vec![vec![RichSpan::plain(text)]],
                    text_style: None,
                    wrap: style.white_space.is_none_or(WhiteSpace::wraps),
                    autofit: false,
                },
            ),
            style,
            children: Vec::new(),
        };
        if before {
            children.insert(0, generated);
        } else {
            children.push(generated);
        }
    }
}

/// Resolve the supported pieces of CSS generated content in authored order.
pub(crate) fn generated_value(
    mut raw: &str,
    node: &Node,
    counter: impl Fn(&str) -> i32,
) -> Option<Option<String>> {
    const MAX_GENERATED_TEXT_BYTES: usize = 64 * 1024;
    if matches!(raw.trim(), "none" | "normal") {
        return Some(None);
    }
    let mut content = String::new();
    while !raw.trim_start().is_empty() {
        raw = raw.trim_start();
        if let Some(arguments) = raw.strip_prefix("counter(") {
            let stop = arguments.find(')')?;
            let (name, style) = arguments[..stop]
                .split_once(',')
                .unwrap_or((&arguments[..stop], "decimal"));
            let name = name.trim();
            if !crate::counters::counter_name(name) || !style.trim().eq_ignore_ascii_case("decimal")
            {
                return None;
            }
            let value = counter(name).to_string();
            if content.len().saturating_add(value.len()) > MAX_GENERATED_TEXT_BYTES {
                return None;
            }
            content.push_str(&value);
            raw = &arguments[stop + 1..];
        } else if let Some(arguments) = raw.strip_prefix("attr(") {
            let stop = arguments.find(')')?;
            let name = arguments[..stop].trim();
            if name.is_empty()
                || !name
                    .chars()
                    .all(|c| c.is_alphanumeric() || c == '-' || c == '_')
            {
                return None;
            }
            if let Some(value) = node.attrs.get(&name.to_ascii_lowercase()) {
                if content.len().saturating_add(value.len()) > MAX_GENERATED_TEXT_BYTES {
                    return None;
                }
                content.push_str(value);
            }
            raw = &arguments[stop + 1..];
        } else {
            let mut chars = raw.char_indices().peekable();
            let (_, quote) = chars.next()?;
            if !matches!(quote, '\'' | '"') {
                return None;
            }
            let mut found = false;
            while let Some((index, ch)) = chars.next() {
                if ch == quote {
                    raw = &raw[index + 1..];
                    found = true;
                    break;
                }
                if content.len() >= MAX_GENERATED_TEXT_BYTES {
                    return None;
                }
                if ch == '\\' {
                    let (_, escape) = chars.next()?;
                    if let Some(mut code) = escape.to_digit(16) {
                        for _ in 1..6 {
                            let Some(digit) = chars.peek().and_then(|(_, ch)| ch.to_digit(16))
                            else {
                                break;
                            };
                            chars.next();
                            code = code * 16 + digit;
                        }
                        if let Some((_, whitespace @ (' ' | '\t' | '\n' | '\r' | '\x0c'))) =
                            chars.peek().copied()
                        {
                            chars.next();
                            if whitespace == '\r' && chars.peek().is_some_and(|(_, ch)| *ch == '\n')
                            {
                                chars.next();
                            }
                        }
                        content.push(
                            char::from_u32(code)
                                .filter(|&ch| ch != '\0')
                                .unwrap_or('\u{fffd}'),
                        );
                    } else if escape == '\r' {
                        if chars.peek().is_some_and(|(_, ch)| *ch == '\n') {
                            chars.next();
                        }
                    } else if !matches!(escape, '\n' | '\x0c') {
                        content.push(escape);
                    }
                } else if matches!(ch, '\r' | '\n' | '\x0c') {
                    return None;
                } else {
                    content.push(ch);
                }
                if content.len() > MAX_GENERATED_TEXT_BYTES {
                    return None;
                }
            }
            if !found {
                return None;
            }
        }
    }
    Some(Some(content))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generated_content_decodes_css_string_escapes() {
        let node = Node::new("p", NodeKind::Spacer);
        let value = generated_value(r#"counter(step) "\2002 A\000042\!\0\D800""#, &node, |_| 3);
        assert_eq!(value, Some(Some("3\u{2002}AB!\u{fffd}\u{fffd}".into())));
        assert_eq!(
            generated_value("\"a\\\r\nb\"", &node, |_| 0),
            Some(Some("ab".into()))
        );
    }
}
