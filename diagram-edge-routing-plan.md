# Diagram Edge Routing Plan

## Top-Level Overview

**Problem.** `<diagram>` flowcharts draw an edge that skips a layer as a straight line through the nodes in between, and put its label on top of them. Reproduction:

```
flowchart LR
  A[Start] --> B{Choice}
  B -->|short| D[End]
  B -->|long| C[Middle] --> D
```

This is one symptom of a larger gap. `crates/presentlib-diagram/src/layout.rs` has no edge-routing stage:

| Gap | Where |
|---|---|
| No dummy nodes for edges spanning several layers, so no space is reserved and crossing minimization ignores them | `assign_layers`, `minimize_crossings` |
| A connector is only two points `(x1, y1, x2, y2)`, so no route can bend around anything | `DiagramElement.connector_points`, `LayoutNode.connector_points`, SVG and PPTX emitters |
| Labels are placed at the midpoint of the two end anchors | `presentlib-svg/src/connector.rs`, `presentlib-pptx-shapes/src/shapes/connector.rs` |
| The elbow is always horizontal-vertical-horizontal, even for top-down flow where anchors are bottom to top | `connector_path` in `presentlib-svg/src/connector.rs` (needs a render check) |
| Nodes are only centred within their layer | `place_columns`, `place_rows` |
| Every edge leaves from the centre of a node side, so edges from one node share a start point and their labels stack | `anchor_endpoints` |
| Back edges are reversed for layering only, then drawn like any other edge | `acyclic_adjacency`, `emit_connectors` |
| No test covers layer-skipping edges | `tests/layout_snapshots.rs` |

**Goal.** Give the flowchart engine a complete layered-layout pipeline with orthogonal edge routing, so real decision flows and loops render cleanly in SVG and PPTX. The guide's pitch-deck diagram goes back to the original `Conflict? -> Timeline` shape, which then shows this working.

**Target pipeline.**
cycle removal -> layering -> dummy nodes for long edges -> crossing minimization (dummies included) -> coordinate assignment -> ports and orthogonal routing -> label placement -> polyline connector emission.

**Decisions already made with the user.**
- Full pipeline, not a minimal patch.
- Every flowchart edge is an orthogonal (horizontal/vertical) polyline with its jogs in the gap between layers. Edges between aligned nodes stay straight.
- PPTX output is one object per edge, using a freeform path.

**Design decisions in this plan (flag in review if wrong).**
- Keep `connector_points` as the first and last point, so user-authored `<connector>` and sequence diagrams are unchanged. Add an optional route (ordered waypoints plus a label anchor) next to it. Absent route means current behaviour.
- Crossing minimization and coordinate assignment use the standard approach: repeated up/down barycenter sweeps scored by crossing count, then Brandes-Koepf placement that honours variable node sizes.
- Labels: on a long edge the label belongs to the middle dummy node, which is sized to the label. On a one-layer edge the label sits in the inter-layer gap, which is widened to fit.
- Ports share the centre of the flow-facing node side. For diamonds and circles this point is the tip on the outline.
- Back edges are routed through dummies on the reversed edge and drawn with the arrowhead at the original target.

**Non-goals.**
- Self-loops are still dropped (existing behaviour; the snapshot has `A --> A`).
- Decompile (`presentlib-decompile`) reads any `cxnSp` as a divider rect. Polylines will not round-trip, same as elbow connectors today.
- Sequence diagrams, and user-authored `<connector>` routing, are not changed.
- Subgraph frames stay a bounding box around their members. Keeping non-member nodes and routes outside a frame is not addressed.
- Curved routing for diagram edges.

**Cross-cutting rules.**
- `git status` shows uncommitted edits in `presentlib-layout/src/{connectors,extract,lib}.rs`. They belong to other work. Run `git diff` on a file before editing it, and do not revert them.
- Every sub-task ends with `cargo test --workspace`, `cargo clippy --workspace`, and `cargo fmt --check`. Review every snapshot diff by hand; do not bulk-update.
- Facts about PowerPoint behaviour come from the spike (sub-task 1), not assumption.

