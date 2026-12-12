# Plan: Fix Diagram Connector Rendering Bug

## Top-Level Overview
Diagram-compiled connectors (both in flowcharts and sequence diagrams) that are vertical or diagonal are currently rendering as short horizontal stubs (40pt long) instead of connecting to their target nodes. Straight horizontal chains might appear to render correctly, but they are also truncated to the default 40pt length.

Through code search and trace analysis, we uncovered the precise root cause:
1. During diagram compilation (e.g. flowchart and sequence diagram layout), the connector elements are properly calculated and populated with correct endpoint coordinates in `connector_points` (e.g. `Some((x1, y1, x2, y2))`).
2. When layout node extraction occurs, these diagram elements are mapped to `LayoutNode` objects with `connector_points` properly offset by the parent rectangle.
3. However, after node extraction, the layout pipeline runs `resolve_connectors` on the entire layout tree to resolve standard (HTML/CSS-defined) connector coordinates.
4. Because diagram connectors are also represented as `NodeKind::Connector` and have `from`, `to`, `x1`, `y1`, `x2`, `y2` set to `None` on the node, `resolve_connectors` treats them as "dangling connectors with no endpoints" and **overwrites** their meticulously computed `connector_points` with a fallback horizontal stub of length 40.0 pt (`DANGLING_LENGTH_PT`).

The solution is to modify `resolve_connectors` to skip processing if `ln.connector_points` is already populated (`Some`), as this indicates the connector's geometry has already been compiled/resolved and does not need ID or coordinate resolution.

---

## Sub-Tasks

### 1. Implement Short-Circuit in Connector Endpoint Resolution
- **Intent**: Prevent `resolve_connectors` from overwriting already-populated `connector_points` on compiled diagram connector nodes.
- **Expected Outcomes**:
  - `resolve_connectors` in `crates/presentlib-layout/src/connectors.rs` early exits for any `LayoutNode` where `connector_points` is already `Some(...)`.
- **Todo List**:
  - [ ] Add an early check `if ln.connector_points.is_some()` at the start of `resolve_connectors` in `crates/presentlib-layout/src/connectors.rs`.
  - [ ] Recurse into children of skipped nodes to ensure any nested connectors are still processed (though diagram nodes don't have children, this keeps recursion complete and safe).
- **Relevant Context**:
  - File: `crates/presentlib-layout/src/connectors.rs`
  - Function: `resolve_connectors`
- **Status**: `[x] done`

### 2. Verify Fix with Layout and Pipeline Tests
- **Intent**: Validate that diagram connectors now retain their correct endpoints and compile correctly, without regressions.
- **Expected Outcomes**:
  - Existing tests run successfully.
  - Snapshot tests that assert layout output or rendering are updated to show correct coordinates/dimensions.
- **Todo List**:
  - [x] Run `cargo test -p presentlib-diagram` to verify diagram layout and check snapshot changes.
  - [x] Update any changed snapshots if the layout or coordinates are now correctly represented in snapshots.
  - [x] Run `cargo test` across the entire workspace to ensure no regressions in other packages (like `presentlib-pptx` or `presentlib-svg`).
- **Relevant Context**:
  - Commands: `cargo test`
  - Test files: `crates/presentlib-diagram/tests/layout_snapshots.rs`
- **Status**: `[x] done`
