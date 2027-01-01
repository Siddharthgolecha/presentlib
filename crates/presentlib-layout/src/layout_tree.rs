//! Connect Taffy's low-level layout algorithms to Presentlib's leaf measurement and CSS math.

use std::sync::Arc;

use presentlib_ir::Length;
use presentlib_style::{IntrinsicSize, LayoutLengthExpression, LayoutMathProperty};
use taffy::compute::detailed_info::DetailedGridInfo;
use taffy::prelude::*;
use taffy::{
    BlockContext, Cache, CacheTree, LayoutBlockContainer, LayoutFlexboxContainer,
    LayoutGridContainer, LayoutInput, LayoutOutput, LayoutPartialTree, RoundTree, RunMode,
    TraversePartialTree, TraverseTree, compute_block_layout, compute_cached_layout,
    compute_flexbox_layout, compute_grid_layout, compute_hidden_layout, compute_leaf_layout,
    compute_root_layout, round_layout,
};

use crate::measure::{LeafMeasurer, MeasureCtx};

/// Maximum aggregate number of nodes copied into intrinsic-size probe trees per slide/layout.
const MAX_INTRINSIC_PROBE_NODE_WORK: usize = 2_048;
/// Bound temporary sizing proxies created for nested grids.
const MAX_SUBGRID_PROXY_NODE_WORK: usize = 2_048;

#[derive(Default)]
pub(crate) struct LayoutTree {
    nodes: Vec<LayoutEntry>,
    expressions: Arc<Vec<MathEntry>>,
    rounded: bool,
}

struct LayoutEntry {
    style: Style,
    children: Vec<NodeId>,
    extra_children: Vec<NodeId>,
    measure: Option<MeasureCtx>,
    node: presentlib_ir::Node,
    subgrid_columns: bool,
    explicit_columns: bool,
    subgrid_rows: bool,
    explicit_rows: bool,
    grid_info: Option<DetailedGridInfo<String>>,
    intrinsic: IntrinsicConstraints,
    cache: Cache,
    unrounded: Layout,
    rounded: Layout,
}

struct SubtreeSnapshot {
    style: Style,
    children: Vec<SubtreeSnapshot>,
    extra_children: Vec<SubtreeSnapshot>,
    measure: Option<MeasureCtx>,
    intrinsic: IntrinsicConstraints,
    node: presentlib_ir::Node,
    subgrid_columns: bool,
    explicit_columns: bool,
    subgrid_rows: bool,
    explicit_rows: bool,
}

#[derive(Clone)]
enum MathEntry {
    Expression {
        expression: LayoutLengthExpression,
        is_inset: bool,
    },
    CappedMinimum {
        measured: f32,
        maximum: LengthPercentageAuto,
    },
    FitContent {
        min_content: f32,
        max_content: f32,
        percentage: f32,
    },
}

#[derive(Clone, Copy, Default)]
pub(crate) struct IntrinsicConstraints {
    pub(crate) min_width: Option<IntrinsicSize>,
    pub(crate) max_width: Option<IntrinsicSize>,
    pub(crate) min_height: Option<IntrinsicSize>,
    pub(crate) max_height: Option<IntrinsicSize>,
    /// Probe flex-basis:content's min-content floor when min-size is auto, capped by max-size.
    pub(crate) flex_basis_min_width: bool,
    pub(crate) flex_basis_min_height: bool,
}

#[derive(Clone)]
pub(crate) struct SubgridIssue {
    pub(crate) node: presentlib_ir::Node,
    pub(crate) message: String,
}

