//! Reading resolved Taffy layouts back into [`LayoutNode`] trees, with per-node diagnostics.

use cosmic_text::FontSystem;
use presentlib_diagram::{DiagramElement, DiagramElementKind};
use presentlib_ir::{
    ArrowHead, ConnectorRouting, Diagnostic, DiagnosticLevel, HAlign, Node, NodeKind, RichSpan,
    ShapeKind, Spacing, TemplatePackage, Theme, VAlign, Weight,
};
use presentlib_style::{Background, BorderStyle, ComputedStyle, StyledNode};
use taffy::prelude::*;

use crate::diagnostics::collect_math_diagnostics;
use crate::diagram::{
    DiagramOutput, DiagramOutputMode, DiagramProvider, DiagramRequest, load_diagram_source,
};
use crate::image::{
    ImageDimsCache, fit_css_object, probe_image, probe_image_dims, resolve_image_src_rect,
};
use crate::measure::{LayoutEnv, MeasureCtx, required_table_row_heights};
use crate::text::TextConstraints;
use crate::{LayoutNode, PlaceholderMatch, Rect, text};

/// Tolerance (pt) when comparing a node's rect against the slide canvas.
const SLIDE_BOUNDS_TOLERANCE_PT: f32 = 1.0;
/// Tolerance (pt) before text height is reported as overflowing its box.
const TEXT_OVERFLOW_TOLERANCE_PT: f32 = 2.5;
/// SmartArt corner radius (pt) used when the node's style sets none.
const SMARTART_DEFAULT_RADIUS_PT: f32 = 6.0;
/// Inner padding (pt) applied to every compiled diagram element.
const DIAGRAM_ELEMENT_PADDING_PT: f32 = 4.0;

/// Slide-wide state threaded through the recursive extraction of one node tree.
pub(crate) struct ExtractCtx<'a> {
    pub(crate) font_system: &'a mut FontSystem,
    pub(crate) slide_idx: usize,
    pub(crate) slide_w: f32,
    pub(crate) slide_h: f32,
    pub(crate) theme: &'a Theme,
    pub(crate) template_pkg: Option<&'a TemplatePackage>,
    pub(crate) slide_layout: Option<&'a str>,
    pub(crate) env: LayoutEnv<'a>,
    pub(crate) diagram_provider: Option<&'a dyn DiagramProvider>,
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
    let rect = resolved_rect(tree, node_id, styled, origin, cx);

    check_slide_bounds(cx, styled, rect);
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
    let effective_font_size = check_text_fit(cx, styled, text_layout);
    check_smartart(cx, styled, rect);
    warn_missing_assets(cx, styled);
    let table_row_heights_pt = check_table_fit(cx, styled, rect);

    // Warn on unrecognized LaTeX commands in <math> and inline <m> spans
    collect_math_diagnostics(&styled.node, cx.slide_idx, cx.diagnostics);
    if let NodeKind::Chart(spec) = &styled.node.kind
        && let Err(message) = spec.validate_native_features()
    {
        cx.diagnostic(
            styled,
            DiagnosticLevel::Error,
            format!("<chart>: {message}"),
        );
    }

    let (image_content_rect, image_src_rect) = image_geometry(cx, styled, rect, style.padding);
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
        children: extract_children(tree, node_id, styled, rect, cx),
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

