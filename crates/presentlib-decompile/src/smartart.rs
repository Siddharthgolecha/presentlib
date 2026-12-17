//! OOXML DrawingML Diagram (`ppt/diagrams/dataN.xml`) decompiler.

use std::collections::{HashMap, HashSet};

use presentlib_ir::smartart::SMARTART_LAYOUT_TEXT_PREFIX;
use presentlib_ir::{
    Color, RichSpan, SmartArtDirection, SmartArtItem, SmartArtKind, SmartArtRole, SmartArtSpec,
};
use presentlib_style::Background;

use crate::theme::PptxTheme;
use crate::xml_util::XmlNode;

/// A semantic (`node` / `asst`) point of the data model, before tree assembly.
struct RawPt {
    title: Vec<RichSpan>,
    body: Vec<Vec<RichSpan>>,
    role: SmartArtRole,
    fill: Option<Color>,
}

/// Parent id -> child ids ordered by `srcOrd`.
type ChildrenMap = HashMap<String, Vec<String>>;

/// Semantic points keyed by model id, plus their document order.
struct SemanticPoints {
    by_id: HashMap<String, RawPt>,
    order: Vec<String>,
    x_axis: Option<String>,
    y_axis: Option<String>,
}

/// Parse a `ppt/diagrams/dataN.xml` (`<dgm:dataModel>`) into a `SmartArtSpec`.
pub fn parse_smartart_data(
    root: &XmlNode,
    theme: &PptxTheme,
    clr_map_ovr: Option<&HashMap<String, String>>,
) -> Option<SmartArtSpec> {
    let pt_lst = root.child("ptLst")?;
    let (doc_id, kind) = find_doc_point(pt_lst);
    let points = collect_semantic_points(pt_lst, theme, clr_map_ovr);
    let children_map = build_children_map(root, &points);

    let mut tree = ItemTree {
        points: &points,
        children_map: &children_map,
        visited: HashSet::new(),
    };
    let mut items = Vec::new();
    if let Some(top_ids) = doc_id.as_ref().and_then(|id| children_map.get(id)) {
        tree.push_items(top_ids, 0, &mut items);
    }
    // Fallback: if no `doc` parOf edges matched, emit remaining non-empty semantic nodes flat.
    if items.is_empty() {
        tree.push_items(&points.order, 0, &mut items);
    }
    if items.is_empty() {
        return None;
    }

    Some(SmartArtSpec {
        kind,
        direction: SmartArtDirection::Ltr,
        x_axis: points.x_axis,
        y_axis: points.y_axis,
        items,
        ..Default::default()
    })
}

/// The `doc` point's id and the SmartArt kind declared by its layout URI.
fn find_doc_point(pt_lst: &XmlNode) -> (Option<String>, SmartArtKind) {
    let mut doc_id = None;
    let mut kind = SmartArtKind::VerticalList;
    for pt in pt_lst.children_named("pt") {
        let Some(model_id) = pt.attr("modelId") else {
            continue;
        };
        if pt.attr("type") != Some("doc") {
            continue;
        }
        doc_id = Some(model_id.to_string());
        if let Some(k) = pt
            .child("prSet")
            .and_then(|pr_set| pr_set.attr("loTypeId"))
            .and_then(SmartArtKind::from_ooxml_uri)
        {
            kind = k;
        }
    }
    (doc_id, kind)
}

fn collect_semantic_points(
    pt_lst: &XmlNode,
    theme: &PptxTheme,
    clr_map_ovr: Option<&HashMap<String, String>>,
) -> SemanticPoints {
    let mut points = SemanticPoints {
        by_id: HashMap::new(),
        order: Vec::new(),
        x_axis: None,
        y_axis: None,
    };
    for pt in pt_lst.children_named("pt") {
        let Some(model_id) = pt.attr("modelId") else {
            continue;
        };
        let role = match pt.attr("type").unwrap_or("node") {
            "node" => SmartArtRole::Node,
            "asst" => SmartArtRole::Assistant,
            _ => continue,
        };
        let mut paras = extract_dgm_paragraphs(pt);
        if let Some(name) = pt
            .child("prSet")
            .and_then(|props| props.attr("presName"))
            .and_then(|name| name.strip_prefix(SMARTART_LAYOUT_TEXT_PREFIX))
        {
            let text = || {
                paras
                    .iter()
                    .flatten()
                    .map(|span| span.text.as_str())
                    .collect()
            };
            match name {
                "X Axis" => points.x_axis = Some(text()),
                "Y Axis" => points.y_axis = Some(text()),
                _ => {}
            }
            continue;
        }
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
        points.by_id.insert(
            model_id.to_string(),
            RawPt {
                title,
                body,
                role,
                fill,
            },
        );
        points.order.push(model_id.to_string());
    }
    points
}

/// Build parent -> ordered children adjacency from `<dgm:cxn>` (`type` absent or `"parOf"`).
fn build_children_map(root: &XmlNode, points: &SemanticPoints) -> ChildrenMap {
    let mut ordered: HashMap<String, Vec<(usize, String)>> = HashMap::new();
    if let Some(cxn_lst) = root.child("cxnLst") {
        for cxn in cxn_lst.children_named("cxn") {
            if cxn.attr("type").unwrap_or("parOf") != "parOf" {
                continue;
            }
            if let (Some(src), Some(dest)) = (cxn.attr("srcId"), cxn.attr("destId"))
                && points.by_id.contains_key(dest)
            {
                let ord = cxn
                    .attr("srcOrd")
                    .and_then(|s| s.parse::<usize>().ok())
                    .unwrap_or(usize::MAX);
                ordered
                    .entry(src.to_string())
                    .or_default()
                    .push((ord, dest.to_string()));
            }
        }
    }
    ordered
        .into_iter()
        .map(|(parent, mut list)| {
            list.sort_by_key(|(ord, _)| *ord);
            (parent, list.into_iter().map(|(_, id)| id).collect())
        })
        .collect()
}

const MAX_SMARTART_DEPTH: usize = 64;

/// Assembles the item tree from the semantic points, visiting each point at most once.
struct ItemTree<'a> {
    points: &'a SemanticPoints,
    children_map: &'a ChildrenMap,
    visited: HashSet<String>,
}

impl ItemTree<'_> {
    fn push_items(&mut self, ids: &[String], depth: usize, items: &mut Vec<SmartArtItem>) {
        items.extend(ids.iter().filter_map(|id| self.build_item(id, depth)));
    }

    fn build_item(&mut self, id: &str, depth: usize) -> Option<SmartArtItem> {
        if depth >= MAX_SMARTART_DEPTH || !self.visited.insert(id.to_string()) {
            return None;
        }
        let (points, children_map) = (self.points, self.children_map);
        let raw = points.by_id.get(id)?;
        let mut children = Vec::new();
        if let Some(child_ids) = children_map.get(id) {
            self.push_items(child_ids, depth + 1, &mut children);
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
