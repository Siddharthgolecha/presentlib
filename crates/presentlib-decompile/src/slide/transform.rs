use presentlib_ir::units::EMU_PER_PT;
use presentlib_layout::Rect;

use crate::xml_util::XmlNode;

/// Affine 2D transform mapping group-local EMU coordinates into slide pt coordinates.
#[derive(Debug, Clone, Copy)]
pub(super) struct GroupTransform {
    /// Offset in pt added after scaling
    tx: f32,
    ty: f32,
    /// Scale factors from child coordinate space to slide pt
    sx: f32,
    sy: f32,
    /// Child origin in child coordinate space (pt)
    ch_x: f32,
    ch_y: f32,
}

impl GroupTransform {
    pub(super) fn identity() -> Self {
        Self {
            tx: 0.0,
            ty: 0.0,
            sx: 1.0,
            sy: 1.0,
            ch_x: 0.0,
            ch_y: 0.0,
        }
    }

    pub(super) fn has_nonuniform_scale(&self) -> bool {
        (self.sx - self.sy).abs() > 0.0001
    }

    pub(super) fn apply_rect(&self, r: Rect) -> Rect {
        Rect {
            x: self.tx + (r.x - self.ch_x) * self.sx,
            y: self.ty + (r.y - self.ch_y) * self.sy,
            width: r.width * self.sx,
            height: r.height * self.sy,
        }
    }

    pub(super) fn compose(&self, grp_xfrm: &XmlNode) -> Option<(Rect, Self)> {
        let off = grp_xfrm.child("off")?;
        let ext = grp_xfrm.child("ext")?;
        let gx = off.attr_i64("x")? as f32 / EMU_PER_PT;
        let gy = off.attr_i64("y")? as f32 / EMU_PER_PT;
        let gw = ext.attr_i64("cx")? as f32 / EMU_PER_PT;
        let gh = ext.attr_i64("cy")? as f32 / EMU_PER_PT;

        let slide_rect = self.apply_rect(Rect {
            x: gx,
            y: gy,
            width: gw,
            height: gh,
        });

        let (ch_x, ch_y, ch_w, ch_h) = match (grp_xfrm.child("chOff"), grp_xfrm.child("chExt")) {
            (Some(co), Some(ce)) => {
                let cx = co.attr_i64("x").unwrap_or(0) as f32 / EMU_PER_PT;
                let cy = co.attr_i64("y").unwrap_or(0) as f32 / EMU_PER_PT;
                let cw = ce.attr_i64("cx").unwrap_or(0) as f32 / EMU_PER_PT;
                let ch = ce.attr_i64("cy").unwrap_or(0) as f32 / EMU_PER_PT;
                (cx, cy, cw, ch)
            }
            _ => (gx, gy, gw, gh),
        };

        let sx = if ch_w.abs() > 1e-3 {
            slide_rect.width / ch_w
        } else {
            1.0
        };
        let sy = if ch_h.abs() > 1e-3 {
            slide_rect.height / ch_h
        } else {
            1.0
        };

        Some((
            slide_rect,
            Self {
                tx: slide_rect.x,
                ty: slide_rect.y,
                sx,
                sy,
                ch_x,
                ch_y,
            },
        ))
    }
}
