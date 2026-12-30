//! Layout containers: `<row>`, `<col>`, `<grid>` and `<box>`, plus dispatch to leaf elements.

use std::fmt::Write;

use super::EmitCtx;
use super::css::{
    append_abs_rect, fmt_extent, format_element_style_css, gap_attr, push_gap_decl,
    push_padding_decl,
};
use super::format::{fmt_f, format_class_attr, indent_pad};
use super::leaf::{emit_leaf, format_accessibility_attrs};
use crate::layout_infer::{InferredKind, InferredNode};

/// Where an inferred node sits in the output: its generated class name, slide and indent depth.
pub(super) struct NodeSite<'a> {
    pub(super) node: &'a InferredNode,
    pub(super) el_cls: String,
    pub(super) slide_num: usize,
    pub(super) indent: usize,
}

impl NodeSite<'_> {
    pub(super) fn pad(&self) -> String {
        indent_pad(self.indent)
    }
}

/// The spacing and children shared by every flow container (`row`, `col`, `grid`).
struct FlowChildren<'a> {
    gap_pt: f32,
    nodes: &'a [InferredNode],
}

impl<'a> FlowChildren<'a> {
    fn new(gap_pt: f32, nodes: &'a [InferredNode]) -> Self {
        Self { gap_pt, nodes }
    }
}

pub(super) fn emit_node(
    node: &InferredNode,
    slide_num: usize,
    indent: usize,
    cx: &mut EmitCtx<'_>,
    out: &mut String,
) {
    let site = NodeSite {
        node,
        el_cls: cx.sc.alloc_el_class(slide_num),
        slide_num,
        indent,
    };

    if cx.is_hybrid() {
        record_exact_override(&site, cx);
    }

    match &node.kind {
        InferredKind::Row { gap_pt, children } => {
            let flow = FlowChildren::new(*gap_pt, children);
            emit_flow_container("row", &site, &flow, cx, out);
        }
        InferredKind::Col { gap_pt, children } => {
            let flow = FlowChildren::new(*gap_pt, children);
            emit_flow_container("col", &site, &flow, cx, out);
        }
        InferredKind::Grid {
            columns,
            gap_pt,
            children,
        } => {
            let flow = FlowChildren::new(*gap_pt, children);
            emit_grid(*columns, &site, &flow, cx, out);
        }
        InferredKind::Box { .. } => emit_box(&site, cx, out),
        InferredKind::Leaf(el) => emit_leaf(el, &site, cx, out),
    }
}

/// Record the exact absolute-position CSS rule for `HybridWithExactOverrides` mode.
fn record_exact_override(site: &NodeSite<'_>, cx: &mut EmitCtx<'_>) {
    let node = site.node;
    let r = node.rel_rect;
    let mut decls = format!(
        "  position: absolute;\n  left: {}pt;\n  top: {}pt;\n  width: {}pt;\n  height: {}pt;",
        fmt_f(r.x),
        fmt_f(r.y),
        fmt_extent(r.width),
        fmt_extent(r.height),
    );
    if is_container(&node.kind) {
        decls.push_str("\n  padding: 0pt;\n  gap: 0pt;");
    }
    cx.sc.add_override_rule(&site.el_cls, decls);
}

fn is_container(kind: &InferredKind) -> bool {
    !matches!(kind, InferredKind::Leaf(_))
}

/// Register the absolute-position layout rule (if any) and return the ` class="…"` attribute
/// to place on a flow container (empty when the container needs no class).
fn container_class_attr(site: &NodeSite<'_>, cx: &mut EmitCtx<'_>) -> String {
    let mut decls = String::new();
    if site.node.is_absolute {
        append_abs_rect(&mut decls, site.node.rel_rect, fmt_extent);
    }
    let mut classes = Vec::new();
    cx.tag_layout_class(&site.el_cls, &decls, &mut classes);
    format_class_attr(&classes)
}

fn emit_children(
    children: &[InferredNode],
    site: &NodeSite<'_>,
    cx: &mut EmitCtx<'_>,
    out: &mut String,
) {
    for c in children {
        emit_node(c, site.slide_num, site.indent + 1, cx, out);
    }
}

fn emit_flow_container(
    tag: &str,
    site: &NodeSite<'_>,
    flow: &FlowChildren<'_>,
    cx: &mut EmitCtx<'_>,
    out: &mut String,
) {
    let pad = site.pad();
    let class_attr = container_class_attr(site, cx);
    putln!(out, "{pad}<{tag}{class_attr}{}>", gap_attr(flow.gap_pt));
    emit_children(flow.nodes, site, cx, out);
    putln!(out, "{pad}</{tag}>");
}

fn emit_grid(
    columns: usize,
    site: &NodeSite<'_>,
    flow: &FlowChildren<'_>,
    cx: &mut EmitCtx<'_>,
    out: &mut String,
) {
    let pad = site.pad();
    let class_attr = container_class_attr(site, cx);
    putln!(
        out,
        "{pad}<grid columns=\"{columns}\"{}{class_attr}>",
        gap_attr(flow.gap_pt)
    );
    emit_children(flow.nodes, site, cx, out);
    putln!(out, "{pad}</grid>");
}

fn emit_box(site: &NodeSite<'_>, cx: &mut EmitCtx<'_>, out: &mut String) {
    let node = site.node;
    let InferredKind::Box {
        grouped,
        style,
        padding_pt,
        gap_pt,
        children,
    } = &node.kind
    else {
        return;
    };
    let pad = site.pad();
    let mut classes = Vec::new();
    let visual = if *grouped && style.rotate_deg != 0.0 {
        // Preserve the native group angle without the display rounding used for leaf shapes.
        let mut visual = style.as_ref().clone();
        visual.rotate_deg = 0.0;
        let mut css = format_element_style_css(&visual);
        putln!(css, "  transform: rotate({}deg);", style.rotate_deg);
        css
    } else {
        format_element_style_css(style)
    };
    if let Some(vis_cls) = cx.sc.intern_class("card", visual) {
        classes.push(vis_cls);
    }

    let mut layout = String::new();
    if node.is_absolute {
        append_abs_rect(&mut layout, node.rel_rect, fmt_extent);
    } else {
        putln!(layout, "  width: {}pt;", fmt_extent(node.slide_rect.width));
        putln!(
            layout,
            "  min-height: {}pt;",
            fmt_extent(node.slide_rect.height)
        );
    }
    push_padding_decl(&mut layout, *padding_pt);
    push_gap_decl(&mut layout, *gap_pt);
    cx.tag_layout_class(&site.el_cls, &layout, &mut classes);

    put!(out, "{pad}<box{}", format_accessibility_attrs(style));
    if *grouped {
        put!(out, " group");
    }
    if !classes.is_empty() {
        put!(out, " class=\"{}\"", classes.join(" "));
    }
    putln!(out, ">");
    let previous_origin = cx.connector_origin;
    if *grouped {
        cx.connector_origin = (node.slide_rect.x, node.slide_rect.y);
    }
    emit_children(children, site, cx, out);
    cx.connector_origin = previous_origin;
    putln!(out, "{pad}</box>");
}
