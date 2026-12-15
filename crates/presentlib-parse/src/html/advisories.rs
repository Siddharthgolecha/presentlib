//! Non-fatal HTML advisory diagnostics for unsupported standard HTML5 elements and attributes.

use presentlib_ir::{Diagnostic, DiagnosticLevel, RawElement, RawNode};

/// Collect advisory diagnostics for unsupported standard HTML tags and attributes in a slide subtree.
pub(super) fn collect_html_advisories(
    nodes: &[RawNode],
    slide_index: Option<usize>,
    out: &mut Vec<Diagnostic>,
) {
    for node in nodes {
        let RawNode::Element(el) = node else {
            continue;
        };
        check_element(el, slide_index, out);
        if !matches!(
            el.tag.as_str(),
            "svg" | "style" | "script" | "math" | "m" | "diagram" | "codeblock" | "pre"
        ) {
            collect_html_advisories(&el.children, slide_index, out);
        }
    }
}

fn check_element(el: &RawElement, slide_index: Option<usize>, out: &mut Vec<Diagnostic>) {
    let tag = el.tag.as_str();
    if let Some(reason) = unsupported_tag_reason(tag) {
        out.push(advisory(
            slide_index,
            el,
            format!("HTML element <{tag}> is not natively supported in PowerPoint: {reason}"),
        ));
        return;
    }

    if tag == "input" {
        let kind = el
            .attrs
            .get("type")
            .map(|s| s.to_ascii_lowercase())
            .unwrap_or_else(|| "text".to_string());
        if kind != "checkbox" {
            out.push(advisory(
                slide_index,
                el,
                format!(
                    "HTML <input type=\"{kind}\"> is not natively supported; only type=\"checkbox\" compiles to editable shapes"
                ),
            ));
        }
        return;
    }

    // Custom hyphenated tags (Web Components / unexpanded custom tags) are exempt from attr noise.
    if tag.contains('-') && !is_builtin_hyphenated_tag(tag) {
        return;
    }

    if !is_known_tag(tag) {
        out.push(advisory(
            slide_index,
            el,
            format!("HTML element <{tag}> is not recognized and was lowered as a generic box"),
        ));
    }
}

fn advisory(slide: Option<usize>, el: &RawElement, message: String) -> Diagnostic {
    Diagnostic {
        slide,
        node_id: el.attrs.get("id").cloned(),
        level: DiagnosticLevel::Advisory,
        message,
        span: Some(el.span),
    }
}

fn unsupported_tag_reason(tag: &str) -> Option<&'static str> {
    match tag {
        "form" => Some("form containers are lowered as generic boxes without submission behavior"),
        "select" | "option" | "optgroup" | "datalist" => {
            Some("interactive dropdown controls are lowered as generic boxes")
        }
        "textarea" => Some("multiline form inputs are lowered as generic boxes"),
        "button" => Some(
            "interactive buttons are lowered as generic boxes; use <shape> or <a> for styled actions",
        ),
        "canvas" => Some("canvas drawing is not executed; use inline <svg>, <chart>, or <shape>"),
        "iframe" | "object" | "embed" => {
            Some("embedded browser frames/objects cannot be exported to native PowerPoint")
        }
        "dialog" => Some("modal dialogs are lowered as generic boxes"),
        "details" | "summary" => {
            Some("interactive disclosure widgets are rendered expanded as static boxes")
        }
        _ => None,
    }
}

fn is_builtin_hyphenated_tag(tag: &str) -> bool {
    matches!(
        tag,
        "slide-number" | "slide-count" | "plot-area" | "ref-line" | "error-bars" | "chart-callout"
    )
}

const KNOWN_TAGS: &[&str] = &[
    "html",
    "head",
    "body",
    "deck",
    "slide",
    "section",
    "layout",
    "slot",
    "style",
    "script",
    "link",
    "meta",
    "title",
    "notes",
    "component",
    "template",
    "include",
    "import",
    "row",
    "col",
    "column",
    "grid",
    "stack",
    "box",
    "div",
    "card",
    "group",
    "header",
    "footer",
    "main",
    "article",
    "aside",
    "nav",
    "address",
    "figure",
    "figcaption",
    "blockquote",
    "dl",
    "dt",
    "dd",
    "h1",
    "h2",
    "h3",
    "h4",
    "h5",
    "h6",
    "p",
    "text",
    "span",
    "subtitle",
    "caption",
    "b",
    "strong",
    "i",
    "em",
    "u",
    "s",
    "del",
    "ins",
    "code",
    "mark",
    "sup",
    "sub",
    "small",
    "kbd",
    "samp",
    "var",
    "abbr",
    "cite",
    "q",
    "time",
    "wbr",
    "br",
    "a",
    "ul",
    "ol",
    "li",
    "bullets",
    "shape",
    "img",
    "image",
    "picture",
    "source",
    "connector",
    "hr",
    "divider",
    "spacer",
    "math",
    "m",
    "codeblock",
    "pre",
    "diagram",
    "svg",
    "icon",
    "video",
    "audio",
    "chart",
    "categories",
    "datalabels",
    "plot_area",
    "data_table",
    "series",
    "axis",
    "legend",
    "trendline",
    "callout",
    "entry",
    "smartart",
    "item",
    "table",
    "thead",
    "tbody",
    "tfoot",
    "tr",
    "th",
    "td",
    "colgroup",
    "bar",
    "sparkline",
    "zoom",
    "progress",
    "meter",
    "fieldset",
    "label",
    "input",
];

fn is_known_tag(tag: &str) -> bool {
    KNOWN_TAGS.contains(&tag) || is_builtin_hyphenated_tag(tag)
}

/// Report native properties that cannot be interpreted or shown in a static preview.
pub(super) fn collect_native_advisories(
    node: &presentlib_ir::Node,
    slide: usize,
    out: &mut Vec<Diagnostic>,
) {
    use presentlib_ir::native_feature::{Support, group_overrides_trigger, support};
    let mut report = |message| {
        out.push(Diagnostic {
            level: DiagnosticLevel::Advisory,
            slide: Some(slide),
            node_id: node.id.clone(),
            span: node.span,
            message,
        });
    };
    if node.attrs.contains_key("p-extension") {
        report(format!(
            "extension '<{}>' requires a registered native host",
            node.tag
        ));
    }
    let mut attributes: Vec<_> = node.attrs.iter().collect();
    attributes.sort_unstable_by_key(|(name, _)| name.as_str());
    for (name, value) in attributes {
        match support(node, name, value) {
            Some(Support::Unsupported) => {
                report(format!(
                    "unsupported native control '{name}={value}' on <{}>",
                    node.tag
                ));
            }
            Some(Support::Approximated) if name.starts_with("animate") => {
                report(format!(
                    "'{name}' plays in PowerPoint; static previews show all objects"
                ));
            }
            Some(Support::Approximated) => {
                report(format!("'{name}' is approximated in static preview"));
            }
            _ => {}
        }
    }
    if group_overrides_trigger(node) {
        report("animate-group takes precedence over after-previous timing".into());
    }
    for child in node.children() {
        collect_native_advisories(child, slide, out);
    }
}
