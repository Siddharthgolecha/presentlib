//! Static-ish diagram definitions: `layoutN.xml`, `colorsN.xml` and `quickStyleN.xml`.

use presentlib_ir::{Color, SmartArtColorScheme, SmartArtKind, SmartArtQuickStyle};
use presentlib_xml::El;

use presentlib_ir::units::OOXML_PCT_UNITS;

use super::data::NODE_LAYOUT_NAME;
use super::native_layout::{NativeLayout, NativeNode};
use super::{NS_A, NS_DGM, scheme_clr, srgb};

/// Smallest text size, in points, PowerPoint may shrink an item to when it lays the diagram out.
const MIN_REFLOW_FONT_PT: u32 = 5;
/// Item text margins as fractions of the text size, close to the drawing's insets.
const SIDE_MARGIN_FACTOR: f32 = 0.3;
const TOP_MARGIN_FACTOR: f32 = 0.4;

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

/// How PowerPoint should draw each item when it lays the diagram out again.
pub(super) struct NodeGeometry {
    /// Text size, in points, every item starts from.
    pub text_size_pt: f32,
    /// The `adj` guide of the drawing's arrow tips (1/100,000ths), for chevron steps.
    pub tip_adj: Option<i64>,
}

/// A preset shape, with the drawing's tip depth when it has one. PowerPoint's default chevron is
/// deep enough to leave a short label only a few points of width.
fn preset_shape(prst: &'static str, tip_adj: Option<i64>) -> El {
    let shape = El::new("dgm:shape").attr("type", prst);
    match tip_adj {
        Some(adj) => shape.child(
            El::new("dgm:adjLst").child(
                El::new("dgm:adj")
                    .attr("idx", 1)
                    .attr("val", adj as f64 / f64::from(OOXML_PCT_UNITS)),
            ),
        ),
        None => shape,
    }
}

/// The item's preset geometry. Chevron steps start with a pentagon that has a flat back, as the
/// drawing does.
fn node_shape(kind: SmartArtKind, shape_prst: &'static str, tip_adj: Option<i64>) -> El {
    if kind != SmartArtKind::Chevron {
        return El::new("dgm:shape").attr("type", shape_prst);
    }
    El::new("dgm:choose")
        .child(
            El::new("dgm:if")
                .attr("axis", "self")
                .attr("ptType", "node")
                .attr("func", "pos")
                .attr("op", "equ")
                .attr("val", 1)
                .child(preset_shape("homePlate", tip_adj)),
        )
        .child(El::new("dgm:else").child(preset_shape(shape_prst, tip_adj)))
}

fn margin(kind: &'static str, factor: f32) -> El {
    El::new("dgm:constr")
        .attr("type", kind)
        .attr("refType", "primFontSz")
        .attr("fact", factor)
}

fn node_layout(kind: SmartArtKind, shape_prst: &'static str, tip_adj: Option<i64>) -> El {
    El::new("dgm:forEach")
        .attr("name", "nodes")
        .attr("axis", "ch")
        .attr("ptType", "node")
        .child(
            El::new("dgm:layoutNode")
                .attr("name", NODE_LAYOUT_NAME)
                .attr("styleLbl", "node0")
                .child(El::new("dgm:alg").attr("type", "tx"))
                .child(node_shape(kind, shape_prst, tip_adj))
                .child(
                    El::new("dgm:presOf")
                        .attr("axis", "self")
                        .attr("ptType", "node"),
                )
                .child(
                    El::new("dgm:constrLst")
                        .child(margin("lMarg", SIDE_MARGIN_FACTOR))
                        .child(margin("rMarg", SIDE_MARGIN_FACTOR))
                        .child(margin("tMarg", TOP_MARGIN_FACTOR))
                        .child(margin("bMarg", TOP_MARGIN_FACTOR)),
                )
                // Text that does not fit shrinks, instead of breaking between letters.
                .child(
                    El::new("dgm:ruleLst").child(
                        El::new("dgm:rule")
                            .attr("type", "primFontSz")
                            .attr("val", MIN_REFLOW_FONT_PT),
                    ),
                ),
        )
}

