//! Intrinsic image dimension probing and cover-crop resolution.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use presentlib_ir::ImageFit;

/// Cache of probed image dimensions keyed by resolved path.
pub(crate) type ImageDimsCache = HashMap<PathBuf, Option<(u32, u32)>>;

/// Minimum fraction of an image that may remain visible after cropping.
const MIN_VISIBLE_FRACTION: f32 = 0.05;
/// Aspect-ratio slack before a cover crop is applied.
const COVER_ASPECT_TOLERANCE: f32 = 1.01;
/// Crop fractions below this are treated as "no crop".
const CROP_EPSILON: f32 = 0.001;

pub(crate) fn probe_image_dims(
    src: &str,
    base_dir: Option<&Path>,
    cache: &mut ImageDimsCache,
) -> Option<(u32, u32)> {
    if src.is_empty() {
        return None;
    }
    let path = match base_dir {
        Some(dir) => dir.join(src),
        None => Path::new(src).to_path_buf(),
    };
    if let Some(cached) = cache.get(&path) {
        return *cached;
    }
    let dims = image_dimensions(&path);
    cache.insert(path, dims);
    dims
}

/// Read the intrinsic dimensions of a local image without decoding its pixels.
#[cfg(not(target_arch = "wasm32"))]
pub fn image_dimensions(path: &Path) -> Option<(u32, u32)> {
    image::image_dimensions(path)
        .ok()
        .or_else(|| read_gif_dimensions(path))
        .or_else(|| read_svg_dimensions(path))
}

#[cfg(target_arch = "wasm32")]
pub fn image_dimensions(_: &Path) -> Option<(u32, u32)> {
    None
}

#[cfg(not(target_arch = "wasm32"))]
fn read_gif_dimensions(path: &Path) -> Option<(u32, u32)> {
    use std::io::Read;
    let mut f = std::fs::File::open(path).ok()?;
    let mut hdr = [0u8; 10];
    f.read_exact(&mut hdr).ok()?;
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
fn read_svg_dimensions(path: &Path) -> Option<(u32, u32)> {
    if !path
        .extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| e.eq_ignore_ascii_case("svg"))
    {
        return None;
    }
    let text = std::fs::read_to_string(path).ok()?;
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
    base_dir: Option<&Path>,
    cache: &mut ImageDimsCache,
) -> Option<[f32; 4]> {
    let mut sr = crop.unwrap_or([0.0, 0.0, 0.0, 0.0]);
    if fit == ImageFit::Cover
        && width > 0.5
        && height > 0.5
        && let Some((iw, ih)) = probe_image_dims(src, base_dir, cache)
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
