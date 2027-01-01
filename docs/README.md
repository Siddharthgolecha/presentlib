# presentlib documentation

**Presentations as code.** Compile slide-oriented HTML, supported CSS and optional build-time JavaScript into native, editable PowerPoint presentations and SVG previews. The Rust compiler does not require a headless browser. It is an experimental, early-development project; APIs, syntax and output may change or break. Pin tested versions and review generated slides.

[Project vision](https://github.com/Siddharthgolecha/presentlib/blob/main/VISION.md) · [Cookbook](guide/10-cookbook.md)

Start with the [technical guide](guide/index.md) for complete decks and integrations, or choose a reference page below. To try presentlib without installing anything, use the experimental [online playground](playground.md).

## Which page do I read?

### I am an LLM generating a deck
1. Read [`llms.txt`](llms.txt). It is a compact cheat sheet with a verified example.
2. Look up details in the [HTML](html-reference.md) and [CSS](css-reference.md) references when a value is unclear.
3. Validate with `presentlib lint deck.html --strict` and fix every warning.

### I am writing a deck by hand
1. [`api-reference.md`](api-reference.md): install, `init`, `dev`, `build`.
2. [`html-reference.md`](html-reference.md): elements, attributes, charts, tables, SmartArt.
3. [`css-reference.md`](css-reference.md): what CSS is supported and how it maps to PowerPoint.
4. [`js-templates.md`](js-templates.md): load CSV or JSON, loop, and build components. Runs in the CLI, Python and the Playground, but not in the direct WebAssembly exports.

### I am generating decks from code
1. [`sdk/python.md`](sdk/python.md): author decks in Python with `presentlib.Deck`, new in 0.12. [`sdk/python-data.md`](sdk/python-data.md) covers charts and tables from records and DataFrames.
2. [`sdk/hosts.md`](sdk/hosts.md): what the Rust, Python, Node.js and browser SDK hosts support, with links to each guide.
3. [`guide/08-integration.md`](guide/08-integration.md): compile deck files from Python, Rust or WebAssembly.

### I am changing the compiler
1. [`rust-architecture.md`](rust-architecture.md): the crates and how they ship.
2. [`extending.md`](extending.md): add an HTML tag, attribute or CSS property, with SmartArt as a worked example, plus tests and a checklist.
3. [`api-reference.md`](api-reference.md): CLI, Python and WASM signatures.

## Pages

| Page | Contents |
|---|---|
| [Technical guide](guide/index.md) | Runnable examples from a first deck to reporting, training, and programmatic integration |
| [HTML reference](html-reference.md) | Document structure, elements, attributes, tables, charts, SmartArt, common mistakes |
| [Slide transitions](transitions.md) | Native PowerPoint effects, timing, and browser playback |
| [Object animations](animations.md) | CSS presets, JavaScript sequences, and editable PowerPoint timing |
| [CSS reference](css-reference.md) | Selectors, cascade, units, colours and theme tokens, properties, SmartArt properties, compatibility and editability |
| [JavaScript and templates](js-templates.md) | Scripts, `loadCSV`/`loadJSON`, `{{ }}`, `p-for`, `p-if`, components, sandbox limits, errors |
| [API reference](api-reference.md) | CLI commands and flags, Python `presentlib_rs`, WASM exports, diagnostics |
| [Python SDK](sdk/python.md) | Author decks in Python with `presentlib.Deck`: layout, themes, components, charts, tables, motion, previews |
| [SDK hosts](sdk/hosts.md) | The SDK preview in Rust, Python, Node.js and the browser worker, and the [version 1 request contract](sdk/public-contract.md) |
| [Extending presentlib](extending.md) | Pipeline map, steps to add tags and properties, diagnostics, tests, checklist |
| [Playground](playground.md) | The experimental in-browser editor: features, supported subset, preview versus PowerPoint, privacy, limits, deployment |
| [Playground architecture](playground-architecture.md) | Layers, WebAssembly SDK, compiler sessions, workers, security, performance targets, roadmap |
| [Rust architecture](rust-architecture.md) | Crate list and distribution targets |
| [Rust API reference](rust-api.md) | Links to the generated `cargo doc` reference for every crate (published site only) |
| [LLM reference](llms.txt) | Condensed prompt for LLMs |

## Conventions

- Examples in these pages were run through `presentlib lint` and `build`. Examples live in [`../examples/`](../examples).
- Anything the compiler ignores without a warning is called out in the HTML reference's "Common mistakes" and the CSS reference's "Compatibility and editability" sections. Add `--fail-on-unsupported` to `lint` or `build` to make unsupported HTML and CSS fail. Run `presentlib lint --strict` and `presentlib inspect` to confirm what was parsed.
- Where code and docs disagree, the Rust source in [`../crates/`](../crates) is correct. Please fix the docs.
