//! Media nodes: raster images, inline SVG, icons and audio/video placeholders.

use presentlib_ir::{ImageFit, MediaKind, NodeKind};
use presentlib_layout::{LayoutNode, Rect};

use crate::escape::{base64_encode, svg_escape};
use crate::paint::{corner_path, preserve_aspect_ratio};
use crate::renderer::SvgRenderer;

/// The source of an audio/video node: its kind, file and optional poster image.
struct MediaSource<'a> {
    kind: MediaKind,
    src: &'a str,
    poster: Option<&'a str>,
}

/// An `<image>` element: where it is drawn, what it shows and how it is clipped.
struct ImageElement<'a> {
    rect: Rect,
    href: &'a str,
    preserve_aspect_ratio: &'a str,
    clip_id: Option<&'a str>,
}

impl ImageElement<'_> {
    fn markup(&self) -> String {
        let r = self.rect;
        let clip = self
            .clip_id
            .map(|id| format!(" clip-path=\"url(#{id})\""))
            .unwrap_or_default();
        format!(
            "  <image x=\"{:.2}\" y=\"{:.2}\" width=\"{:.2}\" height=\"{:.2}\" href=\"{}\" preserveAspectRatio=\"{}\"{clip}/>\n",
            r.x,
            r.y,
            r.width,
            r.height,
            svg_escape(self.href),
            self.preserve_aspect_ratio,
        )
    }
}

/// An image scaled up so that only its `[top, right, bottom, left]` crop fills `r`.
fn cropped_image<'a>(
    r: Rect,
    href: &'a str,
    [top, right, bottom, left]: [f32; 4],
    clip_id: Option<&'a str>,
) -> ImageElement<'a> {
    let full_w = r.width / (1.0 - left - right).max(0.05);
    let full_h = r.height / (1.0 - top - bottom).max(0.05);
    ImageElement {
        rect: Rect {
            x: r.x - left * full_w,
            y: r.y - top * full_h,
            width: full_w,
            height: full_h,
        },
        href,
        preserve_aspect_ratio: "none",
        clip_id,
    }
}

