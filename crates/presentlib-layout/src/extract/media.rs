//! Image and media extraction: CSS object fitting and missing-asset warnings.

use presentlib_ir::picture_mask::PictureMask;
use presentlib_ir::{DiagnosticLevel, ImageFit, Length, NodeKind, Spacing};
use presentlib_style::{ObjectFit, StyledNode};

use super::ExtractCtx;
use crate::Rect;
use crate::image::{
    ImageFitting, ObjectPlacement, fit_css_object, probe_image, probe_image_dims,
    resolve_image_src_rect,
};

/// Resolve CSS object geometry or the existing HTML fit/crop behavior.
pub(super) fn image_geometry(
    cx: &mut ExtractCtx<'_>,
    styled: &StyledNode,
    rect: Rect,
    padding: Spacing,
) -> (Option<Rect>, Option<[f32; 4]>) {
    let NodeKind::Image { src, fit, crop } = &styled.node.kind else {
        return (None, None);
    };
    let style = &styled.style;
    let css_geometry = style.object_fit.is_some()
        || style.object_position.is_some()
        || style.clip_inset.is_some()
        || !style.clip_polygon.is_empty();
    if css_geometry || *fit == ImageFit::Contain {
        if let Some(dims) = probe_image_dims(src, cx.env.assets, cx.img_cache) {
            let bounds = if css_geometry {
                content_box(rect, padding)
            } else {
                rect
            };
            let object_fit = style.object_fit.unwrap_or(match fit {
                ImageFit::Contain => ObjectFit::Contain,
                ImageFit::Cover => ObjectFit::Cover,
                ImageFit::Stretch => ObjectFit::Fill,
            });
            let position = style.object_position.unwrap_or([Length::Percent(50.0); 2]);
            let clip = clip_rect(rect, style.clip_inset);
            let placement = ObjectPlacement {
                fit: object_fit,
                position,
            };
            let (visible, crop) = fit_css_object(bounds, clip, dims, *crop, placement);
            return (Some(visible), crop);
        }
        if css_geometry {
            cx.diagnostic(
                styled,
                DiagnosticLevel::Advisory,
                "CSS image fitting needs intrinsic image dimensions".into(),
            );
        }
    }
    (
        None,
        resolve_image_src_rect(
            src,
            ImageFitting {
                fit: *fit,
                crop: *crop,
            },
            (rect.width, rect.height),
            cx.env.assets,
            cx.img_cache,
        ),
    )
}

/// `rect` shrunk by `padding`.
fn content_box(rect: Rect, padding: Spacing) -> Rect {
    Rect {
        x: rect.x + padding.left,
        y: rect.y + padding.top,
        width: (rect.width - padding.horizontal()).max(0.0),
        height: (rect.height - padding.vertical()).max(0.0),
    }
}

/// `rect` inset by CSS `clip-path: inset(top right bottom left)`; the whole rect without one.
fn clip_rect(rect: Rect, clip_inset: Option<[Length; 4]>) -> Rect {
    let Some(edges) = clip_inset else {
        return rect;
    };
    let [top, right, bottom, left] = std::array::from_fn(|i| {
        let base = if i % 2 == 0 { rect.height } else { rect.width };
        edges[i].resolve_pt(Some(base)).unwrap_or_default()
    });
    Rect {
        x: rect.x + left,
        y: rect.y + top,
        width: (rect.width - left - right).max(0.0),
        height: (rect.height - top - bottom).max(0.0),
    }
}

/// Intersect border-box polygon coordinates with the fitted picture frame. Keeping that
/// frame intact lets DrawingML keep applying the original source crop before its mask.
pub(super) fn picture_mask(
    polygon: &[[Length; 2]],
    border_box: Rect,
    picture: Rect,
) -> Result<Option<PictureMask>, ()> {
    const SCALE: i64 = 1_000_000;

    if picture.width <= 0.0 || picture.height <= 0.0 {
        return Ok(None);
    }
    let mut vertices: Vec<[f64; 2]> = polygon
        .iter()
        .map(|&[x, y]| {
            [
                picture_coordinate(x, border_box.x - picture.x, border_box.width, picture.width),
                picture_coordinate(
                    y,
                    border_box.y - picture.y,
                    border_box.height,
                    picture.height,
                ),
            ]
        })
        .collect();
    for (axis, boundary) in [(0, 0.0), (0, 1.0), (1, 0.0), (1, 1.0)] {
        let Some(&last) = vertices.last() else {
            return Ok(None);
        };
        let inside = |point: [f64; 2]| (point[axis] - boundary) * (1.0 - 2.0 * boundary) >= 0.0;
        let mut clipped = Vec::new();
        let mut previous = last;
        for current in vertices {
            if inside(current) != inside(previous) {
                let t = (boundary - previous[axis]) / (current[axis] - previous[axis]);
                let other = 1 - axis;
                let mut crossing = [boundary; 2];
                crossing[other] = previous[other] + (current[other] - previous[other]) * t;
                clipped.push(crossing);
            }
            if inside(current) {
                clipped.push(current);
            }
            previous = current;
        }
        vertices = clipped;
    }
    let coord = |v: f64| (v.clamp(0.0, 1.0) * SCALE as f64).round() as i64;
    let mut points: Vec<_> = vertices
        .into_iter()
        .map(|[x, y]| (coord(x), coord(y)))
        .collect();
    points.dedup();
    if points.len() > 1 && points.first() == points.last() {
        points.pop();
    }
    if points.len() > 1024 {
        return Err(());
    }
    let signed_area: i64 = points
        .iter()
        .zip(points.iter().cycle().skip(1))
        .map(|(&(x1, y1), &(x2, y2))| x1 * y2 - x2 * y1)
        .sum();
    Ok((points.len() >= 3 && signed_area != 0)
        .then(|| presentlib_ir::picture_mask::from_polygon(SCALE, SCALE, points))
        .flatten())
}

