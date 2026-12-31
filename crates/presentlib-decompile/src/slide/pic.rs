use presentlib_ir::captions::{
    CaptionKind, CaptionPlacement, CaptionTrack, TRACK_INFO_URI, TRACK_OPTIONS_URI,
    TRACK_RELATIONSHIP,
};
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
        .and_then(|nv_pr| parse_media_payload(pic, nv_pr, spid, name.as_deref(), scope, ctx));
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

    let (mut style, is_custom_geom) = parse_image_style(sp_pr, rect, clr_ovr, ctx);
    if is_custom_geom {
        match sp_pr.child("custGeom").map(picture_mask) {
            Some(Ok(mask)) => {
                if mask.paths.len() > 1 {
                    scope.warn(
                        ctx,
                        name.clone(),
                        "a:pathLst",
                        "Compound picture paths are preserved as separate editable DrawingML paths; SVG preview uses an even-odd hole rule, while native path layering is not a knockout"
                            .into(),
                    );
                }
                style.picture_mask = Some(mask);
                if let Some(custom) = sp_pr.child("custGeom") {
                    match super::freeform::parse_native_geometry(custom) {
                        Ok(native) => style.native_geometry = native.map(Box::new),
                        Err(reason) => scope.warn(
                            ctx,
                            name.clone(),
                            "a:custGeom",
                            format!(
                                "Unsupported custom picture-mask guides or handles: {reason}; the numeric SVG mask is retained, but native editing metadata will be omitted"
                            ),
                        ),
                    }
                }
            }
            Some(Err(reason)) => scope.warn(
                ctx,
                name.clone(),
                "a:custGeom",
                format!(
                    "Unsupported custom picture mask: {reason}; approximated as bounding rectangle"
                ),
            ),
            None => scope.warn(
                ctx,
                name.clone(),
                "a:custGeom",
                "Custom picture mask has no <a:custGeom> payload; approximated as bounding rectangle"
                    .into(),
            ),
        }
    }
    if let Some(src_rect) = blip_fill.child("srcRect") {
        style.picture_crop = picture_crop(src_rect);
        if style.picture_crop.is_none() {
            scope.warn(
                ctx,
                name.clone(),
                "a:srcRect",
                "Picture crop (<a:srcRect>) has unsupported coordinates and may change on rebuild"
                    .into(),
            );
        }
    }
    let animate = scope.animation_for(spid, ctx);
    ctx.stats.images += 1;
    let fit = if style.picture_mask.is_some() || style.picture_crop.is_some() {
        ImageFit::Stretch
    } else {
        image_fit(blip_fill)
    };

    Some(ParsedElement {
        spid,
        name,
        rect,
        style,
        animate,
        payload: ElementPayload::Image {
            asset_rel_path,
            fit,
        },
    })
}

