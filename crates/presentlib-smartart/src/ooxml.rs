//! Native 5-part (+ optional `drawingN.xml.rels`) OOXML DrawingML Diagram (`dgm:*` / `dsp:*`) emitter.

use std::collections::HashMap;

use presentlib_ir::units::{pt_to_emu, pt_to_hundredths};
use presentlib_ir::{
    Color, HAlign, RichSpan, SmartArtColorScheme, SmartArtItem, SmartArtKind, SmartArtQuickStyle,
    SmartArtRole, SmartArtSpec, Theme, VAlign,
};

use crate::layout::{DiagramConnector, DiagramGeom, DiagramShape, SmartArtLayoutResult};
use crate::{SmartArtPackage, deterministic_guid, resolve_palette_colors, xml_escape};

struct DrawingRel {
    rid: String,
    rel_type: &'static str,
    target: String,
    external: bool,
}

/// Build all 5 native OOXML SmartArt XML parts (plus optional `drawingN.xml.rels` for images/links).
pub fn build_ooxml_smartart(
    spec: &SmartArtSpec,
    layout: &SmartArtLayoutResult,
    width_pt: f32,
    height_pt: f32,
    drawing_rel_id: &str,
    media_targets: &HashMap<String, String>,
    theme: &Theme,
) -> SmartArtPackage {
    let palette = resolve_palette_colors(theme, &spec.colors);
    let data_xml = build_data_xml(spec, layout, drawing_rel_id, theme);
    let layout_xml = build_layout_xml(spec.kind);
    let colors_xml = build_colors_xml(spec.color_scheme, &palette);
    let quick_style_xml = build_quick_style_xml(spec.quick_style);
    let (drawing_xml, drawing_rels_xml) =
        build_drawing_xml(layout, width_pt, height_pt, media_targets, theme);

    SmartArtPackage {
        data_xml,
        layout_xml,
        colors_xml,
        quick_style_xml,
        drawing_xml,
        drawing_rels_xml,
    }
}

// ---------------------------------------------------------------------------
// 1. ppt/diagrams/dataN.xml
// ---------------------------------------------------------------------------

