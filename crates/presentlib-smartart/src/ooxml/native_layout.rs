//! PowerPoint reconstructs the diagram when it opens it. Give its layout engine the same
//! positions as the cached DrawingML, with data bindings for the editable item text.

use std::collections::HashMap;

use presentlib_ir::units::OOXML_PCT_UNITS;
use presentlib_ir::{Color, HAlign, SmartArtKind, VAlign};
use presentlib_xml::El;

use super::drawing::{DrawingRels, native_preset};
use crate::deterministic_guid;
use crate::layout::{DiagramConnector, DiagramGeom, DiagramShape, SmartArtLayoutResult};

const LAYOUT_PART_SALT: u64 = 0x6D21_BC07;
const VENN_VERTICAL_OFFSET_RATIO: f32 = 0.18;

pub(super) struct NativeNode<'a> {
    pub model_id: String,
    pub name: String,
    pub item: Option<usize>,
    pub text: Option<&'a DiagramShape>,
    pub fill: Color,
    pub line: Option<Color>,
    pub text_color: Color,
    pub effect: bool,
    frame: (f32, f32, f32, f32),
    preset: &'static str,
    guide: Option<i64>,
    rotation: f32,
    text_offset: (f32, f32),
    pub(super) image_rel: Option<String>,
}

pub(super) struct NativeLayout<'a> {
    pub nodes: Vec<NativeNode<'a>>,
    pub rels_xml: Option<String>,
    width: f32,
    height: f32,
    kind: SmartArtKind,
}

impl<'a> NativeLayout<'a> {
    pub(super) fn new(
        layout: &'a SmartArtLayoutResult,
        size: (f32, f32),
        media_targets: &HashMap<String, String>,
        kind: SmartArtKind,
    ) -> Self {
        let mut nodes = Vec::new();
        let mut relationships = DrawingRels::default();
        let mut overlapping_labels = Vec::new();
        for connector in &layout.connectors {
            append_connector(&mut nodes, connector);
        }
        for shape in &layout.shapes {
            let mut node = NativeNode::from_shape(shape);
            // Draw Venn and target labels over all the rings, where the shared layout placed
            // them. PowerPoint's ellipse text rectangle can put them behind the next ring.
            if (node.preset == "ellipse"
                && node
                    .text
                    .is_some_and(|s| s.v_align == VAlign::Top || s.fill_opacity < 1.0))
                || (kind == SmartArtKind::Pyramid
                    && matches!(node.preset, "triangle" | "trapezoid")
                    && node.text.is_some())
            {
                overlapping_labels.push(shape);
                node.text = None;
            }
            nodes.push(node);
            if let Some(image) = &shape.image
                && let Some(target) = media_targets.get(&image.src)
            {
                let geom = if image.circular {
                    DiagramGeom::Ellipse
                } else {
                    DiagramGeom::RoundRect {
                        radius_pt: image.radius_pt,
                    }
                };
                let frame = (image.x, image.y, image.w, image.h);
                let mut node = NativeNode::decoration(nodes.len(), frame, geom, Color::WHITE);
                node.image_rel = Some(relationships.image(target));
                nodes.push(node);
            }
        }
        for shape in overlapping_labels {
            let mut label = NativeNode::from_shape(shape);
            label.model_id = deterministic_guid(LAYOUT_PART_SALT, nodes.len() as u64);
            label.preset = "rect";
            if kind == SmartArtKind::Venn || kind == SmartArtKind::Target {
                label.text_offset = (shape.text_offset_x, shape.text_offset_y);
            } else {
                label.frame.0 += shape.text_offset_x;
                label.frame.1 += shape.text_offset_y;
            }
            label.fill.a = 0.0;
            label.line = None;
            label.effect = false;
            nodes.push(label);
        }
        for (index, node) in nodes.iter_mut().enumerate() {
            node.name = format!("part{}", index + 1);
        }
        Self {
            nodes,
            rels_xml: relationships.into_xml(),
            width: size.0.clamp(60.0, 10_000.0),
            height: size.1.clamp(40.0, 10_000.0),
            kind,
        }
    }

