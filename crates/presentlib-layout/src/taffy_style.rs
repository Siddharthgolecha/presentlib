//! Conversion of computed styles into Taffy styles and Taffy tree construction.

use presentlib_ir::{Align, Justify, Length, Node, NodeKind};
use presentlib_style::{ComputedStyle, Display, FlexDirection, Position, StyledNode};
use taffy::prelude::*;

use crate::measure::MeasureCtx;

pub(crate) fn build_taffy_node(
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
    let mut ts = taffy::Style {
        display: match style.display {
            Display::None => taffy::Display::None,
            Display::Grid => taffy::Display::Grid,
            Display::Flex | Display::Stack | Display::Block => taffy::Display::Flex,
        },
        flex_direction: match style.flex_direction {
            FlexDirection::Row => taffy::FlexDirection::Row,
            FlexDirection::Column => taffy::FlexDirection::Column,
        },
        flex_wrap: if style.flex_wrap {
            taffy::FlexWrap::Wrap
        } else {
            taffy::FlexWrap::NoWrap
        },
        flex_grow: style.flex_grow,
        flex_shrink: style.flex_shrink,
        ..Default::default()
    };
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
        ts.grid_template_columns = columns
            .iter()
            .map(|w| minmax(length(0.0_f32), fr(*w)))
            .collect();
    }
    if style.grid_span > 1 {
        ts.grid_column = Line {
            start: GridPlacement::Auto,
            end: GridPlacement::Span(style.grid_span as u16),
        };
    }

    if matches!(node.kind, NodeKind::Connector { .. }) {
        ts.position = taffy::Position::Absolute;
        ts.size = Size {
            width: Dimension::Length(0.0),
            height: Dimension::Length(0.0),
        };
        return ts;
    }

    ts.size = Size {
        width: to_dim(style.width),
        height: to_dim(style.height),
    };
    if matches!(node.kind, NodeKind::Math { .. })
        && matches!(style.width, Length::Auto)
        && ts.align_self.is_none()
    {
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
        left: style.left.map(to_lpa).unwrap_or(LengthPercentageAuto::Auto),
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
