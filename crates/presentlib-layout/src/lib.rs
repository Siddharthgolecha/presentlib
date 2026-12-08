//! Taffy Flexbox/Grid layout engine + cosmic-text measurement + strict overflow linter.

pub mod text;

use cosmic_text::FontSystem;
use presentlib_ir::{
    Align, Diagnostic, DiagnosticLevel, Justify, Length, Node, NodeKind, Theme, Transition,
};
use presentlib_style::{ComputedStyle, Display, FlexDirection, Position, StyledDeck, StyledNode};
use serde::{Deserialize, Serialize};
use taffy::prelude::*;

#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LayoutNode {
    pub rect: Rect,
    pub node: Node,
    pub style: ComputedStyle,
    pub effective_font_size: f32,
    pub children: Vec<LayoutNode>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LayoutSlide {
    pub index: usize,
    pub name: Option<String>,
    pub notes: Option<String>,
    pub transition: Option<Transition>,
    pub width_pt: f32,
    pub height_pt: f32,
    pub root: LayoutNode,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LayoutDeck {
    pub title: Option<String>,
    pub theme: Theme,
    pub width_pt: f32,
    pub height_pt: f32,
    pub slides: Vec<LayoutSlide>,
    pub diagnostics: Vec<Diagnostic>,
}

#[derive(Clone)]
struct MeasureCtx {
    node: Node,
    style: ComputedStyle,
}

/// Resolve exact `(x, y, width, height)` in points for every node in the deck, and emit layout diagnostics.
pub fn layout_deck(styled: &StyledDeck) -> LayoutDeck {
    let mut font_system = FontSystem::new();
    layout_deck_with_fonts(styled, &mut font_system)
}

/// Like [`layout_deck`], but reuses an existing `cosmic_text::FontSystem` for sub-5ms incremental rebuilds.
pub fn layout_deck_with_fonts(styled: &StyledDeck, font_system: &mut FontSystem) -> LayoutDeck {
    let mut slides = Vec::with_capacity(styled.slides.len());
    let mut diagnostics = Vec::new();

    for (slide_idx, s) in styled.slides.iter().enumerate() {
        let mut tree: TaffyTree<MeasureCtx> = TaffyTree::new();
        let root_id = build_taffy_node(&mut tree, &s.root, false);

        let avail = Size {
            width: AvailableSpace::Definite(styled.width_pt),
            height: AvailableSpace::Definite(styled.height_pt),
        };

        tree.compute_layout_with_measure(
            root_id,
            avail,
            |known_dims, available_space, _node_id, ctx, _style| {
                let Some(ctx) = ctx else {
                    return Size::ZERO;
                };
                measure_leaf(font_system, ctx, known_dims, available_space)
            },
        )
        .expect("taffy layout computation failed");

        let root = extract_layout_node(
            &tree,
            root_id,
            &s.root,
            0.0,
            0.0,
            font_system,
            slide_idx,
            styled.width_pt,
            styled.height_pt,
            &mut diagnostics,
        );

        slides.push(LayoutSlide {
            index: slide_idx,
            name: s.name.clone(),
            notes: s.notes.clone(),
            transition: s.transition,
            width_pt: styled.width_pt,
            height_pt: styled.height_pt,
            root,
        });
    }

    LayoutDeck {
        title: styled.title.clone(),
        theme: styled.theme.clone(),
        width_pt: styled.width_pt,
        height_pt: styled.height_pt,
        slides,
        diagnostics,
    }
}

fn build_taffy_node(
    tree: &mut TaffyTree<MeasureCtx>,
    styled: &StyledNode,
    parent_is_stack: bool,
) -> NodeId {
    let mut tstyle = to_taffy_style(&styled.node, &styled.style);
    if parent_is_stack {
        tstyle.position = taffy::Position::Absolute;
        if tstyle.inset.left == LengthPercentageAuto::Auto
            && tstyle.inset.right == LengthPercentageAuto::Auto
        {
            tstyle.inset.left = LengthPercentageAuto::Length(0.0);
            tstyle.inset.right = LengthPercentageAuto::Length(0.0);
        }
        if tstyle.inset.top == LengthPercentageAuto::Auto
            && tstyle.inset.bottom == LengthPercentageAuto::Auto
        {
            tstyle.inset.top = LengthPercentageAuto::Length(0.0);
            tstyle.inset.bottom = LengthPercentageAuto::Length(0.0);
        }
    }

    if styled.children.is_empty() {
        let ctx = MeasureCtx {
            node: styled.node.clone(),
            style: styled.style.clone(),
        };
        tree.new_leaf_with_context(tstyle, ctx)
            .expect("create taffy leaf")
    } else {
        let is_stack = styled.style.display == Display::Stack;
        let child_ids: Vec<NodeId> = styled
            .children
            .iter()
            .map(|c| build_taffy_node(tree, c, is_stack))
            .collect();
        tree.new_with_children(tstyle, &child_ids)
            .expect("create taffy container")
    }
}

fn to_taffy_style(node: &Node, style: &ComputedStyle) -> taffy::Style {
    let mut ts = taffy::Style::default();

    ts.display = match style.display {
        Display::None => taffy::Display::None,
        Display::Grid => taffy::Display::Grid,
        Display::Flex | Display::Stack | Display::Block => taffy::Display::Flex,
    };

    ts.flex_direction = match style.flex_direction {
        FlexDirection::Row => taffy::FlexDirection::Row,
        FlexDirection::Column => taffy::FlexDirection::Column,
    };

    ts.flex_wrap = if style.flex_wrap {
        taffy::FlexWrap::Wrap
    } else {
        taffy::FlexWrap::NoWrap
    };

    ts.flex_grow = style.flex_grow;
    ts.flex_shrink = style.flex_shrink;
    if style.flex_grow > 0.0 {
        ts.flex_basis = Dimension::Length(0.0);
        if style.min_width.is_none() {
            ts.min_size.width = Dimension::Length(0.0);
        }
        if style.min_height.is_none() {
            ts.min_size.height = Dimension::Length(0.0);
        }
    }

    ts.align_items = Some(match style.align_items {
        Align::Start => AlignItems::FlexStart,
        Align::Center => AlignItems::Center,
        Align::End => AlignItems::FlexEnd,
        Align::Stretch => AlignItems::Stretch,
        Align::Baseline => AlignItems::Baseline,
    });

    ts.align_self = style.align_self.map(|a| match a {
        Align::Start => AlignSelf::FlexStart,
        Align::Center => AlignSelf::Center,
        Align::End => AlignSelf::FlexEnd,
        Align::Stretch => AlignSelf::Stretch,
        Align::Baseline => AlignSelf::Baseline,
    });

    ts.justify_content = Some(match style.justify_content {
        Justify::Start => JustifyContent::FlexStart,
        Justify::Center => JustifyContent::Center,
        Justify::End => JustifyContent::FlexEnd,
        Justify::SpaceBetween => JustifyContent::SpaceBetween,
        Justify::SpaceAround => JustifyContent::SpaceAround,
        Justify::SpaceEvenly => JustifyContent::SpaceEvenly,
    });

    ts.gap = Size {
        width: LengthPercentage::Length(style.column_gap),
        height: LengthPercentage::Length(style.row_gap),
    };

    if let NodeKind::Grid { columns, .. } = &node.kind {
        ts.grid_template_columns = columns.iter().map(|w| minmax(length(0.0_f32), fr(*w))).collect();
    }
    if style.grid_span > 1 {
        ts.grid_column = Line {
            start: GridPlacement::Auto,
            end: GridPlacement::Span(style.grid_span as u16),
        };
    }

    ts.size = Size {
        width: to_dim(style.width),
        height: to_dim(style.height),
    };
    if matches!(node.kind, NodeKind::Math { .. }) && matches!(style.width, Length::Auto) && ts.align_self.is_none() {
        ts.align_self = Some(AlignSelf::Center);
    }
    if let Some(w) = style.min_width {
        ts.min_size.width = to_dim(w);
    }
    if let Some(h) = style.min_height {
        ts.min_size.height = to_dim(h);
    }
    if let Some(w) = style.max_width {
        ts.max_size.width = to_dim(w);
    }
    if let Some(h) = style.max_height {
        ts.max_size.height = to_dim(h);
    }

    ts.padding = taffy::Rect {
        top: LengthPercentage::Length(style.padding.top),
        right: LengthPercentage::Length(style.padding.right),
        bottom: LengthPercentage::Length(style.padding.bottom),
        left: LengthPercentage::Length(style.padding.left),
    };

    ts.margin = taffy::Rect {
        top: LengthPercentageAuto::Length(style.margin.top),
        right: LengthPercentageAuto::Length(style.margin.right),
        bottom: LengthPercentageAuto::Length(style.margin.bottom),
        left: LengthPercentageAuto::Length(style.margin.left),
    };

    ts.position = match style.position {
        Position::Relative => taffy::Position::Relative,
        Position::Absolute => taffy::Position::Absolute,
    };
    ts.inset = taffy::Rect {
        top: style.top.map(to_lpa).unwrap_or(LengthPercentageAuto::Auto),
        right: style
            .right
            .map(to_lpa)
            .unwrap_or(LengthPercentageAuto::Auto),
        bottom: style
            .bottom
            .map(to_lpa)
            .unwrap_or(LengthPercentageAuto::Auto),
        left: style
            .left
            .map(to_lpa)
            .unwrap_or(LengthPercentageAuto::Auto),
    };

    ts
}

fn to_dim(l: Length) -> Dimension {
    match l {
        Length::Pt(v) => Dimension::Length(v),
        Length::Percent(p) => Dimension::Percent(p / 100.0),
        Length::Auto => Dimension::Auto,
    }
}

fn to_lpa(l: Length) -> LengthPercentageAuto {
    match l {
        Length::Pt(v) => LengthPercentageAuto::Length(v),
        Length::Percent(p) => LengthPercentageAuto::Percent(p / 100.0),
        Length::Auto => LengthPercentageAuto::Auto,
    }
}

fn measure_leaf(
    font_system: &mut FontSystem,
    ctx: &MeasureCtx,
    known_dims: Size<Option<f32>>,
    available_space: Size<AvailableSpace>,
) -> Size<f32> {
    let pad_h = ctx.style.padding.horizontal();
    let pad_v = ctx.style.padding.vertical();

    let max_content_w = known_dims
        .width
        .or(match available_space.width {
            AvailableSpace::Definite(w) => Some(w),
            _ => None,
        })
        .map(|w| (w - pad_h).max(1.0));

    match &ctx.node.kind {
        NodeKind::Text {
            paragraphs, wrap, ..
        } => {
            let (tw, th) =
                text::measure_paragraphs(font_system, paragraphs, &ctx.style, None, max_content_w, *wrap);
            Size {
                width: known_dims.width.unwrap_or(tw + pad_h),
                height: known_dims.height.unwrap_or(th + pad_v),
            }
        }
        NodeKind::Bullets {
            items,
            marker,
            indent_pt,
            item_gap_pt,
        } => {
            let (bw, bh) = text::measure_bullets(
                font_system,
                items,
                *marker,
                *indent_pt,
                *item_gap_pt,
                &ctx.style,
                max_content_w,
            );
            Size {
                width: known_dims.width.unwrap_or(bw + pad_h),
                height: known_dims.height.unwrap_or(bh + pad_v),
            }
        }
        NodeKind::Divider {
            vertical,
            thickness_pt,
        } => {
            if *vertical {
                Size {
                    width: known_dims.width.unwrap_or(*thickness_pt),
                    height: known_dims.height.unwrap_or(20.0),
                }
            } else {
                Size {
                    width: known_dims.width.unwrap_or(20.0),
                    height: known_dims.height.unwrap_or(*thickness_pt),
                }
            }
        }
        NodeKind::Shape { label, .. } => {
            let (lw, lh) = if let Some(paras) = label {
                text::measure_paragraphs(font_system, paras, &ctx.style, None, max_content_w, true)
            } else {
                (60.0, 40.0)
            };
            Size {
                width: known_dims.width.unwrap_or(lw + pad_h),
                height: known_dims.height.unwrap_or(lh + pad_v),
            }
        }
        NodeKind::Image { .. } => Size {
            width: known_dims.width.unwrap_or(160.0),
            height: known_dims.height.unwrap_or(100.0),
        },
        NodeKind::Spacer => Size {
            width: known_dims.width.unwrap_or(0.0),
            height: known_dims.height.unwrap_or(0.0),
        },
        NodeKind::Math { latex } => {
            let (mw, mh) = presentlib_math::measure_math(latex, ctx.style.font_size);
            Size {
                width: known_dims.width.unwrap_or(mw + pad_h),
                height: known_dims.height.unwrap_or(mh + pad_v),
            }
        }
        NodeKind::Chart(_) => Size {
            width: known_dims.width.unwrap_or(max_content_w.unwrap_or(320.0)),
            height: known_dims.height.unwrap_or(200.0),
        },
        NodeKind::Table { rows, .. } => {
            let row_h = ctx.style.font_size * 1.45 + 10.0;
            let h = (rows.len().max(1) as f32) * row_h;
            Size {
                width: known_dims.width.unwrap_or(max_content_w.unwrap_or(480.0) + pad_h),
                height: known_dims.height.unwrap_or(h + pad_v),
            }
        }
        _ => Size {
            width: known_dims.width.unwrap_or(0.0),
            height: known_dims.height.unwrap_or(0.0),
        },
    }
}

#[allow(clippy::too_many_arguments)]
fn extract_layout_node(
    tree: &TaffyTree<MeasureCtx>,
    node_id: NodeId,
    styled: &StyledNode,
    origin_x: f32,
    origin_y: f32,
    font_system: &mut FontSystem,
    slide_idx: usize,
    slide_w: f32,
    slide_h: f32,
    diagnostics: &mut Vec<Diagnostic>,
) -> LayoutNode {
    let layout = tree.layout(node_id).expect("read taffy layout");
    let rect = Rect {
        x: origin_x + layout.location.x,
        y: origin_y + layout.location.y,
        width: layout.size.width,
        height: layout.size.height,
    };

    // Bounds check against slide canvas (1pt tolerance)
    if styled.node.tag != "slide"
        && (rect.x < -1.0
            || rect.y < -1.0
            || rect.x + rect.width > slide_w + 1.0
            || rect.y + rect.height > slide_h + 1.0)
    {
        diagnostics.push(Diagnostic {
            level: DiagnosticLevel::Warning,
            slide: Some(slide_idx + 1),
            node_id: styled.node.id.clone(),
            span: styled.node.span,
            message: format!(
                "<{}> extends outside slide bounds ({:.1}, {:.1}, {:.1}x{:.1} vs {:.0}x{:.0})",
                styled.node.tag, rect.x, rect.y, rect.width, rect.height, slide_w, slide_h
            ),
        });
    }

    // Text overflow & autofit check
    let mut effective_font_size = styled.style.font_size;
    if let NodeKind::Text {
        paragraphs,
        wrap,
        autofit,
        ..
    } = &styled.node.kind
    {
        let inner_w = (rect.width - styled.style.padding.horizontal()).max(1.0);
        let inner_h = (rect.height - styled.style.padding.vertical()).max(1.0);
        if *autofit {
            effective_font_size = text::autofit_font_size(
                font_system,
                paragraphs,
                &styled.style,
                inner_w,
                inner_h,
                *wrap,
            );
        } else {
            let (_, req_h) = text::measure_paragraphs(
                font_system,
                paragraphs,
                &styled.style,
                None,
                Some(inner_w),
                *wrap,
            );
            if req_h > inner_h + 2.5 {
                diagnostics.push(Diagnostic {
                    level: DiagnosticLevel::Warning,
                    slide: Some(slide_idx + 1),
                    node_id: styled.node.id.clone(),
                    span: styled.node.span,
                    message: format!(
                        "<{}> text overflows box vertically (needs {:.1}pt, has {:.1}pt)",
                        styled.node.tag, req_h, inner_h
                    ),
                });
            }
        }
    }

    let child_ids = tree.children(node_id).unwrap_or_default();
    let children = child_ids
        .into_iter()
        .zip(styled.children.iter())
        .map(|(cid, cstyled)| {
            extract_layout_node(
                tree,
                cid,
                cstyled,
                rect.x,
                rect.y,
                font_system,
                slide_idx,
                slide_w,
                slide_h,
                diagnostics,
            )
        })
        .collect();

    LayoutNode {
        rect,
        node: styled.node.clone(),
        style: styled.style.clone(),
        effective_font_size,
        children,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use presentlib_parse::parse_deck_str;
    use presentlib_style::style_deck;

    #[test]
    fn lays_out_row_with_spacer_inside_slide_bounds() {
        let html = r#"
        <deck title="Layout Test">
          <slide padding="24pt" gap="12pt">
            <row align="center">
              <h1>Title</h1>
              <spacer />
              <p>Right</p>
            </row>
          </slide>
        </deck>
        "#;
        let deck = parse_deck_str(html, None).unwrap();
        let styled = style_deck(&deck);
        let laid = layout_deck(&styled);
        assert!(laid.diagnostics.is_empty(), "diagnostics: {:?}", laid.diagnostics);
        let row = &laid.slides[0].root.children[0];
        assert!((row.rect.x - 24.0).abs() < 0.5);
        assert!((row.rect.width - (960.0 - 48.0)).abs() < 0.5);
        let right_text = &row.children[2];
        assert!(right_text.rect.x > 800.0);
    }

    #[test]
    fn detects_vertical_text_overflow() {
        let html = r#"
        <deck>
          <slide padding="24pt">
            <p width="120pt" height="14pt">This is a very long paragraph that will definitely wrap onto multiple lines and overflow a 14pt box.</p>
          </slide>
        </deck>
        "#;
        let deck = parse_deck_str(html, None).unwrap();
        let styled = style_deck(&deck);
        let laid = layout_deck(&styled);
        assert!(!laid.diagnostics.is_empty());
        assert!(laid.diagnostics[0].message.contains("overflows"));
    }
}
