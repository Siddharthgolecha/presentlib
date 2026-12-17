use cosmic_text::FontSystem;
use presentlib_ir::{SlideSection, ZoomKind};
use presentlib_layout::{LayoutDeck, LayoutNode, zoom_tiles};
use resvg::{tiny_skia, usvg};

use crate::escape::{base64_encode, svg_escape};
use crate::renderer::SvgRenderer;
use crate::{SvgOptions, render_slides};

pub(crate) struct ZoomPreviews<'a> {
    pub names: Vec<Option<&'a str>>,
    pub sections: &'a [SlideSection],
    pub images: Vec<String>,
}

pub(crate) fn previews<'a>(
    deck: &'a LayoutDeck,
    fonts: &mut FontSystem,
    opts: &SvgOptions,
    byte_limit: usize,
) -> Result<ZoomPreviews<'a>, &'static str> {
    let images = rasterize_bounded(deck, fonts, opts, byte_limit)?
        .into_iter()
        .map(|bytes| base64_encode(&bytes))
        .collect();
    Ok(ZoomPreviews {
        names: deck
            .slides
            .iter()
            .map(|slide| slide.name.as_deref())
            .collect(),
        sections: &deck.sections,
        images,
    })
}

/// Render bounded static thumbnails. A Zoom shown in a thumbnail uses its label,
/// so slides can link back to each other without recursive rasterization.
pub(crate) fn rasterize(
    deck: &LayoutDeck,
    fonts: &mut FontSystem,
    opts: &SvgOptions,
) -> Vec<Vec<u8>> {
    rasterize_bounded(deck, fonts, opts, usize::MAX).expect("unbounded Zoom thumbnail render")
}

pub(crate) fn rasterize_bounded(
    deck: &LayoutDeck,
    fonts: &mut FontSystem,
    opts: &SvgOptions,
    mut byte_limit: usize,
) -> Result<Vec<Vec<u8>>, &'static str> {
    let clean = SvgOptions {
        show_boxes: false,
        ..opts.clone()
    };
    let slides = render_slides(deck, fonts, &clean, None, byte_limit)?;
    let mut options = usvg::Options {
        resources_dir: opts.base_dir.clone(),
        ..Default::default()
    };
    options.image_href_resolver = bounded_image_resolver();
    for font in &deck.loaded_fonts {
        options.fontdb_mut().load_font_data(font.bytes.clone());
    }
    #[cfg(not(target_arch = "wasm32"))]
    if presentlib_ir::security::allows_filesystem_assets() {
        options.fontdb_mut().load_system_fonts();
    }
    if opts.font_resolver.is_some() {
        share_fonts(fonts, options.fontdb_mut());
    }
    slides
        .iter()
        .map(|svg| {
            let png = make_thumbnail(svg, &options);
            byte_limit = byte_limit
                .checked_sub(png.len())
                .ok_or(crate::SVG_BYTE_LIMIT)?;
            Ok(png)
        })
        .collect()
}

pub(crate) fn bounded_image_resolver() -> usvg::ImageHrefResolver<'static> {
    let default_data = usvg::ImageHrefResolver::default_data_resolver();
    usvg::ImageHrefResolver {
        resolve_string: Box::new(|_, _| None),
        resolve_data: Box::new(move |mime, data, opts| {
            const MAX_EMBEDDED_RASTER_PIXELS: u64 = 16_777_216;
            if let Some((w, h)) = presentlib_layout::image_dimensions_from_bytes(&data, "")
                && u64::from(w).saturating_mul(u64::from(h)) > MAX_EMBEDDED_RASTER_PIXELS
            {
                return None;
            }
            default_data(mime, data, opts)
        }),
    }
}

/// Copy every face of the layout `FontSystem` into the rasterizer's database, so thumbnails use
/// the same bundled and user fonts as layout, and make the generic families resolve to them.
pub(crate) fn share_fonts(fonts: &FontSystem, target: &mut usvg::fontdb::Database) {
    use cosmic_text::fontdb::Family;
    let source = fonts.db();
    for face in source.faces().filter(|face| face.index == 0) {
        source.with_face_data(face.id, |data, _| target.load_font_data(data.to_vec()));
    }
    target.set_sans_serif_family(source.family_name(&Family::SansSerif));
    target.set_serif_family(source.family_name(&Family::Serif));
    target.set_monospace_family(source.family_name(&Family::Monospace));
}

