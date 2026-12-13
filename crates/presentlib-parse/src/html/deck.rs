use std::path::Path;

use presentlib_ir::{
    Deck, Direction, Node, NodeKind, NoteBlock, RawElement as Element, RawNode as DomNode,
    RichSpan, Slide, SlideLayoutDef, SlideSection, Stylesheet, Transition, TransitionKind,
};

use crate::ParseError;
use crate::css::parse_stylesheet_at;

use super::inline::{collect_plain_text, collect_raw_text, extract_rich_paragraphs};
use super::lower::{build_ir_node, lower_children, lower_node, parse_grid_columns};

pub(super) fn find_element_recursive<'a>(nodes: &'a [DomNode], tag: &str) -> Option<&'a Element> {
    for node in nodes {
        if let DomNode::Element(el) = node {
            if el.tag == tag {
                return Some(el);
            }
            if let Some(found) = find_element_recursive(&el.children, tag) {
                return Some(found);
            }
        }
    }
    None
}

pub(super) fn collect_deck_items(
    nodes: &[DomNode],
    base_dir: Option<&Path>,
    deck: &mut Deck,
    deck_header: &mut Vec<Node>,
    deck_footer: &mut Vec<Node>,
) -> Result<(), ParseError> {
    for node in nodes {
        if let DomNode::Element(el) = node {
            collect_deck_element(el, base_dir, deck, deck_header, deck_footer)?;
        }
    }
    Ok(())
}

fn collect_deck_element(
    el: &Element,
    base_dir: Option<&Path>,
    deck: &mut Deck,
    deck_header: &mut Vec<Node>,
    deck_footer: &mut Vec<Node>,
) -> Result<(), ParseError> {
    match el.tag.as_str() {
        "html" | "head" | "body" => {
            collect_deck_items(&el.children, base_dir, deck, deck_header, deck_footer)?;
        }
        "title" => collect_deck_title(el, deck),
        "style" => {
            let raw = collect_raw_text(&el.children);
            deck.stylesheets
                .push(parse_stylesheet_at(&raw, None, el.span.line));
        }
        "link" => {
            if let Some(sheet) = load_linked_stylesheet(el, base_dir)? {
                deck.stylesheets.push(sheet);
            }
        }
        "header" => {
            deck_header.extend(lower_children(&el.children)?);
        }
        "footer" => {
            deck_footer.extend(lower_children(&el.children)?);
        }
        "layout" => {
            if let Some(layout) = lower_layout_def(el)? {
                deck.layouts.push(layout);
            }
        }
        "section" => {
            collect_section(el, base_dir, deck, deck_header, deck_footer)?;
        }
        "slide" => {
            deck.slides.push(lower_slide(
                el,
                deck_header,
                deck_footer,
                deck.default_transition,
            )?);
        }
        _ => {}
    }
    Ok(())
}

fn collect_deck_title(el: &Element, deck: &mut Deck) {
    if deck.title.is_none() {
        let t = collect_plain_text(&el.children).trim().to_string();
        if !t.is_empty() {
            deck.title = Some(t);
        }
    }
}

fn collect_section(
    el: &Element,
    base_dir: Option<&Path>,
    deck: &mut Deck,
    deck_header: &mut Vec<Node>,
    deck_footer: &mut Vec<Node>,
) -> Result<(), ParseError> {
    let sec_name = el
        .attrs
        .get("name")
        .or_else(|| el.attrs.get("title"))
        .cloned()
        .unwrap_or_else(|| format!("Section {}", deck.sections.len() + 1));
    let start_slide = deck.slides.len();
    collect_deck_items(&el.children, base_dir, deck, deck_header, deck_footer)?;
    let slide_count = deck.slides.len().saturating_sub(start_slide);
    if slide_count > 0 {
        deck.sections.push(SlideSection {
            name: sec_name,
            start_slide,
            slide_count,
        });
    }
    Ok(())
}

/// Read and parse the stylesheet a `<link>` points at; `None` for non-stylesheet links.
fn load_linked_stylesheet(
    el: &Element,
    base_dir: Option<&Path>,
) -> Result<Option<Stylesheet>, ParseError> {
    let rel = el
        .attrs
        .get("rel")
        .map(|s| s.to_ascii_lowercase())
        .unwrap_or_default();
    if !(rel.is_empty() || rel == "stylesheet") {
        return Ok(None);
    }
    let Some(href) = el.attrs.get("href") else {
        return Ok(None);
    };
    let (css_path, bytes) = presentlib_ir::security::read_asset(base_dir, Path::new(href))
        .map_err(|source| ParseError::Io {
            path: href.to_string(),
            source,
        })?;
    let content =
        presentlib_ir::security::asset_text(&css_path, bytes).map_err(|source| ParseError::Io {
            path: css_path.display().to_string(),
            source,
        })?;
    Ok(Some(parse_stylesheet_at(&content, Some(&css_path), 1)))
}

