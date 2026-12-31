//! Preset shapes (`<shape kind="...">`) rendered as SVG primitives.

use std::fmt::Write;

use presentlib_ir::ShapeKind;
use presentlib_ir::freeform::{ATTRIBUTE, FreeformGeometry, PathCommand, Point};
use presentlib_ir::native_shape::MIN_ROUNDED_RADIUS_PT;
use presentlib_layout::{LayoutNode, Rect};
use presentlib_style::Background;

use crate::paint::{stroke_attrs, svg_fill};
use crate::renderer::SvgRenderer;

/// Minimum brace stroke width (pt).
const MIN_BRACE_STROKE_PT: f32 = 1.4;
/// Length (pt) of a brace's straight-to-curve lead-in.
const BRACE_LEAD_PT: f32 = 8.0;
/// Half-length (pt) of the brace's central notch.
const BRACE_NOTCH_PT: f32 = 6.0;

fn polygon_points(pts: &[(f32, f32)]) -> String {
    pts.iter()
        .map(|(x, y)| format!("{x:.2},{y:.2}"))
        .collect::<Vec<_>>()
        .join(" ")
}

fn diamond_points(r: Rect) -> String {
    polygon_points(&[
        (r.x + r.width / 2.0, r.y),
        (r.x + r.width, r.y + r.height / 2.0),
        (r.x + r.width / 2.0, r.y + r.height),
        (r.x, r.y + r.height / 2.0),
    ])
}

fn triangle_points(r: Rect) -> String {
    polygon_points(&[
        (r.x + r.width / 2.0, r.y),
        (r.x + r.width, r.y + r.height),
        (r.x, r.y + r.height),
    ])
}

fn pointed_shape_points(r: Rect, kind: ShapeKind, ln: &LayoutNode) -> String {
    let left = r.x;
    let right = r.x + r.width;
    let top = r.y;
    let bottom = r.y + r.height;
    let mid = top + r.height * 0.5;
    // The DrawingML presets use half of the short side for the default tip depth.
    let adjust = |key| presentlib_ir::native_shape::preset_adjustment(&ln.node.attrs, key, 100.0);
    let tip = r.width.min(r.height)
        * if kind == ShapeKind::Pentagon {
            0.5
        } else {
            adjust("tip-adjustment").unwrap_or(0.5)
        };
    let shoulder = right - tip;
    let mut points = vec![
        (left, top),
        (shoulder, top),
        (right, mid),
        (shoulder, bottom),
        (left, bottom),
    ];
    if kind == ShapeKind::Chevron {
        points.push((left + tip, mid));
    }
    polygon_points(&points)
}

fn extra_polygon(r: Rect, kind: ShapeKind) -> Vec<(f32, f32)> {
    let (w, h) = (r.width, r.height);
    let short = w.min(h);
    let inset = short * 0.25;
    let corners = match kind {
        ShapeKind::Hexagon => vec![
            (inset, 0.0),
            (w - inset, 0.0),
            (w, h * 0.5),
            (w - inset, h),
            (inset, h),
            (0.0, h * 0.5),
        ],
        ShapeKind::Octagon => {
            let cut = short * (1.0 - std::f32::consts::FRAC_1_SQRT_2);
            vec![
                (cut, 0.0),
                (w - cut, 0.0),
                (w, cut),
                (w, h - cut),
                (w - cut, h),
                (cut, h),
                (0.0, h - cut),
                (0.0, cut),
            ]
        }
        ShapeKind::Trapezoid => vec![(inset, 0.0), (w - inset, 0.0), (w, h), (0.0, h)],
        ShapeKind::Parallelogram => vec![(inset, 0.0), (w, 0.0), (w - inset, h), (0.0, h)],
        ShapeKind::Plus => vec![
            (inset, 0.0),
            (w - inset, 0.0),
            (w - inset, inset),
            (w, inset),
            (w, h - inset),
            (w - inset, h - inset),
            (w - inset, h),
            (inset, h),
            (inset, h - inset),
            (0.0, h - inset),
            (0.0, inset),
            (inset, inset),
        ],
        ShapeKind::Star => (0..10)
            .map(|index| {
                let angle = std::f32::consts::TAU * index as f32 / 10.0;
                let radius = if index % 2 == 0 { 1.0 } else { 0.381966 };
                let x = (0.5 + radius * angle.sin() / (2.0 * 0.9510565)) * w;
                let y = (1.0 - radius * angle.cos()) * h / 1.809017;
                (x, y)
            })
            .collect(),
        _ => unreachable!("only additional preset polygons use this path"),
    };
    corners
        .into_iter()
        .map(|(x, y)| (r.x + x, r.y + y))
        .collect()
}