/// Maximum thumbnail dimension (width or height) in points when rasterizing previews.
const THUMBNAIL_MAX_DIM_PT: f32 = 480.0;
const FALLBACK_CORNER_RADIUS: f32 = 6.0;
const FALLBACK_TEXT_OFFSET_X: f32 = 8.0;
const FALLBACK_TEXT_OFFSET_Y: f32 = 18.0;
const FALLBACK_FONT_SIZE: f32 = 12.0;

fn make_thumbnail(svg: &str, options: &usvg::Options<'_>) -> Vec<u8> {
    let Ok(tree) = usvg::Tree::from_str(svg, options) else {
        return Vec::new();
    };
    let size = tree.size();
    let scale = THUMBNAIL_MAX_DIM_PT / size.width().max(size.height());
    let w = (size.width() * scale).ceil().max(1.0) as u32;
    let h = (size.height() * scale).ceil().max(1.0) as u32;
    let Some(mut pixmap) = tiny_skia::Pixmap::new(w, h) else {
        return Vec::new();
    };
    pixmap.fill(tiny_skia::Color::WHITE);
    resvg::render(
        &tree,
        tiny_skia::Transform::from_scale(scale, scale),
        &mut pixmap.as_mut(),
    );
    pixmap.encode_png().unwrap_or_default()
}

impl SvgRenderer<'_> {
    pub(crate) fn emit_zoom(
        &mut self,
        node: &LayoutNode,
        kind: ZoomKind,
        targets: &[String],
        opacity: &str,
    ) {
        self.out.push_str(&format!("<g{opacity}>"));
        for (target, tile) in targets.iter().zip(zoom_tiles(node.rect, targets.len())) {
            if !self.within_byte_limit() {
                break;
            }
            self.emit_zoom_tile(kind, target, tile);
        }
        self.out.push_str("</g>");
    }

    fn emit_zoom_tile(&mut self, kind: ZoomKind, target: &str, tile: presentlib_layout::Rect) {
        let x = tile.x;
        let y = tile.y;
        let w = tile.width;
        let h = tile.height;
        let label = target.trim_start_matches("section:");
        if let Some((slide, thumbnail)) = self.zoom.and_then(|zoom| zoom_target(zoom, kind, target))
            && !thumbnail.is_empty()
        {
            let title = svg_escape(label);
            self.out.push_str(&format!(
                r##"<a href="#slide-{slide}"><title>{title}</title><image x="{x:.2}" y="{y:.2}" width="{w:.2}" height="{h:.2}" href="data:image/png;base64,{thumbnail}" preserveAspectRatio="xMidYMid meet"/></a>"##
            ));
        } else {
            let label = svg_escape(label);
            self.out.push_str(&format!(
                r##"<rect x="{x:.2}" y="{y:.2}" width="{w:.2}" height="{h:.2}" rx="{FALLBACK_CORNER_RADIUS}" fill="#eef3fa" stroke="#4778b8"/><text x="{:.2}" y="{:.2}" font-size="{FALLBACK_FONT_SIZE}" fill="#17365d">{label}</text>"##,
                x + FALLBACK_TEXT_OFFSET_X,
                y + FALLBACK_TEXT_OFFSET_Y
            ));
        }
    }
}

fn zoom_target<'a>(
    previews: &'a ZoomPreviews<'_>,
    kind: ZoomKind,
    target: &str,
) -> Option<(usize, &'a str)> {
    let target = target.trim().trim_start_matches('#').to_ascii_lowercase();
    let index = if kind == ZoomKind::Slide {
        previews.names.iter().enumerate().position(|(i, name)| {
            let num = i + 1;
            let name = name.unwrap_or_default().trim().to_ascii_lowercase();
            target == name
                || target == name.replace(' ', "-")
                || target == num.to_string()
                || target == format!("slide-{num}")
                || target == format!("slide{num}")
        })?
    } else {
        let name = target.strip_prefix("section:").unwrap_or(&target).trim();
        previews
            .sections
            .iter()
            .find(|section| section.name.trim().eq_ignore_ascii_case(name))?
            .start_slide
    };
    previews
        .images
        .get(index)
        .map(|bytes| (index + 1, bytes.as_str()))
}
