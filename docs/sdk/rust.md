# Rust 0.11 programmatic API

From the workspace run the [builder](../../crates/presentlib-sdk/examples/results.rs) and [source project](../../crates/presentlib-sdk/examples/source.rs) with:

```sh
cargo run -p presentlib-sdk --locked --example results
cargo run -p presentlib-sdk --locked --example source
cargo doc --locked -p presentlib-sdk --features native --no-deps
```

Use a path dependency on crates/presentlib-sdk while the package is staged locally. The default build is static and supports the browser target. Feature native adds the host policy and script adapter. Existing engine crates own the document, style, layout, PPTX and SVG implementations. Use [compile_source and compile_document](../../crates/presentlib-sdk/src/lib.rs) to run against the same context and strict setting.

1. Construct Presentation and add slides by ID. Each add returns a node inside the owned tree. Borrow it long enough to populate the container, then request another slide.
2. Validate with snapshot, or compile directly. A frozen snapshot keeps an independent copy of authored content. Changes to the original builder have no effect on a previously compiled result.
3. Register assets and fonts on CompileContext. Asset paths are relative to the virtual project. Use the chart and table constructors where typed arrays are more convenient than authored attributes. Placement remains in the shared layout solver.
4. Compile once. Read diagnostics, slide_count, inspection, svgs and pptx_bytes. The result borrows the session. Export calls are sequential; use distinct sessions for independent jobs. Drop the layout to mutate assets or recompile.
5. Use the [wire contract](public-contract.md) for type-neutral transport, strict output selection, capability checks and structured errors. Resource limits apply to the decoded tree and to its expanded meaning.

For an authorized native file under a specified policy see the [native integration test](../../crates/presentlib-sdk/tests/contract.rs). The CLI preserves its file, module, extension, template and diagram options. No app file path is read from the static JSON transport. Script feature unification does not grant evaluation to a static request. [Native host details](hosts.md).