fn build_data_xml(
    spec: &SmartArtSpec,
    layout: &SmartArtLayoutResult,
    drawing_rel_id: &str,
    theme: &Theme,
) -> String {
    let salt = 0xD0A7_0001u64 ^ (spec.kind as u64).wrapping_mul(0x9E37_79B9);
    let doc_id = deterministic_guid(salt, 1);
    let pres_root_id = deterministic_guid(salt, 2);

    let lo_uri = spec.kind.ooxml_layout_uri();
    let lo_cat = spec.kind.ooxml_category();
    let qs_uri = spec.quick_style.ooxml_style_uri();
    let cs_uri = spec.color_scheme.ooxml_colors_uri();

    let mut pt_lst = String::new();
    let mut cxn_lst = String::new();
    let mut seq = 10u64;
    let mut alloc = || -> String {
        seq += 1;
        deterministic_guid(salt, seq)
    };

    pt_lst.push_str(&format!(
        "    <dgm:pt modelId=\"{doc_id}\" type=\"doc\"><dgm:prSet loTypeId=\"{lo_uri}\" loCatId=\"{lo_cat}\" qsTypeId=\"{qs_uri}\" qsCatId=\"simple\" csTypeId=\"{cs_uri}\" csCatId=\"colorful\"/><dgm:spPr/></dgm:pt>\n"
    ));

    pt_lst.push_str(&format!(
        "    <dgm:pt modelId=\"{pres_root_id}\" type=\"pres\" cxnId=\"{doc_id}\"><dgm:prSet presName=\"diagram\" presStyleCnt=\"{}\"/><dgm:spPr/></dgm:pt>\n",
        spec.items.len().max(1)
    ));

    let c_root = alloc();
    cxn_lst.push_str(&format!(
        "    <dgm:cxn modelId=\"{c_root}\" type=\"presOf\" srcId=\"{doc_id}\" destId=\"{pres_root_id}\" srcOrd=\"0\" destOrd=\"0\" presId=\"{lo_uri}\"/>\n"
    ));

    fn emit_items(
        items: &[SmartArtItem],
        parent_id: &str,
        theme: &Theme,
        pt_lst: &mut String,
        cxn_lst: &mut String,
        alloc: &mut impl FnMut() -> String,
        semantic_ids: &mut Vec<String>,
    ) {
        for (ord, item) in items.iter().enumerate() {
            let node_id = alloc();
            let par_trans_id = alloc();
            let sib_trans_id = alloc();
            let cxn_id = alloc();
            semantic_ids.push(node_id.clone());

            let sp_pr = item_sp_pr(item);
            let tx_xml = item_text_body(item, theme);
            let type_attr = match item.role {
                SmartArtRole::Assistant => " type=\"asst\"",
                SmartArtRole::Node => "",
            };

            pt_lst.push_str(&format!(
                "    <dgm:pt modelId=\"{node_id}\"{type_attr}><dgm:prSet phldrT=\"[Text]\"/>{sp_pr}<dgm:t><a:bodyPr/><a:lstStyle/>{tx_xml}</dgm:t></dgm:pt>\n"
            ));
            pt_lst.push_str(&format!(
                "    <dgm:pt modelId=\"{par_trans_id}\" type=\"parTrans\" cxnId=\"{cxn_id}\"><dgm:prSet/><dgm:spPr/></dgm:pt>\n"
            ));
            pt_lst.push_str(&format!(
                "    <dgm:pt modelId=\"{sib_trans_id}\" type=\"sibTrans\" cxnId=\"{cxn_id}\"><dgm:prSet/><dgm:spPr/></dgm:pt>\n"
            ));

            cxn_lst.push_str(&format!(
                "    <dgm:cxn modelId=\"{cxn_id}\" srcId=\"{parent_id}\" destId=\"{node_id}\" srcOrd=\"{ord}\" destOrd=\"0\" parTransId=\"{par_trans_id}\" sibTransId=\"{sib_trans_id}\"/>\n"
            ));

            if !item.children.is_empty() {
                emit_items(
                    &item.children,
                    &node_id,
                    theme,
                    pt_lst,
                    cxn_lst,
                    alloc,
                    semantic_ids,
                );
            }
        }
    }

    let mut semantic_ids = Vec::new();
    emit_items(
        &spec.items,
        &doc_id,
        theme,
        &mut pt_lst,
        &mut cxn_lst,
        &mut alloc,
        &mut semantic_ids,
    );

    for (idx, sh) in layout.shapes.iter().enumerate() {
        let pres_id = &sh.model_id;
        let fill_hex = sh.fill.to_ooxml_hex();
        pt_lst.push_str(&format!(
            "    <dgm:pt modelId=\"{pres_id}\" type=\"pres\"><dgm:prSet presName=\"node{idx}\" presStyleLbl=\"node0\" presStyleIdx=\"{idx}\" presStyleCnt=\"{}\"/><dgm:spPr><a:solidFill><a:srgbClr val=\"{fill_hex}\"/></a:solidFill></dgm:spPr></dgm:pt>\n",
            layout.shapes.len()
        ));

        let c_par = alloc();
        cxn_lst.push_str(&format!(
            "    <dgm:cxn modelId=\"{c_par}\" type=\"presParOf\" srcId=\"{pres_root_id}\" destId=\"{pres_id}\" srcOrd=\"{idx}\" destOrd=\"0\" presId=\"{lo_uri}\"/>\n"
        ));

        if let Some(sem_id) = semantic_ids.get(idx) {
            let c_bind = alloc();
            cxn_lst.push_str(&format!(
                "    <dgm:cxn modelId=\"{c_bind}\" type=\"presOf\" srcId=\"{sem_id}\" destId=\"{pres_id}\" srcOrd=\"0\" destOrd=\"0\" presId=\"{lo_uri}\"/>\n"
            ));
        }
    }

    format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<dgm:dataModel xmlns:dgm="http://schemas.openxmlformats.org/drawingml/2006/diagram" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main">
  <dgm:ptLst>
{pt_lst}  </dgm:ptLst>
  <dgm:cxnLst>
{cxn_lst}  </dgm:cxnLst>
  <dgm:bg/>
  <dgm:whole/>
  <dgm:extLst>
    <a:ext uri="http://schemas.microsoft.com/office/drawing/2008/diagram">
      <dsp:dataModelExt xmlns:dsp="http://schemas.microsoft.com/office/drawing/2008/diagram" relId="{drawing_rel_id}" minVer="http://schemas.openxmlformats.org/drawingml/2006/diagram"/>
    </a:ext>
  </dgm:extLst>
</dgm:dataModel>
"#
    )
}

fn item_sp_pr(item: &SmartArtItem) -> String {
    if item.fill.is_none() && item.border_color.is_none() {
        return "<dgm:spPr/>".to_string();
    }
    let mut inner = String::new();
    if let Some(c) = item.fill {
        inner.push_str(&format!(
            "<a:solidFill><a:srgbClr val=\"{}\"/></a:solidFill>",
            c.to_ooxml_hex()
        ));
    }
    if let Some(bc) = item.border_color {
        let w = pt_to_emu(item.border_width.unwrap_or(1.0));
        inner.push_str(&format!(
            "<a:ln w=\"{w}\"><a:solidFill><a:srgbClr val=\"{}\"/></a:solidFill></a:ln>",
            bc.to_ooxml_hex()
        ));
    }
    format!("<dgm:spPr>{inner}</dgm:spPr>")
}

