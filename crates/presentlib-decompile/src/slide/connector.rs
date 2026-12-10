use super::scope::{ParseContext, SlideScope};
use super::style::parse_shape_style;
use super::transform::GroupTransform;
use super::types::{ElementPayload, ParsedElement};
use crate::theme::parse_xfrm_rect;
use crate::xml_util::XmlNode;

pub(super) fn parse_cxn_sp(
    cxn: &XmlNode,
    scope: &SlideScope<'_>,
    xform: GroupTransform,
    ctx: &mut ParseContext<'_, '_>,
) -> Option<ParsedElement> {
    let inheritance = scope.inheritance;
    let cnvpr = cxn.child("nvCxnSpPr").and_then(|n| n.child("cNvPr"));
    let (spid, name) = SlideScope::identity(cnvpr);

    let sp_pr = cxn.child("spPr")?;
    let raw_rect = sp_pr.child("xfrm").and_then(parse_xfrm_rect)?;
    let rect = xform.apply_rect(raw_rect);

    let style = parse_shape_style(
        Some(sp_pr),
        ctx.theme,
        inheritance.clr_map_override.as_ref(),
    );
    let vertical = rect.height > rect.width * 2.0;
    let thickness_pt = if style.border_width_pt > 0.0 {
        style.border_width_pt
    } else {
        1.0
    };
    let animate = scope.animation_for(spid, ctx);
    ctx.stats.shapes += 1;

    Some(ParsedElement {
        spid,
        name,
        rect,
        style,
        animate,
        payload: ElementPayload::Divider {
            vertical,
            thickness_pt,
        },
    })
}