/// Resolve CSS object geometry or the existing HTML fit/crop behavior.
fn image_geometry(
    cx: &mut ExtractCtx<'_>,
    styled: &StyledNode,
    rect: Rect,
    padding: Spacing,
) -> (Option<Rect>, Option<[f32; 4]>) {
    use presentlib_ir::{ImageFit, Length};
    use presentlib_style::ObjectFit;

    let NodeKind::Image { src, fit, crop } = &styled.node.kind else {
        return (None, None);
    };
    if styled.style.object_fit.is_some()
        || styled.style.object_position.is_some()
        || styled.style.clip_inset.is_some()
    {
        if let Some(dims) = probe_image_dims(src, cx.env.assets, cx.img_cache) {
            let bounds = Rect {
                x: rect.x + padding.left,
                y: rect.y + padding.top,
                width: (rect.width - padding.horizontal()).max(0.0),
                height: (rect.height - padding.vertical()).max(0.0),
            };
            let fit = styled.style.object_fit.unwrap_or(match fit {
                ImageFit::Contain => ObjectFit::Contain,
                ImageFit::Cover => ObjectFit::Cover,
                ImageFit::Stretch => ObjectFit::Fill,
            });
            let position = styled
                .style
                .object_position
                .unwrap_or([Length::Percent(50.0); 2]);
            let clip = if let Some(edges) = styled.style.clip_inset {
                let [top, right, bottom, left] = std::array::from_fn(|i| {
                    let base = if i % 2 == 0 { rect.height } else { rect.width };
                    edges[i].resolve_pt(Some(base)).unwrap_or_default()
                });
                Rect {
                    x: rect.x + left,
                    y: rect.y + top,
                    width: (rect.width - left - right).max(0.0),
                    height: (rect.height - top - bottom).max(0.0),
                }
            } else {
                rect
            };
            let (visible, crop) = fit_css_object(bounds, dims, *crop, fit, position, clip);
            return (Some(visible), crop);
        }
        cx.diagnostic(
            styled,
            DiagnosticLevel::Advisory,
            "CSS image fitting needs intrinsic image dimensions".into(),
        );
    }
    (
        None,
        resolve_image_src_rect(
            src,
            *fit,
            *crop,
            (rect.width, rect.height),
            cx.env.assets,
            cx.img_cache,
        ),
    )
}

