//! OOXML slide and `<p:spTree>` shape-tree parser.

use std::collections::HashMap;

use presentlib_ir::{
    Animation, ChartSpec, Color, ImageFit, MediaKind, NoteBlock, Shadow, ShapeKind, SmartArtSpec,
    Transition,
};
use presentlib_layout::Rect;
use presentlib_style::Background;

use crate::animations::{parse_animations, parse_transition};
use crate::chart::parse_chart_space;
use crate::package::{PptxPackage, Relationship, resolve_rel_target};
use crate::smartart::parse_smartart_data;
use crate::table::{ParsedTable, parse_table};
use crate::text::{ParsedTextBody, parse_notes_blocks, parse_text_body};
use crate::theme::{LayoutInheritance, PptxTheme, load_slide_inheritance, parse_xfrm_rect};
use crate::xml_util::XmlNode;
use crate::{DecompileWarning, ElementStats, ExtractedAsset};
use presentlib_ir::units::EMU_PER_PT;

#[derive(Debug, Clone)]
pub struct ElementStyle {
    pub background: Option<Background>,
    pub border_width_pt: f32,
    pub border_color: Option<Color>,
    pub border_style: &'static str,
    pub border_radius_pt: f32,
    pub box_shadow: Option<Shadow>,
    pub opacity: f32,
    pub rotate_deg: f32,
}

impl Default for ElementStyle {
    fn default() -> Self {
        Self {
            background: None,
            border_width_pt: 0.0,
            border_color: None,
            border_style: "solid",
            border_radius_pt: 0.0,
            box_shadow: None,
            opacity: 1.0,
            rotate_deg: 0.0,
        }
    }
}

#[derive(Debug, Clone)]
pub enum ElementPayload {
    Text(ParsedTextBody),
    Shape {
        kind: ShapeKind,
        text: Option<ParsedTextBody>,
    },
    Image {
        asset_rel_path: String,
        fit: ImageFit,
    },
    Media {
        kind: MediaKind,
        asset_rel_path: String,
        poster_rel_path: Option<String>,
    },
    Divider {
        vertical: bool,
        thickness_pt: f32,
    },
    Table(ParsedTable),
    Chart(ChartSpec),
    SmartArt(SmartArtSpec),
    Group {
        children: Vec<ParsedElement>,
    },
}

#[derive(Debug, Clone)]
pub struct ParsedElement {
    pub spid: Option<u32>,
    pub name: Option<String>,
    pub rect: Rect,
    pub style: ElementStyle,
    pub animate: Option<Animation>,
    pub payload: ElementPayload,
}

#[derive(Debug, Clone)]
pub struct ParsedSlide {
    pub index: usize,
    pub name: Option<String>,
    pub notes: Option<String>,
    pub rich_notes: Option<Vec<NoteBlock>>,
    pub background: Option<Background>,
    pub transition: Option<Transition>,
    pub elements: Vec<ParsedElement>,
}

/// Affine 2D transform mapping group-local EMU coordinates into slide pt coordinates.
#[derive(Debug, Clone, Copy)]
struct GroupTransform {
    /// Offset in pt added after scaling
    tx: f32,
    ty: f32,
    /// Scale factors from child coordinate space to slide pt
    sx: f32,
    sy: f32,
    /// Child origin in child coordinate space (pt)
    ch_x: f32,
    ch_y: f32,
}

impl GroupTransform {
    fn identity() -> Self {
        Self {
            tx: 0.0,
            ty: 0.0,
            sx: 1.0,
            sy: 1.0,
            ch_x: 0.0,
            ch_y: 0.0,
        }
    }

    fn apply_rect(&self, r: Rect) -> Rect {
        Rect {
            x: self.tx + (r.x - self.ch_x) * self.sx,
            y: self.ty + (r.y - self.ch_y) * self.sy,
            width: r.width * self.sx,
            height: r.height * self.sy,
        }
    }

