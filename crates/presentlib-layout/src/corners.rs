//! Shared PowerPoint and SVG path for independent rounded corners.

use presentlib_ir::Length;
use presentlib_style::ComputedStyle;

use crate::Rect;

pub type Point = (f32, f32);

#[derive(Clone, Copy)]
pub enum RoundedPathStep {
    Move(Point),
    Line(Point),
    Cubic(Point, Point, Point),
    Close,
}

pub fn rounded_path(rect: Rect, style: &ComputedStyle) -> Option<[RoundedPathStep; 10]> {
    use RoundedPathStep::{Close, Cubic, Line, Move};
    if style.corner_radii.iter().all(Option::is_none) {
        return None;
    }
    let fallback = [Length::Pt(style.border_radius); 2];
    let mut radii = style.corner_radii.map(|corner| {
        let [rx, ry] = corner.unwrap_or(fallback);
        (
            rx.resolve_pt(Some(rect.width)).unwrap_or_default(),
            ry.resolve_pt(Some(rect.height)).unwrap_or_default(),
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
    .fold(1.0, f32::min)
    .max(0.0);
    for (x, y) in &mut radii {
        *x *= shrink;
        *y *= shrink;
        if *x == 0.0 || *y == 0.0 {
            *x = 0.0;
            *y = 0.0;
        }
    }
    let [(tlx, tly), (trx, try_), (brx, bry), (blx, bly)] = radii;
    let (l, t, r, b) = (rect.x, rect.y, rect.x + rect.width, rect.y + rect.height);
    // Distance from the arc endpoint to the adjacent cubic control point, as a fraction of radius.
    let k = 0.552_284_8;
    Some([
        Move((l + tlx, t)),
        Line((r - trx, t)),
        Cubic(
            (r - trx + k * trx, t),
            (r, t + try_ - k * try_),
            (r, t + try_),
        ),
        Line((r, b - bry)),
        Cubic((r, b - bry + k * bry), (r - brx + k * brx, b), (r - brx, b)),
        Line((l + blx, b)),
        Cubic((l + blx - k * blx, b), (l, b - bly + k * bly), (l, b - bly)),
        Line((l, t + tly)),
        Cubic((l, t + tly - k * tly), (l + tlx - k * tlx, t), (l + tlx, t)),
        Close,
    ])
}
