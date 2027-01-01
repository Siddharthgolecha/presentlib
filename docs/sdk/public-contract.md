# SDK version 1

The workspace package version and the authored document version are independent. A compiler at 0.12.0 accepts request version 1 and document version 1. See the [request schema](v1.schema.json), [quarterly deck](../../examples/sdk/results.json), [all-language examples](../../examples/sdk/README.md) and [local acceptance report](phase-2-1-evidence.md).

## One request

```json
{
  "version": 1,
  "outputs": ["pptx", "svg", "layout"],
  "input": {
    "type": "document",
    "document": {
      "version": 1,
      "title": "Quarterly results",
      "slides": [{
        "id": "intro",
        "children": [
          {"kind":"h1","id":"heading","text":"Quarterly results"},
          {"kind":"p","id":"body","text":"Editable <text> & numbers"}
        ]
      }]
    }
  }
}
```

Source projects replace input with an object such as the following. entry names a key in files. Relative references resolve from their containing file. The object entry point uses static authored nodes. Source input retains parser source locations.

```json
{
  "type": "source",
  "entry": "deck.html",
  "files": {
    "deck.html": "<deck><slide><h1>Quarterly results</h1><p>Editable &lt;text&gt; &amp; numbers</p></slide></deck>"
  }
}
```

The top-level assets map uses canonical project paths and standard base64 strings. Send documents with template, image or font dependencies in the same request as the bytes. Avoid a path that is also in files. The wire compiler uses an isolated session per call. The Rust session interface can reuse explicit uploaded assets, fonts and a bundled font catalog. Uploaded fonts and previews stay session-local.

JSON transport uses plain strings. The Rust entry is presentlib_sdk::contract::compile_json, Python exposes compile_request, the addon exposes compileRequest, and the WASM compiler exposes compileRequest. The Node compile and Playground client.compileRequest wrappers accept typed objects and return promises. Both parse the response and preserve the diagnostics. No binding calls the CLI to create a slide.

### Outputs and failure contract

Omit outputs to export PPTX. An empty array has the same meaning. Select pptx, svg, layout or lint for explicit outputs. Lint alone runs layout and validation. For SVG plus export, request the three artifacts together to share one layout.

All responses contain version, ok, slideCount and diagnostics. A successful export contains only the requested data fields. pptxBase64 is standard base64. svgs contains one string per page. layout.slides contains index, width, height and nodes in document tree order. Nodes have id, tag, kind, line, column, x, y, width and height. Geometry is in slide points from the top left. Slide indices in inspection are one-based. JavaScript, Python and Rust array offsets are zero-based. Geometry is for inspection, never the authoring input.

A failed request returns ok=false, a sorted diagnostic array and no output fields. Severity is error, warning or info. Check code before reading message. file, line, column, slide and nodeId may be null. Text locations start at one. Missing IDs can occur on synthesized decoration and source-mode elements. The authored id and nodeId are useful within the current deck. They are independent from PowerPoint's numeric object IDs, which are scoped to each slide.

| Cause | Example codes |
|---|---|
| Version, schema, document validation | invalid-request, invalid-document |
| Unsupported host feature | unsupported-capability, unsupported-script, unsupported-extension |
| Missing data or inaccessible template | missing-asset, invalid-template |
| Input parsing and style | html-parse, css-parse |
| Layout and font fallback | layout, layout-overflow, missing-font |
| Resource limits | limit-exceeded |
| Export and host faults | svg-export, pptx-export, internal-panic |

Warnings are advisory in the default request. strict=true rejects warnings before output. Info diagnostics remain visible. Native local file compilation has its own legacy signature and host-specific security settings. Compilers return in-memory exports. The caller owns the choice of file destination and replacement semantics. A caller should only replace an existing file once compilation succeeds.

### Authored vocabulary

The version-one object consists of a title, optional author, size, theme, template, stylesheet and ordered slides. Size defaults to 16:9. Use 4:3 or a positive finite custom size supported by SlideSize. Themes, type styles, colour tokens and static stylesheet selectors resolve through the same style engine as authored source. The template setting references a virtual PPTX or POTX. A slide can bind a named layout. Placeholder tags can be set on children. The template's import protections, master and placeholder semantics apply before layout.

ID strings use letters, digits, underscore and hyphen. Register one unique ID per slide and element, including chart series and table cells. Position by content using row, column, grid, gap, flex, align and padding. Set position to absolute and supply point lengths only for overlays. Lengths are strings. Use explicit units such as 12pt or 40%. Structural fields are checked before lowering. Use the [schema](v1.schema.json) for the complete key list. CSS support and diagnostics are those of the existing parser.

- h1, p and nested span provide editable paragraphs and basic rich text. The text field is literal. Element text precedes its authored children.
- row, column, grid, box and shape generate layout and native geometry. img accepts a virtual src. Use fit and crop for image fitting.
- table contains rectangular tr rows with td cells. chart contains one or more series, with comma-separated categories and corresponding finite values. Provide equal-length, nonempty sequences. Use the checked Rust table and chart helpers for structured data.
- Slide notes create speaker notes. The fade flag selects a transition. animate targets the actual editable object. See the [native chart and table](../../examples/sdk/results.json) for the tested v1 fields.

