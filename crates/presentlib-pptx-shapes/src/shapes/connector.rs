//! Connector lines between nodes, with arrow heads and an optional midpoint label.

use presentlib_ir::units::{EMU_PER_PT, pt_to_emu, pt_to_hundredths};
use presentlib_ir::{ArrowHead, Color, ConnectorRoute, ConnectorRouting};
use presentlib_layout::{LayoutNode, Rect};
use presentlib_xml::El;

use presentlib_pptx_core::drawingml::{RECT_GEOM, color_xml, node_name, object_properties};
use presentlib_pptx_core::{Connection, SlideEmitter};

/// Default connector stroke width (pt).
const CONNECTOR_DEFAULT_STROKE_PT: f32 = 1.5;
/// Connector colour used when neither the node nor the theme provides one.
const CONNECTOR_FALLBACK_COLOR: Color = Color::rgb(51, 51, 51);
/// Largest font size (pt) used for connector labels.
const CONNECTOR_LABEL_MAX_FONT_PT: f32 = 10.5;
/// Connector label box height (pt).
const CONNECTOR_LABEL_HEIGHT_PT: f32 = 16.0;
/// Approximate glyph width (pt) used to size connector label boxes.
const CONNECTOR_LABEL_CHAR_WIDTH_PT: f32 = 6.5;
/// Horizontal padding (pt) added to connector label boxes.
const CONNECTOR_LABEL_PADDING_PT: f32 = 10.0;
/// Minimum connector label box width (pt).
const CONNECTOR_LABEL_MIN_WIDTH_PT: f32 = 28.0;

/// A connector node's presentation.
pub struct ConnectorSpec<'a> {
    pub routing: ConnectorRouting,
    pub arrow: ArrowHead,
    pub dashed: bool,
    pub label: Option<&'a str>,
    pub start: Option<Connection>,
    pub end: Option<Connection>,
}

fn connector_prst(routing: ConnectorRouting) -> &'static str {
    match routing {
        ConnectorRouting::Straight => "straightConnector1",
        ConnectorRouting::Elbow => "bentConnector3",
        ConnectorRouting::Curved => "curvedConnector3",
    }
}

fn arrow_end(tag: &'static str, end: presentlib_ir::native_shape::LineEnd<'_>) -> El {
    let el = El::new(tag).attr("type", end.kind);
    if end.kind == "none" {
        el
    } else {
        el.attr("w", end.width).attr("len", end.length)
    }
}

/// What every connector emitter needs: the shape id, its node, presentation and resolved colour.
struct ConnectorDraw<'a> {
    id: u32,
    ln: &'a LayoutNode,
    spec: &'a ConnectorSpec<'a>,
    color: Color,
}

impl ConnectorDraw<'_> {
    /// The `<a:ln>` stroke shared by straight and routed connectors.
    fn line(&self) -> El {
        let stroke_pt = if self.ln.style.border_width > 0.0 {
            self.ln.style.border_width
        } else {
            CONNECTOR_DEFAULT_STROKE_PT
        };
        let attrs = &self.ln.node.attrs;
        let cap = match attrs.get("line-cap").map(String::as_str) {
            Some("butt") => Some("flat"),
            Some("round") => Some("rnd"),
            Some("square") => Some("sq"),
            _ => None,
        };
        let join = match attrs.get("line-join").map(String::as_str) {
            Some("round") => Some("a:round"),
            Some("bevel") => Some("a:bevel"),
            Some("miter") => Some("a:miter"),
            _ => None,
        };
        El::new("a:ln")
            .attr("w", pt_to_emu(stroke_pt))
            .attr_opt("cap", cap)
            .child(El::new("a:solidFill").raw(color_xml(self.color, self.ln.style.opacity)))
            .child_opt(
                self.spec
                    .dashed
                    .then(|| El::new("a:prstDash").attr("val", "dash")),
            )
            .child_opt(join.map(El::new))
            .child(arrow_end(
                "a:headEnd",
                presentlib_ir::native_shape::LineEnd::from_attrs(
                    attrs,
                    "start",
                    matches!(self.spec.arrow, ArrowHead::Start | ArrowHead::Both),
                ),
            ))
            .child(arrow_end(
                "a:tailEnd",
                presentlib_ir::native_shape::LineEnd::from_attrs(
                    attrs,
                    "end",
                    matches!(self.spec.arrow, ArrowHead::End | ArrowHead::Both),
                ),
            ))
    }
}

