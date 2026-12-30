//! `NodeKind` dispatch for SVG rendering.

use presentlib_ir::{Color, NodeKind};
use presentlib_layout::LayoutNode;
use presentlib_style::Display;

use crate::escape::svg_escape;
use crate::renderer::SvgRenderer;
use crate::text::BulletList;

/// Debug-overlay colour for `show_boxes`.
const DEBUG_BOX_STROKE: &str = "#0F62FE";

fn opacity_attr(ln: &LayoutNode) -> String {
    if (ln.style.opacity - 1.0).abs() > 0.005 {
        format!(" opacity=\"{:.3}\"", ln.style.opacity)
    } else {
        String::new()
    }
}

/// Opening `<g>` that exposes (`role="img"`) or hides (`aria-hidden`) a node for accessibility.
fn semantics_open_tag(ln: &LayoutNode) -> Option<String> {
    if ln.node.is_decorative() {
        Some(String::from(r#"<g aria-hidden="true">"#))
    } else {
        ln.node.alt_text().map(|description| {
            format!(r#"<g role="img" aria-label="{}">"#, svg_escape(description))
        })
    }
}

/// Opening `<g transform>` for a rotated or vertically flipped node, about its visual centre.
fn rotation_open_tag(ln: &LayoutNode) -> Option<String> {
    if let Some(rotation) = ln.group_rotation {
        let (dx, dy) = rotation.offset;
        let cx = ln.rect.x + ln.rect.width * 0.5;
        let cy = ln.rect.y + ln.rect.height * 0.5;
        if (rotation.scale - 1.0).abs() <= 0.0001 {
            return Some(format!(
                r#"<g transform="translate({dx:.4} {dy:.4}) rotate({:.4} {cx:.4} {cy:.4})">"#,
                rotation.degrees
            ));
        }
        return Some(format!(
            r#"<g transform="translate({:.4} {:.4}) rotate({:.4}) scale({:.6}) translate({:.4} {:.4})">"#,
            cx + dx,
            cy + dy,
            rotation.degrees,
            rotation.scale,
            -cx,
            -cy,
        ));
    }
    let transformed = ln.style.rotate_deg.abs() > 0.01 || ln.style.flip_v;
    transformed.then(|| {
        let r = ln.picture_frame();
        let cx = r.x + r.width / 2.0;
        let cy = r.y + r.height / 2.0;
        let flip = if ln.style.flip_v { -1 } else { 1 };
        format!(
            r#"<g transform="translate({cx:.4} {cy:.4}) rotate({:.4}) scale(1 {flip}) translate({:.4} {:.4})">"#,
            ln.style.rotate_deg, -cx, -cy,
        )
    })
}

impl SvgRenderer<'_> {
    pub(crate) fn emit_node(&mut self, ln: &LayoutNode) {
        if ln.style.display == Display::None
            || self.initially_hidden.contains(&(ln as *const LayoutNode))
            || !self.within_byte_limit()
        {
            return;
        }
        let captured = self
            .motion
            .as_mut()
            .is_some_and(|capture| capture.begin(ln.node.morph_id(), ln.rect, self.out.len()));
        let morph = if self.animation_scene && captured {
            self.motion.as_ref().map(|capture| capture.objects.len())
        } else {
            None
        };
        let opacity = opacity_attr(ln);
        let text_opacity = !opacity.is_empty()
            && matches!(
                ln.node.kind,
                NodeKind::Text { .. } | NodeKind::Bullets { .. }
            );
        let target = self
            .animated_targets
            .get(&(ln as *const LayoutNode))
            .copied();
        let saved_active = std::mem::replace(&mut self.active_animation, target.is_some());
        let saved_split = std::mem::replace(
            &mut self.split_text,
            target.is_some_and(|key| self.text_builds.contains(&key)),
        );
        if target.is_some() || morph.is_some() {
            self.out.push_str("<g");
            if let Some(key) = target {
                self.out.push_str(&format!(" data-pl-target=\"{key}\""));
            }
            if let Some(index) = morph {
                self.out.push_str(&format!(" data-pl-morph=\"{index}\""));
            }
            self.out.push('>');
        }

        let link_href = ln
            .node
            .href
            .as_deref()
            .filter(|h| presentlib_ir::security::safe_hyperlink(h));
        if let Some(href) = link_href {
            self.out
                .push_str(&format!(r#"<a href="{}">"#, svg_escape(href)));
            if let Some(title) = ln.node.tooltip.as_deref() {
                self.out
                    .push_str(&format!("<title>{}</title>", svg_escape(title)));
            }
        }
        let semantics = semantics_open_tag(ln);
        if let Some(start) = &semantics {
            self.out.push_str(start);
        }
        let stacking_context = ln.has_z_index_context() || ln.transform_context;
        if stacking_context {
            self.out.push_str("<g data-stack-context=\"true\">");
        }
        let rotation = rotation_open_tag(ln);
        if let Some(start) = &rotation {
            self.out.push_str(start);
        }
        let animate_background = target.is_some_and(|key| self.animated_backgrounds.contains(&key));
        if text_opacity {
            self.out.push_str(&format!("<g{opacity}>"));
        }
        self.emit_node_kind(
            ln,
            if text_opacity { "" } else { &opacity },
            animate_background,
        );
        if text_opacity {
            self.out.push_str("</g>");
        }
        if rotation.is_some() {
            self.out.push_str("</g>");
        }
        if stacking_context {
            self.out.push_str("</g>");
        }
        if semantics.is_some() {
            self.out.push_str("</g>");
        }
        if link_href.is_some() {
            self.out.push_str("</a>");
        }
        if target.is_some() || morph.is_some() {
            self.out.push_str("</g>");
        }
        self.active_animation = saved_active;
        self.split_text = saved_split;

        if captured && let Some(capture) = &mut self.motion {
            capture.end(self.out.len());
        }
        if self.opts.show_boxes && ln.node.tag != "spacer" {
            self.emit_debug_box(ln);
        }
    }

    fn emit_node_kind(&mut self, ln: &LayoutNode, opacity: &str, animate_background: bool) {
        if animate_background {
            self.out.push_str("<g data-pl-text-background=\"\">");
        }
        match &ln.node.kind {
            NodeKind::Text { .. } | NodeKind::Bullets { .. } => self.emit_backing_rect(ln, opacity),
            NodeKind::Shape { shape, .. } => self.emit_shape(ln, *shape, opacity),
            _ => {}
        }
        if animate_background {
            self.out.push_str("</g>");
        }
        match &ln.node.kind {
            NodeKind::Row { .. }
            | NodeKind::Column { .. }
            | NodeKind::Grid { .. }
            | NodeKind::Stack { .. }
            | NodeKind::Box { .. }
            | NodeKind::Diagram { .. } => self.emit_container(ln, opacity),
            NodeKind::Text {
                paragraphs, wrap, ..
            } => self.emit_paragraphs_svg(ln, paragraphs, *wrap),
            NodeKind::Bullets { .. } => self.emit_bullets_node(ln),
            NodeKind::Shape { shape, label, .. } => {
                if let Some(paras) = label {
                    let diamond;
                    let text = if *shape == presentlib_ir::ShapeKind::Diamond {
                        // DrawingML's diamond text rectangle sits in the middle half.
                        diamond = {
                            let mut node = ln.clone();
                            node.rect.x += node.rect.width * 0.25;
                            node.rect.width *= 0.5;
                            node.text_content_width = None;
                            node
                        };
                        &diamond
                    } else {
                        ln
                    };
                    self.emit_paragraphs_svg(
                        text,
                        paras,
                        ln.style
                            .white_space
                            .is_none_or(presentlib_style::WhiteSpace::wraps),
                    );
                }
            }
            NodeKind::Divider { .. } => self.emit_divider(ln),
            NodeKind::Image { .. }
            | NodeKind::Svg { .. }
            | NodeKind::Icon { .. }
            | NodeKind::Model3d { .. }
            | NodeKind::Media { .. } => self.emit_media_node(ln, opacity),
            NodeKind::Connector { .. } => self.emit_connector_node(ln, opacity),
            NodeKind::Spacer => {}
            NodeKind::Math { latex } => {
                self.emit_backing_rect(ln, opacity);
                self.emit_math(ln, latex);
            }
            NodeKind::CodeBlock { .. } => self.emit_code_block_node(ln),
            NodeKind::Chart(spec) => self.emit_chart(ln, spec),
            NodeKind::SmartArt(spec) => self.emit_smartart(ln, spec),
            NodeKind::Table { .. } => self.emit_table_node(ln),
            NodeKind::Zoom { kind, targets, .. } => self.emit_zoom(ln, *kind, targets, opacity),
            NodeKind::Progress { .. }
            | NodeKind::Meter { .. }
            | NodeKind::Checkbox { .. }
            | NodeKind::Fieldset { .. } => self.emit_widget(ln, opacity),
        }
    }

    fn emit_bullets_node(&mut self, ln: &LayoutNode) {
        let NodeKind::Bullets {
            items,
            marker,
            indent_pt,
            item_gap_pt,
            start,
            reversed,
            list_type,
        } = &ln.node.kind
        else {
            return;
        };
        let list = BulletList {
            items,
            marker: *marker,
            indent_pt: *indent_pt,
            item_gap_pt: *item_gap_pt,
            start: *start,
            reversed: *reversed,
            list_type: *list_type,
        };
        self.emit_bullets_svg(ln, &list);
    }

    fn emit_connector_node(&mut self, ln: &LayoutNode, opacity: &str) {
        let NodeKind::Connector {
            routing,
            arrow,
            dashed,
            label,
            ..
        } = &ln.node.kind
        else {
            return;
        };
        let spec = crate::connector::ConnectorSpec {
            routing: *routing,
            arrow: *arrow,
            dashed: *dashed,
            label: label.as_deref(),
        };
        self.emit_connector(ln, &spec, opacity);
    }

    fn emit_container(&mut self, ln: &LayoutNode, opacity: &str) {
        let grouped = ln.node.grouped || ln.has_z_index_context() || ln.transform_context;
        if grouped {
            self.out.push_str("  <g data-group=\"true\">\n");
        }
        self.emit_backing_rect(ln, opacity);
        for child in LayoutNode::paint_order(&ln.children) {
            self.emit_node(child);
        }
        if grouped {
            self.out.push_str("  </g>\n");
        }
    }

    fn emit_divider(&mut self, ln: &LayoutNode) {
        let r = ln.rect;
        let color = ln.style.border_color.unwrap_or_else(|| {
            self.theme
                .resolve_color("border")
                .unwrap_or(Color::DEFAULT_BORDER)
        });
        self.out.push_str(&format!(
            "  <rect x=\"{:.2}\" y=\"{:.2}\" width=\"{:.2}\" height=\"{:.2}\" fill=\"{}\"/>\n",
            r.x,
            r.y,
            r.width.max(0.5),
            r.height.max(0.5),
            color.to_css()
        ));
    }

    fn emit_debug_box(&mut self, ln: &LayoutNode) {
        let r = ln.rect;
        self.out.push_str(&format!(
            "  <rect x=\"{:.2}\" y=\"{:.2}\" width=\"{:.2}\" height=\"{:.2}\" fill=\"none\" stroke=\"{DEBUG_BOX_STROKE}\" stroke-width=\"0.75\" stroke-dasharray=\"3,2\" opacity=\"0.6\"/>\n",
            r.x, r.y, r.width, r.height
        ));
    }
}
