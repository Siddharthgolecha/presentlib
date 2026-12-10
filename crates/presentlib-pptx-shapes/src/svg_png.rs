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

/// Rasterize basic SVG geometry (`<rect>`, `<circle>`, `<ellipse>`, `<line>`, `<polyline>`,
/// `<polygon>`, `<path>`) into an RGBA PNG for the OOXML `asvg:svgBlip` fallback image.
pub fn rasterize_svg_fallback_png(svg: &str, width_pt: f32, height_pt: f32) -> Vec<u8> {
    let w_px = (width_pt.max(8.0) * 2.0).round().clamp(16.0, 512.0) as u32;
    let h_px = (height_pt.max(8.0) * 2.0).round().clamp(16.0, 512.0) as u32;
    let mut img = RgbaImage::new(w_px, h_px);
    let view = Viewport::new(svg, w_px, h_px);
    let mut root = RootStyle::new();

    let mut reader = Reader::from_str(svg);
    let mut buf = Vec::new();
    loop {
        match reader.read_event_into(&mut buf) {
            Ok(Event::Start(e)) | Ok(Event::Empty(e)) => {
                let tag = local_name(e.name().as_ref());
                if tag == "svg" {
                    root.absorb(&e);
                } else {
                    let paint = root.paint_for(&e, view);
                    draw_element(&mut img, view, paint, &tag, &e);
                }
            }
            Ok(Event::Eof) | Err(_) => break,
            _ => {}
        }
        buf.clear();
    }

    encode_png(&img)
}

fn draw_element(img: &mut RgbaImage, view: Viewport, paint: Paint, tag: &str, e: &BytesStart<'_>) {
    match tag {
        "rect" => draw_rect(img, view, paint, e),
        "circle" => draw_circle(img, view, paint, e),
        "ellipse" => draw_ellipse(img, view, paint, e),
        "line" => draw_line(img, view, paint, e),
        "polyline" => draw_poly(img, view, paint, e, false),
        "polygon" => draw_poly(img, view, paint, e, true),
        "path" => draw_path(img, view, paint, e),
        _ => {}
    }
}

fn draw_rect(img: &mut RgbaImage, view: Viewport, paint: Paint, e: &BytesStart<'_>) {
    let x = view.tx(attr_f32(e, "x").unwrap_or(0.0));
    let y = view.ty(attr_f32(e, "y").unwrap_or(0.0));
    let rw = attr_f32(e, "width").unwrap_or(0.0) * view.scale;
    let rh = attr_f32(e, "height").unwrap_or(0.0) * view.scale;
    if let Some(fc) = paint.fill {
        fill_rect(img, x, y, rw, rh, fc);
    }
    if let Some(sc) = paint.stroke {
        stroke_poly(
            img,
            &[(x, y), (x + rw, y), (x + rw, y + rh), (x, y + rh)],
            true,
            paint.stroke_width,
            sc,
        );
    }
}

fn draw_circle(img: &mut RgbaImage, view: Viewport, paint: Paint, e: &BytesStart<'_>) {
    let cx = view.tx(attr_f32(e, "cx").unwrap_or(0.0));
    let cy = view.ty(attr_f32(e, "cy").unwrap_or(0.0));
    let r = attr_f32(e, "r").unwrap_or(0.0) * view.scale;
    draw_ellipse_shape(img, paint, (cx, cy), (r, r));
}

fn draw_ellipse(img: &mut RgbaImage, view: Viewport, paint: Paint, e: &BytesStart<'_>) {
    let cx = view.tx(attr_f32(e, "cx").unwrap_or(0.0));
    let cy = view.ty(attr_f32(e, "cy").unwrap_or(0.0));
    let rx = attr_f32(e, "rx").unwrap_or(0.0) * view.scale;
    let ry = attr_f32(e, "ry").unwrap_or(0.0) * view.scale;
    draw_ellipse_shape(img, paint, (cx, cy), (rx, ry));
}