Version 1 rejects unknown structural fields, kinds, output names and incompatible versions. Use require to negotiate features. The list from capabilities is the authority. Future incompatible changes require a new request or document version. Generated TypeScript mirrors the wire spec. Returning a new diagnostic code does not require a schema increment. Consumers should preserve unfamiliar diagnostics and extra result fields.

For a chart element, the additive `chart_data` field accepts `categories: string[]`
and `series: { name: string; values: number[] }[]`. Include
`"structured-chart-data"` in the wire request’s `require` array when using it.
Do not combine it with legacy chart children, `attrs.categories`, or
`attrs.values`. Categories and series preserve array order; values must be
finite and match the category count. Existing delimited chart fields are unchanged.

For rich authoring, include `"rich-document"` in the wire request’s `require`
array whenever a document uses:
- Element kinds beyond the original 14 `v1` kinds (such as bare `text` runs for
  interleaved rich paragraphs, `h2`–`h6`, `b`/`i`/`u`/`s`/`code`/`a`/`br`/`sup`/`sub`/`mark`,
  `stack`, `card`, `ul`/`ol`/`li`, `caption`/`colgroup`/`col`/`thead`/`tbody`/`tfoot`/`th`,
  `divider`, `spacer`, `codeblock`, `math`, `svg`, `icon`, `smartart`, `diagram`,
  `connector`, chart sub-elements `item`/`axis`/`legend`/`datalabels`/`ref-line`/
  `plot-area`/`data-table`/`trendline`/`error-bars`).
- Attributes beyond the original 26 `v1` attributes (including `class`, `style`,
  and element-specific rich chart/table/animation attributes) or extended `animate` values.
- Rich `ChartSeries` options (`color`, `kind`, `axis`, `smooth`, `marker`,
  `format`, `show_values`, `trendlines`, `error_bars`) or stacked/combo/ChartEx chart kinds.
- Slide-level `transition`, `transition_duration`, `transition_dir`,
  `advance_on_click`, `advance_after`, or `attrs`, or deck-level `transition` /
  `transition_duration`.

`Kind::Text` emits a bare `ExpandedNode::Text` run with no wrapper tag (requiring
empty `children` and `attrs`). Slide `fade: true` and `transition` are mutually
exclusive. In-process bindings (`presentlib-py`, Rust callers) may emit rich
documents without wire `require` boilerplate.

## Ownership and policy

A Rust deck supports move_slide and slide_mut by ID. snapshot validates a separately owned document. Compiling a snapshot retains a session borrow until the result is dropped. Exports need exclusive access to font caches and share a validated layout. They do not hold references into Python, JavaScript or a deleted source buffer. Recompile after changing document content, template, fonts, CSS or assets. The SDK does not cache results across unrelated wire requests.

Static SDK requests run under the existing untrusted host settings. No caller-supplied JSON property enables the filesystem, external providers, network or scripting. Asset references are virtual. Use the native host adapter for authorized project files. On servers isolate the process and set time, concurrency and memory limits appropriate to the service. Malformed inputs are rejected before output. The compiler does not isolate arbitrary third-party native code from the OS.

The session enforces 2 MiB of static text, 64 files, 1–200 slides, 100,000 layout nodes, 10–5000 pt edges and bounded assets. The object adapter checks authored nesting and slide counts before layout, then the shared template expansion limits apply. Request JSON is capped at six times the source allowance, including escapes and encoded binary assets. See [session.rs](../../crates/presentlib-sdk/src/session.rs) for the actual budgets.

Canonical part and geometry comparisons rely on the same authored intent, policy, virtual assets, engine, template and font configuration. ZIP timestamps and host file order are outside the API guarantee. Direct authoring bypasses HTML tokenization and script expansion. Existing source mode remains the interface for provider diagrams, media, equations, 3D, advanced charts and extensions beyond the typed subset. Reverse compilation remains in the existing native CLI. Its output is a best-effort reconstruction.


## Rust API and transport reference

Run cargo doc --locked -p presentlib-sdk --features native --no-deps for the crate, concrete signatures and the [two examples](../../crates/presentlib-sdk/examples/). Version 1 guarantees the request envelope and document fields listed above. The mutable session internals, legacy UI response, scripts and implementation structs are separate compatibility surfaces.

