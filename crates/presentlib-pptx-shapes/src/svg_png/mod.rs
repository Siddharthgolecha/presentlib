//! Pure-Rust PNG fallback generators for `<svg>`, `<icon>`, and `<video>`/`<audio>` elements.

mod parse;
mod path;
mod raster;
mod transform;

use std::collections::HashMap;
use std::io::Cursor;

use cosmic_text::{Attrs, Buffer, Family, FontSystem, Metrics, Shaping, SwashCache, Wrap};
use image::codecs::png::PngEncoder;
use image::{ColorType, ImageEncoder, Rgba, RgbaImage};
use quick_xml::Reader;
use quick_xml::events::{BytesStart, Event};

use crate::svg_fit::svg_stretches_to_frame;

use self::parse::{attr_f32, attr_str, local_name, parse_svg_color, parse_viewbox};
use self::path::{parse_path_subpaths, parse_points};
use self::raster::{
    blend_px, draw_thick_line, ellipse_points, fill_ellipse, fill_polygon, fill_polygon_rule,
    fill_rect, fill_rings, rounded_rect_points, stroke_poly,
};
use self::transform::{Matrix, parse_transform};

/// Map the root viewport onto the fallback PNG.
fn viewport(svg: &str, w_px: u32, h_px: u32) -> Matrix {
    let (vx, vy, vw, vh) = parse_viewbox(svg).unwrap_or((0.0, 0.0, w_px as f32, h_px as f32));
    if svg_stretches_to_frame(svg) {
        let sx = w_px as f32 / vw.max(f32::EPSILON);
        let sy = h_px as f32 / vh.max(f32::EPSILON);
        return Matrix {
            a: sx,
            d: sy,
            e: -vx * sx,
            f: -vy * sy,
            ..Matrix::IDENTITY
        };
    }
    let sx = w_px as f32 / vw.max(1.0);
    let sy = h_px as f32 / vh.max(1.0);
    let scale = sx.min(sy);
    Matrix::scale_then_translate(
        scale,
        (w_px as f32 - vw * scale) * 0.5 - vx * scale,
        (h_px as f32 - vh * scale) * 0.5 - vy * scale,
    )
}

fn parse_paint(raw: &str, gradients: &HashMap<String, usize>) -> Option<PaintServer> {
    let value = raw.trim();
    if let Some(id) = value
        .strip_prefix("url(#")
        .and_then(|s| s.strip_suffix(')'))
    {
        return gradients.get(id).copied().map(PaintServer::Gradient);
    }
    parse_svg_color(value).map(PaintServer::Solid)
}

// Keep gradient definition, stop, and ID collection in document order in one pass.
#[allow(clippy::too_many_lines)]
fn collect_gradients(svg: &str) -> (Vec<Gradient>, HashMap<String, usize>) {
    let mut gradients = Vec::new();
    let mut ids = HashMap::new();
    let mut reader = Reader::from_str(svg);
    let mut buf = Vec::new();
    let mut stack: Vec<GradientBuilder> = Vec::new();
    let mut definitions = 0usize;
    let mut completed: Vec<(usize, String, Gradient)> = Vec::new();
    loop {
        match reader.read_event_into(&mut buf) {
            Ok(Event::Start(e)) => {
                let tag = local_name(e.name().as_ref());
                if tag == "linearGradient" || tag == "radialGradient" {
                    let id = attr_str(&e, "id").unwrap_or_default();
                    if id.is_empty() {
                        continue;
                    }
                    let kind = if tag == "linearGradient" {
                        GradientKind::Linear
                    } else {
                        GradientKind::Radial
                    };
                    let object_bbox =
                        attr_str(&e, "gradientUnits").as_deref() != Some("userSpaceOnUse");
                    let coord = |name: &str, default: f32| {
                        attr_str(&e, name)
                            .and_then(|v| parse_gradient_number(&v))
                            .unwrap_or(default)
                    };
                    let (x1, y1, x2, y2) = match kind {
                        GradientKind::Linear => (
                            coord("x1", 0.0),
                            coord("y1", 0.0),
                            coord("x2", 1.0),
                            coord("y2", 0.0),
                        ),
                        GradientKind::Radial => {
                            let cx = coord("cx", 0.5);
                            let cy = coord("cy", 0.5);
                            (coord("fx", cx), coord("fy", cy), cx, cy)
                        }
                    };
                    let radius = if matches!(kind, GradientKind::Radial) {
                        coord("r", 0.5)
                    } else {
                        1.0
                    };
                    if stack.len() < 16 && definitions < MAX_SVG_ELEMENTS {
                        definitions += 1;
                        stack.push(GradientBuilder {
                            id,
                            order: definitions,
                            gradient: Gradient {
                                kind,
                                x1,
                                y1,
                                x2,
                                y2,
                                radius,
                                stops: Vec::new(),
                                object_bbox,
                            },
                        });
                    }
                } else if tag == "stop"
                    && let Some(builder) = stack.last_mut()
                    && builder.gradient.stops.len() < MAX_GRADIENT_STOPS
                {
                    let offset = attr_str(&e, "offset")
                        .and_then(|v| parse_gradient_number(&v))
                        .unwrap_or(0.0)
                        .clamp(0.0, 1.0);
                    let color = attr_str(&e, "stop-color")
                        .as_deref()
                        .and_then(parse_svg_color)
                        .unwrap_or(Rgba([0, 0, 0, 255]));
                    builder.gradient.stops.push((offset, color));
                }
            }
            Ok(Event::Empty(e)) => {
                let tag = local_name(e.name().as_ref());
                if tag == "stop"
                    && let Some(builder) = stack.last_mut()
                    && builder.gradient.stops.len() < MAX_GRADIENT_STOPS
                {
                    let offset = attr_str(&e, "offset")
                        .and_then(|v| parse_gradient_number(&v))
                        .unwrap_or(0.0)
                        .clamp(0.0, 1.0);
                    let color = attr_str(&e, "stop-color")
                        .as_deref()
                        .and_then(parse_svg_color)
                        .unwrap_or(Rgba([0, 0, 0, 255]));
                    builder.gradient.stops.push((offset, color));
                } else if let Some((order, id, gradient)) =
                    collect_empty_gradient(&e, definitions + 1)
                {
                    definitions += 1;
                    if completed.len() < MAX_SVG_ELEMENTS {
                        completed.push((order, id, gradient));
                    }
                }
            }
            Ok(Event::End(e))
                if matches!(
                    local_name(e.name().as_ref()).as_str(),
                    "linearGradient" | "radialGradient"
                ) =>
            {
                if let Some(mut builder) = stack.pop() {
                    builder.gradient.stops.sort_by(|a, b| a.0.total_cmp(&b.0));
                    if builder.gradient.stops.len() >= 2 && completed.len() < MAX_SVG_ELEMENTS {
                        completed.push((builder.order, builder.id, builder.gradient));
                    }
                }
            }
            Ok(Event::Eof) | Err(_) => break,
            _ => {}
        }
        buf.clear();
    }
    completed.sort_by_key(|(order, _, _)| *order);
    for (_, id, gradient) in completed {
        let index = gradients.len();
        ids.insert(id, index);
        gradients.push(gradient);
    }
    (gradients, ids)
}

fn collect_empty_gradient(e: &BytesStart<'_>, order: usize) -> Option<(usize, String, Gradient)> {
    let tag = local_name(e.name().as_ref());
    let kind = match tag.as_str() {
        "linearGradient" => GradientKind::Linear,
        "radialGradient" => GradientKind::Radial,
        _ => return None,
    };
    let id = attr_str(e, "id").unwrap_or_default();
    if id.is_empty() {
        return None;
    }
    let coord = |name: &str, default: f32| {
        attr_str(e, name)
            .and_then(|v| parse_gradient_number(&v))
            .unwrap_or(default)
    };
    let object_bbox = attr_str(e, "gradientUnits").as_deref() != Some("userSpaceOnUse");
    let (x1, y1, x2, y2) = match kind {
        GradientKind::Linear => (
            coord("x1", 0.0),
            coord("y1", 0.0),
            coord("x2", 1.0),
            coord("y2", 0.0),
        ),
        GradientKind::Radial => {
            let cx = coord("cx", 0.5);
            let cy = coord("cy", 0.5);
            (coord("fx", cx), coord("fy", cy), cx, cy)
        }
    };
    let radius = if matches!(kind, GradientKind::Radial) {
        coord("r", 0.5)
    } else {
        1.0
    };
    Some((
        order,
        id,
        Gradient {
            kind,
            x1,
            y1,
            x2,
            y2,
            radius,
            stops: vec![(0.0, Rgba([0, 0, 0, 0])), (1.0, Rgba([0, 0, 0, 0]))],
            object_bbox,
        },
    ))
}

