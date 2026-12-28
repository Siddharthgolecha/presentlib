//! Connect Taffy's low-level layout algorithms to Presentlib's leaf measurement and CSS math.

use presentlib_style::{LayoutLengthExpression, LayoutMathProperty};
use taffy::prelude::*;
use taffy::{
    BlockContext, Cache, CacheTree, LayoutBlockContainer, LayoutFlexboxContainer,
    LayoutGridContainer, LayoutInput, LayoutOutput, LayoutPartialTree, RoundTree, RunMode,
    TraversePartialTree, TraverseTree, compute_block_layout, compute_cached_layout,
    compute_flexbox_layout, compute_grid_layout, compute_hidden_layout, compute_leaf_layout,
    compute_root_layout, round_layout,
};

use crate::measure::{LeafMeasurer, MeasureCtx};

#[derive(Default)]
pub(crate) struct LayoutTree {
    nodes: Vec<LayoutEntry>,
    expressions: Vec<MathEntry>,
    rounded: bool,
}

struct LayoutEntry {
    style: Style,
    children: Vec<NodeId>,
    measure: Option<MeasureCtx>,
    cache: Cache,
    unrounded: Layout,
    rounded: Layout,
}

struct MathEntry {
    expression: LayoutLengthExpression,
    is_inset: bool,
}

impl LayoutTree {
    pub(crate) fn add(
        &mut self,
        style: Style,
        children: Vec<NodeId>,
        measure: Option<MeasureCtx>,
    ) -> NodeId {
        let id = NodeId::from(self.nodes.len());
        self.nodes.push(LayoutEntry {
            style,
            children,
            measure,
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
        self.expressions.push(MathEntry {
            expression: expression.clone(),
            is_inset: property.is_inset(),
        });
        // Taffy reserves the bottom three bits. These are one-based arena
        // indices encoded as opaque handles. They are never dereferenced.
        std::ptr::without_provenance(self.expressions.len() << 3)
    }

    pub(crate) fn solve(
        &mut self,
        root: NodeId,
        space: Size<AvailableSpace>,
        measurer: LeafMeasurer<'_>,
        rounded: bool,
    ) {
        self.rounded = rounded;
        let mut view = Solver {
            tree: self,
            measurer,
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
        let value = entry.expression.resolve(basis);
        let min = if entry.is_inset { -1_000_000.0 } else { 0.0 };
        if value.is_nan() {
            0.0
        } else {
            value.clamp(min, 1_000_000.0)
        }
    }
}

struct Solver<'tree, 'measure> {
    tree: &'tree mut LayoutTree,
    measurer: LeafMeasurer<'measure>,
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
                                solver.measurer.measure(ctx, known, avail)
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
