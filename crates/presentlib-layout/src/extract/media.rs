//! Image and media extraction: CSS object fitting and missing-asset warnings.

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
    let css_geometry =
        style.object_fit.is_some() || style.object_position.is_some() || style.clip_inset.is_some();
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

/// Warn (`missing-asset:`) when an `<img>`, a background image, or a media source cannot be read
/// from the project. Inline `data:` URIs and URLs are never read, so they never warn.
pub(super) fn warn_missing_assets(cx: &mut ExtractCtx<'_>, styled: &StyledNode) {
    let mut sources: Vec<(&str, &str)> = Vec::new();
    match &styled.node.kind {
        NodeKind::Image { src, .. } => sources.push(("image", src)),
        NodeKind::Media { src, poster, .. } => {
            sources.push(("media", src));
            if let Some(poster) = poster {
                sources.push(("poster image", poster));
            }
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
