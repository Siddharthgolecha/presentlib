//! Pure-Rust PNG fallback generators for `<svg>`, `<icon>`, and `<video>`/`<audio>` elements.

mod parse;
mod path;
mod raster;

use std::io::Cursor;

use image::codecs::png::PngEncoder;
use image::{ColorType, ImageEncoder, Rgba, RgbaImage};
use quick_xml::Reader;
use quick_xml::events::{BytesStart, Event};

use self::parse::{attr_f32, attr_str, local_name, parse_svg_color, parse_viewbox};
use self::path::{parse_path_subpaths, parse_points};
use self::raster::{
    blend_px, draw_thick_line, ellipse_points, fill_ellipse, fill_polygon, fill_rect, stroke_poly,
};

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
pub(super) const MAX_POLY_POINTS: usize = 4_096;
pub(super) const MAX_PATH_SUBPATHS: usize = 256;
const MAX_PIXEL_BLENDS: usize = 16_000_000;
pub(super) const MAX_STROKE_RAD_PX: f32 = 64.0;

pub(super) struct Canvas<'a> {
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
