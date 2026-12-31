//! Box and preset-geometry shapes, plus the per-side border lines drawn around them.

use presentlib_ir::freeform::{
    ATTRIBUTE, AdjustmentHandle, FreeformGeometry, GeometryGuide, GuidePoint, NATIVE_ATTRIBUTE,
    NativeGeometryMetadata, PathCommand, Point,
};
use presentlib_ir::native_shape::MIN_ROUNDED_RADIUS_PT;
use presentlib_ir::units::pt_to_emu;
use presentlib_ir::{Length, RichSpan, ShapeKind};
use presentlib_layout::{LayoutNode, Rect};
use presentlib_style::{Background, BorderSide, BorderSides, BorderStyle};
use presentlib_xml::El;

use crate::text_body::build_tx_body;
use presentlib_pptx_core::SlideEmitter;
use presentlib_pptx_core::drawingml::{
    GROUP_CLOSE_XML, RECT_GEOM, color_xml, effect_xml, embed_background_fill,
    fill_or_none_for_node, fill_xml_for_rect, group_open_for_rect, line_xml, no_fill_xml,
    node_name, prst_geom_xml, rounded_custom_geom, shape_with_properties, shape_xfrm_xml,
    solid_line_xml, sp_xml, styled_line_xml, xfrm_xml_at,
};

/// Rotation (in 60000ths of a degree) that turns a right brace into an up-pointing brace.
const BRACE_UP_ROT: i32 = 16_200_000;
/// Rotation that turns a right brace into a down-pointing brace.
const BRACE_DOWN_ROT: i32 = 5_400_000;
/// Stroke width (pt) for braces that define no border of their own.
const BRACE_DEFAULT_STROKE_PT: f32 = 1.5;

/// `<p:spPr>` children of a rectangular shape: frame, `geom`, fill (`fill`, else the style's),
/// outline and, with `effects`, shadows. A shape bound to a template placeholder leaves out what
/// it inherits from its layout: the frame it is laid out in, a plain rectangle, and the fill and
/// outline when the author set neither.
pub(super) fn rect_sp_pr(
    ln: &LayoutNode,
    geom: &str,
    fill: Option<String>,
    effects: bool,
) -> String {
    let inherits = ln.placeholder_match.is_some();
    let geom = if inherits && geom == RECT_GEOM {
        ""
    } else {
        geom
    };
    let fill = fill.unwrap_or_else(|| {
        if inherits && ln.style.background.is_none() {
            String::new()
        } else {
            fill_or_none_for_node(ln)
        }
    });
    let line = if inherits && !ln.style.resolved_borders().has_any() {
        String::new()
    } else {
        line_xml(&ln.style)
    };
    let effects = if effects {
        effect_xml(&ln.style)
    } else {
        String::new()
    };
    format!("{}{geom}{fill}{line}{effects}", shape_xfrm_xml(ln))
}

pub(super) fn box_geometry(ln: &LayoutNode) -> String {
    rounded_custom_geom(&ln.style, ln.rect).unwrap_or_else(|| {
        let preset = if ln.style.border_radius > 0.0 {
            "roundRect"
        } else {
            "rect"
        };
        prst_geom_xml(
            preset,
            ln.style.border_radius,
            ln.rect.width,
            ln.rect.height,
        )
    })
}

fn is_brace(kind: ShapeKind) -> bool {
    matches!(
        kind,
        ShapeKind::BraceLeft | ShapeKind::BraceRight | ShapeKind::BraceUp | ShapeKind::BraceDown
    )
}

fn preset_name(kind: ShapeKind) -> &'static str {
    match kind {
        ShapeKind::Rect => "rect",
        ShapeKind::Rounded | ShapeKind::Stadium => "roundRect",
        ShapeKind::Cylinder => "can",
        ShapeKind::Ellipse | ShapeKind::Circle => "ellipse",
        ShapeKind::Chevron => "chevron",
        ShapeKind::Pentagon => "homePlate",
        ShapeKind::Arrow => "rightArrow",
        ShapeKind::Triangle => "triangle",
        ShapeKind::Diamond => "diamond",
        ShapeKind::Hexagon => "hexagon",
        ShapeKind::Octagon => "octagon",
        ShapeKind::Trapezoid => "trapezoid",
        ShapeKind::Parallelogram => "parallelogram",
        ShapeKind::Star => "star5",
        ShapeKind::Plus => "plus",
        ShapeKind::LeftArrow => "leftArrow",
        ShapeKind::UpArrow => "upArrow",
        ShapeKind::DownArrow => "downArrow",
        ShapeKind::Line => "line",
        ShapeKind::BraceLeft => "leftBrace",
        ShapeKind::BraceRight | ShapeKind::BraceUp | ShapeKind::BraceDown => "rightBrace",
    }
}