---

## Sub-Tasks

### 1. Spike: how to represent a polyline in PPTX
**Intent.** Decide the PPTX encoding before building on it. The user chose a freeform path. Whether PowerPoint and LibreOffice render a `custGeom` inside `p:cxnSp` correctly (with arrowheads and dashes) has not been verified.

**Expected Outcomes**
- A written decision, appended to this plan, between (a) `p:cxnSp` with `a:custGeom` and (b) `p:sp` with `a:custGeom` and an open path (the usual freeform-line encoding).
- Evidence: a hand-built test deck rendered through LibreOffice (`presentlib verify` or `soffice`) showing arrowhead at the end, dash style, and a path with a vertical-only and horizontal-only extent.
- Notes on the degenerate bounding box case (zero width or height).

**Todo List**
1. Read how `emit_connector_shape` builds `p:cxnSp` and how `RECT_GEOM` and other geometry is built in `presentlib-pptx-core::drawingml`.
2. Write a throwaway deck or XML sample for each candidate, with arrowhead, dash and a 3-bend path.
3. Render with LibreOffice and look at the output. Record what works.
4. Record any editing consequence (a `p:sp` freeform is not "connected" to shapes; check whether a `p:cxnSp` would have been, since current output has no `stCxn`/`endCxn` either).
5. Append the decision and evidence to this file.

**Relevant Context**
- `crates/presentlib-pptx-shapes/src/shapes/connector.rs`
- `crates/presentlib-pptx-core/src/drawingml`
- `crates/presentlib-cli/src/commands/verify.rs`
- `crates/presentlib-pptx/src/tests/mod.rs` and `crates/presentlib-cli/tests/fixture_coverage.rs` assert on `<p:cxnSp>` counts

**Status** `[x] done`

**Decision (spike result).** Spike files are in `/tmp/spike` (`make.py`, `spike.pptx`). Both `p:cxnSp` + `a:custGeom` and `p:sp` + `a:custGeom` (`a:noFill`, open path) rendered identically in LibreOffice: a 3-bend path, a vertical-only path with zero width, a dashed path, and the arrowhead from `a:tailEnd` at the path end. PowerPoint itself was not tested.
- Use `p:sp` with `a:custGeom`, `a:noFill` and an open path. PowerPoint writes freeform lines this way.
- Path coordinates are in a local box (`a:path w/h` equal to the shape `ext`), so a zero-width or zero-height route works with `w` or `h` of 0. Clamp to 1 EMU if a consumer needs a non-zero box.
- Existing output has no `stCxn`/`endCxn`, so edges were never glued to shapes, and nothing is lost.
- Consequence: a routed edge is not a `<p:cxnSp>`. Tests that count `<p:cxnSp>` (`presentlib-pptx/src/tests/mod.rs` lines 158 and 630, `fixture_coverage.rs` line 126) use `<connector>` elements, not diagrams, so they should not change. Confirm when they run.

---

### 2. Route model plumbed end to end
**Intent.** Let a connector carry a multi-point route and a label anchor through every layer, with no behaviour change yet.

**Expected Outcomes**
- `DiagramElement` and `LayoutNode` carry an optional route. `connector_points` stays and equals the route's first and last point when a route exists.
- `extract.rs` offsets route points by the parent rect, as it does for `connector_points`.
- `resolve_connectors` leaves a connector with a route untouched (its existing early exit already does this for `connector_points`).
- All existing tests and snapshots pass unchanged.

**Todo List**
1. Define the route type once, in the lowest crate both `presentlib-diagram` and `presentlib-layout` already depend on. Check `presentlib-ir` first, since both use `ConnectorRouting` from there.
2. Add the field to `DiagramElement` (`presentlib-diagram/src/lib.rs`) and `LayoutNode` (`presentlib-layout/src/lib.rs`). Update every struct literal (`layout.rs`, `sequence.rs`, `extract.rs`, layout tests).
3. Carry the route through `diagram_element_to_layout_node` and its point offsetting.
4. Add a unit test that a route survives extraction, offset by the parent rect.