fn parse_gradient_number(value: &str) -> Option<f32> {
    let value = value.trim();
    let n = if let Some(percent) = value.strip_suffix('%') {
        percent.parse::<f32>().ok()? / 100.0
    } else {
        value.parse::<f32>().ok()?
    };
    n.is_finite().then_some(n)
}

fn sample_gradient(gradient: &Gradient, point: (f32, f32)) -> Option<Rgba<u8>> {
    let (x1, y1, x2, y2) = (gradient.x1, gradient.y1, gradient.x2, gradient.y2);
    let t = match gradient.kind {
        GradientKind::Linear => {
            let dx = x2 - x1;
            let dy = y2 - y1;
            ((point.0 - x1) * dx + (point.1 - y1) * dy) / (dx * dx + dy * dy).max(f32::EPSILON)
        }
        GradientKind::Radial => radial_parameter(point, (x1, y1), (x2, y2), gradient.radius),
    }
    .clamp(0.0, 1.0);
    let pair = gradient
        .stops
        .windows(2)
        .find(|pair| t <= pair[1].0)
        .or_else(|| gradient.stops.windows(2).last())?;
    let f = ((t - pair[0].0) / (pair[1].0 - pair[0].0).max(f32::EPSILON)).clamp(0.0, 1.0);
    Some(Rgba(std::array::from_fn(|i| {
        (pair[0].1[i] as f32 + (pair[1].1[i] as f32 - pair[0].1[i] as f32) * f)
            .round()
            .clamp(0.0, 255.0) as u8
    })))
}

/// Parameter along the ray from the displaced focal point through `point`, measured against the
/// circle centered at the radial gradient's center. The SVG focal point changes the ray origin;
/// the radius remains the distance to the gradient circle.
fn radial_parameter(point: (f32, f32), focus: (f32, f32), center: (f32, f32), radius: f32) -> f32 {
    let (dx, dy) = (point.0 - focus.0, point.1 - focus.1);
    let distance = (dx * dx + dy * dy).sqrt();
    if distance <= f32::EPSILON {
        return 0.0;
    }
    let direction = (dx / distance, dy / distance);
    let (fx, fy) = (focus.0 - center.0, focus.1 - center.1);
    let projection = fx * direction.0 + fy * direction.1;
    let discriminant = (projection * projection + radius * radius - fx * fx - fy * fy).max(0.0);
    let exit_distance = -projection + discriminant.sqrt();
    (distance / exit_distance.max(f32::EPSILON)).clamp(0.0, 1.0)
}

fn bounds(points: &[(f32, f32)]) -> Option<(f32, f32, f32, f32)> {
    let first = *points.first()?;
    let (mut min_x, mut min_y, mut max_x, mut max_y) = (first.0, first.1, first.0, first.1);
    for &(x, y) in points {
        min_x = min_x.min(x);
        min_y = min_y.min(y);
        max_x = max_x.max(x);
        max_y = max_y.max(y);
    }
    Some((min_x, min_y, max_x, max_y))
}

fn bounds_of_subpaths(paths: &[(Vec<(f32, f32)>, Outline)]) -> (f32, f32, f32, f32) {
    let pts: Vec<_> = paths.iter().flat_map(|(p, _)| p.iter().copied()).collect();
    bounds(&pts)
        .map(|(x, y, mx, my)| (x, y, mx - x, my - y))
        .unwrap_or((0.0, 0.0, 0.0, 0.0))
}

fn point_in_polygon(point: (f32, f32), points: &[(f32, f32)]) -> bool {
    let mut inside = false;
    for i in 0..points.len() {
        let (x1, y1) = points[i];
        let (x2, y2) = points[(i + 1) % points.len()];
        if (y1 > point.1) != (y2 > point.1) && point.0 < (x2 - x1) * (point.1 - y1) / (y2 - y1) + x1
        {
            inside = !inside;
        }
    }
    inside
}

fn fill_gradient_rings(
    canvas: &mut Canvas<'_>,
    rings: &[&[(f32, f32)]],
    rule: FillRule,
    mut color_at: impl FnMut((f32, f32)) -> Option<Rgba<u8>>,
) {
    let mut crossings: Vec<(f32, i32)> = Vec::new();
    let edges = rings.iter().map(|ring| ring.len()).sum();
    let min_y = rings
        .iter()
        .flat_map(|r| r.iter().map(|p| p.1))
        .fold(f32::INFINITY, f32::min)
        .floor()
        .max(0.0) as i32;
    let max_y = rings
        .iter()
        .flat_map(|r| r.iter().map(|p| p.1))
        .fold(f32::NEG_INFINITY, f32::max)
        .ceil()
        .min(canvas.img.height() as f32 - 1.0) as i32;
    for y in min_y..=max_y {
        if !canvas.charge_scanline(edges) {
            return;
        }
        crossings.clear();
        let scan_y = y as f32 + 0.5;
        for ring in rings {
            if ring.len() < 3 {
                continue;
            }
            for (i, &(x0, y0)) in ring.iter().enumerate() {
                let (x1, y1) = ring[(i + 1) % ring.len()];
                if (y0 <= scan_y && y1 > scan_y) || (y1 <= scan_y && y0 > scan_y) {
                    let x = x0 + (scan_y - y0) * (x1 - x0) / (y1 - y0);
                    if x.is_finite() {
                        crossings.push((x, if y1 > y0 { 1 } else { -1 }));
                    }
                }
            }
        }
        crossings.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut winding = 0;
        let mut entered = 0.0;
        for &(x, direction) in &crossings {
            let was_inside = winding != 0;
            winding = match rule {
                FillRule::NonZero => winding + direction,
                FillRule::EvenOdd => winding ^ 1,
            };
            match (was_inside, winding != 0) {
                (false, true) => entered = x,
                (true, false) => {
                    let x0 = entered.floor().max(0.0) as i32;
                    let x1 = x.ceil().min(canvas.img.width() as f32 - 1.0) as i32;
                    for px in x0..=x1 {
                        if canvas.remaining() == 0 {
                            return;
                        }
                        let color = color_at((px as f32 + 0.5, scan_y)).unwrap_or(Rgba([0; 4]));
                        if !canvas.sample_blend(px, y, color) {
                            return;
                        }
                    }
                }
                _ => {}
            }
        }
    }
}

fn unsupported_effect_notes(svg: &str) -> Vec<String> {
    let mut notes = Vec::new();
    for (needle, label) in [
        ("filter=", "filter effects"),
        ("mask=", "masks"),
        ("clip-path=", "clip paths"),
        ("feGaussianBlur", "blur effects"),
        ("<image", "embedded image elements"),
        ("<foreignObject", "foreign objects"),
    ] {
        if svg.contains(needle) && notes.len() < 32 {
            notes.push(format!(
                "SVG PNG fallback does not render {label}; retained in SVG."
            ));
        }
    }
    if svg.contains("<text") && svg.contains("<tspan") && notes.len() < 32 {
        notes.push(
            "SVG PNG fallback simplifies nested tspan positioning and styling; retained in SVG."
                .to_owned(),
        );
    }
    for needle in ["href=\"http", "href='http", "href=\"//", "href='//"] {
        if svg.contains(needle) && notes.len() < 32 {
            notes.push(
                "SVG PNG fallback does not resolve external resources; retained in SVG.".to_owned(),
            );
            break;
        }
    }
    if svg.contains("<text") && notes.len() < 32 {
        // Text is handled by the bounded local-font pass; this note is reserved for effects
        // nested in text that the pass intentionally does not interpret (e.g. tspans).
        if svg.contains("<tspan") {
            notes.push(
                "SVG PNG fallback simplifies nested tspan styling; retained in SVG.".to_owned(),
            );
        }
    }
    notes
}

/// Which points a filled path covers when its subpaths overlap: SVG's `fill-rule`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum FillRule {
    NonZero,
    EvenOdd,
}

/// Whether a polyline is stroked as-is (`Open`) or joined back to its first point and fillable (`Closed`).
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Outline {
    Open,
    Closed,
}

/// Axis-aligned rectangle in pixel coordinates.
#[derive(Clone, Copy)]
pub(super) struct PixelRect {
    x: f32,
    y: f32,
    w: f32,
    h: f32,
}

/// Line width (in pixels) and colour used to stroke a line or outline.
#[derive(Clone, Copy)]
pub(super) struct Pen {
    width: f32,
    color: Rgba<u8>,
}

