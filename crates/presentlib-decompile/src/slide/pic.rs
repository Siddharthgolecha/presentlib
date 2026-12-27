use presentlib_ir::{ImageFit, MediaKind, ShapeKind};
use presentlib_layout::Rect;

use super::scope::{ParseContext, SlideScope};
use super::style::{detect_shape_kind, parse_shape_style};
use super::transform::GroupTransform;
use super::types::{ElementPayload, ElementStyle, ParsedElement};
use crate::ExtractedAsset;
use crate::package::{Relationship, resolve_rel_target};
use crate::theme::parse_xfrm_rect;
use crate::xml_util::XmlNode;

pub(super) fn parse_pic(
    pic: &XmlNode,
    scope: &SlideScope<'_>,
    xform: GroupTransform,
    ctx: &mut ParseContext<'_, '_>,
) -> Option<ParsedElement> {
    let nv_pic_pr = pic.child("nvPicPr");
    let cnvpr = nv_pic_pr.and_then(|n| n.child("cNvPr"));
    let (spid, name) = SlideScope::identity(cnvpr);

    let sp_pr = pic.child("spPr")?;
    let raw_rect = sp_pr.child("xfrm").and_then(parse_xfrm_rect)?;
    let rect = xform.apply_rect(raw_rect);
    let clr_ovr = scope.inheritance.clr_map_override.as_ref();

    let media = nv_pic_pr
        .and_then(|n| n.child("nvPr"))
        .and_then(|nv_pr| parse_media_payload(pic, nv_pr, spid, scope, ctx));
    if let Some(payload) = media {
        let style = parse_shape_style(Some(sp_pr), ctx.theme, clr_ovr);
        let animate = scope.animation_for(spid, ctx);
        return Some(ParsedElement {
            spid,
            name,
            rect,
            style,
            animate,
            payload,
        });
    }

    let blip_fill = pic.child("blipFill")?;
    let blip = blip_fill.child("blip")?;
    let rid = image_rel_id(blip)?;
    let Some(asset_rel_path) = extract_asset(rid, scope, ctx) else {
        scope.warn(
            ctx,
            name,
            "p:pic",
            format!("Missing media part referenced by `{rid}`"),
        );
        return None;
    };

    let (style, is_custom_geom) = parse_image_style(sp_pr, rect, clr_ovr, ctx);
    if is_custom_geom {
        scope.warn(
            ctx,
            name.clone(),
            "a:custGeom",
            "Custom picture mask (<a:custGeom>) approximated as bounding rectangle".into(),
        );
    }
    let animate = scope.animation_for(spid, ctx);
    ctx.stats.images += 1;

    Some(ParsedElement {
        spid,
        name,
        rect,
        style,
        animate,
        payload: ElementPayload::Image {
            asset_rel_path,
            fit: image_fit(blip_fill),
        },
    })
}

/// Copy the media part behind relationship `rid` into the extracted assets (once per part) and
/// return its relative output path.
fn extract_asset(
    rid: &str,
    scope: &SlideScope<'_>,
    ctx: &mut ParseContext<'_, '_>,
) -> Option<String> {
    extract_related_part(scope.rels.get(rid)?, scope.slide_path, ctx, None)
}

pub(super) fn extract_sound(
    rid: &str,
    scope: &SlideScope<'_>,
    ctx: &mut ParseContext<'_, '_>,
) -> Option<String> {
    extract_related_part(
        scope.rels.get(rid)?,
        scope.slide_path,
        ctx,
        Some(presentlib_ir::audio::AudioUse::Cue),
    )
}

pub(super) fn extract_related_part(
    rel: &Relationship,
    base_part: &str,
    ctx: &mut ParseContext<'_, '_>,
    audio: Option<presentlib_ir::audio::AudioUse>,
) -> Option<String> {
    if rel.external {
        return None;
    }
    let media_zip_path = resolve_rel_target(base_part, &rel.target);
    let ext = safe_media_extension(&media_zip_path)?;
    if let Some(existing) = ctx.asset_map.get(&media_zip_path) {
        if let Some(use_as) = audio {
            let bytes = &ctx
                .assets
                .iter()
                .find(|asset| asset.rel_path == *existing)?
                .bytes;
            return use_as.supports_bytes(&ext, bytes).then(|| existing.clone());
        }
        return Some(existing.clone());
    }
    let bytes = ctx.pkg.read_bytes(&media_zip_path)?;
    if !presentlib_ir::security::validate_package_part(&media_zip_path, &bytes) {
        return None;
    }
    if audio.is_some_and(|use_as| !use_as.supports_bytes(&ext, &bytes)) {
        return None;
    }
    let idx = ctx.assets.len() + 1;
    let rel_path = format!("assets/image-{idx:02}.{ext}");
    ctx.assets.push(ExtractedAsset {
        rel_path: rel_path.clone(),
        bytes,
    });
    ctx.asset_map.insert(media_zip_path, rel_path.clone());
    Some(rel_path)
}

