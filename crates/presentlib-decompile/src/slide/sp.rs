use std::collections::HashMap;

use presentlib_ir::{Animation, ShapeKind, freeform::FreeformGeometry};
use presentlib_layout::Rect;
use presentlib_style::Background;

use super::scope::{ParseContext, SlideScope};
use super::style::{detect_shape_kind, parse_shape_style};
use super::transform::GroupTransform;
use super::types::{ElementPayload, ElementStyle, ParsedElement};
use crate::text::{ListBullets, parse_text_body_inheriting};
use crate::theme::{LayoutInheritance, PptxTheme, parse_xfrm_rect};
use crate::xml_util::XmlNode;

/// Shape rectangle from its own `a:xfrm`, else from the matching layout/master placeholder.
pub(super) fn resolve_sp_rect(
    sp: &XmlNode,
    sp_pr: Option<&XmlNode>,
    inheritance: &LayoutInheritance,
) -> Option<Rect> {
    sp_pr
        .and_then(|p| p.child("xfrm"))
        .and_then(parse_xfrm_rect)
        .or_else(|| {
            let ph = sp
                .child("nvSpPr")
                .and_then(|n| n.child("nvPr"))
                .and_then(|n| n.child("ph"))?;
            let ph_type = ph.attr("type").unwrap_or("").to_string();
            let ph_idx = ph.attr("idx").unwrap_or("").to_string();
            inheritance
                .placeholders
                .get(&(ph_type.clone(), ph_idx))
                .or_else(|| inheritance.placeholders.get(&(ph_type, String::new())))
                .and_then(|info| info.rect)
        })
}

/// The bullets a placeholder shape inherits from its layout and master placeholder; none for
/// other shapes.
fn inherited_bullets(sp: &XmlNode, inheritance: &LayoutInheritance) -> ListBullets {
    let Some(ph) = sp
        .child("nvSpPr")
        .and_then(|n| n.child("nvPr"))
        .and_then(|n| n.child("ph"))
    else {
        return ListBullets::default();
    };
    let ph_type = ph.attr("type").unwrap_or("").to_string();
    let ph_idx = ph.attr("idx").unwrap_or("").to_string();
    inheritance
        .placeholders
        .get(&(ph_type.clone(), ph_idx))
        .or_else(|| inheritance.placeholders.get(&(ph_type, String::new())))
        .map(|info| info.bullets)
        .unwrap_or_default()
}

/// Use the theme fill referenced by `p:style/a:fillRef` when `spPr` has no explicit fill.
pub(super) fn apply_style_ref_fill(
    style: &mut ElementStyle,
    sp: &XmlNode,
    sp_pr: Option<&XmlNode>,
    theme: &PptxTheme,
    clr_ovr: Option<&HashMap<String, String>>,
) {
    if style.background.is_none()
        && sp_pr.is_none_or(|p| p.child("noFill").is_none())
        && let Some(p_style) = sp.child("style")
        && let Some(fill_ref) = p_style.child("fillRef")
        && fill_ref.attr_i64("idx").unwrap_or(0) > 0
        && let Some(c) = theme.resolve_color_with_map(fill_ref, clr_ovr)
    {
        style.background = Some(Background::Solid(c));
    }
}

/// Identity, geometry, style and animation of a shape before its payload kind is decided.
struct SpBase {
    spid: Option<u32>,
    name: Option<String>,
    rect: Rect,
    style: ElementStyle,
    animate: Option<Animation>,
}

impl SpBase {
    fn into_element(self, payload: ElementPayload) -> ParsedElement {
        ParsedElement {
            spid: self.spid,
            name: self.name,
            rect: self.rect,
            style: self.style,
            animate: self.animate,
            payload,
        }
    }

    /// A line shape becomes a divider whose thickness comes from its border or its short side.
    fn divider_payload(&self) -> ElementPayload {
        let rect = self.rect;
        let thickness_pt = if self.style.border_width_pt > 0.0 {
            self.style.border_width_pt
        } else {
            rect.width.min(rect.height).max(1.0)
        };
        ElementPayload::Divider {
            vertical: rect.height > rect.width * 2.0,
            thickness_pt,
        }
    }
}

/// Whether `<p:cNvSpPr txBox>` marks the shape as a text box.
fn is_text_box(sp: &XmlNode) -> bool {
    sp.child("nvSpPr")
        .and_then(|n| n.child("cNvSpPr"))
        .and_then(|c| c.attr("txBox"))
        .is_some_and(|v| v == "1" || v.eq_ignore_ascii_case("true"))
}

fn recover_freeform(
    properties: Option<&XmlNode>,
    rect: Rect,
    name: Option<&str>,
    scope: &SlideScope<'_>,
    ctx: &mut ParseContext<'_, '_>,
) -> (
    Option<Box<FreeformGeometry>>,
    Option<Box<presentlib_ir::freeform::NativeGeometryMetadata>>,
) {
    let custom = properties.and_then(|properties| properties.child("custGeom"));
    let geometry = custom.and_then(|custom| super::freeform::parse_geometry(custom, rect));
    if geometry.is_none() {
        scope.warn(
            ctx,
            name.map(str::to_owned),
            "a:custGeom",
            "Custom vector path (<a:custGeom>) approximated as bounding rectangle".into(),
        );
    }
    let native_geometry = if geometry.is_some() {
        custom.and_then(|custom| recover_geometry_metadata(custom, name, scope, ctx))
    } else {
        None
    };
    (geometry.map(Box::new), native_geometry)
}