/// The native layout definition. PowerPoint draws SmartArt from this, not from the cached drawing,
/// whenever it opens or edits the diagram. Every item starts at the drawing's text size, shrinks
/// only to fit, and chevron steps keep the drawing's tip depth.
fn flowing_layout(kind: SmartArtKind, geometry: &NodeGeometry) -> El {
    let (alg_type, shape_prst) = layout_algorithm(kind);
    let text_size = El::new("dgm:constr")
        .attr("type", "primFontSz")
        .attr("for", "ch")
        .attr("forName", NODE_LAYOUT_NAME)
        .attr("op", "equ")
        .attr("val", (geometry.text_size_pt * 2.0).round() / 2.0);
    El::new("dgm:layoutNode")
        .attr("name", "diagram")
        .child(El::new("dgm:alg").attr("type", alg_type))
        .child(El::new("dgm:shape"))
        .child(El::new("dgm:presOf"))
        .child(El::new("dgm:constrLst").child(text_size))
        .child(El::new("dgm:ruleLst"))
        .child(node_layout(kind, shape_prst, geometry.tip_adj))
}

pub(super) fn build_layout_xml(
    kind: SmartArtKind,
    geometry: &NodeGeometry,
    native: Option<&NativeLayout<'_>>,
) -> String {
    let root = native.map_or_else(|| flowing_layout(kind, geometry), NativeLayout::root);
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
        .child(root)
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

pub(super) fn build_colors_xml(
    scheme: SmartArtColorScheme,
    palette: &[Color],
    native: Option<&NativeLayout<'_>>,
) -> String {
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
        .children(
            native
                .into_iter()
                .flat_map(|layout| layout.nodes.iter().map(node_colors)),
        )
        .to_document()
}

fn node_colors(node: &NativeNode<'_>) -> El {
    let fill = if node.fill.a < 1.0 {
        srgb(node.fill).child(El::new("a:alpha").attr(
            "val",
            (node.fill.a.clamp(0.0, 1.0) * OOXML_PCT_UNITS).round() as u32,
        ))
    } else {
        srgb(node.fill)
    };
    El::new("dgm:styleLbl")
        .attr("name", &node.name)
        .child(color_list("dgm:fillClrLst", Some("repeat"), vec![fill]))
        .child(color_list(
            "dgm:linClrLst",
            Some("repeat"),
            node.line.map(srgb).into_iter().collect(),
        ))
        .child(color_list(
            "dgm:txFillClrLst",
            Some("repeat"),
            vec![srgb(node.text_color)],
        ))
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

pub(super) fn build_quick_style_xml(
    quick_style: SmartArtQuickStyle,
    native: Option<&NativeLayout<'_>>,
) -> String {
    let effect_idx = match quick_style {
        SmartArtQuickStyle::Flat | SmartArtQuickStyle::Outline => 0,
        SmartArtQuickStyle::Subtle => 1,
        SmartArtQuickStyle::Elevated | SmartArtQuickStyle::Gradient => 2,
    };
    El::new("dgm:styleDef")
        .attr("xmlns:dgm", NS_DGM)
        .attr("xmlns:a", NS_A)
        .attr("uniqueId", quick_style.ooxml_style_uri())
        .child(El::new("dgm:title").attr("val", "presentlib QuickStyle"))
        .child(El::new("dgm:desc").attr("val", "SmartArt style definition"))
        .child(category_list("simple", 10100))
        .child(scene_3d())
        .child(quick_style_label("node0", 0, effect_idx))
        .children(native.into_iter().flat_map(|layout| {
            layout.nodes.iter().map(|node| {
                quick_style_label(
                    &node.name,
                    node.line_style_index(),
                    if node.effect { effect_idx } else { 0 },
                )
            })
        }))
        .to_document()
}

fn quick_style_label(name: &str, line_idx: u32, effect_idx: u32) -> El {
    let font_ref = El::new("a:fontRef")
        .attr("idx", "minor")
        .child(scheme_clr("lt1"));
    let style = El::new("dgm:style")
        .child(style_ref("a:lnRef", line_idx))
        .child(style_ref("a:fillRef", 1))
        .child(style_ref("a:effectRef", effect_idx))
        .child(font_ref);
    El::new("dgm:styleLbl")
        .attr("name", name)
        .child(scene_3d())
        .child(El::new("dgm:sp3d"))
        .child(El::new("dgm:txPr"))
        .child(style)
}
