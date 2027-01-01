<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="assets/branding/wordmark-dark.svg">
    <img src="assets/branding/wordmark-light.svg" alt="presentlib" width="360">
  </picture>
</p>
<h1 align="center">Presentations as code.</h1>
<p align="center">Compile HTML, CSS and optional build-time JavaScript into native, editable PowerPoint presentations.</p>
<p align="center"><b>Built in Rust. No headless browser required.</b></p>
<p align="center">
  <a href="https://siddharthgolecha.github.io/presentlib/">Website</a> ·
  <a href="https://siddharthgolecha.github.io/presentlib/playground/">Try it online</a> (experimental) ·
  <a href="https://siddharthgolecha.github.io/presentlib/dev/">Documentation</a> ·
  <a href="#quickstart">Quickstart</a> ·
  <a href="docs/guide/10-cookbook.md">Cookbook</a> ·
  <a href="docs/rust-architecture.md">Architecture</a> ·
  <a href="VISION.md">Vision</a> ·
  <a href="CONTRIBUTING.md">Contributing</a>
</p>

presentlib is an open-source presentation compiler and toolkit for building presentations as software. It implements slide-oriented HTML and supported CSS with Flexbox and Grid, produces native PowerPoint objects where supported, and provides a modular Rust core, CLI, a Python SDK and bindings, and a limited WebAssembly build.

## See what you can build

Both decks are in the cookbook and build from their source with one command. Their figures come from public sources, the quantum one's computed as the deck builds, and the previews are presentlib's own renderings of the generated slides.