/// Up/down braces are right braces rotated about the node centre, so swap width and height.
fn rotated_brace_xfrm(ln: &LayoutNode, kind: ShapeKind) -> String {
    let rot = if kind == ShapeKind::BraceUp {
        BRACE_UP_ROT
    } else {
        BRACE_DOWN_ROT
    };
    let cx = ln.rect.x + ln.rect.width * 0.5;
    let cy = ln.rect.y + ln.rect.height * 0.5;
    let rx = cx - ln.rect.height * 0.5;
    let ry = cy - ln.rect.width * 0.5;
    El::new("a:xfrm")
        .attr("rot", rot)
        .child(
            El::new("a:off")
                .attr("x", pt_to_emu(rx))
                .attr("y", pt_to_emu(ry)),
        )
        .child(
            El::new("a:ext")
                .attr("cx", pt_to_emu(ln.rect.height.max(1.0)))
                .attr("cy", pt_to_emu(ln.rect.width.max(1.0))),
        )
        .to_xml()
}

fn geom_xfrm(ln: &LayoutNode, kind: ShapeKind) -> String {
    match kind {
        ShapeKind::BraceUp | ShapeKind::BraceDown => rotated_brace_xfrm(ln, kind),
        _ => shape_xfrm_xml(ln),
    }
}

fn geom_fill(ln: &LayoutNode, kind: ShapeKind) -> String {
    if is_brace(kind) || kind == ShapeKind::Line {
        no_fill_xml()
    } else {
        fill_or_none_for_node(ln)
    }
}

fn geom_line(ln: &LayoutNode, kind: ShapeKind) -> String {
    if is_brace(kind) && ln.style.border_width <= 0.0 {
        let clr = ln.style.border_color.unwrap_or(ln.style.color);
        solid_line_xml(BRACE_DEFAULT_STROKE_PT, clr, ln.style.opacity)
    } else {
        line_xml(&ln.style)
    }
}

pub(super) fn has_side_borders(ln: &LayoutNode) -> bool {
    let borders = ln.style.resolved_borders();
    !borders.is_uniform() && borders.has_any()
}

fn should_group_side_borders(ln: &LayoutNode) -> bool {
    has_side_borders(ln) && !ln.node.grouped && ln.placeholder_match.is_none()
}

