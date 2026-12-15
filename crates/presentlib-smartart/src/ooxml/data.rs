//! `ppt/diagrams/dataN.xml` — the semantic data model plus presentation points.

use presentlib_ir::units::pt_to_emu;
use presentlib_ir::{RichSpan, SmartArtItem, SmartArtRole, SmartArtSpec, Theme};
use presentlib_xml::El;

use super::{NS_A, NS_DGM, solid_fill};
use crate::deterministic_guid;
use crate::layout::SmartArtLayoutResult;

const DATA_MODEL_SALT: u64 = 0xD0A7_0001;
const DATA_MODEL_SALT_KIND_MIX: u64 = 0x9E37_79B9;
/// Sequence numbers below this are reserved for the fixed document/presentation roots.
const FIRST_DYNAMIC_ID_SEQ: u64 = 10;
const DEFAULT_BORDER_WIDTH_PT: f32 = 1.0;
const NS_DSP: &str = "http://schemas.microsoft.com/office/drawing/2008/diagram";
const NS_DGM_REL_MIN_VER: &str = "http://schemas.openxmlformats.org/drawingml/2006/diagram";

pub(super) fn build_data_xml(
    spec: &SmartArtSpec,
    layout: &SmartArtLayoutResult,
    drawing_rel_id: &str,
    theme: &Theme,
) -> String {
    let salt = DATA_MODEL_SALT ^ (spec.kind as u64).wrapping_mul(DATA_MODEL_SALT_KIND_MIX);
    let doc_id = deterministic_guid(salt, 1);
    let pres_root_id = deterministic_guid(salt, 2);
    let layout_uri = spec.kind.ooxml_layout_uri();

    let mut model = DataModel::new(salt, theme);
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

    let shape_count = layout.shapes.len();
    for (idx, shape) in layout.shapes.iter().enumerate() {
        let pres_id = &shape.model_id;
        model
            .points
            .push(shape_pres_point(pres_id, idx, shape_count, shape.fill));

        let par_id = model.alloc_id();
        model.connections.push(pres_connection(PresConnection {
            model_id: &par_id,
            kind: "presParOf",
            src_id: &pres_root_id,
            dest_id: pres_id,
            src_ord: idx,
            layout_uri,
        }));

        let semantic_index = shape.animation_address.map_or(idx, |address| address.item);
        if let Some(semantic_id) = model.semantic_ids.get(semantic_index).cloned() {
            let bind_id = model.alloc_id();
            model.connections.push(pres_connection(PresConnection {
                model_id: &bind_id,
                kind: "presOf",
                src_id: &semantic_id,
                dest_id: pres_id,
                src_ord: 0,
                layout_uri,
            }));
        }
    }

    model.into_document(drawing_rel_id)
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
        .attr("presName", format!("node{idx}"))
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
}

impl<'a> DataModel<'a> {
    fn new(salt: u64, theme: &'a Theme) -> Self {
        Self {
            salt,
            seq: FIRST_DYNAMIC_ID_SEQ,
            theme,
            points: Vec::new(),
            connections: Vec::new(),
            semantic_ids: Vec::new(),
        }
    }

    fn alloc_id(&mut self) -> String {
        self.seq += 1;
        deterministic_guid(self.salt, self.seq)
    }

    fn add_items(&mut self, items: &[SmartArtItem], parent_id: &str, depth: usize) {
        if depth >= crate::MAX_SMARTART_DEPTH {
            return;
        }
        for (ord, item) in items.iter().enumerate() {
            let node_id = self.alloc_id();
            let par_trans_id = self.alloc_id();
            let sib_trans_id = self.alloc_id();
            let cxn_id = self.alloc_id();
            self.semantic_ids.push(node_id.clone());

            self.points.push(self.node_point(item, &node_id));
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

    fn node_point(&self, item: &SmartArtItem, node_id: &str) -> El {
        let type_attr = match item.role {
            SmartArtRole::Assistant => Some("asst"),
            SmartArtRole::Node => None,
        };
        let text = El::new("dgm:t")
            .child(El::new("a:bodyPr"))
            .child(El::new("a:lstStyle"))
            .children(item_paragraphs(item, self.theme));
        El::new("dgm:pt")
            .attr("modelId", node_id)
            .attr_opt("type", type_attr)
            .child(El::new("dgm:prSet").attr("phldrT", "[Text]"))
            .child(item_sp_pr(item))
            .child(text)
    }

    fn into_document(self, drawing_rel_id: &str) -> String {
        let ext = El::new("a:ext").attr("uri", NS_DSP).child(
            El::new("dsp:dataModelExt")
                .attr("xmlns:dsp", NS_DSP)
                .attr("relId", drawing_rel_id)
                .attr("minVer", NS_DGM_REL_MIN_VER),
        );
        El::new("dgm:dataModel")
            .attr("xmlns:dgm", NS_DGM)
            .attr("xmlns:a", NS_A)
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

fn item_paragraphs(item: &SmartArtItem, theme: &Theme) -> Vec<El> {
    let mut paragraphs = Vec::new();
    if !item.title.is_empty() {
        paragraphs.push(paragraph(&item.title, true, theme));
    }
    for para in &item.body {
        paragraphs.push(paragraph(para, false, theme));
    }
    if paragraphs.is_empty() {
        paragraphs.push(El::new("a:p").child(El::new("a:endParaRPr").attr("lang", "en-US")));
    }
    paragraphs
}

fn paragraph(spans: &[RichSpan], default_bold: bool, theme: &Theme) -> El {
    El::new("a:p").children(
        spans
            .iter()
            .map(|span| simple_run(span, default_bold, theme)),
    )
}

fn simple_run(span: &RichSpan, default_bold: bool, theme: &Theme) -> El {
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
        .attr("b", u8::from(span.bold.unwrap_or(default_bold)))
        .attr("i", u8::from(span.italic.unwrap_or(false)))
        .attr_opt("u", underline)
        .attr("dirty", 0)
        .child_opt(fill);
    El::new("a:r")
        .child(r_pr)
        .child(El::new("a:t").text(span.text.as_str()))
}