fn item_text_body(item: &SmartArtItem, theme: &Theme) -> String {
    let mut out = String::new();
    if !item.title.is_empty() {
        out.push_str("<a:p>");
        for sp in &item.title {
            out.push_str(&emit_simple_run(sp, true, theme));
        }
        out.push_str("</a:p>");
    }
    for para in &item.body {
        out.push_str("<a:p>");
        for sp in para {
            out.push_str(&emit_simple_run(sp, false, theme));
        }
        out.push_str("</a:p>");
    }
    if out.is_empty() {
        out.push_str("<a:p><a:endParaRPr lang=\"en-US\"/></a:p>");
    }
    out
}

fn emit_simple_run(sp: &RichSpan, default_bold: bool, theme: &Theme) -> String {
    if sp.text == "\n" {
        return "<a:br/>".to_string();
    }
    let b = if sp.bold.unwrap_or(default_bold) {
        "1"
    } else {
        "0"
    };
    let i = if sp.italic.unwrap_or(false) { "1" } else { "0" };
    let u = if sp.underline.unwrap_or(false) {
        " u=\"sng\""
    } else {
        ""
    };
    let fill = sp
        .color
        .as_deref()
        .and_then(|c| theme.resolve_color(c))
        .map(|c| {
            format!(
                "<a:solidFill><a:srgbClr val=\"{}\"/></a:solidFill>",
                c.to_ooxml_hex()
            )
        })
        .unwrap_or_default();
    format!(
        "<a:r><a:rPr lang=\"en-US\" b=\"{b}\" i=\"{i}\"{u} dirty=\"0\">{fill}</a:rPr><a:t>{}</a:t></a:r>",
        xml_escape(&sp.text)
    )
}

// ---------------------------------------------------------------------------
// 2. ppt/diagrams/layoutN.xml
// ---------------------------------------------------------------------------

fn build_layout_xml(kind: SmartArtKind) -> String {
    let uri = kind.ooxml_layout_uri();
    let cat = kind.ooxml_category();
    let (alg_type, shape_prst) = match kind {
        SmartArtKind::Chevron => ("lin", "chevron"),
        SmartArtKind::ArrowProcess
        | SmartArtKind::Steps
        | SmartArtKind::Timeline
        | SmartArtKind::HorizontalList
        | SmartArtKind::VerticalList
        | SmartArtKind::AccentList
        | SmartArtKind::Converging
        | SmartArtKind::Equation
        | SmartArtKind::PictureStrips
        | SmartArtKind::CaptionedPictures
        | SmartArtKind::PictureAccent => ("lin", "roundRect"),
        SmartArtKind::OrgChart | SmartArtKind::HorizontalHierarchy => ("hierChild", "roundRect"),
        SmartArtKind::Cycle | SmartArtKind::Radial => ("cycle", "roundRect"),
        SmartArtKind::Matrix | SmartArtKind::TitledMatrix => ("snake", "roundRect"),
        SmartArtKind::Pyramid | SmartArtKind::InvertedPyramid | SmartArtKind::Funnel => {
            ("pyra", "trapezoid")
        }
        SmartArtKind::Venn | SmartArtKind::Target => ("cycle", "ellipse"),
    };

    format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<dgm:layoutDef xmlns:dgm="http://schemas.openxmlformats.org/drawingml/2006/diagram" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" uniqueId="{uri}">
  <dgm:title val="{title}"/>
  <dgm:desc val="presentlib native SmartArt layout"/>
  <dgm:catLst>
    <dgm:cat type="{cat}" pri="1000"/>
  </dgm:catLst>
  <dgm:sampData>
    <dgm:dataModel>
      <dgm:ptLst>
        <dgm:pt modelId="0" type="doc"/>
        <dgm:pt modelId="1"/>
        <dgm:pt modelId="2"/>
        <dgm:pt modelId="3"/>
      </dgm:ptLst>
      <dgm:cxnLst>
        <dgm:cxn modelId="4" srcId="0" destId="1" srcOrd="0" destOrd="0"/>
        <dgm:cxn modelId="5" srcId="0" destId="2" srcOrd="1" destOrd="0"/>
        <dgm:cxn modelId="6" srcId="0" destId="3" srcOrd="2" destOrd="0"/>
      </dgm:cxnLst>
    </dgm:dataModel>
  </dgm:sampData>
  <dgm:styleData>
    <dgm:dataModel>
      <dgm:ptLst><dgm:pt modelId="0" type="doc"/></dgm:ptLst>
      <dgm:cxnLst/>
    </dgm:dataModel>
  </dgm:styleData>
  <dgm:clrData>
    <dgm:dataModel>
      <dgm:ptLst><dgm:pt modelId="0" type="doc"/></dgm:ptLst>
      <dgm:cxnLst/>
    </dgm:dataModel>
  </dgm:clrData>
  <dgm:layoutNode name="diagram">
    <dgm:alg type="{alg_type}"/>
    <dgm:shape/>
    <dgm:presOf/>
    <dgm:constrLst/>
    <dgm:ruleLst/>
    <dgm:forEach name="nodes" axis="ch" ptType="node">
      <dgm:layoutNode name="node" styleLbl="node0">
        <dgm:alg type="tx"/>
        <dgm:shape type="{shape_prst}"/>
        <dgm:presOf axis="self" ptType="node"/>
        <dgm:constrLst/>
        <dgm:ruleLst/>
      </dgm:layoutNode>
    </dgm:forEach>
  </dgm:layoutNode>
</dgm:layoutDef>
"#,
        title = xml_escape(kind.as_str())
    )
}

