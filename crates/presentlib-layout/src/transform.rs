//! Resolve editable 2D transforms after layout and before connector routing.

use presentlib_ir::{Length, NodeKind, ShapeKind};
use presentlib_style::{Display, TransformOp};

use crate::diagnostics::SlideDiagnostics;
use crate::{GroupRotation, LayoutNode, Rect};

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

pub(crate) fn resolve_transforms(root: &mut LayoutNode, diag: &mut SlideDiagnostics<'_>) {
    visit(root, true, (0.0, 0.0), diag);
    resolve_z_index_contexts(root);
    diagnose_escaping_contexts(root, false, diag);
}

fn resolve_z_index_contexts(parent: &mut LayoutNode) {
    let flex_or_grid = matches!(parent.style.display, Display::Flex | Display::Grid);
    for child in &mut parent.children {
        child.z_index_context = child.style.z_index_declared
            && (flex_or_grid
                || (child.style.position_declared
                    && child.style.position != presentlib_style::Position::Static));
        resolve_z_index_contexts(child);
    }
}

fn diagnose_escaping_contexts(
    node: &LayoutNode,
    trapped_by_ungrouped_container: bool,
    diag: &mut SlideDiagnostics<'_>,
) {
    for child in &node.children {
        if child.style.opacity < 0.995 && !child.children.is_empty() {
            diag.advisory(
                &child.node,
                "container opacity is not composited across descendants as a CSS stacking context",
            );
        }
        if child.style.z_index_declared && !child.has_z_index_context() {
            diag.advisory(
                &child.node,
                "z-index has no effect without a positioned element or a flex/grid item",
            );
        }
        let css_stacking_context = child.has_z_index_context() || child.transform_context;
        if css_stacking_context && trapped_by_ungrouped_container {
            diag.advisory(
                &child.node,
                "nested CSS stacking context crosses an ancestor without CSS stacking isolation; cross-container paint order is unsupported",
            );
        }
        if css_stacking_context && child.placeholder_match.is_some() && !child.children.is_empty() {
            diag.advisory(
                &child.node,
                "a native template placeholder cannot be wrapped in a PowerPoint stacking group; descendant paint order may differ",
            );
        }
        let child_trapped = if css_stacking_context {
            false
        } else {
            trapped_by_ungrouped_container || !child.children.is_empty()
        };
        diagnose_escaping_contexts(child, child_trapped, diag);
    }
}

fn visit(
    node: &mut LayoutNode,
    root: bool,
    (mut shift_x, mut shift_y): (f32, f32),
    diag: &mut SlideDiagnostics<'_>,
) {
    if node.style.display == Display::None {
        return;
    }
    translate(node, shift_x, shift_y);
    if let Some((dx, dy)) = apply_css_transforms(node, root, diag) {
        shift_x += dx;
        shift_y += dy;
    }
    for child in &mut node.children {
        visit(child, false, (shift_x, shift_y), diag);
    }
    diagnose_overlaps(node, diag);
}

/// Apply the node's CSS transforms, reporting the ones that cannot be honoured. Returns the
/// translation that descendants inherit, which only pure-translate transforms produce.
fn apply_css_transforms(
    node: &mut LayoutNode,
    root: bool,
    diag: &mut SlideDiagnostics<'_>,
) -> Option<(f32, f32)> {
    if node.style.transforms.is_empty() {
        return None;
    }
    let m = node
        .style
        .transforms
        .iter()
        .fold(Matrix::IDENTITY, |acc, &op| {
            acc.times(matrix(op, node.rect))
        });
    if root {
        diag.advisory(
            &node.node,
            "CSS transforms on the slide or template root are skipped",
        );
    } else if !m.x.is_finite() || !m.y.is_finite() {
        diag.advisory(&node.node, "CSS transform exceeds finite slide coordinates");
    } else if node
        .style
        .transforms
        .iter()
        .all(|op| matches!(op, TransformOp::Translate(..)))
    {
        translate(node, m.x, m.y);
        node.transform_context = true;
        return Some((m.x, m.y));
    } else if apply_group_transform(node, m) || apply_native_transform(node, m) {
        node.transform_context = true;
        return None;
    } else {
        diag.advisory(
            &node.node,
            "CSS transform cannot be expressed for this editable element",
        );
    }
    node.style.rotate_deg = 0.0;
    None
}