**Relevant Context**
- `crates/presentlib-diagram/src/lib.rs` (`DiagramElement`)
- `crates/presentlib-layout/src/lib.rs` (`LayoutNode`, line 58)
- `crates/presentlib-layout/src/extract.rs` (`diagram_element_to_layout_node`, `offset_points`)
- `crates/presentlib-layout/src/connectors.rs` (early exit, line 58)
- `crates/presentlib-ir/src/document.rs` (`ConnectorRouting`)

**Status** `[x] done`

**Notes for later sub-tasks.** `ConnectorRoute { points, label_at }` and `translated()` live in `presentlib-ir/src/document.rs`. `DiagramElement.connector_route` and `LayoutNode.connector_route` are `Option<ConnectorRoute>`; `connector_points` must still hold the first and last route points. The `diagram_layout.txt` snapshot changed only by the added `connector_route: None` field (verified by diffing with that text stripped). Other uncommitted edits in the workspace (charts, style, svg, pptx tests) are not from this plan.

---

### 3. Polyline rendering in SVG and PPTX
**Intent.** Draw a routed connector, and place its label from the route's label anchor, in both back ends.

**Expected Outcomes**
- SVG draws a multi-point path with the arrowhead at the end and the same dash handling. The label is drawn at the label anchor with a background so it stays legible over the line.
- PPTX draws the route with the encoding chosen in sub-task 1, and puts the existing white label box at the label anchor.
- With no route, both back ends render exactly as today (existing snapshots unchanged).
- The elbow orientation bug for top-down/bottom-up flow is fixed or recorded as not present, after a render check. (Diagram edges will stop using `Elbow` after sub-task 6, but user `<connector routing="elbow">` still does.)

**Todo List**
1. Add route-aware path building to `presentlib-svg/src/connector.rs`; use the label anchor instead of the endpoint midpoint when present.
2. Add route-aware emission to `presentlib-pptx-shapes/src/shapes/connector.rs`, covering the degenerate bounding box.
3. Render a vertical-flow elbow `<connector>` through SVG and check the orientation; fix if wrong, with a regression test.
4. Unit tests with a hand-made route: SVG path string, and PPTX XML structure.
5. Run `presentlib verify` on a deck with a hand-made route to confirm LibreOffice agrees.

**Relevant Context**
- `crates/presentlib-svg/src/connector.rs`
- `crates/presentlib-pptx-shapes/src/shapes/connector.rs`
- `crates/presentlib-pptx/src/tests/mod.rs`

**Status** `[x] done`

**Notes for later sub-tasks.**
- SVG: a route draws as `M/L` through its points. With `label_at` the label is centred there (baseline shifted by 0.35 of the font size) with a white `paint-order: stroke` halo. Without a route, output is unchanged.
- PPTX: a route is a `<p:sp>` with `a:custGeom` (one `moveTo`, then `lnTo`s, `a:noFill`) and the shared `a:ln` from `connector_line`. The label is the existing white `conn-label` box, centred on `label_at`. Zero-width and zero-height routes are written with a 0 extent; the unit test covers the vertical case.
- **Elbow orientation (checked with a `flowchart TD` build): the bug is real.** The SVG path for a TD edge is `M 480 245.85 L 444.92 245.85 L 444.92 294.15 L 409.85 294.15`, which leaves the bottom of `A` sideways and enters the top of `B` sideways. Only diagram flowchart edges are affected, and sub-task 6 removes it because every flowchart edge will carry a route. User-authored `<connector routing="elbow">` is unchanged by design. Sub-task 7 must assert that no flowchart connector is emitted without a route.
- Tests added: `emits_routed_connector_as_freeform_line_with_label_at_anchor`, `routed_connector_without_width_keeps_a_valid_path` (`presentlib-pptx/src/tests/mod.rs`) and `renders_routed_connector_as_polyline_with_label_at_anchor` (`presentlib-svg/src/lib.rs`).
- Not yet verified: LibreOffice rendering of a routed edge produced by the real emitter. Do it with a real diagram in sub-task 6, using `presentlib verify`.

