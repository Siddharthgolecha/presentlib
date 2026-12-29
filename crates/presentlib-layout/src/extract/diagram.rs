//! Compiling `<diagram>` nodes into native layout children or a single rendered image.

use presentlib_diagram::{DiagramElement, DiagramElementKind};
use presentlib_ir::{
    ArrowHead, ConnectorRouting, DiagnosticLevel, HAlign, Node, NodeKind, RichSpan, ShapeKind,
    Spacing, Theme, VAlign, Weight,
};
use presentlib_style::{Background, BorderStyle, ComputedStyle, StyledNode};

use super::ExtractCtx;
use crate::diagram::{DiagramOutput, DiagramOutputMode, DiagramRequest, load_diagram_source};
use crate::{LayoutNode, Rect};

/// Inner padding (pt) applied to every compiled diagram element.
const DIAGRAM_ELEMENT_PADDING_PT: f32 = 4.0;

/// Layout children of a `<diagram>`; compile failures become diagnostics and yield no children.
pub(super) fn diagram_children(
    source: &str,
    styled: &StyledNode,
    rect: Rect,
    cx: &mut ExtractCtx<'_>,
) -> Vec<LayoutNode> {
    let attrs = &styled.node.attrs;
    let engine = attrs.get("engine").map_or("presentlib", String::as_str);
    match render_diagram(source, engine, styled, rect, cx) {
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
    }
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
        return compile_presentlib_diagram(&source, mode, styled, rect, cx);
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
    cx: &mut ExtractCtx<'_>,
) -> Result<Vec<LayoutNode>, String> {
    if mode == DiagramOutputMode::Svg {
        return Err("the Presentlib provider supplies native shapes; use output=\"native\"".into());
    }
    let theme = cx.theme;
    presentlib_diagram::compile_diagram_with_warnings(
        source,
        rect.width,
        rect.height,
        theme,
        |warning| {
            cx.diagnostic(
                styled,
                DiagnosticLevel::Advisory,
                format!("<diagram>: {warning}"),
            );
        },
    )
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
    let padding = if el.font_size < 8.0 {
        el.font_size * 0.35
    } else {
        DIAGRAM_ELEMENT_PADDING_PT
    };
    style.padding = Spacing::all(padding);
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
            from_site: None,
            to_site: None,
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