fn arrow_points(r: Rect, kind: ShapeKind, ln: &LayoutNode) -> String {
    let vertical = matches!(kind, ShapeKind::UpArrow | ShapeKind::DownArrow);
    let (w, h) = if vertical {
        (r.height, r.width)
    } else {
        (r.width, r.height)
    };
    let adjust = |key| presentlib_ir::native_shape::preset_adjustment(&ln.node.attrs, key, 100.0);
    let shoulder = w - w.min(h) * adjust("tip-adjustment").unwrap_or(0.5);
    let mid = h * 0.5;
    let half_shaft = mid * adjust("shaft-adjustment").unwrap_or(0.5);
    let coords = [
        (0.0, mid - half_shaft),
        (shoulder, mid - half_shaft),
        (shoulder, 0.0),
        (w, mid),
        (shoulder, h),
        (shoulder, mid + half_shaft),
        (0.0, mid + half_shaft),
    ];
    let points = coords.map(|(x, y)| {
        let (x, y) = match kind {
            ShapeKind::LeftArrow => (w - x, y),
            ShapeKind::UpArrow => (y, w - x),
            ShapeKind::DownArrow => (y, x),
            _ => (x, y),
        };
        (r.x + x, r.y + y)
    });
    polygon_points(&points)
}

/// Path for a brace opening to the left (`{`) — the open side faces `x = r.x`.
fn brace_left_path(r: Rect) -> String {
    let x_r = r.x + r.width;
    let x_m = r.x + r.width * 0.5;
    let y_t = r.y;
    let y_b = r.y + r.height;
    let y_m = r.y + r.height * 0.5;
    format!(
        "M {x_r:.2} {y_t:.2} Q {x_m:.2} {y_t:.2} {x_m:.2} {:.2} L {x_m:.2} {:.2} Q {x_m:.2} {y_m:.2} {:.2} {y_m:.2} Q {x_m:.2} {y_m:.2} {x_m:.2} {:.2} L {x_m:.2} {:.2} Q {x_m:.2} {y_b:.2} {x_r:.2} {y_b:.2}",
        (y_t + BRACE_LEAD_PT).min(y_m),
        (y_m - BRACE_NOTCH_PT).max(y_t),
        r.x,
        (y_m + BRACE_NOTCH_PT).min(y_b),
        (y_b - BRACE_LEAD_PT).max(y_m),
    )
}

fn brace_right_path(r: Rect) -> String {
    let x_l = r.x;
    let x_m = r.x + r.width * 0.5;
    let x_r = r.x + r.width;
    let y_t = r.y;
    let y_b = r.y + r.height;
    let y_m = r.y + r.height * 0.5;
    format!(
        "M {x_l:.2} {y_t:.2} Q {x_m:.2} {y_t:.2} {x_m:.2} {:.2} L {x_m:.2} {:.2} Q {x_m:.2} {y_m:.2} {x_r:.2} {y_m:.2} Q {x_m:.2} {y_m:.2} {x_m:.2} {:.2} L {x_m:.2} {:.2} Q {x_m:.2} {y_b:.2} {x_l:.2} {y_b:.2}",
        (y_t + BRACE_LEAD_PT).min(y_m),
        (y_m - BRACE_NOTCH_PT).max(y_t),
        (y_m + BRACE_NOTCH_PT).min(y_b),
        (y_b - BRACE_LEAD_PT).max(y_m),
    )
}

fn brace_up_path(r: Rect) -> String {
    let y_b = r.y + r.height;
    let y_m = r.y + r.height * 0.5;
    let x_l = r.x;
    let x_r = r.x + r.width;
    let x_m = r.x + r.width * 0.5;
    format!(
        "M {x_l:.2} {y_b:.2} Q {x_l:.2} {y_m:.2} {:.2} {y_m:.2} L {:.2} {y_m:.2} Q {x_m:.2} {y_m:.2} {x_m:.2} {:.2} Q {x_m:.2} {y_m:.2} {:.2} {y_m:.2} L {:.2} {y_m:.2} Q {x_r:.2} {y_m:.2} {x_r:.2} {y_b:.2}",
        (x_l + BRACE_LEAD_PT).min(x_m),
        (x_m - BRACE_NOTCH_PT).max(x_l),
        r.y,
        (x_m + BRACE_NOTCH_PT).min(x_r),
        (x_r - BRACE_LEAD_PT).max(x_m),
    )
}

