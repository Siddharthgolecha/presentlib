//! Media nodes: raster images, inline SVG, icons and audio/video placeholders.

use presentlib_ir::picture_mask::PictureMaskCommand;
use presentlib_ir::{ImageFit, MediaKind, NodeKind};
use presentlib_layout::{LayoutNode, Rect, uncropped_image_rect};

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

impl SvgRenderer<'_> {
    /// Render an image, inline SVG, icon or media node; other kinds are ignored.
    pub(crate) fn emit_media_node(&mut self, ln: &LayoutNode, opacity: &str) {
        match &ln.node.kind {
            NodeKind::Image { src, fit, .. } => self.emit_image(ln, src, *fit),
            NodeKind::Model3d { poster, .. } => self.emit_image(ln, poster, ImageFit::Stretch),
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
    fn picture_mask_path(ln: &LayoutNode) -> Option<String> {
        let r = ln.picture_frame();
        ln.picture_mask().map(|mask| {
            let mut path = String::new();
            let to_svg = |(x, y): (f64, f64)| {
                (
                    r.x + r.width * (x / mask.width as f64) as f32,
                    r.y + r.height * (y / mask.height as f64) as f32,
                )
            };
            let mut current = (0.0, 0.0);
            let mut subpath_start = (0.0, 0.0);
            for source in &mask.paths {
                for command in &source.commands {
                    match command {
                        PictureMaskCommand::MoveTo((source_x, source_y)) => {
                            current = (*source_x as f64, *source_y as f64);
                            subpath_start = current;
                            let (x, y) = to_svg(current);
                            path.push_str(&format!("M {x} {y} "));
                        }
                        PictureMaskCommand::LineTo((source_x, source_y)) => {
                            current = (*source_x as f64, *source_y as f64);
                            let (x, y) = to_svg(current);
                            path.push_str(&format!("L {x} {y} "));
                        }
                        PictureMaskCommand::QuadraticTo { control, to } => {
                            let (cx, cy) = to_svg((control.0 as f64, control.1 as f64));
                            current = (to.0 as f64, to.1 as f64);
                            let (x, y) = to_svg(current);
                            path.push_str(&format!("Q {cx} {cy} {x} {y} "));
                        }
                        PictureMaskCommand::CubicTo {
                            control_1,
                            control_2,
                            to,
                        } => {
                            let (x1, y1) = to_svg((control_1.0 as f64, control_1.1 as f64));
                            let (x2, y2) = to_svg((control_2.0 as f64, control_2.1 as f64));
                            current = (to.0 as f64, to.1 as f64);
                            let (x, y) = to_svg(current);
                            path.push_str(&format!("C {x1} {y1} {x2} {y2} {x} {y} "));
                        }
                        PictureMaskCommand::ArcTo {
                            width_radius,
                            height_radius,
                            start_angle,
                            sweep_angle,
                        } => {
                            let (center, endpoint) = presentlib_ir::picture_mask::arc_geometry(
                                current,
                                *width_radius,
                                *height_radius,
                                *start_angle,
                                *sweep_angle,
                            );
                            let sweep_radians = (*sweep_angle as f64 / 60_000.0).to_radians();
                            let start_radians = (*start_angle as f64 / 60_000.0).to_radians();
                            let segment_count = (sweep_radians.abs() / std::f64::consts::PI)
                                .ceil()
                                .max(1.0) as usize;
                            let rx = r.width * (*width_radius as f32 / mask.width as f32);
                            let ry = r.height * (*height_radius as f32 / mask.height as f32);
                            let sweep_flag = i32::from(*sweep_angle >= 0);
                            for segment in 1..=segment_count {
                                let angle = start_radians
                                    + sweep_radians * segment as f64 / segment_count as f64;
                                let point = if segment == segment_count {
                                    endpoint
                                } else {
                                    (
                                        center.0 + *width_radius as f64 * angle.cos(),
                                        center.1 + *height_radius as f64 * angle.sin(),
                                    )
                                };
                                let (x, y) = to_svg(point);
                                path.push_str(&format!("A {rx} {ry} 0 0 {sweep_flag} {x} {y} "));
                            }
                            current = endpoint;
                        }
                        PictureMaskCommand::Close => {
                            path.push_str("Z ");
                            current = subpath_start;
                        }
                    }
                }
            }
            path
        })
    }

    fn emit_image(&mut self, ln: &LayoutNode, src: &str, fit: ImageFit) {
        let Some(href) = self.opts.asset_source().image_data_url(src) else {
            return;
        };
        let r = ln.picture_frame();
        if r.width <= 0.0 || r.height <= 0.0 {
            return;
        }
        let rx = if ln.style.border_radius > 0.0 {
            ln.style.border_radius.min(r.width.min(r.height) * 0.5)
        } else {
            0.0
        };
        let mask_path = Self::picture_mask_path(ln);
        let crop = ln.image_src_rect;
        let fit = if crop.is_some() || mask_path.is_some() || ln.image_content_rect.is_some() {
            ImageFit::Stretch
        } else {
            fit
        };
        let corner = mask_path.or_else(|| corner_path(ln, r));
        let clip_id = (crop.is_some() || rx > 0.0 || corner.is_some()).then(|| {
            if ln.picture_mask().is_some() {
                self.add_clip_path_with_rule("img-clip", r, rx, corner.as_deref(), true)
            } else {
                self.add_clip_path("img-clip", r, rx, corner.as_deref())
            }
        });
        let picture_shadow = ln.style.picture_drop_shadow.is_some();
        let element = ImageElement {
            rect: crop.map_or(r, |crop| uncropped_image_rect(r, crop)),
            href: &href,
            preserve_aspect_ratio: preserve_aspect_ratio(fit),
            clip_id: if picture_shadow {
                None
            } else {
                clip_id.as_deref()
            },
        };
        let markup = element.markup();
        if picture_shadow {
            let filter = self.picture_drop_shadow_filter(ln);
            self.out.push_str(&format!("  <g{filter}>\n"));
            if let Some(clip) = clip_id.as_deref() {
                self.out
                    .push_str(&format!("    <g clip-path=\"url(#{clip})\">\n"));
            }
            self.out.push_str(&markup);
            if clip_id.is_some() {
                self.out.push_str("    </g>\n");
            }
            self.out.push_str("  </g>\n");
        } else {
            self.out.push_str(&markup);
        }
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