/// Smallest and largest coordinates of a route, as `(min_x, min_y, max_x, max_y)`.
fn route_bounds(points: &[(f32, f32)]) -> (f32, f32, f32, f32) {
    let xs = || points.iter().map(|p| p.0);
    let ys = || points.iter().map(|p| p.1);
    (
        xs().fold(f32::INFINITY, f32::min),
        ys().fold(f32::INFINITY, f32::min),
        xs().fold(f32::NEG_INFINITY, f32::max),
        ys().fold(f32::NEG_INFINITY, f32::max),
    )
}

/// The open `<a:path>` of a route, with points relative to the route's top-left corner.
fn route_path(points: &[(f32, f32)], (min_x, min_y): (f32, f32), (cx, cy): (i64, i64)) -> El {
    let mut path = El::new("a:path")
        .attr("w", cx)
        .attr("h", cy)
        .attr("fill", "none");
    for (i, &(px, py)) in points.iter().enumerate() {
        let tag = if i == 0 { "a:moveTo" } else { "a:lnTo" };
        path = path.child(
            El::new(tag).child(
                El::new("a:pt")
                    .attr("x", pt_to_emu(px - min_x))
                    .attr("y", pt_to_emu(py - min_y)),
            ),
        );
    }
    path
}

fn custom_geometry(path: El) -> El {
    El::new("a:custGeom")
        .child(El::new("a:avLst"))
        .child(El::new("a:gdLst"))
        .child(El::new("a:ahLst"))
        .child(El::new("a:cxnLst"))
        .child(
            El::new("a:rect")
                .attr("l", 0)
                .attr("t", 0)
                .attr("r", "r")
                .attr("b", "b"),
        )
        .child(El::new("a:pathLst").child(path))
}

/// A multi-point route as a freeform line: `<p:sp>` with an open `<a:custGeom>` path and no fill.
fn emit_route_shape(em: &mut SlideEmitter<'_>, draw: &ConnectorDraw<'_>, route: &ConnectorRoute) {
    let (min_x, min_y, max_x, max_y) = route_bounds(&route.points);
    let extent = (pt_to_emu(max_x - min_x), pt_to_emu(max_y - min_y));
    let path = route_path(&route.points, (min_x, min_y), extent);
    let sp_pr = El::new("p:spPr")
        .child(
            El::new("a:xfrm")
                .child(
                    El::new("a:off")
                        .attr("x", pt_to_emu(min_x))
                        .attr("y", pt_to_emu(min_y)),
                )
                .child(El::new("a:ext").attr("cx", extent.0).attr("cy", extent.1)),
        )
        .child(custom_geometry(path))
        .child(El::new("a:noFill"))
        .child(draw.line());
    let sp = El::new("p:sp")
        .child(
            El::new("p:nvSpPr")
                .child(object_properties(
                    draw.id,
                    node_name(draw.ln, "connector"),
                    &draw.ln.node,
                ))
                .child(El::new("p:cNvSpPr"))
                .child(El::new("p:nvPr")),
        )
        .child(sp_pr);
    em.out.push_str(&sp.to_xml());
}

pub fn emit_connector_shape(
    em: &mut SlideEmitter<'_>,
    id: u32,
    ln: &LayoutNode,
    spec: &ConnectorSpec<'_>,
) {
    let pts =
        ln.connector_points
            .unwrap_or((ln.rect.x, ln.rect.y, ln.rect.x + ln.rect.width, ln.rect.y));
    let draw = ConnectorDraw {
        id,
        ln,
        spec,
        color: connector_color(em, ln),
    };
    let geometry = if ln.connector_route.is_none()
        || spec.start.is_some()
        || spec.end.is_some()
        || ln.node.attrs.contains_key("elbow-bend")
    {
        native_geometry(ln.connector_route.as_ref(), spec.routing)
    } else {
        None
    };

    if let Some(route) = ln.connector_route.as_ref().filter(|r| r.points.len() >= 2)
        && geometry.is_none()
    {
        emit_route_shape(em, &draw, route);
    } else {
        emit_native_connector_shape(em, &draw, pts, geometry);
    }

    if let Some(lbl) = spec.label
        && !lbl.trim().is_empty()
    {
        let midpoint = ln
            .connector_route
            .as_ref()
            .and_then(ConnectorRoute::label_position)
            .unwrap_or(((pts.0 + pts.2) * 0.5, (pts.1 + pts.3) * 0.5));
        emit_connector_label(em, &draw, lbl, midpoint);
    }
}

