//! Resolve editable 2D transforms after layout and before connector routing.

use presentlib_ir::{Diagnostic, DiagnosticLevel, Length, NodeKind, ShapeKind};
use presentlib_style::{Display, TransformOp};

use crate::{LayoutNode, Rect};

#[derive(Clone, Copy)]
struct Matrix {
    a: f32,
    b: f32,
    c: f32,
    d: f32,
    x: f32,
    y: f32,
}

impl Matrix {
    const IDENTITY: Self = Self {
        a: 1.0,
        b: 0.0,
        c: 0.0,
        d: 1.0,
        x: 0.0,
        y: 0.0,
    };

    fn times(self, rhs: Self) -> Self {
        Self {
            a: self.a * rhs.a + self.c * rhs.b,
            b: self.b * rhs.a + self.d * rhs.b,
            c: self.a * rhs.c + self.c * rhs.d,
            d: self.b * rhs.c + self.d * rhs.d,
            x: self.a * rhs.x + self.c * rhs.y + self.x,
            y: self.b * rhs.x + self.d * rhs.y + self.y,
        }
    }

    fn apply(self, x: f32, y: f32) -> (f32, f32) {
        (
            self.a * x + self.c * y + self.x,
            self.b * x + self.d * y + self.y,
        )
    }

    fn native_axes(self) -> Option<(f32, f32, f32, bool)> {
        let sx = self.a.hypot(self.b);
        let sy = self.c.hypot(self.d);
        if !sx.is_finite() || !sy.is_finite() || sx <= 0.0 || sy <= 0.0 {
            return None;
        }
        let dot = (self.a / sx) * (self.c / sy) + (self.b / sx) * (self.d / sy);
        if dot.abs() > 0.0001 {
            return None; // An oblique transform has no editable shape rotation/extent equivalent.
        }
        let rotate = self.b.atan2(self.a).to_degrees().rem_euclid(360.0);
        let flip = self.a * self.d - self.b * self.c < 0.0;
        Some((sx, sy, rotate, flip))
    }
}

fn matrix(op: TransformOp, rect: Rect) -> Matrix {
    match op {
        TransformOp::Translate(x, y) => Matrix {
            x: x.resolve_pt(Some(rect.width)).unwrap_or_default(),
            y: y.resolve_pt(Some(rect.height)).unwrap_or_default(),
            ..Matrix::IDENTITY
        },
        TransformOp::Scale(x, y) => Matrix {
            a: x,
            d: y,
            ..Matrix::IDENTITY
        },
        TransformOp::Rotate(angle) => {
            let (sin, cos) = angle.rem_euclid(360.0).to_radians().sin_cos();
            Matrix {
                a: cos,
                b: sin,
                c: -sin,
                d: cos,
                ..Matrix::IDENTITY
            }
        }
    }
}

pub(crate) fn resolve_transforms(
    root: &mut LayoutNode,
    slide: usize,
    diagnostics: &mut Vec<Diagnostic>,
) {
    visit(root, true, (0.0, 0.0), slide, diagnostics);
}

fn visit(
    node: &mut LayoutNode,
    root: bool,
    (mut shift_x, mut shift_y): (f32, f32),
    slide: usize,
    diagnostics: &mut Vec<Diagnostic>,
) {
    if node.style.display == Display::None {
        return;
    }
    translate(node, shift_x, shift_y);
    let style = &node.style;
    if !style.transforms.is_empty() {
        let m = style.transforms.iter().fold(Matrix::IDENTITY, |acc, &op| {
            acc.times(matrix(op, node.rect))
        });
        if root {
            advisory(
                node,
                slide,
                "CSS transforms on the slide or template root are skipped",
                diagnostics,
            );
            node.style.rotate_deg = 0.0;
        } else if !m.x.is_finite() || !m.y.is_finite() {
            advisory(
                node,
                slide,
                "CSS transform exceeds finite slide coordinates",
                diagnostics,
            );
            node.style.rotate_deg = 0.0;
        } else if style
            .transforms
            .iter()
            .all(|op| matches!(op, TransformOp::Translate(..)))
        {
            translate(node, m.x, m.y);
            shift_x += m.x;
            shift_y += m.y;
        } else if !apply_native_transform(node, m) {
            advisory(
                node,
                slide,
                "CSS transform cannot be expressed for this editable element",
                diagnostics,
            );
            node.style.rotate_deg = 0.0;
        }
    }
    for child in &mut node.children {
        visit(child, false, (shift_x, shift_y), slide, diagnostics);
    }
    diagnose_overlaps(node, slide, diagnostics);
}