fn recover_geometry_metadata(
    custom: &XmlNode,
    name: Option<&str>,
    scope: &SlideScope<'_>,
    ctx: &mut ParseContext<'_, '_>,
) -> Option<Box<presentlib_ir::freeform::NativeGeometryMetadata>> {
    match super::freeform::parse_native_geometry(custom) {
        Ok(metadata) => metadata.map(Box::new),
        Err(reason) => {
            scope.warn(ctx, name.map(str::to_owned), "a:custGeom", format!(
                "Custom shape optional metadata was not preserved: {reason}; its valid path geometry was retained"
            ));
            None
        }
    }
}

#[allow(clippy::too_many_lines)]
pub(super) fn parse_sp(
    sp: &XmlNode,
    scope: &SlideScope<'_>,
    xform: GroupTransform,
    ctx: &mut ParseContext<'_, '_>,
) -> Option<ParsedElement> {
    let SlideScope {
        rels, inheritance, ..
    } = *scope;
    let cnvpr = sp.child("nvSpPr").and_then(|n| n.child("cNvPr"));
    let (spid, name) = SlideScope::identity(cnvpr);

    let sp_pr = sp.child("spPr");
    let raw_rect = resolve_sp_rect(sp, sp_pr, inheritance)?;
    let rect = xform.apply_rect(raw_rect);
    if rect.width <= 0.1 && rect.height <= 0.1 {
        return None;
    }

    let clr_ovr = inheritance.clr_map_override.as_ref();
    let mut style = parse_shape_style(sp_pr, ctx.theme, clr_ovr);
    if let Some(fill) = sp_pr.and_then(|pr| pr.child("blipFill")) {
        style.background_image = super::pic::shape_background_image(fill, scope, ctx);
        if style.background_image.is_none() {
            scope.warn(
                ctx,
                name.clone(),
                "a:blipFill",
                "Could not recover the shape's background image".into(),
            );
        }
        if let Some(alpha) = fill
            .child("blip")
            .and_then(|blip| blip.child("alphaModFix"))
            .and_then(|alpha| alpha.attr_f32("amt"))
        {
            style.opacity = (alpha / 100_000.0).clamp(0.0, 1.0);
        }
    }
    apply_style_ref_fill(&mut style, sp, sp_pr, ctx.theme, clr_ovr);

    if name
        .as_deref()
        .is_some_and(|name| name == "connector" || name.starts_with("!!"))
        && let Some(connector) =
            sp_pr.and_then(|properties| super::connector::parse_custom_route(properties, rect))
    {
        ctx.stats.shapes += 1;
        return Some(ParsedElement {
            spid,
            name,
            rect,
            style,
            animate: scope.animation_for(spid, ctx),
            payload: ElementPayload::Connector(connector),
        });
    }

    let (shape_kind, is_custom_geom) = detect_shape_kind(sp_pr, &mut style, rect);
    if is_custom_geom {
        (style.freeform, style.native_geometry) =
            recover_freeform(sp_pr, rect, name.as_deref(), scope, ctx);
    } else if let Some(custom) = sp_pr.and_then(|properties| properties.child("custGeom")) {
        style.freeform = super::freeform::parse_geometry(custom, rect).map(Box::new);
        style.native_geometry = recover_geometry_metadata(custom, name.as_deref(), scope, ctx);
    }

    let parsed_tx = sp
        .child("txBody")
        .map(|tb| {
            let bullets = inherited_bullets(sp, inheritance);
            parse_text_body_inheriting(
                tb,
                ctx.theme,
                clr_ovr,
                rels,
                &bullets,
                ctx.custom_show_names,
            )
        })
        .filter(|tb| !tb.is_empty());
    if parsed_tx.as_ref().is_some_and(|tx| tx.unsupported_math) {
        scope.warn(
            ctx,
            name.clone(),
            "m:oMath",
            "Unsupported Office Math structure; editable equation could not be recovered".into(),
        );
    }
    if parsed_tx
        .as_ref()
        .is_some_and(|tx| tx.native_controls.incomplete)
    {
        scope.warn(
            ctx,
            name.clone(),
            "p:txBody",
            "Some paragraph or text-body settings cannot be represented together in one HTML element".into(),
        );
    }
    if parsed_tx.as_ref().is_some_and(|tx| {
        tx.native_controls
            .attrs
            .iter()
            .any(|(name, _)| *name == "text-warp")
    }) {
        scope.warn(
            ctx,
            name.clone(),
            "a:prstTxWarp",
            "Editable PowerPoint text warp is preserved; SVG previews do not warp text".into(),
        );
    }

    let animate = scope.animation_for(spid, ctx);
    let has_visual_box = style.background.is_some()
        || style.background_image.is_some()
        || style.border_width_pt > 0.0;
    let base = SpBase {
        spid,
        name,
        rect,
        style,
        animate,
    };

    // Classify as Divider, pure Text, or Shape
    if shape_kind == ShapeKind::Line {
        ctx.stats.shapes += 1;
        let payload = base.divider_payload();
        return Some(base.into_element(payload));
    }

    if (is_text_box(sp)
        || parsed_tx.as_ref().is_some_and(|tx| tx.display_math)
        || (!has_visual_box && shape_kind == ShapeKind::Rect && base.style.freeform.is_none()))
        && let Some(tx) = parsed_tx
    {
        ctx.stats.text_boxes += 1;
        return Some(base.into_element(ElementPayload::Text(tx)));
    }

    let is_connector_target = spid.is_some_and(|id| scope.connector_targets.contains(&id));
    if !has_visual_box
        && parsed_tx.is_none()
        && !is_connector_target
        && base.style.freeform.is_none()
    {
        // Invisible empty placeholder shape — skip
        return None;
    }

    ctx.stats.shapes += 1;
    Some(base.into_element(ElementPayload::Shape {
        kind: shape_kind,
        text: parsed_tx,
    }))
}
