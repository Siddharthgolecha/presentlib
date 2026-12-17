//! `ppt/diagrams/dataN.xml` — the semantic data model plus presentation points.

use presentlib_ir::smartart::SMARTART_LAYOUT_TEXT_PREFIX;
use presentlib_ir::units::{pt_to_emu, pt_to_hundredths};
use presentlib_ir::{RichSpan, SmartArtItem, SmartArtRole, SmartArtSpec, Theme};
use presentlib_xml::El;

use super::drawing::{NS_R, image_fill};
use super::native_layout::{NativeLayout, NativeNode};
use super::{NS_A, NS_DGM, solid_fill};
use crate::deterministic_guid;
use crate::layout::{DiagramShape, SmartArtLayoutResult};

const DATA_MODEL_SALT: u64 = 0xD0A7_0001;
const DATA_MODEL_SALT_KIND_MIX: u64 = 0x9E37_79B9;
/// Sequence numbers below this are reserved for the fixed document/presentation roots.
const FIRST_DYNAMIC_ID_SEQ: u64 = 10;
const DEFAULT_BORDER_WIDTH_PT: f32 = 1.0;
const NS_DSP: &str = "http://schemas.microsoft.com/office/drawing/2008/diagram";
const NS_DGM_REL_MIN_VER: &str = "http://schemas.openxmlformats.org/drawingml/2006/diagram";
/// Name of the per-item layout node in the native layout definition (`layoutN.xml`).
pub(super) const NODE_LAYOUT_NAME: &str = "node";

/// The text size and face the drawing gives an item. The data model repeats them as custom text
/// (`custT`), so PowerPoint keeps them when it lays the diagram out again instead of falling back to
/// its own text size.
#[derive(Clone)]
struct NodeText {
    title: i32,
    body: i32,
    font_family: String,
}

impl NodeText {
    fn from_shape(shape: &DiagramShape) -> Self {
        Self {
            title: pt_to_hundredths(shape.title_size_pt),
            body: pt_to_hundredths(shape.font_size_pt),
            font_family: shape.font_family.clone(),
        }
    }
}

/// Text formatting for each semantic item, in depth-first order, taken from the first shape that
/// shows it.
fn node_text(layout: &SmartArtLayoutResult) -> Vec<Option<NodeText>> {
    let mut texts: Vec<Option<NodeText>> = Vec::new();
    for shape in &layout.shapes {
        let Some(address) = shape.animation_address else {
            continue;
        };
        let item = address.item;
        if texts.len() <= item {
            texts.resize(item + 1, None);
        }
        texts[item].get_or_insert_with(|| NodeText::from_shape(shape));
    }
    texts
}

pub(super) fn build_data_xml(
    spec: &SmartArtSpec,
    layout: &SmartArtLayoutResult,
    drawing_rel_id: &str,
    theme: &Theme,
    native: Option<&mut NativeLayout<'_>>,
) -> String {
    let salt = DATA_MODEL_SALT ^ (spec.kind as u64).wrapping_mul(DATA_MODEL_SALT_KIND_MIX);
    let doc_id = deterministic_guid(salt, 1);
    let pres_root_id = deterministic_guid(salt, 2);
    let layout_uri = spec.kind.ooxml_layout_uri();

    let mut model = DataModel::new(salt, theme, node_text(layout));
    model.points.push(doc_point(spec, &doc_id));
    model
        .points
        .push(pres_root_point(&pres_root_id, &doc_id, spec.items.len()));
    let root_cxn_id = model.alloc_id();
    model.connections.push(pres_connection(PresConnection {
        model_id: &root_cxn_id,
        kind: "presOf",
        src_id: &doc_id,
        dest_id: &pres_root_id,
        src_ord: 0,
        layout_uri,
    }));

    model.add_items(&spec.items, &doc_id, 0);
    let has_picture_relationships = native
        .as_ref()
        .is_some_and(|layout| layout.rels_xml.is_some());

    if let Some(native) = native {
        let mut order = spec.items.len();
        for node in &mut native.nodes {
            let authored = node.item.and_then(|i| model.semantic_items.get(i));
            let generated = if let Some(relationship) = &node.image_rel {
                Some(model.add_layout_picture(relationship, &doc_id, order))
            } else {
                node.text
                    .filter(|text| {
                        authored
                            .is_none_or(|item| item.title != text.title || item.body != text.body)
                    })
                    .map(|text| model.add_layout_text(text, &doc_id, order))
            };
            if let Some(item) = generated {
                node.item = Some(item);
                order += 1;
            }
        }
        for (index, node) in native.nodes.iter().enumerate() {
            model.points.push(native_point(node));
            model.place(&node.model_id, node.item, index, &pres_root_id, layout_uri);
        }
    } else {
        for (index, shape) in layout.shapes.iter().enumerate() {
            model.points.push(shape_pres_point(
                &shape.model_id,
                index,
                layout.shapes.len(),
                shape.fill,
            ));
            model.place(
                &shape.model_id,
                Some(
                    shape
                        .animation_address
                        .map_or(index, |address| address.item),
                ),
                index,
                &pres_root_id,
                layout_uri,
            );
        }
    }

    model.into_document(drawing_rel_id, has_picture_relationships)
}