/// Accept closed literal paths with a shared coordinate space. Optional guides and handles are
/// validated and retained separately, so formula-driven vertices still fail with a clear loss.
fn picture_mask(
    custom: &XmlNode,
) -> Result<presentlib_ir::picture_mask::PictureMask, &'static str> {
    let path_list = custom
        .child("pathLst")
        .ok_or("custom geometry has no path list")?;
    let mut paths = Vec::new();
    let mut dimensions = None;
    for path in path_list.children_named("path") {
        if path.attr("fill").is_some_and(|fill| fill != "norm") {
            return Err("path fill mode is not normal");
        }
        let width = path
            .attr_i64("w")
            .ok_or("path width is formula-driven instead of a literal integer")?;
        let height = path
            .attr_i64("h")
            .ok_or("path height is formula-driven instead of a literal integer")?;
        if let Some((expected_width, expected_height)) = dimensions
            && (expected_width != width || expected_height != height)
        {
            return Err("compound paths use different coordinate spaces");
        }
        dimensions = Some((width, height));
        let mut commands = Vec::new();
        for command in path.children_elements() {
            let points: Vec<_> = command.children_elements().collect();
            let point = |node: &XmlNode| -> Result<(i64, i64), &'static str> {
                if node.local_name != "pt" {
                    return Err("path command contains a non-point child");
                }
                let x = node.attr_i64("x").ok_or(
                    "path point x uses a formula reference; formula-driven vertices are unsupported",
                )?;
                let y = node.attr_i64("y").ok_or(
                    "path point y uses a formula reference; formula-driven vertices are unsupported",
                )?;
                Ok((x, y))
            };
            match command.local_name.as_str() {
                "moveTo" if points.len() == 1 => {
                    commands.push(presentlib_ir::picture_mask::PictureMaskCommand::MoveTo(
                        point(points[0])?,
                    ));
                }
                "lnTo" if points.len() == 1 => {
                    commands.push(presentlib_ir::picture_mask::PictureMaskCommand::LineTo(
                        point(points[0])?,
                    ));
                }
                "quadBezTo" if points.len() == 2 => {
                    commands.push(
                        presentlib_ir::picture_mask::PictureMaskCommand::QuadraticTo {
                            control: point(points[0])?,
                            to: point(points[1])?,
                        },
                    );
                }
                "cubicBezTo" if points.len() == 3 => {
                    commands.push(presentlib_ir::picture_mask::PictureMaskCommand::CubicTo {
                        control_1: point(points[0])?,
                        control_2: point(points[1])?,
                        to: point(points[2])?,
                    });
                }
                "close" if points.is_empty() => {
                    commands.push(presentlib_ir::picture_mask::PictureMaskCommand::Close);
                }
                "arcTo" => {
                    let width_radius = command
                        .attr_i64("wR")
                        .ok_or("arc width radius is formula-driven instead of a literal integer")?;
                    let height_radius = command.attr_i64("hR").ok_or(
                        "arc height radius is formula-driven instead of a literal integer",
                    )?;
                    let start_angle = command
                        .attr_i64("stAng")
                        .ok_or("arc start angle is formula-driven instead of a literal integer")?;
                    let sweep_angle = command
                        .attr_i64("swAng")
                        .ok_or("arc sweep angle is formula-driven instead of a literal integer")?;
                    if !points.is_empty() {
                        return Err("arc path command contains child elements");
                    }
                    commands.push(presentlib_ir::picture_mask::PictureMaskCommand::ArcTo {
                        width_radius,
                        height_radius,
                        start_angle,
                        sweep_angle,
                    });
                }
                "moveTo" | "lnTo" | "quadBezTo" | "cubicBezTo" => {
                    return Err("path command has an invalid point count");
                }
                _ => return Err("path command is unsupported"),
            }
        }
        paths.push(presentlib_ir::picture_mask::PictureMaskPath { commands });
    }
    let (width, height) = dimensions.ok_or("custom geometry has no paths")?;
    presentlib_ir::picture_mask::from_paths(width, height, paths)
        .ok_or("path coordinates or path structure are outside supported bounds")
}

fn picture_crop(rect: &XmlNode) -> Option<[f32; 4]> {
    let read = |name| -> Option<f32> {
        let value = rect.attr(name).unwrap_or("0").parse::<i32>().ok()?;
        (-100_000..100_000)
            .contains(&value)
            .then_some(value as f32 / 100_000.0)
    };
    let crop = [read("t")?, read("r")?, read("b")?, read("l")?];
    (crop[0] + crop[2] < 1.0 && crop[1] + crop[3] < 1.0).then_some(crop)
}

/// Copy the media part behind relationship `rid` into the extracted assets (once per part) and
/// return its relative output path.
pub(super) fn extract_asset(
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
    name: Option<&str>,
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
    let native_media = nv_pr.find_descendant("media");
    let media_rid = native_media
        .and_then(|m| m.attr("r:embed").or_else(|| m.attr_local("embed")))
        .or_else(|| {
            nv_pr
                .child("videoFile")
                .or_else(|| nv_pr.child("audioFile"))
                .and_then(|f| f.attr("r:link").or_else(|| f.attr_local("link")))
        })?;
    let asset_rel_path = extract_asset(media_rid, scope, ctx)?;
    let poster_rel_path = pic
        .child("blipFill")
        .and_then(|bf| bf.child("blip"))
        .and_then(|b| b.attr("r:embed").or_else(|| b.attr_local("embed")))
        .and_then(|prid| extract_asset(prid, scope, ctx));
    let playback = spid
        .and_then(|id| scope.media.get(&id))
        .copied()
        .unwrap_or_default();
    let (caption_placement, tracks) = native_media.map_or_else(
        || (CaptionPlacement::Media, Vec::new()),
        |media| parse_caption_tracks(media, scope, ctx, name),
    );
    Some(ElementPayload::Media {
        kind,
        asset_rel_path,
        poster_rel_path,
        autoplay: playback.autoplay,
        loop_playback: playback.loop_playback,
        muted: playback.muted,
        caption_placement,
        tracks,
    })
}

