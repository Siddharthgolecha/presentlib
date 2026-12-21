//! Conversion of computed styles into Taffy styles and Taffy tree construction.

use presentlib_ir::{Align, Justify, Length, Node, NodeKind};
use presentlib_style::{
    ComputedStyle, Display, FlexDirection, GridAreas, GridBreadth, GridFlow, GridLine, GridTrack,
    Position, StyledNode,
};
use taffy::prelude::*;

use crate::measure::MeasureCtx;

pub(crate) fn build_taffy_node(
    tree: &mut TaffyTree<MeasureCtx>,
    styled: &StyledNode,
    parent_is_stack: bool,
    parent_areas: Option<&GridAreas>,
    protect_flex_row: bool,
) -> taffy::TaffyResult<NodeId> {
    let mut tstyle = to_taffy_style(&styled.node, &styled.style, protect_flex_row);
    apply_placement(&mut tstyle, &styled.style, parent_areas);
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
    } else {
        let is_stack = styled.style.display == Display::Stack;
        let areas = (styled.style.display == Display::Grid).then_some(&styled.style.grid_areas);
        let protect_flex_row = styled.style.display == Display::Flex
            && matches!(
                styled.style.flex_direction,
                FlexDirection::Column | FlexDirection::ColumnReverse
            )
            && styled.children.iter().any(|child| {
                matches!(child.node.kind, NodeKind::Spacer)
                    && child.style.display != Display::None
                    && child.style.flex_grow > 0.0
            });
        let child_ids: Vec<NodeId> = layout_child_order(styled)
            .into_iter()
            .map(|index| {
                build_taffy_node(
                    tree,
                    &styled.children[index],
                    is_stack,
                    areas,
                    protect_flex_row,
                )
            })
            .collect::<taffy::TaffyResult<_>>()?;
        tree.new_with_children(tstyle, &child_ids)
    }
}

/// Only the layout engine uses this order. Keep source order for selection and reading order.
pub(crate) fn layout_child_order(styled: &StyledNode) -> Vec<usize> {
    let mut indices: Vec<_> = (0..styled.children.len()).collect();
    if matches!(styled.style.display, Display::Flex | Display::Grid) {
        indices.sort_by_key(|&index| styled.children[index].style.order);
    }
    indices
}

fn to_taffy_style(node: &Node, style: &ComputedStyle, protect_flex_row: bool) -> Style {
    let mut ts = Style {
        display: match style.display {
            Display::None => taffy::Display::None,
            Display::Grid => taffy::Display::Grid,
            Display::Block if style.explicit_block => taffy::Display::Block,
            Display::Flex | Display::Stack | Display::Block => taffy::Display::Flex,
        },
        flex_direction: match style.flex_direction {
            FlexDirection::Row if style.dir == presentlib_ir::TextDir::Rtl => {
                taffy::FlexDirection::RowReverse
            }
            FlexDirection::RowReverse if style.dir == presentlib_ir::TextDir::Rtl => {
                taffy::FlexDirection::Row
            }
            FlexDirection::Row => taffy::FlexDirection::Row,
            FlexDirection::Column => taffy::FlexDirection::Column,
            FlexDirection::RowReverse => taffy::FlexDirection::RowReverse,
            FlexDirection::ColumnReverse => taffy::FlexDirection::ColumnReverse,
        },
        flex_wrap: if style.flex_wrap_reverse {
            FlexWrap::WrapReverse
        } else if style.flex_wrap {
            FlexWrap::Wrap
        } else {
            FlexWrap::NoWrap
        },
        flex_grow: style.flex_grow,
        flex_shrink: style.flex_shrink,
        aspect_ratio: style.aspect_ratio,
        box_sizing: if style.content_box {
            BoxSizing::ContentBox
        } else {
            BoxSizing::BorderBox
        },
        ..Default::default()
    };
    apply_flex_growth(&mut ts, style, protect_flex_row);
    apply_alignment(&mut ts, style);
    apply_grid(&mut ts, node, style);

    if matches!(node.kind, NodeKind::Connector { .. }) {
        ts.position = taffy::Position::Absolute;
        ts.size = Size {
            width: Dimension::Length(0.0),
            height: Dimension::Length(0.0),
        };
        return ts;
    }

    if matches!(node.kind, NodeKind::Spacer)
        && style.flex_grow > 0.0
        && style.width == Length::Auto
        && style.height == Length::Auto
    {
        // Taffy floors a flexible item's intrinsic contribution by the parent's
        // insets. Empty spacers contribute only their flex basis and can still grow.
        ts.overflow = taffy::geometry::Point {
            x: taffy::Overflow::Hidden,
            y: taffy::Overflow::Hidden,
        };
    }

    apply_sizing(&mut ts, node, style);
    apply_box_model(&mut ts, style);
    apply_positioning(&mut ts, style);
    ts
}