    fn compose(&self, grp_xfrm: &XmlNode) -> Option<(Rect, Self)> {
        let off = grp_xfrm.child("off")?;
        let ext = grp_xfrm.child("ext")?;
        let gx = off.attr_i64("x")? as f32 / EMU_PER_PT;
        let gy = off.attr_i64("y")? as f32 / EMU_PER_PT;
        let gw = ext.attr_i64("cx")? as f32 / EMU_PER_PT;
        let gh = ext.attr_i64("cy")? as f32 / EMU_PER_PT;

        let slide_rect = self.apply_rect(Rect {
            x: gx,
            y: gy,
            width: gw,
            height: gh,
        });

        let (ch_x, ch_y, ch_w, ch_h) = match (grp_xfrm.child("chOff"), grp_xfrm.child("chExt")) {
            (Some(co), Some(ce)) => {
                let cx = co.attr_i64("x").unwrap_or(0) as f32 / EMU_PER_PT;
                let cy = co.attr_i64("y").unwrap_or(0) as f32 / EMU_PER_PT;
                let cw = ce.attr_i64("cx").unwrap_or(0) as f32 / EMU_PER_PT;
                let ch = ce.attr_i64("cy").unwrap_or(0) as f32 / EMU_PER_PT;
                (cx, cy, cw, ch)
            }
            _ => (gx, gy, gw, gh),
        };

        let sx = if ch_w.abs() > 1e-3 {
            slide_rect.width / ch_w
        } else {
            1.0
        };
        let sy = if ch_h.abs() > 1e-3 {
            slide_rect.height / ch_h
        } else {
            1.0
        };

        Some((
            slide_rect,
            Self {
                tx: slide_rect.x,
                ty: slide_rect.y,
                sx,
                sy,
                ch_x,
                ch_y,
            },
        ))
    }
}

pub struct ParseContext<'a, 'b> {
    pub pkg: &'a mut PptxPackage<'b>,
    pub theme: &'a PptxTheme,
    pub assets: &'a mut Vec<ExtractedAsset>,
    pub asset_map: &'a mut HashMap<String, String>,
    pub stats: &'a mut ElementStats,
    pub warnings: &'a mut Vec<DecompileWarning>,
}

/// Read-only inputs shared by every element parser of a single slide.
struct SlideScope<'s> {
    slide_index: usize,
    slide_path: &'s str,
    rels: &'s HashMap<String, Relationship>,
    inheritance: &'s LayoutInheritance,
    animations: &'s HashMap<u32, Animation>,
}

impl SlideScope<'_> {
    /// Read `(spid, name)` from a `cNvPr` element.
    fn identity(cnvpr: Option<&XmlNode>) -> (Option<u32>, Option<String>) {
        let spid = cnvpr.and_then(|c| c.attr_i64("id")).map(|v| v as u32);
        let name = cnvpr.and_then(|c| c.attr("name")).map(String::from);
        (spid, name)
    }

    /// Look up the animation for `spid`, counting it in `ctx.stats`.
    fn animation_for(
        &self,
        spid: Option<u32>,
        ctx: &mut ParseContext<'_, '_>,
    ) -> Option<Animation> {
        let animate = spid.and_then(|id| self.animations.get(&id).copied());
        if animate.is_some() {
            ctx.stats.animations += 1;
        }
        animate
    }

    fn warn(
        &self,
        ctx: &mut ParseContext<'_, '_>,
        element: Option<String>,
        ooxml_tag: &str,
        message: String,
    ) {
        ctx.warnings.push(DecompileWarning {
            slide: Some(self.slide_index + 1),
            element,
            ooxml_tag: ooxml_tag.into(),
            message,
        });
    }
}

pub fn parse_slide(
    slide_index: usize,
    slide_path: &str,
    ctx: &mut ParseContext<'_, '_>,
) -> Option<ParsedSlide> {
    let slide_xml = ctx.pkg.read_xml(slide_path).ok()??;
    let rels = ctx.pkg.read_rels_for(slide_path);
    let inheritance = load_slide_inheritance(ctx.pkg, slide_path, &rels, ctx.theme);

    let csld = slide_xml.child("cSld")?;
    let name = csld
        .attr("name")
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(String::from);

    // Slide background: explicit slide bg -> layout/master inherited bg
    let mut background = inheritance.background.clone();
    if let Some(bg) = csld.child("bg") {
        if let Some(bg_pr) = bg.child("bgPr") {
            if let Some(fill) = ctx
                .theme
                .resolve_fill(bg_pr, inheritance.clr_map_override.as_ref())
            {
                background = Some(fill);
            }
        } else if let Some(bg_ref) = bg.child("bgRef")
            && let Some(c) = ctx
                .theme
                .resolve_color_with_map(bg_ref, inheritance.clr_map_override.as_ref())
        {
            background = Some(Background::Solid(c));
        }
    }

    let transition = parse_transition(&slide_xml);
    if transition.is_some() {
        ctx.stats.transitions += 1;
    }
    let animations = parse_animations(&slide_xml);

    // Speaker notes
    let (notes, rich_notes) = extract_notes(ctx.pkg, slide_path, &rels, ctx.theme);

    let mut elements = Vec::new();
    if let Some(sp_tree) = csld.child("spTree") {
        let scope = SlideScope {
            slide_index,
            slide_path,
            rels: &rels,
            inheritance: &inheritance,
            animations: &animations,
        };
        parse_sp_tree_children(
            sp_tree,
            &scope,
            GroupTransform::identity(),
            ctx,
            &mut elements,
        );
    }

    Some(ParsedSlide {
        index: slide_index,
        name,
        notes,
        rich_notes,
        background,
        transition,
        elements,
    })
}

