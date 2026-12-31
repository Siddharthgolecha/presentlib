//! OOXML DrawingML Diagram (`ppt/diagrams/dataN.xml`) decompiler.

use std::collections::{HashMap, HashSet};

use presentlib_ir::smartart::SMARTART_LAYOUT_TEXT_PREFIX;
use presentlib_ir::{
    Color, RichSpan, SmartArtColorScheme, SmartArtDirection, SmartArtItem, SmartArtKind,
    SmartArtQuickStyle, SmartArtRole, SmartArtSpec,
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
    image: Option<String>,
}

/// Parent id -> child ids ordered by `srcOrd`.
type ChildrenMap = HashMap<String, Vec<String>>;

/// Semantic points keyed by model id, plus their document order.
struct SemanticPoints {
    by_id: HashMap<String, RawPt>,
    order: Vec<String>,
    x_axis: Option<String>,
    y_axis: Option<String>,
    x_axis_labels: [Option<String>; 2],
    y_axis_labels: [Option<String>; 2],
}

/// Parse a `ppt/diagrams/dataN.xml` (`<dgm:dataModel>`) into a `SmartArtSpec`.
pub fn parse_smartart_data(
    root: &XmlNode,
    theme: &PptxTheme,
    clr_map_ovr: Option<&HashMap<String, String>>,
    extract_picture: impl FnMut(&str) -> Option<String>,
) -> Option<(SmartArtSpec, usize)> {
    let pt_lst = root.child("ptLst")?;
    let doc = pt_lst
        .children_named("pt")
        .find(|point| point.attr("type") == Some("doc"));
    let doc_id = doc.and_then(|point| point.attr("modelId"));
    let props = doc.and_then(|point| point.child("prSet"));
    let kind = props
        .and_then(|props| props.attr("loTypeId"))
        .and_then(SmartArtKind::from_ooxml_uri)
        .unwrap_or(SmartArtKind::VerticalList);
    let quick_style = props
        .and_then(|props| props.attr("qsTypeId"))
        .and_then(SmartArtQuickStyle::from_ooxml_uri)
        .unwrap_or_default();
    let color_scheme = props
        .and_then(|props| props.attr("csTypeId"))
        .and_then(SmartArtColorScheme::from_ooxml_uri)
        .unwrap_or_default();
    let mut points = collect_semantic_points(pt_lst, theme, clr_map_ovr);
    let missing_pictures = bind_pictures(root, pt_lst, kind, &mut points, extract_picture);
    let children_map = build_children_map(root, &points);

    let mut tree = ItemTree {
        points: &points,
        children_map: &children_map,
        visited: HashSet::new(),
    };
    let mut items = Vec::new();
    if let Some(top_ids) = doc_id.and_then(|id| children_map.get(id)) {
        tree.push_items(top_ids, 0, &mut items);
    }
    // Fallback: if no `doc` parOf edges matched, emit remaining non-empty semantic nodes flat.
    if items.is_empty() {
        tree.push_items(&points.order, 0, &mut items);
    }
    if items.is_empty() {
        return None;
    }

    let spec = SmartArtSpec {
        kind,
        quick_style,
        color_scheme,
        direction: SmartArtDirection::Ltr,
        x_axis: points.x_axis,
        y_axis: points.y_axis,
        x_axis_labels: complete_labels(points.x_axis_labels),
        y_axis_labels: complete_labels(points.y_axis_labels),
        items,
        ..Default::default()
    };
    Some((spec, missing_pictures))
}

fn complete_labels([first, second]: [Option<String>; 2]) -> Option<[String; 2]> {
    Some([first?, second?])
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
        x_axis_labels: [None, None],
        y_axis_labels: [None, None],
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
                "X Axis 1" => points.x_axis_labels[0] = Some(text()),
                "X Axis 2" => points.x_axis_labels[1] = Some(text()),
                "Y Axis 1" => points.y_axis_labels[0] = Some(text()),
                "Y Axis 2" => points.y_axis_labels[1] = Some(text()),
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
                image: None,
            },
        );
        points.order.push(model_id.to_string());
    }
    points
}

