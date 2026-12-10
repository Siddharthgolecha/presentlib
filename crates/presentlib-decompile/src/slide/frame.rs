use presentlib_ir::{Color, ShapeKind};

use super::scope::{ParseContext, SlideScope};
use super::transform::GroupTransform;
use super::types::{ElementPayload, ElementStyle, ParsedElement};
use crate::chart::parse_chart_space;
use crate::package::resolve_rel_target;
use crate::smartart::parse_smartart_data;
use crate::table::parse_table;
use crate::theme::parse_xfrm_rect;
use crate::xml_util::XmlNode;

pub(super) fn parse_graphic_frame(
    gf: &XmlNode,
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
    let cnvpr = gf.child("nvGraphicFramePr").and_then(|n| n.child("cNvPr"));
    let (spid, name) = SlideScope::identity(cnvpr);

    let raw_rect = gf.child("xfrm").and_then(parse_xfrm_rect)?;
    let rect = xform.apply_rect(raw_rect);

    let gdata = gf.child("graphic")?.child("graphicData")?;
    let animate = scope.animation_for(spid, ctx);

    // 1. Native table
    if let Some(tbl) = gdata.child("tbl") {
        let parsed = parse_table(tbl, ctx.theme, inheritance.clr_map_override.as_ref(), rels);
        ctx.stats.tables += 1;
        return Some(ParsedElement {
            spid,
            name,
            rect,
            style: ElementStyle::default(),
            animate,
            payload: ElementPayload::Table(parsed),
        });
    }

    // 2. Native chart
    if let Some(chart_ref) = gdata.child("chart")
        && let Some(rid) = chart_ref.attr("r:id").or_else(|| chart_ref.attr("id"))
        && let Some(rel) = rels.get(rid)
    {
        let chart_path = resolve_rel_target(slide_path, &rel.target);
        if let Ok(Some(chart_xml)) = ctx.pkg.read_xml(&chart_path)
            && let Some(spec) =
                parse_chart_space(&chart_xml, ctx.theme, inheritance.clr_map_override.as_ref())
        {
            ctx.stats.charts += 1;
            return Some(ParsedElement {
                spid,
                name,
                rect,
                style: ElementStyle::default(),
                animate,
                payload: ElementPayload::Chart(spec),
            });
        }
        scope.warn(
            ctx,
            name.clone(),
            "c:chart",
            format!("Could not parse chart part `{chart_path}`; omitted"),
        );
        return None;
    }

    // 3. Native SmartArt (`<dgm:relIds r:dm="..."/>`)
    if let Some(rel_ids) = gdata.child("relIds")
        && let Some(dm_rid) = rel_ids.attr("r:dm").or_else(|| rel_ids.attr("dm"))
        && let Some(rel) = rels.get(dm_rid)
    {
        let data_path = resolve_rel_target(slide_path, &rel.target);
        if let Ok(Some(data_xml)) = ctx.pkg.read_xml(&data_path)
            && let Some(spec) =
                parse_smartart_data(&data_xml, ctx.theme, inheritance.clr_map_override.as_ref())
        {
            ctx.stats.smartart += 1;
            return Some(ParsedElement {
                spid,
                name,
                rect,
                style: ElementStyle::default(),
                animate,
                payload: ElementPayload::SmartArt(spec),
            });
        }
        scope.warn(
            ctx,
            name.clone(),
            "dgm:relIds",
            format!("Could not parse SmartArt part `{data_path}`; emitted placeholder box"),
        );
    }

    // 4. OLE / other graphicData
    let uri = gdata.attr("uri").unwrap_or("unknown");
    scope.warn(
        ctx,
        name.clone(),
        "p:graphicFrame",
        format!("Unsupported graphicFrame ({uri}); emitted placeholder box"),
    );
    Some(ParsedElement {
        spid,
        name,
        rect,
        style: ElementStyle {
            border_width_pt: 1.0,
            border_color: Some(Color::rgb(200, 200, 200)),
            ..Default::default()
        },
        animate,
        payload: ElementPayload::Shape {
            kind: ShapeKind::Rect,
            text: None,
        },
    })
}
