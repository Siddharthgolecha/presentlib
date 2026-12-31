use presentlib_ir::{Animation, Color, ShapeKind};
use presentlib_layout::Rect;

use super::pic::extract_related_part;
use super::scope::{ParseContext, SlideScope};
use super::transform::GroupTransform;
use super::types::{ElementPayload, ElementStyle, ParsedElement};
use crate::chart::parse_chart_space;
use crate::package::resolve_rel_target;
use crate::smartart::{parse_palette, parse_smartart_data};
use crate::table::parse_table;
use crate::theme::parse_xfrm_rect;
use crate::xml_util::XmlNode;

/// Why a `<p:graphicFrame>` produced no payload.
enum FrameFallback {
    /// Drop the element entirely.
    Omitted,
    /// Emit a bordered placeholder box instead.
    Placeholder,
}

type FrameContent = Result<ElementPayload, FrameFallback>;

pub(super) fn parse_graphic_frame(
    gf: &XmlNode,
    scope: &SlideScope<'_>,
    xform: GroupTransform,
    ctx: &mut ParseContext<'_, '_>,
) -> Option<ParsedElement> {
    let cnvpr = gf.child("nvGraphicFramePr").and_then(|n| n.child("cNvPr"));
    let (spid, name) = SlideScope::identity(cnvpr);

    let raw_rect = gf.child("xfrm").and_then(parse_xfrm_rect)?;
    let rect = xform.apply_rect(raw_rect);

    let gdata = gf.child("graphic")?.child("graphicData")?;
    if super::model3d::is_model_frame(gf) {
        return super::model3d::parse(gf, scope, xform, ctx);
    }
    let animate = scope.animation_for(spid, ctx);

    let mut content: FrameContent = Err(FrameFallback::Placeholder);
    if let Some(tbl) = gdata.child("tbl") {
        content = parse_table_frame(tbl, scope, ctx);
    } else {
        if let Some(chart_ref) = gdata.child("chart") {
            content = parse_chart_frame(chart_ref, scope, &name, ctx);
        }
        if matches!(content, Err(FrameFallback::Placeholder))
            && let Some(rel_ids) = gdata.child("relIds")
        {
            content = parse_smartart_frame(rel_ids, scope, &name, ctx);
        }
    }

    match content {
        Ok(payload) => Some(ParsedElement {
            spid,
            name,
            rect,
            style: ElementStyle::default(),
            animate,
            payload,
        }),
        Err(FrameFallback::Omitted) => None,
        Err(FrameFallback::Placeholder) => {
            let uri = gdata.attr("uri").unwrap_or("unknown");
            scope.warn(
                ctx,
                name.clone(),
                "p:graphicFrame",
                format!("Unsupported graphicFrame ({uri}); emitted placeholder box"),
            );
            Some(placeholder_frame(spid, name, rect, animate))
        }
    }
}

fn parse_table_frame(
    tbl: &XmlNode,
    scope: &SlideScope<'_>,
    ctx: &mut ParseContext<'_, '_>,
) -> FrameContent {
    let parsed = parse_table(
        tbl,
        ctx.theme,
        scope.inheritance.clr_map_override.as_ref(),
        scope.rels,
        ctx.custom_show_names,
    );
    ctx.stats.tables += 1;
    Ok(ElementPayload::Table(parsed))
}

