# Building the playground WebAssembly package

`scripts/build-wasm.sh` builds the compiler and separate QuickJS script engine into
`playground/src/wasm/pkg/` and writes `playground/public/build-info.json`. Both outputs are
git-ignored.

## Toolchain

| Tool | Requirement |
| --- | --- |
| Rust | Stable with both targets. Run `rustup target add wasm32-unknown-unknown wasm32-wasip1`. |
| WASI SDK | Version 24. Set `WASI_SDK` to an existing installation or let the QuickJS Rust dependency download it on first build. |
| `wasm-bindgen-cli` | exactly the version in `Cargo.lock`: `cargo install wasm-bindgen-cli --version "$(python3 scripts/wasm-bindgen-version.py)" --locked` |
| `wasm-opt` (binaryen) | optional but expected for published builds (`apt-get install binaryen`, `brew install binaryen`) |
| `python3` | used for the version check, the size accounting and `build-info.json`; the `brotli` module is optional |

The CLI and the `wasm-bindgen` crate must match exactly or the generated glue refuses to load. The
script stops with the install command when they differ.

## Build locally

```sh
scripts/build-wasm.sh
```

It can be run from any directory. Steps:

1. Export `PRESENTLIB_COMMIT` (`git rev-parse --short HEAD`) and `PRESENTLIB_DIRTY` (uncommitted changes in
   `crates/`, `playground/`, `scripts/`, `Cargo.toml`, `Cargo.lock`). `crates/presentlib-wasm/build.rs`
   embeds them, so `Compiler.buildInfo()` reports what was built.
2. `cargo build -p presentlib-wasm --target wasm32-unknown-unknown --profile wasm-release --locked`
   (plus `--features debug-hooks`, see below).
3. Build the isolated script engine with `cargo build -p presentlib-script-worker --target wasm32-wasip1 --profile wasm-release --locked` and include its WASM binary in the package.
4. `wasm-bindgen --target web --typescript --out-dir playground/src/wasm/pkg --out-name presentlib_wasm`.
5. `wasm-opt -Oz --enable-bulk-memory --enable-sign-ext --enable-nontrapping-float-to-int
   --enable-mutable-globals --enable-reference-types --enable-multivalue --strip-debug --strip-producers`.
   If `wasm-opt` is missing or fails, a warning is printed and the unoptimised module is kept
   (`optimized: false` in `build-info.json`).
6. Measure the compiler module and write `build-info.json`.

| Variable | Default | Meaning |
| --- | --- | --- |
| `PROFILE` | `wasm-release` | cargo profile (`opt-level = "z"`, LTO, `panic = "abort"`, stripped; defined in the root `Cargo.toml`) |
| `PLAYGROUND_DEBUG_HOOKS` | `1` | `1` adds `--features debug-hooks`; `0` leaves it out |
| `SKIP_OPT` | `0` | `1` skips `wasm-opt` |
| `SOURCE_DATE_EPOCH` | unset | fixes `builtAt`; everything else in the output is deterministic for the same sources and toolchain |

`playground/public/build-info.json` fields: `version`, `commit`, `dirty`, `builtAt`, `wasmBytes` (shipped
module), `wasmRawBytes` (before `wasm-opt`), `wasmGzipBytes` (gzip -9), `wasmBrotliBytes` (brotli -11, or
`null` without the Python `brotli` module), `optimized`, `features`, `profile`, `rustc`, `wasmBindgen`.

## Build in CI

`.github/workflows/playground.yml` (job `wasm`) installs the pinned `wasm-bindgen-cli` and `binaryen`,
runs `scripts/build-wasm.sh` and uploads `playground/src/wasm/pkg` and `playground/public/build-info.json`
as the `playground-wasm` artifact. The `web` job restores it into `playground/` before the tests and the
Vite build.

## The `debug-hooks` feature

`debug-hooks` adds `Compiler.debugTrap()` to the module. It deliberately traps (`unreachable`) so the
end-to-end tests can prove that the SDK recovers from a WebAssembly crash. The worker only calls it
when debug mode is on, but the export would still exist in the shipped binary, so a build that
reaches users must not contain it. The build script enables it by default for the dev and test
playground. **A published build must set `PLAYGROUND_DEBUG_HOOKS=0`.** Check `features` in
`build-info.json`: it must be `[]`.

## Size accounting

Measured by `scripts/build-wasm.sh` (it prints the same table and writes it to `build-info.json`).
Release variant (`PLAYGROUND_DEBUG_HOOKS=0`, `features: []`), commit `f845188`, `wasm-release`
profile, rustc 1.97.1, wasm-bindgen 0.2.130, wasm-opt 134, Apple M1 Pro, macOS (darwin 27.2.0 arm64).

| Stage | Bytes | Size |
| --- | ---: | ---: |
| `wasm-bindgen` output (before `wasm-opt`) | 7,136,182 | 6,969 KiB |
| After `wasm-opt -Oz` (shipped) | 6,414,996 | 6,265 KiB |
| gzip -9 | 3,013,639 | 2,943 KiB |
| brotli -11 | 2,174,103 | 2,123 KiB |

| Contribution | Size |
| --- | ---: |
| Bundled fonts (20 faces of Liberation Sans/Serif/Mono, Carlito, Caladea), raw TTF in the module | 2,912,224 B (2,844 KiB) |
| Everything else (parse, style, layout, PPTX, SVG, charts), by subtraction | about 3,503,000 B (3,421 KiB) |

The fonts are roughly 45 % of the raw module. They compress less than code, so their share of the
download is similar. Candidate reductions that were **not** done: subsetting the fonts (would break
user text outside the subset), compressing the font blobs inside the module, and splitting the
fonts into a lazily fetched second asset. Each trades correctness or complexity for bytes; revisit
if the cold-load time becomes a problem. GitHub Pages serves the `.wasm` compressed (gzip), so the
practical download is about 2.9 MiB.

The measured compile and initialisation times are in `playground/bench/results.json` (generate
with `node bench/bench.mjs --json bench/results.json`) and summarised in
[Performance targets](playground-architecture.md#performance-measured).

## Run the WebAssembly tests

```sh
scripts/build-wasm.sh
cd playground
npx vitest run tests/wasm
```

- `tests/wasm/wasm.test.ts` loads the package in Node with `initSync({ module })` and checks every
  example (SVG and PPTX), the legacy exports, error recovery, unsupported features, limits, uploaded assets, a fuzz
  corpus, memory growth and timings.
- `tests/wasm/parity.test.ts` compares each example's PPTX with the one produced by a native
  `presentlib` binary: slide count and text must match, shape counts are reported only. Set
  `PL_BASELINE_BIN=/path/to/presentlib` to enable it.
- Without `playground/src/wasm/pkg` the suites are skipped with a visible reason. With `CI=true` a
  missing package is a failure.
