use super::connector::parse_cxn_sp;
use super::frame::parse_graphic_frame;
use super::group::parse_grp_sp;
use super::pic::parse_pic;
use super::scope::{ParseContext, SlideScope};
use super::sp::parse_sp;
use super::transform::GroupTransform;
use super::types::ParsedElement;
use crate::xml_util::XmlNode;

pub(super) fn parse_sp_tree_children(
    container: &XmlNode,
    scope: &SlideScope<'_>,
    xform: GroupTransform,
    ctx: &mut ParseContext<'_, '_>,
    out: &mut Vec<ParsedElement>,
) {
    for child in container.children_elements() {
        let parsed = match child.local_name.as_str() {
            "sp" => parse_sp(child, scope, xform, ctx),
            "grpSp" => parse_grp_sp(child, scope, xform, ctx),
            "pic" => parse_pic(child, scope, xform, ctx),
            "cxnSp" => parse_cxn_sp(child, scope, xform, ctx),
            "graphicFrame" => parse_graphic_frame(child, scope, xform, ctx),
            "AlternateContent" => {
                // Prefer <mc:Fallback> for widest OOXML compatibility, else <mc:Choice>
                if let Some(branch) = child.child("Fallback").or_else(|| child.child("Choice")) {
                    parse_sp_tree_children(branch, scope, xform, ctx, out);
                }
                None
            }
            _ => None,
        };
        if let Some(mut element) = parsed {
            if let Some(props) = child.children_elements().find_map(|nv| nv.child("cNvPr")) {
                element.style.alt = props
                    .attr("descr")
                    .filter(|alt| !alt.trim().is_empty())
                    .map(String::from);
                element.style.decorative = props
                    .child("extLst")
                    .into_iter()
                    .flat_map(XmlNode::children_elements)
                    .filter_map(|ext| ext.child("decorative"))
                    .any(|decorative| matches!(decorative.attr("val"), Some("1" | "true")));
            }
            out.push(element);
        }
    }
}