fn emit_native_connector_shape(
    em: &mut SlideEmitter<'_>,
    draw: &ConnectorDraw<'_>,
    (x1, y1, x2, y2): (f32, f32, f32, f32),
    geometry: Option<NativeGeometry>,
) {
    let geometry =
        geometry.unwrap_or_else(|| NativeGeometry::new(connector_prst(draw.spec.routing), None));
    let NativeGeometry {
        preset,
        adjustment,
        vertical,
    } = geometry;
    let (w, h) = ((x2 - x1).abs(), (y2 - y1).abs());
    let (w, h, flip_h, flip_v) = if vertical {
        (h, w, y2 < y1, x2 > x1)
    } else {
        (w, h, x2 < x1, y2 < y1)
    };
    let x = (x1 + x2 - w) / 2.0;
    let y = (y1 + y2 - h) / 2.0;
    let xfrm = El::new("a:xfrm")
        .attr_opt("rot", vertical.then_some(5_400_000))
        .attr_opt("flipH", flip_h.then_some(1))
        .attr_opt("flipV", flip_v.then_some(1))
        .child(
            El::new("a:off")
                .attr("x", pt_to_emu(x))
                .attr("y", pt_to_emu(y)),
        )
        .child(
            El::new("a:ext")
                .attr("cx", pt_to_emu(w))
                .attr("cy", pt_to_emu(h)),
        );
    let sp_pr = El::new("p:spPr")
        .child(xfrm)
        .child(
            El::new("a:prstGeom")
                .attr("prst", preset)
                .child(El::new("a:avLst").child_opt(adjustment.map(|value| {
                    El::new("a:gd")
                        .attr("name", "adj1")
                        .attr("fmla", format!("val {value}"))
                }))),
        )
        .child(draw.line());
    let cxn_sp = El::new("p:cxnSp")
        .child(
            El::new("p:nvCxnSpPr")
                .child(object_properties(
                    draw.id,
                    node_name(draw.ln, "connector"),
                    &draw.ln.node,
                ))
                .child(
                    El::new("p:cNvCxnSpPr")
                        .child_opt(draw.spec.start.map(|connection| {
                            El::new("a:stCxn")
                                .attr("id", connection.id)
                                .attr("idx", connection.site)
                        }))
                        .child_opt(draw.spec.end.map(|connection| {
                            El::new("a:endCxn")
                                .attr("id", connection.id)
                                .attr("idx", connection.site)
                        })),
                )
                .child(El::new("p:nvPr")),
        )
        .child(sp_pr);
    em.out.push_str(&cxn_sp.to_xml());
}

pub(crate) fn connector_can_attach(
    route: Option<&ConnectorRoute>,
    routing: ConnectorRouting,
) -> bool {
    native_geometry(route, routing).is_some()
}

struct NativeGeometry {
    preset: &'static str,
    adjustment: Option<i32>,
    vertical: bool,
}

impl NativeGeometry {
    fn new(preset: &'static str, adjustment: Option<i32>) -> Self {
        Self {
            preset,
            adjustment,
            vertical: false,
        }
    }

    fn vertical(preset: &'static str, adjustment: Option<i32>) -> Self {
        Self {
            preset,
            adjustment,
            vertical: true,
        }
    }
}

fn native_geometry(
    route: Option<&ConnectorRoute>,
    routing: ConnectorRouting,
) -> Option<NativeGeometry> {
    let Some(route) = route.filter(|route| route.points.len() >= 2) else {
        return Some(NativeGeometry::new(connector_prst(routing), None));
    };
    let near = |a: f32, b: f32| (a - b).abs() <= 0.01;
    let adjustment = |x1: f32, x2: f32, bend: f32| {
        let fraction = (bend - x1) / (x2 - x1);
        (0.0..=1.0)
            .contains(&fraction)
            .then(|| (fraction * presentlib_ir::units::OOXML_PCT_UNITS).round() as i32)
    };
    match (routing, route.points.as_slice()) {
        // 2-point straight connector.
        (ConnectorRouting::Straight, [_, _]) => {
            Some(NativeGeometry::new("straightConnector1", None))
        }
        // 3-point elbow connector with 1 right-angle bend:
        // (x1,y1) -> (x2,y1) -> (x2,y2): horizontal then vertical -> bentConnector2.
        // (x1,y1) -> (x1,y2) -> (x2,y2): vertical then horizontal -> bentConnector3 with adj1 = 0.
        (ConnectorRouting::Elbow, [(x1, y1), (bx, by), (x2, y2)]) => {
            if near(*bx, *x2) && near(*by, *y1) {
                Some(NativeGeometry::new("bentConnector2", None))
            } else if near(*bx, *x1) && near(*by, *y2) {
                Some(NativeGeometry::vertical("bentConnector2", None))
            } else {
                None
            }
        }
        // 4-point elbow connector with 2 bends (horizontal -> vertical -> horizontal):
        // (x1,y1) -> (bx1,y1) -> (bx1,y2) -> (x2,y2) -> bentConnector3 with calculated adj1 fraction.
        (ConnectorRouting::Elbow, [(x1, y1), (bx1, by1), (bx2, by2), (x2, y2)])
            if near(*y1, *by1) && near(*bx1, *bx2) && near(*by2, *y2) =>
        {
            adjustment(*x1, *x2, *bx1).map(|adj| NativeGeometry::new("bentConnector3", Some(adj)))
        }
        (ConnectorRouting::Elbow, [(x1, y1), (bx1, by1), (bx2, by2), (x2, y2)])
            if near(*x1, *bx1) && near(*by1, *by2) && near(*bx2, *x2) =>
        {
            adjustment(*y1, *y2, *by1)
                .map(|adj| NativeGeometry::vertical("bentConnector3", Some(adj)))
        }
        _ => None,
    }
}

