use presentlib_ir::{
    RawElement as Element, RawNode as DomNode, RichSpan, SmartArtColorScheme, SmartArtDirection,
    SmartArtItem, SmartArtKind, SmartArtQuickStyle, SmartArtRole, SmartArtSpec,
};

use crate::css::parse_declarations;

use super::inline::extract_rich_paragraphs;

pub(super) fn parse_smartart_spec(
    el: &Element,
    override_kind: Option<SmartArtKind>,
) -> SmartArtSpec {
    let (x_axis, y_axis) = parse_axes_labels(el);
    let gap_pt = el
        .attrs
        .get("gap")
        .and_then(|s| presentlib_ir::units::parse_pt(s).ok());

    SmartArtSpec {
        kind: parse_kind(el, override_kind),
        direction: parse_direction(el),
        quick_style: parse_quick_style(el),
        color_scheme: parse_color_scheme(el),
        colors: parse_color_list(el),
        gap_pt,
        x_axis,
        y_axis,
        x_axis_labels: el
            .attrs
            .get("x-axis-labels")
            .and_then(|value| presentlib_ir::smartart::matrix_axis_labels(value)),
        y_axis_labels: el
            .attrs
            .get("y-axis-labels")
            .and_then(|value| presentlib_ir::smartart::matrix_axis_labels(value)),
        items: extract_smartart_items(&el.children),
    }
}

fn parse_kind(el: &Element, override_kind: Option<SmartArtKind>) -> SmartArtKind {
    override_kind
        .or_else(|| {
            el.attrs
                .get("type")
                .or_else(|| el.attrs.get("kind"))
                .or_else(|| el.attrs.get("layout"))
                .and_then(|s| SmartArtKind::parse(s))
        })
        .unwrap_or(SmartArtKind::Chevron)
}

fn parse_direction(el: &Element) -> SmartArtDirection {
    el.attrs
        .get("direction")
        .or_else(|| el.attrs.get("dir"))
        .map(|s| SmartArtDirection::parse(s))
        .unwrap_or_default()
}

fn parse_quick_style(el: &Element) -> SmartArtQuickStyle {
    el.attrs
        .get("quick-style")
        .or_else(|| el.attrs.get("preset"))
        .and_then(|s| SmartArtQuickStyle::parse(s))
        .unwrap_or_default()
}

fn parse_color_scheme(el: &Element) -> SmartArtColorScheme {
    el.attrs
        .get("color-scheme")
        .or_else(|| el.attrs.get("scheme"))
        .and_then(|s| SmartArtColorScheme::parse(s))
        .unwrap_or_default()
}

fn parse_color_list(el: &Element) -> Vec<String> {
    el.attrs
        .get("colors")
        .map(|s| {
            s.split(',')
                .map(|t| t.trim().to_string())
                .filter(|t| !t.is_empty())
                .collect()
        })
        .unwrap_or_default()
}

fn parse_axes_labels(el: &Element) -> (Option<String>, Option<String>) {
    let x_axis = el
        .attrs
        .get("x-axis")
        .or_else(|| el.attrs.get("top-label"))
        .cloned();
    let y_axis = el
        .attrs
        .get("y-axis")
        .or_else(|| el.attrs.get("left-label"))
        .cloned();
    (x_axis, y_axis)
}

pub(super) fn extract_smartart_items(nodes: &[DomNode]) -> Vec<SmartArtItem> {
    let mut items = Vec::new();
    for node in nodes {
        let DomNode::Element(el) = node else {
            continue;
        };
        match el.tag.as_str() {
            "ul" | "ol" | "bullets" => {
                items.extend(extract_smartart_items(&el.children));
            }
            "style" | "script" | "notes" => {}
            _ => {
                let item = parse_smartart_item(el);
                if !item.is_empty() {
                    items.push(item);
                }
            }
        }
    }
    items
}