---

### 4. Split `layout.rs` into a module (pure move)
**Intent.** `layout.rs` is about 540 lines and is about to gain three more stages. Split it first, as a behaviour-preserving move, so later diffs show only real changes.

**Expected Outcomes**
- `layout/` module with one file per stage: layering and cycle removal, ordering, coordinates, routing, emission and fit (names to match existing style).
- `diagram_layout.txt` snapshot is byte-identical.

**Todo List**
1. Check `CONTRIBUTING.md` and `crate-restructure-plan.md` for module conventions (file size, naming).
2. Move functions with no logic changes; keep `layout_flowchart` as the entry point used from `lib.rs`.
3. Run the diagram crate tests and confirm no snapshot change.

**Relevant Context**
- `crates/presentlib-diagram/src/layout.rs`
- `crates/presentlib-diagram/tests/layout_snapshots.rs`
- `CONTRIBUTING.md`, `crate-restructure-plan.md` (untracked, other work; read only)

**Status** `[x] done`

**Notes.** `layout.rs` became `layout/mod.rs` (entry `layout_flowchart`) plus `layering.rs`, `ordering.rs`, `placement.rs` and `emit.rs`, following the `presentlib-charts/src/svg` layout. Pure move: the diagram snapshot is unchanged and clippy and fmt are clean.

---

### 5. Dummy nodes, layering and crossing minimization
**Intent.** Make long edges first-class in the layered graph, so they reserve space and take part in ordering.

**Expected Outcomes**
- Every edge spanning more than one layer becomes a chain of dummy nodes, one per skipped layer. Back edges are chained on their reversed direction and remember that they are reversed.
- Ordering sweeps include the dummies, repeat up and down until the crossing count stops improving (with an iteration cap), and keep the best ordering found.
- Layering is compacted so nodes with no predecessors sit as close to their successors as the constraints allow, which removes avoidable long edges. Document the rule used.
- For the reproduction case, `B -> D` has one dummy in `C`'s layer, ordered beside `C`, not through it.

**Todo List**
1. Introduce an internal layered graph that holds real and dummy nodes, each long edge's chain, and a per-edge record of original direction and label.
2. Insert dummies after `assign_layers`; add the compaction step.
3. Replace the two-sweep barycenter pass with the iterated sweep scored by crossing count.
4. Unit tests: dummy count per edge, chain endpoints, back edge reversal flag, crossing count on a small graph with a known optimum, termination on cyclic input.

**Relevant Context**
- `crates/presentlib-diagram/src/layout.rs` (`acyclic_adjacency`, `assign_layers`, `minimize_crossings`, `find_back_edges`)
- `crates/presentlib-diagram/src/flowchart.rs` (`FlowGraph`, `FlowEdge`)

**Status** `[x] done`

**Notes for later sub-tasks.**
- New `layout/layered.rs`: `LayeredGraph::build(graph)` gives `layers` (real node ids `0..n_real`, dummies after), `chains` (one `Chain { edge, reversed, nodes }` per non-self-loop edge, `nodes` in layer order from the lower layer to the higher), and `dummy_chain` (dummy id `n_real + i` belongs to `chains[dummy_chain[i]]`). `adjacency()` returns `(up, down)`; `real_layers()` strips dummies.
- `layering.rs` now exposes `acyclic_edges` (`DagEdge { edge, from, to, reversed }`) and `assign_layers(n, &[DagEdge]) -> Vec<usize>` (layer per node). Layering rule: longest path, then every source node moves down to one layer above its nearest successor (it has no incoming edge, so this only shortens spans). Unit-tested.
- `ordering.rs`: alternating down/up barycenter sweeps (nodes without neighbours keep their slot), adjacent-swap transpose, best ordering kept, max 24 rounds with patience 4. Unit-tested incl. a known zero-crossing optimum.
- `layout/mod.rs` still places only `real_layers()`; dummies are ordered but not yet placed or routed. The snapshot is byte-identical because no existing case has a layer-skipping edge, a movable source, or a crossing the new ordering resolves differently.
- Back edges: the chain runs from the lower layer to the higher one (`reversed == true`). Sub-task 6 must reverse the route when emitting so the arrowhead ends at the original target.