impl LayoutTree {
    // This arena insertion mirrors the full layout-entry payload.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn add(
        &mut self,
        style: Style,
        children: Vec<NodeId>,
        measure: Option<MeasureCtx>,
        intrinsic: IntrinsicConstraints,
        node: presentlib_ir::Node,
        subgrid_columns: bool,
        explicit_columns: bool,
        subgrid_rows: bool,
        explicit_rows: bool,
    ) -> NodeId {
        let id = NodeId::from(self.nodes.len());
        self.nodes.push(LayoutEntry {
            style,
            children,
            extra_children: Vec::new(),
            measure,
            node,
            subgrid_columns,
            explicit_columns,
            subgrid_rows,
            explicit_rows,
            grid_info: None,
            intrinsic,
            cache: Cache::new(),
            unrounded: Layout::new(),
            rounded: Layout::new(),
        });
        id
    }

    pub(crate) fn register_expression(
        &mut self,
        property: LayoutMathProperty,
        expression: &LayoutLengthExpression,
    ) -> *const () {
        Arc::make_mut(&mut self.expressions).push(MathEntry::Expression {
            expression: expression.clone(),
            is_inset: property.is_inset(),
        });
        // Taffy reserves the bottom three bits. These are one-based arena
        // indices encoded as opaque handles. They are never dereferenced.
        std::ptr::without_provenance(self.expressions.len() << 3)
    }

    fn register_capped_minimum(
        &mut self,
        measured: f32,
        maximum: LengthPercentageAuto,
    ) -> *const () {
        Arc::make_mut(&mut self.expressions).push(MathEntry::CappedMinimum { measured, maximum });
        std::ptr::without_provenance(self.expressions.len() << 3)
    }

    pub(crate) fn solve(
        &mut self,
        root: NodeId,
        space: Size<AvailableSpace>,
        measurer: LeafMeasurer<'_>,
        rounded: bool,
    ) -> (bool, Vec<SubgridIssue>) {
        self.rounded = rounded;
        let mut measurer = measurer;
        let probe_budget_exhausted =
            self.resolve_intrinsic_constraints(root, &mut measurer, MAX_INTRINSIC_PROBE_NODE_WORK);
        {
            let mut view = Solver {
                tree: self,
                measurer: &mut measurer,
                intrinsic_probe: false,
            };
            compute_root_layout(&mut view, root, space);
            if rounded {
                round_layout(&mut view, root);
            }
        }

        let mut issues = Vec::new();
        self.collect_subgrid_context_issues(root, false, false, false, &mut issues);
        let mut proxy_work = MAX_SUBGRID_PROXY_NODE_WORK;
        self.add_subgrid_contributions(root, &mut issues, &mut proxy_work);
        self.add_row_subgrid_contributions(root, &mut issues, &mut proxy_work);
        if self.has_extra_children(root) {
            self.clear_layout_cache();
            self.compute_root(root, space, &mut measurer, rounded);
        }
        if self.contains_subgrid(root) {
            for _ in 0..4 {
                if !self.apply_resolved_subgrid_tracks(root, &mut issues) {
                    break;
                }
                self.clear_layout_cache();
                self.compute_root(root, space, &mut measurer, rounded);
            }
        }
        (probe_budget_exhausted, issues)
    }

    fn compute_root(
        &mut self,
        root: NodeId,
        space: Size<AvailableSpace>,
        measurer: &mut LeafMeasurer<'_>,
        rounded: bool,
    ) {
        let mut view = Solver {
            tree: self,
            measurer,
            intrinsic_probe: false,
        };
        compute_root_layout(&mut view, root, space);
        if rounded {
            round_layout(&mut view, root);
        }
    }

    pub(crate) fn layout(&self, id: NodeId) -> &Layout {
        let node = self.entry(id);
        if self.rounded {
            &node.rounded
        } else {
            &node.unrounded
        }
    }

    pub(crate) fn unrounded_layout(&self, id: NodeId) -> &Layout {
        &self.entry(id).unrounded
    }

    pub(crate) fn style(&self, id: NodeId) -> &Style {
        &self.entry(id).style
    }

    /// Resolve CSS min/max-content bounds before the normal pass. Taffy's min/max fields do not
    /// accept intrinsic keywords, so each requested bound is measured as an isolated subtree.
    fn resolve_intrinsic_constraints(
        &mut self,
        root: NodeId,
        measurer: &mut LeafMeasurer<'_>,
        mut remaining_work: usize,
    ) -> bool {
        let mut postorder = Vec::new();
        self.collect_postorder(root, &mut postorder);
        // A probe copies and lays out its complete subtree. Charging each requested bound by
        // that subtree's size also bounds the quadratic cost of many nested intrinsic bounds.
        let mut subtree_work = vec![1usize; self.nodes.len()];
        for id in &postorder {
            let work = self
                .children(*id)
                .iter()
                .map(|child| subtree_work[usize::from(*child)])
                .sum::<usize>()
                .saturating_add(1);
            subtree_work[usize::from(*id)] = work;
        }

        let mut budget_exhausted = false;
        for id in postorder {
            for (axis, is_min, keyword) in intrinsic_probe_requests(self.entry(id).intrinsic) {
                let Some(keyword) = keyword else {
                    continue;
                };
                let maximum = match axis {
                    Axis::Width => self.entry(id).style.max_size.width,
                    Axis::Height => self.entry(id).style.max_size.height,
                };
                let work = subtree_work[usize::from(id)].saturating_mul(
                    if matches!(keyword, IntrinsicSize::FitContent(_)) {
                        2
                    } else {
                        1
                    },
                );
                if work > remaining_work {
                    budget_exhausted = true;
                    continue;
                }
                remaining_work -= work;
                let flex_basis_minimum = matches!(keyword, IntrinsicSize::MinContent)
                    && match axis {
                        Axis::Width => self.entry(id).intrinsic.flex_basis_min_width,
                        Axis::Height => self.entry(id).intrinsic.flex_basis_min_height,
                    };
                let resolved_bound = if let IntrinsicSize::FitContent(argument) = keyword {
                    let min_content =
                        self.measure_intrinsic_bound(id, axis, IntrinsicSize::MinContent, measurer);
                    let max_content =
                        self.measure_intrinsic_bound(id, axis, IntrinsicSize::MaxContent, measurer);
                    match argument {
                        Length::Pt(limit) => {
                            LengthPercentageAuto::length(min_content.max(limit.min(max_content)))
                        }
                        Length::Percent(percentage) => {
                            Arc::make_mut(&mut self.expressions).push(MathEntry::FitContent {
                                min_content,
                                max_content,
                                percentage,
                            });
                            LengthPercentageAuto::calc(std::ptr::without_provenance(
                                self.expressions.len() << 3,
                            ))
                        }
                        Length::Auto => LengthPercentageAuto::auto(),
                    }
                } else if flex_basis_minimum {
                    let bound = self.measure_intrinsic_bound(id, axis, keyword, measurer);
                    match maximum.into_raw().tag() {
                        // Fixed and prior intrinsic probes already use Taffy's normal
                        // minimum size representation, so cap their measured floor here.
                        CompactLength::LENGTH_TAG => {
                            let max = maximum
                                .resolve_to_option(0.0, |_, _| 0.0)
                                .unwrap_or(f32::INFINITY);
                            LengthPercentageAuto::length(bound.min(max))
                        }
                        CompactLength::AUTO_TAG => LengthPercentageAuto::length(bound),
                        // Percentage and calc bounds depend on the actual flex container.
                        _ => {
                            LengthPercentageAuto::calc(self.register_capped_minimum(bound, maximum))
                        }
                    }
                } else {
                    LengthPercentageAuto::length(
                        self.measure_intrinsic_bound(id, axis, keyword, measurer),
                    )
                };
                let entry = self.entry_mut(id);
                let target = match (axis, is_min) {
                    (Axis::Width, true) => &mut entry.style.min_size.width,
                    (Axis::Width, false) => &mut entry.style.max_size.width,
                    (Axis::Height, true) => &mut entry.style.min_size.height,
                    (Axis::Height, false) => &mut entry.style.max_size.height,
                };
                *target = resolved_bound;
            }
        }
        budget_exhausted
    }

    fn measure_intrinsic_bound(
        &self,
        id: NodeId,
        axis: Axis,
        keyword: IntrinsicSize,
        measurer: &mut LeafMeasurer<'_>,
    ) -> f32 {
        let (mut probe, probe_root) = self.clone_subtree(id);
        probe.entry_mut(probe_root).style.position = Position::Relative;
        probe.entry_mut(probe_root).style.inset = Rect::auto();
        match axis {
            Axis::Width => {
                let style = &mut probe.entry_mut(probe_root).style;
                style.size.width = Dimension::auto();
                style.min_size.width = LengthPercentageAuto::auto();
                style.max_size.width = LengthPercentageAuto::auto();
            }
            Axis::Height => {
                let style = &mut probe.entry_mut(probe_root).style;
                style.size.height = Dimension::auto();
                style.min_size.height = LengthPercentageAuto::auto();
                style.max_size.height = LengthPercentageAuto::auto();
            }
        }
        let constraint = match keyword {
            IntrinsicSize::MinContent => AvailableSpace::MinContent,
            IntrinsicSize::MaxContent => AvailableSpace::MaxContent,
            IntrinsicSize::FitContent(_) => unreachable!(),
        };
        let available = match axis {
            Axis::Width => Size {
                width: constraint,
                height: AvailableSpace::MaxContent,
            },
            Axis::Height => Size {
                width: AvailableSpace::MaxContent,
                height: constraint,
            },
        };
        let measured = {
            let mut view = Solver {
                tree: &mut probe,
                measurer,
                intrinsic_probe: true,
            };
            compute_root_layout(&mut view, probe_root, available);
            let layout = view.tree.layout(probe_root);
            let style = view.tree.style(probe_root);
            let (size, inset) = match axis {
                Axis::Width => (
                    layout.size.width,
                    layout.padding.left
                        + layout.padding.right
                        + layout.border.left
                        + layout.border.right,
                ),
                Axis::Height => (
                    layout.size.height,
                    layout.padding.top
                        + layout.padding.bottom
                        + layout.border.top
                        + layout.border.bottom,
                ),
            };
            if style.box_sizing == BoxSizing::ContentBox {
                size - inset
            } else {
                size
            }
        };
        if measured.is_finite() {
            measured.max(0.0)
        } else {
            0.0
        }
    }

    fn collect_postorder(&self, id: NodeId, result: &mut Vec<NodeId>) {
        for child in self.children(id) {
            self.collect_postorder(*child, result);
        }
        result.push(id);
    }

    fn clone_subtree(&self, root: NodeId) -> (LayoutTree, NodeId) {
        fn copy(source: &LayoutTree, id: NodeId, target: &mut LayoutTree) -> NodeId {
            let children = source
                .children(id)
                .iter()
                .map(|child| copy(source, *child, target))
                .collect();
            let extra_children = source
                .entry(id)
                .extra_children
                .iter()
                .map(|child| copy(source, *child, target))
                .collect();
            let entry = source.entry(id);
            let copied = target.add(
                entry.style.clone(),
                children,
                entry.measure.clone(),
                IntrinsicConstraints::default(),
                entry.node.clone(),
                entry.subgrid_columns,
                entry.explicit_columns,
                entry.subgrid_rows,
                entry.explicit_rows,
            );
            target.entry_mut(copied).extra_children = extra_children;
            copied
        }

        let mut subtree = LayoutTree {
            expressions: Arc::clone(&self.expressions),
            ..Default::default()
        };
        let subtree_root = copy(self, root, &mut subtree);
        (subtree, subtree_root)
    }

    fn snapshot_subtree(&self, id: NodeId) -> SubtreeSnapshot {
        let entry = self.entry(id);
        SubtreeSnapshot {
            style: entry.style.clone(),
            children: entry
                .children
                .iter()
                .map(|child| self.snapshot_subtree(*child))
                .collect(),
            extra_children: entry
                .extra_children
                .iter()
                .map(|child| self.snapshot_subtree(*child))
                .collect(),
            measure: entry.measure.clone(),
            intrinsic: entry.intrinsic,
            node: entry.node.clone(),
            subgrid_columns: entry.subgrid_columns,
            explicit_columns: entry.explicit_columns,
            subgrid_rows: entry.subgrid_rows,
            explicit_rows: entry.explicit_rows,
        }
    }

    fn append_snapshot(&mut self, snapshot: SubtreeSnapshot, root_style: Option<Style>) -> NodeId {
        let children = snapshot
            .children
            .into_iter()
            .map(|child| self.append_snapshot(child, None))
            .collect();
        let extra_children = snapshot
            .extra_children
            .into_iter()
            .map(|child| self.append_snapshot(child, None))
            .collect();
        let id = self.add(
            root_style.unwrap_or(snapshot.style),
            children,
            snapshot.measure,
            snapshot.intrinsic,
            snapshot.node,
            snapshot.subgrid_columns,
            snapshot.explicit_columns,
            snapshot.subgrid_rows,
            snapshot.explicit_rows,
        );
        self.entry_mut(id).extra_children = extra_children;
        id
    }

    // Keep proxy validation, bounded cloning, and placement stabilization in
    // one pass so invalid descendants never mutate the parent grid.
    #[allow(clippy::too_many_lines)]
    fn add_subgrid_contributions(
        &mut self,
        root: NodeId,
        issues: &mut Vec<SubgridIssue>,
        proxy_work: &mut usize,
    ) {
        let child_ids = self.children(root).to_vec();
        for child in child_ids {
            self.add_subgrid_contributions(child, issues, proxy_work);
        }
        if self.entry(root).style.display != Display::Grid {
            return;
        }
        if !self.entry(root).explicit_columns {
            for child in self.children(root).iter().copied() {
                if self.entry(child).subgrid_columns {
                    push_subgrid_issue(
                        issues,
                        &self.entry(child).node,
                        "column subgrid requires explicit parent columns",
                    );
                }
            }
            return;
        }
        let Some(parent_info) = self.entry(root).grid_info.clone() else {
            return;
        };
        if parent_info.columns.negative_implicit_tracks != 0 {
            for child in self.children(root).iter().copied() {
                if self.entry(child).subgrid_columns {
                    push_subgrid_issue(
                        issues,
                        &self.entry(child).node,
                        "column subgrid does not support leading implicit parent columns",
                    );
                }
            }
            return;
        }

        let in_flow = self.in_flow_children(root);
        let resolved_rows: Option<Vec<_>> = in_flow
            .iter()
            .zip(parent_info.items.iter())
            .map(|(_, placement)| {
                grid_lines_with_implicit_offset(
                    placement.row_start,
                    placement.row_end,
                    parent_info.rows.negative_implicit_tracks,
                    parent_info.rows.explicit_tracks,
                )
            })
            .collect();
        let Some(resolved_rows) = resolved_rows.filter(|rows| rows.len() == in_flow.len()) else {
            for child in self.children(root).iter().copied() {
                if self.entry(child).subgrid_columns {
                    push_subgrid_issue(
                        issues,
                        &self.entry(child).node,
                        "column subgrid cannot preserve resolved parent row placements",
                    );
                }
            }
            return;
        };
        let mut additions = Vec::new();
        let children = self.children(root).to_vec();
        for child in children {
            if !self.entry(child).subgrid_columns
                || self.entry(child).style.display != Display::Grid
            {
                continue;
            }
            let Some(parent_item_index) = in_flow.iter().position(|id| *id == child) else {
                continue;
            };
            let Some(parent_placement) = parent_info.items.get(parent_item_index) else {
                push_subgrid_issue(
                    issues,
                    &self.entry(child).node,
                    "column subgrid could not resolve its parent grid placement",
                );
                continue;
            };
            if !valid_explicit_range(
                &parent_info,
                parent_placement.column_start,
                parent_placement.column_end,
            ) {
                push_subgrid_issue(
                    issues,
                    &self.entry(child).node,
                    "column subgrid must span explicit columns of its parent grid",
                );
                continue;
            }
            if self.children(child).is_empty() {
                continue;
            }
            if has_horizontal_box_edges(self.layout(child)) {
                push_subgrid_issue(
                    issues,
                    &self.entry(child).node,
                    "column subgrid with horizontal padding, border, or margin is unsupported",
                );
                continue;
            }
            let Some(subgrid_info) = self.entry(child).grid_info.clone() else {
                push_subgrid_issue(
                    issues,
                    &self.entry(child).node,
                    "column subgrid could not resolve its descendant placements",
                );
                continue;
            };
            let subgrid_children = self.in_flow_children(child);
            if subgrid_info.items.len() < subgrid_children.len() {
                push_subgrid_issue(
                    issues,
                    &self.entry(child).node,
                    "column subgrid descendant placement details are incomplete",
                );
                continue;
            }
            for (descendant, placement) in
                subgrid_children.into_iter().zip(subgrid_info.items.iter())
            {
                if !valid_explicit_range(
                    &subgrid_info,
                    placement.column_start,
                    placement.column_end,
                ) {
                    push_subgrid_issue(
                        issues,
                        &self.entry(descendant).node,
                        "column subgrid descendants must fit within inherited explicit columns",
                    );
                    continue;
                }
                let column_start = parent_placement.column_start + placement.column_start - 1;
                let column_end = parent_placement.column_start + placement.column_end - 1;
                if column_end > parent_info.columns.explicit_tracks + 1 {
                    push_subgrid_issue(
                        issues,
                        &self.entry(descendant).node,
                        "column subgrid descendant extends beyond the parent's explicit columns",
                    );
                    continue;
                }
                let work = self.subtree_work(descendant, *proxy_work);
                if work > *proxy_work {
                    push_subgrid_issue(
                        issues,
                        &self.entry(descendant).node,
                        "column subgrid intrinsic sizing proxy work limit exceeded",
                    );
                    continue;
                }
                *proxy_work -= work;
                let mut proxy_style = self.entry(descendant).style.clone();
                proxy_style.grid_column = grid_lines(column_start, column_end);
                proxy_style.grid_row = resolved_rows[parent_item_index].clone();
                let snapshot = self.snapshot_subtree(descendant);
                additions.push((snapshot, proxy_style));
            }
        }
        if !additions.is_empty() {
            // Definite sizing proxies are placed before auto-placed items. Pin
            // every real in-flow item to its initial resolved cell so proxy
            // placement cannot move a subgrid or make a later item backfill an
            // earlier auto-flow hole. Auto-fit grids without subgrid proxies
            // keep their ordinary placement and track-collapse behavior.
            for ((child, placement), row) in in_flow
                .iter()
                .zip(parent_info.items.iter())
                .zip(resolved_rows.iter())
            {
                let child_style = &mut self.entry_mut(*child).style;
                child_style.grid_column = grid_lines(placement.column_start, placement.column_end);
                child_style.grid_row = row.clone();
            }
        }
        for (snapshot, style) in additions {
            let proxy = self.append_snapshot(snapshot, Some(style));
            self.entry_mut(root).extra_children.push(proxy);
        }
    }

    fn subtree_work(&self, id: NodeId, stop_after: usize) -> usize {
        let mut work = 1usize;
        for child in self.layout_children(id) {
            work = work.saturating_add(self.subtree_work(child, stop_after));
            if work > stop_after {
                return work;
            }
        }
        work
    }

    fn add_row_subgrid_contributions(
        &mut self,
        root: NodeId,
        issues: &mut Vec<SubgridIssue>,
        proxy_work: &mut usize,
    ) {
        let child_ids = self.children(root).to_vec();
        for child in child_ids {
            self.add_row_subgrid_contributions(child, issues, proxy_work);
        }
        if self.entry(root).style.display != Display::Grid {
            return;
        }
        if !self.entry(root).explicit_rows {
            for child in self.children(root).iter().copied() {
                if self.entry(child).subgrid_rows {
                    push_subgrid_issue(
                        issues,
                        &self.entry(child).node,
                        "row subgrid requires explicit parent rows",
                    );
                }
            }
            return;
        }
        let Some(parent_info) = self.entry(root).grid_info.clone() else {
            return;
        };
        if parent_info.rows.negative_implicit_tracks != 0 {
            for child in self.children(root).iter().copied() {
                if self.entry(child).subgrid_rows {
                    push_subgrid_issue(
                        issues,
                        &self.entry(child).node,
                        "row subgrid does not support leading implicit parent rows",
                    );
                }
            }
            return;
        }

        let in_flow = self.in_flow_children(root);
        let resolved_columns: Option<Vec<_>> = in_flow
            .iter()
            .zip(parent_info.items.iter())
            .map(|(_, placement)| {
                grid_lines_with_implicit_offset(
                    placement.column_start,
                    placement.column_end,
                    parent_info.columns.negative_implicit_tracks,
                    parent_info.columns.explicit_tracks,
                )
            })
            .collect();
        let Some(resolved_columns) = resolved_columns.filter(|cols| cols.len() == in_flow.len())
        else {
            for child in self.children(root).iter().copied() {
                if self.entry(child).subgrid_rows {
                    push_subgrid_issue(
                        issues,
                        &self.entry(child).node,
                        "row subgrid cannot preserve resolved parent column placements",
                    );
                }
            }
            return;
        };

        let additions = self.row_subgrid_proxies(
            root,
            &parent_info,
            &in_flow,
            &resolved_columns,
            issues,
            proxy_work,
        );
        if !additions.is_empty() {
            for ((child, placement), column) in in_flow
                .iter()
                .zip(parent_info.items.iter())
                .zip(resolved_columns.iter())
            {
                let child_style = &mut self.entry_mut(*child).style;
                child_style.grid_row = grid_lines(placement.row_start, placement.row_end);
                child_style.grid_column = column.clone();
            }
        }
        for (snapshot, style) in additions {
            let proxy = self.append_snapshot(snapshot, Some(style));
            self.entry_mut(root).extra_children.push(proxy);
        }
    }

    fn row_subgrid_proxies(
        &self,
        root: NodeId,
        parent_info: &DetailedGridInfo<String>,
        in_flow: &[NodeId],
        resolved_columns: &[Line<GridPlacement<String>>],
        issues: &mut Vec<SubgridIssue>,
        proxy_work: &mut usize,
    ) -> Vec<(SubtreeSnapshot, Style)> {
        let mut additions = Vec::new();
        for child in self.children(root).to_vec() {
            if !self.entry(child).subgrid_rows
                || self.entry(child).subgrid_columns
                || self.entry(child).style.display != Display::Grid
            {
                continue;
            }
            let Some(parent_item_index) = in_flow.iter().position(|id| *id == child) else {
                continue;
            };
            let Some(parent_placement) = parent_info.items.get(parent_item_index) else {
                push_subgrid_issue(
                    issues,
                    &self.entry(child).node,
                    "row subgrid could not resolve its parent grid placement",
                );
                continue;
            };
            if !valid_explicit_row_range(
                parent_info,
                parent_placement.row_start,
                parent_placement.row_end,
            ) {
                push_subgrid_issue(
                    issues,
                    &self.entry(child).node,
                    "row subgrid must span explicit rows of its parent grid",
                );
                continue;
            }
            if self.children(child).is_empty() {
                continue;
            }
            if has_vertical_box_edges(self.layout(child)) {
                push_subgrid_issue(
                    issues,
                    &self.entry(child).node,
                    "row subgrid with vertical padding, border, or margin is unsupported",
                );
                continue;
            }
            let Some(subgrid_info) = self.entry(child).grid_info.clone() else {
                push_subgrid_issue(
                    issues,
                    &self.entry(child).node,
                    "row subgrid could not resolve its descendant placements",
                );
                continue;
            };
            let subgrid_children = self.in_flow_children(child);
            if subgrid_info.items.len() < subgrid_children.len() {
                push_subgrid_issue(
                    issues,
                    &self.entry(child).node,
                    "row subgrid descendant placement details are incomplete",
                );
                continue;
            }
            for (descendant, placement) in
                subgrid_children.into_iter().zip(subgrid_info.items.iter())
            {
                if !valid_explicit_row_range(&subgrid_info, placement.row_start, placement.row_end)
                    || placement.row_end > parent_placement.row_end - parent_placement.row_start + 1
                {
                    push_subgrid_issue(
                        issues,
                        &self.entry(descendant).node,
                        "row subgrid descendants must fit within inherited explicit rows",
                    );
                    continue;
                }
                let row_start = parent_placement.row_start + placement.row_start - 1;
                let row_end = parent_placement.row_start + placement.row_end - 1;
                if row_end > parent_info.rows.explicit_tracks + 1 {
                    push_subgrid_issue(
                        issues,
                        &self.entry(descendant).node,
                        "row subgrid descendant extends beyond the parent's explicit rows",
                    );
                    continue;
                }
                let work = self.subtree_work(descendant, *proxy_work);
                if work > *proxy_work {
                    push_subgrid_issue(
                        issues,
                        &self.entry(descendant).node,
                        "row subgrid intrinsic sizing proxy work limit exceeded",
                    );
                    continue;
                }
                *proxy_work -= work;
                let mut proxy_style = self.entry(descendant).style.clone();
                proxy_style.grid_row = grid_lines(row_start, row_end);
                proxy_style.grid_column = resolved_columns[parent_item_index].clone();
                let descendant_layout = self.layout(descendant);
                let mut width = descendant_layout.size.width;
                if proxy_style.box_sizing == BoxSizing::ContentBox {
                    width -= descendant_layout.padding.left
                        + descendant_layout.padding.right
                        + descendant_layout.border.left
                        + descendant_layout.border.right;
                }
                proxy_style.size.width = length(width.max(0.0));
                let snapshot = self.snapshot_subtree(descendant);
                additions.push((snapshot, proxy_style));
            }
        }
        additions
    }

    fn collect_subgrid_context_issues(
        &self,
        id: NodeId,
        parent_is_grid: bool,
        parent_has_explicit_columns: bool,
        parent_has_explicit_rows: bool,
        issues: &mut Vec<SubgridIssue>,
    ) {
        let entry = self.entry(id);
        if entry.subgrid_columns {
            if entry.style.display != Display::Grid {
                push_subgrid_issue(
                    issues,
                    &entry.node,
                    "column subgrid requires display:grid and was ignored",
                );
            } else if !parent_is_grid {
                push_subgrid_issue(
                    issues,
                    &entry.node,
                    "column subgrid requires a parent grid with explicit columns",
                );
            } else if !parent_has_explicit_columns {
                push_subgrid_issue(
                    issues,
                    &entry.node,
                    "column subgrid requires explicit parent columns",
                );
            }
        }
        if entry.subgrid_rows {
            if entry.subgrid_columns {
                push_subgrid_issue(
                    issues,
                    &entry.node,
                    "combined row and column subgrid is not supported",
                );
            } else if entry.style.display != Display::Grid {
                push_subgrid_issue(
                    issues,
                    &entry.node,
                    "row subgrid requires display:grid and was ignored",
                );
            } else if !parent_is_grid {
                push_subgrid_issue(
                    issues,
                    &entry.node,
                    "row subgrid requires a parent grid with explicit rows",
                );
            } else if !parent_has_explicit_rows {
                push_subgrid_issue(
                    issues,
                    &entry.node,
                    "row subgrid requires explicit parent rows",
                );
            }
        }
        let is_grid = entry.style.display == Display::Grid;
        let has_explicit_columns = entry.explicit_columns;
        let has_explicit_rows = entry.explicit_rows;
        for child in self.layout_children(id) {
            self.collect_subgrid_context_issues(
                child,
                is_grid,
                has_explicit_columns,
                has_explicit_rows,
                issues,
            );
        }
    }

    fn contains_subgrid(&self, id: NodeId) -> bool {
        self.entry(id).subgrid_columns
            || self.entry(id).subgrid_rows
            || self
                .layout_children(id)
                .any(|child| self.contains_subgrid(child))
    }

    fn has_extra_children(&self, id: NodeId) -> bool {
        !self.entry(id).extra_children.is_empty()
            || self
                .layout_children(id)
                .any(|child| self.has_extra_children(child))
    }

    fn apply_resolved_subgrid_tracks(
        &mut self,
        root: NodeId,
        issues: &mut Vec<SubgridIssue>,
    ) -> bool {
        let mut changed = false;
        self.resolve_subgrid_children(root, issues, &mut changed);
        changed
    }

    fn resolve_subgrid_children(
        &mut self,
        parent: NodeId,
        issues: &mut Vec<SubgridIssue>,
        changed: &mut bool,
    ) {
        let Some(parent_info) = self.entry(parent).grid_info.clone() else {
            for child in self.layout_children(parent).collect::<Vec<_>>() {
                self.resolve_subgrid_children(child, issues, changed);
            }
            return;
        };
        if !self.entry(parent).explicit_columns && !self.entry(parent).explicit_rows {
            for child in self.layout_children(parent).collect::<Vec<_>>() {
                self.resolve_subgrid_children(child, issues, changed);
            }
            return;
        }
        let in_flow = self.in_flow_children(parent);
        let children = self.children(parent).to_vec();
        for child in children.iter().copied() {
            if self.entry(parent).explicit_columns
                && self.entry(child).subgrid_columns
                && self.entry(child).style.display == Display::Grid
            {
                let Some(item_index) = in_flow.iter().position(|id| *id == child) else {
                    continue;
                };
                let Some(placement) = parent_info.items.get(item_index) else {
                    continue;
                };
                if !valid_explicit_range(&parent_info, placement.column_start, placement.column_end)
                {
                    continue;
                }
                if has_horizontal_box_edges(self.layout(child)) {
                    push_subgrid_issue(
                        issues,
                        &self.entry(child).node,
                        "column subgrid with horizontal padding, border, or margin is unsupported",
                    );
                    continue;
                }
                let first = usize::from(placement.column_start - 1);
                let last = usize::from(placement.column_end - 1);
                let Some(tracks) = parent_info.columns.positions.get(first..last) else {
                    push_subgrid_issue(
                        issues,
                        &self.entry(child).node,
                        "column subgrid parent track positions are unavailable",
                    );
                    continue;
                };
                let widths: Vec<f32> = tracks
                    .iter()
                    .map(|track| (track.end - track.start).max(0.0))
                    .collect();
                if widths.is_empty() {
                    continue;
                }
                let parent_inner_width = {
                    let layout = self.layout(parent);
                    (layout.size.width
                        - layout.padding.left
                        - layout.padding.right
                        - layout.border.left
                        - layout.border.right)
                        .max(0.0)
                };
                let inherited_gap = match self.entry(parent).style.gap.width.expand() {
                    taffy::style::ExpandedLengthPercentage::Length(value) => value,
                    taffy::style::ExpandedLengthPercentage::Percent(ratio) => {
                        parent_inner_width * ratio
                    }
                    taffy::style::ExpandedLengthPercentage::Calc(handle) => {
                        self.resolve(handle, parent_inner_width)
                    }
                }
                .max(0.0);
                let child_style = &mut self.entry_mut(child).style;
                let next_tracks = widths
                    .into_iter()
                    .map(|width| length(width.max(0.0)))
                    .collect::<Vec<_>>();
                if child_style.grid_template_columns != next_tracks
                    || child_style.gap.width != length(inherited_gap)
                {
                    child_style.grid_template_columns = next_tracks;
                    child_style.gap.width = length(inherited_gap);
                    *changed = true;
                }
            }
        }
        if self.entry(parent).explicit_rows {
            self.resolve_subgrid_rows(parent, &parent_info, &in_flow, issues, changed);
        }
        for child in self.layout_children(parent).collect::<Vec<_>>() {
            self.resolve_subgrid_children(child, issues, changed);
        }
    }

    fn resolve_subgrid_rows(
        &mut self,
        parent: NodeId,
        parent_info: &DetailedGridInfo<String>,
        in_flow: &[NodeId],
        issues: &mut Vec<SubgridIssue>,
        changed: &mut bool,
    ) {
        for child in self.children(parent).to_vec() {
            if !self.entry(child).subgrid_rows
                || self.entry(child).subgrid_columns
                || self.entry(child).style.display != Display::Grid
            {
                continue;
            }
            let Some(item_index) = in_flow.iter().position(|id| *id == child) else {
                continue;
            };
            let Some(placement) = parent_info.items.get(item_index) else {
                continue;
            };
            if !valid_explicit_row_range(parent_info, placement.row_start, placement.row_end) {
                continue;
            }
            if has_vertical_box_edges(self.layout(child)) {
                push_subgrid_issue(
                    issues,
                    &self.entry(child).node,
                    "row subgrid with vertical padding, border, or margin is unsupported",
                );
                continue;
            }
            let first = usize::from(placement.row_start - 1);
            let last = usize::from(placement.row_end - 1);
            let Some(tracks) = parent_info.rows.positions.get(first..last) else {
                push_subgrid_issue(
                    issues,
                    &self.entry(child).node,
                    "row subgrid parent track positions are unavailable",
                );
                continue;
            };
            let heights: Vec<f32> = tracks
                .iter()
                .map(|track| (track.end - track.start).max(0.0))
                .collect();
            if heights.is_empty() {
                continue;
            }
            let parent_inner_height = {
                let layout = self.layout(parent);
                (layout.size.height
                    - layout.padding.top
                    - layout.padding.bottom
                    - layout.border.top
                    - layout.border.bottom)
                    .max(0.0)
            };
            let inherited_gap = match self.entry(parent).style.gap.height.expand() {
                taffy::style::ExpandedLengthPercentage::Length(value) => value,
                taffy::style::ExpandedLengthPercentage::Percent(ratio) => {
                    parent_inner_height * ratio
                }
                taffy::style::ExpandedLengthPercentage::Calc(handle) => {
                    self.resolve(handle, parent_inner_height)
                }
            }
            .max(0.0);
            let child_style = &mut self.entry_mut(child).style;
            let next_tracks = heights
                .into_iter()
                .map(|height| length(height.max(0.0)))
                .collect::<Vec<_>>();
            if child_style.grid_template_rows != next_tracks
                || child_style.gap.height != length(inherited_gap)
            {
                child_style.grid_template_rows = next_tracks;
                child_style.gap.height = length(inherited_gap);
                *changed = true;
            }
        }
    }

    fn in_flow_children(&self, parent: NodeId) -> Vec<NodeId> {
        self.children(parent)
            .iter()
            .copied()
            .filter(|child| {
                let style = self.style(*child);
                style.position != Position::Absolute && style.display != Display::None
            })
            .collect()
    }

    fn clear_layout_cache(&mut self) {
        for entry in &mut self.nodes {
            entry.cache.clear();
            entry.grid_info = None;
        }
    }

    pub(crate) fn children(&self, id: NodeId) -> &[NodeId] {
        &self.entry(id).children
    }

    fn layout_children(&self, id: NodeId) -> impl Iterator<Item = NodeId> + '_ {
        self.entry(id)
            .children
            .iter()
            .chain(&self.entry(id).extra_children)
            .copied()
    }

    fn entry(&self, id: NodeId) -> &LayoutEntry {
        &self.nodes[usize::from(id)]
    }

    fn entry_mut(&mut self, id: NodeId) -> &mut LayoutEntry {
        &mut self.nodes[usize::from(id)]
    }

    fn resolve(&self, handle: *const (), basis: f32) -> f32 {
        let entry = &self.expressions[(handle.addr() >> 3) - 1];
        let (value, is_inset) = match entry {
            MathEntry::Expression {
                expression,
                is_inset,
            } => (expression.resolve(basis), *is_inset),
            MathEntry::CappedMinimum { measured, maximum } => {
                let maximum = maximum
                    .resolve_to_option(basis, |nested, nested_basis| {
                        self.resolve(nested, nested_basis)
                    })
                    .unwrap_or(f32::INFINITY);
                (measured.min(maximum), false)
            }
            MathEntry::FitContent {
                min_content,
                max_content,
                percentage,
            } => (
                min_content.max((basis * (*percentage / 100.0)).min(*max_content)),
                false,
            ),
        };
        let min = if is_inset { -1_000_000.0 } else { 0.0 };
        if value.is_nan() {
            0.0
        } else {
            value.clamp(min, 1_000_000.0)
        }
    }
}

