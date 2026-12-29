//! SmartArt integration for the cascade: per-item styling and CSS-driven lowering of containers.

use presentlib_ir::{
    BulletItem, Color, Node, NodeKind, RichSpan, SmartArtColorScheme, SmartArtDirection,
    SmartArtItem, SmartArtKind, SmartArtQuickStyle, SmartArtRole, SmartArtSpec,
};

use crate::cascade::StyleCtx;
use crate::selectors::{AncestorRef, NodeSite, SiblingPos};
use crate::{Background, ComputedStyle, StyledNode};

/// Apply CSS-provided quick style / colour scheme defaults and style every item of an
/// explicit SmartArt `spec`.
pub(crate) fn style_explicit_smartart(
    spec: &mut SmartArtSpec,
    style: &ComputedStyle,
    ancestors: &[AncestorRef<'_>],
    cx: StyleCtx<'_>,
) {
    if spec.quick_style == SmartArtQuickStyle::Flat
        && let Some(ref s) = style.smartart_style
        && let Some(qs) = SmartArtQuickStyle::parse(s)
    {
        spec.quick_style = qs;
    }
    if spec.color_scheme == SmartArtColorScheme::Colorful
        && let Some(ref c) = style.smartart_colors
        && let Some(cs) = SmartArtColorScheme::parse(c)
    {
        spec.color_scheme = cs;
    }
    style_smartart_items(&mut spec.items, ancestors, style, cx);
}

fn style_smartart_items(
    items: &mut [SmartArtItem],
    ancestors: &[AncestorRef<'_>],
    parent_style: &ComputedStyle,
    cx: StyleCtx<'_>,
) {
    let siblings: Vec<Node> = items
        .iter()
        .map(|item| {
            let mut node = Node::new(
                if item.tag.is_empty() {
                    "item"
                } else {
                    &item.tag
                },
                NodeKind::Spacer,
            );
            node.classes = item.classes.clone();
            node.inline_style = item.inline_style.clone();
            node.attrs = item.attrs.clone();
            node.id = item.attrs.get("id").cloned();
            node
        })
        .collect();
    for (idx, (item, synth)) in items.iter_mut().zip(&siblings).enumerate() {
        let pos = SiblingPos {
            index: idx,
            siblings: &siblings,
        };
        let mut item_style = ComputedStyle::inherit_from(parent_style);
        let mut explicit_text_color = item.attrs.contains_key("color");
        let scoped = cx.cascade(
            NodeSite {
                node: synth,
                ancestors,
                pos,
            },
            &mut item_style,
            parent_style,
            parent_style.font_size,
            |name| {
                if name.eq_ignore_ascii_case("color") {
                    explicit_text_color = true;
                }
            },
        );

        copy_style_to_item(item, &item_style, explicit_text_color);

        if !item.children.is_empty() {
            let mut child_anc = ancestors.to_vec();
            child_anc.push(AncestorRef { node: synth, pos });
            let cx = StyleCtx {
                vars: scoped.as_ref().unwrap_or(cx.vars),
                ..cx
            };
            style_smartart_items(&mut item.children, &child_anc, &item_style, cx);
        }
    }
}

/// The flat fill colour for a background: the solid colour, or a gradient's first stop.
fn background_fill(background: Option<&Background>) -> Option<Color> {
    match background? {
        Background::Solid(c) => Some(*c),
        Background::Gradient(g) => g.stops.first().map(|s| s.color),
    }
}

/// Copy resolved fill, text colour and border style onto a SmartArt item.
fn copy_style_to_item(
    item: &mut SmartArtItem,
    item_style: &ComputedStyle,
    explicit_text_color: bool,
) {
    if let Some(fill) = background_fill(item_style.background.as_ref()) {
        item.fill = Some(fill);
    }
    if explicit_text_color {
        item.text_color = Some(item_style.color);
    }
    if let Some(bc) = item_style.border_color {
        item.border_color = Some(bc);
    }
    if item_style.border_width > 0.0 {
        item.border_width = Some(item_style.border_width);
    }
    if item_style.border_radius > 0.0 {
        item.border_radius = Some(item_style.border_radius);
    }
}

/// If CSS requests `smartart: <kind>` for a container or bullet list, build the SmartArt node kind
/// from its content. Returns `None` when no SmartArt applies (or there are no items).
pub(crate) fn lower_css_smartart(
    node: &Node,
    style: &ComputedStyle,
    styled_children: &[StyledNode],
) -> Option<NodeKind> {
    let kind = SmartArtKind::parse(style.smartart.as_ref()?)?;
    let items = match &node.kind {
        NodeKind::Bullets { items, .. } => bullets_to_smartart_items(items),
        NodeKind::Row { .. }
        | NodeKind::Column { .. }
        | NodeKind::Grid { .. }
        | NodeKind::Box { .. }
        | NodeKind::Stack { .. } => styled_children
            .iter()
            .filter_map(styled_node_to_smartart_item)
            .collect(),
        _ => Vec::new(),
    };
    if items.is_empty() {
        return None;
    }

    let attrs = &node.attrs;
    let direction = attrs
        .get("direction")
        .or_else(|| attrs.get("dir"))
        .map(|s| SmartArtDirection::parse(s))
        .unwrap_or_default();
    let quick_style = attrs
        .get("quick-style")
        .or_else(|| attrs.get("preset"))
        .or(style.smartart_style.as_ref())
        .and_then(|s| SmartArtQuickStyle::parse(s))
        .unwrap_or_default();
    let color_scheme = attrs
        .get("color-scheme")
        .or_else(|| attrs.get("scheme"))
        .or(style.smartart_colors.as_ref())
        .and_then(|s| SmartArtColorScheme::parse(s))
        .unwrap_or_default();
    let colors = attrs
        .get("colors")
        .map(|s| {
            s.split(',')
                .map(|t| t.trim().to_string())
                .filter(|t| !t.is_empty())
                .collect()
        })
        .unwrap_or_default();
    let gap_pt = if style.column_gap > 0.0 {
        Some(style.column_gap)
    } else if style.row_gap > 0.0 {
        Some(style.row_gap)
    } else {
        None
    };
    Some(NodeKind::SmartArt(SmartArtSpec {
        kind,
        direction,
        quick_style,
        color_scheme,
        colors,
        gap_pt,
        x_axis: attrs
            .get("x-axis")
            .or_else(|| attrs.get("top-label"))
            .cloned(),
        y_axis: attrs
            .get("y-axis")
            .or_else(|| attrs.get("left-label"))
            .cloned(),
        x_axis_labels: attrs
            .get("x-axis-labels")
            .and_then(|value| presentlib_ir::smartart::matrix_axis_labels(value)),
        y_axis_labels: attrs
            .get("y-axis-labels")
            .and_then(|value| presentlib_ir::smartart::matrix_axis_labels(value)),
        items,
    }))
}

fn bullets_to_smartart_items(items: &[BulletItem]) -> Vec<SmartArtItem> {
    items
        .iter()
        .map(|b| SmartArtItem {
            title: b.spans.clone(),
            body: Vec::new(),
            children: bullets_to_smartart_items(&b.children),
            ..Default::default()
        })
        .collect()
}

fn styled_node_to_smartart_item(sn: &StyledNode) -> Option<SmartArtItem> {
    let role = if sn.node.attrs.contains_key("assistant") {
        SmartArtRole::Assistant
    } else if let Some(r) = sn.node.attrs.get("role") {
        SmartArtRole::parse(r)
    } else {
        SmartArtRole::Node
    };
    let mut item = SmartArtItem {
        role,
        image: sn
            .node
            .attrs
            .get("img")
            .or_else(|| sn.node.attrs.get("image"))
            .cloned(),
        href: sn.node.attrs.get("href").cloned(),
        fill: background_fill(sn.style.background.as_ref()),
        border_color: sn.style.border_color,
        border_width: (sn.style.border_width > 0.0).then_some(sn.style.border_width),
        border_radius: (sn.style.border_radius > 0.0).then_some(sn.style.border_radius),
        ..Default::default()
    };

    if let Some(t) = sn
        .node
        .attrs
        .get("title")
        .or_else(|| sn.node.attrs.get("label"))
        && !t.trim().is_empty()
    {
        item.title = vec![RichSpan::plain(t.trim())];
    }

    if !populate_smartart_item_kind(&mut item, sn) || item.is_empty() {
        None
    } else {
        Some(item)
    }
}

fn populate_smartart_item_kind(item: &mut SmartArtItem, sn: &StyledNode) -> bool {
    match &sn.node.kind {
        NodeKind::Image { src, .. } => {
            if !src.is_empty() {
                item.image = Some(src.clone());
            }
        }
        NodeKind::Text { paragraphs, .. } => {
            let mut iter = paragraphs.iter().cloned();
            if item.title.is_empty()
                && let Some(first) = iter.next()
            {
                item.title = first;
            }
            item.body.extend(iter);
        }
        NodeKind::Bullets { items, .. } => {
            item.children = bullets_to_smartart_items(items);
        }
        NodeKind::Row { .. }
        | NodeKind::Column { .. }
        | NodeKind::Grid { .. }
        | NodeKind::Box { .. }
        | NodeKind::Stack { .. } => {
            for ch in &sn.children {
                match &ch.node.kind {
                    NodeKind::Image { src, .. } => {
                        if item.image.is_none() && !src.is_empty() {
                            item.image = Some(src.clone());
                        }
                    }
                    NodeKind::Text { paragraphs, .. } => {
                        for p in paragraphs {
                            if item.title.is_empty() {
                                item.title = p.clone();
                            } else {
                                item.body.push(p.clone());
                            }
                        }
                    }
                    NodeKind::Bullets { items, .. } => {
                        item.children.extend(bullets_to_smartart_items(items));
                    }
                    _ => {
                        if let Some(sub) = styled_node_to_smartart_item(ch) {
                            item.children.push(sub);
                        }
                    }
                }
            }
        }
        _ => return false,
    }
    true
}
