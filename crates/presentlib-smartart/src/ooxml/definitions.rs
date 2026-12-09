//! Static-ish diagram definitions: `layoutN.xml`, `colorsN.xml` and `quickStyleN.xml`.

use presentlib_ir::{Color, SmartArtColorScheme, SmartArtKind, SmartArtQuickStyle};
use presentlib_xml::El;

use super::{NS_A, NS_DGM, scheme_clr, srgb};

// ---------------------------------------------------------------------------
// ppt/diagrams/layoutN.xml
// ---------------------------------------------------------------------------

/// Layout algorithm and node preset geometry used by the native layout definition.
fn layout_algorithm(kind: SmartArtKind) -> (&'static str, &'static str) {
    match kind {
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
    }
}

fn doc_pt() -> El {
    El::new("dgm:pt").attr("modelId", 0).attr("type", "doc")
}

fn sample_cxn(model_id: u32, dest_id: u32, src_ord: u32) -> El {
    El::new("dgm:cxn")
        .attr("modelId", model_id)
        .attr("srcId", 0)
        .attr("destId", dest_id)
        .attr("srcOrd", src_ord)
        .attr("destOrd", 0)
}

/// `<dgm:{tag}><dgm:dataModel>…</dgm:dataModel></dgm:{tag}>`
fn data_model_section(tag: &'static str, points: Vec<El>, connections: Vec<El>) -> El {
    El::new(tag).child(
        El::new("dgm:dataModel")
            .child(El::new("dgm:ptLst").children(points))
            .child(El::new("dgm:cxnLst").children(connections)),
    )
}

fn sample_data() -> El {
    let points = vec![
        doc_pt(),
        El::new("dgm:pt").attr("modelId", 1),
        El::new("dgm:pt").attr("modelId", 2),
        El::new("dgm:pt").attr("modelId", 3),
    ];
    let connections = vec![
        sample_cxn(4, 1, 0),
        sample_cxn(5, 2, 1),
        sample_cxn(6, 3, 2),
    ];
    data_model_section("dgm:sampData", points, connections)
}

fn node_layout(shape_prst: &'static str) -> El {
    El::new("dgm:forEach")
        .attr("name", "nodes")
        .attr("axis", "ch")
        .attr("ptType", "node")
        .child(
            El::new("dgm:layoutNode")
                .attr("name", "node")
                .attr("styleLbl", "node0")
                .child(El::new("dgm:alg").attr("type", "tx"))
                .child(El::new("dgm:shape").attr("type", shape_prst))
                .child(
                    El::new("dgm:presOf")
                        .attr("axis", "self")
                        .attr("ptType", "node"),
                )
                .child(El::new("dgm:constrLst"))
                .child(El::new("dgm:ruleLst")),
        )
}

pub(super) fn build_layout_xml(kind: SmartArtKind) -> String {
    let (alg_type, shape_prst) = layout_algorithm(kind);
    let root_node = El::new("dgm:layoutNode")
        .attr("name", "diagram")
        .child(El::new("dgm:alg").attr("type", alg_type))
        .child(El::new("dgm:shape"))
        .child(El::new("dgm:presOf"))
        .child(El::new("dgm:constrLst"))
        .child(El::new("dgm:ruleLst"))
        .child(node_layout(shape_prst));

    El::new("dgm:layoutDef")
        .attr("xmlns:dgm", NS_DGM)
        .attr("xmlns:a", NS_A)
        .attr("uniqueId", kind.ooxml_layout_uri())
        .child(El::new("dgm:title").attr("val", kind.as_str()))
        .child(El::new("dgm:desc").attr("val", "presentlib native SmartArt layout"))
        .child(category_list(kind.ooxml_category(), 1000))
        .child(sample_data())
        .child(data_model_section("dgm:styleData", vec![doc_pt()], vec![]))
        .child(data_model_section("dgm:clrData", vec![doc_pt()], vec![]))
        .child(root_node)
        .to_document()
}

fn category_list(category: &str, priority: u32) -> El {
    El::new("dgm:catLst").child(
        El::new("dgm:cat")
            .attr("type", category)
            .attr("pri", priority),
    )
}

