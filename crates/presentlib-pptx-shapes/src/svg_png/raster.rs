//! Raster primitives and pixel operations for the fallback PNG renderer.

use image::{Rgba, RgbaImage};

use super::{Canvas, FillRule, MAX_POLY_POINTS, MAX_STROKE_RAD_PX, Outline, Pen, PixelRect};

pub(super) fn blend_px(img: &mut RgbaImage, x: i32, y: i32, c: Rgba<u8>) {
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

pub(super) fn fill_rect(canvas: &mut Canvas<'_>, rect: PixelRect, c: Rgba<u8>) {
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

/// Antialiased rounded rectangle formed from straight sides and quarter-ellipse samples.
pub(super) fn rounded_rect_points(
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    rx: f32,
    ry: f32,
    steps: usize,
) -> Vec<(f32, f32)> {
    let rx = rx.max(0.0).min(w.abs() * 0.5);
    let ry = ry.max(0.0).min(h.abs() * 0.5);
    if rx <= 0.0 || ry <= 0.0 {
        return vec![(x, y), (x + w, y), (x + w, y + h), (x, y + h)];
    }
    let steps = steps.clamp(2, 16);
    let corners = [
        ((x + w - rx, y + ry), -std::f32::consts::FRAC_PI_2),
        ((x + w - rx, y + h - ry), 0.0),
        ((x + rx, y + h - ry), std::f32::consts::FRAC_PI_2),
        ((x + rx, y + ry), std::f32::consts::PI),
    ];
    let mut points = Vec::with_capacity(steps * 4);
    for (center, start_angle) in corners {
        for step in 0..steps {
            let angle =
                start_angle + std::f32::consts::FRAC_PI_2 * step as f32 / (steps - 1) as f32;
            points.push((center.0 + rx * angle.cos(), center.1 + ry * angle.sin()));
        }
    }
    points
}

pub(super) fn fill_ellipse(
    canvas: &mut Canvas<'_>,
    center: (f32, f32),
    radii: (f32, f32),
    c: Rgba<u8>,
) {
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

pub(super) fn ellipse_points(
    center: (f32, f32),
    radii: (f32, f32),
    steps: usize,
) -> Vec<(f32, f32)> {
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
pub(super) fn clip_segment(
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

pub(super) fn draw_thick_line(canvas: &mut Canvas<'_>, p1: (f32, f32), p2: (f32, f32), pen: Pen) {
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

pub(super) fn stroke_poly(canvas: &mut Canvas<'_>, pts: &[(f32, f32)], outline: Outline, pen: Pen) {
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

pub(super) fn fill_polygon(canvas: &mut Canvas<'_>, pts: &[(f32, f32)], c: Rgba<u8>) {
    fill_polygon_rule(canvas, pts, FillRule::EvenOdd, c);
}

pub(super) fn fill_polygon_rule(
    canvas: &mut Canvas<'_>,
    pts: &[(f32, f32)],
    rule: FillRule,
    c: Rgba<u8>,
) {
    fill_rings(canvas, &[pts], rule, c);
}

/// A ring to fill and its vertical extent, so a scanline only visits the rings it crosses.
struct Ring<'a> {
    pts: &'a [(f32, f32)],
    top: f32,
    bottom: f32,
}

/// Fill the area `rings` enclose together, as one SVG path with several subpaths. Under
/// `NonZero` a ring wound against the ring around it cuts a hole, as font outlines do; under
/// `EvenOdd` every nested ring does.
pub(super) fn fill_rings(
    canvas: &mut Canvas<'_>,
    rings: &[&[(f32, f32)]],
    rule: FillRule,
    c: Rgba<u8>,
) {
    let rings: Vec<Ring<'_>> = rings
        .iter()
        .map(|r| &r[..r.len().min(MAX_POLY_POINTS)])
        .filter(|r| r.len() >= 3 && r.iter().all(|(x, y)| x.is_finite() && y.is_finite()))
        .map(|pts| {
            let (top, bottom) = pts
                .iter()
                .fold((f32::INFINITY, f32::NEG_INFINITY), |(lo, hi), p| {
                    (lo.min(p.1), hi.max(p.1))
                });
            Ring { pts, top, bottom }
        })
        .collect();
    let Some(top) = rings.iter().map(|r| r.top).reduce(f32::min) else {
        return;
    };
    let bottom = rings
        .iter()
        .map(|r| r.bottom)
        .fold(f32::NEG_INFINITY, f32::max);
    let min_y = top.floor().max(0.0) as i32;
    let max_y = bottom.ceil().min(canvas.img.height() as f32 - 1.0) as i32;
    let mut crossings: Vec<(f32, i32)> = Vec::new();
    let edges = rings.iter().map(|ring| ring.pts.len()).sum();
    for py in min_y..=max_y {
        if canvas.budget == 0 || !canvas.charge_scanline(edges) {
            return;
        }
        let y = py as f32 + 0.5;
        crossings.clear();
        for ring in rings.iter().filter(|r| r.top <= y && y <= r.bottom) {
            let pts = ring.pts;
            for (i, &(x0, y0)) in pts.iter().enumerate() {
                let (x1, y1) = pts[(i + 1) % pts.len()];
                if (y0 <= y && y1 > y) || (y1 <= y && y0 > y) {
                    let x = x0 + (y - y0) * (x1 - x0) / (y1 - y0);
                    if x.is_finite() {
                        crossings.push((x, if y1 > y0 { 1 } else { -1 }));
                    }
                }
            }
        }
        crossings.sort_by(|p, q| p.0.total_cmp(&q.0));
        // Walk left to right; a span runs from where the scanline enters the shape to where it
        // leaves.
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
                        if !canvas.blend(px, py, c) {
                            return;
                        }
                    }
                }
                _ => {}
            }
        }
    }
}
