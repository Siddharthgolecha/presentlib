use std::path::Path;

use presentlib_ir::{
    Deck, Direction, Node, NodeKind, RawElement as Element, RawNode as DomNode, Slide,
    SlideLayoutDef, Transition, TransitionKind,
};

use crate::ParseError;
use crate::css::parse_stylesheet;

use super::inline::{collect_plain_text, collect_raw_text};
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
        let DomNode::Element(el) = node else {
            continue;
        };
        match el.tag.as_str() {
            "html" | "head" | "body" => {
                collect_deck_items(&el.children, base_dir, deck, deck_header, deck_footer)?;
            }
            "title" => {
                if deck.title.is_none() {
                    let t = collect_plain_text(&el.children).trim().to_string();
                    if !t.is_empty() {
                        deck.title = Some(t);
                    }
                }
            }
            "style" => {
                let raw = collect_raw_text(&el.children);
                deck.stylesheets.push(parse_stylesheet(&raw));
            }
            "link" => {
                let rel = el
                    .attrs
                    .get("rel")
                    .map(|s| s.to_ascii_lowercase())
                    .unwrap_or_default();
                if (rel.is_empty() || rel == "stylesheet")
                    && let Some(href) = el.attrs.get("href")
                {
                    let css_path = match base_dir {
                        Some(dir) => dir.join(href),
                        None => Path::new(href).to_path_buf(),
                    };
                    let content =
                        std::fs::read_to_string(&css_path).map_err(|source| ParseError::Io {
                            path: css_path.display().to_string(),
                            source,
                        })?;
                    deck.stylesheets.push(parse_stylesheet(&content));
                }
            }
            "header" => {
                deck_header.extend(lower_children(&el.children)?);
            }
            "footer" => {
                deck_footer.extend(lower_children(&el.children)?);
            }
            "layout" => {
                if let Some(name) = el
                    .attrs
                    .get("name")
                    .cloned()
                    .filter(|s| !s.trim().is_empty())
                {
                    let mut children = Vec::new();
                    for child in &el.children {
                        if let DomNode::Element(c) = child
                            && c.tag == "slot"
                        {
                            continue;
                        }
                        if let Some(node) = lower_node(child)? {
                            children.push(node);
                        }
                    }
                    let mut root = build_ir_node(el, "slide", NodeKind::Column { children });
                    root.id = None;
                    deck.layouts.push(SlideLayoutDef { name, root });
                }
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
    }
    Ok(())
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
    let name = el.attrs.get("name").cloned();
    let mut notes = el.attrs.get("notes").cloned();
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
            notes = Some(collect_plain_text(&c.children).trim().to_string());
            continue;
        }
        if let Some(node) = lower_node(child)? {
            children.push(node);
        }
    }

    if !no_footer && !deck_footer.is_empty() {
        children.extend(deck_footer.iter().cloned());
    }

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

    let transition = match el
        .attrs
        .get("transition")
        .map(|s| s.trim().to_ascii_lowercase())
    {
        Some(ref t) if t == "none" => None,
        Some(_) => parse_transition_attr(el),
        None => default_transition,
    };

    let root = build_ir_node(el, "slide", kind);
    Ok(Slide {
        name,
        notes,
        transition,
        layout: slide_layout,
        root,
    })
}