fn push_subgrid_issue(issues: &mut Vec<SubgridIssue>, node: &presentlib_ir::Node, message: &str) {
    if !issues.iter().any(|issue| {
        issue.node.id == node.id && issue.node.span == node.span && issue.message == message
    }) {
        issues.push(SubgridIssue {
            node: node.clone(),
            message: message.to_owned(),
        });
    }
}

fn valid_explicit_range(info: &DetailedGridInfo, start: u16, end: u16) -> bool {
    info.columns.negative_implicit_tracks == 0
        && start >= 1
        && end > start
        && end <= info.columns.explicit_tracks.saturating_add(1)
}

fn valid_explicit_row_range(info: &DetailedGridInfo, start: u16, end: u16) -> bool {
    info.rows.negative_implicit_tracks == 0
        && start >= 1
        && end > start
        && end <= info.rows.explicit_tracks.saturating_add(1)
}

fn has_horizontal_box_edges(layout: &Layout) -> bool {
    [
        layout.padding.left,
        layout.padding.right,
        layout.border.left,
        layout.border.right,
        layout.margin.left,
        layout.margin.right,
    ]
    .into_iter()
    .any(|edge| edge != 0.0)
}

fn has_vertical_box_edges(layout: &Layout) -> bool {
    [
        layout.padding.top,
        layout.padding.bottom,
        layout.border.top,
        layout.border.bottom,
        layout.margin.top,
        layout.margin.bottom,
    ]
    .into_iter()
    .any(|edge| edge != 0.0)
}

