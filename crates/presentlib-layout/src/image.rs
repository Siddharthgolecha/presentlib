//! Intrinsic image dimension probing and cover-crop resolution.

use std::collections::HashMap;
use std::path::Path;

use presentlib_ir::{AssetSource, ImageFit, Length, Node, NodeKind, is_external_reference};

use crate::Rect;
use presentlib_style::ObjectFit;

/// Resolve the rectangle occupied by one CSS background image inside its positioning box.
/// Percentages align the same point of the image and box; lengths offset the image from the
/// box's left or top edge. The caller clips the image to `frame`.
pub fn fit_background_image(
    frame: Rect,
    (pixels_w, pixels_h): (u32, u32),
    fit: ImageFit,
    position: [Length; 2],
) -> Rect {
    if pixels_w == 0 || pixels_h == 0 || frame.width <= 0.0 || frame.height <= 0.0 {
        return frame;
    }
    let natural_w = pixels_w as f32 * 0.75;
    let natural_h = pixels_h as f32 * 0.75;
    let scale_x = frame.width / natural_w;
    let scale_y = frame.height / natural_h;
    let scale = match fit {
        ImageFit::Cover => scale_x.max(scale_y),
        ImageFit::Contain => scale_x.min(scale_y),
        ImageFit::Stretch => {
            return positioned_background_rect(frame, frame.width, frame.height, position);
        }
    };
    positioned_background_rect(frame, natural_w * scale, natural_h * scale, position)
}