| Escape Velocity: a 20-minute film of spaceflight | Grover search, simulated as the deck builds |
| --- | --- |
| [![The Saturn V scene of Escape Velocity: the rocket beside the Statue of Liberty with seven numbered parts, an F-1 engine photograph and four stats](docs/images/guide/10-cookbook/escape-velocity.png)](docs/guide/10-cookbook.md#scenario-2-self-running-cinematic-film) | [![Thirteen lines of deck markup that build, simulate and chart a two-iteration Grover circuit, beside the circuit and a native column chart with 94.5% on 110](docs/images/guide/10-cookbook/quantum-tutorial-showpiece.png)](docs/guide/10-cookbook.md#scenario-3-quantum-algorithm-walkthrough-simulated-as-the-deck-builds) |
| 33 narrated scenes that advance on their own, timed by their narration. [Source](examples/guide/10-cookbook/escape-velocity/deck.html) · [PPTX](examples/guide/10-cookbook/escape-velocity/deck.pptx) | The deck script simulates the circuit and binds the probabilities to a native chart. [Source](examples/guide/10-cookbook/quantum-tutorial/deck.html) |

[See all ten decks in the cookbook](docs/guide/10-cookbook.md).

> **Experimental (pre-1.0, started December 2026):** presentlib is in active development and not yet stable. APIs, supported syntax, behavior and generated output may change or break between releases. Pin a tested revision, review generated slides and report issues.

## Quickstart

### Install the CLI

Visit the [download page](https://siddharthgolecha.github.io/presentlib/download/) for platform-specific downloads and installation instructions.

On macOS (Apple Silicon or Intel), install presentlib with Homebrew.

```bash
brew install siddharthgolecha/presentlib/presentlib
```

Each [release](https://github.com/Siddharthgolecha/presentlib/releases) also has installers and a `SHA256SUMS` file:

| Platform | File |
|---|---|
| Windows x64 | `presentlib-x86_64-pc-windows-gnu-setup.exe`, which installs for the current user and adds presentlib to the user `PATH` |
| macOS, Apple Silicon | `presentlib-aarch64-apple-darwin.pkg`, which installs `/usr/local/bin/presentlib` |
| macOS, Intel | `presentlib-x86_64-apple-darwin.pkg`, which installs `/usr/local/bin/presentlib` |
| Linux x86-64 | `presentlib-x86_64-linux-gnu.deb` or `presentlib-x86_64-linux-gnu.rpm` |
| Linux ARM64 | `presentlib-aarch64-linux-gnu.deb` or `presentlib-aarch64-linux-gnu.rpm` |

The installers are not yet signed, so Windows and macOS may warn before opening them. The Linux binaries need glibc 2.39 or newer.

To use the Windows x64 ZIP instead, download `presentlib-x86_64-pc-windows-gnu.zip` and `SHA256SUMS` from the same release. In PowerShell, from the download directory:

```powershell
$zip = 'presentlib-x86_64-pc-windows-gnu.zip'
$expected = (Select-String -Path SHA256SUMS -SimpleMatch $zip).Line -split '\s+'
if ($expected.Count -ne 2 -or $expected[1] -cne $zip -or (Get-FileHash $zip -Algorithm SHA256).Hash -ne $expected[0]) { throw 'Checksum mismatch' }
Expand-Archive $zip -DestinationPath .\presentlib-cli
.\presentlib-cli\presentlib.exe --version
```

You can also [build the CLI from source](docs/api-reference.md#command-line) and add `target/release` to your `PATH`.

### Agent skill

If you use an AI coding agent to make slides, install the [`presentlib-deck` skill](plugins/presentlib/skills/presentlib-deck/SKILL.md) alongside the CLI. It guides your agent through the brief, the story and the slide plan, the design of each slide, and checking the rendered slides before delivery. For syntax, commands and limits, it sends the agent to the documentation for the installed presentlib version.

| Agent | Install |
|---|---|
| Claude Code 2.1.275 or later | `/plugin install presentlib --marketplace Siddharthgolecha/presentlib` |
| Earlier Claude Code | `/plugin marketplace add Siddharthgolecha/presentlib`, then `/plugin install presentlib@presentlib` |
| Agents supported by the `skills` CLI | `npx skills add Siddharthgolecha/presentlib` |
| GitHub CLI | `gh skill install Siddharthgolecha/presentlib plugins/presentlib/skills/presentlib-deck` |

For installers that offer a download method, choose Git. For example, use `--method git` with the Codex skill installer. GitHub's source archives omit the skill files.

### Build your first deck

```bash
# Scaffold a starter deck, then preview it with live reload
presentlib init my-deck
presentlib dev my-deck/deck.html
# Stop the preview server (Ctrl+C) before continuing, or use another terminal.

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

Author → Preview → Validate → Compile → Present → Iterate

See the [CLI reference](docs/api-reference.md#command-line) for command options.

| Command | Purpose |
| --- | --- |
| `init` | Scaffold a project |
| `dev` | Live preview |
| `lint` | Check supported layout issues |
| `inspect` | Inspect parsed or laid-out deck JSON |
| `build` | Compile presentation |
| `verify` | Build and render through LibreOffice |
| `decompile` | Recover source-like artifacts |

## What can you do today?

- Compose reusable slide components and themes using supported HTML/CSS, Flexbox and Grid.
- Connect CSV and JSON data and use build-time JavaScript (CLI, Python and the Playground).
- Generate editable PowerPoint charts, tables, shapes, equations and SmartArt where supported.
- Author editable slide transitions and object animations, then rehearse in Studio Presenter or Playground fullscreen. [Try the shuttle rehearsal](docs/guide/06-structure-and-presentation.md#rehearse-animations-and-transitions).
- Preview with live reload, inspect layout geometry and lint in strict mode.
- Compile PPTX and export SVG, PNG and PDF directly through the CLI; optional independent verification uses LibreOffice.
- Decompile PPTX into source-like HTML, CSS and assets; fidelity varies.
- Integrate via Rust crates, Python bindings and WebAssembly. The direct WebAssembly exports compile static decks; the Playground SDK adds an isolated script worker (see [WASM limitations](docs/api-reference.md#webassembly)).
- Author a deck directly in [Python](docs/sdk/python.md), [Rust](docs/sdk/rust.md), [TypeScript](docs/sdk/typescript.md) or the [browser worker](docs/sdk/browser.md) with the SDK preview, new in 0.12. The [Python quickstart](examples/python/quickstart.py) creates an editable sales brief with a native chart, a table, and SVG previews. See the [SDK host overview](docs/sdk/hosts.md), the [SDK installation guide](examples/sdk/README.md) and the [version 1 request contract](docs/sdk/public-contract.md).

## Why I created presentlib

I was frustrated with AI-generated presentations. Despite the progress in generative AI, I often found myself making slides manually because generated presentations lacked the quality and flexibility I wanted. That took a lot of time.

Yet these same AI models were becoming remarkably capable of building sophisticated frontend interfaces. Why couldn't we bring those capabilities to presentations?

Projects like [OpenUI](https://github.com/thesysdev/openui) and [A2UI](https://github.com/a2ui-project/a2ui) inspired me to explore a related idea: separating declarative composition from rendering. Rather than asking AI to manipulate PowerPoint objects directly or generate pictures of slides, why not let it express presentations in a language it already understands well — HTML and CSS — and build a compiler that translates supported constructs into native, editable presentation elements?

That experiment became presentlib. The ambition goes beyond AI-generated slides: to make presentations first-class programmable artifacts and enable an open ecosystem of tools for creating, composing, validating and managing them.

— Siddharth Golecha, creator of presentlib

## Built as infrastructure

![Compiler architecture](assets/branding/architecture.svg)

Without relying on a headless browser for core compilation, the typed intermediate representation, parsing, styling, layout, native emitters and rendering backends live in a modular Rust workspace. Developers can build on shared infrastructure instead of independently implementing presentation generation. The source can live in Git alongside code and data, be validated in CI, and be rebuilt when inputs change. presentlib is not intended to replace visual editors; it provides a foundation on which better presentation tools can be built.

[Architecture](docs/rust-architecture.md) · [Extending presentlib](docs/extending.md)

## An ecosystem for presentations

![Ecosystem vision](assets/branding/ecosystem.svg)

presentlib's vision includes reusable components and design systems, visual editors, automated reporting, AI agents, language servers, slide-level review and collaboration tools, and additional rendering backends. These are potential directions, not shipped features or delivery commitments.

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
| [Python SDK](docs/sdk/python.md) | Author decks in Python with `presentlib.Deck`; see also the [SDK host overview](docs/sdk/hosts.md) |
| [Extending presentlib](docs/extending.md) | Adding a tag, attribute or CSS property |
| [Architecture](docs/rust-architecture.md) | Crates and distribution |
| [LLM cheat sheet](docs/llms.txt) | Compact prompt for generating decks |
| [Changelog](CHANGELOG.md) | Release notes for every version |

Follow the [technical guide](docs/guide/index.md) for complete runnable examples and programmatic integrations.

## Contributing

Contributions across compilers, rendering, typography, design, developer tooling and AI-assisted workflows are welcome. Start with [CONTRIBUTING.md](CONTRIBUTING.md) and the [architecture guide](docs/rust-architecture.md). See [branding guidelines](BRANDING.md) for visual assets.

## Development

```bash
cargo test --workspace
cargo check -p presentlib-wasm
```

## License

[Apache License 2.0](LICENSE)