fn parse_caption_tracks(
    media: &XmlNode,
    scope: &SlideScope<'_>,
    ctx: &mut ParseContext<'_, '_>,
    name: Option<&str>,
) -> (CaptionPlacement, Vec<CaptionTrack>) {
    let Some(ext_list) = media.child("extLst") else {
        return (CaptionPlacement::Media, Vec::new());
    };
    let Some(tracks_info) = ext_list
        .children_named("ext")
        .find(|ext| ext.attr("uri") == Some(TRACK_INFO_URI))
        .and_then(|ext| ext.child("tracksInfo"))
    else {
        return (CaptionPlacement::Media, Vec::new());
    };
    let placement = match tracks_info.attr("displayLoc") {
        Some("media") => CaptionPlacement::Media,
        Some("slide") => CaptionPlacement::Slide,
        Some(value) => {
            scope.warn(
                ctx,
                name.map(str::to_owned),
                "p173:tracksInfo/@displayLoc",
                format!(
                    "Unsupported caption placement value `{value}`; expected `media` or `slide`; rebuilt tracks with `displayLoc=\"media\"`"
                ),
            );
            CaptionPlacement::Media
        }
        None => {
            scope.warn(
                ctx,
                name.map(str::to_owned),
                "p173:tracksInfo/@displayLoc",
                "Missing required caption placement; expected `displayLoc=\"media\"` or `displayLoc=\"slide\"`; rebuilt tracks with `displayLoc=\"media\"`".into(),
            );
            CaptionPlacement::Media
        }
    };
    let Some(list) = tracks_info.child("trackLst") else {
        return (placement, Vec::new());
    };
    let options = ext_list
        .children_named("ext")
        .find(|ext| ext.attr("uri") == Some(TRACK_OPTIONS_URI))
        .and_then(|ext| ext.child("trackOptions"));
    let mut tracks = Vec::new();
    for track in list.children_named("track") {
        let src = track
            .attr_local("link")
            .or_else(|| track.attr_local("embed"))
            .and_then(|rid| scope.rels.get(rid))
            .filter(|rel| rel.rel_type == TRACK_RELATIONSHIP)
            .filter(|rel| {
                resolve_rel_target(scope.slide_path, &rel.target)
                    .to_ascii_lowercase()
                    .ends_with(".vtt")
            })
            .and_then(|rel| extract_related_part(rel, scope.slide_path, ctx, None));
        let Some(src) = src else {
            scope.warn(
                ctx,
                name.map(str::to_owned),
                "p173:track",
                "Missing, external, or invalid WebVTT caption part".into(),
            );
            continue;
        };
        let html = options.and_then(|options| {
            options
                .children_named("trackOption")
                .find(|option| option.attr("id") == track.attr("id"))
        });
        tracks.push(CaptionTrack {
            src,
            label: track
                .attr("label")
                .filter(|label| !label.trim().is_empty())
                .unwrap_or("Captions")
                .into(),
            language: track.attr("lang").map(str::to_owned),
            kind: if html.and_then(|option| option.attr("kind")) == Some("subtitles") {
                CaptionKind::Subtitles
            } else {
                CaptionKind::Captions
            },
            default: html.and_then(|option| option.attr("default")) == Some("1")
                && !tracks.iter().any(|track: &CaptionTrack| track.default),
        });
    }
    (placement, tracks)
}