// ---------------------------------------------------------------------------
// 3. ppt/diagrams/colorsN.xml
// ---------------------------------------------------------------------------

fn build_colors_xml(scheme: SmartArtColorScheme, palette: &[Color]) -> String {
    let mut clr_nodes = String::new();
    if palette.is_empty() {
        clr_nodes.push_str("<a:schemeClr val=\"accent1\"/>");
    } else {
        for c in palette {
            clr_nodes.push_str(&format!("<a:srgbClr val=\"{}\"/>", c.to_ooxml_hex()));
        }
    }
    let uri = scheme.ooxml_colors_uri();
    let meth = match scheme {
        SmartArtColorScheme::AccentGradient | SmartArtColorScheme::Monochrome => "span",
        _ => "repeat",
    };

    format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<dgm:colorsDef xmlns:dgm="http://schemas.openxmlformats.org/drawingml/2006/diagram" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" uniqueId="{uri}">
  <dgm:title val="presentlib Palette"/>
  <dgm:desc val="CSS and theme color palette"/>
  <dgm:catLst>
    <dgm:cat type="colorful" pri="10000"/>
  </dgm:catLst>
  <dgm:styleLbl name="node0">
    <dgm:fillClrLst meth="{meth}">{clr_nodes}</dgm:fillClrLst>
    <dgm:linClrLst meth="repeat"><a:schemeClr val="lt1"/></dgm:linClrLst>
    <dgm:effectClrLst/>
    <dgm:txLinClrLst/>
    <dgm:txFillClrLst meth="repeat"><a:schemeClr val="lt1"/></dgm:txFillClrLst>
    <dgm:txEffectClrLst/>
  </dgm:styleLbl>
</dgm:colorsDef>
"#
    )
}

// ---------------------------------------------------------------------------
// 4. ppt/diagrams/quickStyleN.xml
// ---------------------------------------------------------------------------

fn build_quick_style_xml(quick_style: SmartArtQuickStyle) -> String {
    let uri = quick_style.ooxml_style_uri();
    let effect_idx = match quick_style {
        SmartArtQuickStyle::Flat | SmartArtQuickStyle::Outline => 0,
        SmartArtQuickStyle::Subtle => 1,
        SmartArtQuickStyle::Elevated | SmartArtQuickStyle::Gradient => 2,
    };
    format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<dgm:styleDef xmlns:dgm="http://schemas.openxmlformats.org/drawingml/2006/diagram" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" uniqueId="{uri}">
  <dgm:title val="presentlib QuickStyle"/>
  <dgm:desc val="SmartArt style definition"/>
  <dgm:catLst>
    <dgm:cat type="simple" pri="10100"/>
  </dgm:catLst>
  <dgm:scene3d><a:camera prst="orthographicFront"/><a:lightRig rig="threePt" dir="t"/></dgm:scene3d>
  <dgm:styleLbl name="node0">
    <dgm:scene3d><a:camera prst="orthographicFront"/><a:lightRig rig="threePt" dir="t"/></dgm:scene3d>
    <dgm:sp3d/>
    <dgm:txPr/>
    <dgm:style>
      <a:lnRef idx="0"><a:scrgbClr r="0" g="0" b="0"/></a:lnRef>
      <a:fillRef idx="1"><a:scrgbClr r="0" g="0" b="0"/></a:fillRef>
      <a:effectRef idx="{effect_idx}"><a:scrgbClr r="0" g="0" b="0"/></a:effectRef>
      <a:fontRef idx="minor"><a:schemeClr val="lt1"/></a:fontRef>
    </dgm:style>
  </dgm:styleLbl>
</dgm:styleDef>
"#
    )
}

