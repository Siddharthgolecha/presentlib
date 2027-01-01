//! Reading resolved Taffy layouts back into [`LayoutNode`] trees, with per-node diagnostics.

mod checks;
mod diagram;
mod media;

use cosmic_text::FontSystem;
use presentlib_ir::{DiagnosticLevel, NodeKind, Spacing, TemplatePackage, Theme};
use taffy::prelude::*;

use crate::diagnostics::{SlideDiagnostics, collect_math_diagnostics};
use crate::diagram::DiagramProvider;
use crate::image::{ImageDimsCache, select_responsive_image};
use crate::layout_tree::LayoutTree;
use crate::measure::LayoutEnv;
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
    /// Extracting an HTML `<layout>`: `placeholder=` declares one of its placeholders.
    pub(crate) declares_layout: bool,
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

fn resolve_image_source(
    styled: &StyledNode,
    rect: Rect,
    cx: &mut ExtractCtx<'_>,
) -> Option<StyledNode> {
    let mut resolved_styled = None;
    if matches!(styled.node.kind, NodeKind::Image { .. }) {
        let mut image = styled.clone();
        let selection = select_responsive_image(
            &image.node,
            Some(rect.width),
            cx.env.viewport_pt,
            cx.env.image_density,
        );
        for warning in selection.warnings {
            cx.diag.warn(&image.node, warning);
        }
        if let NodeKind::Image { src, .. } = &mut image.node.kind {
            *src = selection.src;
        }
        resolved_styled = Some(image);
    }
    resolved_styled
}