| Need | Rust operation and lifetime |
|---|---|
| Decide platform support | version(), capabilities() and build_info(). Input version mismatches are validation errors. |
| Author intent | Presentation::new, add_slide, move_slide, slide_mut, Element::new, attr, text, add. Table and chart helpers build authoring objects. snapshot validates an owned, independent input. |
| Compile typed or static intent | compile_document or compile_source against a CompileContext and CompileSettings. session::Request is also exported as SourceProject. |
| Multiple exports | Retain the same CompiledPresentation and ask for inspection, svgs and pptx_bytes. One layout serves all three. Absolute layout offsets refer to the slide. An authored group need not become a separate native shape. |
| Validate only | Request outputs ["lint"] or examine diagnostics on a successful compiled handle. No file or encoded export is created. |
| Native files | The opt-in native feature exposes NativePresentation::compile_file with an explicit FileProject, policy and strict setting. Command line and legacy Python adapters share file and styles loading. |
| Best-effort analysis | Existing native decompile and verify commands own the reconstruction report. There is no edit-in-place command in the wire transport. |

The capability list for the static compiler is pptx, svg, layout, lint, virtual-assets, static-source and document. Request an unknown feature in require to obtain an unsupported-capability result. Outputs are encoded as pptx, svg, layout or lint. An unrecognized output or field fails deserialization. Unknown source capabilities use the existing static parser diagnostics. Both warning severity and engine-level advisories remain distinct, including font substitution. No lint-only request has permission to write a file.

A layout or geometry request can borrow a session across several Rust exports. Compiled objects own the authored asset snapshot used by renderers. Only Rust retains worker-local mutable state. Cross-language wrappers convert values to JSON and hold owned return buffers. Focus versioning changes on authored intent and the wire output. Never deserialize Rust internals from an SDK host.

### Typed slide and element details

- IDs are case-sensitive ASCII alphanumeric, underscore or hyphen. Source maps for lowering use the synthetic deck.json identity, with blank positions when unavailable.
- Use font-weight and color on span children, or color and font-family on a container. Keep chart categories distinct from a series name and its comma-separated values. A chart series must have one finite value for each category. Table rows must have equal numbers of cells.
- Use position=absolute and left, top, width and height to opt out of normal flow. Lengths use engine points, px, percentages and supported CSS-style units. Direct numeric constructors in Python use points. Style declarations are strings. Attribute values must be static. Invalid or non-finite numbers, chart length mismatches and unsupported attributes are rejected.
- The deck stylesheet enters a static style node. Token evaluation, media conditions and theme references continue through the existing CSS cascade. A named layout requires template bytes. Native footer and automatic binding metadata are set before template lowering. The same virtual template input is tested in both source and structured cases.
- Stable names may be used to find explicitly authored slides and editable elements. Repeated generic template paragraphs can have the same fallback display name. OOXML cNvPr IDs and timing spid references are verified separately on every slide.

See [bindings and policy](hosts.md), [upgrade guidance](migration.md) and [the conformance matrix](phase-2-1-evidence.md).

The earlier source bindings and hosted file projects retain their existing input policies. For diagnostic examples see [the security controls](../../examples/sdk/corpus.py).

## Validation order, assets and policy

The direct form validates the duplicate-ID set for the whole tree before compilation. IDs support ASCII alphanumeric characters and underscore or hyphen; v1 has no cross-deck handle namespace. Use canonical project paths in src and template. A virtual image without bytes rejects the authored request. A layout name requires a template. A nonfinite dimension, unit outside the validated subset, impossible chart or unsupported animation token fails validation. The authored field allow-list, numeric checks and CSS lowering are centralized in [one adapter](../../crates/presentlib-sdk/src/lib.rs). Inspection uses the identifiers presented by the native layout, including generated layout nodes. Template-owned objects may not have authored IDs.

The request boundary accepts canonical path keys and base64 bytes. Add the approved font explicitly to a reusable Rust session or to the legacy browser asset registry for font registration. Base64 asset transfer alone does not register system fonts. Static requests use the compiler's bundled catalog. CLI and local Python profiles can discover platform fonts, which can change measurement. Review missing-font notices before making strict delivery a gate. Untrusted assets, content, fonts, previews and expanded markup retain the engine limits. Submitted HTML does not opt a native process into an external extension policy.

The contract enforces version and requested capabilities before binding assets. project mode validates the entry and source map. document mode validates authored intent and converts it into checked, expanded parser nodes with literal text. Any export error discards the result including exports produced earlier during the same request. In-memory SDK operations open no output filename. Use an exclusive temporary file adjacent to the destination and the host's atomic replacement primitive if your application needs a file writer. Avoid partially written streams.

For diagnostics, error severity indicates failure. Warning severity can be elevated by strict mode. Advisory font notices preserve the intended family in the package. Lint-only success reports include ok, slideCount and diagnostics. Template diagnostics and policy failures retain the current engine's distinctions. Unsupported capabilities are checked independently from layout strictness. Parsing, measurement, strict validation, inspection and export all use Rust.

## Request identity

The SDK engine version is independent of the protocol. Rust exposes build_info, Python sdk_info, the Node capabilities function, and the WASM compiler sdkInfo. Current fields are engine, schemaVersion, capabilities, security, scripts, filesystem and fonts. This metadata covers static requests. Host-specific APIs and release build provenance have separate capability records.