/// Warn (`missing-asset:`) when an `<img>`, a background image, or a media source cannot be read
/// from the project. Inline `data:` URIs and URLs are never read, so they never warn.
fn warn_missing_assets(cx: &mut ExtractCtx<'_>, styled: &StyledNode) {
    let mut sources: Vec<(&str, &str)> = Vec::new();
    match &styled.node.kind {
        NodeKind::Image { src, .. } => sources.push(("image", src)),
        NodeKind::Media { src, poster, .. } => {
            sources.push(("media", src));
            if let Some(poster) = poster {
                sources.push(("poster image", poster));
            }
        }
        _ => {}
    }
    if let Some(bg) = &styled.style.background_image {
        sources.push(("background image", &bg.src));
    }
    for (what, src) in sources {
        if src.is_empty() || presentlib_ir::is_external_reference(src) {
            continue;
        }
        let error = match what {
            "media" | "poster image" => {
                (!cx.env.assets.exists(src)).then(|| format!("'{src}' is not in the project"))
            }
            _ => probe_image(src, cx.env.assets, cx.img_cache).error.clone(),
        };
        if let Some(error) = error {
            cx.warn(
                styled,
                format!("missing-asset: {what} '{src}' could not be read: {error}"),
            );
        }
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
        let attrs = &styled.node.attrs;
        let engine = attrs.get("engine").map_or("presentlib", String::as_str);
        let render = render_diagram(source, engine, styled, rect, cx);
        return match render {
            Ok(children) => children,
            Err(err)
                if !["engine", "src", "output"]
                    .iter()
                    .any(|key| attrs.contains_key(*key)) =>
            {
                cx.warn(styled, format!("<diagram> failed to compile: {err}"));
                Vec::new()
            }
            Err(err) => {
                cx.diagnostic(
                    styled,
                    DiagnosticLevel::Error,
                    format!("<diagram engine={engine:?}>: {err}"),
                );
                Vec::new()
            }
        };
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

fn render_diagram(
    inline: &str,
    engine: &str,
    styled: &StyledNode,
    rect: Rect,
    cx: &mut ExtractCtx<'_>,
) -> Result<Vec<LayoutNode>, String> {
    let attrs = &styled.node.attrs;
    let mode = parse_output_mode(attrs.get("output").map(String::as_str))?;
    let src = attrs.get("src").map(String::as_str);
    if engine == "drawio" && src.is_none() {
        return Err("draw.io requires src pointing to a local .drawio file".into());
    }
    let source = load_diagram_source(inline, src, cx.env.assets)?;
    if engine == "presentlib" {
        return compile_presentlib_diagram(&source, mode, styled, rect, cx.theme);
    }
    if !presentlib_ir::security::allows_external_diagrams() {
        return Err(
            "external diagram providers are disabled by the compiler security policy".into(),
        );
    }
    let provider = cx
        .diagram_provider
        .ok_or("external diagram providers require a configured CLI or Studio host")?;
    let rendered = provider.render(
        engine,
        &DiagramRequest {
            version: 1,
            source: &source,
            width_pt: rect.width,
            height_pt: rect.height,
            theme: cx.theme,
            output: mode,
        },
    )?;
    if let Some(warning) = rendered.warning {
        cx.warn(styled, format!("<diagram engine={engine:?}>: {warning}"));
    }
    provider_output_nodes(rendered.output, mode, styled, rect, cx.theme)
}

/// The `output` attribute of a `<diagram>`; absent means `auto`.
fn parse_output_mode(output: Option<&str>) -> Result<DiagramOutputMode, String> {
    match output {
        None | Some("auto") => Ok(DiagramOutputMode::Auto),
        Some("svg") => Ok(DiagramOutputMode::Svg),
        Some("native") => Ok(DiagramOutputMode::Native),
        Some(other) => Err(format!("unknown output {other:?}; use auto, svg or native")),
    }
}

/// Compile a diagram with the built-in Presentlib engine, which only supplies native shapes.
fn compile_presentlib_diagram(
    source: &str,
    mode: DiagramOutputMode,
    styled: &StyledNode,
    rect: Rect,
    theme: &Theme,
) -> Result<Vec<LayoutNode>, String> {
    if mode == DiagramOutputMode::Svg {
        return Err("the Presentlib provider supplies native shapes; use output=\"native\"".into());
    }
    presentlib_diagram::compile_diagram(source, rect.width, rect.height, theme)
        .map(|elements| {
            elements
                .into_iter()
                .map(|el| diagram_element_to_layout_node(el, rect, &styled.style, theme))
                .collect()
        })
        .map_err(|err| err.to_string())
}

/// Convert an external provider's output into layout nodes, honoring the requested `mode`.
fn provider_output_nodes(
    output: DiagramOutput,
    mode: DiagramOutputMode,
    styled: &StyledNode,
    rect: Rect,
    theme: &Theme,
) -> Result<Vec<LayoutNode>, String> {
    match output {
        DiagramOutput::Native {
            width,
            height,
            elements,
        } if mode != DiagramOutputMode::Svg => {
            let (fit, scale) = fit_diagram(rect, width, height)?;
            Ok(elements
                .into_iter()
                .map(|mut el| {
                    scale_element(&mut el, scale);
                    diagram_element_to_layout_node(el, fit, &styled.style, theme)
                })
                .collect())
        }
        DiagramOutput::Image {
            width,
            height,
            svg,
            png,
        } if mode == DiagramOutputMode::Auto
            || (mode == DiagramOutputMode::Svg && svg.is_some()) =>
        {
            let (fit, _) = fit_diagram(rect, width, height)?;
            Ok(vec![LayoutNode::leaf(
                fit,
                diagram_image_node(svg, &png),
                ComputedStyle::root_default(theme),
                0.0,
            )])
        }
        _ => Err(format!("provider cannot supply output={mode:?}")),
    }
}

/// Scale a provider's native element (geometry, text and connector paths) by `scale`.
fn scale_element(el: &mut DiagramElement, scale: f32) {
    el.x *= scale;
    el.y *= scale;
    el.width *= scale;
    el.height *= scale;
    el.font_size *= scale;
    el.border_width *= scale;
    if let Some((x, y, tx, ty)) = el.connector_points.as_mut() {
        *x *= scale;
        *y *= scale;
        *tx *= scale;
        *ty *= scale;
    }
    if let Some(route) = el.connector_route.as_mut() {
        for (x, y) in route.points.iter_mut().chain(route.label_at.iter_mut()) {
            *x *= scale;
            *y *= scale;
        }
    }
}

/// A rendered diagram as one node. Keeps both representations in the layout so all outputs
/// share the same artifact: the SVG when there is one (PNG as fallback), else the raster.
fn diagram_image_node(svg: Option<String>, png: &[u8]) -> Node {
    let png = presentlib_ir::text::base64_encode(png);
    if let Some(raw_svg) = svg {
        let mut node = Node::new(
            "diagram-vector",
            NodeKind::Svg {
                raw_svg,
                view_box: None,
            },
        );
        node.attrs.insert("fallback-png".into(), png);
        node
    } else {
        Node::new(
            "diagram-raster",
            NodeKind::Image {
                src: format!("data:image/png;base64,{png}"),
                fit: presentlib_ir::ImageFit::Contain,
                crop: None,
            },
        )
    }
}

fn fit_diagram(rect: Rect, width: f32, height: f32) -> Result<(Rect, f32), String> {
    if !width.is_finite() || !height.is_finite() || width <= 0.0 || height <= 0.0 {
        return Err("invalid diagram viewport".into());
    }
    let scale = (rect.width / width).min(rect.height / height);
    if !scale.is_finite() || scale <= 0.0 {
        return Err("diagram needs a positive layout box".into());
    }
    let (width, height) = (width * scale, height * scale);
    Ok((
        Rect {
            x: rect.x + (rect.width - width) * 0.5,
            y: rect.y + (rect.height - height) * 0.5,
            width,
            height,
        },
        scale,
    ))
}

fn diagram_element_to_layout_node(
    el: DiagramElement,
    parent_rect: Rect,
    parent_style: &ComputedStyle,
    theme: &Theme,
) -> LayoutNode {
    let mut style = diagram_style(&el, parent_style, theme);
    let rect = Rect {
        x: parent_rect.x + el.x,
        y: parent_rect.y + el.y,
        width: el.width,
        height: el.height,
    };

    let (node, connector_points, connector_route) = match el.kind {
        DiagramElementKind::Box => (
            Node::new("box", NodeKind::Box { children: vec![] }),
            None,
            None,
        ),
        DiagramElementKind::Shape { shape, label, bold } => (
            diagram_shape_node(shape, label, bold, &mut style),
            None,
            None,
        ),
        DiagramElementKind::Connector {
            routing,
            arrow,
            label,
        } => (
            diagram_connector_node(routing, arrow, label, el.dashed),
            el.connector_points
                .map(|points| offset_points(points, parent_rect)),
            el.connector_route
                .map(|route| route.translated(parent_rect.x, parent_rect.y)),
        ),
    };

    let mut laid = LayoutNode::leaf(rect, node, style, el.font_size);
    laid.connector_points = connector_points;
    laid.connector_route = connector_route;
    laid
}

/// Centered, padded style shared by every compiled diagram element.
fn diagram_style(
    el: &DiagramElement,
    parent_style: &ComputedStyle,
    theme: &Theme,
) -> ComputedStyle {
    let mut style = ComputedStyle::root_default(theme);
    style.font_family = parent_style.font_family.clone();
    style.font_size = el.font_size;
    style.color = el.text_color;
    style.text_align = HAlign::Center;
    style.vertical_align = VAlign::Middle;
    style.padding = Spacing::all(DIAGRAM_ELEMENT_PADDING_PT);
    style.background = el.bg.map(Background::Solid);
    if let Some(border) = el.border {
        style.border_color = Some(border);
        style.border_width = el.border_width;
        style.border_style = if el.dashed {
            BorderStyle::Dashed
        } else {
            BorderStyle::Solid
        };
    }
    style
}

/// A labelled preset shape; bold labels (group titles) are top-aligned.
fn diagram_shape_node(
    shape: ShapeKind,
    label: Option<String>,
    bold: bool,
    style: &mut ComputedStyle,
) -> Node {
    if bold {
        style.font_weight = Weight::Bold;
        style.vertical_align = VAlign::Top;
    }
    let label = label.map(|text| {
        vec![vec![RichSpan {
            text,
            bold: bold.then_some(true),
            ..Default::default()
        }]]
    });
    Node::new("shape", NodeKind::Shape { shape, label })
}

/// A connector whose endpoints are fixed coordinates rather than node references.
fn diagram_connector_node(
    routing: ConnectorRouting,
    arrow: ArrowHead,
    label: Option<String>,
    dashed: bool,
) -> Node {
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
            dashed,
            label,
        },
    )
}