/// Growing items share free space from a zero basis, subject to their minimum size.
fn apply_flex_growth(ts: &mut Style, style: &ComputedStyle, protect_flex_row: bool) {
    if let Some(basis) = style.flex_basis {
        ts.flex_basis = to_dim(basis);
        return;
    }
    if style.flex_grow <= 0.0 {
        return;
    }
    ts.flex_basis = Dimension::Length(0.0);
    ts.min_size.width = Dimension::Length(0.0);
    // A spacer only gets the free space left after a growing row fits its content.
    if !protect_flex_row
        || style.display != Display::Flex
        || !matches!(
            style.flex_direction,
            FlexDirection::Row | FlexDirection::RowReverse
        )
    {
        ts.min_size.height = Dimension::Length(0.0);
    }
}

fn apply_alignment(ts: &mut Style, style: &ComputedStyle) {
    ts.align_items = Some(to_align(style.align_items));
    ts.align_self = style.align_self.map(to_align);
    ts.justify_items = style.justify_items.map(to_align);
    ts.justify_self = style.justify_self.map(to_align);
    ts.justify_content = Some(to_justify(style.justify_content));
    ts.align_content = style.align_content.map(to_justify);
}

fn to_align(value: Align) -> AlignItems {
    match value {
        Align::Start => AlignItems::FlexStart,
        Align::Center => AlignItems::Center,
        Align::End => AlignItems::FlexEnd,
        Align::Stretch => AlignItems::Stretch,
        Align::Baseline => AlignItems::Baseline,
    }
}

fn to_justify(value: Justify) -> JustifyContent {
    match value {
        Justify::Start => JustifyContent::FlexStart,
        Justify::Center => JustifyContent::Center,
        Justify::End => JustifyContent::FlexEnd,
        Justify::SpaceBetween => JustifyContent::SpaceBetween,
        Justify::SpaceAround => JustifyContent::SpaceAround,
        Justify::SpaceEvenly => JustifyContent::SpaceEvenly,
        Justify::Stretch => JustifyContent::Stretch,
    }
}

fn apply_grid(ts: &mut Style, node: &Node, style: &ComputedStyle) {
    let gap = |value, is_percentage| {
        if is_percentage {
            percent(value / 100.0)
        } else {
            length(value)
        }
    };
    ts.gap = Size {
        width: gap(style.column_gap, style.column_gap_percent),
        height: gap(style.row_gap, style.row_gap_percent),
    };
    if style.display != Display::Grid {
        return;
    }
    ts.grid_template_columns = if let Some(ref tracks) = style.grid_template_columns {
        tracks
            .iter()
            .copied()
            .map(grid_track)
            .map(Into::into)
            .collect()
    } else if style.grid_areas.columns != 0 {
        Vec::new()
    } else if let NodeKind::Grid { columns, .. } = &node.kind {
        columns
            .iter()
            .map(|w| minmax(length(0.0_f32), fr(*w)))
            .collect()
    } else {
        vec![minmax(length(0.0_f32), fr(1.0_f32)); 2]
    };
    ts.grid_template_rows = style
        .grid_template_rows
        .iter()
        .flatten()
        .copied()
        .map(grid_track)
        .map(Into::into)
        .collect();
    if ts.grid_template_columns.len() < style.grid_areas.columns {
        ts.grid_template_columns
            .resize(style.grid_areas.columns, auto());
    }
    if ts.grid_template_rows.len() < style.grid_areas.rows {
        ts.grid_template_rows.resize(style.grid_areas.rows, auto());
    }
    ts.grid_auto_columns = style
        .grid_auto_columns
        .iter()
        .copied()
        .map(grid_track)
        .collect();
    ts.grid_auto_rows = style
        .grid_auto_rows
        .iter()
        .copied()
        .map(grid_track)
        .collect();
    ts.grid_auto_flow = match style.grid_flow {
        GridFlow::Row => GridAutoFlow::Row,
        GridFlow::Column => GridAutoFlow::Column,
        GridFlow::RowDense => GridAutoFlow::RowDense,
        GridFlow::ColumnDense => GridAutoFlow::ColumnDense,
    };
}

fn grid_track(track: GridTrack) -> NonRepeatedTrackSizingFunction {
    match track {
        GridTrack::Fr(w) => minmax(length(0.0_f32), fr(w)),
        GridTrack::Pt(v) => length(v),
        GridTrack::Percent(p) => percent(p / 100.0),
        GridTrack::MinContent => min_content(),
        GridTrack::MaxContent => max_content(),
        GridTrack::MinMax(min, max) => minmax(grid_min(min), grid_max(max)),
    }
}

