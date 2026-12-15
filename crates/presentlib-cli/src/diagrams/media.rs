use std::io::Cursor;
use std::sync::{Arc, OnceLock};

use presentlib_layout::diagram::DiagramOutput;
use resvg::{tiny_skia, usvg};

const SVG_NS: &str = "http://www.w3.org/2000/svg";
static FONTS: OnceLock<Arc<usvg::fontdb::Database>> = OnceLock::new();
/// The PNG fallback is scaled so its longer side is about this many pixels, up to `MAX_FALLBACK_SCALE`.
const FALLBACK_TARGET_PX: f32 = 1600.0;
const MAX_FALLBACK_SCALE: f32 = 4.0;
/// Limits applied when decoding renderer-supplied PNGs.
const MAX_PNG_SIDE_PX: u32 = 8192;
const MAX_PNG_ALLOC_BYTES: u64 = 256 * 1024 * 1024;

/// Resolve viewport dimensions and check the complete asset before handing it to both emitters.
/// Rejected assets can be rendered as PNG by the provider when the user allows raster output.
pub(super) fn svg_image(svg: String) -> Result<DiagramOutput, String> {
    let document = presentlib_ir::security::parse_safe_svg(&svg)?;
    let root = document.root_element();
    if root.tag_name().namespace() != Some(SVG_NS) {
        return Err("expected a document rooted at SVG".into());
    }
    let size =
        viewport_size(root).ok_or("SVG needs a finite positive viewBox or width and height")?;
    normalize_svg(
        &svg[root.range()],
        size,
        root.descendants().any(|node| node.has_tag_name("text")),
    )
}

/// Size from `viewBox`, falling back to `width`/`height`.
fn viewport_size(root: roxmltree::Node<'_, '_>) -> Option<(f32, f32)> {
    root.attribute("viewBox")
        .and_then(view_box_size)
        .or_else(|| {
            let width = svg_length(root.attribute("width")?)?;
            let height = svg_length(root.attribute("height")?)?;
            valid_size(width, height).then_some((width, height))
        })
}

fn view_box_size(view_box: &str) -> Option<(f32, f32)> {
    let nums: Vec<f32> = view_box
        .split(|c: char| c.is_ascii_whitespace() || c == ',')
        .filter(|s| !s.is_empty())
        .map(str::parse)
        .collect::<Result<_, _>>()
        .ok()?;
    let [x, y, w, h] = *nums.as_slice() else {
        return None;
    };
    (x.is_finite() && y.is_finite() && valid_size(w, h)).then_some((w, h))
}

fn normalize_svg(svg: &str, size: (f32, f32), has_text: bool) -> Result<DiagramOutput, String> {
    // Resolve CSS, transforms and fonts into vector geometry for viewers that only
    // implement part of SVG. Capture the same tree as PNG for older Office versions.
    let options = parse_options(size, has_text)?;
    let tree = usvg::Tree::from_str(svg, &options)
        .map_err(|err| format!("could not normalize SVG: {err}"))?;
    let (width, height) = (tree.size().width(), tree.size().height());
    let png = rasterize_fallback(&tree)?;
    Ok(DiagramOutput::Image {
        width,
        height,
        svg: Some(tree.to_string(&usvg::WriteOptions::default())),
        png,
    })
}

fn parse_options(size: (f32, f32), has_text: bool) -> Result<usvg::Options<'static>, String> {
    let mut options = usvg::Options {
        default_size: usvg::Size::from_wh(size.0, size.1).ok_or("invalid SVG viewport")?,
        ..usvg::Options::default()
    };
    options.image_href_resolver.resolve_string = Box::new(|_, _| None);
    let default_data = usvg::ImageHrefResolver::default_data_resolver();
    options.image_href_resolver.resolve_data = Box::new(move |mime, data, opts| {
        if !crate::commands::build::output::allowed_usvg_image_data(mime, &data) {
            return None;
        }
        default_data(mime, data, opts)
    });
    if has_text {
        options.fontdb = FONTS
            .get_or_init(|| {
                let mut fonts = usvg::fontdb::Database::new();
                fonts.load_system_fonts();
                Arc::new(fonts)
            })
            .clone();
        if options.fontdb.faces().next().is_none() {
            return Err("vector text rendering requires local fonts".into());
        }
    }
    Ok(options)
}

fn rasterize_fallback(tree: &usvg::Tree) -> Result<Vec<u8>, String> {
    let (width, height) = (tree.size().width(), tree.size().height());
    let scale = (FALLBACK_TARGET_PX / width.max(height)).min(MAX_FALLBACK_SCALE);
    let mut bitmap = tiny_skia::Pixmap::new(
        (width * scale).ceil() as u32,
        (height * scale).ceil() as u32,
    )
    .ok_or("could not allocate SVG fallback bitmap")?;
    resvg::render(
        tree,
        tiny_skia::Transform::from_scale(scale, scale),
        &mut bitmap.as_mut(),
    );
    bitmap
        .encode_png()
        .map_err(|err| format!("could not encode SVG fallback: {err}"))
}

fn svg_length(value: &str) -> Option<f32> {
    let value = value.trim();
    value.strip_suffix("px").unwrap_or(value).parse().ok()
}

fn valid_size(width: f32, height: f32) -> bool {
    width.is_finite() && height.is_finite() && width > 0.0 && height > 0.0
}

pub(super) fn png_image(bytes: &[u8]) -> Result<DiagramOutput, String> {
    let mut reader = image::ImageReader::with_format(Cursor::new(bytes), image::ImageFormat::Png);
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(MAX_PNG_SIDE_PX);
    limits.max_image_height = Some(MAX_PNG_SIDE_PX);
    limits.max_alloc = Some(MAX_PNG_ALLOC_BYTES);
    reader.limits(limits);
    let image = reader
        .decode()
        .map_err(|err| format!("invalid PNG: {err}"))?;
    let (width, height) = (image.width(), image.height());
    Ok(DiagramOutput::Image {
        width: width as f32,
        height: height as f32,
        svg: None,
        png: bytes.to_vec(),
    })
}