fn grid_lines(start: u16, end: u16) -> Line<GridPlacement<String>> {
    Line {
        start: line(i16::try_from(start).unwrap_or(i16::MAX)),
        end: line(i16::try_from(end).unwrap_or(i16::MAX)),
    }
}

fn grid_lines_with_implicit_offset(
    start: u16,
    end: u16,
    negative_implicit_tracks: u16,
    explicit_tracks: u16,
) -> Option<Line<GridPlacement<String>>> {
    // Taffy's detail lines index from the leading edge of all tracks. Convert
    // through origin-zero coordinates so leading implicit tracks become signed
    // CSS line numbers relative to the explicit grid.
    let css_grid_line = |track_line: u16| {
        let origin_zero_line = i32::from(track_line) - 1 - i32::from(negative_implicit_tracks);
        let css_line = if origin_zero_line >= 0 {
            origin_zero_line + 1
        } else {
            origin_zero_line - i32::from(explicit_tracks) - 1
        };
        i16::try_from(css_line).ok().filter(|line| *line != 0)
    };

    Some(Line {
        start: line(css_grid_line(start)?),
        end: line(css_grid_line(end)?),
    })
}

struct Solver<'tree, 'measure> {
    tree: &'tree mut LayoutTree,
    measurer: &'tree mut LeafMeasurer<'measure>,
    /// Enable explicit min-content leaf measurement only in isolated CSS size probes.
    intrinsic_probe: bool,
}

