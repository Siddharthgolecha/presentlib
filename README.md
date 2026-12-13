<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="assets/branding/wordmark-dark.svg">
    <img src="assets/branding/wordmark-light.svg" alt="presentlib" width="360">
  </picture>
</p>
<h1 align="center">Presentations as code.</h1>
<p align="center">Open-source infrastructure for programmable presentations.</p>
<p align="center"><b>Create. Compose. Compile.</b></p>
<p align="center">
  <a href="https://siddharthgolecha.github.io/presentlib/">Documentation</a> ·
  <a href="#quickstart">Quickstart</a> ·
  <a href="examples/showcase/README.md">Showcase</a> ·
  <a href="docs/rust-architecture.md">Architecture</a> ·
  <a href="VISION.md">Vision</a> ·
  <a href="CONTRIBUTING.md">Contributing</a>
</p>

> **Early development:** presentlib is a very young project, less than a week old at the time of this rebranding (December 2026). It is experimental and not yet stable. APIs, syntax, behavior and generated output may change or break between releases. Pin a tested revision for important workflows, review generated slides, and report issues.

presentlib is an open-source presentation compiler and toolkit that brings the principles of software engineering to presentations.

Write presentations using HTML, supported CSS and optional build-time JavaScript. Compose reusable components, connect data, validate layouts and compile your work into native, editable PowerPoint presentations. Built in Rust, presentlib provides a CLI, Python bindings, a WebAssembly build and modular compiler infrastructure.

**Presentations should be as programmable, composable and maintainable as software.**

## Why I created presentlib

I was frustrated with AI-generated presentations. The slides rarely looked the way I wanted, so I kept creating them manually, which took a lot of time.

At the same time, AI was becoming remarkably capable at building frontend interfaces. Why couldn't we use those same capabilities to design presentations with comparable care and flexibility?

Inspired in part by OpenUI and A2UI, I began exploring how presentations could be expressed and composed programmatically. That experiment became presentlib: a way to bring the flexibility of frontend development to slides, while retaining native PowerPoint editability.

The broader ambition is to make presentations a programmable medium, and to enable an ecosystem of tools that can build on that foundation.

— Siddharth Golecha, creator of presentlib

## Why presentations as code?

Presentations should be first-class software artifacts:

- **Versionable:** manage presentation source alongside code, data and research.
- **Composable:** reuse slide components, layouts, themes and visualizations.
- **Programmable:** generate presentations from data, scripts, applications and AI agents.
- **Testable:** detect supported layout issues before delivery.
- **Automatable:** integrate builds into software workflows and CI/CD.
- **Editable:** produce native PowerPoint objects where supported rather than flatten entire slides.
- **Extensible:** build new presentation tools on shared infrastructure.

presentlib is not intended to replace visual presentation editors. It is intended to provide infrastructure upon which better presentation tools can be built.

## What can you do today?

- Author slides with HTML, supported CSS, Flexbox and Grid.
- Generate native charts, tables, shapes, equations and SmartArt.
- Use build-time JavaScript, CSV/JSON data, reusable components and templates (CLI and Python).
- Preview with live reload, inspect layout geometry and lint in strict mode.
- Compile editable PPTX and export SVG, PNG or PDF through the CLI.
- Decompile existing PPTX into source-like HTML, CSS and assets; fidelity varies.
- Integrate with Rust, Python and WebAssembly (WASM supports a subset without the script engine).

## See what you can build

These fictional case studies are actual generated decks, not promotional mockups. Preview images were rendered from PowerPoint files using LibreOffice; appearance can vary with fonts and PowerPoint.

| Harbor Market — operating review | Clinic Access — service design |
| --- | --- |
| [![Harbor trend](examples/showcase/harbor/images/slide-03.png)](examples/showcase/harbor/deck.pptx) | [![Clinic journey](examples/showcase/clinic/images/slide-03.png)](examples/showcase/clinic/deck.pptx) |
| [Source](examples/showcase/harbor/deck.html) · [PPTX](examples/showcase/harbor/deck.pptx) · [CSV](examples/showcase/harbor/metrics.csv) | [Source](examples/showcase/clinic/deck.html) · [PPTX](examples/showcase/clinic/deck.pptx) |

[Explore the complete showcase](examples/showcase/README.md).

## Quickstart

