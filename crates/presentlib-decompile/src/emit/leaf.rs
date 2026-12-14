//! Leaf elements: text, shape, image, divider; dispatch to table/chart/smartart emitters.

use std::fmt::Write;

use presentlib_ir::{ArrowHead, BulletMarker, ConnectorRouting, ImageFit, MediaKind, ShapeKind};

use super::EmitCtx;
use super::chart::{emit_chart, format_chart_data_js};
use super::css::{append_abs_rect, fmt_extent, format_element_style_css, format_text_style_css};
use super::format::{
    fmt_f, format_animation_attrs, format_class_attr, html_attr_escape, indent_pad,
};
use super::node::NodeSite;
use super::rich_text::{emit_bullet_items, format_rich_paragraphs, infer_heading_tag};
use super::smartart::emit_smartart;
use super::table::emit_table_leaf;
use crate::slide::ParsedConnector;
use crate::slide::{ElementPayload, ElementStyle, ParsedElement};
use crate::text::ParsedTextBody;

/// Per-leaf output state: indent depth, accumulated class names, and animation attributes.
pub(super) struct LeafParts {
    pub(super) indent: usize,
    pub(super) classes: Vec<String>,
    pub(super) object_attrs: String,
}

impl LeafParts {
    pub(super) fn pad(&self) -> String {
        indent_pad(self.indent)
    }

    pub(super) fn class_attr(&self) -> String {
        format_class_attr(&self.classes)
    }

    /// Intern `css` under `prefix` and put the resulting class first.
    pub(super) fn prepend_interned(&mut self, cx: &mut EmitCtx<'_>, prefix: &str, css: String) {
        if let Some(cls) = cx.sc.intern_class(prefix, css) {
            self.classes.insert(0, cls);
        }
    }
}

