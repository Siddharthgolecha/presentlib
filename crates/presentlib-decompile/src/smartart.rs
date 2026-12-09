//! OOXML DrawingML Diagram (`ppt/diagrams/dataN.xml`) decompiler.

use std::collections::{HashMap, HashSet};

use presentlib_ir::{
    Color, RichSpan, SmartArtDirection, SmartArtItem, SmartArtKind, SmartArtRole, SmartArtSpec,
};
use presentlib_style::Background;

use crate::theme::PptxTheme;
use crate::xml_util::XmlNode;

/// Parse a `ppt/diagrams/dataN.xml` (`<dgm:dataModel>`) into a `SmartArtSpec`.
pub fn parse_smartart_data(
    root: &XmlNode,
    theme: &PptxTheme,
    clr_map_ovr: Option<&HashMap<String, String>>,
) -> Option<SmartArtSpec> {
    let pt_lst = root.child("ptLst")?;

    let mut doc_id: Option<String> = None;
    let mut kind = SmartArtKind::VerticalList;

    struct RawPt {
        title: Vec<RichSpan>,
        body: Vec<Vec<RichSpan>>,
        role: SmartArtRole,
        fill: Option<Color>,
    }

    let mut semantic_pts: HashMap<String, RawPt> = HashMap::new();
    let mut semantic_order: Vec<String> = Vec::new();

    for pt in pt_lst.children_named("pt") {
        let Some(model_id) = pt.attr("modelId") else {
            continue;
        };
        let pt_type = pt.attr("type").unwrap_or("node");
        match pt_type {
            "doc" => {
                doc_id = Some(model_id.to_string());
                if let Some(pr_set) = pt.child("prSet")
                    && let Some(lo_uri) = pr_set.attr("loTypeId")
                    && let Some(k) = SmartArtKind::from_ooxml_uri(lo_uri)
                {
                    kind = k;
                }
            }
            "node" | "asst" => {
                let mut paras = extract_dgm_paragraphs(pt);
                paras.retain(|p| p.iter().any(|s| !s.text.trim().is_empty()));
                let (title, body) = if paras.is_empty() {
                    (Vec::new(), Vec::new())
                } else {
                    let first = paras.remove(0);
                    (first, paras)
                };
                let fill = pt
                    .child("spPr")
                    .and_then(|sp| theme.resolve_fill(sp, clr_map_ovr))
                    .and_then(|bg| match bg {
                        Background::Solid(c) => Some(c),
                        Background::Gradient(g) => g.stops.first().map(|s| s.color),
                    });

                let role = if pt_type == "asst" {
                    SmartArtRole::Assistant
                } else {
                    SmartArtRole::Node
                };
                semantic_pts.insert(
                    model_id.to_string(),
                    RawPt {
                        title,
                        body,
                        role,
                        fill,
                    },
                );
                semantic_order.push(model_id.to_string());
            }
            _ => {}
        }
    }

    // Build parent -> ordered children adjacency from `<dgm:cxn>` (`type` absent or `"parOf"`).
    let mut children_map: HashMap<String, Vec<(usize, String)>> = HashMap::new();
    if let Some(cxn_lst) = root.child("cxnLst") {
        for cxn in cxn_lst.children_named("cxn") {
            let cxn_type = cxn.attr("type").unwrap_or("parOf");
            if cxn_type != "parOf" {
                continue;
            }
            if let (Some(src), Some(dest)) = (cxn.attr("srcId"), cxn.attr("destId"))
                && semantic_pts.contains_key(dest)
            {
                let ord = cxn
                    .attr("srcOrd")
                    .and_then(|s| s.parse::<usize>().ok())
                    .unwrap_or(usize::MAX);
                children_map
                    .entry(src.to_string())
                    .or_default()
                    .push((ord, dest.to_string()));
            }
        }
    }

    for list in children_map.values_mut() {
        list.sort_by_key(|(ord, _)| *ord);
    }

    fn build_item(
        id: &str,
        semantic_pts: &HashMap<String, RawPt>,
        children_map: &HashMap<String, Vec<(usize, String)>>,
        visited: &mut HashSet<String>,
    ) -> Option<SmartArtItem> {
        if !visited.insert(id.to_string()) {
            return None;
        }
        let raw = semantic_pts.get(id)?;
        let mut children = Vec::new();
        if let Some(ch_list) = children_map.get(id) {
            for (_, cid) in ch_list {
                if let Some(sub) = build_item(cid, semantic_pts, children_map, visited) {
                    children.push(sub);
                }
            }
        }
        let item = SmartArtItem {
            title: raw.title.clone(),
            body: raw.body.clone(),
            children,
            role: raw.role,
            fill: raw.fill,
            ..Default::default()
        };
        if item.is_empty() { None } else { Some(item) }
    }

    let mut visited = HashSet::new();
    let mut items = Vec::new();

    if let Some(ref root_id) = doc_id
        && let Some(top_ids) = children_map.get(root_id)
    {
        for (_, cid) in top_ids {
            if let Some(item) = build_item(cid, &semantic_pts, &children_map, &mut visited) {
                items.push(item);
            }
        }
    }

    // Fallback: if no `doc` parOf edges matched, emit remaining non-empty semantic nodes flat
    if items.is_empty() {
        for id in &semantic_order {
            if let Some(item) = build_item(id, &semantic_pts, &children_map, &mut visited) {
                items.push(item);
            }
        }
    }

    if items.is_empty() {
        return None;
    }

    Some(SmartArtSpec {
        kind,
        direction: SmartArtDirection::Ltr,
        items,
        ..Default::default()
    })
}

fn extract_dgm_paragraphs(pt: &XmlNode) -> Vec<Vec<RichSpan>> {
    let Some(tx) = pt.child("t") else {
        return Vec::new();
    };
    let mut paras = Vec::new();
    for p in tx.children_named("p") {
        let mut spans = Vec::new();
        for ch in p.children_elements() {
            match ch.local_name.as_str() {
                "r" => {
                    let text = ch.child("t").map(|t| t.text_content()).unwrap_or_default();
                    if text.is_empty() {
                        continue;
                    }
                    let rpr = ch.child("rPr");
                    let bold = rpr
                        .and_then(|r| r.attr("b"))
                        .map(|v| v == "1" || v.eq_ignore_ascii_case("true"));
                    let italic = rpr
                        .and_then(|r| r.attr("i"))
                        .map(|v| v == "1" || v.eq_ignore_ascii_case("true"));
                    let underline = rpr
                        .and_then(|r| r.attr("u"))
                        .map(|v| !v.eq_ignore_ascii_case("none"));
                    let mut sp = RichSpan::plain(text);
                    sp.bold = bold;
                    sp.italic = italic;
                    sp.underline = underline;
                    spans.push(sp);
                }
                "br" => spans.push(RichSpan::plain("\n")),
                _ => {}
            }
        }
        if !spans.is_empty() {
            paras.push(spans);
        }
    }
    paras
}