```bash
# Build the CLI (binary: target/release/presentlib)
cargo build --release -p presentlib-cli
export PATH="$PWD/target/release:$PATH"

# Scaffold a starter deck, then preview it with live reload
presentlib init my-deck
presentlib dev my-deck/deck.html

# Check for overflow and out-of-bounds elements, then compile
presentlib lint my-deck/deck.html --strict
presentlib build my-deck/deck.html -o deck.pptx --strict
```

A minimal deck:

```html
<!doctype html>
<deck title="Hello" theme="default" size="16:9">
  <style> slide { padding: 32pt; gap: 16pt; } </style>
  <slide name="Intro">
    <h1>Hello, presentlib</h1>
    <p>Edit this file and the preview updates.</p>
  </slide>
</deck>
```

Other commands: `inspect` (dump the parsed deck as JSON), `verify` (render a PDF through LibreOffice), and `decompile` (turn an existing `.pptx` back into HTML and CSS). See the [API reference](docs/api-reference.md).


## A developer workflow for presentations

Author → Preview → Validate → Compile → Present → Iterate

| Command | Purpose |
| --- | --- |
| `init` | Scaffold a project |
| `dev` | Live preview |
| `lint` | Check supported layout issues |
| `inspect` | Inspect parsed or laid-out deck JSON |
| `build` | Compile presentation |
| `verify` | Build and render through LibreOffice |
| `decompile` | Recover source-like artifacts |

## Built as infrastructure

![Compiler architecture](assets/branding/architecture.svg)

The typed intermediate representation, parsing, styling, layout, native emitters and rendering backends live in a modular Rust workspace. Developers can build on shared infrastructure instead of independently implementing presentation generation.

[Architecture](docs/rust-architecture.md) · [Extending presentlib](docs/extending.md)

## An ecosystem for presentations

![Ecosystem vision](assets/branding/ecosystem.svg)

We envision reusable components and design systems, visual editors, automated reporting, AI agents, language servers, slide-level review and collaboration tools, and additional rendering backends. These are potential directions, not shipped features or delivery commitments.

Read [the vision](VISION.md) for the longer-term ambition.

## Documentation

The documentation is published at <https://siddharthgolecha.github.io/presentlib/>, with a version selector and the generated [Rust API reference](https://siddharthgolecha.github.io/presentlib/dev/rust-api.html). You can also read the pages in the repository, starting at the [documentation index](docs/index.md).

| Page | Read it for |
|---|---|
| [HTML reference](docs/html-reference.md) | Every element and attribute, charts, tables, SmartArt |
| [Diagram providers](docs/diagram-providers.md) | Draw.io, Mermaid, and custom rendering providers |
| [CSS reference](docs/css-reference.md) | Supported selectors, properties, units, theme tokens |
| [JS and templates](docs/js-templates.md) | `<script>`, `loadCSV`, `{{ }}`, `p-for`, `p-if`, components |
| [API reference](docs/api-reference.md) | CLI flags, Python module, WebAssembly exports |
| [Extending presentlib](docs/extending.md) | Adding a tag, attribute or CSS property |
| [Architecture](docs/rust-architecture.md) | Crates and distribution |
| [LLM cheat sheet](docs/llms.txt) | Compact prompt for generating decks |
| [Changelog](CHANGELOG.md) | Release notes for every version |

Follow the [technical guide](docs/guide/index.md) for complete examples from a first deck through reporting and programmatic integration. See the [real-world showcase](examples/showcase/README.md) for complete editable decks and images of every slide. Examples are also in [`examples/`](examples): the [guide examples](examples/guide), [`hello.html`](examples/hello.html), [`data_driven.html`](examples/data_driven.html), [`charts_gallery.html`](examples/charts_gallery.html), [`smartart_gallery.html`](examples/smartart_gallery.html) and [`multifile/`](examples/multifile/deck.html).


## Project principles

- **Open by design.** Accessible, inspectable and extensible infrastructure.
- **Source-first.** Presentation source is a maintainable artifact.
- **Native where possible.** Preserve editability where supported.
- **Correctness matters.** Validate output and document limitations.
- **Infrastructure over individual applications.** Enable an ecosystem without prescribing one editor.

## Contributing

Contributions across compilers, rendering, typography, design, developer tooling and AI-assisted workflows are welcome. Start with [CONTRIBUTING.md](CONTRIBUTING.md) and the [architecture guide](docs/rust-architecture.md). See [branding guidelines](BRANDING.md) for visual assets.

## Development

```bash
cargo test --workspace
cargo check -p presentlib-wasm
```

## License

[Apache License 2.0](LICENSE)