pub(super) fn emit_with_side_borders(
    em: &mut SlideEmitter<'_>,
    id: u32,
    ln: &LayoutNode,
    default_name: &str,
    emit_shape: impl FnOnce(&mut SlideEmitter<'_>, u32),
) {
    if !should_group_side_borders(ln) {
        emit_shape(em, id);
        emit_side_borders(em, ln);
        return;
    }
    let (group_id, shape_id) = if em.reserved_shape_id(ln).is_some() {
        (em.alloc_id(), id)
    } else {
        (id, em.alloc_id())
    };
    em.out.push_str(&group_open_for_rect(
        El::new("p:cNvPr")
            .attr("id", group_id)
            .attr("name", node_name(ln, default_name)),
        ln.rect,
    ));
    emit_shape(em, shape_id);
    emit_side_borders(em, ln);
    em.out.push_str(GROUP_CLOSE_XML);
}

/// Draw an editable picture-filled shape underneath the actual gradient-filled object.
pub(super) fn emit_layered_fill(
    em: &mut SlideEmitter<'_>,
    id: u32,
    ln: &LayoutNode,
    geom: &str,
    emit_top: impl FnOnce(&mut SlideEmitter<'_>, u32, Option<String>),
) {
    let Some(gradient) = ln
        .style
        .background_image
        .as_ref()
        .and_then(|image| image.overlay.as_ref())
    else {
        emit_top(em, id, None);
        return;
    };
    let overlay = fill_xml_for_rect(
        &Background::Gradient(gradient.clone()),
        ln.style.opacity,
        Some(ln.rect),
    );
    let image_fill = embed_background_fill(ln, ln.style.opacity, em.assets, em.parts, &mut em.rels);
    if image_fill.is_none() && ln.style.background.is_none() {
        emit_top(em, id, Some(overlay));
        return;
    }

    let wrapper = !ln.node.grouped && ln.placeholder_match.is_none();
    let reserved = em.reserved_shape_id(ln).is_some();
    let mut top_id = id;
    if wrapper {
        let group_id = if reserved {
            em.alloc_id()
        } else {
            top_id = em.alloc_id();
            id
        };
        em.out.push_str(&group_open_for_rect(
            El::new("p:cNvPr")
                .attr("id", group_id)
                .attr("name", "Layered background"),
            ln.rect,
        ));
    }

    let first_layer = em.next_id;
    let transform = xfrm_xml_at(ln, ln.rect);
    let mut emit_fill = |name: &str, fill: &str| {
        let id = em.alloc_id();
        let props = El::new("p:cNvPr").attr("id", id).attr("name", name);
        let sp_pr = format!("{transform}{geom}{fill}<a:ln><a:noFill/></a:ln>");
        em.out
            .push_str(&shape_with_properties(props, false, None, &sp_pr, ""));
    };
    if let Some(base) = &ln.style.background {
        emit_fill(
            "Background fill",
            &fill_xml_for_rect(base, ln.style.opacity, Some(ln.rect)),
        );
    }
    if let Some(image) = image_fill {
        emit_fill("Background picture", &image);
    }
    let after_layers = em.next_id;
    emit_top(em, top_id, Some(overlay));
    if wrapper {
        em.out.push_str(GROUP_CLOSE_XML);
    }
    if (reserved || ln.placeholder_match.is_some()) && !ln.node.grouped {
        em.companion_ids
            .entry(id)
            .or_default()
            .extend(first_layer..after_layers);
    }
}

pub fn emit_box_shape(em: &mut SlideEmitter<'_>, id: u32, ln: &LayoutNode) {
    let geom = box_geometry(ln);
    emit_with_side_borders(em, id, ln, &ln.node.tag, |em, sid| {
        emit_layered_fill(em, sid, ln, &geom, |em, sid, overlay| {
            let fill = overlay.or_else(|| {
                embed_background_fill(ln, ln.style.opacity, em.assets, em.parts, &mut em.rels)
            });
            let sp_pr = rect_sp_pr(ln, &geom, fill, true);
            let name = node_name(ln, &ln.node.tag);
            let props = if ln.node.grouped {
                El::new("p:cNvPr").attr("id", sid).attr("name", name)
            } else {
                em.shape_props(sid, name, ln)
            };
            em.out.push_str(&shape_with_properties(
                props,
                false,
                ln.placeholder_match.as_ref(),
                &sp_pr,
                "",
            ));
        });
    });
}

#[derive(Clone, Copy)]
enum EdgeSide {
    Top,
    Right,
    Bottom,
    Left,
}

fn resolved_corner_radii(ln: &LayoutNode) -> [(f32, f32); 4] {
    let rect = ln.rect;
    if ln.style.corner_radii.iter().all(Option::is_none) {
        let max_r = rect.width.min(rect.height).max(0.0) * 0.5;
        let r = ln.style.border_radius.clamp(0.0, max_r);
        return [(r, r); 4];
    }
    let fallback = [Length::Pt(ln.style.border_radius); 2];
    let mut radii = ln.style.corner_radii.map(|corner| {
        let [rx, ry] = corner.unwrap_or(fallback);
        (
            rx.resolve_pt(Some(rect.width)).unwrap_or_default().max(0.0),
            ry.resolve_pt(Some(rect.height))
                .unwrap_or_default()
                .max(0.0),
        )
    });
    let [tl, tr, br, bl] = radii;
    let ratio = |side, required| if required > 0.0 { side / required } else { 1.0 };
    let shrink = [
        ratio(rect.width, tl.0 + tr.0),
        ratio(rect.width, bl.0 + br.0),
        ratio(rect.height, tl.1 + bl.1),
        ratio(rect.height, tr.1 + br.1),
    ]
    .into_iter()
    .fold(1.0_f32, f32::min)
    .max(0.0);
    for (x, y) in &mut radii {
        *x *= shrink;
        *y *= shrink;
        if *x <= 0.0 || *y <= 0.0 {
            *x = 0.0;
            *y = 0.0;
        }
    }
    radii
}

/// Shape of one solid border strip: its edge, thickness `t`, length `len`, and
/// the two corner radius pairs at the strip's start (`c1`) and end (`c2`).
#[derive(Clone, Copy)]
struct StripSpec {
    edge: EdgeSide,
    t: f32,
    len: f32,
    c1: (f32, f32),
    c2: (f32, f32),
}

/// A corner radius pair `(u, v)` is only drawn when both radii are positive.
fn has_corner((u, v): (f32, f32)) -> bool {
    u > 0.0 && v > 0.0
}

/// Elliptical arc of a border strip outline, from angle `from` to angle `to` (radians).
struct Arc {
    cx: f32,
    cy: f32,
    rx: f32,
    ry: f32,
    from: f32,
    to: f32,
}

/// The outline of one border strip, drawn in strip coordinates `(u, v)`:
/// `u` runs across the strip thickness and `v` along its length.
struct StripPath {
    edge: EdgeSide,
    t: f32,
    path: El,
}

impl StripPath {
    fn new(spec: &StripSpec, w_pt: f32, h_pt: f32) -> Self {
        Self {
            edge: spec.edge,
            t: spec.t,
            path: El::new("a:path")
                .attr("w", pt_to_emu(w_pt.max(0.5)))
                .attr("h", pt_to_emu(h_pt.max(0.5))),
        }
    }

    fn point(&self, u: f32, v: f32) -> El {
        let t = self.t;
        let (x, y) = match self.edge {
            EdgeSide::Left => (u, v),
            EdgeSide::Right => (t - u, v),
            EdgeSide::Top => (v, u),
            EdgeSide::Bottom => (v, t - u),
        };
        El::new("a:pt")
            .attr("x", pt_to_emu(x))
            .attr("y", pt_to_emu(y))
    }

    fn move_to(mut self, u: f32, v: f32) -> Self {
        let pt = self.point(u, v);
        self.path = self.path.child(El::new("a:moveTo").child(pt));
        self
    }

    fn line_to(mut self, u: f32, v: f32) -> Self {
        let pt = self.point(u, v);
        self.path = self.path.child(El::new("a:lnTo").child(pt));
        self
    }

    fn arc(mut self, arc: Arc) -> Self {
        let Arc {
            cx,
            cy,
            rx,
            ry,
            from,
            to,
        } = arc;
        let d = to - from;
        let k = (4.0 / 3.0) * (d * 0.25).tan();
        let (s1, c1) = from.sin_cos();
        let (s2, c2) = to.sin_cos();
        let p0 = (cx + rx * c1, cy + ry * s1);
        let p3 = (cx + rx * c2, cy + ry * s2);
        let p1 = (p0.0 + k * (-rx * s1), p0.1 + k * (ry * c1));
        let p2 = (p3.0 - k * (-rx * s2), p3.1 - k * (ry * c2));
        let bezier = El::new("a:cubicBezTo")
            .child(self.point(p1.0, p1.1))
            .child(self.point(p2.0, p2.1))
            .child(self.point(p3.0, p3.1));
        self.path = self.path.child(bezier);
        self
    }

    /// Outline of the strip's start corner (`v = 0`).
    fn start_corner(self, c1: (f32, f32)) -> Self {
        let t = self.t;
        let (u1, v1) = c1;
        let pi = std::f32::consts::PI;
        if !has_corner(c1) {
            self.move_to(t, 0.0).line_to(0.0, 0.0)
        } else if t >= u1 {
            self.move_to(t, 0.0).line_to(u1, 0.0).arc(Arc {
                cx: u1,
                cy: v1,
                rx: u1,
                ry: v1,
                from: 1.5 * pi,
                to: pi,
            })
        } else {
            let alpha = (1.0 - t / u1).clamp(-1.0, 1.0).acos();
            let v_top = v1 * (1.0 - alpha.sin());
            self.move_to(t, v_top).arc(Arc {
                cx: u1,
                cy: v1,
                rx: u1,
                ry: v1,
                from: pi + alpha,
                to: pi,
            })
        }
    }

    /// Outer straight edge down to the strip's end corner (`v = len`).
    fn end_corner(self, len: f32, c2: (f32, f32)) -> Self {
        let t = self.t;
        let (u2, v2) = c2;
        let pi = std::f32::consts::PI;
        if !has_corner(c2) {
            self.line_to(0.0, len).line_to(t, len)
        } else if t >= u2 {
            self.line_to(0.0, len - v2)
                .arc(Arc {
                    cx: u2,
                    cy: len - v2,
                    rx: u2,
                    ry: v2,
                    from: pi,
                    to: 0.5 * pi,
                })
                .line_to(t, len)
        } else {
            let alpha = (1.0 - t / u2).clamp(-1.0, 1.0).acos();
            self.line_to(0.0, len - v2).arc(Arc {
                cx: u2,
                cy: len - v2,
                rx: u2,
                ry: v2,
                from: pi,
                to: pi - alpha,
            })
        }
    }

    /// Closes the outline and wraps it in an `<a:custGeom>`.
    fn into_cust_geom(self) -> String {
        let path = self.path.child(El::new("a:close"));
        El::new("a:custGeom")
            .child(El::new("a:avLst"))
            .child(El::new("a:gdLst"))
            .child(El::new("a:ahLst"))
            .child(El::new("a:cxnLst"))
            .child(
                El::new("a:rect")
                    .attr("l", "l")
                    .attr("t", "t")
                    .attr("r", "r")
                    .attr("b", "b"),
            )
            .child(El::new("a:pathLst").child(path))
            .to_xml()
    }
}

fn border_strip_geom(spec: StripSpec, w_pt: f32, h_pt: f32) -> String {
    if !has_corner(spec.c1) && !has_corner(spec.c2) {
        return RECT_GEOM.to_string();
    }
    StripPath::new(&spec, w_pt, h_pt)
        .start_corner(spec.c1)
        .end_corner(spec.len, spec.c2)
        .into_cust_geom()
}

fn emit_solid_border_strip(
    em: &mut SlideEmitter<'_>,
    ln: &LayoutNode,
    side: BorderSide,
    strip: Rect,
    spec: StripSpec,
) {
    let sid = em.alloc_id();
    let xfrm = xfrm_xml_at(ln, strip);
    let geom = border_strip_geom(spec, strip.width, strip.height);
    let fill = format!(
        "<a:solidFill>{}</a:solidFill>",
        color_xml(side.color, ln.style.opacity)
    );
    let line = format!("<a:ln>{}</a:ln>", no_fill_xml());
    let sp_pr = format!("{xfrm}{geom}{fill}{line}");
    em.out
        .push_str(&sp_xml(sid, "border-side", false, &sp_pr, ""));
}

fn emit_line_border_edge(
    em: &mut SlideEmitter<'_>,
    ln: &LayoutNode,
    side: BorderSide,
    (x, y, w, h): (f32, f32, f32, f32),
) {
    let sid = em.alloc_id();
    let xfrm = El::new("a:xfrm")
        .child(
            El::new("a:off")
                .attr("x", pt_to_emu(x))
                .attr("y", pt_to_emu(y)),
        )
        .child(
            El::new("a:ext")
                .attr("cx", pt_to_emu(w.max(0.0)))
                .attr("cy", pt_to_emu(h.max(0.0))),
        );
    let line = styled_line_xml(side.width, side.color, side.style, ln.style.opacity);
    let sp_pr = El::new("p:spPr")
        .child(xfrm)
        .raw(r#"<a:prstGeom prst="line"><a:avLst/></a:prstGeom>"#)
        .raw(line);
    let cxn_sp = El::new("p:cxnSp")
        .child(
            El::new("p:nvCxnSpPr")
                .child(
                    El::new("p:cNvPr")
                        .attr("id", sid)
                        .attr("name", "border-side"),
                )
                .child(El::new("p:cNvCxnSpPr"))
                .child(El::new("p:nvPr")),
        )
        .child(sp_pr);
    em.out.push_str(&cxn_sp.to_xml());
}

/// One side of a box border together with the geometry needed to draw it.
struct BorderEdge {
    edge: EdgeSide,
    side: Option<BorderSide>,
    /// Length of the edge.
    len: f32,
    /// Extent of the box across the edge; caps the strip thickness.
    cross_dim: f32,
    /// Corner radii at the start and end of the edge.
    c1: (f32, f32),
    c2: (f32, f32),
    /// `(x, y, width, height)` of the zero-thickness line used for non-solid styles.
    line_rect: (f32, f32, f32, f32),
}

fn border_edges(ln: &LayoutNode, borders: &BorderSides) -> [BorderEdge; 4] {
    let r = ln.rect;
    let [tl, tr, br, bl] = resolved_corner_radii(ln);
    let swap = |(x, y)| (y, x);
    [
        BorderEdge {
            edge: EdgeSide::Top,
            side: borders.top,
            len: r.width,
            cross_dim: r.height,
            c1: swap(tl),
            c2: swap(tr),
            line_rect: (r.x, r.y, r.width, 0.0),
        },
        BorderEdge {
            edge: EdgeSide::Right,
            side: borders.right,
            len: r.height,
            cross_dim: r.width,
            c1: tr,
            c2: br,
            line_rect: (r.x + r.width, r.y, 0.0, r.height),
        },
        BorderEdge {
            edge: EdgeSide::Bottom,
            side: borders.bottom,
            len: r.width,
            cross_dim: r.height,
            c1: swap(bl),
            c2: swap(br),
            line_rect: (r.x, r.y + r.height, r.width, 0.0),
        },
        BorderEdge {
            edge: EdgeSide::Left,
            side: borders.left,
            len: r.height,
            cross_dim: r.width,
            c1: tl,
            c2: bl,
            line_rect: (r.x, r.y, 0.0, r.height),
        },
    ]
}

/// The rectangle of thickness `t` along `edge` of `r`.
fn strip_rect(edge: EdgeSide, r: Rect, t: f32) -> Rect {
    match edge {
        EdgeSide::Top => Rect {
            x: r.x,
            y: r.y,
            width: r.width,
            height: t,
        },
        EdgeSide::Right => Rect {
            x: r.x + r.width - t,
            y: r.y,
            width: t,
            height: r.height,
        },
        EdgeSide::Bottom => Rect {
            x: r.x,
            y: r.y + r.height - t,
            width: r.width,
            height: t,
        },
        EdgeSide::Left => Rect {
            x: r.x,
            y: r.y,
            width: t,
            height: r.height,
        },
    }
}

fn emit_border_edge(
    em: &mut SlideEmitter<'_>,
    ln: &LayoutNode,
    border: &BorderEdge,
    side: BorderSide,
) {
    if side.style != BorderStyle::Solid {
        emit_line_border_edge(em, ln, side, border.line_rect);
        return;
    }
    let t = side.width.max(0.5).min(border.cross_dim.max(0.5));
    let strip = strip_rect(border.edge, ln.rect, t);
    let spec = StripSpec {
        edge: border.edge,
        t,
        len: border.len.max(0.5),
        c1: border.c1,
        c2: border.c2,
    };
    emit_solid_border_strip(em, ln, side, strip, spec);
}

pub fn emit_side_borders(em: &mut SlideEmitter<'_>, ln: &LayoutNode) {
    let borders = ln.style.resolved_borders();
    if borders.is_uniform() || !borders.has_any() {
        return;
    }
    let base = borders.shared_base_border();
    for border in border_edges(ln, &borders) {
        let Some(side) = border.side else {
            continue;
        };
        if base == Some(side) {
            continue;
        }
        emit_border_edge(em, ln, &border, side);
    }
}

fn adjusted_preset(ln: &LayoutNode, kind: ShapeKind) -> Option<String> {
    use presentlib_ir::native_shape::preset_adjustment;
    let attrs = &ln.node.attrs;
    let guides = match kind {
        ShapeKind::Stadium => vec![("adj", Some(0.5))],
        ShapeKind::Rounded => vec![("adj", preset_adjustment(attrs, "corner-adjustment", 50.0))],
        ShapeKind::Chevron => vec![("adj", preset_adjustment(attrs, "tip-adjustment", 100.0))],
        ShapeKind::Arrow | ShapeKind::LeftArrow | ShapeKind::UpArrow | ShapeKind::DownArrow => {
            vec![
                ("adj1", preset_adjustment(attrs, "shaft-adjustment", 100.0)),
                ("adj2", preset_adjustment(attrs, "tip-adjustment", 100.0)),
            ]
        }
        _ => return None,
    };
    if guides.iter().all(|(_, value)| value.is_none()) {
        return None;
    }
    let av = El::new("a:avLst").children(guides.into_iter().filter_map(|(name, value)| {
        Some(
            El::new("a:gd")
                .attr("name", name)
                .attr("fmla", format!("val {:.0}", value? * 100_000.0)),
        )
    }));
    Some(
        El::new("a:prstGeom")
            .attr("prst", preset_name(kind))
            .child(av)
            .to_xml(),
    )
}

fn freeform_geometry(ln: &LayoutNode) -> Option<String> {
    let geometry = FreeformGeometry::parse(ln.node.attrs.get(ATTRIBUTE)?)?;
    let native = match ln.node.attrs.get(NATIVE_ATTRIBUTE) {
        Some(value) => Some(NativeGeometryMetadata::parse(value)?),
        None => None,
    };
    let paths = geometry.paths.iter().map(|path| {
        let mut element = El::new("a:path")
            .attr("w", path.width)
            .attr("h", path.height)
            .attr_opt("extrusionOk", path.extrusion_ok.map(u8::from));
        if path.no_fill {
            element = element.attr("fill", "none");
        }
        if path.no_stroke {
            element = element.attr("stroke", "0");
        }
        element.children(path.commands.iter().map(|command| {
            let point = |p: &Point| El::new("a:pt").attr("x", p[0]).attr("y", p[1]);
            match command {
                PathCommand::Move(p) => El::new("a:moveTo").child(point(p)),
                PathCommand::Line(p) => El::new("a:lnTo").child(point(p)),
                PathCommand::Quadratic(points) => {
                    El::new("a:quadBezTo").children(points.iter().map(point))
                }
                PathCommand::Cubic(points) => {
                    El::new("a:cubicBezTo").children(points.iter().map(point))
                }
                PathCommand::Close => El::new("a:close"),
            }
        }))
    });
    let mut custom =
        El::new("a:custGeom").children(native_geometry_elements(native.as_ref(), false));
    let has_text_rectangle = native
        .as_ref()
        .is_some_and(|metadata| metadata.text_rectangle.is_some());
    if !has_text_rectangle {
        custom = custom.child(default_text_rectangle());
    }
    Some(custom.child(El::new("a:pathLst").children(paths)).to_xml())
}

/// DrawingML custom-geometry metadata shared by freeform shapes and picture masks. Pictures
/// request empty list elements too because their standard shape properties include all lists.
pub(super) fn native_geometry_elements(
    native: Option<&NativeGeometryMetadata>,
    include_empty_lists: bool,
) -> Vec<El> {
    let mut elements = Vec::new();
    if let Some(native) = native {
        if include_empty_lists || !native.adjustments.is_empty() {
            elements.push(guide_list("a:avLst", &native.adjustments));
        }
        if include_empty_lists || !native.guides.is_empty() {
            elements.push(guide_list("a:gdLst", &native.guides));
        }
        if include_empty_lists || !native.handles.is_empty() {
            elements.push(El::new("a:ahLst").children(native.handles.iter().map(handle_xml)));
        }
        if include_empty_lists || !native.connection_sites.is_empty() {
            elements.push(
                El::new("a:cxnLst").children(native.connection_sites.iter().map(|site| {
                    El::new("a:cxn")
                        .attr_opt("ang", site.angle.as_deref())
                        .child(
                            El::new("a:pos")
                                .attr("x", &site.position.x)
                                .attr("y", &site.position.y),
                        )
                })),
            );
        }
        if let Some(rect) = native.text_rectangle.as_ref() {
            elements.push(
                El::new("a:rect")
                    .attr("l", &rect.left)
                    .attr("t", &rect.top)
                    .attr("r", &rect.right)
                    .attr("b", &rect.bottom),
            );
        }
    } else if include_empty_lists {
        elements.extend([
            El::new("a:avLst"),
            El::new("a:gdLst"),
            El::new("a:ahLst"),
            El::new("a:cxnLst"),
        ]);
    }
    if include_empty_lists && native.is_none_or(|metadata| metadata.text_rectangle.is_none()) {
        elements.push(default_text_rectangle());
    }
    elements
}

fn default_text_rectangle() -> El {
    El::new("a:rect")
        .attr("l", "l")
        .attr("t", "t")
        .attr("r", "r")
        .attr("b", "b")
}

fn guide_list(tag: &'static str, guides: &[GeometryGuide]) -> El {
    El::new(tag).children(guides.iter().map(|guide| {
        El::new("a:gd")
            .attr("name", &guide.name)
            .attr("fmla", &guide.formula)
    }))
}

fn guide_point(point: &GuidePoint) -> El {
    El::new("a:pos").attr("x", &point.x).attr("y", &point.y)
}

fn handle_xml(handle: &AdjustmentHandle) -> El {
    match handle {
        AdjustmentHandle::XY {
            gd_ref_x,
            min_x,
            max_x,
            gd_ref_y,
            min_y,
            max_y,
            position,
        } => {
            let mut element = El::new("a:ahXY");
            for (name, value) in [
                ("gdRefX", gd_ref_x),
                ("minX", min_x),
                ("maxX", max_x),
                ("gdRefY", gd_ref_y),
                ("minY", min_y),
                ("maxY", max_y),
            ] {
                if let Some(value) = value {
                    element = element.attr(name, value);
                }
            }
            element.child(guide_point(position))
        }
        AdjustmentHandle::Polar {
            gd_ref_r,
            min_r,
            max_r,
            gd_ref_ang,
            min_ang,
            max_ang,
            position,
        } => {
            let mut element = El::new("a:ahPolar");
            for (name, value) in [
                ("gdRefR", gd_ref_r),
                ("minR", min_r),
                ("maxR", max_r),
                ("gdRefAng", gd_ref_ang),
                ("minAng", min_ang),
                ("maxAng", max_ang),
            ] {
                if let Some(value) = value {
                    element = element.attr(name, value);
                }
            }
            element.child(guide_point(position))
        }
    }
}

pub fn emit_geom_shape(
    em: &mut SlideEmitter<'_>,
    id: u32,
    ln: &LayoutNode,
    kind: ShapeKind,
    label: Option<&[Vec<RichSpan>]>,
) {
    let geom = if let Some(geometry) = freeform_geometry(ln) {
        geometry
    } else if let Some(preset) = adjusted_preset(ln, kind) {
        preset
    } else if matches!(kind, ShapeKind::Rect | ShapeKind::Rounded)
        && let Some(custom) = rounded_custom_geom(&ln.style, ln.rect)
    {
        custom
    } else {
        prst_geom_xml(
            preset_name(kind),
            ln.style.border_radius.max(MIN_ROUNDED_RADIUS_PT),
            ln.rect.width,
            ln.rect.height,
        )
    };
    let body = label
        .map(|paras| {
            build_tx_body(
                em,
                ln,
                paras,
                ln.style
                    .white_space
                    .is_none_or(presentlib_style::WhiteSpace::wraps),
            )
        })
        .unwrap_or_default();
    let paint = !is_brace(kind) && kind != ShapeKind::Line;
    let emit_top = |em: &mut SlideEmitter<'_>, id, overlay: Option<String>| {
        let fill = overlay.or_else(|| {
            if paint {
                embed_background_fill(ln, ln.style.opacity, em.assets, em.parts, &mut em.rels)
            } else {
                None
            }
        });
        let sp_pr = format!(
            "{xfrm}{geom}{fill}{line}{eff}",
            xfrm = geom_xfrm(ln, kind),
            fill = fill.unwrap_or_else(|| geom_fill(ln, kind)),
            line = geom_line(ln, kind),
            eff = effect_xml(&ln.style),
        );
        let props = em.shape_props(id, node_name(ln, "shape"), ln);
        em.out.push_str(&shape_with_properties(
            props,
            false,
            ln.placeholder_match.as_ref(),
            &sp_pr,
            &body,
        ));
    };
    if paint {
        emit_layered_fill(em, id, ln, &geom, emit_top);
    } else {
        emit_top(em, id, None);
    }
}