/// Relationship id of the picture, preferring `asvg:svgBlip` so SVG vectors round-trip cleanly
/// instead of falling back to the PNG.
fn image_rel_id(blip: &XmlNode) -> Option<&str> {
    let svg_rid = blip
        .find_descendant("svgBlip")
        .and_then(|s| s.attr("r:embed").or_else(|| s.attr_local("embed")));
    svg_rid.or_else(|| blip.attr("r:embed").or_else(|| blip.attr_local("embed")))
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
    style.picture_drop_shadow = style.box_shadow.take();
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
        "glb"
            | "png"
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
            | "vtt"
    )
    .then_some(ext)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn picture_mask_accepts_cubic_compound_paths_and_rejects_unsupported() {
        let xml = r#"<a:custGeom><a:avLst/><a:gdLst/><a:pathLst><a:path w="200" h="100"><a:moveTo><a:pt x="100" y="0"/></a:moveTo><a:lnTo><a:pt x="200" y="50"/></a:lnTo><a:cubicBezTo><a:pt x="180" y="70"/><a:pt x="120" y="80"/><a:pt x="100" y="100"/></a:cubicBezTo><a:close/></a:path><a:path w="200" h="100"><a:moveTo><a:pt x="40" y="30"/></a:moveTo><a:lnTo><a:pt x="160" y="30"/></a:lnTo><a:lnTo><a:pt x="160" y="70"/></a:lnTo><a:lnTo><a:pt x="40" y="70"/></a:lnTo><a:close/></a:path></a:pathLst></a:custGeom>"#;
        let parse = |xml: &str| picture_mask(&crate::xml_util::parse_xml(xml).unwrap());
        let mask = parse(xml).unwrap();
        assert_eq!(mask.paths.len(), 2);
        assert_eq!(
            mask.path_attribute(),
            "200,100| M 100,0 L 200,50 C 180,70 120,80 100,100 Z| M 40,30 L 160,30 L 160,70 L 40,70 Z"
        );
        assert!(parse(&xml.replace("<a:cubicBezTo>", "<a:unknown/><a:cubicBezTo>")).is_err());
        let guided = xml.replace(
            "<a:gdLst/>",
            "<a:gdLst><a:gd name=\"x\" fmla=\"val 1\"/></a:gdLst>",
        );
        assert_eq!(parse(&guided).unwrap(), mask);
        let custom = crate::xml_util::parse_xml(&guided).unwrap();
        assert_eq!(
            super::super::freeform::parse_native_geometry(&custom)
                .unwrap()
                .unwrap()
                .guides[0]
                .formula,
            "val 1"
        );
        assert!(parse(&xml.replace("x=\"200\" y=\"50\"", "x=\"x1\" y=\"50\"")).is_err());
        assert!(parse(&xml.replace("<a:close/>", "")).is_err());
    }

    #[test]
    fn picture_mask_imports_numeric_elliptical_arc_to_and_rejects_invalid_numbers() {
        let xml = r#"<a:custGeom><a:avLst/><a:gdLst/><a:pathLst><a:path w="200" h="100"><a:moveTo><a:pt x="100" y="0"/></a:moveTo><a:arcTo wR="100" hR="50" stAng="0" swAng="5400000"/><a:lnTo><a:pt x="0" y="50"/></a:lnTo><a:lnTo><a:pt x="0" y="0"/></a:lnTo><a:close/></a:path></a:pathLst></a:custGeom>"#;
        let parse = |xml: &str| picture_mask(&crate::xml_util::parse_xml(xml).unwrap());
        assert_eq!(
            parse(xml).unwrap().path_attribute(),
            "200,100| M 100,0 A 100,50,0,5400000 L 0,50 L 0,0 Z"
        );
        assert!(parse(&xml.replace(" swAng=\"5400000\"", "")).is_err());
        assert!(parse(&xml.replace("swAng=\"5400000\"", "swAng=\"90.5\"")).is_err());
        assert!(parse(&xml.replace("wR=\"100\"", "wR=\"-100\"")).is_err());
        assert!(parse(&xml.replace("swAng=\"5400000\"", "swAng=\"10800000\"")).is_err());
    }

    #[test]
    fn picture_crop_reads_asymmetric_source_rectangle() {
        let rect =
            crate::xml_util::parse_xml(r#"<a:srcRect l="12000" t="5000" r="23000" b="7000"/>"#)
                .unwrap();
        assert_eq!(picture_crop(&rect), Some([0.05, 0.23, 0.07, 0.12]));
        let negative = crate::xml_util::parse_xml(r#"<a:srcRect l="-1000"/>"#).unwrap();
        assert_eq!(picture_crop(&negative), Some([0.0, 0.0, 0.0, -0.01]));
        let excessive = crate::xml_util::parse_xml(r#"<a:srcRect l="60000" r="50000"/>"#).unwrap();
        assert!(picture_crop(&excessive).is_none());
    }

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
