//! Conversion of computed styles into Taffy styles and Taffy tree construction.

use presentlib_ir::{Align, Justify, Length, Node, NodeKind};
use presentlib_style::{
    ComputedStyle, Display, FlexDirection, GridAreas, GridAutoRepeat, GridBreadth, GridFlow,
    GridLine, GridTrack, LayoutMathProperty, Position, StyledNode,
};
use taffy::prelude::*;
use taffy::style::{GridTemplateAreas, GridTemplateRepetition, RepetitionCount};

use crate::layout_tree::{IntrinsicConstraints, LayoutTree};
use crate::measure::MeasureCtx;

#[derive(Clone, Copy)]
pub(crate) struct GridParentContext {
    columns: usize,
    column_gap: LengthPercentage,
    explicit_columns: bool,
    rows: usize,
    row_gap: LengthPercentage,
    explicit_rows: bool,
}

pub(crate) fn build_taffy_node(
    tree: &mut LayoutTree,
    styled: &StyledNode,
    parent_is_stack: bool,
    parent_areas: Option<&GridAreas>,
    protect_flex_row: bool,
    parent_flex_direction: Option<FlexDirection>,
    parent_grid: Option<GridParentContext>,
) -> NodeId {
    let mut tstyle = to_taffy_style(
        &styled.node,
        &styled.style,
        protect_flex_row,
        parent_flex_direction,
        parent_grid,
    );
    apply_placement(&mut tstyle, &styled.style, parent_areas);
    apply_math_lengths(tree, &mut tstyle, &styled.style);
    if parent_is_stack {
        tstyle.position = taffy::Position::Absolute;
        if tstyle.inset.left == LengthPercentageAuto::auto()
            && tstyle.inset.right == LengthPercentageAuto::auto()
        {
            tstyle.inset.left = LengthPercentageAuto::length(0.0);
            tstyle.inset.right = LengthPercentageAuto::length(0.0);
        }
        if tstyle.inset.top == LengthPercentageAuto::auto()
            && tstyle.inset.bottom == LengthPercentageAuto::auto()
        {
            tstyle.inset.top = LengthPercentageAuto::length(0.0);
            tstyle.inset.bottom = LengthPercentageAuto::length(0.0);
        }
    }

    if styled.children.is_empty() {
        let ctx = MeasureCtx {
            node: styled.node.clone(),
            style: styled.style.clone(),
        };
        tree.add(
            tstyle,
            Vec::new(),
            Some(ctx),
            intrinsic_constraints(&styled.style, parent_flex_direction),
            styled.node.clone(),
            styled.style.grid_template_columns_subgrid,
            has_explicit_grid_columns(&styled.node, &styled.style, parent_grid),
            styled.style.grid_template_rows_subgrid,
            has_explicit_grid_rows(&styled.node, &styled.style, parent_grid),
        )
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
        let grid_context = (styled.style.display == Display::Grid).then(|| GridParentContext {
            columns: if styled.style.grid_template_columns_subgrid {
                initial_subgrid_column_count(&styled.style, parent_grid.map_or(0, |p| p.columns))
            } else {
                explicit_grid_column_count(&styled.node, &styled.style)
            },
            column_gap: tstyle.gap.width,
            explicit_columns: has_explicit_grid_columns(&styled.node, &styled.style, parent_grid),
            rows: if styled.style.grid_template_rows_subgrid {
                initial_subgrid_row_count(&styled.style, parent_grid.map_or(0, |p| p.rows))
            } else {
                explicit_grid_row_count(&styled.style)
            },
            row_gap: tstyle.gap.height,
            explicit_rows: has_explicit_grid_rows(&styled.node, &styled.style, parent_grid),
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
                    (styled.style.display == Display::Flex).then_some(styled.style.flex_direction),
                    grid_context,
                )
            })
            .collect();
        tree.add(
            tstyle,
            child_ids,
            None,
            intrinsic_constraints(&styled.style, parent_flex_direction),
            styled.node.clone(),
            styled.style.grid_template_columns_subgrid,
            has_explicit_grid_columns(&styled.node, &styled.style, parent_grid),
            styled.style.grid_template_rows_subgrid,
            has_explicit_grid_rows(&styled.node, &styled.style, parent_grid),
        )
    }
}