// ---------------------------------------------------------------------------
// 5. ppt/diagrams/drawingN.xml (+ optional _rels/drawingN.xml.rels)
// ---------------------------------------------------------------------------

fn build_drawing_xml(
    layout: &SmartArtLayoutResult,
    _width_pt: f32,
    _height_pt: f32,
    media_targets: &HashMap<String, String>,
    theme: &Theme,
) -> (String, Option<String>) {
    let mut shapes_xml = String::new();
    let mut rels: Vec<DrawingRel> = Vec::new();
    let mut sp_id = 10u32;

    for conn in &layout.connectors {
        sp_id += 1;
        emit_connector_dsp(sp_id, conn, &mut shapes_xml);
    }

    for sh in &layout.shapes {
        sp_id += 1;
        emit_shape_dsp(sp_id, sh, media_targets, &mut rels, theme, &mut shapes_xml);
        if let Some(ref img) = sh.image
            && let Some(target) = media_targets.get(&img.src)
        {
            sp_id += 1;
            let rid = alloc_rel(
                &mut rels,
                "http://schemas.openxmlformats.org/officeDocument/2006/relationships/image",
                target.clone(),
                false,
            );
            emit_image_dsp(sp_id, img, &rid, &mut shapes_xml);
        }
    }

    let drawing_xml = format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<dsp:drawing xmlns:dgm="http://schemas.openxmlformats.org/drawingml/2006/diagram" xmlns:dsp="http://schemas.microsoft.com/office/drawing/2008/diagram" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships">
  <dsp:spTree>
    <dsp:nvGrpSpPr>
      <dsp:cNvPr id="0" name=""/>
      <dsp:cNvGrpSpPr/>
    </dsp:nvGrpSpPr>
    <dsp:grpSpPr/>
{shapes_xml}  </dsp:spTree>
</dsp:drawing>
"#
    );

    let rels_xml = if rels.is_empty() {
        None
    } else {
        let mut s = String::from(
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
"#,
        );
        for r in &rels {
            let mode = if r.external {
                " TargetMode=\"External\""
            } else {
                ""
            };
            s.push_str(&format!(
                "  <Relationship Id=\"{}\" Type=\"{}\" Target=\"{}\"{mode}/>\n",
                r.rid,
                r.rel_type,
                xml_escape(&r.target)
            ));
        }
        s.push_str("</Relationships>\n");
        Some(s)
    };

    (drawing_xml, rels_xml)
}

fn alloc_rel(
    rels: &mut Vec<DrawingRel>,
    rel_type: &'static str,
    target: String,
    external: bool,
) -> String {
    let rid = format!("rId{}", rels.len() + 1);
    rels.push(DrawingRel {
        rid: rid.clone(),
        rel_type,
        target,
        external,
    });
    rid
}

fn emit_image_dsp(id: u32, img: &crate::layout::DiagramImage, rid: &str, out: &mut String) {
    let x = pt_to_emu(img.x);
    let y = pt_to_emu(img.y);
    let cx = pt_to_emu(img.w.max(4.0));
    let cy = pt_to_emu(img.h.max(4.0));
    let geom = if img.circular {
        "<a:prstGeom prst=\"ellipse\"><a:avLst/></a:prstGeom>".to_string()
    } else if img.radius_pt > 0.5 {
        let min_dim = img.w.min(img.h).max(1.0);
        let adj = ((img.radius_pt / min_dim).clamp(0.0, 0.5) * 100_000.0).round() as i64;
        format!(
            "<a:prstGeom prst=\"roundRect\"><a:avLst><a:gd name=\"adj\" fmla=\"val {adj}\"/></a:avLst></a:prstGeom>"
        )
    } else {
        "<a:prstGeom prst=\"rect\"><a:avLst/></a:prstGeom>".to_string()
    };
    let mid = deterministic_guid(0x111A_6E00, id as u64);
    out.push_str(&format!(
        r#"    <dsp:sp modelId="{mid}">
      <dsp:nvSpPr><dsp:cNvPr id="{id}" name="Picture {id}"/><dsp:cNvSpPr/></dsp:nvSpPr>
      <dsp:spPr>
        <a:xfrm><a:off x="{x}" y="{y}"/><a:ext cx="{cx}" cy="{cy}"/></a:xfrm>
        {geom}
        <a:blipFill rotWithShape="1"><a:blip r:embed="{rid}"/><a:stretch><a:fillRect/></a:stretch></a:blipFill>
        <a:ln><a:noFill/></a:ln>
      </dsp:spPr>
    </dsp:sp>
"#
    ));
}