    pub(super) fn root(&self) -> El {
        El::new("dgm:layoutNode")
            .attr("name", "diagram")
            .child(El::new("dgm:alg").attr("type", "composite"))
            .child(El::new("dgm:shape"))
            .child(El::new("dgm:presOf"))
            .child(
                El::new("dgm:constrLst")
                    .children(self.nodes.iter().flat_map(|node| self.placement(node)))
                    .children(self.additional_placement()),
            )
            .child(El::new("dgm:ruleLst"))
            .children(self.nodes.iter().map(NativeNode::layout_node))
            .child(self.additional_nodes())
    }

    /// Give nodes added after compilation a repeatable layout entry. The authored nodes keep
    /// their named constraints; each added point receives its own shape and named position.
    fn additional_nodes(&self) -> El {
        let next_item = self
            .nodes
            .iter()
            .filter_map(|node| node.item)
            .max()
            .map_or(1, |item| item + 2);
        let node = El::new("dgm:layoutNode")
            .attr("name", "extraNode")
            .attr("styleLbl", "node0")
            .child(El::new("dgm:alg").attr("type", "tx"))
            .child(El::new("dgm:shape").attr("type", "roundRect"))
            .child(El::new("dgm:presOf").attr("axis", "self"))
            .child(El::new("dgm:constrLst"))
            .child(El::new("dgm:ruleLst"));
        El::new("dgm:forEach")
            .attr("axis", "des")
            .attr("ptType", "node asst")
            .attr("st", next_item)
            .child(node)
    }

    fn additional_placement(&self) -> Vec<El> {
        let (w, h, x, y) = self.additional_frame();
        [
            ("w", "w", w),
            ("h", "h", h),
            ("lOff", "w", x),
            ("tOff", "h", y),
        ]
        .map(|(field, reference, factor)| {
            El::new("dgm:constr")
                .attr("type", field)
                .attr("for", "ch")
                .attr("forName", "extraNode")
                .attr("op", "equ")
                .attr("refType", reference)
                .attr("fact", factor)
        })
        .to_vec()
    }

    fn additional_frame(&self) -> (f32, f32, f32, f32) {
        match self.kind {
            SmartArtKind::HorizontalList | SmartArtKind::ArrowProcess => {
                (0.2, 0.852_631_57, 1.02, 0.147_368_42)
            }
            _ => (0.2, 0.12, 0.4, 1.02),
        }
    }

    fn placement(&self, node: &NativeNode<'_>) -> Vec<El> {
        let (x, mut y, w, h) = node.placement_frame();
        if self.kind == SmartArtKind::Venn {
            if node.preset == "ellipse" && node.item == Some(0) {
                y -= self.height * VENN_VERTICAL_OFFSET_RATIO;
            } else if node.preset == "ellipse" && node.item == Some(2) {
                y += self.height * VENN_VERTICAL_OFFSET_RATIO;
            }
        }
        let mut constraints = [
            ("w", "w", w / self.width),
            ("h", "h", h / self.height),
            ("lOff", "w", x / self.width),
            ("tOff", "h", y / self.height),
        ]
        .map(|(field, reference, factor)| {
            child_constraint(node, field)
                .attr("refType", reference)
                .attr("fact", factor)
        })
        .to_vec();
        if let Some(text) = node.text {
            constraints.push(child_constraint(node, "primFontSz").attr(
                "val",
                if text.title.is_empty() {
                    text.font_size_pt
                } else {
                    text.title_size_pt
                },
            ));
        }
        constraints
    }
}

fn child_constraint(node: &NativeNode<'_>, field: &str) -> El {
    El::new("dgm:constr")
        .attr("type", field)
        .attr("for", "ch")
        .attr("forName", &node.name)
        .attr("op", "equ")
}

