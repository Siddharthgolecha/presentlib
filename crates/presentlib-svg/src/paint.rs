//! Fills, strokes and backing rectangles.

use crate::escape::svg_escape;
use presentlib_ir::{GradientCorner, GradientKind, ImageFit, Length};
use presentlib_layout::{LayoutNode, Rect, fit_background_image, image_dimensions_from_bytes};
use presentlib_style::{Background, BackgroundImage, BorderStyle, ComputedStyle};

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
pub(crate) fn svg_fill(
    bg: &Background,
    rect: Option<presentlib_layout::Rect>,
    defs: &mut String,
    counter: &mut usize,
) -> String {
    match bg {
        Background::Solid(c) => c.to_css(),
        Background::Gradient(g) => {
            *counter += 1;
            let id = format!("grad_{}", *counter);
            match g.kind {
                GradientKind::Linear => {
                    let (x1, y1, x2, y2) = if let Some(corner) = g.corner {
                        let (width, height) = rect
                            .map(|r| (r.width, r.height))
                            .filter(|(w, h)| *w > 0.0 && *h > 0.0)
                            .unwrap_or((1.0, 1.0));
                        // CSS corner directions use the perpendicular to the line between
                        // the two adjacent corners. Its screen-space direction is (H, W).
                        let ux = height * corner_x(corner);
                        let uy = width * corner_y(corner);
                        let norm = (ux * ux + uy * uy).sqrt();
                        let nx = ux / norm;
                        let ny = uy / norm;
                        // Half the CSS gradient-line length for this box and angle.
                        let half_length = width * height / norm;
                        let dx = nx * half_length / width * 100.0;
                        let dy = ny * half_length / height * 100.0;
                        (50.0 - dx, 50.0 - dy, 50.0 + dx, 50.0 + dy)
                    } else {
                        let rad = (g.angle - 90.0).to_radians();
                        let x1 = 50.0 - 50.0 * rad.cos();
                        let y1 = 50.0 - 50.0 * rad.sin();
                        let x2 = 50.0 + 50.0 * rad.cos();
                        let y2 = 50.0 + 50.0 * rad.sin();
                        (x1, y1, x2, y2)
                    };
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
            format!("url(#{id})")
        }
    }
}

fn corner_x(corner: GradientCorner) -> f32 {
    match corner {
        GradientCorner::TopLeft | GradientCorner::BottomLeft => -1.0,
        GradientCorner::TopRight | GradientCorner::BottomRight => 1.0,
    }
}

fn corner_y(corner: GradientCorner) -> f32 {
    match corner {
        GradientCorner::TopLeft | GradientCorner::TopRight => -1.0,
        GradientCorner::BottomLeft | GradientCorner::BottomRight => 1.0,
    }
}

pub(crate) fn corner_path(ln: &LayoutNode, rect: presentlib_layout::Rect) -> Option<String> {
    use presentlib_layout::{RoundedPathStep, rounded_path};
    use std::fmt::Write;
    let mut path = String::new();
    for step in rounded_path(rect, &ln.style)? {
        let _ = match step {
            RoundedPathStep::Move((x, y)) => write!(&mut path, "M{x:.4},{y:.4}"),
            RoundedPathStep::Line((x, y)) => write!(&mut path, " L{x:.4},{y:.4}"),
            RoundedPathStep::Cubic((x1, y1), (x2, y2), (x, y)) => {
                write!(&mut path, " C{x1:.4},{y1:.4} {x2:.4},{y2:.4} {x:.4},{y:.4}")
            }
            RoundedPathStep::Close => write!(&mut path, " Z"),
        };
    }
    Some(path)
}

/// The SVG `preserveAspectRatio` value that realises an image `fit`.
pub(crate) fn preserve_aspect_ratio(fit: ImageFit) -> &'static str {
    match fit {
        ImageFit::Stretch => "none",
        ImageFit::Cover => "xMidYMid slice",
        ImageFit::Contain => "xMidYMid meet",
    }
}

pub(crate) fn positioned_preserve_aspect_ratio(fit: ImageFit, position: [Length; 2]) -> String {
    if fit == ImageFit::Stretch {
        return "none".to_string();
    }
    let align = |axis: usize| match position[axis] {
        Length::Percent(value) if value <= 0.0 => "Min",
        Length::Percent(value) if value >= 100.0 => "Max",
        _ => "Mid",
    };
    format!(
        "x{}Y{} {}",
        align(0),
        align(1),
        match fit {
            ImageFit::Cover => "slice",
            ImageFit::Contain => "meet",
            ImageFit::Stretch => unreachable!(),
        }
    )
}

impl SvgRenderer<'_> {
    pub(crate) fn background_image_geometry(
        &self,
        frame: Rect,
        image: &BackgroundImage,
        position: [Length; 2],
    ) -> (Rect, String) {
        if let Some((_, bytes)) = self.opts.asset_source().read_image(&image.src)
            && let Some(dimensions) = image_dimensions_from_bytes(&bytes, &image.src)
        {
            return (
                fit_background_image(frame, dimensions, image.fit, position),
                "none".to_string(),
            );
        }
        (frame, positioned_preserve_aspect_ratio(image.fit, position))
    }

    /// Register a `<clipPath>` named `{prefix}-{n}` and return its id. It follows `corner` (a
    /// per-corner rounded path) when given, else a rectangle of `rect` rounded by `rx`.
    pub(crate) fn add_clip_path(
        &mut self,
        prefix: &str,
        rect: presentlib_layout::Rect,
        rx: f32,
        corner: Option<&str>,
    ) -> String {
        self.add_clip_path_with_rule(prefix, rect, rx, corner, false)
    }

    pub(crate) fn add_clip_path_with_rule(
        &mut self,
        prefix: &str,
        rect: presentlib_layout::Rect,
        rx: f32,
        corner: Option<&str>,
        even_odd: bool,
    ) -> String {
        self.def_counter += 1;
        let cid = format!("{prefix}-{}", self.def_counter);
        if let Some(path) = corner {
            let rule = if even_odd {
                " fill-rule=\"evenodd\" clip-rule=\"evenodd\""
            } else {
                ""
            };
            self.defs.push_str(&format!(
                "    <clipPath id=\"{cid}\"><path d=\"{path}\"{rule}/></clipPath>\n"
            ));
        } else {
            self.defs.push_str(&format!(
                "    <clipPath id=\"{cid}\"><rect x=\"{:.2}\" y=\"{:.2}\" width=\"{:.2}\" height=\"{:.2}\" rx=\"{rx:.2}\"/></clipPath>\n",
                rect.x, rect.y, rect.width, rect.height
            ));
        }
        cid
    }

    /// Fill paint for the node's background, or `none`.
    pub(crate) fn fill_or_none(&mut self, ln: &LayoutNode) -> String {
        ln.style
            .background
            .as_ref()
            .map(|bg| svg_fill(bg, Some(ln.rect), &mut self.defs, &mut self.def_counter))
            .unwrap_or_else(|| "none".to_string())
    }

    pub(crate) fn shadow_filter(&mut self, ln: &LayoutNode) -> String {
        self.shadow_filter_for(ln, ln.style.box_shadow, ln.style.inner_shadow)
    }

    /// Filter the already-clipped alpha of an image for CSS `drop-shadow()`.
    pub(crate) fn picture_drop_shadow_filter(&mut self, ln: &LayoutNode) -> String {
        self.shadow_filter_for(ln, ln.style.picture_drop_shadow, ln.style.inner_shadow)
    }

    fn shadow_filter_for(
        &mut self,
        ln: &LayoutNode,
        outer: Option<presentlib_ir::Shadow>,
        inner: Option<presentlib_ir::Shadow>,
    ) -> String {
        use std::fmt::Write;
        const MAX_SHADOW_BLUR_PT: f32 = 256.0;
        const MAX_SHADOW_OFFSET_PT: f32 = 512.0;
        const MAX_SHADOW_SPREAD_PT: f32 = 512.0;
        let clamp_shadow = |mut s: presentlib_ir::Shadow| {
            s.blur = if s.blur.is_finite() {
                s.blur.clamp(0.0, MAX_SHADOW_BLUR_PT)
            } else {
                0.0
            };
            s.x = if s.x.is_finite() {
                s.x.clamp(-MAX_SHADOW_OFFSET_PT, MAX_SHADOW_OFFSET_PT)
            } else {
                0.0
            };
            s.y = if s.y.is_finite() {
                s.y.clamp(-MAX_SHADOW_OFFSET_PT, MAX_SHADOW_OFFSET_PT)
            } else {
                0.0
            };
            s
        };
        let (outer, inner) = (outer.map(clamp_shadow), inner.map(clamp_shadow));
        if (outer.is_none() && inner.is_none())
            || !ln.rect.x.is_finite()
            || !ln.rect.y.is_finite()
            || !ln.rect.width.is_finite()
            || !ln.rect.height.is_finite()
        {
            return String::new();
        }
        self.def_counter += 1;
        let id = format!("shadow-{}", self.def_counter);
        let rect = ln.rect;
        let spread = [outer, inner]
            .into_iter()
            .flatten()
            .fold(0.0_f32, |extent, shadow| {
                extent.max(shadow.blur * 2.0 + shadow.x.abs().max(shadow.y.abs()))
            })
            .min(MAX_SHADOW_SPREAD_PT);
        let _ = write!(
            &mut self.defs,
            "<filter id=\"{id}\" filterUnits=\"userSpaceOnUse\" x=\"{:.4}\" y=\"{:.4}\" width=\"{:.4}\" height=\"{:.4}\">",
            rect.x - spread,
            rect.y - spread,
            rect.width + 2.0 * spread,
            rect.height + 2.0 * spread
        );
        if let Some(shadow) = outer {
            let _ = write!(
                &mut self.defs,
                "<feGaussianBlur in=\"SourceAlpha\" stdDeviation=\"{:.4}\"/><feOffset dx=\"{:.4}\" dy=\"{:.4}\" result=\"outerMask\"/><feFlood flood-color=\"#{}\" flood-opacity=\"{:.4}\"/><feComposite in2=\"outerMask\" operator=\"in\" result=\"outer\"/>",
                shadow.blur / 2.0,
                shadow.x,
                shadow.y,
                shadow.color.to_ooxml_hex(),
                shadow.color.a
            );
        }
        if let Some(shadow) = inner {
            let _ = write!(
                &mut self.defs,
                "<feGaussianBlur in=\"SourceAlpha\" stdDeviation=\"{:.4}\"/><feOffset dx=\"{:.4}\" dy=\"{:.4}\" result=\"shifted\"/><feComposite in=\"SourceAlpha\" in2=\"shifted\" operator=\"out\" result=\"innerMask\"/><feFlood flood-color=\"#{}\" flood-opacity=\"{:.4}\"/><feComposite in2=\"innerMask\" operator=\"in\" result=\"inner\"/>",
                shadow.blur / 2.0,
                shadow.x,
                shadow.y,
                shadow.color.to_ooxml_hex(),
                shadow.color.a
            );
        }
        self.defs.push_str("<feMerge>");
        if outer.is_some() {
            self.defs.push_str("<feMergeNode in=\"outer\"/>");
        }
        self.defs.push_str("<feMergeNode in=\"SourceGraphic\"/>");
        if inner.is_some() {
            self.defs.push_str("<feMergeNode in=\"inner\"/>");
        }
        self.defs.push_str("</feMerge></filter>\n");
        format!(" filter=\"url(#{id})\"")
    }

    pub(crate) fn emit_rect(&mut self, ln: &LayoutNode, opacity: &str) {
        let r = ln.rect;
        let fill = self.fill_or_none(ln);
        let filter = self.shadow_filter(ln);
        let stroke = stroke_attrs(&ln.style);
        let corner = corner_path(ln, r);
        let image = ln
            .style
            .background_image
            .as_ref()
            .filter(|b| !b.src.is_empty());
        let overlay = image.and_then(|b| b.overlay.as_ref());
        let outline = if overlay.is_some() { "" } else { &stroke };
        let underlay_filter = if overlay.is_some() { "" } else { &filter };
        self.emit_box_layer(
            ln,
            corner.as_deref(),
            &fill,
            outline,
            opacity,
            underlay_filter,
        );
        if let Some(image) = image
            && let Some(href) = self.opts.asset_source().image_data_url(&image.src)
        {
            let clip =
                self.add_clip_path("bgimg-clip", r, ln.style.border_radius, corner.as_deref());
            self.emit_background_image(ln, image, &href, &clip, opacity);
        }
        if let Some(gradient) = overlay {
            let fill = svg_fill(
                &Background::Gradient(gradient.clone()),
                Some(ln.rect),
                &mut self.defs,
                &mut self.def_counter,
            );
            self.emit_box_layer(ln, corner.as_deref(), &fill, &stroke, opacity, &filter);
        }
        self.emit_side_borders(ln, opacity);
    }

    fn emit_box_layer(
        &mut self,
        ln: &LayoutNode,
        corner: Option<&str>,
        fill: &str,
        stroke: &str,
        opacity: &str,
        filter: &str,
    ) {
        let r = ln.rect;
        if let Some(path) = corner {
            self.out.push_str(&format!(
                "  <path d=\"{path}\" fill=\"{fill}\"{stroke}{opacity}{filter}/>\n"
            ));
        } else {
            self.out.push_str(&format!(
                "  <rect x=\"{:.2}\" y=\"{:.2}\" width=\"{:.2}\" height=\"{:.2}\" rx=\"{:.2}\" fill=\"{fill}\"{stroke}{opacity}{filter}/>\n",
                r.x, r.y, r.width, r.height, ln.style.border_radius
            ));
        }
    }

    pub(crate) fn emit_background_image(
        &mut self,
        ln: &LayoutNode,
        image: &BackgroundImage,
        href: &str,
        clip: &str,
        opacity: &str,
    ) {
        let (r, par) = self.background_image_geometry(ln.rect, image, ln.style.background_position);
        self.out.push_str(&format!(
            "  <image x=\"{:.2}\" y=\"{:.2}\" width=\"{:.2}\" height=\"{:.2}\" href=\"{}\" preserveAspectRatio=\"{}\" clip-path=\"url(#{clip})\"{opacity}/>\n",
            r.x, r.y, r.width, r.height, svg_escape(href), par
        ));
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
