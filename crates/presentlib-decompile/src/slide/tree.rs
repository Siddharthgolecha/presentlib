use super::connector::parse_cxn_sp;
use super::frame::parse_graphic_frame;
use super::group::parse_grp_sp;
use super::pic::parse_pic;
use super::scope::{ParseContext, SlideScope};
use super::sp::parse_sp;
use super::transform::GroupTransform;
use super::types::ParsedElement;
use crate::xml_util::XmlNode;
use presentlib_ir::links::{format_custom_show_href, parse_custom_show_action};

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
                if let Some(zoom) = child.children_named("Choice").find_map(|branch| {
                    branch
                        .child("graphicFrame")
                        .filter(|frame| super::zoom::is_zoom(frame))
                }) && let Some(parsed) = super::zoom::parse_zoom(zoom, scope, xform, ctx)
                {
                    out.push(parsed);
                    continue;
                }
                if let Some(branch) = child.children_named("Choice").find(|choice| {
                    choice
                        .child("graphicFrame")
                        .is_some_and(super::model3d::is_model_frame)
                }) {
                    let count = out.len();
                    parse_sp_tree_children(branch, scope, xform, ctx, out);
                    if count == out.len()
                        && let Some(fallback) = child.child("Fallback")
                    {
                        parse_sp_tree_children(fallback, scope, xform, ctx, out);
                    }
                    continue;
                }
                let choice = child.child("Choice");
                let chart_choice = choice.filter(|branch| {
                    branch
                        .child("graphicFrame")
                        .and_then(|frame| frame.child("graphic"))
                        .and_then(|graphic| graphic.child("graphicData"))
                        .is_some_and(|data| data.child("chart").is_some())
                });
                if let Some(branch) = chart_choice.or_else(|| child.child("Fallback")).or(choice) {
                    parse_sp_tree_children(branch, scope, xform, ctx, out);
                }
                None
            }
            _ => None,
        };
        let binding = child
            .children_elements()
            .find_map(|nv| nv.child("nvPr")?.child("ph"))
            .map(|ph| {
                if let Some(index) = ph.attr("idx") {
                    format!("idx:{index}")
                } else {
                    ph.attr("type").unwrap_or("idx:0").to_owned()
                }
            });
        if let Some(mut element) = parsed {
            // A one-shape group comes back as its shape, which keeps its own properties.
            if child.local_name == "grpSp"
                && !matches!(element.payload, super::types::ElementPayload::Group { .. })
            {
                out.push(element);
                continue;
            }
            if let Some(props) = child.children_elements().find_map(|nv| nv.child("cNvPr")) {
                apply_non_visual_props(&mut element, props, scope, ctx.custom_show_names);
            }
            element.style.placeholder = binding;
            out.push(element);
        } else if let Some(binding) = binding {
            let name = child
                .children_elements()
                .find_map(|nv| nv.child("cNvPr")?.attr("name"))
                .map(str::to_owned);
            scope.warn(
                ctx,
                name,
                "p:ph",
                format!("placeholder binding omitted ({binding}): shape could not be recovered"),
            );
        }
    }
}

/// Copy alt text, decorative flag, tooltip and link target from `p:cNvPr` onto the element style.
fn apply_non_visual_props(
    element: &mut ParsedElement,
    props: &XmlNode,
    scope: &SlideScope<'_>,
    custom_show_names: &std::collections::HashMap<usize, String>,
) {
    element.style.morph_id = props
        .attr("name")
        .and_then(|name| name.strip_prefix("!!"))
        .filter(|id| !id.is_empty())
        .map(String::from);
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
    element.style.authored_absolute = props
        .child("extLst")
        .into_iter()
        .flat_map(XmlNode::children_elements)
        .any(|ext| {
            ext.attr("uri") == Some("{4C26FD85-7D7E-4C8A-8B3B-CC9F8C1E7AC0}")
                && ext.child("absolute").is_some()
        });
    if let Some(hlink) = props.child("hlinkClick") {
        element.style.tooltip = hlink
            .attr("tooltip")
            .filter(|t| !t.trim().is_empty())
            .map(String::from);
        let custom_show_href = hlink
            .attr("action")
            .and_then(parse_custom_show_action)
            .and_then(|(id, show_and_return)| {
                custom_show_names
                    .get(&id)
                    .map(|name| format_custom_show_href(name, show_and_return))
            });
        if custom_show_href.is_some() {
            element.style.href = custom_show_href;
        } else if let Some(rid) = hlink.attr_local("id")
            && let Some(rel) = scope.rels.get(rid)
        {
            if rel.rel_type.ends_with("/hyperlink")
                && presentlib_ir::security::safe_hyperlink(&rel.target)
            {
                element.style.href = Some(rel.target.clone());
            } else if rel.rel_type.ends_with("/slide")
                && let Some(num) = rel
                    .target
                    .rsplit('/')
                    .next()
                    .and_then(|f| f.strip_prefix("slide"))
                    .and_then(|f| f.strip_suffix(".xml"))
                    .and_then(|n| n.parse::<usize>().ok())
            {
                element.style.href = Some(format!("#slide-{num}"));
            }
        }
    }
}