/// Lower a named `<layout>`; unnamed layouts yield `None`.
///
/// The root is tagged `layout` (so `slide { }` rules do not match it) and `<slot />` is kept as a
/// box tagged `slot`, which grows to fill free space unless the author sized it.
fn lower_layout_def(el: &Element) -> Result<Option<SlideLayoutDef>, ParseError> {
    let Some(name) = el
        .attrs
        .get("name")
        .cloned()
        .filter(|s| !s.trim().is_empty())
    else {
        return Ok(None);
    };
    let mut children = Vec::new();
    for child in &el.children {
        if let Some(mut node) = lower_node(child)? {
            apply_slot_defaults(&mut node);
            children.push(node);
        }
    }
    let mut root = build_ir_node(el, "layout", NodeKind::Column { children });
    root.id = None;
    Ok(Some(SlideLayoutDef { name, root }))
}

/// Give every `<slot>` under `node` (including `node`) `flex="1"` unless the author set a flex,
/// width, or height (attribute or inline style).
fn apply_slot_defaults(node: &mut Node) {
    if node.tag == "slot" {
        const SIZING: [&str; 3] = ["flex", "width", "height"];
        let sized = SIZING.iter().any(|k| node.attrs.contains_key(*k))
            || node
                .inline_style
                .iter()
                .any(|d| SIZING.contains(&d.name.as_str()) || d.name == "flex-grow");
        if !sized {
            node.attrs.insert("flex".to_string(), "1".to_string());
        }
    }
    if let Some(children) = node.children_mut() {
        for child in children {
            apply_slot_defaults(child);
        }
    }
}

pub(super) fn parse_transition_attr(el: &Element) -> Option<Transition> {
    el.attrs.get("transition").and_then(|t| {
        let kind = match t.trim().to_ascii_lowercase().as_str() {
            "fade" => TransitionKind::Fade,
            "push" => TransitionKind::Push,
            "wipe" => TransitionKind::Wipe,
            "cut" => TransitionKind::Cut,
            "zoom" => TransitionKind::Zoom,
            "morph" => TransitionKind::Morph,
            "split" => TransitionKind::Split,
            "reveal" => TransitionKind::Reveal,
            "cover" => TransitionKind::Cover,
            _ => return None,
        };
        let duration_ms = el
            .attrs
            .get("transition-duration")
            .and_then(|d| d.trim_end_matches("ms").parse::<u32>().ok())
            .unwrap_or(500);
        let direction = el
            .attrs
            .get("transition-dir")
            .or_else(|| el.attrs.get("transition-direction"))
            .and_then(|d| match d.trim().to_ascii_lowercase().as_str() {
                "left" | "l" => Some(Direction::Left),
                "right" | "r" => Some(Direction::Right),
                "up" | "top" | "u" => Some(Direction::Up),
                "down" | "bottom" | "d" => Some(Direction::Down),
                _ => None,
            });
        Some(Transition {
            kind,
            duration_ms,
            direction,
        })
    })
}

pub(super) fn lower_slide(
    el: &Element,
    deck_header: &[Node],
    deck_footer: &[Node],
    default_transition: Option<Transition>,
) -> Result<Slide, ParseError> {
    if el.attrs.contains_key("pptx") {
        return lower_reused_slide(el);
    }
    let name = el.attrs.get("name").cloned();
    let (notes, rich_notes) = resolve_slide_notes(el);
    let children = lower_slide_children(el, deck_header, deck_footer)?;
    let (slide_layout, kind) = resolve_slide_layout_and_kind(el, children);
    let transition = resolve_slide_transition(el, default_transition);
    let root = build_ir_node(el, "slide", kind);

    Ok(Slide {
        name,
        notes,
        rich_notes,
        transition,
        layout: slide_layout,
        root,
    })
}

fn resolve_slide_notes(el: &Element) -> (Option<String>, Option<Vec<NoteBlock>>) {
    let mut notes = el.attrs.get("notes").cloned();
    let mut rich_notes = notes.as_deref().map(|n| {
        vec![NoteBlock::Paragraph(vec![RichSpan {
            text: n.to_string(),
            ..Default::default()
        }])]
    });

    for child in &el.children {
        if let DomNode::Element(c) = child
            && c.tag == "notes"
        {
            let blocks = parse_rich_notes(&c.children);
            let plain = collect_plain_text(&c.children).trim().to_string();
            notes = if plain.is_empty() { None } else { Some(plain) };
            rich_notes = if blocks.is_empty() {
                None
            } else {
                Some(blocks)
            };
        }
    }

    (notes, rich_notes)
}

