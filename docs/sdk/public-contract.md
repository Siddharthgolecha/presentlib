# Authoring contract v1

Start with [results.json](../../examples/sdk/results.json). The root requires version 1, title and 1–200 ordered slides. Each slide requires id and children. Optional notes contain plain text and fade enables the fade transition. Slides use 16:9.

Each child requires kind and id. IDs share one namespace across the deck and use ASCII letters, digits, underscores and hyphens. Optional text precedes children. The attrs dictionary uses string values including units such as 16pt. See the [Rust schema](../../crates/presentlib-sdk/src/lib.rs) for accepted keys. The adapter escapes text and attributes, rejects template delimiters and delegates markup semantics to the existing parser. A recognized attribute can still be ignored by an incompatible tag. Native preservation of each ID is unverified.

## Rust

Run cargo run --locked -p presentlib-sdk --example results. The [example](../../crates/presentlib-sdk/examples/results.rs) writes target/results.pptx. Presentation::compile borrows a mutable Session until the compiled handle drops. Pass true to reject warnings before export. The handle exposes diagnostics(), svgs() and pptx_bytes(). For static projects pass session::Request with entry, files and show_boxes to Session::prepare. Use Session::add_asset for virtual files and Session::add_font for fonts. The session enforces the existing untrusted policy. Objects lower to static source and consume the same budgets.

## Bindings and migration

Python accepts slide dictionaries via Presentation.add_slide. Call pptx_bytes() or pptx_bytes(strict=True). The module also accepts complete JSON strings through build_document. Existing file and HTML functions retain their signatures. See [Python](../../examples/sdk/results.py).

Build presentlib-node and copy the native dynamic library into crates/presentlib-node/presentlib_node.node. Require that directory from CommonJS. Presentation.addSlide accepts slide objects and pptxBytes returns a Buffer. See [Node](../../examples/sdk/results.cjs) and [TypeScript](../../crates/presentlib-node/index.d.ts). The local package is private and requires a matching platform binary.

In the Playground pass the parsed object to client.exportPptx({ document }) and use the returned bytes. The worker sends document JSON to Compiler.compileDocument. Source projects continue through the existing script worker. Rebuild WASM before running the modified client.

| Capability | Rust session | Python and Node document exports | Browser worker |
|---|---|---|---|
| Virtual projects, assets and fonts | Yes | Fresh session only | Existing session |
| Document to PPTX | Yes | Yes | Build checked |
| Reusable SVG and PPTX layout | Yes | No | Separate source requests |
| Scripts in document JSON | No | No | No |

For HTML, CSS, templates and script projects, retain existing entry points. Version 1 is experimental.

Python export_project and preview_project and Node exportProject and previewProject take a JSON string representing a static source project and an optional strict boolean. For example, serialize {"entry":"deck.html","files":{"deck.html":"<deck><slide><p>Hello</p></slide></deck>"}}. Export returns PPTX bytes and preview returns SVG strings in slide order.
