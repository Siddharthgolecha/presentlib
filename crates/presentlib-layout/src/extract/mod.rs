//! Reading resolved Taffy layouts back into [`LayoutNode`] trees, with per-node diagnostics.

mod checks;
mod diagram;
mod media;

use cosmic_text::FontSystem;
use presentlib_ir::{DiagnosticLevel, NodeKind, Spacing, TemplatePackage, Theme};
use taffy::prelude::*;

use crate::diagnostics::{SlideDiagnostics, collect_math_diagnostics};
use crate::diagram::DiagramProvider;
use crate::image::ImageDimsCache;
use crate::measure::{LayoutEnv, MeasureCtx};
use crate::text::TextMeasurer;
use crate::{LayoutNode, PlaceholderMatch, Rect};
use presentlib_style::StyledNode;

/// Slide-wide state threaded through the recursive extraction of one node tree.
pub(crate) struct ExtractCtx<'a> {
    pub(crate) font_system: &'a mut FontSystem,
    pub(crate) slide_w: f32,
    pub(crate) slide_h: f32,
    pub(crate) theme: &'a Theme,
    pub(crate) template_pkg: Option<&'a TemplatePackage>,
    pub(crate) slide_layout: Option<&'a str>,
    pub(crate) env: LayoutEnv<'a>,
    pub(crate) diagram_provider: Option<&'a dyn DiagramProvider>,
    pub(crate) img_cache: &'a mut ImageDimsCache,
    pub(crate) diag: SlideDiagnostics<'a>,
    pub(crate) allow_offslide: bool,
}

impl ExtractCtx<'_> {
    fn warn(&mut self, styled: &StyledNode, message: String) {
        self.diag.warn(&styled.node, message);
    }

    fn diagnostic(&mut self, styled: &StyledNode, level: DiagnosticLevel, message: String) {
        self.diag.report(level, &styled.node, message);
    }

    fn text_measurer(&mut self) -> TextMeasurer<'_> {
        TextMeasurer {
            font_system: &mut *self.font_system,
            resolver: self.env.resolver,
        }
    }
}

pub(crate) fn extract_layout_node(
    tree: &TaffyTree<MeasureCtx>,
    node_id: NodeId,
    styled: &StyledNode,
    origin: (f32, f32),
    cx: &mut ExtractCtx<'_>,
) -> LayoutNode {
    let rect = resolved_rect(tree, node_id, styled, origin, cx);

    let inherited_offslide = cx.allow_offslide;
    cx.allow_offslide |= styled.node.allows_offslide();
    if !cx.allow_offslide {
        checks::check_slide_bounds(cx, styled, rect);
    }
    let mut style = styled.style.clone();
    if style.padding_lengths.iter().any(Option::is_some)
        && let Ok(layout) = tree.layout(node_id)
    {
        let p = layout.padding;
        style.padding = Spacing {
            top: p.top,
            right: p.right,
            bottom: p.bottom,
            left: p.left,
        };
    }
    // Compare against the same fractional frame Taffy used to measure the text.
    // Rounding an intrinsic width down can add a whole line during the fit check.
    let text_layout = tree.unrounded_layout(node_id);
    let effective_font_size = checks::check_text_fit(cx, styled, text_layout);
    checks::check_smartart(cx, styled, rect);
    media::warn_missing_assets(cx, styled);
    let table_row_heights_pt = checks::check_table_fit(cx, styled, rect);

    // Warn on unrecognized LaTeX commands in <math> and inline <m> spans
    collect_math_diagnostics(&styled.node, &mut cx.diag);
    if let NodeKind::Chart(spec) = &styled.node.kind
        && let Err(message) = spec.validate_native_features()
    {
        cx.diagnostic(
            styled,
            DiagnosticLevel::Error,
            format!("<chart>: {message}"),
        );
    }

    let (image_content_rect, image_src_rect) =
        media::image_geometry(cx, styled, rect, style.padding);
    let children = extract_children(tree, node_id, styled, rect, cx);
    cx.allow_offslide = inherited_offslide;
    LayoutNode {
        rect,
        node: styled.node.clone(),
        style,
        effective_font_size,
        table_row_heights_pt,
        image_src_rect,
        image_content_rect,
        connector_points: None,
        connector_route: None,
        placeholder_match: match_placeholder(cx, styled),
        children,
    }
}

/// The node's absolute rect; an unavailable Taffy layout is reported and treated as empty.
fn resolved_rect(
    tree: &TaffyTree<MeasureCtx>,
    node_id: NodeId,
    styled: &StyledNode,
    origin: (f32, f32),
    cx: &mut ExtractCtx<'_>,
) -> Rect {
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
    Rect {
        x: origin.0 + layout.location.x,
        y: origin.1 + layout.location.y,
        width: layout.size.width,
        height: layout.size.height,
    }
}

/// The corporate-template placeholder this node binds to, if it names one.
fn match_placeholder(cx: &mut ExtractCtx<'_>, styled: &StyledNode) -> Option<PlaceholderMatch> {
    let spec = styled.node.placeholder.as_deref()?;
    let result = cx
        .template_pkg
        .ok_or("no corporate template was supplied")
        .and_then(|package| package.resolve_placeholder(cx.slide_layout, spec));
    let ph = match result {
        Ok(ph) => ph,
        Err(reason) => {
            cx.warn(
                styled,
                format!("cannot bind placeholder '{spec}': {reason}"),
            );
            return None;
        }
    };
    if !ph.accepts(&styled.node.kind) {
        cx.warn(
            styled,
            format!(
                "placeholder '{spec}' is incompatible with <{}>",
                styled.node.tag
            ),
        );
        return None;
    }
    Some(PlaceholderMatch {
        ph_type: ph.ph_type.clone(),
        ph_idx: ph.ph_idx.clone(),
    })
}

/// Children come from compiling a `<diagram>`, or from the Taffy tree for every other node.
fn extract_children(
    tree: &TaffyTree<MeasureCtx>,
    node_id: NodeId,
    styled: &StyledNode,
    rect: Rect,
    cx: &mut ExtractCtx<'_>,
) -> Vec<LayoutNode> {
    if let NodeKind::Diagram { source } = &styled.node.kind {
        return diagram::diagram_children(source, styled, rect, cx);
    }
    let Some(child_ids) = tree.children(node_id).ok() else {
        return Vec::new();
    };
    let mut in_source_order: Vec<_> = crate::taffy_style::layout_child_order(styled)
        .into_iter()
        .zip(child_ids)
        .collect();
    in_source_order.sort_unstable_by_key(|&(index, _)| index);
    in_source_order
        .into_iter()
        .map(|(index, cid)| {
            extract_layout_node(tree, cid, &styled.children[index], (rect.x, rect.y), cx)
        })
        .collect()
}