fn native_point(node: &NativeNode<'_>) -> El {
    let props = El::new("dgm:prSet")
        .attr("presName", &node.name)
        .attr("presStyleLbl", &node.name)
        .attr("presStyleIdx", 0)
        .attr("presStyleCnt", 1);
    El::new("dgm:pt")
        .attr("modelId", &node.model_id)
        .attr("type", "pres")
        .child(props)
        .child(El::new("dgm:spPr").child(solid_fill(node.fill)))
}

fn doc_point(spec: &SmartArtSpec, doc_id: &str) -> El {
    let pr_set = El::new("dgm:prSet")
        .attr("loTypeId", spec.kind.ooxml_layout_uri())
        .attr("loCatId", spec.kind.ooxml_category())
        .attr("qsTypeId", spec.quick_style.ooxml_style_uri())
        .attr("qsCatId", "simple")
        .attr("csTypeId", spec.color_scheme.ooxml_colors_uri())
        .attr("csCatId", "colorful");
    El::new("dgm:pt")
        .attr("modelId", doc_id)
        .attr("type", "doc")
        .child(pr_set)
        .child(El::new("dgm:spPr"))
}

fn pres_root_point(pres_root_id: &str, doc_id: &str, item_count: usize) -> El {
    let pr_set = El::new("dgm:prSet")
        .attr("presName", "diagram")
        .attr("presStyleCnt", item_count.max(1));
    El::new("dgm:pt")
        .attr("modelId", pres_root_id)
        .attr("type", "pres")
        .attr("cxnId", doc_id)
        .child(pr_set)
        .child(El::new("dgm:spPr"))
}

fn shape_pres_point(
    pres_id: &str,
    idx: usize,
    shape_count: usize,
    fill: presentlib_ir::Color,
) -> El {
    let pr_set = El::new("dgm:prSet")
        .attr("presName", NODE_LAYOUT_NAME)
        .attr("presStyleLbl", "node0")
        .attr("presStyleIdx", idx)
        .attr("presStyleCnt", shape_count);
    El::new("dgm:pt")
        .attr("modelId", pres_id)
        .attr("type", "pres")
        .child(pr_set)
        .child(El::new("dgm:spPr").child(solid_fill(fill)))
}

struct PresConnection<'a> {
    model_id: &'a str,
    kind: &'a str,
    src_id: &'a str,
    dest_id: &'a str,
    src_ord: usize,
    layout_uri: &'a str,
}

fn pres_connection(cxn: PresConnection<'_>) -> El {
    El::new("dgm:cxn")
        .attr("modelId", cxn.model_id)
        .attr("type", cxn.kind)
        .attr("srcId", cxn.src_id)
        .attr("destId", cxn.dest_id)
        .attr("srcOrd", cxn.src_ord)
        .attr("destOrd", 0)
        .attr("presId", cxn.layout_uri)
}

/// Accumulates `dgm:pt` / `dgm:cxn` entries with deterministic model ids.
struct DataModel<'a> {
    salt: u64,
    seq: u64,
    theme: &'a Theme,
    points: Vec<El>,
    connections: Vec<El>,
    /// Model ids of the semantic (non-presentation) nodes, in depth-first order.
    semantic_ids: Vec<String>,
    semantic_items: Vec<&'a SmartArtItem>,
    /// Text formatting of the semantic nodes, in the same order.
    node_text: Vec<Option<NodeText>>,
}

impl<'a> DataModel<'a> {
    fn new(salt: u64, theme: &'a Theme, node_text: Vec<Option<NodeText>>) -> Self {
        Self {
            salt,
            seq: FIRST_DYNAMIC_ID_SEQ,
            theme,
            points: Vec::new(),
            connections: Vec::new(),
            semantic_ids: Vec::new(),
            semantic_items: Vec::new(),
            node_text,
        }
    }