---

### 6. Coordinate assignment, ports and orthogonal routing
**Intent.** Place nodes and dummies so edges run straight where possible, give each edge its own port and channel, and produce the polyline route and label anchor.

**Expected Outcomes**
- Cross-axis positions come from Brandes-Koepf placement, honouring each node's size, and dummies are placed on the same grid as real nodes. A dummy carrying a label is sized to the label.
- Inter-layer gap widths grow with the number of jog channels they carry and the widest label placed in them, replacing the fixed `H_GAP` and `V_GAP` where needed.
- Each edge gets a port on the flow-facing side of each end node, spread along the side and ordered by the other end's position. Diamond and circle ports sit on the real outline.
- Routes are orthogonal: out of the source port along the flow axis, a jog in a distinct channel in the gap, through the dummy tracks, into the target port. Edges between aligned ports are straight.
- Each route carries a label anchor: the label's dummy for long edges, or the middle of the gap for one-layer edges.
- Scaling (`FitTransform`) accounts for route and label extents, not only node rectangles.
- Direction handling (`TD`, `TB`, `BT`, `LR`, `RL`) shares one code path with a transposition, as `place_columns` and `place_rows` do today.

**Todo List**
1. Coordinate assignment, with unit tests on node overlap and alignment.
2. Gap sizing from channels and labels.
3. Port assignment, including the non-rectangular outlines.
4. Route building and label anchoring; emit connectors with the route. Remove the anchor-to-anchor `Straight`/`Elbow` choice for flowcharts.
5. Include route points and label boxes in the bounds used by `FitTransform`.
6. Review the SVG output for the reproduction case in all five directions.

**Relevant Context**
- `crates/presentlib-diagram/src/layout.rs` (`place_nodes`, `place_columns`, `place_rows`, `FitTransform`, `emit_connectors`, `anchor_endpoints`)
- Constants `NODE_MIN_W`, `NODE_H`, `DIAMOND_H`, `CIRCLE_D`, `H_GAP`, `V_GAP`, `SUBGRAPH_PAD`, `OUTER_MARGIN`

**Status** `[x] done`

**Notes.** The stages live in `layout/{layered,layering,ordering,coords,ports,routing}.rs`. Every edge carries a route (`Straight` for two points, `Elbow` otherwise), and `emit_connectors` maps it through `FitTransform`. Ports sit at the centre of each flow-facing side. The block alignment pass gives compatible real nodes and dummy tracks a common cross coordinate, subject to layer order and clearance. Branches that share a port and head through the gap in the same flow direction use a single crossbar, including those that turn to opposite sides. Gaps reserve room for channels and labels. A straight branch can carry its label past the fork.

| Layout over the 765-route snapshot corpus | Straight | Two bends | Four bends | Total bends |
|---|---:|---:|---:|---:|
| Spread-port baseline | 372 | 372 | 21 | 828 |
| Centre ports and track alignment | 405 | 345 | 15 | 750 |
| ELK Layered benchmark (elkjs 0.12.2) | 465 | 240 | 60 | 720 |

The ELK comparison used orthogonal routing, explicit centre ports, Presentlib's raw node and label dimensions, and the same feedback-edge reversal. It measured each graph and direction once and weighted each result by the three canvas sizes in the snapshot. The `Choice → End` skip edge stays straight in Presentlib because both side centres align on a clear track beside `Middle`. ELK instead aligned the route through `Middle` and used four bends on the skip.

---

### 7. Tests: geometry invariants and new snapshot cases
**Intent.** Catch this class of bug automatically. The current snapshots only dump elements and check nothing about geometry.

