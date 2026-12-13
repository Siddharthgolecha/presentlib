# Building the playground WebAssembly package

`scripts/build-wasm.sh` turns the `presentlib-wasm` crate into the package the playground loads
(`playground/src/wasm/pkg/`) and writes `playground/public/build-info.json`. Both outputs are
git-ignored. The script needs no network access.

## Toolchain

| Tool | Requirement |
| --- | --- |
| Rust | stable, with the target: `rustup target add wasm32-unknown-unknown` |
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
3. `wasm-bindgen --target web --typescript --out-dir playground/src/wasm/pkg --out-name presentlib_wasm`.
4. `wasm-opt -Oz --enable-bulk-memory --enable-sign-ext --enable-nontrapping-float-to-int
   --enable-mutable-globals --enable-reference-types --enable-multivalue --strip-debug --strip-producers`.
   If `wasm-opt` is missing or fails, a warning is printed and the unoptimised module is kept
   (`optimized: false` in `build-info.json`).
5. Measure the module and write `build-info.json`.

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

Measured by `scripts/build-wasm.sh` (it prints the same table). Numbers below are filled in by whoever
runs the build; none have been measured yet.

| Stage | Bytes | Size |
| --- | --- | --- |
| `wasm-bindgen` output (before `wasm-opt`) | measured: TBD | measured: TBD |
| After `wasm-opt -Oz` (shipped) | measured: TBD | measured: TBD |
| gzip -9 | measured: TBD | measured: TBD |
| brotli -11 | measured: TBD | measured: TBD |

| Contribution | Size |
| --- | --- |
| Bundled fonts (Liberation, Carlito, Caladea) embedded in the module | measured: TBD |
| Compiler code (parse, style, layout, PPTX, SVG, charts) | measured: TBD |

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