fn lower_slide_children(
    el: &Element,
    deck_header: &[Node],
    deck_footer: &[Node],
) -> Result<Vec<Node>, ParseError> {
    let no_master = el.attrs.contains_key("no-master");
    let no_header = no_master || el.attrs.contains_key("no-header");
    let no_footer = no_master || el.attrs.contains_key("no-footer");
    let mut children = Vec::new();

    if !no_header && !deck_header.is_empty() {
        children.extend(deck_header.iter().cloned());
    }

    for child in &el.children {
        if let DomNode::Element(c) = child
            && c.tag == "notes"
        {
            continue;
        }
        if let Some(node) = lower_node(child)? {
            children.push(node);
        }
    }

    if !no_footer && !deck_footer.is_empty() {
        children.extend(deck_footer.iter().cloned());
    }

    Ok(children)
}

fn resolve_slide_layout_and_kind(el: &Element, children: Vec<Node>) -> (Option<String>, NodeKind) {
    let raw_layout = el.attrs.get("layout").map(|s| s.trim().to_string());
    let (container_mode, slide_layout) = match raw_layout.as_deref() {
        Some(l)
            if matches!(
                l.to_ascii_lowercase().as_str(),
                "row" | "grid" | "stack" | "column"
            ) =>
        {
            (l.to_ascii_lowercase(), None)
        }
        Some(l) if !l.is_empty() => ("column".to_string(), Some(l.to_string())),
        _ => ("column".to_string(), None),
    };

    let kind = match container_mode.as_str() {
        "row" => NodeKind::Row { children },
        "grid" => NodeKind::Grid {
            columns: parse_grid_columns(el.attrs.get("columns").map(|s| s.as_str())),
            children,
        },
        "stack" => NodeKind::Stack { children },
        _ => NodeKind::Column { children },
    };

    (slide_layout, kind)
}

fn resolve_slide_transition(
    el: &Element,
    default_transition: Option<Transition>,
) -> Option<Transition> {
    match el
        .attrs
        .get("transition")
        .map(|s| s.trim().to_ascii_lowercase())
    {
        Some(ref t) if t == "none" => None,
        Some(_) => parse_transition_attr(el),
        None => default_transition,
    }
}

fn lower_reused_slide(el: &Element) -> Result<Slide, ParseError> {
    let error = |message: &str| ParseError::Html {
        line: el.span.line,
        col: el.span.col,
        message: message.to_string(),
    };
    let path = Path::new(&el.attrs["pptx"]);
    if !path
        .extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| ext.eq_ignore_ascii_case("pptx"))
    {
        return Err(error("pptx must be a local .pptx file"));
    }
    if !el
        .attrs
        .get("slide-number")
        .and_then(|value| value.parse::<usize>().ok())
        .is_some_and(|value| value > 0)
    {
        return Err(error(
            "slide-number must be a positive integer on a reused slide",
        ));
    }
    if el
        .children
        .iter()
        .any(|node| !matches!(node, DomNode::Text(text) if text.trim().is_empty()))
    {
        return Err(error("a reused slide must be empty"));
    }
    Ok(Slide {
        name: el.attrs.get("name").cloned(),
        notes: None,
        rich_notes: None,
        transition: None,
        layout: None,
        root: build_ir_node(
            el,
            "slide",
            NodeKind::Column {
                children: Vec::new(),
            },
        ),
    })
}

fn parse_rich_notes(nodes: &[DomNode]) -> Vec<NoteBlock> {
    let mut blocks = Vec::new();
    let mut inline_buf: Vec<DomNode> = Vec::new();

    for node in nodes {
        match node {
            DomNode::Element(el) if matches!(el.tag.as_str(), "p" | "div" | "h1" | "h2" | "h3") => {
                flush_inline_notes(&mut inline_buf, &mut blocks);
                for para in extract_rich_paragraphs(&el.children) {
                    if !para.is_empty() {
                        blocks.push(NoteBlock::Paragraph(para));
                    }
                }
            }
            DomNode::Element(el) if matches!(el.tag.as_str(), "ul" | "ol" | "bullets") => {
                flush_inline_notes(&mut inline_buf, &mut blocks);
                if let Some(list_block) = parse_note_list_element(el) {
                    blocks.push(list_block);
                }
            }
            other => inline_buf.push(other.clone()),
        }
    }
    flush_inline_notes(&mut inline_buf, &mut blocks);
    blocks
}

fn flush_inline_notes(buf: &mut Vec<DomNode>, out: &mut Vec<NoteBlock>) {
    if buf.is_empty() {
        return;
    }
    for para in extract_rich_paragraphs(buf) {
        if !para.is_empty() {
            out.push(NoteBlock::Paragraph(para));
        }
    }
    buf.clear();
}

fn parse_note_list_element(el: &Element) -> Option<NoteBlock> {
    let ordered = el.tag == "ol";
    let mut items = Vec::new();
    for child in &el.children {
        if let DomNode::Element(li) = child
            && li.tag == "li"
        {
            for para in extract_rich_paragraphs(&li.children) {
                if !para.is_empty() {
                    items.push(para);
                }
            }
        }
    }
    if items.is_empty() {
        None
    } else {
        Some(NoteBlock::List { ordered, items })
    }
}