#[allow(clippy::too_many_lines)]
pub(crate) fn extract_layout_node(
    tree: &LayoutTree,
    node_id: NodeId,
    styled: &StyledNode,
    origin: (f32, f32),
    cx: &mut ExtractCtx<'_>,
) -> LayoutNode {
    if styled.style.display == presentlib_style::Display::None {
        return LayoutNode {
            rect: Rect::default(),
            node: styled.node.clone(),
            style: styled.style.clone(),
            effective_font_size: styled.style.font_size,
            group_rotation: None,
            z_index_context: false,
            transform_context: false,
            text_content_width: None,
            text_usage: None,
            visible_text: None,
            table_row_heights_pt: Vec::new(),
            image_src_rect: None,
            image_content_rect: None,
            connector_points: None,
            connector_route: None,
            placeholder_match: None,
            children: Vec::new(),
        };
    }
    let rect = resolved_rect(tree, node_id, origin);
    let resolved_styled = resolve_image_source(styled, rect, cx);
    let styled = resolved_styled.as_ref().unwrap_or(styled);

    let inherited_offslide = cx.allow_offslide;
    cx.allow_offslide |= styled.node.allows_offslide();
    if !cx.allow_offslide {
        checks::check_slide_bounds(cx, styled, rect);
    }
    let mut style = styled.style.clone();
    if matches!(
        styled.node.kind,
        NodeKind::Text { .. } | NodeKind::Table { .. }
    ) {
        let requested = style
            .line_height_pt
            .unwrap_or(style.font_size * style.line_height);
        let effective = style.line_height_at(style.font_size);
        if effective > requested {
            cx.diagnostic(styled, DiagnosticLevel::Advisory, format!(
                "line-height `{requested:.2}pt` is below the supported minimum; using {effective:.2}pt"
            ));
        }
    }
    if style.padding_lengths.iter().any(Option::is_some) {
        let p = tree.layout(node_id).padding;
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
    if style.container_query_key.is_some() {
        style.container_measured_inline_size = Some(
            (text_layout.size.width
                - text_layout.padding.left
                - text_layout.padding.right
                - text_layout.border.left
                - text_layout.border.right)
                .max(0.0),
        );
        if style.container_block_size {
            style.container_measured_block_size = Some(
                (text_layout.size.height
                    - text_layout.padding.top
                    - text_layout.padding.bottom
                    - text_layout.border.top
                    - text_layout.border.bottom)
                    .max(0.0),
            );
        }
    }
    let text_content_width = matches!(
        styled.node.kind,
        NodeKind::Text { .. } | NodeKind::Shape { label: Some(_), .. }
    )
    .then(|| text_layout.size.width - text_layout.padding.left - text_layout.padding.right);
    let (effective_font_size, text_usage, visible_text) =
        checks::check_text_fit(cx, styled, text_layout);
    if let NodeKind::Math { latex } = &styled.node.kind {
        checks::check_math_fit(cx, styled, text_layout, latex, effective_font_size);
    }
    checks::check_smartart(cx, styled, rect);
    checks::check_line_categories(cx, styled, rect);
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

    if let NodeKind::Chart(spec) = &styled.node.kind
        && matches!(
            spec.kind,
            presentlib_ir::ChartKind::Bar
                | presentlib_ir::ChartKind::StackedBar
                | presentlib_ir::ChartKind::StackedBar100
        )
        && spec.axes.iter().any(|axis| {
            axis.pos == presentlib_ir::AxisPos::Left && (axis.min.is_some() || axis.max.is_some())
        })
    {
        cx.diagnostic(styled, DiagnosticLevel::Advisory,
            "<chart> left-axis bounds apply to categories on horizontal bars. Use pos=\"bottom\" for value bounds".into());
    }
    let (image_content_rect, image_src_rect) =
        media::image_geometry(cx, styled, rect, style.padding);
    let mut node = styled.node.clone();
    let flow = presentlib_ir::native_text::TextFlow::from_attrs(&node.attrs);
    let indent_basis = if flow.rotation.is_some() {
        text_layout.size.height - text_layout.padding.top - text_layout.padding.bottom
    } else {
        text_layout.size.width - text_layout.padding.left - text_layout.padding.right
    };
    if matches!(
        &node.kind,
        NodeKind::Text { .. } | NodeKind::Shape { label: Some(_), .. }
    ) && let Some(indent) = checks::resolved_text_indent(&style, indent_basis)
    {
        node.attrs
            .insert("first-line-indent".into(), format!("{indent}pt"));
    }
    if style.clip_ellipse.is_some() || !style.clip_polygon.is_empty() {
        let picture = image_content_rect.unwrap_or(rect);
        let mask = match style.clip_ellipse {
            Some(ellipse) => media::ellipse_mask(ellipse, rect, picture),
            None => media::picture_mask(&style.clip_polygon, rect, picture),
        };
        match mask {
            Ok(Some(mask)) => {
                node.attrs.remove("mask-path");
                node.attrs.remove("mask-polygon");
                let attribute = if mask.is_polygon() {
                    "mask-polygon"
                } else {
                    "mask-path"
                };
                node.attrs.insert(attribute.into(), mask.attribute());
            }
            Ok(None) => style.display = presentlib_style::Display::None,
            Err(()) => cx.diagnostic(
                styled,
                DiagnosticLevel::Advisory,
                if style.clip_ellipse.is_some() {
                    "unsupported CSS clip-path: the clipped ellipse exceeds the mask approximation budget"
                } else {
                    "unsupported CSS clip-path: the clipped polygon exceeds 1024 vertices"
                }.into(),
            ),
        }
    }
    let children = extract_children(tree, node_id, styled, rect, cx);
    cx.allow_offslide = inherited_offslide;
    LayoutNode {
        rect,
        node,
        style,
        effective_font_size,
        group_rotation: None,
        z_index_context: false,
        transform_context: false,
        text_content_width,
        text_usage,
        visible_text,
        table_row_heights_pt,
        image_src_rect,
        image_content_rect,
        connector_points: None,
        connector_route: None,
        placeholder_match: match_placeholder(cx, styled),
        children,
    }
}

/// The node's absolute frame in slide coordinates.
fn resolved_rect(tree: &LayoutTree, node_id: NodeId, origin: (f32, f32)) -> Rect {
    let layout = tree.layout(node_id);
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
    if matches!(styled.node.kind, NodeKind::Grid { .. }) {
        cx.warn(styled, format!("cannot bind placeholder '{spec}' to a grid. Bind an editable element inside the grid"));
        return None;
    }
    if cx.declares_layout {
        return declared_placeholder(cx, styled, spec);
    }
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
        layout_rect: Some(Rect {
            x: ph.x_pt,
            y: ph.y_pt,
            width: ph.width_pt,
            height: ph.height_pt,
        }),
        text: ph.text.clone(),
        levels: ph.levels.clone(),
    })
}