impl<'a> NativeNode<'a> {
    fn from_shape(shape: &'a DiagramShape) -> Self {
        let (preset, guide) = native_preset(shape.geom, shape.w, shape.h);
        let fill = Color {
            a: shape.fill.a * shape.fill_opacity,
            ..shape.fill
        };
        let rotation = match shape.geom {
            DiagramGeom::InvertedTriangle | DiagramGeom::InvertedTrapezoid { .. } => 180.0,
            _ => 0.0,
        };
        Self {
            model_id: shape.model_id.clone(),
            name: String::new(),
            item: shape.animation_address.map(|address| address.item),
            text: (!shape.title.is_empty() || !shape.body.is_empty()).then_some(shape),
            fill,
            line: shape.stroke.map(|(color, _)| color),
            text_color: shape.text_color,
            effect: shape.shadow.is_some(),
            frame: (shape.x, shape.y, shape.w, shape.h),
            preset,
            guide,
            rotation,
            text_offset: (0.0, 0.0),
            image_rel: None,
        }
    }

    fn decoration(
        index: usize,
        frame: (f32, f32, f32, f32),
        geometry: DiagramGeom,
        fill: Color,
    ) -> Self {
        let (preset, guide) = native_preset(geometry, frame.2, frame.3);
        Self {
            model_id: deterministic_guid(LAYOUT_PART_SALT, index as u64),
            name: String::new(),
            item: None,
            text: None,
            fill,
            line: None,
            text_color: Color::DEFAULT_TEXT,
            effect: false,
            frame,
            preset,
            guide,
            rotation: 0.0,
            text_offset: (0.0, 0.0),
            image_rel: None,
        }
    }

    fn layout_node(&self) -> El {
        let is_picture = self.image_rel.is_some();
        let item = self.item.filter(|_| self.text.is_some() || is_picture);
        let rotation = self.rotation.rem_euclid(360.0);
        let mut shape = El::new("dgm:shape")
            .attr("type", self.preset)
            .attr_opt("rot", (rotation != 0.0).then_some(rotation))
            .attr_opt("blipPhldr", is_picture.then_some(1));
        if let Some(guide) = self.guide {
            shape = shape.child(
                El::new("dgm:adjLst").child(
                    El::new("dgm:adj")
                        .attr("idx", 1)
                        .attr("val", guide as f64 / f64::from(OOXML_PCT_UNITS)),
                ),
            );
        }
        let mut algorithm = El::new("dgm:alg").attr("type", "tx");
        let mut insets = El::new("dgm:constrLst");
        if let Some(text) = self.text {
            algorithm = algorithm
                .child(parameter(
                    "parTxLTRAlign",
                    match text.h_align {
                        HAlign::Center => "ctr",
                        HAlign::Right => "r",
                        HAlign::Left | HAlign::Justify => "l",
                    },
                ))
                .child(parameter(
                    "txAnchorVert",
                    match text.v_align {
                        VAlign::Top => "t",
                        VAlign::Middle => "mid",
                        VAlign::Bottom => "b",
                    },
                ));
            // These presets already inset their text rectangles. Leave additional room in
            // narrow cards because PowerPoint measures the actual label font during reflow.
            let (pad_x, pad_y) = match self.preset {
                // A zero-valued margin leaves PowerPoint's default text inset in place.
                "ellipse" => (0.1, 0.1),
                "triangle" => (0.0, 0.0),
                "trapezoid" => (0.0, text.pad_y),
                _ => (text.pad_x.min(self.frame.2 * 0.055), text.pad_y),
            };
            let (left, right) = match self.text_offset.0.total_cmp(&0.0) {
                std::cmp::Ordering::Greater => (pad_x + 3.5 * self.text_offset.0, pad_x),
                std::cmp::Ordering::Less => (pad_x, pad_x + 3.5 * self.text_offset.0.abs()),
                std::cmp::Ordering::Equal => (pad_x, pad_x),
            };
            let (top, bottom) = match self.text_offset.1.total_cmp(&0.0) {
                std::cmp::Ordering::Greater => (pad_y + 3.5 * self.text_offset.1, pad_y),
                std::cmp::Ordering::Less => (pad_y, pad_y + 3.5 * self.text_offset.1.abs()),
                std::cmp::Ordering::Equal => (pad_y, pad_y),
            };
            insets = insets.children(
                [
                    ("lMarg", left),
                    ("rMarg", right),
                    ("tMarg", top),
                    ("bMarg", bottom),
                ]
                .map(|(field, value)| {
                    El::new("dgm:constr")
                        .attr("type", field)
                        .attr("op", "equ")
                        .attr("val", value)
                }),
            );
        }
        let node = El::new("dgm:layoutNode")
            .attr("name", &self.name)
            .attr("styleLbl", &self.name)
            .child(algorithm)
            .child(shape.attr("lkTxEntry", u8::from(self.text.is_none())))
            .child(
                El::new("dgm:presOf")
                    .attr("axis", if item.is_some() { "self" } else { "none" })
                    .attr_opt("ptType", is_picture.then_some("node")),
            )
            .child(insets)
            .child(El::new("dgm:ruleLst"));
        if let Some(item) = item {
            El::new("dgm:forEach")
                .attr("axis", "des")
                .attr("ptType", "node asst")
                .attr("st", item + 1)
                .attr("cnt", 1)
                .child(node)
        } else {
            node
        }
    }

