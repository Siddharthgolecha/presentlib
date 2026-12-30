use presentlib_ir::units::OOXML_ANGLE_UNITS_PER_DEG;

use super::scope::{ParseContext, SlideScope};
use super::transform::GroupTransform;
use super::tree::parse_sp_tree_children;
use super::types::{ElementPayload, ElementStyle, ParsedElement};
use crate::xml_util::XmlNode;

pub(super) fn parse_grp_sp(
    grp: &XmlNode,
    scope: &SlideScope<'_>,
    xform: GroupTransform,
    ctx: &mut ParseContext<'_, '_>,
) -> Option<ParsedElement> {
    let cnvpr = grp.child("nvGrpSpPr").and_then(|n| n.child("cNvPr"));
    let (spid, name) = SlideScope::identity(cnvpr);

    let grp_xfrm = grp.child("grpSpPr").and_then(|p| p.child("xfrm"))?;
    let (rect, child_xform) = xform.compose(grp_xfrm)?;
    let rotate_deg = grp_xfrm.attr_f32("rot").unwrap_or_default() / OOXML_ANGLE_UNITS_PER_DEG;
    let flipped = ["flipH", "flipV"]
        .iter()
        .any(|key| matches!(grp_xfrm.attr(key), Some("1" | "true")));
    if flipped || (rotate_deg != 0.0 && xform.has_nonuniform_scale()) {
        scope.warn(
            ctx,
            name.clone(),
            "p:grpSpPr",
            "A flipped group or a rotated group within a non-uniformly scaled group may change on rebuild".into(),
        );
    }

    let mut children = Vec::new();
    parse_sp_tree_children(grp, scope, child_xform, ctx, &mut children);
    if children.is_empty() {
        return None;
    }

    let animate = scope.animation_for(spid, ctx);
    // A group of one shape (left over after its other members were deleted) adds nothing:
    // keep the shape, which already has its frame in slide coordinates.
    if children.len() == 1
        && rotate_deg == 0.0
        && (animate.is_none() || children[0].animate.is_none())
    {
        let mut only = children.remove(0);
        if only.animate.is_none() {
            only.animate = animate;
        }
        return Some(only);
    }
    ctx.stats.groups += 1;

    Some(ParsedElement {
        spid,
        name,
        rect,
        style: ElementStyle {
            rotate_deg,
            ..Default::default()
        },
        animate,
        payload: ElementPayload::Group { children },
    })
}