fn extract_notes(
    pkg: &mut PptxPackage<'_>,
    slide_path: &str,
    rels: &HashMap<String, Relationship>,
    theme: &PptxTheme,
) -> (Option<String>, Option<Vec<NoteBlock>>) {
    let Some(notes_path) = rels
        .values()
        .find(|r| r.rel_type.ends_with("/notesSlide"))
        .map(|r| resolve_rel_target(slide_path, &r.target))
    else {
        return (None, None);
    };
    let notes_rels = pkg.read_rels_for(&notes_path);
    let Ok(Some(notes_xml)) = pkg.read_xml(&notes_path) else {
        return (None, None);
    };
    let Some(sp_tree) = notes_xml.child("cSld").and_then(|c| c.child("spTree")) else {
        return (None, None);
    };
    let mut chunks = Vec::new();
    let mut blocks = Vec::new();
    for sp in sp_tree.children_named("sp") {
        let is_body = sp
            .child("nvSpPr")
            .and_then(|n| n.child("nvPr"))
            .and_then(|n| n.child("ph"))
            .and_then(|ph| ph.attr("type"))
            .is_some_and(|t| t == "body");
        if is_body && let Some(tx) = sp.child("txBody") {
            let text = tx.text_content().trim().to_string();
            if !text.is_empty() {
                chunks.push(text);
            }
            blocks.extend(parse_notes_blocks(tx, theme, &notes_rels));
        }
    }
    let plain = if chunks.is_empty() {
        None
    } else {
        Some(chunks.join("\n"))
    };
    let rich = if blocks.is_empty() {
        None
    } else {
        Some(blocks)
    };
    (plain, rich)
}

fn parse_sp_tree_children(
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
        out.extend(parsed);
    }
}