pub(super) fn parse_smartart_item(el: &Element) -> SmartArtItem {
    let classes: Vec<String> = el
        .attrs
        .get("class")
        .map(|c| c.split_whitespace().map(String::from).collect())
        .unwrap_or_default();
    let inline_style = el
        .attrs
        .get("style")
        .map(|s| parse_declarations(s))
        .unwrap_or_default();

    let role = parse_item_role(el);
    let href = el
        .attrs
        .get("href")
        .filter(|s| !s.trim().is_empty())
        .cloned();

    let mut collector = SmartArtItemCollector::new(el);
    for ch in &el.children {
        collector.process_child(ch);
    }
    let (title, body, children, image) = collector.finish();

    SmartArtItem {
        title,
        body,
        children,
        role,
        image,
        href,
        fill: None,
        text_color: None,
        border_color: None,
        border_width: None,
        border_radius: None,
        tag: el.tag.clone(),
        classes,
        inline_style,
        attrs: el.attrs.clone(),
    }
}

struct SmartArtItemCollector {
    title: Vec<RichSpan>,
    image: Option<String>,
    children: Vec<SmartArtItem>,
    body_nodes: Vec<DomNode>,
}

impl SmartArtItemCollector {
    fn new(el: &Element) -> Self {
        Self {
            title: parse_initial_title(el),
            image: parse_initial_image(el),
            children: Vec::new(),
            body_nodes: Vec::new(),
        }
    }

    fn process_child(&mut self, ch: &DomNode) {
        match ch {
            DomNode::Element(cel) if cel.tag == "img" || cel.tag == "image" => {
                if self.image.is_none()
                    && let Some(src) = cel.attrs.get("src")
                    && !src.trim().is_empty()
                {
                    self.image = Some(src.clone());
                }
            }
            DomNode::Element(cel) if cel.tag == "item" || cel.tag == "li" => {
                let sub = parse_smartart_item(cel);
                if !sub.is_empty() {
                    self.children.push(sub);
                }
            }
            DomNode::Element(cel) if matches!(cel.tag.as_str(), "ul" | "ol" | "bullets") => {
                self.children.extend(extract_smartart_items(&cel.children));
            }
            DomNode::Element(cel)
                if self.title.is_empty()
                    && matches!(
                        cel.tag.as_str(),
                        "h1" | "h2" | "h3" | "h4" | "h5" | "h6" | "title" | "header"
                    ) =>
            {
                let paras = extract_rich_paragraphs(&cel.children);
                if let Some(first) = paras.into_iter().next() {
                    self.title = first;
                }
            }
            other => self.body_nodes.push(other.clone()),
        }
    }

    fn finish(
        self,
    ) -> (
        Vec<RichSpan>,
        Vec<Vec<RichSpan>>,
        Vec<SmartArtItem>,
        Option<String>,
    ) {
        let (title, body) = finalize_title_and_body(self.title, &self.body_nodes);
        (title, body, self.children, self.image)
    }
}

fn parse_initial_title(el: &Element) -> Vec<RichSpan> {
    el.attrs
        .get("title")
        .or_else(|| el.attrs.get("label"))
        .filter(|s| !s.trim().is_empty())
        .map(|s| vec![RichSpan::plain(s.trim())])
        .unwrap_or_default()
}

fn parse_initial_image(el: &Element) -> Option<String> {
    el.attrs
        .get("img")
        .or_else(|| el.attrs.get("image"))
        .or_else(|| el.attrs.get("src"))
        .filter(|s| !s.trim().is_empty())
        .cloned()
}

fn parse_item_role(el: &Element) -> SmartArtRole {
    if el.attrs.contains_key("assistant") {
        SmartArtRole::Assistant
    } else if let Some(r) = el.attrs.get("role") {
        SmartArtRole::parse(r)
    } else {
        SmartArtRole::Node
    }
}

fn finalize_title_and_body(
    mut title: Vec<RichSpan>,
    body_nodes: &[DomNode],
) -> (Vec<RichSpan>, Vec<Vec<RichSpan>>) {
    let mut body = extract_rich_paragraphs(body_nodes);
    for paragraph in &mut body {
        super::inline::trim_source_spans(paragraph);
        paragraph.retain(|span| !span.text.is_empty());
    }
    body.retain(|p| p.iter().any(|s| !s.text.trim().is_empty()));

    if title.is_empty() && !body.is_empty() {
        title = body.remove(0);
    }
    (title, body)
}