// ---------------------------------------------------------------------------
// ppt/diagrams/colorsN.xml
// ---------------------------------------------------------------------------

pub(super) fn build_colors_xml(scheme: SmartArtColorScheme, palette: &[Color]) -> String {
    let fill_colors: Vec<El> = if palette.is_empty() {
        vec![scheme_clr("accent1")]
    } else {
        palette.iter().map(|&c| srgb(c)).collect()
    };
    let fill_method = match scheme {
        SmartArtColorScheme::AccentGradient | SmartArtColorScheme::Monochrome => "span",
        _ => "repeat",
    };
    let light = || vec![scheme_clr("lt1")];
    let style_label = El::new("dgm:styleLbl")
        .attr("name", "node0")
        .child(color_list("dgm:fillClrLst", Some(fill_method), fill_colors))
        .child(color_list("dgm:linClrLst", Some("repeat"), light()))
        .child(color_list("dgm:effectClrLst", None, vec![]))
        .child(color_list("dgm:txLinClrLst", None, vec![]))
        .child(color_list("dgm:txFillClrLst", Some("repeat"), light()))
        .child(color_list("dgm:txEffectClrLst", None, vec![]));

    El::new("dgm:colorsDef")
        .attr("xmlns:dgm", NS_DGM)
        .attr("xmlns:a", NS_A)
        .attr("uniqueId", scheme.ooxml_colors_uri())
        .child(El::new("dgm:title").attr("val", "presentlib Palette"))
        .child(El::new("dgm:desc").attr("val", "CSS and theme color palette"))
        .child(category_list("colorful", 10000))
        .child(style_label)
        .to_document()
}

fn color_list(tag: &'static str, method: Option<&str>, colors: Vec<El>) -> El {
    El::new(tag).attr_opt("meth", method).children(colors)
}

// ---------------------------------------------------------------------------
// ppt/diagrams/quickStyleN.xml
// ---------------------------------------------------------------------------

fn scene_3d() -> El {
    El::new("dgm:scene3d")
        .child(El::new("a:camera").attr("prst", "orthographicFront"))
        .child(
            El::new("a:lightRig")
                .attr("rig", "threePt")
                .attr("dir", "t"),
        )
}

/// `<a:{tag} idx="{idx}"><a:scrgbClr r="0" g="0" b="0"/></a:{tag}>`
fn style_ref(tag: &'static str, idx: u32) -> El {
    El::new(tag)
        .attr("idx", idx)
        .child(El::new("a:scrgbClr").attr("r", 0).attr("g", 0).attr("b", 0))
}

pub(super) fn build_quick_style_xml(quick_style: SmartArtQuickStyle) -> String {
    let effect_idx = match quick_style {
        SmartArtQuickStyle::Flat | SmartArtQuickStyle::Outline => 0,
        SmartArtQuickStyle::Subtle => 1,
        SmartArtQuickStyle::Elevated | SmartArtQuickStyle::Gradient => 2,
    };
    let font_ref = El::new("a:fontRef")
        .attr("idx", "minor")
        .child(scheme_clr("lt1"));
    let style = El::new("dgm:style")
        .child(style_ref("a:lnRef", 0))
        .child(style_ref("a:fillRef", 1))
        .child(style_ref("a:effectRef", effect_idx))
        .child(font_ref);
    let style_label = El::new("dgm:styleLbl")
        .attr("name", "node0")
        .child(scene_3d())
        .child(El::new("dgm:sp3d"))
        .child(El::new("dgm:txPr"))
        .child(style);

    El::new("dgm:styleDef")
        .attr("xmlns:dgm", NS_DGM)
        .attr("xmlns:a", NS_A)
        .attr("uniqueId", quick_style.ooxml_style_uri())
        .child(El::new("dgm:title").attr("val", "presentlib QuickStyle"))
        .child(El::new("dgm:desc").attr("val", "SmartArt style definition"))
        .child(category_list("simple", 10100))
        .child(scene_3d())
        .child(style_label)
        .to_document()
}
