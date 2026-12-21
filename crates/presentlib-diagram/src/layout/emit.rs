//! Theme palette and emission of subgraph frames, node shapes and edge connectors.

use presentlib_ir::{Color, ConnectorRoute, ConnectorRouting, ShapeKind, Theme};

use super::Rect;
use super::placement::FitTransform;
use super::routing::{Geometry, RoutedEdge, bounds};
use crate::flowchart::FlowGraph;
use crate::{DiagramElement, DiagramElementKind};

/// Theme colours used by flowchart elements.
pub(super) struct Palette {
    primary: Color,
    surface: Color,
    border: Color,
    text: Color,
    muted: Color,
}

impl Palette {
    pub(super) fn from_theme(theme: &Theme) -> Self {
        Self {
            primary: theme
                .resolve_color("primary")
                .unwrap_or(Color::DEFAULT_PRIMARY),
            surface: theme
                .resolve_color("surface")
                .unwrap_or(Color::rgb(244, 244, 244)),
            border: theme
                .resolve_color("border")
                .unwrap_or(Color::DEFAULT_BORDER),
            text: theme.resolve_color("text").unwrap_or(Color::DEFAULT_TEXT),
            muted: theme.resolve_color("muted").unwrap_or(Color::DEFAULT_MUTED),
        }
    }
}

pub(super) struct EmitContext<'a> {
    pub(super) fit: &'a FitTransform,
    pub(super) palette: &'a Palette,
    pub(super) font_size: f32,
    pub(super) theme: &'a Theme,
}

/// Subgraph frames, emitted first so they render behind their nodes.
pub(super) fn emit_subgraphs(
    graph: &FlowGraph,
    sg_rects: &[Option<Rect>],
    geometry: &Geometry,
    ctx: &EmitContext<'_>,
    elements: &mut Vec<DiagramElement>,
) {
    let Palette {
        surface,
        border,
        muted,
        ..
    } = *ctx.palette;
    for (sg_idx, sg) in graph.subgraphs.iter().enumerate() {
        if let Some((x0, y0, x1, y1)) = sg_rects[sg_idx] {
            let (x, y, w, h) = ctx.fit.map_rect((x0, y0, x1 - x0, y1 - y0));
            elements.push(DiagramElement {
                x,
                y,
                width: w,
                height: h,
                kind: DiagramElementKind::Shape {
                    shape: ShapeKind::Rounded,
                    label: None,
                    bold: false,
                },
                bg: Some(Color::rgba(surface.r, surface.g, surface.b, 0.85)),
                border: Some(border),
                border_width: 1.0,
                dashed: true,
                text_color: muted,
                font_size: (ctx.font_size - 1.0).max(8.0),
                connector_points: None,
                connector_route: None,
            });
            let font_size = (ctx.font_size - 1.0).max(8.0);
            let band_height = (font_size + 8.0).min(h);
            let (left, right) = title_interval((x, y, w, band_height), geometry, ctx.fit);
            let width = right - left;
            let size = font_size
                .min(((width - 8.0) / (sg.title.chars().count() as f32 * 0.62).max(1.0)).max(6.0));
            elements.push(DiagramElement {
                x: left,
                y,
                width,
                height: band_height,
                kind: DiagramElementKind::Shape {
                    shape: ShapeKind::Rect,
                    label: Some(sg.title.clone()),
                    bold: true,
                },
                bg: None,
                border: None,
                border_width: 0.0,
                dashed: false,
                text_color: muted,
                font_size: size,
                connector_points: None,
                connector_route: None,
            });
        }
    }
}

/// Find a clear horizontal interval in the title band, excluding routed edges.
fn title_interval((x, y, w, h): Rect, geometry: &Geometry, fit: &FitTransform) -> (f32, f32) {
    let mut occupied = Vec::new();
    for edge in &geometry.edges {
        for segment in edge.points.windows(2) {
            let (ax, ay) = fit.map_point(segment[0]);
            let (bx, by) = fit.map_point(segment[1]);
            if ay.max(by) < y || ay.min(by) > y + h {
                continue;
            }
            let left = (ax.min(bx) - 2.0).max(x);
            let right = (ax.max(bx) + 2.0).min(x + w);
            if left < right {
                occupied.push((left, right));
            }
        }
    }
    occupied.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut best = (x, x);
    let mut cursor = x;
    for (left, right) in occupied.into_iter().chain([(x + w, x + w)]) {
        if left - cursor > best.1 - best.0 {
            best = (cursor, left);
        }
        cursor = cursor.max(right);
    }
    if best.1 - best.0 >= 10.0 {
        best
    } else {
        (x, x + w)
    }
}

