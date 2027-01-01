# SDK host support and migration

The reference artifact is an editable PPTX with native text, native tables and editable charts. [Authoring and installation examples](../../examples/sdk/README.md) and [wire contract](public-contract.md) target this checkout. Package versions follow the workspace manifest.

| Operation | Rust | Python | TypeScript / Node | Browser |
|---|---|---|---|---|
| Version/capabilities | version, build_info, capabilities | sdk_info | capabilities | compiler.sdkInfo() in WASM, request.require in the client |
| Authored input | Presentation, FrozenDocument, Element | presentlib.Deck, Slide and elements, or presentlib_rs.compile_document; low-level presentlib_rs.Presentation, Slide, Container | Presentation, Slide, Container, DocumentSpec | DocumentSpec in the worker |
| Static source, project and binary data | SourceProject and session assets | presentlib.SourceProject, compile_source, compile_request | compile | client.compileRequest |
| Native file project | native feature, explicit options | Existing build_file and lint_file | Caller stages bytes and source files | Virtual files only |
| Build scripts | Native policy with script feature | Legacy native functions and profile | Static JSON only | Existing isolated script worker on source requests |
| Inspection, warnings and strict mode | CompiledPresentation | Deck.compile, Deck.validate and CompiledResult.box_of; compile_request | compile | compileRequest |
| Static SVG and PPTX | svgs and pptx_bytes | CompiledResult.svgs and save_pptx; render_svgs and pptx_bytes | compile and pptxBytes | exportPptx and compileRequest |
| External tools and presentation UI | Native CLI can enable providers | Host-gated legacy features | SDK rejects unsupported capability requests | UI owns preview, sandbox and downloads |
| Import for analysis | Existing native decompile command | Native CLI if separately installed | Native CLI if separately installed | No decompile operation |

## Rust

Version 1 supports source entry plus virtual resources in [the source example](../../crates/presentlib-sdk/examples/source.rs). Use cargo run --locked -p presentlib-sdk --example source. Use --features native for opt-in host APIs. FileProject borrows a path, optional template and stylesheet list. NativePresentation::compile_file takes explicit CompileOptions through the IR security module. Keep host permissions, file reads and renderer lifetimes in scope for all exports. The command line and the legacy Python module share this host adapter. Neither receives SDK-authored script privileges.

Session and the virtual compile request are the static entry points on all hosts. Use compile_source or compile_document for multiple exports. A builder, slide or element owns its children. move_slide accepts a zero-based destination in the final order. A failed move leaves the deck intact. snapshot freezes independent authored intent. Generated requests own all data including in-memory assets. No persistent cache crosses a versioned call.

## Python

Maturin packages one wheel with two modules. `presentlib`, new in 0.12, is the Python SDK: build a `Deck` with context managers and compile it with one `compile_document` call. See [Authoring from Python](python.md) and the [Python examples](../../examples/python/README.md). `presentlib_rs` is the PyO3 extension underneath it. Its installed stub is presentlib_rs/__init__.pyi.

`presentlib_rs` also has a low-level `Presentation` builder. See [author.py](../../examples/sdk/author.py) for direct editable output. Containers return handles for nested layout. Their parent slide is recovered by ID after reordering, where the children are append-only. Geometry is computed only in Rust. The presentation snapshot owns all strings and asset bytes while the GIL is released for compilation. Use a unique ID for each authoring call.

- pptx_bytes returns bytes. Pass binary assets as a mapping with canonical project names. render_svgs returns one XML string per page. CompileError is a ValueError subclass carrying JSON diagnostics. Invalid Python arguments and immediate builder errors can raise TypeError, ValueError or OverflowError.
- compile_request accepts JSON text and returns JSON text. Use json.loads and check ok before decoding pptxBase64 with base64.b64decode. to_json returns an owned authored document. Reuse a versioned request to get a single layout and multiple exports.
- Keep build_file, build_str, render_svgs and lint_file for existing source projects, security profiles and warning strings. Existing code can keep its four imports. The wheel smoke test checks a strict failure with a pre-existing file. Migration of individual slides to the authoring object is optional.

## Node

The npm package is a private staging artifact. Staging produces one local binary for one OS and CPU. Do not copy the Windows .node file to a Linux environment. The addon targets Node-API 6 via napi-rs 3.18 and napi-derive 3.9. Test Node 22 and 24 in the staged jobs. See [Node release status](https://nodejs.org/en/about/previous-releases) and [Node-API ABI guidance](https://nodejs.org/api/n-api.html). A Node-API ABI guarantee cannot substitute for staging the correct toolchain, platform libraries and CPU.

The native async entry creates an owned request, runs the shared Rust compiler in a Node-API task and resolves an SDK report. The wrapper does object assembly and serialization. pptxBytes, buildDocument, exportProject, previewProject and raw compileRequest are blocking conveniences. Use await deck.compile() or await compile(request) on request-handling threads. Compilation snapshots the intent before returning the promise. An invalid document produces an unsuccessful report. Transport exceptions, including a JavaScript serialization cycle, reject the promise. The raw byte functions throw on failure. Await success and decode the base64 string using Buffer.from(value,"base64"). Addon loading does not need a browser or executable.

## Browser

Use the existing client through [the worker entry](../../examples/sdk/worker.ts). Ready, recovery and disposal remain owned by the client. The request version is checked inside the worker. The worker adds one request discriminator without changing existing static compile, SVG, lint or playback exports. New reports return requested outputs and diagnostics. For a byte-only export call exportPptx with {document}. The latter retains the existing worker asset registry. compileRequest creates an isolated session and receives assets directly in the encoded request. Project script expansion continues to use the pre-existing isolated worker, never native Node and never the static object compiler. Runtime protection still includes worker deadlines and rejection of pending calls on worker failure.

For an existing markup project continue using compile and exportPptx with entry, files and scriptMode. To migrate, convert a single deck at a time and compare the editable slide data and preview under the same font selection. Importing the browser client into TypeScript needs only erased type declarations. No addon or Node platform package is included in the web bundle.

## Unsupported scope

Keep automated file watching, rich import, live Office editing, external providers, local font discovery and arbitrary template scripting behind the explicit hosts that implement them. Cross-language operations advertise their capabilities at request version 1. A requested external provider or active script element is rejected. There is no promise to preserve arbitrary input packages, signatures, unsupported media or visual pixel equivalence.

## Native addon admission

Node runs a Rust Node-API addon. It uses the pinned Cargo.lock versions of napi, napi-derive and napi-build. The [Task trait](https://docs.rs/napi/3.18.0/napi/trait.Task.html) separates compute from JS value conversion. The addon includes neither a TypeScript layout system nor an embedded Chromium. A test registers a timer before compiling a 24-slide document, verifies that the timer fires before completion, and then validates the exported previews. Sync methods are for explicitly blocking callers. Account for future requests queued on the Node-API pool and garbage collection of large base64 payloads. Capped requests and one shared compile per output set do not establish a process-wide job quota.

For the Windows x64 addon, clean installs verified the 22.24.0, 24.24.0 and 26.15.1 runtimes. Other targets are proposed CI coverage. Requesting filesystem access or a script runtime over v1 fails capability negotiation.

See [installation](../../examples/sdk/README.md) and [source migration](migration.md) for the public entry points.