fn emit_shape_dsp(
    id: u32,
    sh: &DiagramShape,
    _media_targets: &HashMap<String, String>,
    rels: &mut Vec<DrawingRel>,
    theme: &Theme,
    out: &mut String,
) {
    let x = pt_to_emu(sh.x);
    let y = pt_to_emu(sh.y);
    let cx = pt_to_emu(sh.w.max(4.0));
    let cy = pt_to_emu(sh.h.max(4.0));

    let flip_v = matches!(
        sh.geom,
        DiagramGeom::InvertedTriangle | DiagramGeom::InvertedTrapezoid { .. }
    );
    let xfrm_attr = if flip_v { " flipV=\"1\"" } else { "" };

    let geom_xml = match sh.geom {
        DiagramGeom::Rect => "<a:prstGeom prst=\"rect\"><a:avLst/></a:prstGeom>".to_string(),
        DiagramGeom::RoundRect { radius_pt } => {
            let min_dim = sh.w.min(sh.h).max(1.0);
            let adj = ((radius_pt / min_dim).clamp(0.0, 0.5) * 100_000.0).round() as i64;
            format!(
                "<a:prstGeom prst=\"roundRect\"><a:avLst><a:gd name=\"adj\" fmla=\"val {adj}\"/></a:avLst></a:prstGeom>"
            )
        }
        DiagramGeom::Chevron => {
            let tip = (sh.w * 0.14).min(sh.h * 0.45);
            let min_dim = sh.w.min(sh.h).max(1.0);
            let adj = ((tip / min_dim).clamp(0.05, 0.5) * 100_000.0).round() as i64;
            format!(
                "<a:prstGeom prst=\"chevron\"><a:avLst><a:gd name=\"adj\" fmla=\"val {adj}\"/></a:avLst></a:prstGeom>"
            )
        }
        DiagramGeom::HomePlate => {
            let tip = (sh.w * 0.14).min(sh.h * 0.45);
            let min_dim = sh.w.min(sh.h).max(1.0);
            let adj = ((tip / min_dim).clamp(0.05, 0.5) * 100_000.0).round() as i64;
            format!(
                "<a:prstGeom prst=\"homePlate\"><a:avLst><a:gd name=\"adj\" fmla=\"val {adj}\"/></a:avLst></a:prstGeom>"
            )
        }
        DiagramGeom::Ellipse => "<a:prstGeom prst=\"ellipse\"><a:avLst/></a:prstGeom>".to_string(),
        DiagramGeom::Triangle | DiagramGeom::InvertedTriangle => {
            "<a:prstGeom prst=\"triangle\"><a:avLst/></a:prstGeom>".to_string()
        }
        DiagramGeom::Trapezoid { top_inset_ratio } => {
            let adj = (top_inset_ratio.clamp(0.0, 0.45) * 100_000.0).round() as i64;
            format!(
                "<a:prstGeom prst=\"trapezoid\"><a:avLst><a:gd name=\"adj\" fmla=\"val {adj}\"/></a:avLst></a:prstGeom>"
            )
        }
        DiagramGeom::InvertedTrapezoid { bottom_inset_ratio } => {
            let adj = (bottom_inset_ratio.clamp(0.0, 0.45) * 100_000.0).round() as i64;
            format!(
                "<a:prstGeom prst=\"trapezoid\"><a:avLst><a:gd name=\"adj\" fmla=\"val {adj}\"/></a:avLst></a:prstGeom>"
            )
        }
        DiagramGeom::RightArrow => {
            "<a:prstGeom prst=\"rightArrow\"><a:avLst/></a:prstGeom>".to_string()
        }
    };

    let fill_xml = if let Some((c1, c2)) = sh.fill_gradient {
        format!(
            "<a:gradFill><a:gsLst><a:gs pos=\"0\"><a:srgbClr val=\"{}\"/></a:gs><a:gs pos=\"100000\"><a:srgbClr val=\"{}\"/></a:gs></a:gsLst><a:lin ang=\"5400000\" scaled=\"1\"/></a:gradFill>",
            c1.to_ooxml_hex(),
            c2.to_ooxml_hex()
        )
    } else {
        let fill_hex = sh.fill.to_ooxml_hex();
        let alpha_xml = if sh.fill_opacity < 0.999 {
            let a = (sh.fill_opacity.clamp(0.0, 1.0) * 100_000.0).round() as i64;
            format!("<a:alpha val=\"{a}\"/>")
        } else {
            String::new()
        };
        format!("<a:solidFill><a:srgbClr val=\"{fill_hex}\">{alpha_xml}</a:srgbClr></a:solidFill>")
    };

    let ln_xml = if let Some((sc, sw)) = sh.stroke {
        let w_emu = pt_to_emu(sw.max(0.5));
        format!(
            "<a:ln w=\"{w_emu}\"><a:solidFill><a:srgbClr val=\"{}\"/></a:solidFill></a:ln>",
            sc.to_ooxml_hex()
        )
    } else {
        "<a:ln><a:noFill/></a:ln>".to_string()
    };

    let effect_xml = if let Some((dx, dy, blur)) = sh.shadow {
        let dist = pt_to_emu((dx * dx + dy * dy).sqrt().max(1.0));
        let blur_emu = pt_to_emu(blur.max(1.0));
        format!(
            "<a:effectLst><a:outerShdw blurRad=\"{blur_emu}\" dist=\"{dist}\" dir=\"5400000\" algn=\"ctr\" rotWithShape=\"0\"><a:srgbClr val=\"000000\"><a:alpha val=\"22000\"/></a:srgbClr></a:outerShdw></a:effectLst>"
        )
    } else {
        String::new()
    };

    let shape_hlink = if let Some(ref href) = sh.href {
        let rid = alloc_rel(
            rels,
            "http://schemas.openxmlformats.org/officeDocument/2006/relationships/hyperlink",
            href.clone(),
            true,
        );
        format!("<a:hlinkClick r:id=\"{rid}\"/>")
    } else {
        String::new()
    };

    let anchor = match sh.v_align {
        VAlign::Top => "t",
        VAlign::Middle => "ctr",
        VAlign::Bottom => "b",
    };
    let algn = match sh.h_align {
        HAlign::Left => "l",
        HAlign::Center => "ctr",
        HAlign::Right => "r",
        HAlign::Justify => "just",
    };

    // OOXML prst="chevron"/"homePlate" already insets its built-in text box by the arrow tip depth,
    // so only apply a small margin on top rather than double-counting sh.pad_x.
    let (eff_pad_x_l, eff_pad_x_r) = match sh.geom {
        DiagramGeom::Chevron | DiagramGeom::HomePlate => (4.0_f32, 4.0_f32),
        _ => (sh.pad_x, sh.pad_x),
    };
    let l_ins = pt_to_emu((eff_pad_x_l + sh.text_offset_x.max(0.0) * 1.5).max(0.0));
    let r_ins = pt_to_emu((eff_pad_x_r + (-sh.text_offset_x).max(0.0) * 1.5).max(0.0));
    let t_ins = pt_to_emu((sh.pad_y + sh.text_offset_y.max(0.0) * 1.5).max(0.0));
    let b_ins = pt_to_emu((sh.pad_y + (-sh.text_offset_y).max(0.0) * 1.5).max(0.0));

    let mut paras_xml = String::new();
    let has_body = !sh.body.is_empty();
    if !sh.title.is_empty() {
        let sz = pt_to_hundredths(sh.title_size_pt);
        let spc_after = if has_body {
            "<a:spcAft><a:spcPts val=\"300\"/></a:spcAft>"
        } else {
            ""
        };
        paras_xml.push_str(&format!("<a:p><a:pPr algn=\"{algn}\">{spc_after}</a:pPr>"));
        for sp in &sh.title {
            paras_xml.push_str(&emit_dsp_run(
                sp,
                true,
                sz,
                sh.text_color,
                &sh.font_family,
                rels,
                theme,
            ));
        }
        paras_xml.push_str("</a:p>");
    }
    let body_sz = pt_to_hundredths(sh.font_size_pt);
    for para in &sh.body {
        paras_xml.push_str(&format!("<a:p><a:pPr algn=\"{algn}\"/>"));
        for sp in para {
            paras_xml.push_str(&emit_dsp_run(
                sp,
                false,
                body_sz,
                sh.text_color,
                &sh.font_family,
                rels,
                theme,
            ));
        }
        paras_xml.push_str("</a:p>");
    }
    if paras_xml.is_empty() {
        paras_xml.push_str(&format!(
            "<a:p><a:pPr algn=\"{algn}\"/><a:endParaRPr lang=\"en-US\" sz=\"{body_sz}\"/></a:p>"
        ));
    }

    out.push_str(&format!(
        r#"    <dsp:sp modelId="{mid}">
      <dsp:nvSpPr><dsp:cNvPr id="{id}" name="{name}">{shape_hlink}</dsp:cNvPr><dsp:cNvSpPr/></dsp:nvSpPr>
      <dsp:spPr>
        <a:xfrm{xfrm_attr}><a:off x="{x}" y="{y}"/><a:ext cx="{cx}" cy="{cy}"/></a:xfrm>
        {geom_xml}
        {fill_xml}
        {ln_xml}
        {effect_xml}
      </dsp:spPr>
      <dsp:txBody>
        <a:bodyPr wrap="square" lIns="{l_ins}" rIns="{r_ins}" tIns="{t_ins}" bIns="{b_ins}" anchor="{anchor}"/>
        <a:lstStyle/>
        {paras_xml}
      </dsp:txBody>
    </dsp:sp>
"#,
        mid = sh.model_id,
        name = xml_escape(&sh.name),
    ));
}

