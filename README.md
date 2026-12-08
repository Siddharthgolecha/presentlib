<div align="center">

# presentlib

**Make editable PowerPoint slides with code.**

Author slide decks in HTML, CSS and JavaScript, then compile them into native `.pptx` objects. Explore the result in a live SVG preview and keep iterating in PowerPoint.

[![CI](https://github.com/Siddharthgolecha/presentlib/actions/workflows/ci.yml/badge.svg)](https://github.com/Siddharthgolecha/presentlib/actions/workflows/ci.yml)
[![License: Apache 2.0](https://img.shields.io/badge/License-Apache%202.0-blue.svg)](LICENSE)
[![Rust](https://img.shields.io/badge/built%20with-Rust-orange.svg)](https://www.rust-lang.org/)
[![Contributions welcome](https://img.shields.io/badge/contributions-welcome-brightgreen.svg)](CONTRIBUTING.md)

[Get started](#get-started) · [Examples](#examples) · [Documentation](#documentation) · [Contribute](CONTRIBUTING.md)

</div>

## What you can do

- Build editable PowerPoint decks from slide-oriented HTML, CSS and optional JavaScript templates.
- Lay out slides with flexbox and grid, and check for overflow with the lint command.
- Generate native shapes, tables and charts, plus SVG previews.
- Decompile supported PowerPoint content into an editable presentlib project; fidelity varies with the source deck.
- Use the Rust CLI or explore the Python and WebAssembly bindings in the workspace.

presentlib is early-stage software. HTML/CSS support and PowerPoint round-trip fidelity are not yet complete; check the output in your target presentation application.

## Get started

Install a current stable [Rust toolchain](https://rustup.rs/) and a C/C++ toolchain with Clang and libclang (needed by QuickJS bindings). Clone the repository and build the CLI:

```bash
git clone https://github.com/Siddharthgolecha/presentlib.git
cd presentlib
cargo build --release --locked -p presentlib-cli
```

Build the included example and launch the preview studio:

```bash
./target/release/presentlib build examples/hello.html -o hello.pptx
./target/release/presentlib dev examples/hello.html
```

The preview address appears in the terminal. For more commands:

```bash
./target/release/presentlib --help
./target/release/presentlib lint examples/hello.html
./target/release/presentlib decompile slides.pptx -o slides-source
```

`presentlib verify` uses LibreOffice for rendered output; LibreOffice is optional for normal builds. Fonts and presentation applications can affect rendering.

## Examples

| Example | Explore |
| --- | --- |
| First deck | [HTML](examples/hello.html) and [CSS](examples/hello.css) |
| Native charts | [Charts gallery](examples/charts_gallery.html) |
| Data and templates | [Data-driven deck](examples/data_driven.html) and [multi-file deck](examples/multifile/) |

## Documentation

- [Rust architecture and build targets](docs/rust-architecture.md)
- [Component reference for the legacy Python/YAML interface](docs/components.md)
- [Contributing and local checks](CONTRIBUTING.md)

The repository also contains an older Python/YAML implementation in `src/presentlib`, installed from the root `pyproject.toml`. It registers a separate command also called `presentlib`; use the explicit Rust binary path above to avoid ambiguity. The PyO3 bindings in `crates/presentlib-py` are a separate package, `presentlib-rs`.

## Contributing

Issues, documentation improvements and pull requests are welcome. See [CONTRIBUTING.md](CONTRIBUTING.md), the [code of conduct](CODE_OF_CONDUCT.md), and [maintainers](MAINTAINERS.md). Please report security concerns through the process in [SECURITY.md](SECURITY.md).

## License

[Apache License 2.0](LICENSE).