#[derive(Clone, Copy)]
enum Axis {
    Width,
    Height,
}

fn intrinsic_probe_requests(
    intrinsic: IntrinsicConstraints,
) -> [(Axis, bool, Option<IntrinsicSize>); 6] {
    [
        (Axis::Width, true, intrinsic.min_width),
        (Axis::Width, false, intrinsic.max_width),
        (Axis::Height, true, intrinsic.min_height),
        (Axis::Height, false, intrinsic.max_height),
        (
            Axis::Width,
            true,
            intrinsic
                .flex_basis_min_width
                .then_some(IntrinsicSize::MinContent),
        ),
        (
            Axis::Height,
            true,
            intrinsic
                .flex_basis_min_height
                .then_some(IntrinsicSize::MinContent),
        ),
    ]
}

impl Solver<'_, '_> {
    fn compute(
        &mut self,
        id: NodeId,
        inputs: LayoutInput,
        block: Option<&mut BlockContext<'_>>,
    ) -> LayoutOutput {
        if inputs.run_mode == RunMode::PerformHiddenLayout {
            return compute_hidden_layout(self, id);
        }
        compute_cached_layout(self, id, inputs, |solver, id, inputs| {
            let node = solver.tree.entry(id);
            let intrinsic_probe = solver.intrinsic_probe;
            match (node.style.display, !node.children.is_empty()) {
                (Display::None, _) => compute_hidden_layout(solver, id),
                (Display::Flex, true) => compute_flexbox_layout(solver, id, inputs),
                (Display::Grid, true) => compute_grid_layout(solver, id, inputs),
                (Display::Block, true) => compute_block_layout(solver, id, inputs, block),
                (Display::FlowRoot, true) => compute_block_layout(solver, id, inputs, None),
                (_, _) => {
                    let tree = &*solver.tree;
                    compute_leaf_layout(
                        inputs,
                        &node.style,
                        |handle, basis| tree.resolve(handle, basis),
                        |known, avail| {
                            node.measure.as_ref().map_or(Size::ZERO, |ctx| {
                                solver.measurer.measure(ctx, known, avail, intrinsic_probe)
                            })
                        },
                    )
                }
            }
        })
    }
}