fn offset_points((x1, y1, x2, y2): (f32, f32, f32, f32), origin: Rect) -> (f32, f32, f32, f32) {
    (origin.x + x1, origin.y + y1, origin.x + x2, origin.y + y2)
}

/// Bounds check against the slide canvas; connectors resolve coordinates post-layout.
fn check_slide_bounds(cx: &mut ExtractCtx<'_>, styled: &StyledNode, rect: Rect) {
    let tol = SLIDE_BOUNDS_TOLERANCE_PT;
    if !matches!(styled.node.tag.as_str(), "slide" | "layout")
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

/// Measure native table row minima using the actual resolved frame width.
fn check_table_fit(cx: &mut ExtractCtx<'_>, styled: &StyledNode, rect: Rect) -> Vec<f32> {
    let NodeKind::Table {
        rows, col_widths, ..
    } = &styled.node.kind
    else {
        return Vec::new();
    };
    let heights = required_table_row_heights(
        cx.font_system,
        &styled.style,
        rows,
        col_widths,
        rect.width,
        cx.env.resolver,
    );
    let required: f32 = heights.iter().sum();
    if required > rect.height + TEXT_OVERFLOW_TOLERANCE_PT {
        cx.warn(
            styled,
            format!(
                "<table> rows overflow box vertically (needs {required:.1}pt, has {:.1}pt)",
                rect.height
            ),
        );
    }
    heights
}

/// Text overflow check and autofit. Returns the effective font size for the node.
fn check_text_fit(cx: &mut ExtractCtx<'_>, styled: &StyledNode, layout: &Layout) -> f32 {
    let mut effective_font_size = styled.style.font_size;
    let flow = presentlib_ir::native_text::TextFlow::from_attrs(&styled.node.attrs);
    let native_flow =
        flow.columns > 1 || flow.rotation.is_some() || flow.margin != 0.0 || flow.indent != 0.0;
    let list_rows;
    let (paragraphs, wrap, autofit) = match &styled.node.kind {
        NodeKind::Text {
            paragraphs,
            wrap,
            autofit,
            ..
        } => (paragraphs, *wrap, *autofit),
        NodeKind::Shape {
            label: Some(label), ..
        } if native_flow => (
            label,
            styled
                .style
                .white_space
                .is_none_or(presentlib_style::WhiteSpace::wraps),
            false,
        ),
        NodeKind::Bullets { items, .. } if native_flow => {
            let mut flat = Vec::new();
            presentlib_ir::text::flatten_bullets(items, 0, &mut flat);
            list_rows = flat.into_iter().map(|(_, spans)| spans.to_vec()).collect();
            (&list_rows, true, false)
        }
        _ => return effective_font_size,
    };
    let body_w = (layout.size.width - layout.padding.left - layout.padding.right).max(1.0);
    let body_h = (layout.size.height - layout.padding.top - layout.padding.bottom).max(1.0);
    let (body_w, inner_h) = if flow.rotation.is_some() {
        (body_h, body_w)
    } else {
        (body_w, body_h)
    };
    let column_w = flow.column_width(body_w);
    if column_w <= 0.0 {
        cx.warn(
            styled,
            format!(
                "<{}> paragraph margins and column gaps leave no space for text",
                styled.node.tag
            ),
        );
    }
    let inner_w = (column_w - flow.indent.max(0.0)).max(1.0);
    let bounds = text::TextFitBounds {
        width: inner_w,
        height: inner_h,
        columns: flow.columns,
        wrap,
    };
    if autofit {
        effective_font_size = text::autofit_columns(
            cx.font_system,
            paragraphs,
            &styled.style,
            &bounds,
            cx.env.resolver,
        );
    }
    {
        let (req_w, req_h) = text::measure_paragraphs(
            cx.font_system,
            paragraphs,
            &styled.style,
            TextConstraints {
                font_size_override: Some(effective_font_size),
                max_width_pt: Some(inner_w),
                wrap,
            },
            cx.env.resolver,
        );
        if req_w > inner_w + TEXT_OVERFLOW_TOLERANCE_PT {
            let message = format!(
                "<{}> text overflows box horizontally (needs {:.1}pt, has {:.1}pt)",
                styled.node.tag, req_w, inner_w
            );
            cx.warn(styled, message);
        }
        let available_height = bounds.available_height(&styled.style, effective_font_size);
        if req_h > available_height + TEXT_OVERFLOW_TOLERANCE_PT {
            let message = format!(
                "<{}> text overflows box vertically (needs {:.1}pt, has {:.1}pt)",
                styled.node.tag, req_h, available_height
            );
            cx.warn(styled, message);
        }
    }
    effective_font_size
}

fn smartart_style_ctx(style: &ComputedStyle) -> presentlib_smartart::SmartArtStyleCtx {
    let border_radius_pt = if style.border_radius > 0.0 {
        style.border_radius
    } else {
        SMARTART_DEFAULT_RADIUS_PT
    };
    let gap_pt = [style.column_gap, style.row_gap]
        .into_iter()
        .find(|gap| *gap > 0.0);
    presentlib_smartart::SmartArtStyleCtx {
        font_family: style.font_family.clone(),
        font_size_pt: style.font_size,
        text_color: style.color,
        border_radius_pt,
        gap_pt,
    }
}

/// SmartArt internal autofit and constraint linting.
fn check_smartart(cx: &mut ExtractCtx<'_>, styled: &StyledNode, rect: Rect) {
    let NodeKind::SmartArt(spec) = &styled.node.kind else {
        return;
    };
    let style_ctx = smartart_style_ctx(&styled.style);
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

#[cfg(test)]
mod tests {
    use super::*;
    use presentlib_ir::ConnectorRoute;

    #[test]
    fn diagram_connector_route_is_offset_by_the_parent_rect() {
        let theme = Theme::default_theme();
        let parent_style = ComputedStyle::root_default(&theme);
        let route = ConnectorRoute {
            points: vec![(1.0, 2.0), (5.0, 2.0), (5.0, 9.0)],
            label_at: Some((5.0, 4.0)),
        };
        let el = DiagramElement {
            x: 1.0,
            y: 2.0,
            width: 4.0,
            height: 7.0,
            kind: DiagramElementKind::Connector {
                routing: ConnectorRouting::Straight,
                arrow: ArrowHead::End,
                label: None,
            },
            bg: None,
            border: None,
            border_width: 1.0,
            dashed: false,
            text_color: presentlib_ir::Color::BLACK,
            font_size: 10.0,
            connector_points: Some((1.0, 2.0, 5.0, 9.0)),
            connector_route: Some(route),
        };
        let parent = Rect {
            x: 100.0,
            y: 200.0,
            width: 50.0,
            height: 50.0,
        };
        let ln = diagram_element_to_layout_node(el, parent, &parent_style, &theme);
        let route = ln.connector_route.expect("route kept");
        assert_eq!(
            route.points,
            vec![(101.0, 202.0), (105.0, 202.0), (105.0, 209.0)]
        );
        assert_eq!(route.label_at, Some((105.0, 204.0)));
        assert_eq!(ln.connector_points, Some((101.0, 202.0, 105.0, 209.0)));
    }
}
