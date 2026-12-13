//! Intrinsic image dimension probing and cover-crop resolution.

use std::collections::HashMap;
use std::path::Path;

use presentlib_ir::{AssetSource, ImageFit, is_external_reference};

/// What probing one `src` found.
#[derive(Debug, Clone, Default)]
pub(crate) struct ImageProbe {
    /// Intrinsic pixel size, when the file was readable and recognised.
    pub dims: Option<(u32, u32)>,
    /// Why the file could not be read (missing, outside the project, ...).
    pub error: Option<String>,
}

/// Cache of probed images keyed by the `src` string used in the document.
pub(crate) type ImageDimsCache = HashMap<String, ImageProbe>;

/// Minimum fraction of an image that may remain visible after cropping.
const MIN_VISIBLE_FRACTION: f32 = 0.05;
/// Aspect-ratio slack before a cover crop is applied.
const COVER_ASPECT_TOLERANCE: f32 = 1.01;
/// Crop fractions below this are treated as "no crop".
const CROP_EPSILON: f32 = 0.001;
/// Bytes at the start of a GIF that hold the signature and logical screen size.
const GIF_HEADER_LEN: usize = 10;

/// Probe `src` once per layout pass. Inline `data:` URIs and URLs are not read from the project.
pub(crate) fn probe_image<'c>(
    src: &str,
    assets: AssetSource<'_>,
    cache: &'c mut ImageDimsCache,
) -> &'c ImageProbe {
    cache
        .entry(src.to_string())
        .or_insert_with(|| probe_uncached(src, assets))
}

pub(crate) fn probe_image_dims(
    src: &str,
    assets: AssetSource<'_>,
    cache: &mut ImageDimsCache,
) -> Option<(u32, u32)> {
    probe_image(src, assets, cache).dims
}

fn probe_uncached(src: &str, assets: AssetSource<'_>) -> ImageProbe {
    if src.is_empty() || is_external_reference(src) {
        return ImageProbe::default();
    }
    match assets {
        #[cfg(not(target_arch = "wasm32"))]
        AssetSource::Dir(dir) => {
            let path = dir.map_or_else(|| Path::new(src).to_path_buf(), |dir| dir.join(src));
            let dims = image_dimensions(&path);
            let error = dims
                .is_none()
                .then(|| std::fs::metadata(&path).err())
                .flatten()
                .map(|err| err.to_string());
            ImageProbe { dims, error }
        }
        _ => match assets.try_read(src) {
            Ok(bytes) => ImageProbe {
                dims: image_dimensions_from_bytes(&bytes, src),
                error: None,
            },
            Err(error) => ImageProbe {
                dims: None,
                error: Some(error),
            },
        },
    }
}

/// Read the intrinsic dimensions of a local image without decoding its pixels.
#[cfg(not(target_arch = "wasm32"))]
pub fn image_dimensions(path: &Path) -> Option<(u32, u32)> {
    image::image_dimensions(path)
        .ok()
        .or_else(|| read_gif_dimensions(path))
        .or_else(|| read_svg_dimensions(path))
}

/// Read the intrinsic dimensions of a local image without decoding its pixels.
///
/// Reads the whole file because `wasm32-unknown-unknown` has no filesystem: this is `None` there
/// unless a host provides one. Use [`image_dimensions_from_bytes`] with bytes from an
/// [`presentlib_ir::AssetProvider`].
#[cfg(target_arch = "wasm32")]
pub fn image_dimensions(path: &Path) -> Option<(u32, u32)> {
    let bytes = std::fs::read(path).ok()?;
    image_dimensions_from_bytes(&bytes, &path.to_string_lossy())
}

/// Intrinsic pixel size of an in-memory image (PNG, JPEG, WebP, GIF, or SVG with a `viewBox`),
/// without decoding pixels. `name` is the file name or path, used only to recognise `.svg`.
///
/// Works on every target, including `wasm32-unknown-unknown`.
pub fn image_dimensions_from_bytes(bytes: &[u8], name: &str) -> Option<(u32, u32)> {
    image::ImageReader::new(std::io::Cursor::new(bytes))
        .with_guessed_format()
        .ok()
        .and_then(|reader| reader.into_dimensions().ok())
        .or_else(|| gif_dimensions(bytes))
        .or_else(|| {
            name.to_ascii_lowercase()
                .ends_with(".svg")
                .then(|| std::str::from_utf8(bytes).ok())
                .flatten()
                .and_then(svg_view_box_dimensions)
        })
}

fn gif_dimensions(hdr: &[u8]) -> Option<(u32, u32)> {
    let hdr = hdr.get(..GIF_HEADER_LEN)?;
    if &hdr[..6] == b"GIF87a" || &hdr[..6] == b"GIF89a" {
        let w = u16::from_le_bytes([hdr[6], hdr[7]]) as u32;
        let h = u16::from_le_bytes([hdr[8], hdr[9]]) as u32;
        if w > 0 && h > 0 {
            return Some((w, h));
        }
    }
    None
}

#[cfg(not(target_arch = "wasm32"))]
fn read_gif_dimensions(path: &Path) -> Option<(u32, u32)> {
    use std::io::Read;
    let mut f = std::fs::File::open(path).ok()?;
    let mut hdr = [0u8; GIF_HEADER_LEN];
    f.read_exact(&mut hdr).ok()?;
    gif_dimensions(&hdr)
}