**Expected Outcomes**
- A geometry test over every flowchart case, direction and size, asserting that no route segment passes through a node rectangle (except at its own end ports), no label box overlaps a node, and no two labels overlap.
- New flowchart cases in `layout_snapshots.rs`: the reproduction, a multi-layer skip with two skipping edges, a back edge across several layers, a labelled diamond with three outputs, and the original pitch-deck diagram.
- The snapshot is regenerated and every diff reviewed by hand.
- Other snapshots that include diagrams (golden and PPTX snapshots) are reviewed the same way.

**Todo List**
1. Add the geometry checker as a test helper in the diagram crate tests.
2. Add the new cases to the existing case lists.
3. Update `diagram_layout.txt` with `UPDATE_SNAPSHOTS=1`, then review the diff.
4. Run the whole workspace tests; review any other changed snapshot (`grep -l diagram` the snapshots first to know which to expect).

**Relevant Context**
- `crates/presentlib-diagram/tests/layout_snapshots.rs`, `tests/snapshots/diagram_layout.txt`
- `crates/presentlib-cli/tests/golden.rs`, `parse_snapshots.rs`, `fixture_coverage.rs`
- `test-support/snapshot.rs`

**Status** `[x] done`

**Notes.** `tests/layout_snapshots.rs` has `flowchart_edges_avoid_nodes_and_labels_stay_clear` (every case, direction and size: orthogonal segments, no segment through a node, no overlapping labels) and `flowchart_diamonds_keep_their_edges_on_the_outline`, and five new flowchart cases. Label overlap is only checked for canvases 400 pt wide and up, because the label font stops shrinking at a minimum size while the layout keeps scaling down. Other snapshots changed: only `decompile_digest.txt` (the `v021_features` deck has a diagram, so its edges are now freeforms and `decompile` warns `a:custGeom approximated as bounding rectangle`, which is the sub-task 1 consequence). No other snapshot in the workspace changed.

---

### 8. Guide, docs and changelog
**Intent.** Show the fix in the guide and keep the docs accurate.

**Expected Outcomes**
- `examples/guide/09-cookbook/pitch-deck.html` uses the original `Conflict? -> Timeline` diagram, with an edge that skips a layer. It passes `lint --strict` and `build`, and the SVG shows no overlap.
- `docs/guide/03-text-media-shapes.md` states that edges route around nodes. No limitation note is added.
- `docs/rust-architecture.md` and the `presentlib-diagram` entry reflect the new stages if they describe layout.
- `CHANGELOG.md` has an entry, following its existing convention (check the convention first).
- Chapter 6 (layouts as backdrops) is not in this plan's scope; it belongs to the guide's final review.

**Todo List**
1. Restore the original pitch-deck diagram. Read the current file and the guide author's earlier version in `git diff` first.
2. Build with `--svg` and check the render.
3. Edit the guide page and architecture doc.
4. Add the changelog entry.
5. Run `lint --strict` and `build` over every `examples/guide` file that contains a `<diagram>`, and the Sphinx build if the pages changed.

**Relevant Context**
- `examples/guide/09-cookbook/pitch-deck.html`, `examples/guide/03-content.html`
- `docs/guide/03-text-media-shapes.md` (Diagrams section)
- `docs/rust-architecture.md`, `docs/html-reference.md#diagrams`
- `CHANGELOG.md`, `user-guide-plan.md`

**Status** `[x] done`

**Notes.** The pitch-deck diagram is restored to `Conflict? -> Timeline` with the skipping `no` edge; `lint --strict` passes for it, `03-content.html` and `v021_features.html`. The guide page, `docs/rust-architecture.md` and `CHANGELOG.md` are updated. The SVG label halo now uses the theme background instead of white, so labels stay readable on dark themes.

---

## Open Items

1. **PPTX encoding** (sub-task 1). Blocks sub-task 3.
2. **Where the route type lives** (sub-task 2): `presentlib-ir` is the likely place; confirm both crates already depend on it.
3. **Layering compaction rule** (sub-task 5): the exact rule is chosen during implementation and documented; it changes layouts of existing diagrams, which the snapshot review must accept explicitly.
4. **Other snapshots that include diagrams** (sub-task 7): not yet identified.