fn draw_ellipse_shape(img: &mut RgbaImage, paint: Paint, center: (f32, f32), radii: (f32, f32)) {
    let (cx, cy) = center;
    let (rx, ry) = radii;
    if let Some(fc) = paint.fill {
        fill_ellipse(img, cx, cy, rx, ry, fc);
    }
    if let Some(sc) = paint.stroke {
        let pts = ellipse_points(cx, cy, rx, ry, 32);
        stroke_poly(img, &pts, true, paint.stroke_width, sc);
    }
}

fn draw_line(img: &mut RgbaImage, view: Viewport, paint: Paint, e: &BytesStart<'_>) {
    let x1 = view.tx(attr_f32(e, "x1").unwrap_or(0.0));
    let y1 = view.ty(attr_f32(e, "y1").unwrap_or(0.0));
    let x2 = view.tx(attr_f32(e, "x2").unwrap_or(0.0));
    let y2 = view.ty(attr_f32(e, "y2").unwrap_or(0.0));
    if let Some(sc) = paint.stroke.or(paint.fill) {
        draw_thick_line(img, x1, y1, x2, y2, paint.stroke_width, sc);
    }
}

fn draw_poly(img: &mut RgbaImage, view: Viewport, paint: Paint, e: &BytesStart<'_>, closed: bool) {
    if let Some(pts_str) = attr_str(e, "points") {
        let pts: Vec<(f32, f32)> = parse_points(&pts_str)
            .into_iter()
            .map(|(x, y)| (view.tx(x), view.ty(y)))
            .collect();
        draw_outline(img, &pts, closed, paint);
    }
}

fn draw_path(img: &mut RgbaImage, view: Viewport, paint: Paint, e: &BytesStart<'_>) {
    if let Some(d) = attr_str(e, "d") {
        for (sub, closed) in parse_path_subpaths(&d) {
            let pts: Vec<(f32, f32)> = sub
                .into_iter()
                .map(|(x, y)| (view.tx(x), view.ty(y)))
                .collect();
            draw_outline(img, &pts, closed, paint);
        }
    }
}

/// Fill (closed shapes only) then stroke a polyline already in pixel coordinates.
fn draw_outline(img: &mut RgbaImage, pts: &[(f32, f32)], closed: bool, paint: Paint) {
    if closed && let Some(fc) = paint.fill {
        fill_polygon(img, pts, fc);
    }
    if let Some(sc) = paint.stroke {
        stroke_poly(img, pts, closed, paint.stroke_width, sc);
    }
}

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
    let cx = w as f32 * 0.5;
    let cy = h as f32 * 0.5;
    let r = (w.min(h) as f32 * 0.22).clamp(12.0, 36.0);
    fill_ellipse(&mut img, cx, cy, r, r, Rgba([255, 255, 255, 45]));
    let tri = [
        (cx - r * 0.28, cy - r * 0.42),
        (cx + r * 0.48, cy),
        (cx - r * 0.28, cy + r * 0.42),
    ];
    fill_polygon(&mut img, &tri, Rgba([255, 255, 255, 235]));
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

