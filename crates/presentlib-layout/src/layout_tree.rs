//! Connect Taffy's low-level layout algorithms to Presentlib's leaf measurement and CSS math.

use std::sync::Arc;

use presentlib_ir::Length;
use presentlib_style::{IntrinsicSize, LayoutLengthExpression, LayoutMathProperty};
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

#[derive(Default)]
pub(crate) struct LayoutTree {
    nodes: Vec<LayoutEntry>,
    expressions: Arc<Vec<MathEntry>>,
    rounded: bool,
}

struct LayoutEntry {
    style: Style,
    children: Vec<NodeId>,
    measure: Option<MeasureCtx>,
    intrinsic: IntrinsicConstraints,
    cache: Cache,
    unrounded: Layout,
    rounded: Layout,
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

impl LayoutTree {
    pub(crate) fn add(
        &mut self,
        style: Style,
        children: Vec<NodeId>,
        measure: Option<MeasureCtx>,
        intrinsic: IntrinsicConstraints,
    ) -> NodeId {
        let id = NodeId::from(self.nodes.len());
        self.nodes.push(LayoutEntry {
            style,
            children,
            measure,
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
    ) -> bool {
        self.rounded = rounded;
        let mut measurer = measurer;
        let probe_budget_exhausted =
            self.resolve_intrinsic_constraints(root, &mut measurer, MAX_INTRINSIC_PROBE_NODE_WORK);
        let mut view = Solver {
            tree: self,
            measurer: &mut measurer,
            intrinsic_probe: false,
        };
        compute_root_layout(&mut view, root, space);
        if rounded {
            round_layout(&mut view, root);
        }
        probe_budget_exhausted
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
            let entry = source.entry(id);
            target.add(
                entry.style.clone(),
                children,
                entry.measure.clone(),
                IntrinsicConstraints::default(),
            )
        }

        let mut subtree = LayoutTree {
            expressions: Arc::clone(&self.expressions),
            ..Default::default()
        };
        let subtree_root = copy(self, root, &mut subtree);
        (subtree, subtree_root)
    }

    pub(crate) fn children(&self, id: NodeId) -> &[NodeId] {
        &self.entry(id).children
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
        = std::iter::Copied<std::slice::Iter<'a, NodeId>>
    where
        Self: 'a;

    fn child_ids(&self, parent: NodeId) -> Self::ChildIter<'_> {
        self.tree.children(parent).iter().copied()
    }

    fn child_count(&self, parent: NodeId) -> usize {
        self.tree.children(parent).len()
    }

    fn get_child_id(&self, parent: NodeId, index: usize) -> NodeId {
        self.tree.children(parent)[index]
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