fn apply_native_transform(node: &mut LayoutNode, m: Matrix) -> bool {
    let Some((sx, sy, angle, flip)) = m.native_axes() else {
        return false;
    };
    let scale = (sx - 1.0).abs() > 0.0001 || (sy - 1.0).abs() > 0.0001;
    let geometry_only = matches!(
        node.node.kind,
        NodeKind::Shape {
            label: None,
            shape: ShapeKind::Rect
                | ShapeKind::Rounded
                | ShapeKind::Ellipse
                | ShapeKind::Circle
                | ShapeKind::Diamond
                | ShapeKind::Triangle
                | ShapeKind::Arrow
                | ShapeKind::Chevron
                | ShapeKind::Pentagon
        } | NodeKind::Image { .. }
            | NodeKind::Svg { .. }
            | NodeKind::Icon { .. }
            | NodeKind::Divider { .. }
    );
    let rotation_only = !scale
        && !flip
        && matches!(
            node.node.kind,
            NodeKind::Text { .. }
                | NodeKind::Bullets { .. }
                | NodeKind::Shape {
                    shape: ShapeKind::Rect
                        | ShapeKind::Rounded
                        | ShapeKind::Ellipse
                        | ShapeKind::Circle
                        | ShapeKind::Diamond
                        | ShapeKind::Triangle
                        | ShapeKind::Arrow
                        | ShapeKind::Chevron
                        | ShapeKind::Pentagon,
                    ..
                }
        );
    if !node.children.is_empty() || !(geometry_only || rotation_only) {
        return false;
    }
    // Native borders are independent paint objects. Transforming their box would leave the
    // individual lines behind, so use the editable untransformed box for that combination.
    let borders = node.style.resolved_borders();
    if borders.has_any() && !borders.is_uniform() {
        return false;
    }
    let rect = node.rect;
    let [ox, oy] = node
        .style
        .transform_origin
        .unwrap_or([Length::Percent(50.0); 2]);
    let ox = rect.x + ox.resolve_pt(Some(rect.width)).unwrap_or_default();
    let oy = rect.y + oy.resolve_pt(Some(rect.height)).unwrap_or_default();
    let mapped_center = |r: Rect| {
        let (x, y) = m.apply(r.x + r.width / 2.0 - ox, r.y + r.height / 2.0 - oy);
        Rect {
            x: x + ox - r.width * sx / 2.0,
            y: y + oy - r.height * sy / 2.0,
            width: r.width * sx,
            height: r.height * sy,
        }
    };
    let mapped = mapped_center(rect);
    if ![mapped.x, mapped.y, mapped.width, mapped.height]
        .iter()
        .all(|v| v.is_finite())
    {
        return false;
    }
    node.rect = mapped;
    node.image_content_rect = node.image_content_rect.map(mapped_center);
    node.style.rotate_deg = angle;
    node.style.flip_v = flip;
    true
}

fn translate(node: &mut LayoutNode, dx: f32, dy: f32) {
    if dx == 0.0 && dy == 0.0 {
        return;
    }
    node.rect.x += dx;
    node.rect.y += dy;
    if let Some(rect) = &mut node.image_content_rect {
        rect.x += dx;
        rect.y += dy;
    }
    if let Some((x1, y1, x2, y2)) = &mut node.connector_points {
        *x1 += dx;
        *y1 += dy;
        *x2 += dx;
        *y2 += dy;
    }
    if let Some(route) = &mut node.connector_route {
        *route = route.translated(dx, dy);
    }
    if let NodeKind::Connector { x1, y1, x2, y2, .. } = &mut node.node.kind {
        for x in [x1, x2].into_iter().flatten() {
            *x += dx;
        }
        for y in [y1, y2].into_iter().flatten() {
            *y += dy;
        }
    }
}

fn diagnose_overlaps(node: &LayoutNode, slide: usize, diagnostics: &mut Vec<Diagnostic>) {
    if !node.children.iter().any(|child| child.style.order != 0) {
        return;
    }
    for (index, left) in node.children.iter().enumerate() {
        for right in &node.children[index + 1..] {
            if left.style.order != right.style.order
                && left.style.z_index == right.style.z_index
                && left.style.display != Display::None
                && right.style.display != Display::None
                && left.rect.x < right.rect.x + right.rect.width
                && right.rect.x < left.rect.x + left.rect.width
                && left.rect.y < right.rect.y + right.rect.height
                && right.rect.y < left.rect.y + left.rect.height
            {
                advisory(
                    node,
                    slide,
                    "CSS order changed the position of overlapping objects; their paint and reading order follows the authored order",
                    diagnostics,
                );
                return;
            }
        }
    }
}

fn advisory(node: &LayoutNode, slide: usize, message: &str, diagnostics: &mut Vec<Diagnostic>) {
    diagnostics.push(Diagnostic {
        level: DiagnosticLevel::Advisory,
        slide: Some(slide + 1),
        node_id: node.node.id.clone(),
        span: node.node.span,
        message: message.into(),
    });
}