/// Video/audio payload of a picture whose `<p:nvPr>` embeds a media file.
///
/// `None` when the picture is not media or its media part cannot be extracted; the caller then
/// treats it as a plain image.
fn parse_media_payload(
    pic: &XmlNode,
    nv_pr: &XmlNode,
    spid: Option<u32>,
    scope: &SlideScope<'_>,
    ctx: &mut ParseContext<'_, '_>,
) -> Option<ElementPayload> {
    let kind = if nv_pr.child("videoFile").is_some() {
        MediaKind::Video
    } else if nv_pr.child("audioFile").is_some() {
        MediaKind::Audio
    } else {
        return None;
    };
    let media_rid = nv_pr
        .find_descendant("media")
        .and_then(|m| m.attr("r:embed").or_else(|| m.attr("embed")))
        .or_else(|| {
            nv_pr
                .child("videoFile")
                .or_else(|| nv_pr.child("audioFile"))
                .and_then(|f| f.attr("r:link").or_else(|| f.attr("link")))
        })?;
    let asset_rel_path = extract_asset(media_rid, scope, ctx)?;
    let poster_rel_path = pic
        .child("blipFill")
        .and_then(|bf| bf.child("blip"))
        .and_then(|b| b.attr("r:embed").or_else(|| b.attr("embed")))
        .and_then(|prid| extract_asset(prid, scope, ctx));
    let playback = spid
        .and_then(|id| scope.media.get(&id))
        .copied()
        .unwrap_or_default();
    Some(ElementPayload::Media {
        kind,
        asset_rel_path,
        poster_rel_path,
        autoplay: playback.autoplay,
        loop_playback: playback.loop_playback,
        muted: playback.muted,
    })
}

/// Relationship id of the picture, preferring `asvg:svgBlip` so SVG vectors round-trip cleanly
/// instead of falling back to the PNG.
fn image_rel_id(blip: &XmlNode) -> Option<&str> {
    let svg_rid = blip
        .find_descendant("svgBlip")
        .and_then(|s| s.attr("r:embed").or_else(|| s.attr("embed")));
    svg_rid.or_else(|| blip.attr("r:embed").or_else(|| blip.attr("embed")))
}

/// Cropped pictures fill their box; uncropped ones are fitted inside it.
pub(super) fn shape_background_image(
    fill: &XmlNode,
    scope: &SlideScope<'_>,
    ctx: &mut ParseContext<'_, '_>,
) -> Option<(String, ImageFit)> {
    let rid = image_rel_id(fill.child("blip")?)?;
    let path = extract_asset(rid, scope, ctx)?;
    let fit = if fill.child("srcRect").is_some() {
        ImageFit::Cover
    } else if fill
        .child("stretch")
        .and_then(|s| s.child("fillRect"))
        .is_some_and(|r| !r.attrs.is_empty())
    {
        ImageFit::Contain
    } else {
        ImageFit::Stretch
    };
    Some((path, fit))
}

fn image_fit(blip_fill: &XmlNode) -> ImageFit {
    if blip_fill
        .child("srcRect")
        .is_some_and(|sr| !sr.attrs.is_empty())
    {
        ImageFit::Cover
    } else {
        ImageFit::Contain
    }
}

/// Picture style; circular and elliptical crops become fully rounded corners.
fn parse_image_style(
    sp_pr: &XmlNode,
    rect: Rect,
    clr_ovr: Option<&std::collections::HashMap<String, String>>,
    ctx: &ParseContext<'_, '_>,
) -> (ElementStyle, bool) {
    let mut style = parse_shape_style(Some(sp_pr), ctx.theme, clr_ovr);
    let (pic_shape, is_custom_geom) = detect_shape_kind(Some(sp_pr), &mut style, rect);
    if matches!(pic_shape, ShapeKind::Circle | ShapeKind::Ellipse) {
        style.border_radius_pt = rect.width.min(rect.height) * 0.5;
    }
    (style, is_custom_geom)
}

fn safe_media_extension(path: &str) -> Option<String> {
    let ext = path
        .rsplit_once('.')
        .map(|(_, ext)| ext.to_ascii_lowercase())?;
    matches!(
        ext.as_str(),
        "png"
            | "jpg"
            | "jpeg"
            | "gif"
            | "webp"
            | "bmp"
            | "tif"
            | "tiff"
            | "svg"
            | "emf"
            | "wmf"
            | "mp4"
            | "webm"
            | "mov"
            | "m4v"
            | "mp3"
            | "wav"
            | "m4a"
            | "ogg"
            | "aac"
    )
    .then_some(ext)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn media_suffix_cannot_contain_path_separators() {
        assert_eq!(
            safe_media_extension("ppt/media/image.PNG").as_deref(),
            Some("png")
        );
        assert_eq!(safe_media_extension("ppt/media/a.x/secret"), None);
        assert_eq!(safe_media_extension(r"ppt/media/a.x\secret"), None);
        assert_eq!(safe_media_extension("ppt/media/payload.html"), None);
    }
}
