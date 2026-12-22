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

    let mut children = Vec::new();
    parse_sp_tree_children(grp, scope, child_xform, ctx, &mut children);
    if children.is_empty() {
        return None;
    }

    let animate = scope.animation_for(spid, ctx);
    // A group of one shape (left over after its other members were deleted) adds nothing:
    // keep the shape, which already has its frame in slide coordinates.
    if children.len() == 1 && (animate.is_none() || children[0].animate.is_none()) {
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
        style: ElementStyle::default(),
        animate,
        payload: ElementPayload::Group { children },
    })
}
