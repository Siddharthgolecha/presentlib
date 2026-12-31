# Phase 2.1 local evidence

Base and local origin/main were 7ce4e2eaf8fcf8e3b4f4086c9159893fc6a870cc1e27bbfb0b7c576416d12809. Work is on feat/phase-2-1-unified-rust-sdk. No publication or release.

* WP0. Windows, Cargo 1.97.0. The baseline cargo test --locked --offline -p presentlib-wasm --lib passed 31 tests. The initial baseline covered that package only.
* WP1–2. cargo test --locked --offline -p presentlib-sdk -p presentlib-wasm --lib passed 4 SDK and 29 adapter tests. Two diagnostics tests moved with the session. The two-slide example checks notes, transition, text, chart and table XML plus two SVG previews. The Rust example produced a 6509-byte file in target. Generated markup goes through the static parser. Direct IR lowering, complete versioned diagnostics and legacy CLI consolidation remain open.
* WP3. cargo build --locked --offline -p presentlib-wasm --target wasm32-unknown-unknown and the Playground TypeScript project check passed. Browser execution, worker cancellation and size comparison remain unverified. Python loaded from a local debug .pyd using the repository virtual environment.
* WP4. cargo build --locked --offline -p presentlib-node -p presentlib-py succeeded. Node 26.15.1 and Python Presentation builders exported the same quarterly fixture. All 23 uncompressed package parts matched. See examples/sdk/compare.py. Node-API registration required the approved local deny lint in the Node crate. Workspace forbid remains in effect elsewhere. Clean wheel and platform package installs are pending.
* WP5. Targeted Clippy passed with --all-targets -- -D warnings for the SDK, WASM, Node and Python crates. The new workflow runs native comparisons on Linux. Hosted CI, native PowerPoint, LibreOffice, visual baselines, performance distributions and broader conformance remain unverified. No speed or visual fidelity claim is supported by the package checks.

## Further verification

The full cargo test --workspace --offline --locked --no-fail-fast run recorded 754 passes, one failed socket test and two ignored cases. The Python test process could not load its DLL. The CLI asset route passed when rerun with local socket access and the Python test passed with the Python runtime directory on PATH. These two individual reruns bring the exercised passing count to 756. After adding the virtual project helpers and adapter parity test, the SDK and WASM library suites passed 34/34 including a host-side comparison of every exported package part. This exercises the binding in a native process. Browser execution remains pending. Node exported a one-slide virtual source project with one SVG and 6367 PPTX bytes.

## Local benchmark seed

Run examples/sdk/benchmark.py with the debug Python extension on PYTHONPATH. Windows x64, engine 0.11.0, bundled fonts on the SDK path, system font discovery on the legacy path. First call and median of five subsequent calls in milliseconds, including binding conversion and session creation. The process stays alive between rows. The machine was also running development tasks.

| Slides | Legacy PPTX | SDK project PPTX | SDK object PPTX | Legacy SVG | SDK project SVG | PPTX bytes | SVG bytes |
|---|---|---|---|---|---|---|---|
| 1 | 143/99 | 12/11 | 11/11 | 184/175 | 5/5 | 7720 | 792 |
| 10 | 134/131 | 43/46 | 45/45 | 214/217 | 34/33 | 29313 | 7920 |
| 50 | 283/285 | 201/200 | 197/201 | 383/383 | 159/158 | 125589 | 39600 |

These measurements include different font and security defaults. Peak memory, isolated import time and cold-process comparisons remain open.