impl TraversePartialTree for Solver<'_, '_> {
    type ChildIter<'a>
        = std::iter::Chain<
        std::iter::Copied<std::slice::Iter<'a, NodeId>>,
        std::iter::Copied<std::slice::Iter<'a, NodeId>>,
    >
    where
        Self: 'a;

    fn child_ids(&self, parent: NodeId) -> Self::ChildIter<'_> {
        let entry = self.tree.entry(parent);
        entry
            .children
            .iter()
            .copied()
            .chain(entry.extra_children.iter().copied())
    }

    fn child_count(&self, parent: NodeId) -> usize {
        self.tree.entry(parent).children.len() + self.tree.entry(parent).extra_children.len()
    }

    fn get_child_id(&self, parent: NodeId, index: usize) -> NodeId {
        let entry = self.tree.entry(parent);
        if index < entry.children.len() {
            entry.children[index]
        } else {
            entry.extra_children[index - entry.children.len()]
        }
    }
}

impl TraverseTree for Solver<'_, '_> {}

impl LayoutPartialTree for Solver<'_, '_> {
    type CoreContainerStyle<'a>
        = &'a Style
    where
        Self: 'a;
    type CustomIdent = String;

    fn get_core_container_style(&self, id: NodeId) -> &Style {
        self.tree.style(id)
    }