fn picture_coordinate(length: Length, offset: f32, basis: f32, fitted: f32) -> f64 {
    let points = match length {
        Length::Pt(value) => f64::from(value),
        Length::Percent(value) => f64::from(basis) * f64::from(value) / 100.0,
        _ => f64::from(length.resolve_pt(Some(basis)).unwrap_or_default()),
    };
    (f64::from(offset) + points) / f64::from(fitted)
}

/// Warn (`missing-asset:`) when an `<img>`, a background image, or a media source cannot be read
/// from the project. Inline `data:` URIs and URLs are never read, so they never warn.
pub(super) fn warn_missing_assets(cx: &mut ExtractCtx<'_>, styled: &StyledNode) {
    let mut sources: Vec<(&str, &str)> = Vec::new();
    match &styled.node.kind {
        NodeKind::Svg { raw_svg, .. } if styled.node.tag == "svg" => {
            report_svg_fallback(cx, styled, raw_svg);
        }
        NodeKind::Model3d { src, poster, .. } => {
            if let Err(message) = cx.env.assets.try_read(src).and_then(|bytes| {
                presentlib_ir::model3d::glb_document(&bytes)
                    .map(|_| ())
                    .ok_or_else(|| "expected a self-contained binary glTF 2.0 model".to_owned())
            }) {
                cx.diagnostic(
                    styled,
                    DiagnosticLevel::Error,
                    format!("<model3d> source '{src}': {message}"),
                );
            }
            if !matches!(cx.env.assets.read_image(poster), Some(("image/png", _))) {
                cx.diagnostic(
                    styled,
                    DiagnosticLevel::Error,
                    format!("<model3d> poster '{poster}' must be a readable PNG"),
                );
            }
        }
        NodeKind::Image { src, .. } => {
            sources.push(("image", src));
            if std::path::Path::new(src)
                .extension()
                .is_some_and(|extension| extension.eq_ignore_ascii_case("svg"))
                && let Ok(bytes) = cx.env.assets.try_read(src)
                && let Ok(svg) = std::str::from_utf8(&bytes)
            {
                report_svg_fallback(cx, styled, svg);
            }
        }
        NodeKind::Media {
            kind,
            src,
            poster,
            caption_placement,
            tracks,
            ..
        } => {
            if *kind == presentlib_ir::MediaKind::Video
                && *caption_placement == presentlib_ir::captions::CaptionPlacement::Slide
                && !tracks.is_empty()
            {
                cx.diagnostic(
                    styled,
                    DiagnosticLevel::Advisory,
                    "caption-placement=\"slide\" is preserved in PowerPoint; browser and SVG preview display tracks on the video".into(),
                );
            }
            sources.push(("media", src));
            if let Some(poster) = poster {
                sources.push(("poster image", poster));
            }
            sources.extend(
                tracks
                    .iter()
                    .map(|track| ("WebVTT track", track.src.as_str())),
            );
        }
        _ => {}
    }
    if let Some(bg) = &styled.style.background_image {
        sources.push(("background image", &bg.src));
    }
    for (what, src) in sources {
        if src.is_empty() || presentlib_ir::is_external_reference(src) {
            continue;
        }
        let error = match what {
            "media" | "poster image" => cx.env.assets.try_read(src).err(),
            "WebVTT track" => match cx.env.assets.try_read(src) {
                Ok(bytes) if presentlib_ir::captions::valid_webvtt(&bytes) => None,
                Ok(_) => {
                    cx.warn(
                        styled,
                        format!("caption track '{src}' has an invalid WebVTT header"),
                    );
                    None
                }
                Err(error) => Some(error),
            },
            _ => probe_image(src, cx.env.assets, cx.img_cache).error.clone(),
        };
        if let Some(error) = error {
            cx.warn(
                styled,
                format!("missing-asset: {what} '{src}' could not be read: {error}"),
            );
        }
    }
}

fn report_svg_fallback(cx: &mut ExtractCtx<'_>, styled: &StyledNode, svg: &str) {
    for note in presentlib_ir::security::svg_fallback_notes(svg) {
        cx.diagnostic(styled, DiagnosticLevel::Advisory, note);
    }
}
