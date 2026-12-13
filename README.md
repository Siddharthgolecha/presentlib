# presentlib

**presentlib** compiles slide-oriented **HTML + CSS** (with optional build-time JavaScript) into **native, editable `.pptx` files** and exact-layout SVG previews. Layout uses real Flexbox/Grid and glyph metrics, and charts, tables, shapes, math and SmartArt are emitted as native PowerPoint objects. It is a Rust workspace with a CLI, Python bindings and a WebAssembly build.

## Quickstart

```bash
# Build the CLI (binary: target/release/presentlib)
cargo build --release -p presentlib-cli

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

## Development

```bash
cargo test --workspace
cargo check -p presentlib-wasm
```

## License

[Apache License 2.0](LICENSE)