/// A placeholder declared on an HTML `<layout>`: `type`, `type:idx` or `idx:N` (a content
/// placeholder). The node's own frame and text style become the layout's.
fn declared_placeholder(
    cx: &mut ExtractCtx<'_>,
    styled: &StyledNode,
    spec: &str,
) -> Option<PlaceholderMatch> {
    match parse_declared_placeholder(spec) {
        Ok((ph_type, ph_idx)) => Some(PlaceholderMatch {
            ph_type,
            ph_idx,
            layout_rect: None,
            text: presentlib_ir::TemplateTextStyle::default(),
            levels: Vec::new(),
        }),
        Err(reason) => {
            cx.warn(
                styled,
                format!("cannot declare placeholder '{spec}': {reason}"),
            );
            None
        }
    }
}

/// Declared placeholder types, by the names `placeholder=` accepts.
const DECLARED_TYPES: [(&str, &str); 17] = [
    ("title", "title"),
    ("ctrtitle", "ctrTitle"),
    ("subtitle", "subTitle"),
    ("body", "body"),
    ("chart", "chart"),
    ("tbl", "tbl"),
    ("table", "tbl"),
    ("pic", "pic"),
    ("picture", "pic"),
    ("media", "media"),
    ("dgm", "dgm"),
    ("clipart", "clipArt"),
    ("ftr", "ftr"),
    ("footer", "ftr"),
    ("sldnum", "sldNum"),
    ("slide-number", "sldNum"),
    ("dt", "dt"),
];

/// `(type, idx)` of a declared placeholder; a content placeholder has no type.
fn parse_declared_placeholder(spec: &str) -> Result<(Option<String>, Option<String>), String> {
    let spec = spec.trim();
    let (kind, idx) = match spec.split_once(':') {
        Some((kind, idx)) => (kind.trim(), Some(idx.trim())),
        None if spec.chars().all(|c| c.is_ascii_digit()) && !spec.is_empty() => ("idx", Some(spec)),
        None => (spec, None),
    };
    if let Some(idx) = idx
        && (idx.is_empty() || !idx.chars().all(|c| c.is_ascii_digit()))
    {
        return Err(format!("'{idx}' is not a placeholder index"));
    }
    let lower = kind.to_ascii_lowercase();
    let ph_type = match lower.as_str() {
        "idx" | "obj" | "object" | "content" => None,
        "date" => Some("dt".to_string()),
        "hdr" | "header" => Some("hdr".to_string()),
        other => match DECLARED_TYPES.iter().find(|(name, _)| *name == other) {
            Some((_, value)) => Some((*value).to_string()),
            None => return Err(format!("'{kind}' is not a placeholder type")),
        },
    };
    if lower == "idx" && idx.is_none() {
        return Err("idx needs a number, as in idx:1".into());
    }
    Ok((ph_type, idx.map(str::to_string)))
}

/// Children come from compiling a `<diagram>`, or from the Taffy tree for every other node.
fn extract_children(
    tree: &LayoutTree,
    node_id: NodeId,
    styled: &StyledNode,
    rect: Rect,
    cx: &mut ExtractCtx<'_>,
) -> Vec<LayoutNode> {
    if let NodeKind::Diagram { source } = &styled.node.kind {
        return diagram::diagram_children(source, styled, rect, cx);
    }
    let child_ids = tree.children(node_id).iter().copied();
    let mut in_source_order: Vec<_> = crate::taffy_style::layout_child_order(styled)
        .into_iter()
        .zip(child_ids)
        .collect();
    in_source_order.sort_unstable_by_key(|&(index, _)| index);
    in_source_order
        .into_iter()
        .map(|(index, cid)| {
            let child = &styled.children[index];
            if !cx.allow_offslide
                && !child.node.allows_offslide()
                && styled.style.display != presentlib_style::Display::Stack
                && tree.style(cid).position != Position::Absolute
                && tree.style(cid).display != Display::None
            {
                checks::check_parent_height(
                    cx,
                    styled,
                    tree.unrounded_layout(node_id),
                    child,
                    tree.unrounded_layout(cid),
                );
            }
            extract_layout_node(tree, cid, child, (rect.x, rect.y), cx)
        })
        .collect()
}