fn resolve_color(theme: &Theme, value: &str) -> Option<Color> {
    theme.resolve_color(value).or_else(|| {
        let color: svgtypes::Color = value.parse().ok()?;
        Some(Color::rgba(
            color.red,
            color.green,
            color.blue,
            f32::from(color.alpha) / 255.0,
        ))
    })
}

/// Node shapes.
pub(super) fn emit_nodes(
    graph: &FlowGraph,
    raw_rects: &[Rect],
    ctx: &EmitContext<'_>,
    elements: &mut Vec<DiagramElement>,
) {
    for (idx, nd) in graph.nodes.iter().enumerate() {
        let (x, y, w, h) = ctx.fit.map_rect(raw_rects[idx]);
        let default_bg = if nd.shape == ShapeKind::Diamond {
            ctx.theme
                .resolve_color("primary_light")
                .unwrap_or(ctx.palette.surface)
        } else {
            ctx.palette.surface
        };
        elements.push(DiagramElement {
            x,
            y,
            width: w,
            height: h,
            kind: DiagramElementKind::Shape {
                shape: nd.shape,
                label: Some(nd.label.clone()),
                bold: false,
            },
            bg: Some(
                nd.style
                    .fill
                    .as_deref()
                    .and_then(|value| resolve_color(ctx.theme, value))
                    .unwrap_or(default_bg),
            )
            .filter(|color| color.a > 0.0),
            border: Some(
                nd.style
                    .stroke
                    .as_deref()
                    .and_then(|value| resolve_color(ctx.theme, value))
                    .unwrap_or(ctx.palette.primary),
            ),
            border_width: 1.25,
            dashed: false,
            text_color: nd
                .style
                .color
                .as_deref()
                .and_then(|value| resolve_color(ctx.theme, value))
                .unwrap_or(ctx.palette.text),
            font_size: ctx.font_size,
            connector_points: None,
            connector_route: None,
        });
    }
}

/// One connector per routed edge, in flowchart order. Every edge carries its route, so the
/// renderers never choose a path of their own.
pub(super) fn emit_connectors(
    graph: &FlowGraph,
    geometry: &Geometry,
    ctx: &EmitContext<'_>,
    elements: &mut Vec<DiagramElement>,
) {
    let mut routed: Vec<&RoutedEdge> = geometry.edges.iter().collect();
    routed.sort_by_key(|r| r.edge);
    for r in routed {
        let e = &graph.edges[r.edge];
        let points: Vec<(f32, f32)> = r.points.iter().map(|&p| ctx.fit.map_point(p)).collect();
        let (Some(&(x1, y1)), Some(&(x2, y2))) = (points.first(), points.last()) else {
            continue;
        };
        let (bx, by, bw, bh) = bounds(&points);
        let routing = if points.len() == 2 {
            ConnectorRouting::Straight
        } else {
            ConnectorRouting::Elbow
        };
        let label_at = r.label.as_ref().map(|l| ctx.fit.map_point(l.at));
        elements.push(DiagramElement {
            x: bx,
            y: by,
            width: bw.max(1.0),
            height: bh.max(1.0),
            kind: DiagramElementKind::Connector {
                routing,
                arrow: e.arrow,
                label: e.label.clone(),
            },
            bg: None,
            border: Some(ctx.palette.muted),
            border_width: if e.thick { 2.2 } else { 1.3 },
            dashed: e.dashed,
            text_color: ctx.palette.text,
            font_size: (ctx.font_size - 1.5).max(8.0),
            connector_points: Some((x1, y1, x2, y2)),
            connector_route: Some(ConnectorRoute { points, label_at }),
        });
    }
}