fn positioned_background_rect(frame: Rect, width: f32, height: f32, position: [Length; 2]) -> Rect {
    let free_space = [frame.width - width, frame.height - height];
    let offset = |axis: usize| {
        position[axis]
            .resolve_pt(Some(free_space[axis]))
            .filter(|value| value.is_finite())
            .unwrap_or_default()
    };
    Rect {
        x: frame.x + offset(0),
        y: frame.y + offset(1),
        width,
        height,
    }
}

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

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct ResponsiveImageSelection {
    pub(crate) src: String,
    pub(crate) warnings: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum CandidateDescriptor {
    Width(u32),
    Density(f32),
}

#[derive(Debug, Clone, PartialEq)]
struct SrcsetCandidate {
    url: String,
    descriptor: CandidateDescriptor,
}

pub(crate) fn select_responsive_image(
    node: &Node,
    target_width_pt: Option<f32>,
    viewport_pt: (f32, f32),
    export_density: f32,
) -> ResponsiveImageSelection {
    let fallback = match &node.kind {
        NodeKind::Image { src, .. } => src.clone(),
        _ => String::new(),
    };
    let Some(srcset) = node
        .attrs
        .get("srcset")
        .filter(|value| !value.trim().is_empty())
    else {
        return ResponsiveImageSelection {
            src: fallback,
            warnings: Vec::new(),
        };
    };
    let (candidates, mut warnings) = parse_srcset(srcset);
    if candidates.is_empty() {
        return ResponsiveImageSelection {
            src: fallback,
            warnings,
        };
    }
    let has_width = candidates
        .iter()
        .any(|candidate| matches!(candidate.descriptor, CandidateDescriptor::Width(_)));
    let has_density = candidates
        .iter()
        .any(|candidate| matches!(candidate.descriptor, CandidateDescriptor::Density(_)));
    if has_width && has_density {
        warnings.push("srcset cannot mix width and density descriptors".to_string());
        return ResponsiveImageSelection {
            src: fallback,
            warnings,
        };
    }
    let mut local_candidates = Vec::with_capacity(candidates.len());
    for candidate in candidates {
        if is_external_reference(&candidate.url)
            && !presentlib_ir::security::safe_raster_data_url(&candidate.url)
        {
            warnings.push(format!(
                "external srcset candidate `{}` is ignored",
                candidate.url
            ));
        } else {
            local_candidates.push(candidate);
        }
    }
    let mut candidates = local_candidates;
    if candidates.is_empty() {
        warnings.push("srcset has no local image candidates".to_string());
        return ResponsiveImageSelection {
            src: fallback,
            warnings,
        };
    }
    candidates.sort_by(|left, right| {
        descriptor_value(left.descriptor)
            .total_cmp(&descriptor_value(right.descriptor))
            .then_with(|| left.url.cmp(&right.url))
    });
    let density = if export_density.is_finite() && export_density > 0.0 {
        export_density
    } else {
        1.0
    };
    let selected = if has_width {
        let (slot_width, size_warnings) = node
            .attrs
            .get("sizes")
            .map(|sizes| resolve_sizes(sizes, viewport_pt))
            .unwrap_or((None, Vec::new()));
        warnings.extend(size_warnings);
        let slot_width = slot_width
            .or(target_width_pt)
            .filter(|width| width.is_finite() && *width > 0.0)
            .unwrap_or(viewport_pt.0);
        let required_width = slot_width / RESPONSIVE_PX_TO_PT * density;
        candidates
            .iter()
            .find(|candidate| descriptor_value(candidate.descriptor) >= required_width)
            .or_else(|| candidates.last())
    } else {
        candidates
            .iter()
            .find(|candidate| descriptor_value(candidate.descriptor) >= density)
            .or_else(|| candidates.last())
    };
    ResponsiveImageSelection {
        src: selected
            .map(|candidate| candidate.url.clone())
            .unwrap_or(fallback),
        warnings,
    }
}

fn descriptor_value(descriptor: CandidateDescriptor) -> f32 {
    match descriptor {
        CandidateDescriptor::Width(width) => width as f32,
        CandidateDescriptor::Density(density) => density,
    }
}

fn parse_srcset(srcset: &str) -> (Vec<SrcsetCandidate>, Vec<String>) {
    let mut rest = srcset.trim();
    let mut candidates = Vec::new();
    let mut warnings = Vec::new();
    while !rest.is_empty() {
        rest = rest.trim_start_matches(|ch: char| ch.is_ascii_whitespace() || ch == ',');
        if rest.is_empty() {
            break;
        }
        let data_url = rest.to_ascii_lowercase().starts_with("data:");
        let url_end = rest
            .find(|ch: char| ch.is_ascii_whitespace() || (!data_url && ch == ','))
            .unwrap_or(rest.len());
        let mut url = &rest[..url_end];
        rest = &rest[url_end..];
        let ended_with_separator = if data_url {
            url.ends_with(',')
        } else {
            rest.starts_with(',')
        };
        if data_url && ended_with_separator {
            url = url.trim_end_matches(',');
        }
        if ended_with_separator {
            rest = rest.trim_start_matches(',');
        }
        if url.is_empty() {
            warnings.push("srcset contains an empty candidate URL".to_string());
            continue;
        }
        let descriptor = if ended_with_separator {
            CandidateDescriptor::Density(1.0)
        } else {
            rest = rest.trim_start_matches(|ch: char| ch.is_ascii_whitespace());
            let descriptor_end = rest.find(',').unwrap_or(rest.len());
            let tokens: Vec<&str> = rest[..descriptor_end].split_whitespace().collect();
            rest = if descriptor_end < rest.len() {
                &rest[descriptor_end + 1..]
            } else {
                ""
            };
            match parse_descriptor(&tokens) {
                Some(descriptor) => descriptor,
                None => {
                    warnings.push(format!("invalid srcset descriptor for `{url}`"));
                    continue;
                }
            }
        };
        if !url.is_empty() {
            candidates.push(SrcsetCandidate {
                url: url.to_string(),
                descriptor,
            });
        }
    }
    (candidates, warnings)
}

fn parse_descriptor(tokens: &[&str]) -> Option<CandidateDescriptor> {
    match tokens {
        [] => Some(CandidateDescriptor::Density(1.0)),
        [token] if token.ends_with('w') => {
            let width = token[..token.len() - 1].parse::<u32>().ok()?;
            (width > 0).then_some(CandidateDescriptor::Width(width))
        }
        [token] if token.ends_with('x') => {
            let density = token[..token.len() - 1].parse::<f32>().ok()?;
            (density.is_finite() && density > 0.0).then_some(CandidateDescriptor::Density(density))
        }
        _ => None,
    }
}

fn resolve_sizes(sizes: &str, viewport_pt: (f32, f32)) -> (Option<f32>, Vec<String>) {
    let mut warnings = Vec::new();
    for component in split_sizes(sizes) {
        let (conditions, length) = match parse_sizes_component(component) {
            Some(parsed) => parsed,
            None => {
                warnings.push(format!(
                    "unsupported sizes component `{}`",
                    component.trim()
                ));
                continue;
            }
        };
        let Some(width) = parse_size_length(length, viewport_pt) else {
            warnings.push(format!("unsupported sizes length `{}`", length.trim()));
            continue;
        };
        if conditions.is_empty() {
            return (Some(width), warnings);
        } else {
            match conditions_match(&conditions, viewport_pt) {
                Some(true) => return (Some(width), warnings),
                Some(false) => {}
                None => warnings.push(format!(
                    "unsupported sizes media condition in `{}`",
                    component.trim()
                )),
            }
        }
    }
    (Some(viewport_pt.0), warnings)
}

fn split_sizes(sizes: &str) -> Vec<&str> {
    let mut depth = 0usize;
    let mut start = 0usize;
    let mut components = Vec::new();
    for (index, ch) in sizes.char_indices() {
        match ch {
            '(' => depth += 1,
            ')' => depth = depth.saturating_sub(1),
            ',' if depth == 0 => {
                components.push(&sizes[start..index]);
                start = index + ch.len_utf8();
            }
            _ => {}
        }
    }
    components.push(&sizes[start..]);
    components
}

fn parse_sizes_component(component: &str) -> Option<(Vec<&str>, &str)> {
    let mut rest = component.trim();
    let mut conditions = Vec::new();
    while rest.starts_with('(') {
        let end = rest.find(')')?;
        conditions.push(rest[1..end].trim());
        rest = rest[end + 1..].trim_start();
        if rest.is_empty() {
            return None;
        }
        if rest.starts_with("and ") {
            rest = rest[4..].trim_start();
        } else if !rest.starts_with('(') {
            break;
        }
    }
    (!rest.is_empty()).then_some((conditions, rest))
}

fn conditions_match(conditions: &[&str], viewport_pt: (f32, f32)) -> Option<bool> {
    for condition in conditions {
        if !media_condition_matches(condition, viewport_pt)? {
            return Some(false);
        }
    }
    Some(true)
}

fn media_condition_matches(condition: &str, viewport_pt: (f32, f32)) -> Option<bool> {
    let (feature, value) = condition.split_once(':')?;
    let feature = feature.trim().to_ascii_lowercase();
    let value = value.trim();
    match feature.as_str() {
        "orientation" => match value.to_ascii_lowercase().as_str() {
            "portrait" => Some(viewport_pt.1 >= viewport_pt.0),
            "landscape" => Some(viewport_pt.0 > viewport_pt.1),
            _ => None,
        },
        "min-width" | "max-width" | "min-height" | "max-height" => {
            let threshold = parse_size_length(value, viewport_pt)?;
            let dimension = if feature.ends_with("width") {
                viewport_pt.0
            } else {
                viewport_pt.1
            };
            if feature.starts_with("min-") {
                Some(dimension >= threshold)
            } else {
                Some(dimension <= threshold)
            }
        }
        _ => None,
    }
}

fn parse_size_length(raw: &str, viewport_pt: (f32, f32)) -> Option<f32> {
    let raw = raw.trim();
    let lower = raw.to_ascii_lowercase();
    let viewport = if let Some(number) = lower.strip_suffix("vw") {
        Some((number.parse::<f32>().ok()?, viewport_pt.0))
    } else if let Some(number) = lower.strip_suffix("vh") {
        Some((number.parse::<f32>().ok()?, viewport_pt.1))
    } else {
        None
    };
    if let Some((number, dimension)) = viewport {
        return (number.is_finite() && number >= 0.0).then_some(dimension * number / 100.0);
    }
    match presentlib_ir::units::parse_length(raw).ok()? {
        Length::Pt(points) if points.is_finite() && points >= 0.0 => Some(points),
        _ => None,
    }
}

/// Fallback scale when opposing crop edges leave no visible source.
const EMPTY_CROP_FALLBACK_FRACTION: f32 = 0.05;
/// Aspect-ratio slack before a cover crop is applied.
const COVER_ASPECT_TOLERANCE: f32 = 1.01;
/// Crop fractions below this are treated as "no crop".
const CROP_EPSILON: f32 = 0.001;
/// Bytes at the start of a GIF that hold the signature and logical screen size.
const GIF_HEADER_LEN: usize = 10;
const RESPONSIVE_PX_TO_PT: f32 = 0.75;

/// Probe `src` once per layout pass. Decode supported inline raster images locally.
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
    if presentlib_ir::security::safe_raster_data_url(src) {
        return ImageProbe {
            dims: assets
                .read_image(src)
                .and_then(|(_, bytes)| image_dimensions_from_bytes(&bytes, src)),
            error: None,
        };
    }
    if src.is_empty() || is_external_reference(src) {
        return ImageProbe::default();
    }
    match assets.try_read(src) {
        Ok(bytes) => ImageProbe {
            dims: image_dimensions_from_bytes(&bytes, src),
            error: None,
        },
        Err(error) => ImageProbe {
            dims: None,
            error: Some(error),
        },
    }
}