/// In Presentlib picture layouts, the image decoration immediately follows a
/// presentation part bound to the authored item. Generated points are appended
/// after all authored items, so their document order alone cannot identify owners.
fn bind_pictures(
    root: &XmlNode,
    pt_lst: &XmlNode,
    kind: SmartArtKind,
    points: &mut SemanticPoints,
    mut extract_picture: impl FnMut(&str) -> Option<String>,
) -> usize {
    let pictures: Vec<_> = pt_lst
        .children_named("pt")
        .filter(|pt| {
            pt.child("prSet")
                .and_then(|props| props.attr("presName"))
                .and_then(|name| name.strip_prefix(SMARTART_LAYOUT_TEXT_PREFIX))
                == Some("Picture")
        })
        .collect();
    if pictures.is_empty() {
        return 0;
    }
    if !matches!(
        kind,
        SmartArtKind::PictureStrips | SmartArtKind::CaptionedPictures | SmartArtKind::PictureAccent
    ) {
        return pictures.len();
    }

    let mut parts_by_id = HashMap::new();
    let mut ids_by_part = HashMap::<usize, Vec<&str>>::new();
    for pt in pt_lst
        .children_named("pt")
        .filter(|pt| pt.attr("type") == Some("pres"))
    {
        if let Some(id) = pt.attr("modelId")
            && let Some(part) = pt
                .child("prSet")
                .and_then(|props| props.attr("presName"))
                .and_then(|name| name.strip_prefix("part"))
                .and_then(|number| number.parse::<usize>().ok())
        {
            parts_by_id.insert(id, part);
            ids_by_part.entry(part).or_default().push(id);
        }
    }
    let mut presentation_targets = HashMap::<&str, Vec<&str>>::new();
    let mut semantic_sources = HashMap::<&str, Vec<&str>>::new();
    for cxn in root
        .child("cxnLst")
        .into_iter()
        .flat_map(|list| list.children_named("cxn"))
    {
        if cxn.attr("type") == Some("presOf")
            && let (Some(source), Some(target)) = (cxn.attr("srcId"), cxn.attr("destId"))
        {
            presentation_targets.entry(source).or_default().push(target);
            semantic_sources.entry(target).or_default().push(source);
        }
    }

    let owner = |picture: &XmlNode| {
        let [target] = presentation_targets
            .get(picture.attr("modelId")?)?
            .as_slice()
        else {
            return None;
        };
        let part = *parts_by_id.get(target)?;
        if ids_by_part.get(&part)?.as_slice() != [*target] {
            return None;
        }
        let [previous] = ids_by_part.get(&part.checked_sub(1)?)?.as_slice() else {
            return None;
        };
        let [source] = semantic_sources.get(previous)?.as_slice() else {
            return None;
        };
        Some(*source)
    };

    let mut omitted = 0;
    for picture in pictures {
        let item = owner(picture).and_then(|id| points.by_id.get_mut(id));
        let image = picture
            .child("spPr")
            .and_then(|shape| shape.child("blipFill"))
            .and_then(|fill| fill.child("blip"))
            .and_then(|blip| blip.attr("r:embed").or_else(|| blip.attr_local("embed")));
        if let (Some(item), Some(rid)) = (item, image)
            && item.image.is_none()
            && let Some(path) = extract_picture(rid)
        {
            item.image = Some(path);
        } else {
            omitted += 1;
        }
    }
    omitted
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
            image: raw.image.clone(),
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

/// Recover the palette used by the diagram's default node style.
pub(crate) fn parse_palette(root: &XmlNode, scope: crate::theme::ColorScope<'_>) -> Vec<String> {
    root.children_named("styleLbl")
        .find(|style| style.attr("name") == Some("node0"))
        .and_then(|style| style.child("fillClrLst"))
        .into_iter()
        .flat_map(XmlNode::children_elements)
        .filter_map(|element| {
            scope
                .theme
                .resolve_color_with_map(element, scope.clr_map_ovr)
        })
        .map(|color| color.to_css())
        .collect()
}