#[cfg(not(target_arch = "wasm32"))]
fn read_svg_dimensions(path: &Path) -> Option<(u32, u32)> {
    if !path
        .extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| e.eq_ignore_ascii_case("svg"))
    {
        return None;
    }
    svg_view_box_dimensions(&std::fs::read_to_string(path).ok()?)
}

fn svg_view_box_dimensions(text: &str) -> Option<(u32, u32)> {
    let lower = text.to_ascii_lowercase();
    let vb_idx = lower.find("viewbox=")?;
    let rest = &text[vb_idx + 8..].trim_start();
    let quote = rest.chars().next()?;
    let inner = rest.get(1..)?.split(quote).next()?;
    let nums: Vec<f32> = inner
        .split(|c: char| c.is_ascii_whitespace() || c == ',')
        .filter(|s| !s.is_empty())
        .filter_map(|s| s.parse::<f32>().ok())
        .collect();
    if nums.len() == 4 && nums[2] > 0.0 && nums[3] > 0.0 {
        Some((
            nums[2].round().max(1.0) as u32,
            nums[3].round().max(1.0) as u32,
        ))
    } else {
        None
    }
}

/// Pixel size of an `iw`x`ih` image after applying `[top, right, bottom, left]` crop fractions.
pub(crate) fn cropped_pixel_size(iw: u32, ih: u32, crop: [f32; 4]) -> (f32, f32) {
    let cw = (iw as f32 * (1.0 - crop[1] - crop[3]).max(MIN_VISIBLE_FRACTION)).max(1.0);
    let ch = (ih as f32 * (1.0 - crop[0] - crop[2]).max(MIN_VISIBLE_FRACTION)).max(1.0);
    (cw, ch)
}

/// Resolve the `[top, right, bottom, left]` source crop for an image laid out in a
/// `width`x`height` box, centre-cropping further when `fit` is [`ImageFit::Cover`].
pub(crate) fn resolve_image_src_rect(
    src: &str,
    fit: ImageFit,
    crop: Option<[f32; 4]>,
    (width, height): (f32, f32),
    assets: AssetSource<'_>,
    cache: &mut ImageDimsCache,
) -> Option<[f32; 4]> {
    let mut sr = crop.unwrap_or([0.0, 0.0, 0.0, 0.0]);
    if fit == ImageFit::Cover
        && width > 0.5
        && height > 0.5
        && let Some((iw, ih)) = probe_image_dims(src, assets, cache)
        && iw > 0
        && ih > 0
    {
        let (eff_w, eff_h) = cropped_pixel_size(iw, ih, sr);
        let img_ar = eff_w / eff_h;
        let box_ar = width / height;
        if img_ar > box_ar * COVER_ASPECT_TOLERANCE {
            let keep = box_ar / img_ar;
            let extra = ((1.0 - keep) * 0.5) * (1.0 - sr[1] - sr[3]);
            sr[3] += extra;
            sr[1] += extra;
        } else if box_ar > img_ar * COVER_ASPECT_TOLERANCE {
            let keep = img_ar / box_ar;
            let extra = ((1.0 - keep) * 0.5) * (1.0 - sr[0] - sr[2]);
            sr[0] += extra;
            sr[2] += extra;
        }
    }
    sr.iter().any(|&v| v > CROP_EPSILON).then_some(sr)
}

#[cfg(test)]
mod tests {
    use super::*;
    use presentlib_ir::MemoryAssets;

    /// A real, fully valid PNG of the given size.
    fn png_header(w: u32, h: u32) -> Vec<u8> {
        let mut bytes = Vec::new();
        image::RgbImage::new(w, h)
            .write_to(
                &mut std::io::Cursor::new(&mut bytes),
                image::ImageFormat::Png,
            )
            .unwrap();
        bytes
    }

    #[test]
    fn dimensions_from_bytes_cover_png_gif_and_svg() {
        assert_eq!(
            image_dimensions_from_bytes(&png_header(30, 20), "a.png"),
            Some((30, 20))
        );
        let mut gif = b"GIF89a".to_vec();
        gif.extend_from_slice(&[7, 0, 5, 0, 0, 0, 0]);
        assert_eq!(image_dimensions_from_bytes(&gif, "a.gif"), Some((7, 5)));
        let svg = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 120 80"></svg>"#;
        assert_eq!(
            image_dimensions_from_bytes(svg, "logo.SVG"),
            Some((120, 80))
        );
        assert_eq!(image_dimensions_from_bytes(svg, "logo.txt"), None);
        assert_eq!(image_dimensions_from_bytes(b"nope", "a.png"), None);
    }

    #[test]
    fn provider_probe_reports_dimensions_and_missing_files() {
        let mut assets = MemoryAssets::new();
        assets.insert("img/a.png", png_header(64, 32)).unwrap();
        let source = AssetSource::Provider(&assets);
        let mut cache = ImageDimsCache::new();
        assert_eq!(
            probe_image_dims("img/a.png", source, &mut cache),
            Some((64, 32))
        );
        let missing = probe_image("img/missing.png", source, &mut cache).clone();
        assert_eq!(missing.dims, None);
        assert!(missing.error.unwrap().contains("missing.png"));
        let inline = probe_image("data:image/png;base64,AA", source, &mut cache);
        assert!(inline.dims.is_none() && inline.error.is_none());
    }
}
