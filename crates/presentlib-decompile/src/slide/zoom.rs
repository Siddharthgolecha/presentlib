//! Recovery of editable native PowerPoint Zoom objects.
use presentlib_ir::ZoomKind;

use super::scope::{ParseContext, SlideScope};
use super::transform::GroupTransform;
use super::types::{ElementPayload, ElementStyle, ParsedElement};
use crate::package::ZoomTargets;
use crate::theme::parse_xfrm_rect;
use crate::xml_util::XmlNode;

const SLIDE: &str = "http://schemas.microsoft.com/office/powerpoint/2016/slidezoom";
const SECTION: &str = "http://schemas.microsoft.com/office/powerpoint/2016/sectionzoom";
const SUMMARY: &str = "http://schemas.microsoft.com/office/powerpoint/2016/summaryzoom";

pub(crate) fn known_namespace(uri: &[u8]) -> Option<&'static str> {
    [SLIDE, SECTION, SUMMARY]
        .into_iter()
        .find(|ns| ns.as_bytes() == uri)
}

fn zoom_node(frame: &XmlNode) -> Option<(&XmlNode, ZoomKind, &'static str)> {
    let data = frame.child("graphic")?.child("graphicData")?;
    let (kind, tag, tile) = match data.attr("uri")? {
        SLIDE => (ZoomKind::Slide, "sldZm", "sldZmObj"),
        SECTION => (ZoomKind::Section, "sectionZm", "sectionZmObj"),
        SUMMARY => (ZoomKind::Summary, "summaryZm", "summaryZmObj"),
        _ => return None,
    };
    let zoom = data.child(tag)?;
    (zoom.namespace == data.attr("uri")).then_some((zoom, kind, tile))
}

pub(super) fn is_zoom(frame: &XmlNode) -> bool {
    zoom_node(frame).is_some()
}

pub(super) fn parse_zoom(
    frame: &XmlNode,
    scope: &SlideScope<'_>,
    xform: GroupTransform,
    ctx: &mut ParseContext<'_, '_>,
) -> Option<ParsedElement> {
    let (spid, name) = SlideScope::identity(
        frame
            .child("nvGraphicFramePr")
            .and_then(|props| props.child("cNvPr")),
    );
    let Some(payload) = zoom_payload(frame, ctx.zoom_targets) else {
        scope.warn(ctx, name, "mc:AlternateContent", "Could not recover native Zoom targets or Return to Zoom settings; using the linked thumbnail fallback".into());
        return None;
    };
    let rect = xform.apply_rect(parse_xfrm_rect(frame.child("xfrm")?)?);
    Some(ParsedElement {
        spid,
        name,
        rect,
        style: ElementStyle {
            authored_absolute: true,
            ..Default::default()
        },
        animate: scope.animation_for(spid, ctx),
        payload,
    })
}

fn zoom_payload(frame: &XmlNode, destination: &ZoomTargets) -> Option<ElementPayload> {
    let (zoom, kind, tile_tag) = zoom_node(frame)?;
    let mut targets = Vec::new();
    let mut return_to_zoom = None;
    for tile in zoom.children_named(tile_tag) {
        if tile.namespace != zoom.namespace {
            return None;
        }
        let target = match kind {
            ZoomKind::Slide => destination.slides.get(tile.attr("sldId")?)?.to_string(),
            ZoomKind::Section | ZoomKind::Summary => {
                let id = tile.attr("sectionId")?.to_ascii_lowercase();
                format!("section:{}", destination.sections.get(&id)?)
            }
        };
        let returns = match tile.child("zmPr")?.attr("returnToParent") {
            None | Some("1" | "true") => true,
            Some("0" | "false") => false,
            _ => return None,
        };
        if return_to_zoom
            .replace(returns)
            .is_some_and(|previous| previous != returns)
        {
            return None;
        }
        targets.push(target);
    }
    if kind != ZoomKind::Summary && targets.len() != 1 {
        return None;
    }
    Some(ElementPayload::Zoom {
        kind,
        targets,
        return_to_zoom: return_to_zoom?,
    })
}