fn parse_viewbox(svg: &str) -> Option<(f32, f32, f32, f32)> {
    let lower = svg.to_ascii_lowercase();
    let idx = lower.find("viewbox=")?;
    let rest = svg[idx + 8..].trim_start();
    let q = rest.chars().next()?;
    let inner = rest.get(1..)?.split(q).next()?;
    let nums: Vec<f32> = inner
        .split(|c: char| c.is_ascii_whitespace() || c == ',')
        .filter(|s| !s.is_empty())
        .filter_map(|s| s.parse::<f32>().ok())
        .collect();
    (nums.len() == 4).then(|| (nums[0], nums[1], nums[2], nums[3]))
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

fn fill_rect(img: &mut RgbaImage, x: f32, y: f32, w: f32, h: f32, c: Rgba<u8>) {
    let x0 = x.floor().max(0.0) as i32;
    let y0 = y.floor().max(0.0) as i32;
    let x1 = (x + w).ceil().min(img.width() as f32) as i32;
    let y1 = (y + h).ceil().min(img.height() as f32) as i32;
    for py in y0..y1 {
        for px in x0..x1 {
            blend_px(img, px, py, c);
        }
    }
}

fn fill_ellipse(img: &mut RgbaImage, cx: f32, cy: f32, rx: f32, ry: f32, c: Rgba<u8>) {
    if rx <= 0.0 || ry <= 0.0 {
        return;
    }
    let x0 = (cx - rx).floor().max(0.0) as i32;
    let y0 = (cy - ry).floor().max(0.0) as i32;
    let x1 = (cx + rx).ceil().min(img.width() as f32) as i32;
    let y1 = (cy + ry).ceil().min(img.height() as f32) as i32;
    for py in y0..=y1 {
        for px in x0..=x1 {
            let dx = (px as f32 + 0.5 - cx) / rx;
            let dy = (py as f32 + 0.5 - cy) / ry;
            if dx * dx + dy * dy <= 1.0 {
                blend_px(img, px, py, c);
            }
        }
    }
}

fn ellipse_points(cx: f32, cy: f32, rx: f32, ry: f32, steps: usize) -> Vec<(f32, f32)> {
    (0..steps)
        .map(|i| {
            let a = (i as f32 / steps as f32) * std::f32::consts::TAU;
            (cx + rx * a.cos(), cy + ry * a.sin())
        })
        .collect()
}

fn draw_thick_line(img: &mut RgbaImage, x1: f32, y1: f32, x2: f32, y2: f32, sw: f32, c: Rgba<u8>) {
    let dx = x2 - x1;
    let dy = y2 - y1;
    let dist = (dx * dx + dy * dy).sqrt().max(1.0);
    let steps = (dist * 2.0).ceil() as usize;
    let rad = (sw * 0.5).max(0.75);
    for i in 0..=steps {
        let t = i as f32 / steps as f32;
        fill_ellipse(img, x1 + dx * t, y1 + dy * t, rad, rad, c);
    }
}

fn stroke_poly(img: &mut RgbaImage, pts: &[(f32, f32)], closed: bool, sw: f32, c: Rgba<u8>) {
    if pts.len() < 2 {
        return;
    }
    for w in pts.windows(2) {
        draw_thick_line(img, w[0].0, w[0].1, w[1].0, w[1].1, sw, c);
    }
    if closed && let (Some(&first), Some(&last)) = (pts.first(), pts.last()) {
        draw_thick_line(img, last.0, last.1, first.0, first.1, sw, c);
    }
}

fn fill_polygon(img: &mut RgbaImage, pts: &[(f32, f32)], c: Rgba<u8>) {
    if pts.len() < 3 {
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
        .min(img.height() as f32 - 1.0) as i32;
    for py in min_y..=max_y {
        let y = py as f32 + 0.5;
        let mut xs = Vec::new();
        for i in 0..pts.len() {
            let (x0, y0) = pts[i];
            let (x1, y1) = pts[(i + 1) % pts.len()];
            if (y0 <= y && y1 > y) || (y1 <= y && y0 > y) {
                let x = x0 + (y - y0) * (x1 - x0) / (y1 - y0);
                xs.push(x);
            }
        }
        xs.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
        for pair in xs.chunks_exact(2) {
            let x0 = pair[0].floor().max(0.0) as i32;
            let x1 = pair[1].ceil().min(img.width() as f32 - 1.0) as i32;
            for px in x0..=x1 {
                blend_px(img, px, py, c);
            }
        }
    }
}

fn parse_points(raw: &str) -> Vec<(f32, f32)> {
    let nums: Vec<f32> = raw
        .split(|c: char| c.is_ascii_whitespace() || c == ',')
        .filter(|s| !s.is_empty())
        .filter_map(|s| s.parse::<f32>().ok())
        .collect();
    nums.chunks_exact(2).map(|c| (c[0], c[1])).collect()
}

#[expect(
    clippy::too_many_lines,
    clippy::cognitive_complexity,
    reason = "TODO(clean-code): split rasterisation into per-element draw steps"
)]
fn parse_path_subpaths(d: &str) -> Vec<(Vec<(f32, f32)>, bool)> {
    let mut subpaths: Vec<(Vec<(f32, f32)>, bool)> = Vec::new();
    let mut cur_pts: Vec<(f32, f32)> = Vec::new();
    let mut cur = (0.0f32, 0.0f32);
    let mut start = (0.0f32, 0.0f32);

    let tokens = tokenize_path(d);
    let mut i = 0usize;
    let mut cmd = ' ';
    let next_num = |idx: &mut usize| -> Option<f32> {
        let val = tokens.get(*idx)?.parse::<f32>().ok()?;
        *idx += 1;
        Some(val)
    };

    while i < tokens.len() {
        let tok = &tokens[i];
        if tok.len() == 1 && tok.chars().next().is_some_and(|c| c.is_ascii_alphabetic()) {
            cmd = tok.chars().next().unwrap();
            i += 1;
            if cmd == 'Z' || cmd == 'z' {
                if !cur_pts.is_empty() {
                    subpaths.push((std::mem::take(&mut cur_pts), true));
                }
                cur = start;
                continue;
            }
        }
        match cmd {
            'M' | 'm' => {
                if !cur_pts.is_empty() {
                    subpaths.push((std::mem::take(&mut cur_pts), false));
                }
                if let (Some(x), Some(y)) = (next_num(&mut i), next_num(&mut i)) {
                    cur = if cmd == 'm' {
                        (cur.0 + x, cur.1 + y)
                    } else {
                        (x, y)
                    };
                    start = cur;
                    cur_pts.push(cur);
                    cmd = if cmd == 'm' { 'l' } else { 'L' };
                } else {
                    break;
                }
            }
            'L' | 'l' => {
                if let (Some(x), Some(y)) = (next_num(&mut i), next_num(&mut i)) {
                    cur = if cmd == 'l' {
                        (cur.0 + x, cur.1 + y)
                    } else {
                        (x, y)
                    };
                    cur_pts.push(cur);
                } else {
                    break;
                }
            }
            'H' | 'h' => {
                if let Some(x) = next_num(&mut i) {
                    cur.0 = if cmd == 'h' { cur.0 + x } else { x };
                    cur_pts.push(cur);
                } else {
                    break;
                }
            }
            'V' | 'v' => {
                if let Some(y) = next_num(&mut i) {
                    cur.1 = if cmd == 'v' { cur.1 + y } else { y };
                    cur_pts.push(cur);
                } else {
                    break;
                }
            }
            'Q' | 'q' => {
                if let (Some(cx), Some(cy), Some(x), Some(y)) = (
                    next_num(&mut i),
                    next_num(&mut i),
                    next_num(&mut i),
                    next_num(&mut i),
                ) {
                    let (ax, ay) = if cmd == 'q' {
                        (cur.0 + cx, cur.1 + cy)
                    } else {
                        (cx, cy)
                    };
                    let (ex, ey) = if cmd == 'q' {
                        (cur.0 + x, cur.1 + y)
                    } else {
                        (x, y)
                    };
                    for s in 1..=6 {
                        let t = s as f32 / 6.0;
                        let u = 1.0 - t;
                        cur_pts.push((
                            u * u * cur.0 + 2.0 * u * t * ax + t * t * ex,
                            u * u * cur.1 + 2.0 * u * t * ay + t * t * ey,
                        ));
                    }
                    cur = (ex, ey);
                } else {
                    break;
                }
            }
            'C' | 'c' => {
                if let (Some(x1), Some(y1), Some(x2), Some(y2), Some(x), Some(y)) = (
                    next_num(&mut i),
                    next_num(&mut i),
                    next_num(&mut i),
                    next_num(&mut i),
                    next_num(&mut i),
                    next_num(&mut i),
                ) {
                    let p0 = cur;
                    let p1 = if cmd == 'c' {
                        (p0.0 + x1, p0.1 + y1)
                    } else {
                        (x1, y1)
                    };
                    let p2 = if cmd == 'c' {
                        (p0.0 + x2, p0.1 + y2)
                    } else {
                        (x2, y2)
                    };
                    let p3 = if cmd == 'c' {
                        (p0.0 + x, p0.1 + y)
                    } else {
                        (x, y)
                    };
                    for s in 1..=6 {
                        let t = s as f32 / 6.0;
                        let u = 1.0 - t;
                        cur_pts.push((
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
                    cur = p3;
                } else {
                    break;
                }
            }
            _ => i += 1,
        }
    }
    if !cur_pts.is_empty() {
        subpaths.push((cur_pts, false));
    }
    subpaths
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
