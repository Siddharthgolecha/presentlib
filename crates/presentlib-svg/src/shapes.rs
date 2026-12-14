//! Preset shapes (`<shape kind="...">`) rendered as SVG primitives.

use presentlib_ir::ShapeKind;
use presentlib_layout::{LayoutNode, Rect};

use crate::paint::stroke_attrs;
use crate::renderer::SvgRenderer;

/// Corner radius (pt) for `rounded` shapes with no explicit border radius.
const MIN_ROUNDED_RADIUS_PT: f32 = 6.0;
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
    if kind == ShapeKind::Arrow {
        let half_shaft = r.height * adjust("shaft-adjustment").unwrap_or(0.5) * 0.5;
        return polygon_points(&[
            (left, mid - half_shaft),
            (shoulder, mid - half_shaft),
            (shoulder, top),
            (right, mid),
            (shoulder, bottom),
            (shoulder, mid + half_shaft),
            (left, mid + half_shaft),
        ]);
    }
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
        let opacity = &format!("{opacity}{}", self.shadow_filter(ln));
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
                "  <path d=\"{d}\" fill=\"none\" stroke=\"{clr}\" stroke-width=\"{w_stroke:.2}\"{opacity}/>\n"
            ));
            return;
        }

        match shape {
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
            ShapeKind::Diamond => self.emit_polygon(&diamond_points(r), &fill, &stroke, opacity),
            ShapeKind::Triangle => self.emit_polygon(&triangle_points(r), &fill, &stroke, opacity),
            ShapeKind::Chevron | ShapeKind::Pentagon | ShapeKind::Arrow => {
                self.emit_polygon(&pointed_shape_points(r, shape, ln), &fill, &stroke, opacity);
            }
            _ => {
                let rx = if shape == ShapeKind::Rounded {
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