fn connector_color(em: &SlideEmitter<'_>, ln: &LayoutNode) -> Color {
    ln.style.border_color.unwrap_or_else(|| {
        if ln.style.color != Color::BLACK {
            ln.style.color
        } else {
            em.theme
                .resolve_color("border")
                .unwrap_or(CONNECTOR_FALLBACK_COLOR)
        }
    })
}

/// Label box (pt) of the given text, centred on `(mx, my)`.
fn label_frame(label: &str, (mx, my): (f32, f32)) -> Rect {
    let width = (label.chars().count() as f32 * CONNECTOR_LABEL_CHAR_WIDTH_PT
        + CONNECTOR_LABEL_PADDING_PT)
        .max(CONNECTOR_LABEL_MIN_WIDTH_PT);
    let height = CONNECTOR_LABEL_HEIGHT_PT;
    Rect {
        x: mx - width * 0.5,
        y: my - height * 0.5,
        width,
        height,
    }
}

/// `<p:spPr>` of the label box: white rectangle without an outline.
fn label_shape_properties(frame: Rect) -> El {
    El::new("p:spPr")
        .child(
            El::new("a:xfrm")
                .child(
                    El::new("a:off")
                        .attr("x", pt_to_emu(frame.x))
                        .attr("y", pt_to_emu(frame.y)),
                )
                .child(
                    El::new("a:ext")
                        .attr("cx", pt_to_emu(frame.width))
                        .attr("cy", pt_to_emu(frame.height)),
                ),
        )
        .raw(RECT_GEOM)
        .child(El::new("a:solidFill").child(El::new("a:srgbClr").attr("val", "FFFFFF")))
        .child(El::new("a:ln").child(El::new("a:noFill")))
}

fn label_run(draw: &ConnectorDraw<'_>, label: &str) -> El {
    let sz = pt_to_hundredths(draw.ln.style.font_size.min(CONNECTOR_LABEL_MAX_FONT_PT));
    El::new("a:r")
        .child(
            El::new("a:rPr")
                .attr("lang", "en-US")
                .attr("sz", sz)
                .attr("dirty", 0)
                .child(El::new("a:solidFill").raw(color_xml(draw.color, 1.0)))
                .child(El::new("a:latin").attr("typeface", &draw.ln.style.font_family)),
        )
        .child(El::new("a:t").text(label))
}

/// `<p:txBody>` of the label box, centred with one-point side insets.
fn label_tx_body(run: El) -> El {
    let inset = EMU_PER_PT as i64;
    El::new("p:txBody")
        .child(
            El::new("a:bodyPr")
                .attr("lIns", inset)
                .attr("rIns", inset)
                .attr("tIns", 0)
                .attr("bIns", 0)
                .attr("anchor", "ctr"),
        )
        .child(El::new("a:lstStyle"))
        .child(
            El::new("a:p")
                .child(El::new("a:pPr").attr("algn", "ctr"))
                .child(run),
        )
}

/// A small white text box centred on the connector's midpoint.
fn emit_connector_label(
    em: &mut SlideEmitter<'_>,
    draw: &ConnectorDraw<'_>,
    label: &str,
    midpoint: (f32, f32),
) {
    let label_id = em.alloc_id();
    let sp = El::new("p:sp")
        .child(
            El::new("p:nvSpPr")
                .child(
                    El::new("p:cNvPr")
                        .attr("id", label_id)
                        .attr("name", "conn-label"),
                )
                .child(El::new("p:cNvSpPr").attr("txBox", 1))
                .child(El::new("p:nvPr")),
        )
        .child(label_shape_properties(label_frame(label, midpoint)))
        .child(label_tx_body(label_run(draw, label)));
    em.out.push_str(&sp.to_xml());
}
