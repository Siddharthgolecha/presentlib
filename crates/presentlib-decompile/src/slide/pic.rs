use presentlib_ir::{ImageFit, MediaKind, ShapeKind};

use super::scope::{ParseContext, SlideScope};
use super::style::{detect_shape_kind, parse_shape_style};
use super::transform::GroupTransform;
use super::types::{ElementPayload, ParsedElement};
use crate::ExtractedAsset;
use crate::package::resolve_rel_target;
use crate::theme::parse_xfrm_rect;
use crate::xml_util::XmlNode;

pub(super) fn parse_pic(
    pic: &XmlNode,
    scope: &SlideScope<'_>,
    xform: GroupTransform,
    ctx: &mut ParseContext<'_, '_>,
) -> Option<ParsedElement> {
    let SlideScope {
        slide_path,
        rels,
        inheritance,
        ..
    } = *scope;
    let nv_pic_pr = pic.child("nvPicPr");
    let cnvpr = nv_pic_pr.and_then(|n| n.child("cNvPr"));
    let (spid, name) = SlideScope::identity(cnvpr);

    let sp_pr = pic.child("spPr")?;
    let raw_rect = sp_pr.child("xfrm").and_then(parse_xfrm_rect)?;
    let rect = xform.apply_rect(raw_rect);

    let extract_asset = |rid: &str, ctx: &mut ParseContext<'_, '_>| -> Option<String> {
        let rel = rels.get(rid)?;
        let media_zip_path = resolve_rel_target(slide_path, &rel.target);
        if let Some(existing) = ctx.asset_map.get(&media_zip_path) {
            return Some(existing.clone());
        }
        let bytes = ctx.pkg.read_bytes(&media_zip_path)?;
        let ext = media_zip_path
            .rsplit_once('.')
            .map(|(_, e)| e.to_ascii_lowercase())
            .unwrap_or_else(|| "png".into());
        let idx = ctx.assets.len() + 1;
        let rel_path = format!("assets/image-{idx:02}.{ext}");
        ctx.assets.push(ExtractedAsset {
            rel_path: rel_path.clone(),
            bytes,
        });
        ctx.asset_map.insert(media_zip_path, rel_path.clone());
        Some(rel_path)
    };

    // Check for video/audio media node in <p:nvPr>
    if let Some(nv_pr) = nv_pic_pr.and_then(|n| n.child("nvPr")) {
        let media_kind = if nv_pr.child("videoFile").is_some() {
            Some(MediaKind::Video)
        } else if nv_pr.child("audioFile").is_some() {
            Some(MediaKind::Audio)
        } else {
            None
        };
        if let Some(kind) = media_kind {
            let media_rid = nv_pr
                .find_descendant("media")
                .and_then(|m| m.attr("r:embed").or_else(|| m.attr("embed")))
                .or_else(|| {
                    nv_pr
                        .child("videoFile")
                        .or_else(|| nv_pr.child("audioFile"))
                        .and_then(|f| f.attr("r:link").or_else(|| f.attr("link")))
                });
            if let Some(mrid) = media_rid
                && let Some(asset_rel_path) = extract_asset(mrid, ctx)
            {
                let poster_rel_path = pic
                    .child("blipFill")
                    .and_then(|bf| bf.child("blip"))
                    .and_then(|b| b.attr("r:embed").or_else(|| b.attr("embed")))
                    .and_then(|prid| extract_asset(prid, ctx));
                let style = parse_shape_style(
                    Some(sp_pr),
                    ctx.theme,
                    inheritance.clr_map_override.as_ref(),
                );
                let animate = scope.animation_for(spid, ctx);
                return Some(ParsedElement {
                    spid,
                    name,
                    rect,
                    style,
                    animate,
                    payload: ElementPayload::Media {
                        kind,
                        asset_rel_path,
                        poster_rel_path,
                    },
                });
            }
        }
    }

    let blip_fill = pic.child("blipFill")?;
    let blip = blip_fill.child("blip")?;
    // Prefer asvg:svgBlip when present so SVG vectors round-trip cleanly instead of PNG fallback.
    let svg_rid = blip
        .find_descendant("svgBlip")
        .and_then(|s| s.attr("r:embed").or_else(|| s.attr("embed")));
    let rid = svg_rid.or_else(|| blip.attr("r:embed").or_else(|| blip.attr("embed")))?;
    let asset_rel_path = match extract_asset(rid, ctx) {
        Some(p) => p,
        None => {
            scope.warn(
                ctx,
                name.clone(),
                "p:pic",
                format!("Missing media part referenced by `{rid}`"),
            );
            return None;
        }
    };

    let fit = if blip_fill
        .child("srcRect")
        .is_some_and(|sr| !sr.attrs.is_empty())
    {
        ImageFit::Cover
    } else {
        ImageFit::Contain
    };

    let mut style = parse_shape_style(
        Some(sp_pr),
        ctx.theme,
        inheritance.clr_map_override.as_ref(),
    );
    let (pic_shape, _) = detect_shape_kind(Some(sp_pr), &mut style, rect);
    if matches!(pic_shape, ShapeKind::Circle | ShapeKind::Ellipse) {
        style.border_radius_pt = rect.width.min(rect.height) * 0.5;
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
            fit,
        },
    })
}
