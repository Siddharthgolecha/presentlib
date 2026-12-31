//! Leaf elements: text, shape, image, divider; dispatch to table/chart/smartart emitters.

use std::fmt::Write;

use presentlib_ir::native_shape::MIN_ROUNDED_RADIUS_PT;
use presentlib_ir::{
    ArrowHead, BulletMarker, ChartSpec, ConnectorRouting, ImageFit, MediaKind, ShapeKind,
};

use super::EmitCtx;
use super::chart::{emit_chart, format_chart_data_js};
use super::css::{
    append_abs_rect, fmt_extent, fmt_preset_extent, format_element_style_css, format_text_style_css,
};
use super::format::{
    fmt_f, format_animation_attrs, format_class_attr, html_attr_escape, html_text_escape,
    indent_pad,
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
    if let Some(binding) = style.placeholder.as_deref() {
        put!(out, r#" placeholder="{}""#, html_attr_escape(binding));
    }
    if let Some(id) = style.morph_id.as_deref() {
        let _ = write!(out, r#" morph-id="{}""#, html_attr_escape(id));
    }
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
    if let Some(id) = style.animation_target {
        let _ = write!(out, r#" id="shape-{id}""#);
    }
    if style.animate_by_paragraph {
        out.push_str(r#" animate-by="paragraph""#);
    }
    if !style.animation_sequence.is_empty()
        && let Ok(sequence) = serde_json::to_string(&style.animation_sequence)
    {
        let _ = write!(
            out,
            r#" animate-sequence="{}""#,
            html_attr_escape(&sequence)
        );
    }
    out
}

/// Everything a leaf emitter needs: the element, its per-leaf state, and the output sinks.
struct LeafEmitter<'a, 'c> {
    el: &'a ParsedElement,
    parts: LeafParts,
    cx: &'a mut EmitCtx<'c>,
    out: &'a mut String,
}

pub(super) fn emit_leaf(
    el: &ParsedElement,
    site: &NodeSite<'_>,
    cx: &mut EmitCtx<'_>,
    out: &mut String,
) {
    let mut classes = Vec::new();
    cx.tag_layout_class(&site.el_cls, &leaf_layout_decls(el, site), &mut classes);

    let parts = LeafParts {
        indent: site.indent,
        classes,
        object_attrs: format!(
            "{}{}{}",
            el.animate.map(format_animation_attrs).unwrap_or_default(),
            format_accessibility_attrs(&el.style),
            el.spid
                .filter(|_| el.style.connector_target && el.style.animation_target.is_none())
                .map(|id| format!(r#" id="shape-{id}""#))
                .unwrap_or_default()
        ),
    };
    let mut leaf = LeafEmitter { el, parts, cx, out };

    match &el.payload {
        ElementPayload::Text(tx) => leaf.text(tx),
        ElementPayload::Shape { kind, text } => leaf.shape(*kind, text.as_ref()),
        ElementPayload::Image {
            asset_rel_path,
            fit,
        } => leaf.image(asset_rel_path, *fit),
        ElementPayload::Model3d {
            asset_rel_path,
            poster_rel_path,
            rotation,
            view,
        } => {
            leaf.model3d(asset_rel_path, poster_rel_path, *rotation, view.clone());
        }
        ElementPayload::Media {
            kind,
            asset_rel_path,
            poster_rel_path,
            autoplay,
            loop_playback,
            muted,
            caption_placement,
            tracks,
        } => leaf.media(
            *kind,
            asset_rel_path,
            poster_rel_path.as_deref(),
            *autoplay,
            *loop_playback,
            *muted,
            *caption_placement,
            tracks,
        ),
        ElementPayload::Divider {
            vertical,
            thickness_pt,
        } => leaf.divider(*vertical, *thickness_pt),
        ElementPayload::Connector(connector) => {
            emit_connector(
                el,
                connector,
                &leaf.parts,
                leaf.cx.connector_origin,
                leaf.out,
            );
        }
        ElementPayload::Table(tbl) => {
            emit_table_leaf(tbl, &mut leaf.parts, leaf.cx, leaf.out);
        }
        ElementPayload::Chart(spec) => leaf.chart(spec),
        ElementPayload::SmartArt(spec) => emit_smartart(spec, &leaf.parts, leaf.out),
        ElementPayload::Zoom {
            kind,
            targets,
            return_to_zoom,
        } => {
            let pad = leaf.parts.pad();
            let class = leaf.parts.class_attr();
            let object = &leaf.parts.object_attrs;
            let returns = if *return_to_zoom {
                ""
            } else {
                " no-return-to-zoom"
            };
            match kind {
                presentlib_ir::ZoomKind::Slide | presentlib_ir::ZoomKind::Section => {
                    let target = html_attr_escape(&targets[0]);
                    putln!(
                        leaf.out,
                        "{pad}<zoom target=\"{target}\"{returns}{class}{object} />"
                    );
                }
                presentlib_ir::ZoomKind::Summary => {
                    putln!(
                        leaf.out,
                        "{pad}<zoom type=\"summary\"{returns}{class}{object}>"
                    );
                    for target in targets {
                        let target = html_attr_escape(target);
                        putln!(leaf.out, "{pad}  <zoom target=\"{target}\" />");
                    }
                    putln!(leaf.out, "{pad}</zoom>");
                }
            }
        }
        ElementPayload::Group { .. } => {}
    }
}

fn emit_connector(
    el: &ParsedElement,
    connector: &ParsedConnector,
    parts: &LeafParts,
    (ox, oy): (f32, f32),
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
        if let Some(id) = end
            .reference
            .filter(|_| end.site.is_some() || end.anchor.is_some())
        {
            put!(attrs, r##" {side}="#shape-{id}""##);
            if let Some(anchor) = end.anchor {
                put!(attrs, r##" {side}-anchor="{anchor}""##);
            }
            if let Some(site) = end.site {
                put!(attrs, " {side}-site=\"{site}\"");
                let (x, y) = (fmt_f(end.position.0 - ox), fmt_f(end.position.1 - oy));
                put!(attrs, " x{}=\"{x}\" y{}=\"{y}\"", index + 1, index + 1);
            }
        } else {
            let (x, y) = (fmt_f(end.position.0 - ox), fmt_f(end.position.1 - oy));
            let n = index + 1;
            put!(attrs, r#" x{n}="{x}" y{n}="{y}""#);
        }
    }
    if let Some(color) = el.style.border_color {
        put!(attrs, r##" border-color="#{}""##, color.to_ooxml_hex());
    }
    for &(name, ref value) in &connector.arrow_attrs {
        put!(attrs, " {name}=\"{}\"", html_attr_escape(value));
    }
    if !connector.points.is_empty() {
        let points = connector
            .points
            .iter()
            .map(|&(x, y)| format!("{},{}", x - ox, y - oy))
            .collect::<Vec<_>>()
            .join(" ");
        put!(attrs, " points=\"{points}\"");
    }
    if let Some(bend) = connector.bend {
        put!(attrs, " elbow-bend=\"{bend}\"");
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
    let extent = if matches!(
        el.payload,
        ElementPayload::Shape {
            kind: ShapeKind::Rounded,
            ..
        }
    ) && el.style.preset_adjustments[0].is_some()
    {
        fmt_preset_extent
    } else {
        fmt_extent
    };
    if site.node.is_absolute {
        append_abs_rect(&mut decls, site.node.rel_rect, extent);
    } else {
        putln!(decls, "  width: {}pt;", extent(el.rect.width));
        let plain_text = matches!(&el.payload, ElementPayload::Text(tx) if !tx.display_math)
            && el.style.background.is_none()
            && el.style.background_image.is_none()
            && el.style.border_width_pt == 0.0
            && el.style.border_radius_pt == 0.0
            && el.style.corner_radii_pt.is_none();
        if !plain_text {
            putln!(decls, "  height: {}pt;", extent(el.rect.height));
        }
    }
    decls
}

impl LeafEmitter<'_, '_> {
    fn text(&mut self, tx: &ParsedTextBody) {
        let mut css = format_element_style_css(&self.el.style);
        css.push_str(&format_text_style_css(tx));
        self.parts.prepend_interned(self.cx, "txt", css);
        if tx.is_bullets {
            self.bullet_list(tx);
        } else {
            self.paragraphs(tx);
        }
    }

    fn bullet_list(&mut self, tx: &ParsedTextBody) {
        let pad = self.parts.pad();
        let cls_attr = self.parts.class_attr();
        let object_attrs = &self.parts.object_attrs;
        let lang_dir = lang_dir_attrs(tx);
        let native = native_text_attrs(tx);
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
        let ol_attrs = ordered_list_attrs(tx);
        putln!(
            self.out,
            "{pad}<{tag}{cls_attr}{marker_attr}{ol_attrs}{lang_dir}{native}{object_attrs}>"
        );
        emit_bullet_items(&tx.bullet_items, self.parts.indent + 1, self.out);
        putln!(self.out, "{pad}</{tag}>");
    }

    fn paragraphs(&mut self, tx: &ParsedTextBody) {
        let pad = self.parts.pad();
        let cls_attr = self.parts.class_attr();
        let object_attrs = &self.parts.object_attrs;
        if tx.display_math {
            let latex = html_text_escape(&tx.plain_text());
            putln!(
                self.out,
                "{pad}<math{cls_attr}{object_attrs}>{latex}</math>"
            );
            return;
        }
        let lang_dir = lang_dir_attrs(tx);
        // A title placeholder is the slide's heading, whatever its size or weight.
        let is_title = matches!(
            self.el.style.placeholder.as_deref(),
            Some("title" | "ctrTitle")
        );
        let tag = if is_title {
            "h1"
        } else {
            infer_heading_tag(tx)
        };
        let wrap_attr = if !tx.wrap { " wrap=\"false\"" } else { "" };
        let autofit_attr = if tx.autofit { " autofit=\"true\"" } else { "" };
        let native = native_text_attrs(tx);
        let body = format_rich_paragraphs(&tx.paragraphs);
        putln!(
            self.out,
            "{pad}<{tag}{cls_attr}{wrap_attr}{autofit_attr}{lang_dir}{native}{object_attrs}>{body}</{tag}>"
        );
    }

    fn shape(&mut self, kind: ShapeKind, text: Option<&ParsedTextBody>) {
        let pad = self.parts.pad();
        let mut css = format_element_style_css(&self.el.style);
        if let Some(tx) = text {
            css.push_str(&format_text_style_css(tx));
        }
        self.parts.prepend_interned(self.cx, "shp", css);
        let cls_attr = self.parts.class_attr();
        let object_attrs = &self.parts.object_attrs;
        let kind_str = kind.html_name();
        let names = match kind {
            ShapeKind::Rounded => ["corner-adjustment", ""],
            ShapeKind::Chevron => ["tip-adjustment", ""],
            _ => ["shaft-adjustment", "tip-adjustment"],
        };
        let mut adjustments = String::new();
        for (name, value) in names.into_iter().zip(self.el.style.preset_adjustments) {
            if let Some(value) = value {
                put!(
                    adjustments,
                    r#" {name}="{:.3}%""#,
                    f64::from(value) / 1000.0
                );
            }
        }
        if kind == ShapeKind::Rounded
            && adjustments.is_empty()
            && self.el.style.border_radius_pt < MIN_ROUNDED_RADIUS_PT
        {
            let min_side = self.el.rect.width.min(self.el.rect.height).max(1.0);
            let percent = self.el.style.border_radius_pt / min_side * 100.0;
            put!(adjustments, r#" corner-adjustment="{percent:.3}%""#);
        }
        let freeform = self
            .el
            .style
            .freeform
            .as_deref()
            .and_then(|geometry| serde_json::to_string(geometry).ok())
            .map(|geometry| {
                format!(
                    " {}=\"{}\"",
                    presentlib_ir::freeform::ATTRIBUTE,
                    html_attr_escape(&geometry)
                )
            })
            .unwrap_or_default();
        let native_geometry = self
            .el
            .style
            .native_geometry
            .as_deref()
            .and_then(|geometry| serde_json::to_string(geometry).ok())
            .map(|geometry| {
                format!(
                    " {}=\"{}\"",
                    presentlib_ir::freeform::NATIVE_ATTRIBUTE,
                    html_attr_escape(&geometry)
                )
            })
            .unwrap_or_default();
        let native = text.map(native_text_attrs).unwrap_or_default();
        let body = text
            .map(|tx| format_rich_paragraphs(&tx.paragraphs))
            .unwrap_or_default();
        putln!(
            self.out,
            "{pad}<shape kind=\"{kind_str}\"{cls_attr}{object_attrs}{adjustments}{freeform}{native_geometry}{native}>{body}</shape>"
        );
    }

    fn image(&mut self, asset_rel_path: &str, fit: ImageFit) {
        let pad = self.parts.pad();
        self.parts
            .prepend_interned(self.cx, "img", format_element_style_css(&self.el.style));
        let fit_str = match (fit, self.el.style.picture_crop) {
            (ImageFit::Contain, None) => "contain",
            (ImageFit::Cover, None) => "cover",
            (_, Some(_)) | (ImageFit::Stretch, None) => "stretch",
        };
        let mask = self
            .el
            .style
            .picture_mask
            .as_ref()
            .map(|mask| {
                let (attribute, value) = if mask.is_polygon() {
                    ("mask-polygon", mask.attribute())
                } else {
                    ("mask-path", mask.path_attribute())
                };
                format!(" {attribute}=\"{}\"", html_attr_escape(&value))
            })
            .unwrap_or_default();
        let crop = self
            .el
            .style
            .picture_crop
            .map(|[t, r, b, l]| format!(" crop=\"{t} {r} {b} {l}\""))
            .unwrap_or_default();
        let native_geometry = self
            .el
            .style
            .native_geometry
            .as_deref()
            .and_then(|geometry| serde_json::to_string(geometry).ok())
            .map(|geometry| {
                format!(
                    " {}=\"{}\"",
                    presentlib_ir::freeform::NATIVE_ATTRIBUTE,
                    html_attr_escape(&geometry)
                )
            })
            .unwrap_or_default();
        putln!(
            self.out,
            "{pad}<img src=\"{}\" fit=\"{fit_str}\"{mask}{crop}{native_geometry}{}{} />",
            html_attr_escape(asset_rel_path),
            self.parts.class_attr(),
            self.parts.object_attrs
        );
    }

    fn model3d(
        &mut self,
        model: &str,
        poster: &str,
        rotation: presentlib_ir::model3d::ModelRotation,
        view: Option<presentlib_ir::model3d::ModelView>,
    ) {
        use presentlib_ir::model3d::ANGLE_UNITS;
        let pad = self.parts.pad();
        let pitch = f64::from(rotation.pitch) / ANGLE_UNITS;
        let yaw = f64::from(rotation.yaw) / ANGLE_UNITS;
        let roll = f64::from(rotation.roll) / ANGLE_UNITS;
        let native_view = view.map_or_else(String::new, |view| {
            let json = serde_json::to_string(&view).expect("integer-only model view");
            format!(" native-view=\"{}\"", html_attr_escape(&json))
        });
        putln!(
            self.out,
            "{pad}<model3d src=\"{}\" poster=\"{}\" pitch=\"{pitch}\" yaw=\"{yaw}\" roll=\"{roll}\"{native_view}{}{} />",
            html_attr_escape(model),
            html_attr_escape(poster),
            self.parts.class_attr(),
            self.parts.object_attrs,
        );
    }

    #[allow(clippy::too_many_arguments)]
    fn media(
        &mut self,
        kind: MediaKind,
        asset_rel_path: &str,
        poster_rel_path: Option<&str>,
        autoplay: bool,
        loop_playback: bool,
        muted: bool,
        caption_placement: presentlib_ir::captions::CaptionPlacement,
        tracks: &[presentlib_ir::captions::CaptionTrack],
    ) {
        let pad = self.parts.pad();
        let tag = match kind {
            MediaKind::Video => "video",
            MediaKind::Audio => "audio",
        };
        self.parts
            .prepend_interned(self.cx, tag, format_element_style_css(&self.el.style));
        let poster_attr = poster_rel_path
            .map(|p| format!(" poster=\"{}\"", html_attr_escape(p)))
            .unwrap_or_default();
        let placement_attr = if caption_placement.is_media() {
            String::new()
        } else {
            format!(" caption-placement=\"{}\"", caption_placement.as_str())
        };
        let end = if tracks.is_empty() { " />" } else { ">" };
        putln!(
            self.out,
            "{pad}<{tag} src=\"{}\"{poster_attr}{placement_attr}{}{}{}{}{}{end}",
            html_attr_escape(asset_rel_path),
            if autoplay { " autoplay" } else { "" },
            if loop_playback { " loop" } else { "" },
            if muted { " muted" } else { "" },
            self.parts.class_attr(),
            self.parts.object_attrs
        );
        if !tracks.is_empty() {
            for track in tracks {
                let lang = track
                    .language
                    .as_deref()
                    .map(|lang| format!(r#" srclang="{}""#, html_attr_escape(lang)))
                    .unwrap_or_default();
                let default = if track.default { " default" } else { "" };
                putln!(
                    self.out,
                    r#"{pad}  <track kind="{}" src="{}" label="{}"{lang}{default} />"#,
                    track.kind.as_str(),
                    html_attr_escape(&track.src),
                    html_attr_escape(&track.label)
                );
            }
            putln!(self.out, "{pad}</{tag}>");
        }
    }

    fn divider(&mut self, vertical: bool, thickness_pt: f32) {
        let pad = self.parts.pad();
        let mut css = String::new();
        if let Some(c) = self.el.style.border_color {
            putln!(css, "  color: {};", c.to_css());
        }
        self.parts.prepend_interned(self.cx, "div", css);
        let orient = if vertical {
            " orientation=\"vertical\""
        } else {
            ""
        };
        putln!(
            self.out,
            "{pad}<divider{orient} thickness=\"{}pt\"{}{} />",
            fmt_f(thickness_pt),
            self.parts.class_attr(),
            self.parts.object_attrs
        );
    }

    /// Queue the chart's data-script entry (when extracting data) and emit the `<chart>` tag.
    fn chart(&mut self, spec: &ChartSpec) {
        if self.cx.opts.extract_data_js {
            let idx = self.cx.chart_js.len() + 1;
            self.cx.chart_js.push(format_chart_data_js(idx, spec));
        }
        emit_chart(spec, &self.parts, self.out);
    }
}

/// ` dir="rtl"` and ` lang="…"` attributes of a text body.
fn lang_dir_attrs(tx: &ParsedTextBody) -> String {
    let mut lang_dir = String::new();
    if tx.rtl {
        lang_dir.push_str(" dir=\"rtl\"");
    }
    if let Some(lang) = tx.lang.as_deref() {
        let _ = write!(lang_dir, " lang=\"{}\"", html_attr_escape(lang));
    }
    lang_dir
}

/// ` type="…"` and ` start="…"` attributes of a numbered list that deviates from the defaults.
fn native_text_attrs(tx: &ParsedTextBody) -> String {
    let mut out = String::new();
    for (name, value) in &tx.native_controls.attrs {
        put!(out, r#" {name}="{}""#, html_attr_escape(value));
    }
    out
}

fn ordered_list_attrs(tx: &ParsedTextBody) -> String {
    let mut ol_attrs = String::new();
    if tx.bullet_marker == BulletMarker::Number {
        if tx.list_type != presentlib_ir::OrderedListType::Decimal {
            let _ = write!(ol_attrs, " type=\"{}\"", tx.list_type.html_type());
        }
        if tx.list_start != 1 {
            let _ = write!(ol_attrs, " start=\"{}\"", tx.list_start);
        }
    }
    ol_attrs
}