/// Stroke, fill, fill rule and stroke width (in pixels) used to draw one element.
#[derive(Clone, Copy)]
struct Paint {
    stroke: Option<Rgba<u8>>,
    fill: Option<PaintServer>,
    fill_rule: FillRule,
    stroke_width: f32,
}

#[derive(Clone, Copy)]
enum PaintServer {
    Solid(Rgba<u8>),
    Gradient(usize),
}

#[derive(Clone)]
struct Gradient {
    kind: GradientKind,
    x1: f32,
    y1: f32,
    x2: f32,
    y2: f32,
    radius: f32,
    stops: Vec<(f32, Rgba<u8>)>,
    object_bbox: bool,
}

#[derive(Clone, Copy)]
enum GradientKind {
    Linear,
    Radial,
}

/// Presentation attributes and the transform in effect for one element. Each element inherits
/// its parent's attributes and overrides the ones it sets itself, and its `transform` applies
/// inside its parent's.
#[derive(Clone, Copy)]
struct Style {
    stroke: Option<Rgba<u8>>,
    fill: Option<PaintServer>,
    fill_rule: FillRule,
    /// In the element's own user units.
    stroke_width: f32,
    /// From the element's user units to the root `<svg>`'s.
    transform: Matrix,
}

impl Style {
    /// SVG's initial values: a black fill, no stroke and no transform.
    fn initial() -> Self {
        Self {
            stroke: None,
            fill: Some(PaintServer::Solid(Rgba([0, 0, 0, 255]))),
            fill_rule: FillRule::NonZero,
            stroke_width: 2.0,
            transform: Matrix::IDENTITY,
        }
    }

    /// This style with the attributes `e` sets itself applied on top.
    fn with(mut self, e: &BytesStart<'_>, gradients: &HashMap<String, usize>) -> Self {
        if let Some(s) = attr_str(e, "stroke") {
            self.stroke = parse_svg_color(&s);
        }
        if let Some(f) = attr_str(e, "fill") {
            self.fill = parse_paint(&f, gradients);
        }
        match attr_str(e, "fill-rule").as_deref().map(str::trim) {
            Some("evenodd") => self.fill_rule = FillRule::EvenOdd,
            Some("nonzero") => self.fill_rule = FillRule::NonZero,
            _ => {}
        }
        if let Some(sw) = attr_f32(e, "stroke-width") {
            self.stroke_width = sw;
        }
        if let Some(own) = attr_str(e, "transform")
            .as_deref()
            .and_then(parse_transform)
        {
            self.transform = self.transform.then_inner(own);
        }
        self
    }

    /// The paint for drawing through `device`, the map from user units to pixels.
    fn paint(self, device: Matrix) -> Paint {
        Paint {
            stroke: self.stroke,
            fill: self.fill,
            fill_rule: self.fill_rule,
            stroke_width: self.stroke_width * device.length_scale(),
        }
    }
}

/// Visits elements in document order and keeps the style each open element passes on to its
/// children, so a `<g fill="none" stroke="...">` outlines the shapes inside it.
struct Walker<'a, 'b> {
    canvas: &'a mut Canvas<'b>,
    /// From the root `<svg>`'s user units to pixels.
    view: Matrix,
    /// The initial style, then one entry per open element.
    styles: Vec<Style>,
    elements: usize,
    gradients: &'a HashMap<String, usize>,
    gradient_data: &'a [Gradient],
    notes: &'a mut Vec<String>,
    fonts: &'a mut FontSystem,
    swash: &'a mut SwashCache,
    text: Option<TextState>,
}

struct TextState {
    y: f32,
    cursor: f32,
    font_size: f32,
    family: String,
    fill: Rgba<u8>,
    device: Matrix,
}

impl Walker<'_, '_> {
    fn start_text(&mut self, e: &BytesStart<'_>) {
        let inherited = self.styles.last().copied().unwrap_or_else(Style::initial);
        let style = inherited.with(e, self.gradients);
        let size = attr_f32(e, "font-size").unwrap_or(16.0).clamp(1.0, 256.0);
        let family = attr_str(e, "font-family")
            .unwrap_or_else(|| "sans-serif".to_owned())
            .split(',')
            .next()
            .unwrap_or("sans-serif")
            .trim()
            .trim_matches(['\"', '\''])
            .to_owned();
        let color = match style.fill {
            Some(PaintServer::Solid(c)) => c,
            Some(PaintServer::Gradient(_)) => Rgba([0, 0, 0, 0]),
            None => Rgba([0, 0, 0, 255]),
        };
        let (x, y) = (
            attr_f32(e, "x").unwrap_or(0.0),
            attr_f32(e, "y").unwrap_or(0.0),
        );
        self.text = Some(TextState {
            y,
            cursor: x,
            font_size: size,
            family,
            fill: color,
            device: self.view.then_inner(style.transform),
        });
    }

    fn text_event(&mut self, event: &quick_xml::events::BytesText<'_>) {
        let Ok(decoded) = event.decode() else { return };
        let Ok(text) = quick_xml::escape::unescape(&decoded) else {
            return;
        };
        let Some(state) = self.text.as_mut() else {
            return;
        };
        if text.len() > 16_384 {
            return;
        }
        if self.fonts.db().faces().next().is_none() {
            if !self.notes.iter().any(|note| note.contains("local fonts")) {
                self.notes.push("SVG PNG fallback skipped text because no local fonts are available; retained in SVG.".to_owned());
            }
            return;
        }
        let raster_font_size = state.font_size * SUPERSAMPLE as f32;
        let metrics = Metrics::new(raster_font_size, raster_font_size * 1.25);
        let mut buffer = Buffer::new(self.fonts, metrics);
        let family = match state.family.to_ascii_lowercase().as_str() {
            "serif" => Family::Serif,
            "monospace" => Family::Monospace,
            "sans-serif" => Family::SansSerif,
            _ => Family::Name(&state.family),
        };
        buffer.set_size(self.fonts, Some(4096.0), Some(raster_font_size * 2.0));
        buffer.set_wrap(self.fonts, Wrap::None);
        buffer.set_text(
            self.fonts,
            &text,
            Attrs::new().family(family),
            Shaping::Advanced,
        );
        let mut advance = 0.0;
        for run in buffer.layout_runs() {
            for glyph in run.glyphs {
                let physical = glyph.physical((0.0, 0.0), 1.0);
                let Some(image) = self
                    .swash
                    .get_image_uncached(self.fonts, physical.cache_key)
                else {
                    continue;
                };
                let supersample = SUPERSAMPLE as f32;
                let left = state.cursor + (glyph.x + image.placement.left as f32) / supersample;
                let top = state.y - state.font_size
                    + (glyph.y + run.line_y - image.placement.top as f32) / supersample;
                let right = left + image.placement.width as f32 / supersample;
                let bottom = top + image.placement.height as f32 / supersample;
                let corners = [
                    state.device.apply((left, top)),
                    state.device.apply((right, top)),
                    state.device.apply((left, bottom)),
                    state.device.apply((right, bottom)),
                ];
                if !corners.iter().all(|(x, y)| x.is_finite() && y.is_finite()) {
                    continue;
                }
                let min_x = corners
                    .iter()
                    .map(|point| point.0)
                    .fold(f32::INFINITY, f32::min);
                let max_x = corners
                    .iter()
                    .map(|point| point.0)
                    .fold(f32::NEG_INFINITY, f32::max);
                let min_y = corners
                    .iter()
                    .map(|point| point.1)
                    .fold(f32::INFINITY, f32::min);
                let max_y = corners
                    .iter()
                    .map(|point| point.1)
                    .fold(f32::NEG_INFINITY, f32::max);
                let x0 = min_x.floor().clamp(0.0, self.canvas.img.width() as f32) as i32;
                let x1 = max_x.ceil().clamp(0.0, self.canvas.img.width() as f32) as i32;
                let y0 = min_y.floor().clamp(0.0, self.canvas.img.height() as f32) as i32;
                let y1 = max_y.ceil().clamp(0.0, self.canvas.img.height() as f32) as i32;
                for y in y0..y1 {
                    for x in x0..x1 {
                        let local = state.device.inverse_apply((x as f32 + 0.5, y as f32 + 0.5));
                        let gx = ((local.0 - left) * supersample).floor() as i32;
                        let gy = ((local.1 - top) * supersample).floor() as i32;
                        let alpha = if gx >= 0
                            && gy >= 0
                            && gx < image.placement.width as i32
                            && gy < image.placement.height as i32
                        {
                            let index =
                                ((gy as u32 * image.placement.width + gx as u32) * 4) as usize;
                            image.data.get(index).copied().unwrap_or(0)
                        } else {
                            0
                        };
                        let mut color = state.fill;
                        color[3] = ((u16::from(color[3]) * u16::from(alpha)) / 255) as u8;
                        if !self.canvas.sample_blend(x, y, color) {
                            return;
                        }
                    }
                }
            }
            advance += run.line_w;
        }
        state.cursor += advance / SUPERSAMPLE as f32;
    }