impl SvgRenderer<'_> {
    /// Render an image, inline SVG, icon or media node; other kinds are ignored.
    pub(crate) fn emit_media_node(&mut self, ln: &LayoutNode, opacity: &str) {
        match &ln.node.kind {
            NodeKind::Image { src, fit, .. } => self.emit_image(ln, src, *fit),
            NodeKind::Svg { raw_svg, .. } => self.emit_inline_svg(ln, raw_svg, opacity),
            NodeKind::Icon { name, stroke_width } => {
                self.emit_icon(ln, name, *stroke_width, opacity);
            }
            NodeKind::Media {
                kind, src, poster, ..
            } => {
                let source = MediaSource {
                    kind: *kind,
                    src,
                    poster: poster.as_deref(),
                };
                self.emit_media(ln, &source, opacity);
            }
            _ => {}
        }
    }

    /// Cropped or rounded images use an SVG `<clipPath>`.
    fn emit_image(&mut self, ln: &LayoutNode, src: &str, fit: ImageFit) {
        let Some(href) = self.opts.asset_source().image_data_url(src) else {
            return;
        };
        let r = ln.image_content_rect.unwrap_or(ln.rect);
        if r.width <= 0.0 || r.height <= 0.0 {
            return;
        }
        let fit = if ln.image_content_rect.is_some() {
            ImageFit::Stretch
        } else {
            fit
        };
        let rx = if ln.style.border_radius > 0.0 {
            ln.style.border_radius.min(r.width.min(r.height) * 0.5)
        } else {
            0.0
        };
        let polygon = ln
            .node
            .attrs
            .get("mask-polygon")
            .and_then(|s| presentlib_ir::picture_mask::PictureMask::parse(s))
            .map(|mask| {
                let mut path = String::new();
                for (index, (x, y)) in mask.points.iter().enumerate() {
                    let command = if index == 0 { "M" } else { "L" };
                    let x = r.x + r.width * (*x as f64 / mask.width as f64) as f32;
                    let y = r.y + r.height * (*y as f64 / mask.height as f64) as f32;
                    path.push_str(&format!("{command} {x} {y} "));
                }
                path.push('Z');
                path
            });
        let fit = if polygon.is_some() && ln.image_content_rect.is_none() {
            ImageFit::Stretch
        } else {
            fit
        };
        let corner = polygon.or_else(|| corner_path(ln, r));
        let clip_id = (ln.image_src_rect.is_some() || rx > 0.0 || corner.is_some())
            .then(|| self.add_clip_path("img-clip", r, rx, corner.as_deref()));
        let element = match ln.image_src_rect {
            Some(crop) => cropped_image(r, &href, crop, clip_id.as_deref()),
            None => ImageElement {
                rect: r,
                href: &href,
                preserve_aspect_ratio: preserve_aspect_ratio(fit),
                clip_id: clip_id.as_deref(),
            },
        };
        self.out.push_str(&element.markup());
    }

    fn emit_inline_svg(&mut self, ln: &LayoutNode, raw_svg: &str, opacity: &str) {
        let r = ln.rect;
        if !presentlib_ir::security::safe_svg(raw_svg) {
            return;
        }
        // Browsers render an SVG referenced by <image> in image mode, which
        // disables scripts and keeps authored markup outside Studio's DOM.
        let data = base64_encode(raw_svg.as_bytes());
        self.out.push_str(&format!(
            "  <image x=\"{:.2}\" y=\"{:.2}\" width=\"{:.2}\" height=\"{:.2}\" href=\"data:image/svg+xml;base64,{data}\"{opacity}/>\n",
            r.x, r.y, r.width, r.height
        ));
    }

    fn emit_icon(&mut self, ln: &LayoutNode, name: &str, stroke_width: f32, opacity: &str) {
        let Some(inner) = presentlib_ir::icons::icon_svg_inner(name) else {
            return;
        };
        let r = ln.rect;
        self.out.push_str(&format!(
            "  <svg x=\"{:.2}\" y=\"{:.2}\" width=\"{:.2}\" height=\"{:.2}\" viewBox=\"0 0 24 24\" fill=\"none\" stroke=\"{}\" stroke-width=\"{stroke_width:.2}\" stroke-linecap=\"round\" stroke-linejoin=\"round\"{opacity}>{inner}</svg>\n",
            r.x,
            r.y,
            r.width,
            r.height,
            ln.style.color.to_css()
        ));
    }

    /// A poster (or flat colour) backdrop with a play badge and the file name.
    fn emit_media(&mut self, ln: &LayoutNode, source: &MediaSource<'_>, opacity: &str) {
        let r = ln.rect;
        self.emit_media_backdrop(r, source, opacity);
        let cx = r.x + r.width * 0.5;
        let cy = r.y + r.height * 0.5;
        let rad = (r.width.min(r.height) * 0.16).clamp(10.0, 24.0);
        self.out.push_str(&format!(
            "  <circle cx=\"{cx:.2}\" cy=\"{cy:.2}\" r=\"{rad:.2}\" fill=\"rgba(255,255,255,0.22)\"/>\n"
        ));
        self.out.push_str(&format!(
            "  <polygon points=\"{:.2},{:.2} {:.2},{:.2} {:.2},{:.2}\" fill=\"#ffffff\"/>\n",
            cx - rad * 0.25,
            cy - rad * 0.4,
            cx + rad * 0.45,
            cy,
            cx - rad * 0.25,
            cy + rad * 0.4,
        ));
        let src = source.src;
        let label = src.rsplit('/').next().unwrap_or(src);
        if !label.is_empty() && r.height >= 40.0 {
            self.out.push_str(&format!(
                "  <text x=\"{:.2}\" y=\"{:.2}\" fill=\"#d0d7e2\" font-family=\"sans-serif\" font-size=\"9\" text-anchor=\"middle\">{}</text>\n",
                cx,
                r.y + r.height - 8.0,
                svg_escape(label)
            ));
        }
    }

    fn emit_media_backdrop(&mut self, r: Rect, source: &MediaSource<'_>, opacity: &str) {
        let poster = source
            .poster
            .and_then(|src| self.opts.asset_source().image_data_url(src));
        if let Some(p) = poster {
            self.out.push_str(&format!(
                "  <image x=\"{:.2}\" y=\"{:.2}\" width=\"{:.2}\" height=\"{:.2}\" href=\"{}\" preserveAspectRatio=\"xMidYMid slice\"{opacity}/>\n",
                r.x, r.y, r.width, r.height, svg_escape(&p)
            ));
        } else {
            let fill = match source.kind {
                MediaKind::Video => "#18202e",
                MediaKind::Audio => "#202938",
            };
            self.out.push_str(&format!(
                "  <rect x=\"{:.2}\" y=\"{:.2}\" width=\"{:.2}\" height=\"{:.2}\" rx=\"6\" fill=\"{fill}\"{opacity}/>\n",
                r.x, r.y, r.width, r.height
            ));
        }
    }
}
