//! Pure-Rust PNG fallback generators for `<svg>`, `<icon>`, and `<video>`/`<audio>` elements.

use std::io::Cursor;

use image::codecs::png::PngEncoder;
use image::{ColorType, ImageEncoder, Rgba, RgbaImage};
use presentlib_ir::Color;
use quick_xml::Reader;
use quick_xml::events::{BytesStart, Event};

/// Maps SVG user units to pixel coordinates (uniform scale, centred in the image).
#[derive(Clone, Copy)]
struct Viewport {
    scale: f32,
    ox: f32,
    oy: f32,
}

impl Viewport {
    fn new(svg: &str, w_px: u32, h_px: u32) -> Self {
        let (vx, vy, vw, vh) = parse_viewbox(svg).unwrap_or((0.0, 0.0, w_px as f32, h_px as f32));
        let sx = w_px as f32 / vw.max(1.0);
        let sy = h_px as f32 / vh.max(1.0);
        let scale = sx.min(sy);
        Self {
            scale,
            ox: (w_px as f32 - vw * scale) * 0.5 - vx * scale,
            oy: (h_px as f32 - vh * scale) * 0.5 - vy * scale,
        }
    }

    fn tx(self, x: f32) -> f32 {
        self.ox + x * self.scale
    }

    fn ty(self, y: f32) -> f32 {
        self.oy + y * self.scale
    }
}

/// Whether a polyline is stroked as-is (`Open`) or joined back to its first point and fillable (`Closed`).
#[derive(Clone, Copy, PartialEq, Eq)]
enum Outline {
    Open,
    Closed,
}

/// Axis-aligned rectangle in pixel coordinates.
#[derive(Clone, Copy)]
struct PixelRect {
    x: f32,
    y: f32,
    w: f32,
    h: f32,
}

/// Line width (in pixels) and colour used to stroke a line or outline.
#[derive(Clone, Copy)]
struct Pen {
    width: f32,
    color: Rgba<u8>,
}

/// Stroke, fill and stroke width (in pixels) used to draw one element.
#[derive(Clone, Copy)]
struct Paint {
    stroke: Option<Rgba<u8>>,
    fill: Option<Rgba<u8>>,
    stroke_width: f32,
}

/// Presentation attributes of the root `<svg>`, inherited by every shape.
struct RootStyle {
    stroke: Option<Rgba<u8>>,
    fill: Option<Rgba<u8>>,
    stroke_width: f32,
}

impl RootStyle {
    fn new() -> Self {
        Self {
            stroke: None,
            fill: Some(Rgba([0, 0, 0, 255])),
            stroke_width: 2.0,
        }
    }

    fn absorb(&mut self, e: &BytesStart<'_>) {
        if let Some(s) = attr_str(e, "stroke") {
            self.stroke = parse_svg_color(&s);
        }
        if let Some(f) = attr_str(e, "fill") {
            self.fill = parse_svg_color(&f);
        }
        if let Some(sw) = attr_f32(e, "stroke-width") {
            self.stroke_width = sw;
        }
    }

    fn paint_for(&self, e: &BytesStart<'_>, view: Viewport) -> Paint {
        Paint {
            stroke: attr_str(e, "stroke")
                .map(|s| parse_svg_color(&s))
                .unwrap_or(self.stroke),
            fill: attr_str(e, "fill")
                .map(|s| parse_svg_color(&s))
                .unwrap_or(self.fill),
            stroke_width: attr_f32(e, "stroke-width").unwrap_or(self.stroke_width) * view.scale,
        }
    }
}

/// Smallest SVG extent (pt) rasterized, so degenerate sizes still yield a visible image.
const MIN_SVG_EXTENT_PT: f32 = 8.0;
/// Fallback pixels per point; 2x keeps the PNG sharp on high-DPI displays.
const FALLBACK_PX_PER_PT: f32 = 2.0;
/// Lower bound (px) of a fallback PNG side, so tiny shapes stay legible.
const MIN_FALLBACK_PX: f32 = 16.0;
/// Upper bound (px) of a fallback PNG side, to cap memory and file size.
const MAX_FALLBACK_PX: f32 = 512.0;
const MAX_SVG_ELEMENTS: usize = 2_048;
const MAX_POLY_POINTS: usize = 4_096;
const MAX_PATH_SUBPATHS: usize = 256;
const MAX_PIXEL_BLENDS: usize = 16_000_000;
const MAX_STROKE_RAD_PX: f32 = 64.0;

