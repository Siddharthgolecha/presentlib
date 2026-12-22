//! `<deck bind="auto">`: bind a slide's title, subtitle and content to its template layout's
//! placeholders when the slide does not bind them itself, and find the region where content
//! left unbound flows.
//!
//! The pass runs on the parsed tree, before styling, so placeholder text styles and footer
//! fill see the final bindings. Explicit bindings are reserved first. An element marked
//! `placeholder="none"` is never bound.

use presentlib_ir::{Node, NodeKind, TemplatePlaceholder, TemplateSlideLayout};

/// The outcome of automatic binding on one slide.
pub(crate) struct AutoBinding {
    /// The slide root with the new bindings, when any were made.
    pub(crate) root: Option<Node>,
    /// Advisory notes on content that could not be bound unambiguously.
    pub(crate) notes: Vec<String>,
}

/// Attribute set on a node bound automatically, so `inspect --layout` can tell the two apart.
pub(crate) const AUTO_BOUND_ATTR: &str = "data-presentlib-bind";

const FOOTER_TYPES: [&str; 4] = ["ftr", "sldNum", "dt", "hdr"];

pub(crate) fn auto_bind(root: &Node, layout: &TemplateSlideLayout) -> AutoBinding {
    let mut root = root.clone();
    let mut notes = Vec::new();
    let reserved = crate::deck::bound_placeholders(&root, layout);
    let mut free: Vec<&TemplatePlaceholder> = layout
        .placeholders
        .iter()
        .filter(|ph| !FOOTER_TYPES.contains(&ph.ph_type.as_deref().unwrap_or("")))
        .filter(|ph| !reserved.iter().any(|r| r.same_slot(ph)))
        .collect();
    free.sort_by_key(|ph| slot_order(ph));
    let Some(children) = root.children_mut() else {
        return AutoBinding { root: None, notes };
    };
    let mut changed = false;
    let mut bind = |node: &mut Node, ph: &TemplatePlaceholder| {
        node.placeholder = Some(ph.binding_spec());
        node.attrs
            .insert(AUTO_BOUND_ATTR.to_owned(), "auto".to_owned());
        changed = true;
    };

    // 1. The first top-level heading takes the title.
    let title_slot = take(&mut free, |ph| {
        matches!(ph.ph_type.as_deref(), Some("title" | "ctrTitle"))
    });
    let mut title_at = None;
    if let Some(slot) = title_slot {
        if let Some(i) = children.iter().position(|n| candidate(n) && is_heading(n)) {
            bind(&mut children[i], slot);
            title_at = Some(i);
        } else {
            free.push(slot);
        }
    }
    // 2. On a title layout, the paragraph after the title takes the subtitle.
    if let Some(i) = title_at
        && let Some(slot) = take(&mut free, |ph| ph.ph_type.as_deref() == Some("subTitle"))
    {
        match children.get_mut(i + 1) {
            Some(next) if candidate(next) && matches!(next.kind, NodeKind::Text { .. }) => {
                bind(next, slot);
            }
            _ => free.push(slot),
        }
    }
    // 3. Charts, tables, pictures and media take slots of their type.
    for node in children.iter_mut() {
        if !candidate(node) || !is_typed_content(&node.kind) {
            continue;
        }
        let slot = take(&mut free, |ph| {
            ph.ph_type.is_some() && ph.accepts(&node.kind)
        })
        .or_else(|| take(&mut free, is_generic));
        if let Some(slot) = slot {
            bind(node, slot);
        }
    }
    // 4. Text content takes the generic slots in idx order, only when every element has
    //    exactly one slot.
    for node in children.iter_mut() {
        if candidate(node)
            && let Some(flat) = flattened(node)
        {
            *node = flat;
        }
    }
    let content: Vec<usize> = children
        .iter()
        .enumerate()
        .filter(|(_, n)| {
            candidate(n) && matches!(n.kind, NodeKind::Text { .. } | NodeKind::Bullets { .. })
        })
        .map(|(i, _)| i)
        .collect();
    let generic: Vec<&TemplatePlaceholder> =
        free.iter().copied().filter(|ph| is_generic(ph)).collect();
    if !content.is_empty() && !generic.is_empty() {
        if content.len() == generic.len() {
            for (i, slot) in content.iter().zip(&generic) {
                bind(&mut children[*i], slot);
            }
        } else {
            notes.push(format!(
                "bind=\"auto\" left {} text element{} unbound: the layout has {} free content \
                 slot{}. Bind them with placeholder=\"idx:N\", or mark extras placeholder=\"none\"",
                content.len(),
                plural(content.len()),
                generic.len(),
                plural(generic.len()),
            ));
        }
    }
    AutoBinding {
        root: changed.then_some(root),
        notes,
    }
}