    fn alloc_id(&mut self) -> String {
        self.seq += 1;
        deterministic_guid(self.salt, self.seq)
    }

    fn place(
        &mut self,
        present_id: &str,
        item: Option<usize>,
        order: usize,
        parent: &str,
        layout_uri: &str,
    ) {
        let par_id = self.alloc_id();
        self.connections.push(pres_connection(PresConnection {
            model_id: &par_id,
            kind: "presParOf",
            src_id: parent,
            dest_id: present_id,
            src_ord: order,
            layout_uri,
        }));
        if let Some(semantic_id) = item.and_then(|item| self.semantic_ids.get(item)).cloned() {
            let bind_id = self.alloc_id();
            self.connections.push(pres_connection(PresConnection {
                model_id: &bind_id,
                kind: "presOf",
                src_id: &semantic_id,
                dest_id: present_id,
                src_ord: 0,
                layout_uri,
            }));
        }
    }

    fn add_items(&mut self, items: &'a [SmartArtItem], parent_id: &str, depth: usize) {
        if depth >= crate::MAX_SMARTART_DEPTH {
            return;
        }
        for (ord, item) in items.iter().enumerate() {
            let node_id = self.alloc_id();
            let par_trans_id = self.alloc_id();
            let sib_trans_id = self.alloc_id();
            let cxn_id = self.alloc_id();
            let text = self
                .node_text
                .get(self.semantic_ids.len())
                .cloned()
                .flatten();
            self.semantic_ids.push(node_id.clone());
            self.semantic_items.push(item);

            self.points
                .push(self.node_point(item, &node_id, text.as_ref()));
            self.points
                .push(transition_point(&par_trans_id, "parTrans", &cxn_id));
            self.points
                .push(transition_point(&sib_trans_id, "sibTrans", &cxn_id));
            self.connections.push(
                El::new("dgm:cxn")
                    .attr("modelId", &cxn_id)
                    .attr("srcId", parent_id)
                    .attr("destId", &node_id)
                    .attr("srcOrd", ord)
                    .attr("destOrd", 0)
                    .attr("parTransId", &par_trans_id)
                    .attr("sibTransId", &sib_trans_id),
            );

            self.add_items(&item.children, &node_id, depth + 1);
        }
    }

    // PowerPoint takes displayed text from semantic points. A split list card, axis label,
    // or equation operator needs its own binding when no authored item matches its text.
    fn add_layout_text(&mut self, shape: &DiagramShape, doc_id: &str, order: usize) -> usize {
        let props = El::new("dgm:prSet").attr("custT", 1).attr(
            "presName",
            format!("{SMARTART_LAYOUT_TEXT_PREFIX}{}", shape.name),
        );
        let point = El::new("dgm:pt")
            .child(props)
            .child(El::new("dgm:spPr"))
            .child(text_body(
                &shape.title,
                &shape.body,
                self.theme,
                Some(&NodeText::from_shape(shape)),
            ));
        self.add_layout_point(point, doc_id, order)
    }

    fn add_layout_picture(&mut self, relationship: &str, doc_id: &str, order: usize) -> usize {
        // Bind the bitmap to its own data point. A layout image can disappear after Save As,
        // and putting the fill on the caption's data point also paints it behind the text.
        let point = El::new("dgm:pt")
            .child(
                El::new("dgm:prSet")
                    .attr("presName", format!("{SMARTART_LAYOUT_TEXT_PREFIX}Picture")),
            )
            .child(El::new("dgm:spPr").child(image_fill(relationship)));
        self.add_layout_point(point, doc_id, order)
    }

    fn add_layout_point(&mut self, point: El, doc_id: &str, order: usize) -> usize {
        let item_index = self.semantic_ids.len();
        let model_id = self.alloc_id();
        let connection_id = self.alloc_id();
        self.points.push(point.attr("modelId", &model_id));
        self.connections.push(
            El::new("dgm:cxn")
                .attr("modelId", connection_id)
                .attr("srcId", doc_id)
                .attr("destId", &model_id)
                .attr("srcOrd", order)
                .attr("destOrd", 0),
        );
        self.semantic_ids.push(model_id);
        item_index
    }

    fn node_point(&self, item: &SmartArtItem, node_id: &str, text: Option<&NodeText>) -> El {
        let type_attr = match item.role {
            SmartArtRole::Assistant => Some("asst"),
            SmartArtRole::Node => None,
        };
        let body = text_body(&item.title, &item.body, self.theme, text);
        let pr_set = El::new("dgm:prSet")
            .attr("phldrT", "[Text]")
            .attr_opt("custT", text.map(|_| 1));
        El::new("dgm:pt")
            .attr("modelId", node_id)
            .attr_opt("type", type_attr)
            .child(pr_set)
            .child(item_sp_pr(item))
            .child(body)
    }