    fn end_text(&mut self) {
        self.text = None;
    }
    /// Draw `e` if it is a shape, and pass its style on when it has children. Returns `false` once
    /// the element or pixel budget is spent. The element budget also bounds the nesting depth.
    fn element(&mut self, e: &BytesStart<'_>, has_children: bool) -> bool {
        if self.elements >= MAX_SVG_ELEMENTS || self.canvas.budget == 0 {
            return false;
        }
        self.elements += 1;
        let inherited = self.styles.last().copied().unwrap_or_else(Style::initial);
        let style = inherited.with(e, self.gradients);
        let tag = local_name(e.name().as_ref());
        let device = self.view.then_inner(style.transform);
        let mut cx = DrawContext {
            canvas: self.canvas,
            device,
            paint: style.paint(device),
            gradient_matrix: self.view.then_inner(style.transform),
        };
        cx.draw_element(&tag, e, self.gradient_data, self.notes);
        if has_children {
            self.styles.push(style);
        }
        true
    }

    /// Close the innermost open element.
    fn end(&mut self) {
        if self.styles.len() > 1 {
            self.styles.pop();
        }
    }
}

/// Smallest SVG extent (pt) rasterized, so degenerate sizes still yield a visible image.
pub(crate) const MIN_SVG_EXTENT_PT: f32 = 8.0;
/// Fallback pixels per point; 2x keeps the PNG sharp on high-DPI displays.
const FALLBACK_PX_PER_PT: f32 = 2.0;
/// Lower bound (px) of a fallback PNG side, so tiny shapes stay legible.
const MIN_FALLBACK_PX: f32 = 16.0;
/// Upper bound (px) of the longer fallback PNG side, to cap memory and file size. Both sides
/// scale by the same factor, so the PNG keeps the frame's aspect ratio when a viewer stretches it.
const MAX_FALLBACK_PX: f32 = 1024.0;
/// Samples per pixel along each axis. Geometry is drawn at this multiple and box-filtered down,
/// which anti-aliases the hard-edged scanline fills.
pub(super) const SUPERSAMPLE: u32 = 2;
const MAX_SVG_ELEMENTS: usize = presentlib_ir::security::SVG_FALLBACK_ELEMENT_LIMIT;
pub(super) const MAX_POLY_POINTS: usize = 4_096;
pub(super) const MAX_PATH_SUBPATHS: usize = 256;
const MAX_PIXEL_BLENDS: usize = 16_000_000;
const MAX_SCAN_WORK: usize = 16_000_000;
/// Stroke radius cap in supersampled pixels (64 output pixels).
pub(super) const MAX_STROKE_RAD_PX: f32 = 64.0 * SUPERSAMPLE as f32;
const MAX_GRADIENT_STOPS: usize = 64;

pub(super) struct Canvas<'a> {
    img: &'a mut RgbaImage,
    budget: usize,
    scan_work: usize,
}

struct GradientBuilder {
    id: String,
    order: usize,
    gradient: Gradient,
}

impl<'a> Canvas<'a> {
    fn new(img: &'a mut RgbaImage) -> Self {
        Self {
            img,
            budget: MAX_PIXEL_BLENDS,
            scan_work: MAX_SCAN_WORK,
        }
    }

    fn blend(&mut self, x: i32, y: i32, c: Rgba<u8>) -> bool {
        let Some(next) = self.budget.checked_sub(1) else {
            return false;
        };
        self.budget = next;
        blend_px(self.img, x, y, c);
        true
    }

    fn remaining(&self) -> usize {
        self.budget
    }

    fn charge_scanline(&mut self, edges: usize) -> bool {
        let work = edges.saturating_mul((usize::BITS - edges.leading_zeros() + 1) as usize);
        let Some(remaining) = self.scan_work.checked_sub(work) else {
            self.budget = 0;
            return false;
        };
        self.scan_work = remaining;
        true
    }

    /// Spend the shared raster budget for one sampled text pixel, including transparent samples.
    fn sample_blend(&mut self, x: i32, y: i32, color: Rgba<u8>) -> bool {
        let Some(next) = self.budget.checked_sub(1) else {
            return false;
        };
        self.budget = next;
        if color[3] > 0 {
            blend_px(self.img, x, y, color);
        }
        true
    }
}

/// Rasterize basic SVG geometry (`<rect>`, `<circle>`, `<ellipse>`, `<line>`, `<polyline>`,
/// `<polygon>`, `<path>`) into an RGBA PNG for the OOXML `asvg:svgBlip` fallback image.
pub fn rasterize_svg_fallback_png(svg: &str, width_pt: f32, height_pt: f32) -> Vec<u8> {
    let mut fonts = FontSystem::new();
    rasterize_svg_fallback_with_fonts(svg, width_pt, height_pt, &mut fonts).0
}

/// Rasterize supported SVG features and return notes when effects are not represented by this
/// bounded fallback renderer. The original SVG remains separately embedded by the caller.
pub fn rasterize_svg_fallback_with_fonts(
    svg: &str,
    width_pt: f32,
    height_pt: f32,
    fonts: &mut FontSystem,
) -> (Vec<u8>, Vec<String>) {
    if svg.len() as u64 > presentlib_ir::security::limits().asset_bytes {
        return (
            encode_png(&RgbaImage::new(1, 1)),
            vec!["SVG PNG fallback exceeds its input byte budget; retained in SVG.".into()],
        );
    }
    let width_pt = if width_pt.is_finite() {
        width_pt
    } else {
        120.0
    };
    let height_pt = if height_pt.is_finite() {
        height_pt
    } else {
        120.0
    };
    let (w_px, h_px) = fallback_size(width_pt, height_pt);
    let mut img = RgbaImage::new(w_px * SUPERSAMPLE, h_px * SUPERSAMPLE);
    let mut canvas = Canvas::new(&mut img);
    let view = viewport(svg, w_px * SUPERSAMPLE, h_px * SUPERSAMPLE);
    let (gradients, gradient_ids) = collect_gradients(svg);
    let mut notes = unsupported_effect_notes(svg);
    let mut swash = SwashCache::new();
    let mut walker = Walker {
        canvas: &mut canvas,
        view,
        styles: vec![Style::initial()],
        elements: 0,
        gradients: &gradient_ids,
        gradient_data: &gradients,
        notes: &mut notes,
        fonts,
        swash: &mut swash,
        text: None,
    };

    let mut reader = Reader::from_str(svg);
    let mut buf = Vec::new();
    loop {
        let more = match reader.read_event_into(&mut buf) {
            Ok(Event::Start(e)) => {
                let is_text = local_name(e.name().as_ref()) == "text";
                if is_text {
                    walker.start_text(&e);
                }
                walker.element(&e, true)
            }
            Ok(Event::Empty(e)) => walker.element(&e, false),
            Ok(Event::Text(e)) => {
                walker.text_event(&e);
                true
            }
            Ok(Event::End(e)) => {
                if local_name(e.name().as_ref()) == "text" {
                    walker.end_text();
                }
                walker.end();
                true
            }
            Ok(Event::Eof) | Err(_) => false,
            _ => true,
        };
        if !more {
            break;
        }
        buf.clear();
    }

    if walker.elements == MAX_SVG_ELEMENTS || walker.canvas.budget == 0 {
        notes.push("SVG PNG fallback reached its rendering budget; retained in SVG.".into());
    }
    (encode_png(&downsample(&img, SUPERSAMPLE)), notes)
}

/// Output size in pixels for a frame of `width_pt` x `height_pt`: one scale for both axes.
fn fallback_size(width_pt: f32, height_pt: f32) -> (u32, u32) {
    let (w_pt, h_pt) = (
        width_pt.max(MIN_SVG_EXTENT_PT),
        height_pt.max(MIN_SVG_EXTENT_PT),
    );
    let px_per_pt = FALLBACK_PX_PER_PT.min(MAX_FALLBACK_PX / w_pt.max(h_pt));
    let side = |pt: f32| {
        (pt * px_per_pt)
            .round()
            .clamp(MIN_FALLBACK_PX, MAX_FALLBACK_PX) as u32
    };
    (side(w_pt), side(h_pt))
}