fn brace_down_path(r: Rect) -> String {
    let y_t = r.y;
    let y_m = r.y + r.height * 0.5;
    let y_b = r.y + r.height;
    let x_l = r.x;
    let x_r = r.x + r.width;
    let x_m = r.x + r.width * 0.5;
    format!(
        "M {x_l:.2} {y_t:.2} Q {x_l:.2} {y_m:.2} {:.2} {y_m:.2} L {:.2} {y_m:.2} Q {x_m:.2} {y_m:.2} {x_m:.2} {y_b:.2} Q {x_m:.2} {y_m:.2} {:.2} {y_m:.2} L {:.2} {y_m:.2} Q {x_r:.2} {y_m:.2} {x_r:.2} {y_t:.2}",
        (x_l + BRACE_LEAD_PT).min(x_m),
        (x_m - BRACE_NOTCH_PT).max(x_l),
        (x_m + BRACE_NOTCH_PT).min(x_r),
        (x_r - BRACE_LEAD_PT).max(x_m),
    )
}

impl SvgRenderer<'_> {
    pub(crate) fn emit_shape(&mut self, ln: &LayoutNode, shape: ShapeKind, opacity: &str) {
        let r = ln.rect;
        // Computed up front (even for braces) because gradient fills register entries in `defs`.
        let fill = self.fill_or_none(ln);
        let stroke = stroke_attrs(&ln.style);
        let effect = format!("{opacity}{}", self.shadow_filter(ln));
        if let Some(geometry) = ln
            .node
            .attrs
            .get(ATTRIBUTE)
            .and_then(|value| FreeformGeometry::parse(value))
        {
            for path in geometry.paths {
                let mut data = String::new();
                let mut append = |verb: char, points: &[Point]| {
                    data.push(verb);
                    for [x, y] in points {
                        let x = f64::from(r.x) + *x as f64 / path.width as f64 * f64::from(r.width);
                        let y =
                            f64::from(r.y) + *y as f64 / path.height as f64 * f64::from(r.height);
                        let _ = write!(data, " {x:.4} {y:.4}");
                    }
                    data.push(' ');
                };
                for command in path.commands {
                    match command {
                        PathCommand::Move(point) => append('M', &[point]),
                        PathCommand::Line(point) => append('L', &[point]),
                        PathCommand::Quadratic(points) => append('Q', &points),
                        PathCommand::Cubic(points) => append('C', &points),
                        PathCommand::Close => append('Z', &[]),
                    }
                }
                let fill = if path.no_fill { "none" } else { &fill };
                let stroke = if path.no_stroke { "" } else { &stroke };
                self.out.push_str(&format!(
                    "  <path d=\"{data}\" fill=\"{fill}\"{stroke}{effect}/>\n"
                ));
            }
            return;
        }
        let brace_path = match shape {
            ShapeKind::BraceLeft => Some(brace_left_path(r)),
            ShapeKind::BraceRight => Some(brace_right_path(r)),
            ShapeKind::BraceUp => Some(brace_up_path(r)),
            ShapeKind::BraceDown => Some(brace_down_path(r)),
            _ => None,
        };
        if let Some(d) = brace_path {
            let clr = ln.style.border_color.unwrap_or(ln.style.color).to_css();
            let w_stroke = ln.style.border_width.max(MIN_BRACE_STROKE_PT);
            self.out.push_str(&format!(
                "  <path d=\"{d}\" fill=\"none\" stroke=\"{clr}\" stroke-width=\"{w_stroke:.2}\"{effect}/>\n"
            ));
            return;
        }

        let fill = if shape != ShapeKind::Line
            && let Some(image) = ln.style.background_image.as_ref()
            && let Some(gradient) = image.overlay.as_ref()
        {
            if ln.style.background.is_some() {
                self.emit_shape_geometry(ln, shape, &fill, "", opacity);
            }
            if let Some(href) = self.opts.asset_source().image_data_url(&image.src) {
                // Reuse the rendered shape geometry for the picture layer's clipping path.
                let start = self.out.len();
                self.emit_shape_geometry(ln, shape, "#fff", "", "");
                let geometry = self.out.split_off(start);
                self.def_counter += 1;
                let clip = format!("bg-shape-clip-{}", self.def_counter);
                self.defs
                    .push_str(&format!("<clipPath id=\"{clip}\">{geometry}</clipPath>"));
                self.emit_background_image(ln, image, &href, &clip, opacity);
            }
            svg_fill(
                &Background::Gradient(gradient.clone()),
                Some(ln.rect),
                &mut self.defs,
                &mut self.def_counter,
            )
        } else {
            fill
        };
        self.emit_shape_geometry(ln, shape, &fill, &stroke, &effect);
    }

    fn emit_shape_geometry(
        &mut self,
        ln: &LayoutNode,
        shape: ShapeKind,
        fill: &str,
        stroke: &str,
        opacity: &str,
    ) {
        let r = ln.rect;
        match shape {
            ShapeKind::Line => {
                if !stroke.is_empty() {
                    self.out.push_str(&format!(
                        "  <line x1=\"{:.2}\" y1=\"{:.2}\" x2=\"{:.2}\" y2=\"{:.2}\"{stroke}{opacity}/>\n",
                        r.x, r.y, r.x + r.width, r.y + r.height,
                    ));
                }
            }
            ShapeKind::Rect | ShapeKind::Rounded
                if ln.style.corner_radii.iter().any(Option::is_some)
                    && (shape != ShapeKind::Rounded
                        || presentlib_ir::native_shape::preset_adjustment(
                            &ln.node.attrs,
                            "corner-adjustment",
                            50.0,
                        )
                        .is_none()) =>
            {
                if let Some(path) = crate::paint::corner_path(ln, r) {
                    self.out.push_str(&format!(
                        "  <path d=\"{path}\" fill=\"{fill}\"{stroke}{opacity}/>\n"
                    ));
                }
            }
            ShapeKind::Ellipse | ShapeKind::Circle => {
                self.out.push_str(&format!(
                    "  <ellipse cx=\"{:.2}\" cy=\"{:.2}\" rx=\"{:.2}\" ry=\"{:.2}\" fill=\"{fill}\"{stroke}{opacity}/>\n",
                    r.x + r.width / 2.0,
                    r.y + r.height / 2.0,
                    r.width / 2.0,
                    r.height / 2.0
                ));
            }
            ShapeKind::Cylinder => {
                let (x, y, w, h) = (r.x, r.y, r.width, r.height);
                let rx = w / 2.0;
                let ry = w.min(h) / 6.0;
                let top = y + ry;
                let bottom = y + h - ry;
                let right = x + w;
                self.out.push_str(&format!(
                    "  <path d=\"M{x:.2},{top:.2} A{rx:.2},{ry:.2} 0 0 1 {right:.2},{top:.2} V{bottom:.2} A{rx:.2},{ry:.2} 0 0 1 {x:.2},{bottom:.2} Z\" fill=\"{fill}\"{stroke}{opacity}/>",
                ));
                self.out.push_str(&format!(
                    "  <path d=\"M{x:.2},{top:.2} A{rx:.2},{ry:.2} 0 0 0 {right:.2},{top:.2}\" fill=\"none\"{stroke}{opacity}/>",
                ));
            }
            ShapeKind::Diamond => self.emit_polygon(&diamond_points(r), fill, stroke, opacity),
            ShapeKind::Triangle => self.emit_polygon(&triangle_points(r), fill, stroke, opacity),
            ShapeKind::Chevron | ShapeKind::Pentagon => {
                self.emit_polygon(&pointed_shape_points(r, shape, ln), fill, stroke, opacity);
            }
            ShapeKind::Arrow | ShapeKind::LeftArrow | ShapeKind::UpArrow | ShapeKind::DownArrow => {
                self.emit_polygon(&arrow_points(r, shape, ln), fill, stroke, opacity);
            }
            ShapeKind::Hexagon
            | ShapeKind::Octagon
            | ShapeKind::Trapezoid
            | ShapeKind::Parallelogram
            | ShapeKind::Star
            | ShapeKind::Plus => {
                self.emit_polygon(
                    &polygon_points(&extra_polygon(r, shape)),
                    fill,
                    stroke,
                    opacity,
                );
            }
            _ => {
                let rx = if shape == ShapeKind::Stadium {
                    r.width.min(r.height) / 2.0
                } else if shape == ShapeKind::Rounded {
                    presentlib_ir::native_shape::preset_adjustment(
                        &ln.node.attrs,
                        "corner-adjustment",
                        50.0,
                    )
                    .map_or_else(
                        || ln.style.border_radius.max(MIN_ROUNDED_RADIUS_PT),
                        |ratio| r.width.min(r.height) * ratio,
                    )
                } else {
                    ln.style.border_radius
                };
                self.out.push_str(&format!(
                    "  <rect x=\"{:.2}\" y=\"{:.2}\" width=\"{:.2}\" height=\"{:.2}\" rx=\"{:.2}\" fill=\"{fill}\"{stroke}{opacity}/>\n",
                    r.x, r.y, r.width, r.height, rx
                ));
            }
        }
    }

    fn emit_polygon(&mut self, points: &str, fill: &str, stroke: &str, opacity: &str) {
        self.out.push_str(&format!(
            "  <polygon points=\"{points}\" fill=\"{fill}\"{stroke}{opacity}/>\n"
        ));
    }
}
