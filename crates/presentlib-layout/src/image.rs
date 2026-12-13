//! Intrinsic image dimension probing and cover-crop resolution.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use presentlib_ir::{ImageFit, Length};
use presentlib_style::ObjectFit;

use crate::Rect;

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

/// Resolve the intersection of a CSS-positioned image and its content box, with source crop.
pub(crate) fn fit_css_object(
    bounds: Rect,
    (pixels_w, pixels_h): (u32, u32),
    original_crop: Option<[f32; 4]>,
    fit: ObjectFit,
    position: [Length; 2],
    clip: Rect,
) -> (Rect, Option<[f32; 4]>) {
    let original = original_crop.unwrap_or([0.0; 4]);
    let (w, h) = cropped_pixel_size(pixels_w, pixels_h, original);
    let (natural_w, natural_h) = (w * 0.75, h * 0.75);
    let (scale_x, scale_y) = (bounds.width / natural_w, bounds.height / natural_h);
    let contain = scale_x.min(scale_y);
    let scale = match fit {
        ObjectFit::Fill => None,
        ObjectFit::Contain => Some(contain),
        ObjectFit::Cover => Some(scale_x.max(scale_y)),
        ObjectFit::None => Some(1.0),
        ObjectFit::ScaleDown => Some(contain.min(1.0)),
    };
    let (width, height) = scale.map_or((bounds.width, bounds.height), |scale| {
        (natural_w * scale, natural_h * scale)
    });
    if width <= 0.0 || height <= 0.0 {
        return (
            Rect {
                width: 0.0,
                height: 0.0,
                ..bounds
            },
            None,
        );
    }
    let x = bounds.x
        + position[0]
            .resolve_pt(Some(bounds.width - width))
            .unwrap_or_default();
    let y = bounds.y
        + position[1]
            .resolve_pt(Some(bounds.height - height))
            .unwrap_or_default();
    let left = x.max(bounds.x).max(clip.x);
    let top = y.max(bounds.y).max(clip.y);
    let right = (x + width)
        .min(bounds.x + bounds.width)
        .min(clip.x + clip.width);
    let bottom = (y + height)
        .min(bounds.y + bounds.height)
        .min(clip.y + clip.height);
    if right <= left || bottom <= top {
        return (
            Rect {
                x: left,
                y: top,
                width: 0.0,
                height: 0.0,
            },
            None,
        );
    }

    let [t, r, b, l] = original;
    let source_width = 1.0 - l - r;
    let source_height = 1.0 - t - b;
    let crop = [
        t + source_height * (top - y) / height,
        r + source_width * (x + width - right) / width,
        b + source_height * (y + height - bottom) / height,
        l + source_width * (left - x) / width,
    ];
    let visible = Rect {
        x: left,
        y: top,
        width: right - left,
        height: bottom - top,
    };
    (visible, crop.iter().any(|&v| v > 0.00001).then_some(crop))
}