/// Box-filter `img` down by `factor` on each axis. Colour is averaged with alpha weights, so
/// transparent samples do not darken the anti-aliased edges.
fn downsample(img: &RgbaImage, factor: u32) -> RgbaImage {
    if factor <= 1 {
        return img.clone();
    }
    let samples = factor * factor;
    RgbaImage::from_fn(img.width() / factor, img.height() / factor, |x, y| {
        let mut acc = [0u32; 4];
        for sy in 0..factor {
            for sx in 0..factor {
                let p = img.get_pixel(x * factor + sx, y * factor + sy);
                let a = u32::from(p[3]);
                for (sum, &channel) in acc.iter_mut().zip(&p.0[..3]) {
                    *sum += u32::from(channel) * a;
                }
                acc[3] += a;
            }
        }
        if acc[3] == 0 {
            return Rgba([0, 0, 0, 0]);
        }
        let colour = |i: usize| ((acc[i] + acc[3] / 2) / acc[3]) as u8;
        let alpha = ((acc[3] + samples / 2) / samples) as u8;
        Rgba([colour(0), colour(1), colour(2), alpha])
    })
}

/// Rendering context bundling the destination image, the map from user units to pixels, and the
/// paint.
struct DrawContext<'a, 'b> {
    canvas: &'a mut Canvas<'b>,
    device: Matrix,
    paint: Paint,
    gradient_matrix: Matrix,
}

impl DrawContext<'_, '_> {
    fn draw_element(
        &mut self,
        tag: &str,
        e: &BytesStart<'_>,
        gradients: &[Gradient],
        _notes: &mut Vec<String>,
    ) {
        match tag {
            "rect" => self.draw_rect(e, gradients),
            "circle" => self.draw_circle(e, gradients),
            "ellipse" => self.draw_ellipse(e, gradients),
            "line" => self.draw_line(e),
            "polyline" => self.draw_poly(e, Outline::Open, gradients),
            "polygon" => self.draw_poly(e, Outline::Closed, gradients),
            "path" => self.draw_path(e, gradients),
            _ => {}
        }
    }

    /// The point named by the `x` and `y` attributes, in user units (0 when missing).
    fn user_point(e: &BytesStart<'_>, x: &str, y: &str) -> (f32, f32) {
        (attr_f32(e, x).unwrap_or(0.0), attr_f32(e, y).unwrap_or(0.0))
    }

    fn draw_rect(&mut self, e: &BytesStart<'_>, gradients: &[Gradient]) {
        let (x, y) = Self::user_point(e, "x", "y");
        let (w, h) = Self::user_point(e, "width", "height");
        let (mut rx, mut ry) = (
            attr_f32(e, "rx").unwrap_or(0.0),
            attr_f32(e, "ry").unwrap_or(0.0),
        );
        if rx == 0.0 {
            rx = ry;
        }
        if ry == 0.0 {
            ry = rx;
        }
        let corners: Vec<_> = rounded_rect_points(x, y, w, h, rx, ry, 8)
            .into_iter()
            .map(|p| self.device.apply(p))
            .collect();
        let rounded = rx > 0.0 || ry > 0.0;
        if let Some(fc) = self.solid_fill_at(
            self.device.apply((x + w * 0.5, y + h * 0.5)),
            (x, y, w, h),
            gradients,
        ) {
            if self.device.is_axis_aligned() {
                let ((x0, y0), (x1, y1)) =
                    (self.device.apply((x, y)), self.device.apply((x + w, y + h)));
                let rect = PixelRect {
                    x: x0.min(x1),
                    y: y0.min(y1),
                    w: (x1 - x0).abs(),
                    h: (y1 - y0).abs(),
                };
                if rounded {
                    self.fill_polygon_paint(&corners, fc, (x, y, w, h), gradients);
                } else if !self.fill_rect_paint(rect, fc, (x, y, w, h), gradients) {
                    fill_rect(self.canvas, rect, fc);
                }
            } else {
                self.fill_polygon_paint(&corners, fc, (x, y, w, h), gradients);
            }
        }
        if let Some(pen) = self.pen() {
            stroke_poly(self.canvas, &corners, Outline::Closed, pen);
        }
    }

    /// The stroke pen, or `None` when the element has no stroke.
    fn pen(&self) -> Option<Pen> {
        self.paint.stroke.map(|color| Pen {
            width: self.paint.stroke_width,
            color,
        })
    }

    fn draw_circle(&mut self, e: &BytesStart<'_>, gradients: &[Gradient]) {
        let r = attr_f32(e, "r").unwrap_or(0.0);
        self.draw_ellipse_shape(Self::user_point(e, "cx", "cy"), (r, r), gradients);
    }

    fn draw_ellipse(&mut self, e: &BytesStart<'_>, gradients: &[Gradient]) {
        let radii = Self::user_point(e, "rx", "ry");
        self.draw_ellipse_shape(Self::user_point(e, "cx", "cy"), radii, gradients);
    }

    /// An ellipse with `center` and `radii` in user units. A rotated or skewed one is drawn as a
    /// polygon.
    /// An ellipse with `center` and `radii` in user units. Under a rotation or skew it is drawn
    /// as a polygon.
    fn draw_ellipse_shape(
        &mut self,
        center: (f32, f32),
        radii: (f32, f32),
        gradients: &[Gradient],
    ) {
        let m = self.device;
        let ring: Vec<(f32, f32)> = if m.is_axis_aligned() {
            let (center, radii) = (m.apply(center), (radii.0 * m.a.abs(), radii.1 * m.d.abs()));
            let user_center = m.inverse_apply(center);
            let user_radii = (
                radii.0 / m.a.abs().max(f32::EPSILON),
                radii.1 / m.d.abs().max(f32::EPSILON),
            );
            let user_bounds = (
                user_center.0 - user_radii.0,
                user_center.1 - user_radii.1,
                user_radii.0 * 2.0,
                user_radii.1 * 2.0,
            );
            if let Some(fc) = self.solid_fill_at(center, user_bounds, gradients) {
                self.fill_ellipse_gradient(center, radii, fc, gradients);
            }
            ellipse_points(center, radii, 32)
        } else {
            let ring: Vec<(f32, f32)> = ellipse_points(center, radii, 32)
                .into_iter()
                .map(|p| m.apply(p))
                .collect();
            if let Some(fc) = self.solid_fill_at(
                m.apply(center),
                (
                    center.0 - radii.0,
                    center.1 - radii.1,
                    radii.0 * 2.0,
                    radii.1 * 2.0,
                ),
                gradients,
            ) {
                if matches!(self.paint.fill, Some(PaintServer::Solid(_))) {
                    fill_polygon(self.canvas, &ring, fc);
                } else {
                    self.fill_polygon_paint(
                        &ring,
                        fc,
                        (
                            center.0 - radii.0,
                            center.1 - radii.1,
                            radii.0 * 2.0,
                            radii.1 * 2.0,
                        ),
                        gradients,
                    );
                }
            }
            ring
        };
        if let Some(pen) = self.pen() {
            stroke_poly(self.canvas, &ring, Outline::Closed, pen);
        }
    }

    fn draw_line(&mut self, e: &BytesStart<'_>) {
        let p1 = self.device.apply(Self::user_point(e, "x1", "y1"));
        let p2 = self.device.apply(Self::user_point(e, "x2", "y2"));
        if let Some(color) = self.paint.stroke.or(match self.paint.fill {
            Some(PaintServer::Solid(color)) => Some(color),
            _ => None,
        }) {
            let pen = Pen {
                width: self.paint.stroke_width,
                color,
            };
            draw_thick_line(self.canvas, p1, p2, pen);
        }
    }

    fn draw_poly(&mut self, e: &BytesStart<'_>, outline: Outline, gradients: &[Gradient]) {
        if let Some(pts_str) = attr_str(e, "points") {
            let pts = parse_points(&pts_str);
            self.draw_subpaths(vec![(pts, outline)], gradients);
        }
    }

    fn draw_path(&mut self, e: &BytesStart<'_>, gradients: &[Gradient]) {
        if let Some(d) = attr_str(e, "d")
            && d.len() <= presentlib_ir::security::SVG_FALLBACK_PATH_BYTES
        {
            self.draw_subpaths(parse_path_subpaths(&d), gradients);
        }
    }

