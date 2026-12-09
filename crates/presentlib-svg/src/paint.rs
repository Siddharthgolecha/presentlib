//! Fills, strokes and backing rectangles.

use presentlib_ir::{GradientKind, ImageFit};
use presentlib_layout::LayoutNode;
use presentlib_style::{Background, BorderStyle, ComputedStyle};

use crate::escape::svg_escape;
use crate::renderer::SvgRenderer;

/// Whether a node paints a background or border of its own.
pub(crate) fn has_visible_box(ln: &LayoutNode) -> bool {
    ln.style.background.is_some()
        || ln
            .style
            .background_image
            .as_ref()
            .is_some_and(|b| !b.src.is_empty())
        || ln.style.resolved_borders().has_any()
}

pub(crate) fn dash_attr(style: BorderStyle) -> &'static str {
    match style {
        BorderStyle::Solid => "",
        BorderStyle::Dashed => " stroke-dasharray=\"6 4\"",
        BorderStyle::Dotted => " stroke-dasharray=\"2 3\"",
    }
}

pub(crate) fn stroke_attrs(style: &ComputedStyle) -> String {
    let borders = style.resolved_borders();
    if borders.is_uniform()
        && let Some(side) = borders.top
    {
        format!(
            " stroke=\"{}\" stroke-width=\"{:.2}\"{}",
            side.color.to_css(),
            side.width,
            dash_attr(side.style)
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
            match g.kind {
                GradientKind::Linear => {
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
                }
                GradientKind::Radial { cx, cy } => {
                    defs.push_str(&format!(
                        "    <radialGradient id=\"{id}\" cx=\"{:.1}%\" cy=\"{:.1}%\" r=\"50%\">\n",
                        cx * 100.0,
                        cy * 100.0
                    ));
                    for stop in &g.stops {
                        defs.push_str(&format!(
                            "      <stop offset=\"{:.1}%\" stop-color=\"{}\"/>\n",
                            stop.pos * 100.0,
                            stop.color.to_css()
                        ));
                    }
                    defs.push_str("    </radialGradient>\n");
                }
            }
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
        if let Some(bg_img) = ln
            .style
            .background_image
            .as_ref()
            .filter(|b| !b.src.is_empty())
        {
            self.def_counter += 1;
            let cid = format!("bgimg-clip-{}", self.def_counter);
            self.defs.push_str(&format!(
                "    <clipPath id=\"{cid}\"><rect x=\"{:.2}\" y=\"{:.2}\" width=\"{:.2}\" height=\"{:.2}\" rx=\"{:.2}\"/></clipPath>\n",
                r.x, r.y, r.width, r.height, ln.style.border_radius
            ));
            let par = match bg_img.fit {
                ImageFit::Stretch => "none",
                ImageFit::Cover => "xMidYMid slice",
                ImageFit::Contain => "xMidYMid meet",
            };
            self.out.push_str(&format!(
                "  <image x=\"{:.2}\" y=\"{:.2}\" width=\"{:.2}\" height=\"{:.2}\" href=\"{}\" preserveAspectRatio=\"{par}\" clip-path=\"url(#{cid})\"{opacity_attr}/>\n",
                r.x,
                r.y,
                r.width,
                r.height,
                svg_escape(&bg_img.src)
            ));
        }
        self.emit_side_borders(ln, opacity_attr);
    }

    pub(crate) fn emit_side_borders(&mut self, ln: &LayoutNode, opacity_attr: &str) {
        let borders = ln.style.resolved_borders();
        if borders.is_uniform() || !borders.has_any() {
            return;
        }
        let r = ln.rect;
        let edges = [
            (borders.top, r.x, r.y, r.x + r.width, r.y),
            (
                borders.right,
                r.x + r.width,
                r.y,
                r.x + r.width,
                r.y + r.height,
            ),
            (
                borders.bottom,
                r.x,
                r.y + r.height,
                r.x + r.width,
                r.y + r.height,
            ),
            (borders.left, r.x, r.y, r.x, r.y + r.height),
        ];
        for (side_opt, x1, y1, x2, y2) in edges {
            if let Some(side) = side_opt {
                self.out.push_str(&format!(
                    "  <line x1=\"{x1:.2}\" y1=\"{y1:.2}\" x2=\"{x2:.2}\" y2=\"{y2:.2}\" stroke=\"{}\" stroke-width=\"{:.2}\"{}{opacity_attr}/>\n",
                    side.color.to_css(),
                    side.width,
                    dash_attr(side.style)
                ));
            }
        }
    }

    /// Draw the node's background/border rectangle when it has one.
    pub(crate) fn emit_backing_rect(&mut self, ln: &LayoutNode, opacity_attr: &str) {
        if has_visible_box(ln) {
            self.emit_rect(ln, opacity_attr);
        }
    }
}
