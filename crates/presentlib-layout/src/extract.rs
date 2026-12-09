//! Reading resolved Taffy layouts back into [`LayoutNode`] trees, with per-node diagnostics.

use cosmic_text::FontSystem;
use presentlib_ir::{
    Diagnostic, DiagnosticLevel, HAlign, Node, NodeKind, RichSpan, Spacing, TemplatePackage,
    Theme, VAlign, Weight,
};
use presentlib_style::{Background, BorderStyle, ComputedStyle, StyledNode};
use taffy::prelude::*;

use crate::diagnostics::collect_math_diagnostics;
use crate::image::{ImageDimsCache, resolve_image_src_rect};
use crate::measure::MeasureCtx;
use crate::text::TextConstraints;
use crate::{LayoutNode, PlaceholderMatch, Rect, text};

/// Tolerance (pt) when comparing a node's rect against the slide canvas.
const SLIDE_BOUNDS_TOLERANCE_PT: f32 = 1.0;
/// Tolerance (pt) before text height is reported as overflowing its box.
const TEXT_OVERFLOW_TOLERANCE_PT: f32 = 2.5;
/// SmartArt corner radius (pt) used when the node's style sets none.
const SMARTART_DEFAULT_RADIUS_PT: f32 = 6.0;

/// Slide-wide state threaded through the recursive extraction of one node tree.
pub(crate) struct ExtractCtx<'a> {
    pub(crate) font_system: &'a mut FontSystem,
    pub(crate) slide_idx: usize,
    pub(crate) slide_w: f32,
    pub(crate) slide_h: f32,
    pub(crate) theme: &'a Theme,
    pub(crate) template_pkg: Option<&'a TemplatePackage>,
    pub(crate) slide_layout: Option<&'a str>,
    pub(crate) base_dir: Option<&'a std::path::Path>,
    pub(crate) img_cache: &'a mut ImageDimsCache,
    pub(crate) diagnostics: &'a mut Vec<Diagnostic>,
}

impl ExtractCtx<'_> {
    fn warn(&mut self, styled: &StyledNode, message: String) {
        self.diagnostic(styled, DiagnosticLevel::Warning, message);
    }

    fn diagnostic(&mut self, styled: &StyledNode, level: DiagnosticLevel, message: String) {
        self.diagnostics.push(Diagnostic {
            level,
            slide: Some(self.slide_idx + 1),
            node_id: styled.node.id.clone(),
            span: styled.node.span,
            message,
        });
    }
}

pub(crate) fn extract_layout_node(
    tree: &TaffyTree<MeasureCtx>,
    node_id: NodeId,
    styled: &StyledNode,
    origin: (f32, f32),
    cx: &mut ExtractCtx<'_>,
) -> LayoutNode {
    let layout = match tree.layout(node_id) {
        Ok(layout) => *layout,
        Err(err) => {
            cx.diagnostic(
                styled,
                DiagnosticLevel::Error,
                format!("layout of <{}> is unavailable: {err}", styled.node.tag),
            );
            Layout::new()
        }
    };
    let rect = Rect {
        x: origin.0 + layout.location.x,
        y: origin.1 + layout.location.y,
        width: layout.size.width,
        height: layout.size.height,
    };

    check_slide_bounds(cx, styled, rect);
    let effective_font_size = check_text_fit(cx, styled, rect);
    check_smartart(cx, styled, rect);

    // Warn on unrecognized LaTeX commands in <math> and inline <m> spans
    collect_math_diagnostics(&styled.node, cx.slide_idx, cx.diagnostics);

    let image_src_rect = match &styled.node.kind {
        NodeKind::Image { src, fit, crop } => resolve_image_src_rect(
            src,
            *fit,
            *crop,
            (rect.width, rect.height),
            cx.base_dir,
            cx.img_cache,
        ),
        _ => None,
    };

    let child_ids = tree.children(node_id).unwrap_or_default();
    let children = if let NodeKind::Diagram { source } = &styled.node.kind {
        match presentlib_diagram::compile_diagram(source, rect.width, rect.height, cx.theme) {
            Ok(elems) => elems
                .into_iter()
                .map(|el| diagram_element_to_layout_node(el, rect, &styled.style, cx.theme))
                .collect(),
            Err(err) => {
                cx.warn(styled, format!("<diagram> failed to compile: {err}"));
                Vec::new()
            }
        }
    } else {
        child_ids
            .into_iter()
            .zip(styled.children.iter())
            .map(|(cid, cstyled)| extract_layout_node(tree, cid, cstyled, (rect.x, rect.y), cx))
            .collect()
    };

    let placeholder_match = styled
        .node
        .placeholder
        .as_deref()
        .and_then(|spec| cx.template_pkg?.find_placeholder(cx.slide_layout, spec))
        .map(|ph| PlaceholderMatch {
            ph_type: ph.ph_type.clone(),
            ph_idx: ph.ph_idx.clone(),
        });

    LayoutNode {
        rect,
        node: styled.node.clone(),
        style: styled.style.clone(),
        effective_font_size,
        image_src_rect,
        connector_points: None,
        placeholder_match,
        children,
    }
}