    /// Fill the closed subpaths together under the fill rule, so inner rings can cut holes, then
    /// stroke every subpath. Points are in user units.
    fn draw_subpaths(&mut self, subpaths: Vec<(Vec<(f32, f32)>, Outline)>, gradients: &[Gradient]) {
        let user_sub_bounds = bounds_of_subpaths(&subpaths);
        let user_device = self.device;
        let local_closed: Vec<Vec<(f32, f32)>> = subpaths
            .iter()
            .filter(|(_, outline)| *outline == Outline::Closed)
            .map(|(points, _)| points.clone())
            .collect();
        let subpaths: Vec<(Vec<(f32, f32)>, Outline)> = subpaths
            .into_iter()
            .map(|(pts, outline)| {
                (
                    pts.into_iter().map(|p| self.device.apply(p)).collect(),
                    outline,
                )
            })
            .collect();
        let fill_color = match self.paint.fill {
            Some(PaintServer::Solid(c)) => Some(c),
            Some(PaintServer::Gradient(_)) => Some(Rgba([0, 0, 0, 0])),
            None => None,
        };
        if let Some(fc) = fill_color {
            let closed: Vec<&[(f32, f32)]> = subpaths
                .iter()
                .filter(|(_, outline)| *outline == Outline::Closed)
                .map(|(pts, _)| pts.as_slice())
                .collect();
            if matches!(self.paint.fill, Some(PaintServer::Solid(_))) {
                fill_rings(self.canvas, &closed, self.paint.fill_rule, fc);
            } else {
                self.fill_rings_paint(
                    &closed,
                    &local_closed,
                    fc,
                    user_sub_bounds,
                    user_device,
                    gradients,
                );
            }
        }
        if let Some(pen) = self.pen() {
            for (pts, outline) in &subpaths {
                stroke_poly(self.canvas, pts, *outline, pen);
            }
        }
    }

    fn solid_fill_at(
        &self,
        point: (f32, f32),
        bounds: (f32, f32, f32, f32),
        gradients: &[Gradient],
    ) -> Option<Rgba<u8>> {
        match self.paint.fill? {
            PaintServer::Solid(c) => Some(c),
            PaintServer::Gradient(i) => {
                let gradient = gradients.get(i)?;
                let coordinate = if gradient.object_bbox {
                    let local = self.device.inverse_apply(point);
                    (
                        (local.0 - bounds.0) / bounds.2.max(f32::EPSILON),
                        (local.1 - bounds.1) / bounds.3.max(f32::EPSILON),
                    )
                } else {
                    self.gradient_matrix.inverse_apply(point)
                };
                sample_gradient(gradient, coordinate)
            }
        }
    }

    fn fill_rings_paint(
        &mut self,
        rings: &[&[(f32, f32)]],
        local_rings: &[Vec<(f32, f32)>],
        _: Rgba<u8>,
        _user_bounds: (f32, f32, f32, f32),
        shape_device: Matrix,
        gradients: &[Gradient],
    ) {
        let Some(fill) = self.paint.fill else { return };
        let local_paths: Vec<(Vec<(f32, f32)>, Outline)> = local_rings
            .iter()
            .map(|points| (points.clone(), Outline::Closed))
            .collect();
        let local_bounds = bounds_of_subpaths(&local_paths);
        let gradient = match fill {
            PaintServer::Gradient(i) => gradients.get(i),
            PaintServer::Solid(_) => None,
        };
        let Some(gradient) = gradient else { return };
        fill_gradient_rings(self.canvas, rings, self.paint.fill_rule, |pixel| {
            let coordinate = if gradient.object_bbox {
                let local_point = shape_device.inverse_apply(pixel);
                (
                    (local_point.0 - local_bounds.0) / local_bounds.2.max(f32::EPSILON),
                    (local_point.1 - local_bounds.1) / local_bounds.3.max(f32::EPSILON),
                )
            } else {
                self.gradient_matrix.inverse_apply(pixel)
            };
            sample_gradient(gradient, coordinate)
        });
    }

    fn fill_ellipse_gradient(
        &mut self,
        center: (f32, f32),
        radii: (f32, f32),
        color: Rgba<u8>,
        gradients: &[Gradient],
    ) {
        let Some(fill) = self.paint.fill else { return };
        if matches!(fill, PaintServer::Solid(_)) {
            return;
        }
        let pixel_radii = (radii.0 * SUPERSAMPLE as f32, radii.1 * SUPERSAMPLE as f32);
        let x0 = (center.0 - pixel_radii.0).floor().max(0.0) as i32;
        let y0 = (center.1 - pixel_radii.1).floor().max(0.0) as i32;
        let x1 = (center.0 + pixel_radii.0)
            .ceil()
            .min(self.canvas.img.width() as f32) as i32;
        let y1 = (center.1 + pixel_radii.1)
            .ceil()
            .min(self.canvas.img.height() as f32) as i32;
        let user_bounds = (
            self.device.inverse_apply(center).0 - radii.0 / self.device.a.abs().max(f32::EPSILON),
            self.device.inverse_apply(center).1 - radii.1 / self.device.d.abs().max(f32::EPSILON),
            radii.0 / self.device.a.abs().max(f32::EPSILON) * 2.0,
            radii.1 / self.device.d.abs().max(f32::EPSILON) * 2.0,
        );
        for y in y0..y1 {
            for x in x0..x1 {
                if self.canvas.remaining() == 0 {
                    return;
                }
                let dx = (x as f32 + 0.5 - center.0) / pixel_radii.0.max(f32::EPSILON);
                let dy = (y as f32 + 0.5 - center.1) / pixel_radii.1.max(f32::EPSILON);
                if dx * dx + dy * dy <= 1.0 {
                    let pixel = (x as f32 + 0.5, y as f32 + 0.5);
                    if let Some(c) = self.solid_fill_at(pixel, user_bounds, gradients) {
                        self.canvas.blend(x, y, c);
                    } else {
                        self.canvas.blend(x, y, color);
                    }
                }
            }
        }
    }

    fn fill_rect_paint(
        &mut self,
        rect: PixelRect,
        _: Rgba<u8>,
        user_bounds: (f32, f32, f32, f32),
        gradients: &[Gradient],
    ) -> bool {
        let Some(fill) = self.paint.fill else {
            return true;
        };
        if matches!(fill, PaintServer::Solid(_)) {
            return false;
        }
        let x0 = rect.x.floor().max(0.0) as i32;
        let y0 = rect.y.floor().max(0.0) as i32;
        let x1 = (rect.x + rect.w).ceil().min(self.canvas.img.width() as f32) as i32;
        let y1 = (rect.y + rect.h)
            .ceil()
            .min(self.canvas.img.height() as f32) as i32;
        for y in y0..y1 {
            for x in x0..x1 {
                if self.canvas.remaining() == 0 {
                    return true;
                }
                let pixel = (x as f32 + 0.5, y as f32 + 0.5);
                if let Some(c) = self.solid_fill_at(pixel, user_bounds, gradients)
                    && !self.canvas.blend(x, y, c)
                {
                    return true;
                }
            }
        }
        true
    }

    fn fill_polygon_paint(
        &mut self,
        pts: &[(f32, f32)],
        _: Rgba<u8>,
        user_bounds: (f32, f32, f32, f32),
        gradients: &[Gradient],
    ) -> bool {
        let Some(fill) = self.paint.fill else {
            return true;
        };
        let Some((min_x, min_y, max_x, max_y)) = bounds(pts) else {
            return true;
        };
        if let PaintServer::Solid(color) = fill {
            fill_polygon_rule(self.canvas, pts, self.paint.fill_rule, color);
            return true;
        }
        let element_bounds = if user_bounds.2 > 0.0 && user_bounds.3 > 0.0 {
            user_bounds
        } else {
            let min = self.device.inverse_apply((min_x, min_y));
            let max = self.device.inverse_apply((max_x, max_y));
            (min.0, min.1, max.0 - min.0, max.1 - min.1)
        };
        for y in
            min_y.floor().max(0.0) as i32..max_y.ceil().min(self.canvas.img.height() as f32) as i32
        {
            for x in min_x.floor().max(0.0) as i32
                ..max_x.ceil().min(self.canvas.img.width() as f32) as i32
            {
                if self.canvas.remaining() == 0 {
                    return true;
                }
                if point_in_polygon((x as f32 + 0.5, y as f32 + 0.5), pts) {
                    let pixel = (x as f32 + 0.5, y as f32 + 0.5);
                    if let Some(c) = self.solid_fill_at(pixel, element_bounds, gradients)
                        && !self.canvas.blend(x, y, c)
                    {
                        return true;
                    }
                }
            }
        }
        true
    }
}