    fn resolve_calc_value(&self, handle: *const (), basis: f32) -> f32 {
        self.tree.resolve(handle, basis)
    }

    fn set_unrounded_layout(&mut self, id: NodeId, layout: &Layout) {
        self.tree.entry_mut(id).unrounded = *layout;
    }

    fn compute_child_layout(&mut self, id: NodeId, inputs: LayoutInput) -> LayoutOutput {
        self.compute(id, inputs, None)
    }
}

impl CacheTree for Solver<'_, '_> {
    fn cache_get(&mut self, id: NodeId, input: &LayoutInput) -> Option<LayoutOutput> {
        self.tree.entry_mut(id).cache.get(input)
    }

    fn cache_store(&mut self, id: NodeId, input: &LayoutInput, output: LayoutOutput) {
        self.tree.entry_mut(id).cache.store(input, output);
    }

    fn cache_clear(&mut self, id: NodeId) {
        self.tree.entry_mut(id).cache.clear();
    }
}

impl RoundTree for Solver<'_, '_> {
    fn get_unrounded_layout(&self, id: NodeId) -> Layout {
        *self.tree.unrounded_layout(id)
    }

    fn set_final_layout(&mut self, id: NodeId, layout: &Layout) {
        self.tree.entry_mut(id).rounded = *layout;
    }
}