fn intrinsic_constraints(
    style: &ComputedStyle,
    parent_flex_direction: Option<FlexDirection>,
) -> IntrinsicConstraints {
    let min_width_is_auto = style
        .min_width
        .is_none_or(|min| matches!(min, Length::Auto));
    let min_height_is_auto = style
        .min_height
        .is_none_or(|min| matches!(min, Length::Auto));
    let flex_basis_min_width = style.flex_basis_content
        && style.position != Position::Absolute
        && min_width_is_auto
        && style.min_width_intrinsic.is_none()
        && matches!(
            parent_flex_direction,
            Some(FlexDirection::Row | FlexDirection::RowReverse)
        );
    let flex_basis_min_height = style.flex_basis_content
        && style.position != Position::Absolute
        && min_height_is_auto
        && style.min_height_intrinsic.is_none()
        && matches!(
            parent_flex_direction,
            Some(FlexDirection::Column | FlexDirection::ColumnReverse)
        );
    IntrinsicConstraints {
        min_width: style.min_width_intrinsic,
        max_width: style.max_width_intrinsic,
        min_height: style.min_height_intrinsic,
        max_height: style.max_height_intrinsic,
        flex_basis_min_width,
        flex_basis_min_height,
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

fn to_taffy_style(
    node: &Node,
    style: &ComputedStyle,
    protect_flex_row: bool,
    parent_flex_direction: Option<FlexDirection>,
    parent_grid: Option<GridParentContext>,
) -> Style {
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
    apply_grid(&mut ts, node, style, parent_grid);

    if matches!(node.kind, NodeKind::Connector { .. }) {
        ts.position = taffy::Position::Absolute;
        ts.size = Size {
            width: Dimension::length(0.0),
            height: Dimension::length(0.0),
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

    apply_sizing(&mut ts, style, parent_flex_direction);
    apply_box_model(&mut ts, style);
    apply_positioning(&mut ts, style);
    ts
}

/// Growing items share free space from a zero basis, subject to their minimum size.
fn apply_flex_growth(ts: &mut Style, style: &ComputedStyle, protect_flex_row: bool) {
    if style.flex_basis_content {
        ts.flex_basis = Dimension::max_content();
        return;
    }
    if let Some(basis) = style.flex_basis {
        ts.flex_basis = to_dim(basis);
        return;
    }
    if style.flex_grow <= 0.0 {
        return;
    }
    ts.flex_basis = Dimension::length(0.0);
    ts.min_size.width = LengthPercentageAuto::length(0.0);
    // A spacer only gets the free space left after a growing row fits its content.
    if !protect_flex_row
        || style.display != Display::Flex
        || !matches!(
            style.flex_direction,
            FlexDirection::Row | FlexDirection::RowReverse
        )
    {
        ts.min_size.height = LengthPercentageAuto::length(0.0);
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
        Align::Start => AlignItems::FLEX_START,
        Align::Center => AlignItems::CENTER,
        Align::End => AlignItems::FLEX_END,
        Align::Stretch => AlignItems::STRETCH,
        Align::Baseline => AlignItems::BASELINE,
    }
}

fn to_justify(value: Justify) -> JustifyContent {
    match value {
        Justify::Start => JustifyContent::FLEX_START,
        Justify::Center => JustifyContent::CENTER,
        Justify::End => JustifyContent::FLEX_END,
        Justify::SpaceBetween => JustifyContent::SPACE_BETWEEN,
        Justify::SpaceAround => JustifyContent::SPACE_AROUND,
        Justify::SpaceEvenly => JustifyContent::SPACE_EVENLY,
        Justify::Stretch => JustifyContent::STRETCH,
    }
}

fn apply_grid(
    ts: &mut Style,
    node: &Node,
    style: &ComputedStyle,
    parent_grid: Option<GridParentContext>,
) {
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
    if style.grid_template_columns_subgrid {
        let inherited = parent_grid.map_or(2, |parent| parent.columns);
        let count = initial_subgrid_column_count(style, inherited).clamp(1, 1024);
        ts.grid_template_columns = vec![auto(); count];
        if let Some(parent) = parent_grid {
            ts.gap.width = parent.column_gap;
        }
    } else {
        ts.grid_template_columns = if let Some(ref tracks) = style.grid_template_columns {
            grid_template(tracks, style.grid_template_columns_repeat.as_ref())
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
    }
    if style.grid_template_rows_subgrid {
        let inherited = parent_grid.map_or(2, |parent| parent.rows);
        let count = initial_subgrid_row_count(style, inherited).clamp(1, 1024);
        ts.grid_template_rows = vec![auto(); count];
        if let Some(parent) = parent_grid {
            ts.gap.height = parent.row_gap;
        }
    } else {
        ts.grid_template_rows = grid_template(
            style.grid_template_rows.as_deref().unwrap_or_default(),
            style.grid_template_rows_repeat.as_ref(),
        );
    }
    let area_columns = style.grid_areas.columns;
    let area_rows = style.grid_areas.rows;
    if style.grid_template_columns_repeat.is_none() && ts.grid_template_columns.len() < area_columns
    {
        ts.grid_template_columns.resize(area_columns, auto());
    }
    if style.grid_template_rows_repeat.is_none() && ts.grid_template_rows.len() < area_rows {
        ts.grid_template_rows.resize(area_rows, auto());
    }
    if (style.grid_template_columns_repeat.is_some() && area_columns != 0)
        || (style.grid_template_rows_repeat.is_some() && area_rows != 0)
    {
        // Count template area tracks after expanding repeats. Child placement has
        // already resolved the names to numbered lines.
        ts.grid_template_areas = Some(GridTemplateAreas {
            areas: Vec::new(),
            row_count: area_rows as u16,
            column_count: area_columns as u16,
        });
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

fn explicit_grid_column_count(node: &Node, style: &ComputedStyle) -> usize {
    let tracks = style.grid_template_columns.as_ref().map_or_else(
        || match &node.kind {
            NodeKind::Grid { columns, .. } => columns.len(),
            _ => 0,
        },
        Vec::len,
    );
    let repeated = style
        .grid_template_columns_repeat
        .as_ref()
        .map_or(0, |repeat| repeat.tracks.len());
    tracks
        .saturating_add(repeated)
        .max(style.grid_areas.columns)
        .max(1)
}

fn has_explicit_grid_columns(
    node: &Node,
    style: &ComputedStyle,
    parent_grid: Option<GridParentContext>,
) -> bool {
    if style.grid_template_columns_subgrid {
        return parent_grid.is_some_and(|parent| parent.explicit_columns);
    }
    if style.grid_template_columns_repeat.is_some() {
        return false;
    }
    style
        .grid_template_columns
        .as_ref()
        .is_some_and(|tracks| !tracks.is_empty())
        || style.grid_areas.columns != 0
        || (matches!(&node.kind, NodeKind::Grid { .. }) && node.attrs.contains_key("columns"))
}

fn explicit_grid_row_count(style: &ComputedStyle) -> usize {
    style
        .grid_template_rows
        .as_ref()
        .map_or(0, Vec::len)
        .saturating_add(
            style
                .grid_template_rows_repeat
                .as_ref()
                .map_or(0, |repeat| repeat.tracks.len()),
        )
        .max(style.grid_areas.rows)
        .max(1)
}

fn has_explicit_grid_rows(
    node: &Node,
    style: &ComputedStyle,
    parent_grid: Option<GridParentContext>,
) -> bool {
    if style.grid_template_rows_subgrid {
        return parent_grid.is_some_and(|parent| parent.explicit_rows);
    }
    if style.grid_template_rows_repeat.is_some() {
        return false;
    }
    style
        .grid_template_rows
        .as_ref()
        .is_some_and(|tracks| !tracks.is_empty())
        || style.grid_areas.rows != 0
        || matches!(&node.kind, NodeKind::Grid { .. }) && node.attrs.contains_key("rows")
}

fn initial_subgrid_column_count(style: &ComputedStyle, parent_columns: usize) -> usize {
    let parent_columns = parent_columns.clamp(1, 1024);
    let line = |line: GridLine| match line {
        GridLine::Line(value) if value > 0 => Some(value as usize),
        GridLine::Line(value) => {
            let line = parent_columns as i32 + 2 + i32::from(value);
            (line > 0).then_some(line as usize)
        }
        GridLine::Auto | GridLine::Span(_) => None,
    };
    if let Some([start, end]) = style.grid_column {
        let span = match (line(start), end) {
            (Some(start), GridLine::Line(end)) => {
                line(GridLine::Line(end)).and_then(|end| end.checked_sub(start))
            }
            (Some(_), GridLine::Span(span)) | (None, GridLine::Span(span)) => Some(span as usize),
            _ => None,
        };
        if let Some(span) = span.filter(|span| *span > 0) {
            return span.min(parent_columns);
        }
    }
    if style.grid_span > 1 {
        style.grid_span.min(parent_columns)
    } else {
        parent_columns
    }
}

fn initial_subgrid_row_count(style: &ComputedStyle, parent_rows: usize) -> usize {
    let parent_rows = parent_rows.clamp(1, 1024);
    let line = |line: GridLine| match line {
        GridLine::Line(value) if value > 0 => Some(value as usize),
        GridLine::Line(value) => {
            let line = parent_rows as i32 + 2 + i32::from(value);
            (line > 0).then_some(line as usize)
        }
        GridLine::Auto | GridLine::Span(_) => None,
    };
    if let Some([start, end]) = style.grid_row {
        let span = match (line(start), end) {
            (Some(start), GridLine::Line(end)) => {
                line(GridLine::Line(end)).and_then(|end| end.checked_sub(start))
            }
            (Some(_), GridLine::Span(span)) | (None, GridLine::Span(span)) => Some(span as usize),
            _ => None,
        };
        if let Some(span) = span.filter(|span| *span > 0) {
            return span.min(parent_rows);
        }
    }
    parent_rows
}

fn grid_template(
    tracks: &[GridTrack],
    auto_repeat: Option<&GridAutoRepeat>,
) -> Vec<GridTemplateComponent<String>> {
    let mut template: Vec<_> = tracks
        .iter()
        .copied()
        .map(grid_track)
        .map(Into::into)
        .collect();
    if let Some(repeat) = auto_repeat {
        template.insert(
            repeat.index.min(template.len()),
            GridTemplateComponent::Repeat(GridTemplateRepetition {
                count: if repeat.collapse_empty {
                    RepetitionCount::AutoFit
                } else {
                    RepetitionCount::AutoFill
                },
                tracks: repeat.tracks.iter().copied().map(grid_track).collect(),
                line_names: Vec::new(),
            }),
        );
    }
    template
}

fn grid_track(track: GridTrack) -> TrackSizingFunction {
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

fn grid_placement([start, end]: [GridLine; 2]) -> Line<GridPlacement<String>> {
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

fn apply_sizing(
    ts: &mut Style,
    style: &ComputedStyle,
    parent_flex_direction: Option<FlexDirection>,
) {
    ts.size = Size {
        width: to_dim(style.width),
        height: to_dim(style.height),
    };
    if style.flex_basis_content && style.position != Position::Absolute {
        // Content basis replaces the item's authored main size; min/max constraints remain.
        match parent_flex_direction {
            Some(FlexDirection::Row | FlexDirection::RowReverse) => {
                ts.size.width = Dimension::auto();
            }
            Some(FlexDirection::Column | FlexDirection::ColumnReverse) => {
                ts.size.height = Dimension::auto();
            }
            None => {}
        }
    }
    if let Some(w) = style.min_width {
        ts.min_size.width = to_lpa(w);
    }
    if let Some(h) = style.min_height {
        ts.min_size.height = to_lpa(h);
    }
    if let Some(w) = style.max_width {
        ts.max_size.width = to_lpa(w);
    }
    if let Some(h) = style.max_height {
        ts.max_size.height = to_lpa(h);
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
    let inset = |side: Option<Length>| side.map(to_lpa).unwrap_or(LengthPercentageAuto::auto());
    ts.inset = Rect {
        top: inset(style.top),
        right: inset(style.right),
        bottom: inset(style.bottom),
        left: inset(style.left),
    };
}

fn apply_math_lengths(tree: &mut LayoutTree, ts: &mut Style, style: &ComputedStyle) {
    use LayoutMathProperty::*;

    if style.layout_math.is_none() {
        return;
    }
    let mut calc = |property| {
        style
            .layout_length_expression(property)
            .map(|expr| tree.register_expression(property, expr))
    };
    if let Some(handle) = calc(Width) {
        ts.size.width = Dimension::calc(handle);
    }
    if let Some(handle) = calc(Height) {
        ts.size.height = Dimension::calc(handle);
    }
    for (property, target) in [
        (MinWidth, &mut ts.min_size.width),
        (MinHeight, &mut ts.min_size.height),
        (MaxWidth, &mut ts.max_size.width),
        (MaxHeight, &mut ts.max_size.height),
    ] {
        if let Some(handle) = calc(property) {
            *target = LengthPercentageAuto::calc(handle);
        }
    }
    if style.position != Position::Static {
        for (property, target) in [
            (Top, &mut ts.inset.top),
            (Right, &mut ts.inset.right),
            (Bottom, &mut ts.inset.bottom),
            (Left, &mut ts.inset.left),
        ] {
            if let Some(handle) = calc(property) {
                *target = LengthPercentageAuto::calc(handle);
            }
        }
    }
}

fn to_dim(l: Length) -> Dimension {
    match l {
        Length::Pt(v) if v.is_finite() => Dimension::length(v),
        Length::Percent(p) if p.is_finite() => Dimension::percent(p / 100.0),
        _ => Dimension::auto(),
    }
}

fn to_lpa(l: Length) -> LengthPercentageAuto {
    match l {
        Length::Pt(v) if v.is_finite() => LengthPercentageAuto::length(v),
        Length::Percent(p) if p.is_finite() => LengthPercentageAuto::percent(p / 100.0),
        _ => LengthPercentageAuto::auto(),
    }
}