/// Play-button circle radius as a fraction of the poster's shorter side.
const PLAY_CIRCLE_RATIO: f32 = 0.22;
/// Smallest play-button circle radius (px), so it stays visible on small posters.
const PLAY_CIRCLE_MIN_PX: f32 = 12.0;
/// Largest play-button circle radius (px), so it stays proportionate on large posters.
const PLAY_CIRCLE_MAX_PX: f32 = 36.0;
/// Triangle back edge offset left of the circle centre, as a fraction of the circle radius.
const PLAY_TRI_BACK: f32 = 0.28;
/// Triangle half-height, as a fraction of the circle radius.
const PLAY_TRI_HALF_HEIGHT: f32 = 0.42;
/// Triangle tip offset right of the circle centre, as a fraction of the circle radius.
const PLAY_TRI_TIP: f32 = 0.48;

/// Generate a crisp dark-slate play-button poster PNG for `<video>` / `<audio>` without a poster image.
pub fn generate_media_poster_png(is_video: bool, width_pt: f32, height_pt: f32) -> Vec<u8> {
    let w = (width_pt.max(60.0) * 1.5).round().clamp(80.0, 640.0) as u32;
    let h = (height_pt.max(40.0) * 1.5).round().clamp(50.0, 360.0) as u32;
    let bg = if is_video {
        Rgba([24, 32, 46, 255])
    } else {
        Rgba([32, 41, 56, 255])
    };
    let mut img = RgbaImage::from_pixel(w, h, bg);
    let mut canvas = Canvas::new(&mut img);
    let cx = w as f32 * 0.5;
    let cy = h as f32 * 0.5;
    let r = (w.min(h) as f32 * PLAY_CIRCLE_RATIO).clamp(PLAY_CIRCLE_MIN_PX, PLAY_CIRCLE_MAX_PX);
    fill_ellipse(&mut canvas, (cx, cy), (r, r), Rgba([255, 255, 255, 45]));
    let tri = [
        (cx - r * PLAY_TRI_BACK, cy - r * PLAY_TRI_HALF_HEIGHT),
        (cx + r * PLAY_TRI_TIP, cy),
        (cx - r * PLAY_TRI_BACK, cy + r * PLAY_TRI_HALF_HEIGHT),
    ];
    fill_polygon(&mut canvas, &tri, Rgba([255, 255, 255, 235]));
    encode_png(&img)
}