fn diagram_element_to_layout_node(
    el: presentlib_diagram::DiagramElement,
    parent_rect: Rect,
    parent_style: &ComputedStyle,
    theme: &Theme,
) -> LayoutNode {
    let mut style = ComputedStyle::root_default(theme);
    style.font_family = parent_style.font_family.clone();
    style.font_size = el.font_size;
    style.color = el.text_color;
    style.text_align = HAlign::Center;
    style.vertical_align = VAlign::Middle;
    style.padding = Spacing::all(4.0);
    style.background = el.bg.map(Background::Solid);
    if let Some(bc) = el.border {
        style.border_color = Some(bc);
        style.border_width = el.border_width;
        style.border_style = if el.dashed {
            BorderStyle::Dashed
        } else {
            BorderStyle::Solid
        };
    }

    let child_rect = Rect {
        x: parent_rect.x + el.x,
        y: parent_rect.y + el.y,
        width: el.width,
        height: el.height,
    };

    let (node, connector_points) = match el.kind {
        presentlib_diagram::DiagramElementKind::Box => (
            Node::new("box", NodeKind::Box { children: vec![] }),
            None,
        ),
        presentlib_diagram::DiagramElementKind::Shape { shape, label, bold } => {
            if bold {
                style.font_weight = Weight::Bold;
                style.vertical_align = VAlign::Top;
            }
            let lbl = label.map(|txt| {
                vec![vec![RichSpan {
                    text: txt,
                    bold: bold.then_some(true),
                    ..Default::default()
                }]]
            });
            (
                Node::new("shape", NodeKind::Shape { shape, label: lbl }),
                None,
            )
        }
        presentlib_diagram::DiagramElementKind::Connector {
            routing,
            arrow,
            label,
        } => {
            let pts = el.connector_points.map(|(x1, y1, x2, y2)| {
                (
                    parent_rect.x + x1,
                    parent_rect.y + y1,
                    parent_rect.x + x2,
                    parent_rect.y + y2,
                )
            });
            (
                Node::new(
                    "connector",
                    NodeKind::Connector {
                        from: None,
                        to: None,
                        from_anchor: None,
                        to_anchor: None,
                        x1: None,
                        y1: None,
                        x2: None,
                        y2: None,
                        routing,
                        arrow,
                        dashed: el.dashed,
                        label,
                    },
                ),
                pts,
            )
        }
    };

    LayoutNode {
        rect: child_rect,
        node,
        style,
        effective_font_size: el.font_size,
        image_src_rect: None,
        connector_points,
        placeholder_match: None,
        children: Vec::new(),
    }
}

/// Bounds check against the slide canvas; connectors resolve coordinates post-layout.
fn check_slide_bounds(cx: &mut ExtractCtx<'_>, styled: &StyledNode, rect: Rect) {
    let tol = SLIDE_BOUNDS_TOLERANCE_PT;
    if styled.node.tag != "slide"
        && !matches!(styled.node.kind, NodeKind::Connector { .. })
        && (rect.x < -tol
            || rect.y < -tol
            || rect.x + rect.width > cx.slide_w + tol
            || rect.y + rect.height > cx.slide_h + tol)
    {
        let message = format!(
            "<{}> extends outside slide bounds ({:.1}, {:.1}, {:.1}x{:.1} vs {:.0}x{:.0})",
            styled.node.tag, rect.x, rect.y, rect.width, rect.height, cx.slide_w, cx.slide_h
        );
        cx.warn(styled, message);
    }
}

/// Text overflow check and autofit. Returns the effective font size for the node.
fn check_text_fit(cx: &mut ExtractCtx<'_>, styled: &StyledNode, rect: Rect) -> f32 {
    let mut effective_font_size = styled.style.font_size;
    let NodeKind::Text {
        paragraphs,
        wrap,
        autofit,
        ..
    } = &styled.node.kind
    else {
        return effective_font_size;
    };
    let inner_w = (rect.width - styled.style.padding.horizontal()).max(1.0);
    let inner_h = (rect.height - styled.style.padding.vertical()).max(1.0);
    if *autofit {
        effective_font_size = text::autofit_font_size(
            cx.font_system,
            paragraphs,
            &styled.style,
            inner_w,
            inner_h,
            *wrap,
        );
    } else {
        let (_, req_h) = text::measure_paragraphs(
            cx.font_system,
            paragraphs,
            &styled.style,
            TextConstraints {
                font_size_override: None,
                max_width_pt: Some(inner_w),
                wrap: *wrap,
            },
        );
        if req_h > inner_h + TEXT_OVERFLOW_TOLERANCE_PT {
            let message = format!(
                "<{}> text overflows box vertically (needs {:.1}pt, has {:.1}pt)",
                styled.node.tag, req_h, inner_h
            );
            cx.warn(styled, message);
        }
    }
    effective_font_size
}

/// SmartArt internal autofit and constraint linting.
fn check_smartart(cx: &mut ExtractCtx<'_>, styled: &StyledNode, rect: Rect) {
    let NodeKind::SmartArt(spec) = &styled.node.kind else {
        return;
    };
    let style = &styled.style;
    let style_ctx = presentlib_smartart::SmartArtStyleCtx {
        font_family: style.font_family.clone(),
        font_size_pt: style.font_size,
        text_color: style.color,
        border_radius_pt: if style.border_radius > 0.0 {
            style.border_radius
        } else {
            SMARTART_DEFAULT_RADIUS_PT
        },
        gap_pt: if style.column_gap > 0.0 {
            Some(style.column_gap)
        } else if style.row_gap > 0.0 {
            Some(style.row_gap)
        } else {
            None
        },
    };
    let res =
        presentlib_smartart::compute_layout(spec, rect.width, rect.height, &style_ctx, cx.theme);
    for d in res.diagnostics {
        let level = if d.is_error {
            DiagnosticLevel::Error
        } else {
            DiagnosticLevel::Warning
        };
        cx.diagnostic(styled, level, d.message);
    }
}