fn is_native_transformable_shape(shape: ShapeKind) -> bool {
    matches!(
        shape,
        ShapeKind::Rect
            | ShapeKind::Rounded
            | ShapeKind::Ellipse
            | ShapeKind::Circle
            | ShapeKind::Diamond
            | ShapeKind::Triangle
            | ShapeKind::Arrow
            | ShapeKind::Chevron
            | ShapeKind::Pentagon
    )
}

fn supports_native_transform(kind: &NodeKind, scale: bool, flip: bool) -> bool {
    let geometry_only = matches!(
        kind,
        NodeKind::Shape {
            label: None,
            shape,
        } if is_native_transformable_shape(*shape)
    ) || matches!(
        kind,
        NodeKind::Image { .. }
            | NodeKind::Svg { .. }
            | NodeKind::Icon { .. }
            | NodeKind::Divider { .. }
    );
    let rotation_only = !scale
        && !flip
        && (matches!(kind, NodeKind::Text { .. } | NodeKind::Bullets { .. })
            || matches!(kind, NodeKind::Shape { shape, .. } if is_native_transformable_shape(*shape)));
    geometry_only || rotation_only
}

fn apply_group_transform(node: &mut LayoutNode, m: Matrix) -> bool {
    if !node.node.grouped
        || !matches!(
            node.node.kind,
            NodeKind::Row { .. }
                | NodeKind::Column { .. }
                | NodeKind::Grid { .. }
                | NodeKind::Stack { .. }
                | NodeKind::Box { .. }
                | NodeKind::Diagram { .. }
        )
        || !node.style.transforms.iter().all(|op| {
            matches!(
                op,
                TransformOp::Rotate(_) | TransformOp::Translate(..) | TransformOp::Scale(..)
            )
        })
    {
        return false;
    }
    let Some((scale_x, scale_y, degrees, flip)) = m.native_axes() else {
        return false;
    };
    if flip || (scale_x - scale_y).abs() > 0.0001 {
        return false;
    }
    let [origin_x, origin_y] = node
        .style
        .transform_origin
        .unwrap_or([Length::Percent(50.0); 2]);
    let center_x = node.rect.width * 0.5;
    let center_y = node.rect.height * 0.5;
    let origin_x = origin_x
        .resolve_pt(Some(node.rect.width))
        .unwrap_or_default();
    let origin_y = origin_y
        .resolve_pt(Some(node.rect.height))
        .unwrap_or_default();
    let (x, y) = m.apply(center_x - origin_x, center_y - origin_y);
    let offset = (x + origin_x - center_x, y + origin_y - center_y);
    if !offset.0.is_finite() || !offset.1.is_finite() {
        return false;
    }
    // Child coordinates stay in the original frame. The group shifts its center in the parent
    // coordinate space before rotating, so native and preview use the same pivot.
    node.group_rotation = Some(GroupRotation {
        degrees,
        offset,
        scale: scale_x,
    });
    node.style.rotate_deg = 0.0;
    true
}

fn apply_native_transform(node: &mut LayoutNode, m: Matrix) -> bool {
    let Some((sx, sy, angle, flip)) = m.native_axes() else {
        return false;
    };
    let scale = (sx - 1.0).abs() > 0.0001 || (sy - 1.0).abs() > 0.0001;
    if !node.children.is_empty() || !supports_native_transform(&node.node.kind, scale, flip) {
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

fn diagnose_overlaps(node: &LayoutNode, diag: &mut SlideDiagnostics<'_>) {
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
                diag.advisory(
                    &node.node,
                    "CSS order changed the position of overlapping objects; their paint and reading order follows the authored order",
                );
                return;
            }
        }
    }
}