fn emit_dsp_run(
    sp: &RichSpan,
    default_bold: bool,
    sz: i32,
    default_color: Color,
    font_family: &str,
    rels: &mut Vec<DrawingRel>,
    theme: &Theme,
) -> String {
    if sp.text == "\n" {
        return format!("<a:br><a:rPr lang=\"en-US\" sz=\"{sz}\"/></a:br>");
    }
    let b = if sp.bold.unwrap_or(default_bold) {
        "1"
    } else {
        "0"
    };
    let i = if sp.italic.unwrap_or(false) { "1" } else { "0" };
    let u = if sp.underline.unwrap_or(sp.href.is_some()) {
        " u=\"sng\""
    } else {
        ""
    };
    let clr = sp
        .color
        .as_deref()
        .and_then(|c| theme.resolve_color(c))
        .unwrap_or(default_color);
    let hlink = if let Some(ref href) = sp.href {
        let rid = alloc_rel(
            rels,
            "http://schemas.openxmlformats.org/officeDocument/2006/relationships/hyperlink",
            href.clone(),
            true,
        );
        format!("<a:hlinkClick r:id=\"{rid}\"/>")
    } else {
        String::new()
    };
    format!(
        "<a:r><a:rPr lang=\"en-US\" sz=\"{sz}\" b=\"{b}\" i=\"{i}\"{u} dirty=\"0\"><a:solidFill><a:srgbClr val=\"{}\"/></a:solidFill><a:latin typeface=\"{}\"/>{hlink}</a:rPr><a:t>{}</a:t></a:r>",
        clr.to_ooxml_hex(),
        xml_escape(font_family),
        xml_escape(&sp.text)
    )
}