impl LayoutFlexboxContainer for Solver<'_, '_> {
    type FlexboxContainerStyle<'a>
        = &'a Style
    where
        Self: 'a;
    type FlexboxItemStyle<'a>
        = &'a Style
    where
        Self: 'a;

    fn get_flexbox_container_style(&self, id: NodeId) -> &Style {
        self.tree.style(id)
    }

    fn get_flexbox_child_style(&self, id: NodeId) -> &Style {
        self.tree.style(id)
    }
}

impl LayoutGridContainer for Solver<'_, '_> {
    type GridContainerStyle<'a>
        = &'a Style
    where
        Self: 'a;
    type GridItemStyle<'a>
        = &'a Style
    where
        Self: 'a;

    fn get_grid_container_style(&self, id: NodeId) -> &Style {
        self.tree.style(id)
    }

    fn get_grid_child_style(&self, id: NodeId) -> &Style {
        self.tree.style(id)
    }

    fn set_detailed_grid_info(&mut self, id: NodeId, info: DetailedGridInfo) {
        self.tree.entry_mut(id).grid_info = Some(info);
    }
}

impl LayoutBlockContainer for Solver<'_, '_> {
    type BlockContainerStyle<'a>
        = &'a Style
    where
        Self: 'a;
    type BlockItemStyle<'a>
        = &'a Style
    where
        Self: 'a;

    fn get_block_container_style(&self, id: NodeId) -> &Style {
        self.tree.style(id)
    }

    fn get_block_child_style(&self, id: NodeId) -> &Style {
        self.tree.style(id)
    }

    fn compute_block_child_layout(
        &mut self,
        id: NodeId,
        inputs: LayoutInput,
        block: Option<&mut BlockContext<'_>>,
    ) -> LayoutOutput {
        self.compute(id, inputs, block)
    }
}
