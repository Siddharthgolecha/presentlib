use std::io::Cursor;
use std::sync::{Arc, OnceLock};

use presentlib_layout::diagram::DiagramOutput;
use resvg::{tiny_skia, usvg};
use roxmltree::Document;

const SVG_NS: &str = "http://www.w3.org/2000/svg";
const XLINK_NS: &str = "http://www.w3.org/1999/xlink";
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
    let document = Document::parse(&svg).map_err(|err| format!("invalid SVG: {err}"))?;
    let root = document.root_element();
    if root.tag_name().name() != "svg" || root.tag_name().namespace() != Some(SVG_NS) {
        return Err("expected a document rooted at SVG".into());
    }
    if document.descendants().any(|node| node.is_pi()) {
        return Err("SVG processing instructions are unsupported".into());
    }
    for node in root.descendants().filter(roxmltree::Node::is_element) {
        validate_element(node)?;
    }
    let size =
        viewport_size(root).ok_or("SVG needs a finite positive viewBox or width and height")?;
    normalize_svg(
        &svg[root.range()],
        size,
        root.descendants().any(|node| node.has_tag_name("text")),
    )
}

/// Reject elements, attributes and CSS that cannot be rendered statically and self-contained.
fn validate_element(node: roxmltree::Node<'_, '_>) -> Result<(), String> {
    let tag = node.tag_name();
    if tag.namespace() != Some(SVG_NS) || is_dynamic_element(tag.name()) {
        return Err(format!(
            "SVG element {} does not have a portable static rendering",
            tag.name()
        ));
    }
    if tag.name() == "style" {
        for text in node.children().filter_map(|child| child.text()) {
            validate_css(text)?;
        }
    }
    for attr in node.attributes() {
        validate_attribute(tag.name(), &attr)?;
    }
    Ok(())
}

fn is_dynamic_element(name: &str) -> bool {
    matches!(
        name,
        "foreignObject"
            | "script"
            | "animate"
            | "animateColor"
            | "animateMotion"
            | "animateTransform"
            | "set"
            | "discard"
            | "handler"
    )
}

fn validate_attribute(tag_name: &str, attr: &roxmltree::Attribute<'_, '_>) -> Result<(), String> {
    let name = attr.name().to_ascii_lowercase();
    let value = attr.value();
    if name.starts_with("on") || name == "base" {
        return Err(format!("SVG attribute {name} is unsupported"));
    }
    if name == "href" && !is_local_reference(tag_name, attr) {
        return Err("SVG contains an external or unsupported reference".into());
    }
    if attr.namespace().is_none() && (name == "style" || value.to_ascii_lowercase().contains("url"))
    {
        validate_css(value)?;
    }
    Ok(())
}

/// An `href` is allowed when it points inside the document or embeds a raster image.
fn is_local_reference(tag_name: &str, attr: &roxmltree::Attribute<'_, '_>) -> bool {
    let value = attr.value();
    let embedded = matches!(tag_name, "image" | "feImage")
        && [
            "data:image/png;base64,",
            "data:image/jpeg;base64,",
            "data:image/webp;base64,",
        ]
        .iter()
        .any(|prefix| value.starts_with(prefix));
    matches!(attr.namespace(), None | Some(XLINK_NS)) && (value.trim().starts_with('#') || embedded)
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

fn validate_css(css: &str) -> Result<(), String> {
    let lower = css.to_ascii_lowercase();
    if lower.contains("@import")
        || lower.contains('\\')
        || ["image-set(", "src(", "image(", "expression("]
            .iter()
            .any(|p| lower.contains(p))
    {
        return Err("SVG uses CSS that can reference resources outside the asset".into());
    }
    let mut rest = lower.as_str();
    while let Some((_, after)) = rest.split_once("url") {
        rest = after;
        let Some(argument) = after.trim_start().strip_prefix('(') else {
            continue;
        };
        let (reference, tail) = argument
            .split_once(')')
            .ok_or("unterminated SVG CSS reference")?;
        let reference = reference.trim().trim_matches(['\'', '"']);
        if !reference.starts_with('#') && !reference.starts_with("data:font/woff2;base64,") {
            return Err("SVG CSS contains an external or unsupported reference".into());
        }
        rest = tail;
    }
    Ok(())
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