struct Canvas<'a> {
    img: &'a mut RgbaImage,
    budget: usize,
}

impl<'a> Canvas<'a> {
    fn new(img: &'a mut RgbaImage) -> Self {
        Self {
            img,
            budget: MAX_PIXEL_BLENDS,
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
}

/// Rasterize basic SVG geometry (`<rect>`, `<circle>`, `<ellipse>`, `<line>`, `<polyline>`,
/// `<polygon>`, `<path>`) into an RGBA PNG for the OOXML `asvg:svgBlip` fallback image.
pub fn rasterize_svg_fallback_png(svg: &str, width_pt: f32, height_pt: f32) -> Vec<u8> {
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
    let w_px = (width_pt.max(MIN_SVG_EXTENT_PT) * FALLBACK_PX_PER_PT)
        .round()
        .clamp(MIN_FALLBACK_PX, MAX_FALLBACK_PX) as u32;
    let h_px = (height_pt.max(MIN_SVG_EXTENT_PT) * FALLBACK_PX_PER_PT)
        .round()
        .clamp(MIN_FALLBACK_PX, MAX_FALLBACK_PX) as u32;
    let mut img = RgbaImage::new(w_px, h_px);
    let mut canvas = Canvas::new(&mut img);
    let view = Viewport::new(svg, w_px, h_px);
    let mut root = RootStyle::new();

    let mut reader = Reader::from_str(svg);
    let mut buf = Vec::new();
    let mut elements = 0usize;
    loop {
        match reader.read_event_into(&mut buf) {
            Ok(Event::Start(e)) | Ok(Event::Empty(e)) => {
                let tag = local_name(e.name().as_ref());
                if tag == "svg" {
                    root.absorb(&e);
                } else {
                    if elements >= MAX_SVG_ELEMENTS || canvas.budget == 0 {
                        break;
                    }
                    elements += 1;
                    let paint = root.paint_for(&e, view);
                    let mut cx = DrawContext {
                        canvas: &mut canvas,
                        view,
                        paint,
                    };
                    cx.draw_element(&tag, &e);
                }
            }
            Ok(Event::Eof) | Err(_) => break,
            _ => {}
        }
        buf.clear();
    }

    encode_png(&img)
}

/// Rendering context bundling the destination image, viewport transformation, and paint properties.
struct DrawContext<'a, 'b> {
    canvas: &'a mut Canvas<'b>,
    view: Viewport,
    paint: Paint,
}

impl DrawContext<'_, '_> {
    fn draw_element(&mut self, tag: &str, e: &BytesStart<'_>) {
        match tag {
            "rect" => self.draw_rect(e),
            "circle" => self.draw_circle(e),
            "ellipse" => self.draw_ellipse(e),
            "line" => self.draw_line(e),
            "polyline" => self.draw_poly(e, Outline::Open),
            "polygon" => self.draw_poly(e, Outline::Closed),
            "path" => self.draw_path(e),
            _ => {}
        }
    }

    fn draw_rect(&mut self, e: &BytesStart<'_>) {
        let x = self.view.tx(attr_f32(e, "x").unwrap_or(0.0));
        let y = self.view.ty(attr_f32(e, "y").unwrap_or(0.0));
        let rw = attr_f32(e, "width").unwrap_or(0.0) * self.view.scale;
        let rh = attr_f32(e, "height").unwrap_or(0.0) * self.view.scale;
        if let Some(fc) = self.paint.fill {
            let rect = PixelRect { x, y, w: rw, h: rh };
            fill_rect(self.canvas, rect, fc);
        }
        if let Some(pen) = self.pen() {
            stroke_poly(
                self.canvas,
                &[(x, y), (x + rw, y), (x + rw, y + rh), (x, y + rh)],
                Outline::Closed,
                pen,
            );
        }
    }

    /// The stroke pen, or `None` when the element has no stroke.
    fn pen(&self) -> Option<Pen> {
        self.paint.stroke.map(|color| Pen {
            width: self.paint.stroke_width,
            color,
        })
    }

    fn draw_circle(&mut self, e: &BytesStart<'_>) {
        let cx = self.view.tx(attr_f32(e, "cx").unwrap_or(0.0));
        let cy = self.view.ty(attr_f32(e, "cy").unwrap_or(0.0));
        let r = attr_f32(e, "r").unwrap_or(0.0) * self.view.scale;
        self.draw_ellipse_shape((cx, cy), (r, r));
    }

    fn draw_ellipse(&mut self, e: &BytesStart<'_>) {
        let cx = self.view.tx(attr_f32(e, "cx").unwrap_or(0.0));
        let cy = self.view.ty(attr_f32(e, "cy").unwrap_or(0.0));
        let rx = attr_f32(e, "rx").unwrap_or(0.0) * self.view.scale;
        let ry = attr_f32(e, "ry").unwrap_or(0.0) * self.view.scale;
        self.draw_ellipse_shape((cx, cy), (rx, ry));
    }

    fn draw_ellipse_shape(&mut self, center: (f32, f32), radii: (f32, f32)) {
        if let Some(fc) = self.paint.fill {
            fill_ellipse(self.canvas, center, radii, fc);
        }
        if let Some(pen) = self.pen() {
            let pts = ellipse_points(center, radii, 32);
            stroke_poly(self.canvas, &pts, Outline::Closed, pen);
        }
    }

    fn draw_line(&mut self, e: &BytesStart<'_>) {
        let p1 = (
            self.view.tx(attr_f32(e, "x1").unwrap_or(0.0)),
            self.view.ty(attr_f32(e, "y1").unwrap_or(0.0)),
        );
        let p2 = (
            self.view.tx(attr_f32(e, "x2").unwrap_or(0.0)),
            self.view.ty(attr_f32(e, "y2").unwrap_or(0.0)),
        );
        if let Some(color) = self.paint.stroke.or(self.paint.fill) {
            let pen = Pen {
                width: self.paint.stroke_width,
                color,
            };
            draw_thick_line(self.canvas, p1, p2, pen);
        }
    }

    fn draw_poly(&mut self, e: &BytesStart<'_>, outline: Outline) {
        if let Some(pts_str) = attr_str(e, "points") {
            let pts: Vec<(f32, f32)> = parse_points(&pts_str)
                .into_iter()
                .map(|(x, y)| (self.view.tx(x), self.view.ty(y)))
                .collect();
            self.draw_outline(&pts, outline);
        }
    }

    fn draw_path(&mut self, e: &BytesStart<'_>) {
        if let Some(d) = attr_str(e, "d") {
            for (sub, outline) in parse_path_subpaths(&d) {
                let pts: Vec<(f32, f32)> = sub
                    .into_iter()
                    .map(|(x, y)| (self.view.tx(x), self.view.ty(y)))
                    .collect();
                self.draw_outline(&pts, outline);
            }
        }
    }

    /// Fill (closed shapes only) then stroke a polyline already in pixel coordinates.
    fn draw_outline(&mut self, pts: &[(f32, f32)], outline: Outline) {
        if outline == Outline::Closed
            && let Some(fc) = self.paint.fill
        {
            fill_polygon(self.canvas, pts, fc);
        }
        if let Some(pen) = self.pen() {
            stroke_poly(self.canvas, pts, outline, pen);
        }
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

/// Extracts `(min_x, min_y, width, height)` from an SVG's `viewBox` attribute.
fn parse_viewbox(svg: &str) -> Option<(f32, f32, f32, f32)> {
    let lower = svg.to_ascii_lowercase();
    let idx = lower.find("viewbox=")?;
    let rest = svg[idx + 8..].trim_start();
    let q = rest.chars().next()?;
    let inner = rest.get(1..)?.split(q).next()?;
    let nums: Vec<f32> = inner
        .split(|c: char| c.is_ascii_whitespace() || c == ',')
        .filter(|s| !s.is_empty())
        .filter_map(|s| s.parse::<f32>().ok().filter(|v| v.is_finite()))
        .collect();
    (nums.len() == 4 && nums[2] > 0.0 && nums[3] > 0.0)
        .then(|| (nums[0], nums[1], nums[2], nums[3]))
}

fn local_name(bytes: &[u8]) -> String {
    let s = std::str::from_utf8(bytes).unwrap_or("");
    s.rsplit_once(':').map(|(_, l)| l).unwrap_or(s).to_string()
}

fn attr_str(e: &BytesStart<'_>, key: &str) -> Option<String> {
    for a in e.attributes().flatten() {
        if std::str::from_utf8(a.key.as_ref()).ok()? == key {
            return a.unescape_value().ok().map(|s| s.into_owned());
        }
    }
    None
}

fn attr_f32(e: &BytesStart<'_>, key: &str) -> Option<f32> {
    attr_str(e, key)?
        .trim()
        .trim_end_matches("px")
        .parse::<f32>()
        .ok()
        .filter(|v| v.is_finite())
}

fn parse_svg_color(raw: &str) -> Option<Rgba<u8>> {
    let t = raw.trim();
    if t.eq_ignore_ascii_case("none") || t.eq_ignore_ascii_case("transparent") {
        return None;
    }
    if let Some(c) = Color::from_hex(t) {
        return Some(Rgba([c.r, c.g, c.b, (c.a * 255.0).round() as u8]));
    }
    match t.to_ascii_lowercase().as_str() {
        "black" | "currentcolor" => Some(Rgba([0, 0, 0, 255])),
        "white" => Some(Rgba([255, 255, 255, 255])),
        "red" => Some(Rgba([220, 38, 38, 255])),
        "blue" => Some(Rgba([37, 99, 235, 255])),
        "green" => Some(Rgba([22, 163, 74, 255])),
        _ => None,
    }
}

fn blend_px(img: &mut RgbaImage, x: i32, y: i32, c: Rgba<u8>) {
    if x < 0 || y < 0 || x >= img.width() as i32 || y >= img.height() as i32 {
        return;
    }
    let dst = img.get_pixel_mut(x as u32, y as u32);
    let sa = c[3] as f32 / 255.0;
    let da = dst[3] as f32 / 255.0;
    let out_a = sa + da * (1.0 - sa);
    if out_a <= 0.001 {
        return;
    }
    for i in 0..3 {
        let v = (c[i] as f32 * sa + dst[i] as f32 * da * (1.0 - sa)) / out_a;
        dst[i] = v.round().clamp(0.0, 255.0) as u8;
    }
    dst[3] = (out_a * 255.0).round().clamp(0.0, 255.0) as u8;
}

fn fill_rect(canvas: &mut Canvas<'_>, rect: PixelRect, c: Rgba<u8>) {
    let PixelRect { x, y, w, h } = rect;
    if !x.is_finite() || !y.is_finite() || !w.is_finite() || !h.is_finite() || w <= 0.0 || h <= 0.0
    {
        return;
    }
    let x0 = x.floor().max(0.0) as i32;
    let y0 = y.floor().max(0.0) as i32;
    let x1 = (x + w).ceil().min(canvas.img.width() as f32) as i32;
    let y1 = (y + h).ceil().min(canvas.img.height() as f32) as i32;
    for py in y0..y1 {
        for px in x0..x1 {
            if !canvas.blend(px, py, c) {
                return;
            }
        }
    }
}

fn fill_ellipse(canvas: &mut Canvas<'_>, center: (f32, f32), radii: (f32, f32), c: Rgba<u8>) {
    let (cx, cy) = center;
    let (rx, ry) = radii;
    if !cx.is_finite()
        || !cy.is_finite()
        || !rx.is_finite()
        || !ry.is_finite()
        || rx <= 0.0
        || ry <= 0.0
    {
        return;
    }
    let x0 = (cx - rx).floor().max(0.0) as i32;
    let y0 = (cy - ry).floor().max(0.0) as i32;
    let x1 = (cx + rx).ceil().min(canvas.img.width() as f32) as i32;
    let y1 = (cy + ry).ceil().min(canvas.img.height() as f32) as i32;
    for py in y0..=y1 {
        for px in x0..=x1 {
            let dx = (px as f32 + 0.5 - cx) / rx;
            let dy = (py as f32 + 0.5 - cy) / ry;
            if dx * dx + dy * dy <= 1.0 && !canvas.blend(px, py, c) {
                return;
            }
        }
    }
}

fn ellipse_points(center: (f32, f32), radii: (f32, f32), steps: usize) -> Vec<(f32, f32)> {
    let (cx, cy) = center;
    let (rx, ry) = radii;
    (0..steps)
        .map(|i| {
            let a = (i as f32 / steps as f32) * std::f32::consts::TAU;
            (cx + rx * a.cos(), cy + ry * a.sin())
        })
        .collect()
}

/// Clip a line segment to `[-pad, w + pad] x [-pad, h + pad]` using Liang-Barsky.
fn clip_segment(
    p1: (f32, f32),
    p2: (f32, f32),
    bounds: (f32, f32, f32, f32),
) -> Option<((f32, f32), (f32, f32))> {
    let (min_x, min_y, max_x, max_y) = bounds;
    let dx = p2.0 - p1.0;
    let dy = p2.1 - p1.1;
    let mut t0 = 0.0f32;
    let mut t1 = 1.0f32;
    for (p, q) in [
        (-dx, p1.0 - min_x),
        (dx, max_x - p1.0),
        (-dy, p1.1 - min_y),
        (dy, max_y - p1.1),
    ] {
        if p.abs() < f32::EPSILON {
            if q < 0.0 {
                return None;
            }
        } else {
            let t = q / p;
            if p < 0.0 {
                if t > t1 {
                    return None;
                }
                t0 = t0.max(t);
            } else {
                if t < t0 {
                    return None;
                }
                t1 = t1.min(t);
            }
        }
    }
    Some((
        (p1.0 + t0 * dx, p1.1 + t0 * dy),
        (p1.0 + t1 * dx, p1.1 + t1 * dy),
    ))
}

fn draw_thick_line(canvas: &mut Canvas<'_>, p1: (f32, f32), p2: (f32, f32), pen: Pen) {
    if !p1.0.is_finite()
        || !p1.1.is_finite()
        || !p2.0.is_finite()
        || !p2.1.is_finite()
        || !pen.width.is_finite()
    {
        return;
    }
    let rad = (pen.width * 0.5).clamp(0.75, MAX_STROKE_RAD_PX);
    let Some((a, b)) = clip_segment(
        p1,
        p2,
        (
            -rad,
            -rad,
            canvas.img.width() as f32 + rad,
            canvas.img.height() as f32 + rad,
        ),
    ) else {
        return;
    };
    let dx = b.0 - a.0;
    let dy = b.1 - a.1;
    let dist = (dx * dx + dy * dy).sqrt().max(1.0);
    let step_px = (rad * 0.35).max(0.5);
    let steps = ((dist / step_px).ceil() as usize).clamp(1, 2048);
    for i in 0..=steps {
        if canvas.budget == 0 {
            return;
        }
        let t = i as f32 / steps as f32;
        fill_ellipse(canvas, (a.0 + dx * t, a.1 + dy * t), (rad, rad), pen.color);
    }
}

fn stroke_poly(canvas: &mut Canvas<'_>, pts: &[(f32, f32)], outline: Outline, pen: Pen) {
    if pts.len() < 2 {
        return;
    }
    for w in pts.windows(2).take(MAX_POLY_POINTS) {
        if canvas.budget == 0 {
            return;
        }
        draw_thick_line(canvas, w[0], w[1], pen);
    }
    if outline == Outline::Closed
        && let (Some(&first), Some(&last)) = (pts.first(), pts.last())
    {
        draw_thick_line(canvas, last, first, pen);
    }
}

fn fill_polygon(canvas: &mut Canvas<'_>, pts: &[(f32, f32)], c: Rgba<u8>) {
    let pts = &pts[..pts.len().min(MAX_POLY_POINTS)];
    if pts.len() < 3 || !pts.iter().all(|(x, y)| x.is_finite() && y.is_finite()) {
        return;
    }
    let min_y = pts
        .iter()
        .map(|p| p.1)
        .fold(f32::INFINITY, f32::min)
        .floor()
        .max(0.0) as i32;
    let max_y = pts
        .iter()
        .map(|p| p.1)
        .fold(f32::NEG_INFINITY, f32::max)
        .ceil()
        .min(canvas.img.height() as f32 - 1.0) as i32;
    for py in min_y..=max_y {
        if canvas.budget == 0 {
            return;
        }
        let y = py as f32 + 0.5;
        let mut x_intersections = Vec::new();
        for i in 0..pts.len() {
            let (x0, y0) = pts[i];
            let (x1, y1) = pts[(i + 1) % pts.len()];
            if (y0 <= y && y1 > y) || (y1 <= y && y0 > y) {
                let x = x0 + (y - y0) * (x1 - x0) / (y1 - y0);
                if x.is_finite() {
                    x_intersections.push(x);
                }
            }
        }
        x_intersections.sort_by(f32::total_cmp);
        for pair in x_intersections.as_chunks::<2>().0 {
            let x0 = pair[0].floor().max(0.0) as i32;
            let x1 = pair[1].ceil().min(canvas.img.width() as f32 - 1.0) as i32;
            for px in x0..=x1 {
                if !canvas.blend(px, py, c) {
                    return;
                }
            }
        }
    }
}

fn parse_points(raw: &str) -> Vec<(f32, f32)> {
    let nums: Vec<f32> = raw
        .split(|c: char| c.is_ascii_whitespace() || c == ',')
        .filter(|s| !s.is_empty())
        .filter_map(|s| s.parse::<f32>().ok().filter(|v| v.is_finite()))
        .take(MAX_POLY_POINTS * 2)
        .collect();
    nums.as_chunks::<2>()
        .0
        .iter()
        .map(|c| (c[0], c[1]))
        .collect()
}

/// Number of straight segments used to approximate each Bezier curve.
const CURVE_STEPS: usize = 6;

/// Walks the tokens produced by [`tokenize_path`].
struct PathTokens<'a> {
    tokens: &'a [String],
    pos: usize,
}

impl PathTokens<'_> {
    /// The command letter at the cursor, if the next token is a lone letter.
    fn peek_command(&self) -> Option<char> {
        let tok = self.tokens.get(self.pos)?;
        let mut chars = tok.chars();
        match (chars.next(), chars.next()) {
            (Some(c), None) if c.is_ascii_alphabetic() => Some(c),
            _ => None,
        }
    }

    fn skip(&mut self) {
        self.pos += 1;
    }

    fn number(&mut self) -> Option<f32> {
        let val = self
            .tokens
            .get(self.pos)?
            .parse::<f32>()
            .ok()
            .filter(|v| v.is_finite())?;
        self.pos += 1;
        Some(val)
    }

    fn pair(&mut self) -> Option<(f32, f32)> {
        let x = self.number()?;
        let y = self.number()?;
        Some((x, y))
    }
}

/// `p` offset by `base` when the command is relative (lower case), else `p` itself.
fn resolve(relative: bool, base: (f32, f32), p: (f32, f32)) -> (f32, f32) {
    if relative {
        (base.0 + p.0, base.1 + p.1)
    } else {
        p
    }
}

/// The subpaths collected so far plus the current point.
#[derive(Default)]
struct PathBuilder {
    subpaths: Vec<(Vec<(f32, f32)>, Outline)>,
    pts: Vec<(f32, f32)>,
    cur: (f32, f32),
    start: (f32, f32),
}

impl PathBuilder {
    fn flush(&mut self, outline: Outline) {
        if !self.pts.is_empty() && self.subpaths.len() < MAX_PATH_SUBPATHS {
            self.subpaths.push((std::mem::take(&mut self.pts), outline));
        } else {
            self.pts.clear();
        }
    }

    fn push_pt(&mut self, pt: (f32, f32)) {
        if self.pts.len() < MAX_POLY_POINTS {
            self.pts.push(pt);
        }
    }

    fn close(&mut self) {
        self.flush(Outline::Closed);
        self.cur = self.start;
    }

    fn finish(mut self) -> Vec<(Vec<(f32, f32)>, Outline)> {
        self.flush(Outline::Open);
        self.subpaths
    }

    /// Applies the command at the cursor. Returns the command that governs the
    /// following coordinates, or `None` when the arguments are incomplete.
    fn apply(&mut self, cmd: char, tokens: &mut PathTokens<'_>) -> Option<char> {
        let relative = cmd.is_ascii_lowercase();
        match cmd {
            'M' | 'm' => {
                self.flush(Outline::Open);
                let p = tokens.pair()?;
                self.cur = resolve(relative, self.cur, p);
                self.start = self.cur;
                self.push_pt(self.cur);
                return Some(if relative { 'l' } else { 'L' });
            }
            'L' | 'l' => {
                let p = tokens.pair()?;
                self.cur = resolve(relative, self.cur, p);
                self.push_pt(self.cur);
            }
            'H' | 'h' => {
                let x = tokens.number()?;
                self.cur.0 = if relative { self.cur.0 + x } else { x };
                self.push_pt(self.cur);
            }
            'V' | 'v' => {
                let y = tokens.number()?;
                self.cur.1 = if relative { self.cur.1 + y } else { y };
                self.push_pt(self.cur);
            }
            'Q' | 'q' => self.quadratic(relative, tokens)?,
            'C' | 'c' => self.cubic(relative, tokens)?,
            _ => tokens.skip(),
        }
        Some(cmd)
    }

    fn quadratic(&mut self, relative: bool, tokens: &mut PathTokens<'_>) -> Option<()> {
        let control = tokens.pair()?;
        let end = tokens.pair()?;
        let p0 = self.cur;
        let p1 = resolve(relative, p0, control);
        let p2 = resolve(relative, p0, end);
        for s in 1..=CURVE_STEPS {
            let t = s as f32 / CURVE_STEPS as f32;
            let u = 1.0 - t;
            self.push_pt((
                u * u * p0.0 + 2.0 * u * t * p1.0 + t * t * p2.0,
                u * u * p0.1 + 2.0 * u * t * p1.1 + t * t * p2.1,
            ));
        }
        self.cur = p2;
        Some(())
    }

    fn cubic(&mut self, relative: bool, tokens: &mut PathTokens<'_>) -> Option<()> {
        let c1 = tokens.pair()?;
        let c2 = tokens.pair()?;
        let end = tokens.pair()?;
        let p0 = self.cur;
        let p1 = resolve(relative, p0, c1);
        let p2 = resolve(relative, p0, c2);
        let p3 = resolve(relative, p0, end);
        for s in 1..=CURVE_STEPS {
            let t = s as f32 / CURVE_STEPS as f32;
            let u = 1.0 - t;
            self.push_pt((
                u * u * u * p0.0
                    + 3.0 * u * u * t * p1.0
                    + 3.0 * u * t * t * p2.0
                    + t * t * t * p3.0,
                u * u * u * p0.1
                    + 3.0 * u * u * t * p1.1
                    + 3.0 * u * t * t * p2.1
                    + t * t * t * p3.1,
            ));
        }
        self.cur = p3;
        Some(())
    }
}

fn parse_path_subpaths(d: &str) -> Vec<(Vec<(f32, f32)>, Outline)> {
    let tokens = tokenize_path(d);
    let mut cursor = PathTokens {
        tokens: &tokens,
        pos: 0,
    };
    let mut path = PathBuilder::default();
    let mut cmd = ' ';

    while cursor.pos < tokens.len() {
        if let Some(letter) = cursor.peek_command() {
            cmd = letter;
            cursor.skip();
            if cmd == 'Z' || cmd == 'z' {
                path.close();
                continue;
            }
        }
        match path.apply(cmd, &mut cursor) {
            Some(next) => cmd = next,
            None => break,
        }
    }
    path.finish()
}

fn tokenize_path(d: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    for ch in d.chars() {
        if ch.is_ascii_alphabetic() && ch != 'e' && ch != 'E' {
            if !cur.is_empty() {
                out.push(std::mem::take(&mut cur));
            }
            out.push(ch.to_string());
        } else if ch == ',' || ch.is_ascii_whitespace() {
            if !cur.is_empty() {
                out.push(std::mem::take(&mut cur));
            }
        } else if ch == '-' && !cur.is_empty() && !cur.ends_with(['e', 'E']) {
            out.push(std::mem::take(&mut cur));
            cur.push(ch);
        } else {
            cur.push(ch);
        }
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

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
            </svg>"##
        );
        let png = rasterize_svg_fallback_png(&svg, 120.0, 120.0);
        assert!(png.starts_with(b"\x89PNG"));
    }
}