    fn placement_frame(&self) -> (f32, f32, f32, f32) {
        let (x, y, w, h) = self.frame;
        if self.rotation.rem_euclid(180.0) == 0.0 {
            return self.frame;
        }
        // SmartArt sizes the rotated bounds. Passing the unrotated rectangle makes vertical
        // shafts horizontal and can reduce a diagonal shaft to a dot.
        let (sin, cos) = self.rotation.to_radians().sin_cos();
        let width = w * cos.abs() + h * sin.abs();
        let height = w * sin.abs() + h * cos.abs();
        (x + (w - width) * 0.5, y + (h - height) * 0.5, width, height)
    }

    pub(super) fn line_style_index(&self) -> u32 {
        if matches!(self.preset, "line" | "lineInv") {
            2
        } else {
            u32::from(self.line.is_some())
        }
    }
}

fn parameter(name: &'static str, value: &'static str) -> El {
    El::new("dgm:param").attr("type", name).attr("val", value)
}

fn append_connector<'a>(nodes: &mut Vec<NativeNode<'a>>, connector: &DiagramConnector) {
    for (index, segment) in connector.points.windows(2).enumerate() {
        let [(x1, y1), (x2, y2)] = [segment[0], segment[1]];
        let (dx, dy) = (x2 - x1, y2 - y1);
        let length = dx.hypot(dy);
        if length < 0.01 {
            continue;
        }
        let rotation = dy.atan2(dx).to_degrees();
        let thickness = connector.width_pt.max(0.75);
        let (mid_x, mid_y) = ((x1 + x2) * 0.5, (y1 + y2) * 0.5);
        let (width, height) = if dx.abs() < 0.01 {
            (thickness, length)
        } else if dy.abs() < 0.01 {
            (length, thickness)
        } else {
            (dx.abs(), dy.abs())
        };
        let frame = (mid_x - width * 0.5, mid_y - height * 0.5, width, height);
        let mut segment =
            NativeNode::decoration(nodes.len(), frame, DiagramGeom::Rect, connector.color);
        if index == 0 {
            segment.model_id.clone_from(&connector.model_id);
        }
        if dx.abs() >= 0.01 && dy.abs() >= 0.01 {
            // Diagonal line presets use the two corners of the frame directly. Rotated thin
            // rectangles can turn into thick blocks when PowerPoint solves their bounds.
            segment.preset = if dx.signum() == dy.signum() {
                "line"
            } else {
                "lineInv"
            };
            segment.line = Some(connector.color);
        }
        nodes.push(segment);
        if connector.arrow_end && index + 2 == connector.points.len() {
            let head_length = crate::ARROWHEAD_LENGTH_PT.min(length);
            let frame = (
                x2 - dx / length * head_length * 0.5 - head_length * 0.5,
                y2 - dy / length * head_length * 0.5 - head_length * 0.5,
                head_length,
                head_length,
            );
            let mut arrow =
                NativeNode::decoration(nodes.len(), frame, DiagramGeom::Triangle, connector.color);
            arrow.rotation = rotation + 90.0;
            nodes.push(arrow);
        }
    }
}