/// Where content that binds no placeholder flows on `layout`, in points: the union of its
/// unoccupied content slots when they touch, else the first one in reading order; with no
/// content slot, the area between the title and the footers inside 5% margins.
pub(crate) fn flow_region(
    root: &Node,
    layout: &TemplateSlideLayout,
    slide: (f32, f32),
) -> Option<[f32; 4]> {
    if !has_flow_content(root) {
        return None;
    }
    let bound = crate::deck::bound_placeholders(root, layout);
    let mut open: Vec<&TemplatePlaceholder> = layout
        .placeholders
        .iter()
        .filter(|ph| is_content_slot(ph) && !bound.iter().any(|b| b.same_slot(ph)))
        .collect();
    open.sort_by(|a, b| a.y_pt.total_cmp(&b.y_pt).then(a.x_pt.total_cmp(&b.x_pt)));
    if let Some(first) = open.first() {
        let union = open
            .iter()
            .fold(rect(first), |acc, ph| union_of(acc, rect(ph)));
        let area: f32 = open.iter().map(|ph| ph.width_pt * ph.height_pt).sum();
        // Touching slots cover most of their union; separated ones leave a gutter or a gap.
        let covered = area / (union[2] * union[3]).max(1.0);
        return Some(if covered >= 0.9 { union } else { rect(first) });
    }
    let (width, height) = slide;
    let margin_x = width * 0.05;
    let top = layout
        .placeholders
        .iter()
        .filter(|ph| {
            matches!(
                ph.ph_type.as_deref(),
                Some("title" | "ctrTitle" | "subTitle")
            )
        })
        .map(|ph| ph.y_pt + ph.height_pt)
        .fold(height * 0.05, f32::max)
        + height * 0.02;
    let bottom = layout
        .placeholders
        .iter()
        .filter(|ph| FOOTER_TYPES.contains(&ph.ph_type.as_deref().unwrap_or("")))
        .map(|ph| ph.y_pt)
        .fold(height * 0.95, f32::min)
        - height * 0.02;
    (bottom > top).then_some([margin_x, top, width - 2.0 * margin_x, bottom - top])
}

fn rect(ph: &TemplatePlaceholder) -> [f32; 4] {
    [ph.x_pt, ph.y_pt, ph.width_pt, ph.height_pt]
}

fn union_of(a: [f32; 4], b: [f32; 4]) -> [f32; 4] {
    let x = a[0].min(b[0]);
    let y = a[1].min(b[1]);
    let right = (a[0] + a[2]).max(b[0] + b[2]);
    let bottom = (a[1] + a[3]).max(b[1] + b[3]);
    [x, y, right - x, bottom - y]
}

fn has_flow_content(root: &Node) -> bool {
    root.children()
        .iter()
        .any(|n| n.placeholder.is_none() && !is_positioned(n) && !n.hidden)
}

/// A slot content flows into: not a title, subtitle or footer.
fn is_content_slot(ph: &TemplatePlaceholder) -> bool {
    !matches!(
        ph.ph_type.as_deref(),
        Some("title" | "ctrTitle" | "subTitle")
    ) && !FOOTER_TYPES.contains(&ph.ph_type.as_deref().unwrap_or(""))
}

/// A slot that takes any content: untyped (an `idx` content slot), `body` or `obj`.
fn is_generic(ph: &TemplatePlaceholder) -> bool {
    matches!(ph.ph_type.as_deref(), None | Some("body" | "obj"))
}

/// Reading order of slots: by idx, then position.
fn slot_order(ph: &TemplatePlaceholder) -> (u32, i32, i32) {
    let idx = ph
        .ph_idx
        .as_deref()
        .and_then(|i| i.parse().ok())
        .unwrap_or(0);
    (idx, ph.y_pt as i32, ph.x_pt as i32)
}

fn take<'a>(
    free: &mut Vec<&'a TemplatePlaceholder>,
    accept: impl Fn(&TemplatePlaceholder) -> bool,
) -> Option<&'a TemplatePlaceholder> {
    let at = free.iter().position(|ph| accept(ph))?;
    Some(free.remove(at))
}

/// An element automatic binding may bind: unbound, not opted out, in flow.
fn candidate(node: &Node) -> bool {
    node.placeholder.is_none()
        && node.attrs.get("placeholder").is_none_or(|v| v != "none")
        && !is_positioned(node)
        && !node.hidden
}

/// Whether the element places itself (an inline or attribute position), so it is not flow.
fn is_positioned(node: &Node) -> bool {
    ["x", "y", "left", "top", "position"]
        .iter()
        .any(|a| node.attrs.contains_key(*a))
        || node
            .inline_style
            .iter()
            .any(|d| matches!(d.name.as_str(), "position" | "left" | "top" | "inset"))
}

fn is_heading(node: &Node) -> bool {
    matches!(node.kind, NodeKind::Text { .. })
        && matches!(node.tag.as_str(), "h1" | "h2" | "h3" | "h4" | "h5" | "h6")
}

fn is_typed_content(kind: &NodeKind) -> bool {
    matches!(
        kind,
        NodeKind::Chart(_)
            | NodeKind::Table { .. }
            | NodeKind::Image { .. }
            | NodeKind::Media { .. }
    )
}

/// An unstyled vertical container of plain paragraphs, as one text element with all their
/// paragraphs, so it can fill one placeholder. A container with a fill, border, padding, size,
/// class or row direction stays a free shape, and so does one holding anything but plain text.
fn flattened(node: &Node) -> Option<Node> {
    if !matches!(
        node.kind,
        NodeKind::Box { .. } | NodeKind::Column { .. } | NodeKind::Stack { .. }
    ) || !node.classes.is_empty()
        || !node.inline_style.is_empty()
        || node
            .attrs
            .keys()
            .any(|k| k != "gap" && !k.starts_with("data-"))
    {
        return None;
    }
    let mut paragraphs = Vec::new();
    for child in node.children() {
        let NodeKind::Text {
            paragraphs: own, ..
        } = &child.kind
        else {
            return None;
        };
        if !child.classes.is_empty()
            || !child.inline_style.is_empty()
            || child.placeholder.is_some()
            || !child.attrs.is_empty()
        {
            return None;
        }
        paragraphs.extend(own.iter().cloned());
    }
    if paragraphs.is_empty() {
        return None;
    }
    let mut flat = Node::new(
        "p",
        NodeKind::Text {
            paragraphs,
            text_style: None,
            wrap: true,
            autofit: false,
        },
    );
    flat.id.clone_from(&node.id);
    flat.span = node.span;
    flat.source_file.clone_from(&node.source_file);
    flat.lang.clone_from(&node.lang);
    flat.dir = node.dir;
    Some(flat)
}

fn plural(n: usize) -> &'static str {
    if n == 1 { "" } else { "s" }
}