fn grid_min(value: GridBreadth) -> MinTrackSizingFunction {
    match value {
        GridBreadth::Auto | GridBreadth::Fr(_) => auto(),
        GridBreadth::MinContent => min_content(),
        GridBreadth::MaxContent => max_content(),
        GridBreadth::Pt(v) => length(finite_or_zero(v).max(0.0)),
        GridBreadth::Percent(p) => percent((finite_or_zero(p) / 100.0).max(0.0)),
    }
}

fn grid_max(value: GridBreadth) -> MaxTrackSizingFunction {
    match value {
        GridBreadth::Auto => auto(),
        GridBreadth::MinContent => min_content(),
        GridBreadth::MaxContent => max_content(),
        GridBreadth::Pt(v) => length(finite_or_zero(v).max(0.0)),
        GridBreadth::Percent(p) => percent((finite_or_zero(p) / 100.0).max(0.0)),
        GridBreadth::Fr(w) => fr(finite_or_zero(w).max(0.0)),
    }
}

fn finite_or_zero(v: f32) -> f32 {
    if v.is_finite() { v } else { 0.0 }
}

fn normalize_grid_pair(pair: [GridLine; 2], is_absolute: bool) -> [GridLine; 2] {
    match pair {
        // Avoid taffy 0.7.7 CellOccupancyMatrix negative-implicit underflow on `(Auto, Line(n))`.
        [GridLine::Auto, GridLine::Line(n)] if !is_absolute => {
            [GridLine::Span(1), GridLine::Line(n)]
        }
        other => other,
    }
}

fn apply_placement(ts: &mut Style, style: &ComputedStyle, parent_areas: Option<&GridAreas>) {
    let is_absolute = style.position == Position::Absolute;
    let area = style
        .grid_area
        .as_ref()
        .zip(parent_areas)
        .and_then(|(name, areas)| areas.areas.iter().find(|area| &area.name == name));
    if let Some(lines) = style.grid_row.or_else(|| area.map(|area| area.row)) {
        ts.grid_row = grid_placement(normalize_grid_pair(lines, is_absolute));
    }
    if let Some(lines) = style.grid_column.or_else(|| area.map(|area| area.column)) {
        ts.grid_column = grid_placement(normalize_grid_pair(lines, is_absolute));
    } else if style.grid_span > 1 {
        ts.grid_column = grid_placement([
            GridLine::Auto,
            GridLine::Span(style.grid_span.min(1024) as u16),
        ]);
    }
}

fn grid_placement([start, end]: [GridLine; 2]) -> Line<GridPlacement> {
    let placement = |value| match value {
        GridLine::Auto => GridPlacement::Auto,
        GridLine::Line(n) => line(n),
        GridLine::Span(n) => span(n),
    };
    Line {
        start: placement(start),
        end: placement(end),
    }
}

fn apply_sizing(ts: &mut Style, node: &Node, style: &ComputedStyle) {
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
}

fn apply_box_model(ts: &mut Style, style: &ComputedStyle) {
    let padding = |index: usize, points| match style.padding_lengths[index] {
        Some(Length::Percent(p)) => percent(p / 100.0),
        _ => length(points),
    };
    let margin = |index: usize, points| {
        style.margin_lengths[index]
            .map(to_lpa)
            .unwrap_or_else(|| length(points))
    };
    ts.padding = Rect {
        top: padding(0, style.padding.top),
        right: padding(1, style.padding.right),
        bottom: padding(2, style.padding.bottom),
        left: padding(3, style.padding.left),
    };
    ts.margin = Rect {
        top: margin(0, style.margin.top),
        right: margin(1, style.margin.right),
        bottom: margin(2, style.margin.bottom),
        left: margin(3, style.margin.left),
    };
}

fn apply_positioning(ts: &mut Style, style: &ComputedStyle) {
    ts.position = match style.position {
        Position::Static | Position::Relative => taffy::Position::Relative,
        Position::Absolute => taffy::Position::Absolute,
    };
    if style.position == Position::Static {
        return;
    }
    let inset = |side: Option<Length>| side.map(to_lpa).unwrap_or(LengthPercentageAuto::Auto);
    ts.inset = Rect {
        top: inset(style.top),
        right: inset(style.right),
        bottom: inset(style.bottom),
        left: inset(style.left),
    };
}

fn to_dim(l: Length) -> Dimension {
    match l {
        Length::Pt(v) if v.is_finite() => Dimension::Length(v),
        Length::Percent(p) if p.is_finite() => Dimension::Percent(p / 100.0),
        _ => Dimension::Auto,
    }
}

fn to_lpa(l: Length) -> LengthPercentageAuto {
    match l {
        Length::Pt(v) if v.is_finite() => LengthPercentageAuto::Length(v),
        Length::Percent(p) if p.is_finite() => LengthPercentageAuto::Percent(p / 100.0),
        _ => LengthPercentageAuto::Auto,
    }
}