    fn into_document(self, drawing_rel_id: &str, has_picture_relationships: bool) -> String {
        let ext = El::new("a:ext").attr("uri", NS_DSP).child(
            El::new("dsp:dataModelExt")
                .attr("xmlns:dsp", NS_DSP)
                .attr("relId", drawing_rel_id)
                .attr("minVer", NS_DGM_REL_MIN_VER),
        );
        El::new("dgm:dataModel")
            .attr("xmlns:dgm", NS_DGM)
            .attr("xmlns:a", NS_A)
            .attr_opt("xmlns:r", has_picture_relationships.then_some(NS_R))
            .child(El::new("dgm:ptLst").children(self.points))
            .child(El::new("dgm:cxnLst").children(self.connections))
            .child(El::new("dgm:bg"))
            .child(El::new("dgm:whole"))
            .child(El::new("dgm:extLst").child(ext))
            .to_document()
    }
}

fn transition_point(model_id: &str, kind: &str, cxn_id: &str) -> El {
    El::new("dgm:pt")
        .attr("modelId", model_id)
        .attr("type", kind)
        .attr("cxnId", cxn_id)
        .child(El::new("dgm:prSet"))
        .child(El::new("dgm:spPr"))
}

fn item_sp_pr(item: &SmartArtItem) -> El {
    let mut sp_pr = El::new("dgm:spPr");
    if let Some(fill) = item.fill {
        sp_pr = sp_pr.child(solid_fill(fill));
    }
    if let Some(border) = item.border_color {
        let width = pt_to_emu(item.border_width.unwrap_or(DEFAULT_BORDER_WIDTH_PT));
        sp_pr = sp_pr.child(El::new("a:ln").attr("w", width).child(solid_fill(border)));
    }
    sp_pr
}

/// How a paragraph's runs are formatted in the data model.
struct RunFormat<'a> {
    default_bold: bool,
    size: Option<i32>,
    font_family: Option<&'a str>,
}

fn text_body(
    title: &[RichSpan],
    body: &[Vec<RichSpan>],
    theme: &Theme,
    text: Option<&NodeText>,
) -> El {
    let format = |default_bold: bool, size: Option<i32>| RunFormat {
        default_bold,
        size,
        font_family: text.map(|t| t.font_family.as_str()),
    };
    let mut paragraphs = Vec::new();
    if !title.is_empty() {
        let title_format = format(true, text.map(|t| t.title));
        paragraphs.push(paragraph(title, &title_format, theme));
    }
    let body_format = format(false, text.map(|t| t.body));
    for para in body {
        paragraphs.push(paragraph(para, &body_format, theme));
    }
    if paragraphs.is_empty() {
        paragraphs.push(
            El::new("a:p").child(
                El::new("a:endParaRPr")
                    .attr("lang", "en-US")
                    .attr_opt("sz", body_format.size),
            ),
        );
    }
    El::new("dgm:t")
        .child(El::new("a:bodyPr"))
        .child(El::new("a:lstStyle"))
        .children(paragraphs)
}

fn paragraph(spans: &[RichSpan], format: &RunFormat<'_>, theme: &Theme) -> El {
    El::new("a:p").children(spans.iter().map(|span| simple_run(span, format, theme)))
}

fn simple_run(span: &RichSpan, format: &RunFormat<'_>, theme: &Theme) -> El {
    if span.text == "\n" {
        return El::new("a:br");
    }
    let underline = span.underline.unwrap_or(false).then_some("sng");
    let fill = span
        .color
        .as_deref()
        .and_then(|c| theme.resolve_color(c))
        .map(solid_fill);
    let r_pr = El::new("a:rPr")
        .attr("lang", "en-US")
        .attr_opt("sz", format.size)
        .attr("b", u8::from(span.bold.unwrap_or(format.default_bold)))
        .attr("i", u8::from(span.italic.unwrap_or(false)))
        .attr_opt("u", underline)
        .attr("dirty", 0)
        .child_opt(fill)
        .child_opt(
            format
                .font_family
                .map(|face| El::new("a:latin").attr("typeface", face)),
        );
    El::new("a:r")
        .child(r_pr)
        .child(El::new("a:t").text(span.text.as_str()))
}