/// Native chart: omitted (with a warning) when its part cannot be parsed.
fn parse_chart_frame(
    chart_ref: &XmlNode,
    scope: &SlideScope<'_>,
    name: &Option<String>,
    ctx: &mut ParseContext<'_, '_>,
) -> FrameContent {
    let Some(rel) = chart_ref
        .attr("r:id")
        .or_else(|| chart_ref.attr_local("id"))
        .and_then(|rid| scope.rels.get(rid))
    else {
        return Err(FrameFallback::Placeholder);
    };
    let chart_path = resolve_rel_target(scope.slide_path, &rel.target);
    if let Ok(Some(chart_xml)) = ctx.pkg.read_xml(&chart_path)
        && let Some(mut spec) = parse_chart_space(
            &chart_xml,
            ctx.theme,
            scope.inheritance.clr_map_override.as_ref(),
        )
    {
        if let Some(id) = chart_xml
            .child("userShapes")
            .and_then(|shapes| shapes.attr("r:id"))
        {
            let chart_rels = ctx.pkg.read_rels_for(&chart_path);
            if let Some(rel) = chart_rels.get(id)
                && !rel.external
                && rel.rel_type.ends_with("/chartUserShapes")
                && let Ok(Some(drawing)) = ctx
                    .pkg
                    .read_xml(&resolve_rel_target(&chart_path, &rel.target))
            {
                spec.ref_lines = crate::chart::reference_lines(
                    &drawing,
                    crate::theme::ColorScope {
                        theme: ctx.theme,
                        clr_map_ovr: scope.inheritance.clr_map_override.as_ref(),
                    },
                );
            }
        }
        if !spec.ref_lines.is_empty() {
            spec.plot_area = crate::chart::manual_inner_plot(&chart_xml);
        }
        ctx.stats.charts += 1;
        return Ok(ElementPayload::Chart(spec));
    }
    scope.warn(
        ctx,
        name.clone(),
        "c:chart",
        format!("Could not parse chart part `{chart_path}`; omitted"),
    );
    Err(FrameFallback::Omitted)
}

/// Native SmartArt (`<dgm:relIds r:dm="..."/>`): falls back to the placeholder box when its data
/// part cannot be parsed.
fn parse_smartart_frame(
    rel_ids: &XmlNode,
    scope: &SlideScope<'_>,
    name: &Option<String>,
    ctx: &mut ParseContext<'_, '_>,
) -> FrameContent {
    let Some(rel) = rel_ids
        .attr("r:dm")
        .or_else(|| rel_ids.attr("dm"))
        .and_then(|rid| scope.rels.get(rid))
    else {
        return Err(FrameFallback::Placeholder);
    };
    let data_path = resolve_rel_target(scope.slide_path, &rel.target);
    let mut data_rels = None;
    if let Ok(Some(data_xml)) = ctx.pkg.read_xml(&data_path)
        && let Some((mut spec, missing_pictures)) = parse_smartart_data(
            &data_xml,
            ctx.theme,
            scope.inheritance.clr_map_override.as_ref(),
            |rid| {
                let rel = data_rels
                    .get_or_insert_with(|| ctx.pkg.read_rels_for(&data_path))
                    .get(rid)?;
                (rel.rel_type
                    == "http://schemas.openxmlformats.org/officeDocument/2006/relationships/image")
                    .then(|| extract_related_part(rel, &data_path, ctx, None))
                    .flatten()
            },
        )
    {
        if missing_pictures > 0 {
            scope.warn(
                ctx,
                name.clone(),
                "dgm:pt",
                format!("Could not resolve {missing_pictures} SmartArt picture binding(s) in `{data_path}`; omitted"),
            );
        }
        if let Some(rel) = rel_ids
            .attr("r:cs")
            .or_else(|| rel_ids.attr("cs"))
            .and_then(|rid| scope.rels.get(rid))
            && let Ok(Some(colors)) = ctx
                .pkg
                .read_xml(&resolve_rel_target(scope.slide_path, &rel.target))
        {
            spec.colors = parse_palette(
                &colors,
                crate::theme::ColorScope {
                    theme: ctx.theme,
                    clr_map_ovr: scope.inheritance.clr_map_override.as_ref(),
                },
            );
        }
        ctx.stats.smartart += 1;
        return Ok(ElementPayload::SmartArt(spec));
    }
    scope.warn(
        ctx,
        name.clone(),
        "dgm:relIds",
        format!("Could not parse SmartArt part `{data_path}`; emitted placeholder box"),
    );
    Err(FrameFallback::Placeholder)
}

/// Bordered empty rectangle standing in for a frame that cannot be represented.
fn placeholder_frame(
    spid: Option<u32>,
    name: Option<String>,
    rect: Rect,
    animate: Option<Animation>,
) -> ParsedElement {
    ParsedElement {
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
    }
}