pub(super) fn format_accessibility_attrs(style: &ElementStyle) -> String {
    let mut out = String::new();
    if style.decorative {
        out.push_str(" decorative");
    } else if let Some(alt) = style.alt.as_deref() {
        let _ = write!(out, r#" alt="{}""#, html_attr_escape(alt));
    }
    if let Some(href) = style.href.as_deref() {
        let _ = write!(out, r#" href="{}""#, html_attr_escape(href));
    }
    if let Some(title) = style.tooltip.as_deref() {
        let _ = write!(out, r#" title="{}""#, html_attr_escape(title));
    }
    out
}

pub(super) fn emit_leaf(
    el: &ParsedElement,
    site: &NodeSite<'_>,
    cx: &mut EmitCtx<'_>,
    out: &mut String,
) {
    let mut classes = Vec::new();
    cx.tag_layout_class(&site.el_cls, &leaf_layout_decls(el, site), &mut classes);

    let mut parts = LeafParts {
        indent: site.indent,
        classes,
        object_attrs: format!(
            "{}{}{}",
            el.animate.map(format_animation_attrs).unwrap_or_default(),
            format_accessibility_attrs(&el.style),
            el.spid
                .filter(|_| el.style.connector_target)
                .map(|id| format!(r#" id="shape-{id}""#))
                .unwrap_or_default()
        ),
    };

    match &el.payload {
        ElementPayload::Text(tx) => emit_text_leaf(el, tx, &mut parts, cx, out),
        ElementPayload::Shape { kind, text } => {
            emit_shape_leaf(el, *kind, text.as_ref(), &mut parts, cx, out);
        }
        ElementPayload::Image {
            asset_rel_path,
            fit,
        } => emit_image_leaf(el, asset_rel_path, *fit, &mut parts, cx, out),
        ElementPayload::Media {
            kind,
            asset_rel_path,
            poster_rel_path,
        } => emit_media_leaf(
            el,
            *kind,
            asset_rel_path,
            poster_rel_path.as_deref(),
            &mut parts,
            cx,
            out,
        ),
        ElementPayload::Divider {
            vertical,
            thickness_pt,
        } => emit_divider_leaf(el, *vertical, *thickness_pt, &mut parts, cx, out),
        ElementPayload::Connector(connector) => emit_connector(el, connector, &parts, out),
        ElementPayload::Table(tbl) => emit_table_leaf(tbl, &mut parts, cx, out),
        ElementPayload::Chart(spec) => {
            if cx.opts.extract_data_js {
                let idx = cx.chart_js.len() + 1;
                cx.chart_js.push(format_chart_data_js(idx, spec));
            }
            emit_chart(spec, &parts, out);
        }
        ElementPayload::SmartArt(spec) => emit_smartart(spec, &parts, out),
        ElementPayload::Group { .. } => {}
    }
}

fn emit_connector(
    el: &ParsedElement,
    connector: &ParsedConnector,
    parts: &LeafParts,
    out: &mut String,
) {
    let routing = match connector.routing {
        ConnectorRouting::Straight => "straight",
        ConnectorRouting::Elbow => "elbow",
        ConnectorRouting::Curved => "curved",
    };
    let arrow = match connector.arrow {
        ArrowHead::None => "none",
        ArrowHead::Start => "start",
        ArrowHead::End => "end",
        ArrowHead::Both => "both",
    };
    let mut attrs = String::new();
    for (index, (side, end)) in ["from", "to"].into_iter().zip(&connector.ends).enumerate() {
        if let (Some(id), Some(anchor)) = (end.reference, end.anchor) {
            put!(attrs, r##" {side}="#shape-{id}" {side}-anchor="{anchor}""##);
        } else {
            let (x, y) = (fmt_f(end.position.0), fmt_f(end.position.1));
            let n = index + 1;
            put!(attrs, r#" x{n}="{x}" y{n}="{y}""#);
        }
    }
    if let Some(color) = el.style.border_color {
        put!(attrs, r##" border-color="#{}""##, color.to_ooxml_hex());
    }
    if connector.dashed {
        attrs.push_str(" dashed");
    }
    let pad = parts.pad();
    let authored = &parts.object_attrs;
    putln!(
        out,
        r#"{pad}<connector routing="{routing}" arrow="{arrow}"{attrs}{authored} />"#
    );
}

/// Layout declarations (absolute rect, or intrinsic width/height) for a leaf element.
fn leaf_layout_decls(el: &ParsedElement, site: &NodeSite<'_>) -> String {
    let mut decls = String::new();
    if site.node.is_absolute {
        append_abs_rect(&mut decls, site.node.rel_rect);
    } else {
        putln!(decls, "  width: {}pt;", fmt_extent(el.rect.width));
        if !matches!(el.payload, ElementPayload::Text(_)) {
            putln!(decls, "  height: {}pt;", fmt_extent(el.rect.height));
        }
    }
    decls
}

fn emit_text_leaf(
    el: &ParsedElement,
    tx: &ParsedTextBody,
    parts: &mut LeafParts,
    cx: &mut EmitCtx<'_>,
    out: &mut String,
) {
    let pad = parts.pad();
    let mut css = format_element_style_css(&el.style);
    css.push_str(&format_text_style_css(tx));
    parts.prepend_interned(cx, "txt", css);
    let cls_attr = parts.class_attr();
    let object_attrs = &parts.object_attrs;

    let mut lang_dir = String::new();
    if tx.rtl {
        lang_dir.push_str(" dir=\"rtl\"");
    }
    if let Some(lang) = tx.lang.as_deref() {
        let _ = write!(lang_dir, " lang=\"{}\"", html_attr_escape(lang));
    }

    if tx.is_bullets {
        let tag = if tx.bullet_marker == BulletMarker::Number {
            "ol"
        } else {
            "ul"
        };
        let marker_attr = if tx.bullet_marker == BulletMarker::Dash {
            " marker=\"dash\""
        } else {
            ""
        };
        let mut ol_attrs = String::new();
        if tx.bullet_marker == BulletMarker::Number {
            if tx.list_type != presentlib_ir::OrderedListType::Decimal {
                let _ = write!(ol_attrs, " type=\"{}\"", tx.list_type.html_type());
            }
            if tx.list_start != 1 {
                let _ = write!(ol_attrs, " start=\"{}\"", tx.list_start);
            }
        }
        putln!(
            out,
            "{pad}<{tag}{cls_attr}{marker_attr}{ol_attrs}{lang_dir}{object_attrs}>"
        );
        emit_bullet_items(&tx.bullet_items, parts.indent + 1, out);
        putln!(out, "{pad}</{tag}>");
    } else {
        let tag = infer_heading_tag(tx);
        let wrap_attr = if !tx.wrap { " wrap=\"false\"" } else { "" };
        let autofit_attr = if tx.autofit { " autofit=\"true\"" } else { "" };
        let body = format_rich_paragraphs(&tx.paragraphs);
        putln!(
            out,
            "{pad}<{tag}{cls_attr}{wrap_attr}{autofit_attr}{lang_dir}{object_attrs}>{body}</{tag}>"
        );
    }
}

fn emit_shape_leaf(
    el: &ParsedElement,
    kind: ShapeKind,
    text: Option<&ParsedTextBody>,
    parts: &mut LeafParts,
    cx: &mut EmitCtx<'_>,
    out: &mut String,
) {
    let pad = parts.pad();
    let mut css = format_element_style_css(&el.style);
    if let Some(tx) = text {
        css.push_str(&format_text_style_css(tx));
    }
    parts.prepend_interned(cx, "shp", css);
    let cls_attr = parts.class_attr();
    let object_attrs = &parts.object_attrs;
    let kind_str = kind.html_name();
    let body = text
        .map(|tx| format_rich_paragraphs(&tx.paragraphs))
        .unwrap_or_default();
    putln!(
        out,
        "{pad}<shape kind=\"{kind_str}\"{cls_attr}{object_attrs}>{body}</shape>"
    );
}

fn emit_image_leaf(
    el: &ParsedElement,
    asset_rel_path: &str,
    fit: ImageFit,
    parts: &mut LeafParts,
    cx: &mut EmitCtx<'_>,
    out: &mut String,
) {
    let pad = parts.pad();
    parts.prepend_interned(cx, "img", format_element_style_css(&el.style));
    let fit_str = match fit {
        ImageFit::Contain => "contain",
        ImageFit::Cover => "cover",
        ImageFit::Stretch => "stretch",
    };
    putln!(
        out,
        "{pad}<img src=\"{}\" fit=\"{fit_str}\"{}{} />",
        html_attr_escape(asset_rel_path),
        parts.class_attr(),
        parts.object_attrs
    );
}

fn emit_media_leaf(
    el: &ParsedElement,
    kind: MediaKind,
    asset_rel_path: &str,
    poster_rel_path: Option<&str>,
    parts: &mut LeafParts,
    cx: &mut EmitCtx<'_>,
    out: &mut String,
) {
    let pad = parts.pad();
    let tag = match kind {
        MediaKind::Video => "video",
        MediaKind::Audio => "audio",
    };
    parts.prepend_interned(cx, tag, format_element_style_css(&el.style));
    let poster_attr = poster_rel_path
        .map(|p| format!(" poster=\"{}\"", html_attr_escape(p)))
        .unwrap_or_default();
    putln!(
        out,
        "{pad}<{tag} src=\"{}\"{poster_attr}{}{} />",
        html_attr_escape(asset_rel_path),
        parts.class_attr(),
        parts.object_attrs
    );
}

fn emit_divider_leaf(
    el: &ParsedElement,
    vertical: bool,
    thickness_pt: f32,
    parts: &mut LeafParts,
    cx: &mut EmitCtx<'_>,
    out: &mut String,
) {
    let pad = parts.pad();
    let mut css = String::new();
    if let Some(c) = el.style.border_color {
        putln!(css, "  color: {};", c.to_css());
    }
    parts.prepend_interned(cx, "div", css);
    let orient = if vertical {
        " orientation=\"vertical\""
    } else {
        ""
    };
    putln!(
        out,
        "{pad}<divider{orient} thickness=\"{}pt\"{}{} />",
        fmt_f(thickness_pt),
        parts.class_attr(),
        parts.object_attrs
    );
}