fn encode_png(img: &RgbaImage) -> Vec<u8> {
    let mut out = Vec::new();
    let enc = PngEncoder::new(Cursor::new(&mut out));
    let _ = enc.write_image(
        img.as_raw(),
        img.width(),
        img.height(),
        ColorType::Rgba8.into(),
    );
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn thin_ribbon_fallback_covers_its_frame_to_the_edges() {
        let svg = r##"<svg viewBox="474 120 266 3.9" preserveAspectRatio="none">
          <path d="M474 120H740V123.9H474Z" fill="#009D9A" fill-opacity="0.85"/>
        </svg>"##;
        let png = rasterize_svg_fallback_png(svg, 266.0, 3.9);
        let image = image::load_from_memory(&png).unwrap().to_rgba8();
        for (x, y) in [(0, 0), (image.width() - 1, image.height() - 1)] {
            assert!(
                image.get_pixel(x, y).0[3] > 200,
                "transparent edge at {x}, {y}"
            );
        }
    }

    #[test]
    fn hostile_nan_polygons_and_huge_strokes_do_not_panic_or_hang() {
        let mut pts = String::from("inf,0 -inf,100 ");
        for i in 0..30 {
            let x = if i % 2 == 0 { 10 } else { 90 };
            pts.push_str(&format!("{x},0 {x},100 "));
        }
        let svg = format!(
            r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 inf inf">
                <polygon points="{pts}" fill="red" stroke="blue" stroke-width="5000"/>
                <line x1="0" y1="0" x2="200" y2="200" stroke="green" stroke-width="5000"/>
                <g transform="scale(1e30) rotate(45)"><rect width="10" height="10" stroke="red"/><circle r="5"/></g>
                <g transform="matrix(0 0 0 0 0 0)"><path d="M0 0H10V10Z" stroke="red"/></g>
            </svg>"##
        );
        let png = rasterize_svg_fallback_png(&svg, 120.0, 120.0);
        assert!(png.starts_with(b"\x89PNG"));
    }

    #[test]
    fn shapes_inherit_fill_and_stroke_from_their_groups() {
        // 24 x 8 pt is 48 x 16 px: one pixel per user unit.
        let svg = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 48 16">
            <g fill="none" stroke="#ff0000" stroke-width="2"><rect x="2" y="2" width="12" height="12"/></g>
            <g fill="none"><g fill="#00ff00"><rect x="18" y="2" width="12" height="12"/></g></g>
            <rect x="34" y="2" width="12" height="12"/>
        </svg>"##;
        let png = rasterize_svg_fallback_png(svg, 24.0, 8.0);
        let img = image::load_from_memory(&png)
            .expect("fallback decodes")
            .to_rgba8();
        assert_eq!((img.width(), img.height()), (48, 16));
        let px = |x, y| img.get_pixel(x, y).0;

        // The outlined rect: a red edge and an empty inside.
        let [r, g, _, a] = px(2, 8);
        assert!(r > 200 && g < 60 && a > 200, "edge {:?}", px(2, 8));
        assert_eq!(px(8, 8)[3], 0, "the inside is not filled");
        // The inner group's fill overrides the outer group's.
        let [r, g, _, a] = px(24, 8);
        assert!(g > 200 && r < 60 && a > 200, "inner fill {:?}", px(24, 8));
        // After the groups close, a shape gets SVG's initial black fill again.
        assert_eq!(px(40, 8), [0, 0, 0, 255]);
    }

    #[test]
    fn transformed_compound_paths_keep_their_holes() {
        // 32 x 16 pt is 64 x 32 px: two pixels per user unit.
        let svg = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 32 16">
            <path d="M2 2H14V14H2Z M5 5H11V11H5Z" fill="#ff0000" fill-rule="evenodd"/>
            <g transform="translate(16 0) scale(0.5)">
                <path d="M0 0H32V32H0Z M8 8V24H24V8Z" fill="#0000ff"/>
            </g>
        </svg>"##;
        let png = rasterize_svg_fallback_png(svg, 32.0, 16.0);
        let img = image::load_from_memory(&png)
            .expect("fallback decodes")
            .to_rgba8();
        let px = |x, y| img.get_pixel(x, y).0;

        // Even-odd: the inner square is a hole although both rings wind the same way.
        assert_eq!(px(6, 16), [255, 0, 0, 255]);
        assert_eq!(px(16, 16)[3], 0, "even-odd hole");
        // Non-zero: the inner ring winds the other way, as a font's counters do, so it is a hole
        // too. The group's transform moves the square to the right half at half size.
        assert_eq!(px(34, 16), [0, 0, 255, 255]);
        assert_eq!(px(48, 16)[3], 0, "non-zero hole");
        assert_eq!(px(62, 30), [0, 0, 255, 255]);
    }

    #[test]
    fn rounded_rect_and_arc_paths_leave_pixel_evidence() {
        let rounded = r##"<svg viewBox="0 0 32 16"><rect x="1" y="1" width="14" height="14" rx="5" fill="#ff0000"/><path d="M18 14 A6 6 0 0 1 30 14 L30 15 L18 15 Z" fill="#0000ff"/><path d="M18 2 a6 6 0 0 0 12 0 l0 4 h-12 z" fill="#00ff00"/></svg>"##;
        let png = rasterize_svg_fallback_png(rounded, 16.0, 8.0);
        let image = image::load_from_memory(&png).unwrap().to_rgba8();
        assert_eq!(
            image.get_pixel(1, 1).0[3],
            0,
            "rounded corner remains transparent"
        );
        assert!(
            image.get_pixel(7, 7).0[0] > 200,
            "rounded rectangle body is red"
        );
        assert!(
            image.get_pixel(22, 13).0[2] > 100,
            "absolute A arc fills its closed shape"
        );
        assert!(
            image.get_pixel(22, 3).0[1] > 100,
            "relative a arc fills its closed shape"
        );
    }

    #[test]
    fn local_linear_and_radial_gradients_render_endpoint_pixels() {
        let svg = r##"<svg viewBox="0 0 32 16"><defs><linearGradient id="g"><stop offset="0" stop-color="#ff0000"/><stop offset="1" stop-color="#0000ff"/></linearGradient><radialGradient id="r"><stop offset="0" stop-color="#00ff00"/><stop offset="1" stop-color="#000000"/></radialGradient></defs><rect x="0" y="0" width="16" height="16" fill="url(#g)"/><rect x="16" y="0" width="16" height="16" fill="url(#r)"/></svg>"##;
        let png = rasterize_svg_fallback_png(svg, 16.0, 8.0);
        let image = image::load_from_memory(&png).unwrap().to_rgba8();
        assert!(image.get_pixel(1, 8).0[0] > image.get_pixel(14, 8).0[0]);
        assert!(image.get_pixel(1, 8).0[2] < image.get_pixel(14, 8).0[2]);
        assert!(image.get_pixel(24, 4).0[1] > image.get_pixel(31, 4).0[1]);
    }

    #[test]
    fn object_bbox_gradients_follow_path_local_bounds_through_transforms() {
        let svg = r##"<svg viewBox="0 0 40 20" preserveAspectRatio="none"><defs>
          <linearGradient id="g"><stop offset="0" stop-color="#ff0000"/><stop offset="1" stop-color="#0000ff"/></linearGradient>
        </defs><g transform="translate(10 2) scale(1.5)">
          <path d="M2 2H18V10H2Z" fill="url(#g)"/>
        </g></svg>"##;
        let png = rasterize_svg_fallback_png(svg, 40.0, 20.0);
        let img = image::load_from_memory(&png).unwrap().to_rgba8();
        let left = img.get_pixel(34, 22).0;
        let right = img.get_pixel(55, 22).0;
        assert!(left[0] > left[2], "local left gradient sample {left:?}");
        assert!(right[2] > right[0], "local right gradient sample {right:?}");
    }

    #[test]
    fn compound_gradient_fills_preserve_evenodd_and_nonzero_holes() {
        let svg = r##"<svg viewBox="0 0 32 16" preserveAspectRatio="none"><defs>
          <linearGradient id="g"><stop offset="0" stop-color="#ff0000"/><stop offset="1" stop-color="#0000ff"/></linearGradient>
        </defs><path d="M2 2H14V14H2Z M5 5H11V11H5Z" fill="url(#g)" fill-rule="evenodd"/>
        <path d="M18 2H30V14H18Z M21 5V11H27V5Z" fill="url(#g)"/>
        </svg>"##;
        let png = rasterize_svg_fallback_png(svg, 32.0, 16.0);
        let img = image::load_from_memory(&png).unwrap().to_rgba8();
        assert!(img.get_pixel(6, 8).0[3] > 200, "outer even-odd ring filled");
        assert_eq!(
            img.get_pixel(16, 16).0[3],
            0,
            "even-odd center remains a hole"
        );
        assert!(
            img.get_pixel(38, 8).0[3] > 200,
            "outer non-zero ring filled"
        );
        assert_eq!(
            img.get_pixel(48, 16).0[3],
            0,
            "non-zero center remains a hole"
        );
    }

    #[test]
    fn radial_gradient_uses_displaced_focus_for_sampling() {
        let svg = r##"<svg viewBox="0 0 20 10"><defs>
          <radialGradient id="r" cx="50%" cy="50%" r="50%" fx="25%" fy="50%">
            <stop offset="0" stop-color="#00ff00"/><stop offset="1" stop-color="#000000"/>
          </radialGradient>
        </defs><rect width="20" height="10" fill="url(#r)"/></svg>"##;
        let png = rasterize_svg_fallback_png(svg, 20.0, 10.0);
        let img = image::load_from_memory(&png).unwrap().to_rgba8();
        let at_focus = img.get_pixel(5, 5).0;
        let at_center = img.get_pixel(10, 5).0;
        assert!(
            at_focus[1] < at_center[1],
            "focus sample {at_focus:?}, center {at_center:?}"
        );
    }

    #[test]
    fn later_local_gradient_references_keep_their_definition_indices() {
        let svg = r##"<svg viewBox="0 0 30 10"><defs><linearGradient id="a"><stop offset="0" stop-color="#ff0000"/><stop offset="1" stop-color="#ff0000"/></linearGradient><linearGradient id="b"><stop offset="0" stop-color="#0000ff"/><stop offset="1" stop-color="#0000ff"/></linearGradient></defs><rect width="10" height="10" fill="url(#a)"/><rect x="10" width="10" height="10" fill="url(#b)"/></svg>"##;
        let png = rasterize_svg_fallback_png(svg, 30.0, 10.0);
        let image = image::load_from_memory(&png).unwrap().to_rgba8();
        assert!(image.get_pixel(10, 10).0[0] > 200);
        assert!(image.get_pixel(30, 10).0[2] > 200);
    }

    #[test]
    fn local_font_text_rasterizes_and_unsupported_effects_are_diagnosed() {
        let svg = r##"<svg viewBox="0 0 120 40"><text x="4" y="30" font-family="sans-serif" font-size="22" fill="#172d38">Fallback</text><rect width="3" height="3" filter="url(#blur)"/></svg>"##;
        let mut fonts = FontSystem::new();
        let (png, notes) = rasterize_svg_fallback_with_fonts(svg, 60.0, 20.0, &mut fonts);
        let image = image::load_from_memory(&png).unwrap().to_rgba8();
        assert!(
            image.pixels().filter(|pixel| pixel.0[3] > 0).count() > 100,
            "local font yields glyph pixels"
        );
        assert!(
            notes.iter().any(|note| note.contains("filter effects")),
            "unsupported effect note: {notes:?}"
        );
        assert!(
            svg.contains("<text"),
            "source SVG remains authored and retained by the embedding caller"
        );
    }

    #[test]
    fn text_element_transforms_move_glyph_pixels_in_the_png_fallback() {
        fn alpha_bounds(png: &[u8]) -> (u32, u32, u32, u32) {
            let image = image::load_from_memory(png).unwrap().to_rgba8();
            let mut pixels = image
                .enumerate_pixels()
                .filter(|(_, _, pixel)| pixel.0[3] > 0)
                .map(|(x, y, _)| (x, y));
            let (first_x, first_y) = pixels.next().expect("text produces PNG pixels");
            pixels.fold(
                (first_x, first_y, first_x, first_y),
                |(min_x, min_y, max_x, max_y), (x, y)| {
                    (min_x.min(x), min_y.min(y), max_x.max(x), max_y.max(y))
                },
            )
        }

        let mut fonts = FontSystem::new();
        let plain = r##"<svg viewBox="0 0 100 40" preserveAspectRatio="none"><text x="5" y="30" font-size="16" fill="#000">Glyph</text></svg>"##;
        let moved = r##"<svg viewBox="0 0 100 40" preserveAspectRatio="none"><text transform="translate(10 0)" x="5" y="30" font-size="16" fill="#000">Glyph</text></svg>"##;
        let (plain_png, _) = rasterize_svg_fallback_with_fonts(plain, 50.0, 20.0, &mut fonts);
        let (moved_png, _) = rasterize_svg_fallback_with_fonts(moved, 50.0, 20.0, &mut fonts);
        let plain = alpha_bounds(&plain_png);
        let moved = alpha_bounds(&moved_png);

        assert_eq!(moved.0, plain.0 + 10, "translated PNG ink left edge");
        assert_eq!(moved.2, plain.2 + 10, "translated PNG ink right edge");
        assert_eq!(
            (moved.1, moved.3),
            (plain.1, plain.3),
            "vertical ink bounds"
        );
    }

    #[test]
    fn solid_and_gradient_scanlines_charge_edge_work_before_blending() {
        let ring = [(0.0, 0.0), (10.0, 0.0), (10.0, 10.0), (0.0, 10.0)];
        for gradient in [false, true] {
            let mut image = RgbaImage::new(16, 16);
            let mut canvas = Canvas::new(&mut image);
            canvas.scan_work = 1;
            let color = Rgba([90, 100, 110, 255]);
            if gradient {
                fill_gradient_rings(&mut canvas, &[&ring], FillRule::NonZero, |_| Some(color));
            } else {
                fill_rings(&mut canvas, &[&ring], FillRule::NonZero, color);
            }
            assert_eq!(canvas.remaining(), 0);
            assert!(image.pixels().all(|pixel| pixel[3] == 0));
        }
    }

    #[test]
    fn external_images_are_not_resolved_by_the_fallback() {
        let svg = r#"<svg viewBox="0 0 20 10"><image href="https://example.invalid/a.png" width="20" height="10"/></svg>"#;
        let (png, notes) =
            rasterize_svg_fallback_with_fonts(svg, 20.0, 10.0, &mut FontSystem::new());
        let image = image::load_from_memory(&png).unwrap().to_rgba8();
        assert!(image.pixels().all(|pixel| pixel.0[3] == 0));
        assert!(notes.iter().any(|note| note.contains("external resources")));
    }
}