/// Inspect an explicitly selected local image.
pub fn image_dimensions(path: &Path) -> Option<(u32, u32)> {
    let bytes = presentlib_ir::security::read_input(path).ok()?;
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
        .or_else(|| png_dimensions(bytes))
        .or_else(|| {
            name.to_ascii_lowercase()
                .ends_with(".svg")
                .then(|| std::str::from_utf8(bytes).ok())
                .flatten()
                .and_then(svg_view_box_dimensions)
        })
}

fn png_dimensions(hdr: &[u8]) -> Option<(u32, u32)> {
    const PNG_SIG: &[u8; 8] = b"\x89PNG\r\n\x1a\n";
    let hdr = hdr.get(..24)?;
    if &hdr[..8] != PNG_SIG || &hdr[12..16] != b"IHDR" {
        return None;
    }
    let chunk_len = u32::from_be_bytes([hdr[8], hdr[9], hdr[10], hdr[11]]);
    if chunk_len < 13 {
        return None;
    }
    let w = u32::from_be_bytes([hdr[16], hdr[17], hdr[18], hdr[19]]);
    let h = u32::from_be_bytes([hdr[20], hdr[21], hdr[22], hdr[23]]);
    Some((w, h))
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

fn svg_view_box_dimensions(text: &str) -> Option<(u32, u32)> {
    if !presentlib_ir::security::safe_svg(text) {
        return None;
    }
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
    if nums.len() == 4
        && nums[2].is_finite()
        && nums[3].is_finite()
        && nums[2] > 0.0
        && nums[3] > 0.0
    {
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
    let (width, height) = visible_crop_fractions(crop);
    (iw.max(1) as f32 * width, ih.max(1) as f32 * height)
}

fn visible_crop_fractions([top, right, bottom, left]: [f32; 4]) -> (f32, f32) {
    fn visible_fraction(start: f32, end: f32) -> f32 {
        let visible = 1.0 - start - end;
        if visible > 0.0 {
            visible
        } else {
            EMPTY_CROP_FALLBACK_FRACTION
        }
    }
    (visible_fraction(left, right), visible_fraction(top, bottom))
}

/// Place the full source image so that its cropped region fits the visible frame.
/// The caller clips the result to that frame.
pub fn uncropped_image_rect(frame: Rect, crop: [f32; 4]) -> Rect {
    let (visible_width, visible_height) = visible_crop_fractions(crop);
    let width = frame.width / visible_width;
    let height = frame.height / visible_height;
    Rect {
        x: frame.x - crop[3] * width,
        y: frame.y - crop[0] * height,
        width,
        height,
    }
}

/// How an HTML `<img>` is fitted into its box: the fit mode and its explicit source crop.
#[derive(Debug, Clone, Copy)]
pub(crate) struct ImageFitting {
    pub fit: ImageFit,
    pub crop: Option<[f32; 4]>,
}

/// CSS `object-fit` / `object-position` of an image.
#[derive(Debug, Clone, Copy)]
pub(crate) struct ObjectPlacement {
    pub fit: ObjectFit,
    pub position: [Length; 2],
    pub from_end: [bool; 2],
}

/// Resolve the `[top, right, bottom, left]` source crop for an image laid out in a
/// `width`x`height` box, centre-cropping further when `fit` is [`ImageFit::Cover`].
pub(crate) fn resolve_image_src_rect(
    src: &str,
    ImageFitting { fit, crop }: ImageFitting,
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
    let threshold = if crop.is_some() { 0.0 } else { CROP_EPSILON };
    sr.iter().any(|&v| v.abs() > threshold).then_some(sr)
}

/// Resolve the intersection of a CSS-positioned image and its content box, with source crop.
pub(crate) fn fit_css_object(
    bounds: Rect,
    clip: Rect,
    (pixels_w, pixels_h): (u32, u32),
    original_crop: Option<[f32; 4]>,
    ObjectPlacement {
        fit,
        position,
        from_end,
    }: ObjectPlacement,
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
    let free_space = [bounds.width - width, bounds.height - height];
    let offsets: [f32; 2] = std::array::from_fn(|axis| {
        let edge_offset = position[axis]
            .resolve_pt(Some(free_space[axis]))
            .unwrap_or_default();
        if from_end[axis] {
            free_space[axis] - edge_offset
        } else {
            edge_offset
        }
    });
    let x = bounds.x + offsets[0];
    let y = bounds.y + offsets[1];
    let left = x.max(clip.x);
    let top = y.max(clip.y);
    let right = (x + width).min(clip.x + clip.width);
    let bottom = (y + height).min(clip.y + clip.height);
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
    (
        visible,
        crop.iter().any(|&v| v.abs() > 0.00001).then_some(crop),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use presentlib_ir::{ImageFit, MemoryAssets, NodeKind};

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
    fn background_focal_position_tracks_landscape_and_portrait_cover_crops() {
        let frame = Rect {
            x: 10.0,
            y: 20.0,
            width: 100.0,
            height: 100.0,
        };
        let left = fit_background_image(
            frame,
            (1600, 900),
            ImageFit::Cover,
            [Length::Percent(0.0), Length::Percent(0.0)],
        );
        let right = fit_background_image(
            frame,
            (1600, 900),
            ImageFit::Cover,
            [Length::Percent(100.0), Length::Percent(100.0)],
        );
        assert!((left.x - frame.x).abs() < 0.001);
        assert!((right.x + right.width - (frame.x + frame.width)).abs() < 0.001);
        assert!((left.width - 177.77777).abs() < 0.01);

        let portrait = fit_background_image(
            frame,
            (900, 1600),
            ImageFit::Cover,
            [Length::Percent(100.0), Length::Percent(100.0)],
        );
        assert!((portrait.y + portrait.height - (frame.y + frame.height)).abs() < 0.001);
        assert!((portrait.height - 177.77777).abs() < 0.01);

        let contain = fit_background_image(
            frame,
            (1600, 900),
            ImageFit::Contain,
            [Length::Percent(100.0), Length::Percent(100.0)],
        );
        assert!((contain.y + contain.height - (frame.y + frame.height)).abs() < 0.001);
        assert!((contain.height - 56.25).abs() < 0.001);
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
    fn edge_relative_position_uses_signed_free_space_on_both_sides() {
        let bounds = Rect {
            x: 10.0,
            y: 20.0,
            width: 100.0,
            height: 100.0,
        };
        let place = |position, from_end| {
            fit_css_object(
                bounds,
                bounds,
                (200, 200),
                None,
                ObjectPlacement {
                    fit: ObjectFit::None,
                    position,
                    from_end,
                },
            )
            .0
        };
        // A 200 px source is 150 pt at natural size, leaving -50 pt free space;
        let right_bottom = place([Length::Pt(12.0), Length::Pt(8.0)], [true, true]);
        assert_eq!((right_bottom.x, right_bottom.y), (10.0, 20.0));
        let negative_offsets = place([Length::Pt(-12.0), Length::Pt(-8.0)], [true, true]);
        assert_eq!((negative_offsets.x, negative_offsets.y), (10.0, 20.0));

        // On positive free space (the source is smaller than the box), percentages
        // still resolve against the signed free-space interval.
        let small = fit_css_object(
            bounds,
            bounds,
            (80, 80),
            None,
            ObjectPlacement {
                fit: ObjectFit::None,
                position: [Length::Percent(100.0), Length::Percent(50.0)],
                from_end: [false; 2],
            },
        )
        .0;
        assert_eq!((small.x, small.y), (50.0, 40.0));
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

    #[test]
    fn responsive_candidates_select_by_width_sizes_density_and_order() {
        let mut node = Node::new(
            "image",
            NodeKind::Image {
                src: "fallback.png".into(),
                fit: ImageFit::Contain,
                crop: None,
            },
        );
        node.attrs.insert(
            "srcset".into(),
            "large.png 400w, small.png 160w, medium.png 240w".into(),
        );
        assert_eq!(
            select_responsive_image(&node, Some(120.0), (960.0, 540.0), 1.0).src,
            "small.png"
        );
        node.attrs.insert(
            "srcset".into(),
            "medium.png 240w, large.png 400w, small.png 160w".into(),
        );
        assert_eq!(
            select_responsive_image(&node, Some(120.0), (960.0, 540.0), 1.0).src,
            "small.png"
        );
        node.attrs
            .insert("sizes".into(), "(min-width: 600pt) 50vw, 60pt".into());
        assert_eq!(
            select_responsive_image(&node, Some(120.0), (960.0, 540.0), 1.0).src,
            "large.png"
        );
        node.attrs
            .insert("sizes".into(), "60pt, (min-width: 600pt) 50vw".into());
        assert_eq!(
            select_responsive_image(&node, Some(120.0), (960.0, 540.0), 1.0).src,
            "small.png"
        );
        node.attrs.remove("sizes");
        assert_eq!(
            select_responsive_image(&node, Some(120.0), (960.0, 540.0), 2.0).src,
            "large.png"
        );
    }

    #[test]
    fn responsive_density_candidates_default_to_one_x_and_use_export_density() {
        let mut node = Node::new(
            "image",
            NodeKind::Image {
                src: "fallback.png".into(),
                fit: ImageFit::Contain,
                crop: None,
            },
        );
        node.attrs
            .insert("srcset".into(), "retina.png 2x, standard.png 1x".into());
        assert_eq!(
            select_responsive_image(&node, Some(120.0), (960.0, 540.0), 1.0).src,
            "standard.png"
        );
        assert_eq!(
            select_responsive_image(&node, Some(120.0), (960.0, 540.0), 1.5).src,
            "retina.png"
        );
    }

    #[test]
    fn responsive_candidates_ignore_invalid_sets_and_keep_fallback() {
        let mut node = Node::new(
            "image",
            NodeKind::Image {
                src: "fallback.png".into(),
                fit: ImageFit::Contain,
                crop: None,
            },
        );
        node.attrs.insert("srcset".into(), "bad.png 0w".into());
        let selected = select_responsive_image(&node, Some(120.0), (960.0, 540.0), 1.0);
        assert_eq!(selected.src, "fallback.png");
        assert!(!selected.warnings.is_empty());
        node.attrs.insert(
            "srcset".into(),
            "https://example.test/remote.png 3x, local.png 1x".into(),
        );
        let selected = select_responsive_image(&node, Some(120.0), (960.0, 540.0), 2.0);
        assert_eq!(selected.src, "local.png");
        assert!(
            selected
                .warnings
                .iter()
                .any(|warning| warning.contains("external"))
        );
    }
}