/// Shape rectangle from its own `a:xfrm`, else from the matching layout/master placeholder.
fn resolve_sp_rect(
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

/// Use the theme fill referenced by `p:style/a:fillRef` when `spPr` has no explicit fill.
fn apply_style_ref_fill(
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

fn parse_sp(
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
    apply_style_ref_fill(&mut style, sp, sp_pr, ctx.theme, clr_ovr);

    let is_tx_box = sp
        .child("nvSpPr")
        .and_then(|n| n.child("cNvSpPr"))
        .and_then(|c| c.attr("txBox"))
        .is_some_and(|v| v == "1" || v.eq_ignore_ascii_case("true"));

    let (shape_kind, is_custom_geom) = detect_shape_kind(sp_pr, &mut style, rect);
    if is_custom_geom {
        scope.warn(
            ctx,
            name.clone(),
            "a:custGeom",
            "Custom vector path (<a:custGeom>) approximated as bounding rectangle".into(),
        );
    }

    let parsed_tx = sp
        .child("txBody")
        .map(|tb| parse_text_body(tb, ctx.theme, clr_ovr, rels))
        .filter(|tb| !tb.is_empty());

    let animate = scope.animation_for(spid, ctx);

    let has_visual_box = style.background.is_some() || style.border_width_pt > 0.0;

    // Classify as Divider, pure Text, or Shape
    if shape_kind == ShapeKind::Line {
        let vertical = rect.height > rect.width * 2.0;
        let thickness_pt = if style.border_width_pt > 0.0 {
            style.border_width_pt
        } else {
            rect.width.min(rect.height).max(1.0)
        };
        ctx.stats.shapes += 1;
        return Some(ParsedElement {
            spid,
            name,
            rect,
            style,
            animate,
            payload: ElementPayload::Divider {
                vertical,
                thickness_pt,
            },
        });
    }

    if (is_tx_box || (!has_visual_box && shape_kind == ShapeKind::Rect))
        && let Some(tx) = parsed_tx
    {
        ctx.stats.text_boxes += 1;
        return Some(ParsedElement {
            spid,
            name,
            rect,
            style,
            animate,
            payload: ElementPayload::Text(tx),
        });
    }

    if !has_visual_box && parsed_tx.is_none() {
        // Invisible empty placeholder shape — skip
        return None;
    }

    ctx.stats.shapes += 1;
    Some(ParsedElement {
        spid,
        name,
        rect,
        style,
        animate,
        payload: ElementPayload::Shape {
            kind: shape_kind,
            text: parsed_tx,
        },
    })
}

fn parse_grp_sp(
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

fn parse_pic(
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

fn parse_cxn_sp(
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

fn parse_graphic_frame(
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

fn parse_shape_style(
    sp_pr: Option<&XmlNode>,
    theme: &PptxTheme,
    clr_map_ovr: Option<&HashMap<String, String>>,
) -> ElementStyle {
    let mut style = ElementStyle::default();
    let Some(sp_pr) = sp_pr else {
        return style;
    };

    if let Some(xfrm) = sp_pr.child("xfrm")
        && let Some(rot) = xfrm.attr_f32("rot")
    {
        style.rotate_deg = rot / 60_000.0;
    }

    style.background = theme.resolve_fill(sp_pr, clr_map_ovr);

    if let Some(ln) = sp_pr.child("ln")
        && ln.child("noFill").is_none()
        && let Some(solid) = ln.child("solidFill")
        && let Some(c) = theme.resolve_color_with_map(solid, clr_map_ovr)
    {
        style.border_color = Some(c);
        style.border_width_pt = ln
            .attr_i64("w")
            .map(|w| (w as f32 / EMU_PER_PT).max(0.5))
            .unwrap_or(1.0);
        style.border_style = match ln.child("prstDash").and_then(|d| d.attr("val")) {
            Some("dash") | Some("lgDash") | Some("dashDot") => "dashed",
            Some("sysDot") | Some("dot") => "dotted",
            _ => "solid",
        };
    }

    if let Some(eff) = sp_pr.child("effectLst")
        && let Some(shdw) = eff.child("outerShdw")
    {
        let blur_pt = shdw
            .attr_i64("blurRad")
            .map(|v| v as f32 / EMU_PER_PT)
            .unwrap_or(6.0);
        let dist_pt = shdw
            .attr_i64("dist")
            .map(|v| v as f32 / EMU_PER_PT)
            .unwrap_or(2.0);
        let dir_rad = shdw
            .attr_f32("dir")
            .map(|v| (v / 60_000.0).to_radians())
            .unwrap_or(std::f32::consts::FRAC_PI_2);
        let color = theme
            .resolve_color_with_map(shdw, clr_map_ovr)
            .unwrap_or_else(|| Color::rgba(0, 0, 0, 0.2));
        style.box_shadow = Some(Shadow {
            x: dist_pt * dir_rad.cos(),
            y: dist_pt * dir_rad.sin(),
            blur: blur_pt,
            color,
        });
    }

    style
}

fn detect_shape_kind(
    sp_pr: Option<&XmlNode>,
    style: &mut ElementStyle,
    rect: Rect,
) -> (ShapeKind, bool) {
    let Some(sp_pr) = sp_pr else {
        return (ShapeKind::Rect, false);
    };
    if sp_pr.child("custGeom").is_some() {
        return (ShapeKind::Rect, true);
    }
    let Some(prst_geom) = sp_pr.child("prstGeom") else {
        return (ShapeKind::Rect, false);
    };
    let prst = prst_geom.attr("prst").unwrap_or("rect");
    let kind = match prst {
        "roundRect" | "snip1Rect" | "snip2SameRect" | "round1Rect" | "round2SameRect" => {
            // Compute border-radius from adj if present
            let adj = prst_geom
                .child("avLst")
                .and_then(|av| av.child("gd"))
                .and_then(|gd| gd.attr("fmla"))
                .and_then(|f| f.strip_prefix("val "))
                .and_then(|v| v.trim().parse::<f32>().ok())
                .unwrap_or(16_667.0);
            let min_dim = rect.width.min(rect.height).max(1.0);
            style.border_radius_pt = ((adj / 100_000.0) * min_dim).clamp(0.0, min_dim * 0.5);
            ShapeKind::Rounded
        }
        "ellipse" => {
            if (rect.width - rect.height).abs() <= 1.5 {
                ShapeKind::Circle
            } else {
                ShapeKind::Ellipse
            }
        }
        "chevron" => ShapeKind::Chevron,
        "homePlate" | "pentagon" => ShapeKind::Pentagon,
        "rightArrow" | "leftArrow" | "upArrow" | "downArrow" => ShapeKind::Arrow,
        "triangle" | "rtTriangle" => ShapeKind::Triangle,
        "diamond" => ShapeKind::Diamond,
        "line" | "straightConnector1" => ShapeKind::Line,
        _ => ShapeKind::Rect,
    };
    (kind, false)
}
