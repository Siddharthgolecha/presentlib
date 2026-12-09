//! Fills, strokes and backing rectangles.

use presentlib_layout::LayoutNode;
use presentlib_style::{Background, ComputedStyle};

use crate::renderer::SvgRenderer;

/// Whether a node paints a background or border of its own.
pub(crate) fn has_visible_box(ln: &LayoutNode) -> bool {
    ln.style.background.is_some()
        || (ln.style.border_width > 0.0 && ln.style.border_color.is_some())
}

pub(crate) fn stroke_attrs(style: &ComputedStyle) -> String {
    if style.border_width > 0.0
        && let Some(c) = style.border_color
    {
        format!(
            " stroke=\"{}\" stroke-width=\"{:.2}\"",
            c.to_css(),
            style.border_width
        )
    } else {
        String::new()
    }
}

/// CSS paint for a background; gradients are registered in `defs` and referenced by `url(#id)`.
pub(crate) fn svg_fill(bg: &Background, defs: &mut String, counter: &mut usize) -> String {
    match bg {
        Background::Solid(c) => c.to_css(),
        Background::Gradient(g) => {
            *counter += 1;
            let id = format!("grad_{}", *counter);
            let rad = (g.angle - 90.0).to_radians();
            let x1 = 50.0 - 50.0 * rad.cos();
            let y1 = 50.0 - 50.0 * rad.sin();
            let x2 = 50.0 + 50.0 * rad.cos();
            let y2 = 50.0 + 50.0 * rad.sin();
            defs.push_str(&format!(
                "    <linearGradient id=\"{id}\" x1=\"{x1:.1}%\" y1=\"{y1:.1}%\" x2=\"{x2:.1}%\" y2=\"{y2:.1}%\">\n"
            ));
            for stop in &g.stops {
                defs.push_str(&format!(
                    "      <stop offset=\"{:.1}%\" stop-color=\"{}\"/>\n",
                    stop.pos * 100.0,
                    stop.color.to_css()
                ));
            }
            defs.push_str("    </linearGradient>\n");
            format!("url(#{})", id)
        }
    }
}

impl SvgRenderer<'_> {
    /// Fill paint for the node's background, or `none`.
    pub(crate) fn fill_or_none(&mut self, ln: &LayoutNode) -> String {
        ln.style
            .background
            .as_ref()
            .map(|bg| svg_fill(bg, &mut self.defs, &mut self.def_counter))
            .unwrap_or_else(|| "none".to_string())
    }

    pub(crate) fn emit_rect(&mut self, ln: &LayoutNode, opacity_attr: &str) {
        let r = ln.rect;
        let fill = self.fill_or_none(ln);
        let stroke = stroke_attrs(&ln.style);
        self.out.push_str(&format!(
            "  <rect x=\"{:.2}\" y=\"{:.2}\" width=\"{:.2}\" height=\"{:.2}\" rx=\"{:.2}\" fill=\"{fill}\"{stroke}{opacity_attr}/>\n",
            r.x, r.y, r.width, r.height, ln.style.border_radius
        ));
    }

    /// Draw the node's background/border rectangle when it has one.
    pub(crate) fn emit_backing_rect(&mut self, ln: &LayoutNode, opacity_attr: &str) {
        if has_visible_box(ln) {
            self.emit_rect(ln, opacity_attr);
        }
    }
}
