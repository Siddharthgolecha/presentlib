//! `<smartart>` emission.

use std::fmt::Write;

use presentlib_ir::{SmartArtItem, SmartArtRole, SmartArtSpec};

use super::format::{html_attr_escape, indent_pad};
use super::leaf::LeafParts;
use super::rich_text::format_rich_spans;

pub(super) fn emit_smartart(spec: &SmartArtSpec, parts: &LeafParts, out: &mut String) {
    let pad = parts.pad();
    let mut axis_attrs: String = [("x-axis", &spec.x_axis), ("y-axis", &spec.y_axis)]
        .into_iter()
        .filter_map(|(name, value)| {
            let text = html_attr_escape(value.as_ref()?);
            Some(format!(" {name}=\"{text}\""))
        })
        .collect();
    for (name, labels) in [
        ("x-axis-labels", &spec.x_axis_labels),
        ("y-axis-labels", &spec.y_axis_labels),
    ] {
        if let Some(labels) = labels {
            put!(
                axis_attrs,
                " {name}=\"{}\"",
                html_attr_escape(&labels.join(" | "))
            );
        }
    }
    if spec.quick_style != Default::default() {
        put!(axis_attrs, " quick-style=\"{}\"", spec.quick_style.as_str());
    }
    if spec.color_scheme != Default::default() {
        put!(
            axis_attrs,
            " color-scheme=\"{}\"",
            spec.color_scheme.as_str()
        );
    }
    if !spec.colors.is_empty() {
        put!(
            axis_attrs,
            " colors=\"{}\"",
            html_attr_escape(&spec.colors.join(", "))
        );
    }
    putln!(
        out,
        "{pad}<smartart type=\"{}\"{axis_attrs}{}{}>",
        spec.kind.as_str(),
        parts.class_attr(),
        parts.object_attrs
    );
    for item in &spec.items {
        emit_smartart_item(item, parts.indent + 1, out);
    }
    putln!(out, "{pad}</smartart>");
}

fn emit_smartart_item(item: &SmartArtItem, indent: usize, out: &mut String) {
    let pad = indent_pad(indent);
    let role_attr = if item.role == SmartArtRole::Assistant {
        " role=\"assistant\""
    } else {
        ""
    };
    let bg_attr = item
        .fill
        .map(|c| format!(" bg=\"{}\"", c.to_css()))
        .unwrap_or_default();

    let image_attr = item
        .image
        .as_deref()
        .map(|path| format!(" img=\"{}\"", html_attr_escape(path)))
        .unwrap_or_default();

    if item.body.is_empty() && item.children.is_empty() {
        putln!(
            out,
            "{pad}<item{role_attr}{bg_attr}{image_attr}>{}</item>",
            format_rich_spans(&item.title)
        );
        return;
    }

    let title_plain: String = item.title.iter().map(|s| s.text.as_str()).collect();
    let title_attr = if !title_plain.trim().is_empty() {
        format!(" title=\"{}\"", html_attr_escape(title_plain.trim()))
    } else {
        String::new()
    };
    putln!(
        out,
        "{pad}<item{title_attr}{role_attr}{bg_attr}{image_attr}>"
    );
    for p in &item.body {
        putln!(out, "{pad}  <p>{}</p>", format_rich_spans(p));
    }
    for ch in &item.children {
        emit_smartart_item(ch, indent + 1, out);
    }
    putln!(out, "{pad}</item>");
}
