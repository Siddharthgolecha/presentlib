# Author an editable deck

The first example in each language creates slides using the same Rust compiler. Run the examples in a scratch directory because they write fixed demonstration filenames.

| Host | Entry | Result |
|---|---|---|
| Python | [Context-manager quickstart](../python/quickstart.py) | Two slides with notes, a chart, a table, native text and SVG files |
| Rust | [results.rs](../../crates/presentlib-sdk/examples/results.rs) | An editable deck using relative layout |
| Node | [author.cjs](author.cjs) | An asynchronous native export with inspection |
| TypeScript | [author.ts](author.ts) | Editable bytes from the installed local package |
| Browser | [worker.ts](worker.ts) | Structured compilation in the existing worker |

## Python

Start with the [Python examples](../python/README.md) for the `presentlib`
SDK, which is new in 0.12. The instructions below exercise the low-level
`presentlib_rs` binding from the same wheel.

Build the wheel and install into a fresh environment. Run from the repository root in PowerShell. Replace python with a CPython 3.10+ executable available on your host.

```powershell
python -m pip wheel --no-deps -w target/sdk-wheels crates/presentlib-py
python -m venv target/sdk-clean-env
target/sdk-clean-env/Scripts/python.exe -m pip install --no-index --find-links target/sdk-wheels presentlib-rs
Copy-Item examples/sdk/author.py target/sdk-clean-env/
Push-Location target/sdk-clean-env
Scripts/python.exe -I author.py
Pop-Location
```

On Linux or macOS use bin/python inside the environment. On macOS 27.2.1, the default 27.2 SDK produced a wheel that `dyld` rejected with `mis-aligned LINKEDIT string pool`. With the macOS 26.5 SDK installed alongside it, build the wheel with `SDKROOT="$(xcrun --sdk macosx26.5 --show-sdk-path)" python3 -m pip wheel --no-cache-dir --no-deps -w target/sdk-wheels crates/presentlib-py`, then install and run the smoke test in a clean environment.

```python
from pathlib import Path
from presentlib_rs import Presentation

report = Presentation("Quarterly review")
slide = report.add_slide("intro", fade=True)
slide.add_title("headline", "Quarterly review")
row = slide.row("metrics", gap=12)
row.add_text("revenue", "Revenue rose 12%", bold=True)
row.add_text("margin", "Operating margin rose two points")
Path("quarterly.pptx").write_bytes(report.pptx_bytes())
```

Slide handles continue to identify their original slide after move_slide. Each export takes a snapshot. The module ships Python type hints and supports the original dictionary argument to add_slide. For assets pass a map such as assets={"assets/logo.png": Path("logo.png").read_bytes()} to pptx_bytes. The actual filesystem read here belongs to the caller.

## Rust

Run cargo run --locked -p presentlib-sdk --example results. See [the schema](../../docs/sdk/public-contract.md) for the versioned entry point. The conformance example reads one JSON request per input line and writes a separate result per line.

## Native Node

Build the native Rust crate and copy the platform file before packing the staging directory. The following commands apply to Windows x64. On Linux copy `target/debug/libpresentlib_node.so`; on macOS copy `target/debug/libpresentlib_node.dylib` to the same `.node` destination. Use a Node executable built for the same architecture as the addon.

```powershell
cargo build --locked -p presentlib-node
Copy-Item target/debug/presentlib_node.dll crates/presentlib-node/presentlib_node.node
New-Item -Force -ItemType Directory target/sdk-js
npm pack ./crates/presentlib-node --pack-destination target/sdk-js --ignore-scripts
Copy-Item examples/sdk/author.cjs target/sdk-js/
Push-Location target/sdk-js
npm install --offline --no-audit --no-fund --ignore-scripts (Get-Item *.tgz).FullName
node author.cjs
Pop-Location
```

The addon requires no CLI, WASM, DOM or network access. Use compile() to schedule work on Node's native worker pool. The synchronous pptxBytes() convenience method blocks the calling thread until it returns.

## Verification

[corpus.py](corpus.py) writes the accepted and rejected SDK requests. [hosts.cjs](hosts.cjs) exercises the installed package and the local worker. [parity.py](parity.py) compares these outputs with the installed Python extension and Rust example. See the [staging workflow](../../.github/workflows/sdk.yml) for paths and commands. Run [powerpoint.ps1](powerpoint.ps1) against the resulting rust directory for the optional PowerPoint check on Windows.

## Host details

See the [Rust](../../docs/sdk/rust.md), [Python](../../docs/sdk/python.md), [TypeScript](../../docs/sdk/typescript.md), [browser](../../docs/sdk/browser.md) and [migration](../../docs/sdk/migration.md) guides. The [local evidence](../../docs/sdk/phase-2-1-evidence.md) explains the acceptance controls and lists the reproduction commands.

The declaration generator runs from source without an installed TypeScript compiler. Run node examples/sdk/generate-types.cjs --check before packaging. To verify authored rendering with Microsoft Office, follow [the RGB and editing controls](../../docs/sdk/phase-2-1-evidence.md#reproducing-the-gate).

For an installed Rust/Python/Node check without a browser, set `SDK_NATIVE_ONLY=1` when running `hosts.cjs`, then pass `--native-only` to `parity.py`. Omit both for the four-host gate.