fn emit_connector_dsp(id: u32, conn: &DiagramConnector, out: &mut String) {
    if conn.points.len() < 2 {
        return;
    }
    let mut min_x = f32::INFINITY;
    let mut min_y = f32::INFINITY;
    let mut max_x = f32::NEG_INFINITY;
    let mut max_y = f32::NEG_INFINITY;
    for &(px, py) in &conn.points {
        min_x = min_x.min(px);
        min_y = min_y.min(py);
        max_x = max_x.max(px);
        max_y = max_y.max(py);
    }
    let bw = (max_x - min_x).max(1.0);
    let bh = (max_y - min_y).max(1.0);
    let x = pt_to_emu(min_x);
    let y = pt_to_emu(min_y);
    let cx = pt_to_emu(bw);
    let cy = pt_to_emu(bh);

    let mut path_cmds = String::new();
    for (idx, &(px, py)) in conn.points.iter().enumerate() {
        let lx = pt_to_emu(px - min_x);
        let ly = pt_to_emu(py - min_y);
        if idx == 0 {
            path_cmds.push_str(&format!(
                "<a:moveTo><a:pt x=\"{lx}\" y=\"{ly}\"/></a:moveTo>"
            ));
        } else {
            path_cmds.push_str(&format!("<a:lnTo><a:pt x=\"{lx}\" y=\"{ly}\"/></a:lnTo>"));
        }
    }

    let w_emu = pt_to_emu(conn.width_pt.max(0.75));
    let tail_end = if conn.arrow_end {
        "<a:tailEnd type=\"triangle\" w=\"med\" len=\"med\"/>"
    } else {
        ""
    };

    out.push_str(&format!(
        r#"    <dsp:sp modelId="{mid}">
      <dsp:nvSpPr><dsp:cNvPr id="{id}" name="Connector"/><dsp:cNvSpPr/></dsp:nvSpPr>
      <dsp:spPr>
        <a:xfrm><a:off x="{x}" y="{y}"/><a:ext cx="{cx}" cy="{cy}"/></a:xfrm>
        <a:custGeom>
          <a:avLst/><a:gdLst/><a:ahLst/><a:cxnLst/>
          <a:rect l="0" t="0" r="r" b="b"/>
          <a:pathLst><a:path w="{cx}" h="{cy}" fill="none">{path_cmds}</a:path></a:pathLst>
        </a:custGeom>
        <a:noFill/>
        <a:ln w="{w_emu}"><a:solidFill><a:srgbClr val="{clr}"/></a:solidFill>{tail_end}</a:ln>
      </dsp:spPr>
    </dsp:sp>
"#,
        mid = conn.model_id,
        clr = conn.color.to_ooxml_hex(),
    ));
}
