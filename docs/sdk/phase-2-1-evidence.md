# Phase 2.1 verification and handoff

> This page records the evidence collected before the 0.12.0 release and is kept unchanged. For the public Python API, see [Authoring from Python](python.md).

The installed Python wheel, staged Node addon, Rust compiler and browser worker processed the same 55 version-one requests on Windows x64. The parity gate covers **17 PPTX exports, one validation-only success and 37 rejected inputs**. Layout coordinates matched exactly on the measured cases. The checked-in application includes a clean-install smoke test and a reproducible reference corpus. Generated binaries stay in local staging directories.

## Revisions and design gates

| Package | Local revision and evidence |
|---|---|
| WP0 | Local main and its tracking reference agreed at 7ce4e2eaf8fcf8e3b4f4086c9159893fc6a870cc1e27bbfb0b7c576416d12809. Before the extraction, 31 WASM library tests passed. A new directory under target containing git archive of that exact revision was independently built for the complete compatibility comparison. [ADR](adr-001-unified-sdk.md). |
| WP1 | 293134eeb established the facade and initial adapter slice. 16f8de998 introduced shared native root and stylesheet parsing for the CLI and Python legacy APIs. The static session receives structured or source-mode inputs and shares geometry and export. The source example rendered one slide and 6,436 bytes plus SVG. Cargo documentation passed. |
| WP2 | 16f8de998 replaced the prototype markup string with static expanded nodes. Stable IDs, recursive validation, optional templates and the frozen authoring snapshot lower through shared parser rules. Dual-input controls have identical normalized native slide parts and inspection. Seven contract tests passed, including full-workspace script isolation. |
| WP3 | The wheel smoke accepted typed builder operations, independent output and all four original Python functions. Browser changes db31d0631 passed the concrete worker and compatibility checks. 7dc750c72 added host-level theme and layout knobs and real deck smoke checks. |
| WP4 | c3a2d5246 stages generated declarations, builder objects and the NAPI job. A fresh platform tarball produced the example without filesystem access by the engine, DOM or the CLI. The example caller wrote the bytes. |
| WP5 | Tested source through ea7a43f717c887fa5c26e44ce7e36a511a0edbc2a264109b969b028ffbbf88c1. [Corpus](../../examples/sdk/corpus.py), [export checks](../../examples/sdk/parity.py), [PowerPoint edit script](../../examples/sdk/powerpoint.ps1), [offline install CI](https://github.com/Siddharthgolecha/presentlib/blob/main/.github/workflows/sdk.yml), [benchmark](benchmark.md) and [migration](migration.md). The remaining evidence change is documentation only. |

Branch, file and exact SHA audit: git log --oneline --reverse 7ce4e2eaf..HEAD and git diff --name-status 7ce4e2eaf..HEAD. No network publication, git push, PR, merge, tag, package registration or version increment was performed. Lockfile changes reflect actual compiler, binding and wire dependencies. The package workspace still reports 0.11.0. The distinct contract version is 1.

## Host checks

- Windows 11 x64, Intel family 6 model 186, rustc 1.97.0, CPython 3.14.7, Node 26.15.1, Playwright 1.66.0. All static exports used the bundled compiler fonts, same compiled engine, source inputs, staged assets and fixture template. Full compiler controls use native system fallback where configured. Missing font information is retained when an authored family is unavailable. See [performance and memory](benchmark.md).
- Python installed the 8,488,378-byte cp310 ABI3 Windows wheel via pip --no-index into an independent temporary virtual environment. The final script ran with -I. No checkout import path or module renaming was needed. PowerPoint opened its two-slide quarterly.pptx with seven first-slide and three second-slide objects. Its title and captions were editable. The second slide was text, a native chart and a table. Container handles survived reordering. A strict invalid asset left the legacy destination sentinel untouched.
- Node packed a private 12,933,510-byte local Windows x64 tarball. Local clean installs outside the checkout ran under signed OpenJS Windows x64 Node 22.24.0 and 24.24.0, plus installed Node 26.15.1. Both LTS hosts exercised all 55 successes and rejections. Separate staged code compiled against strict TypeScript declarations and preserved expected negative type errors. The isolated synchronous check returned a 6,377-byte Buffer. Real worker-pool jobs allowed the timer to run during a 24-page export. The timer probe originally used one page and could finish in the same tick. The complete 24-page export makes this scheduling check measurable.
- Edge ran the real Vite development worker against the browser requests. The isolated script control and all acceptance requests passed. Pinned headless Chromium also passed the full corpus. Static source echoed no JS execution. The separate QuickJS WASI worker evaluated the scripted control. Browser dependency inspection found no Node-API, Python, native QuickJS, CLI or DOM package in the static WASM Rust graph.
- Cargo.lock pins the release toolchain inputs. The compiler built for wasm32-unknown-unknown. The separate worker built for wasm32-wasip1 with the pinned WASI SDK and Windows local libclang 18.1.1 headers. wasm-bindgen 0.2.130 produced the web glue. The wasm-release compiler was 10,450,605 bytes before optional wasm-opt and 3,946,331 bytes with gzip -9. The optimized Rust profile omitted a target-features metadata section, producing a bindgen notice. Actual module initialization and static, programmatic, template, asset and script-worker operations passed. Node and Python are excluded from this WASM build.
- Browser compiler sessions add real assets and fonts under the existing virtual resource budgets. Structured request tests exercise unsupported capability rejection followed by success in one worker, object compilation, geometry, SVG and editable bytes. Existing client recovery tests exercise project loading, configuration replay, timeouts and isolated scripts.

## Commands and outcome

| Local gate | Recorded result |
|---|---|
| cargo fmt --all -- --check | Pass |
| cargo clippy --workspace --all-targets --locked -- -D warnings | Pass. The local run additionally used offline, two build jobs and pinned dependencies. |
| cargo test --workspace --locked --no-fail-fast | 764 passed, 0 failed, 2 ignored in the final Windows run. The independent pre-change workspace had 754 passes, 0 failures, 2 ignored. The new suite adds ten test passes. The baseline executable did not come from the changed tree. |
| cargo test --locked -p presentlib-sdk --features native --test contract | 7 passed, including static security with merged features, strict/no-output and snapshot semantics. |
| cargo check -p presentlib-wasm --target wasm32-unknown-unknown --locked | Passed on the installed target, plus a release and separate debug-hooks build. |
| cargo run -p presentlib-sdk --locked --example source and results | Both successful. Typed structure and static CSS source write native PPTX bytes. |
| cargo doc -p presentlib-sdk --no-deps --all-features | Passed. The available APIs include the native-only file adapter. |
| scripts/check-examples.sh | 60 of 60 as expected. Includes intentionally failing decks with their expected messages. |
| scripts/check-skill.sh | Passed. Checked 9 files, 2 HTML samples, 11 commands and the revision fixture. |
| cargo build -p presentlib-cli plus native CLI checks | Hello, strict corporate lint and build, corporate native validation and loss-checked Zoom round trip passed. All three cookbook scripts passed. These rebuilt the transit report from its data, two corporate templates with matching content and three languages with embedded fonts. |
| Version and language metadata | Ten Python release tool tests passed. The metadata check matched 135 tags and 159 CSS properties. node examples/sdk/generate-types.cjs --check matched the checked-in declarations. |
| npm run typecheck, npm test, npm run build in playground | Passed typecheck and production build. npm test initially recorded 565 passes with 17 optional native comparisons skipped. Reran the entire suite in CI mode with PL_BASELINE_BIN pointing at the independently compiled pre-change CLI. All 582 tests across 22 suites passed. No source-versus-WASM fixture difference. Vite warned about bundle chunks over 500 KiB. |
| Full Playground release E2E | 95 passed, one debug-only case skipped. Scripted CLI parity ran with the CLI override enabled. Recovery, uploaded template, stale compile, chart and editable bytes, preview, motion, worker, hostile asset and model tests included. |
| Full Playground debug-hooks E2E | 95 passed, one release-only case skipped. The worker restarted after a deliberate real trap. Both variants also ran their complementary compiler safety checks. |
| Python staging | Maturin built via pip wheel. Installed and exercised examples from independent virtual environments. Stub and py.typed verified in the installed module. All Python smoke assertions passed including security and strict failure. |
| npm staging | Offline tarball installation with lifecycle scripts disabled, editable native exports, promise staging, returned buffer and diagnostics, typed clean consumer tests including negative types passed. |
| Installed host and browser conformance | 55 of 55 requests matched Rust, installed Python, staged Node and actual WASM. 37 denials had no partial artifacts. Max measured absolute geometry difference was 0 points, inside the 0.5 point gate. |
| Native PowerPoint | All 17 valid PPTX results opened in Microsoft PowerPoint 16.0 build 20625 on Windows. 18 native slides exported. See the edit checks below. |

### Failures and controls

The opt-in ignored golden manifest is font-sensitive. Explicit cargo test -p presentlib-cli --test golden -- --ignored failed on this machine on both the base and updated builds. Comparing the added and removed SVG and slide-part lines found 96 lines in each diff with zero changes between the two ordered sequences. No golden was updated. The second ignored item is the pre-existing font-catalog documentation example. The independent 17-example native text gate passed.

An early sandbox run restricted a loopback bind and could not find the Python DLL. A subsequent build also encountered a Windows executable lock while the old CLI was in use by the examples. The final workspace run completed after the example host finished, with local socket access and the Python DLL directory on PATH. The first Playground unit attempt lacked the font generator's Python dependencies. Running with the project environment fixed that problem. An initial Edge run failed a keyboard redo shortcut and six 3D tests. Windows uses Control+Y and the shipped favicon was missing from the same-origin expected asset set. Corrected those expectations. The fullscreen 3D case remained unreliable on Edge. It passed on the pinned Playwright Chromium release and hook runs. No production 3D control behavior changed.

## Package and presentation evidence

The [replay example](../../crates/presentlib-sdk/examples/conformance.rs) reads the same newline-delimited UTF-8 requests sent to the installed adapters. The browser uses the actual worker through a locally served Vite client. Cases include the change in title and body length, nested row and column, grid, styled text and shared tokens, fixed overlay, custom page size, chart series and editable workbook, native cells, cropped virtual bitmap and shapes. Fade, object timing, notes, layout master and a corporate template are authored through existing emitters. Source controls add native math, diagrams and silent embedded media. Lint-only verification returns zero artifacts.

The normalizer checks ZIP integrity, types, relationship targets, IDs, timing references, natively editable content and embedded sheet data. It normalizes creation and modification times, orders relationship children and compares nested workbook parts. The structured and source hello decks have equal normalized slide XML, presentation XML, relationships and inspectable geometry. The absolute control's object is exactly at (96,72) with size (120,56) points. Grid, row and custom-page ordering and the custom 820 by 480 point canvas have independent assertions. All eligible requests compare diagnostics, every native part and any requested previews and geometry against Rust. PNG and SVG checks complement structural parity.

The [Office runner](../../examples/sdk/powerpoint.ps1) opened generated copies, verified a real picture, custom-size page, native placeholder and object animation, edited the title, table cell and native chart series, saved, reopened and checked all three values. The edited file is separate from the compiler output. PowerPoint-rendered structured and HTML controls, and the paired corporate template controls, each differed at 0 of 921,600 pixels using RGB at 1280 by 720. The two-slide authored Python example was independently opened and inspected. Its editable native shapes, table and chart export correctly. The controls validate these decks and font settings only. No claim is made about other versions of Office or a pixel-identical slideshow on every system.

## Further verification and limits

[Run the clean host procedure](../../examples/sdk/README.md) or [the CI job](https://github.com/Siddharthgolecha/presentlib/blob/main/.github/workflows/sdk.yml). Test JSON and package archives belong in target. The clean-install fixture and request sources are committed instead of binaries. Generated packages stay private. The Node matrix stages checks on Windows x64 and Linux x64. Hosted executions, macOS and ARM64 installs remain unobserved. Only Windows x64 was available locally. No signed release, upload, external registry check or hosted workflow run is claimed. macOS, ARM and future package distribution stay outside this slice.

Live UI authority, trusted scripts, filesystem projects, complex chart controls, provider diagrams, script expansion and late rendering remain policy-dependent operations. Full package-preserving editing, reverse compilation of arbitrary files without loss, provider visual parity across unpinned environments and third-party market benchmarks are deferred per the handoff. [Capabilities](hosts.md), [migration](migration.md), [performance](benchmark.md), the [ADR](adr-001-unified-sdk.md), [authoring guide](public-contract.md) and the [schema](v1.schema.json) define the local support boundary.

## macOS and hosted CI follow-up — 2026-12-31

Remote main still resolved to `7ce4e2eaf8fcf8e3b4f4086c9159893fc6a870cc1e27bbfb0b7c576416d12809`. The follow-up starts from feature head `dc2a29f7f5aa01ff53aafeacb3f25cf2abbeb6ac89794aa6cb844a26ef012eba` and changes the staging workflow, parity runner, TypeScript declaration and documentation, not the compiler or the request schema.

- [Hosted run 53012520642](https://github.com/Siddharthgolecha/presentlib/actions/runs/53012520642) failed at checkout in all four jobs, before any tests ran. The SDK workflow now initializes SHA-256 repositories like the existing CI workflow. A fresh SHA-256 repo fetched the exact feature SHA from GitHub locally. The updated workflow has not run on GitHub.
- Windows and Linux now both run the installed Python and Node comparison against Rust. Linux additionally runs the real browser worker comparison. The native-only switch skips the browser, not the diagnostics, package or geometry checks.
- On macOS arm64 with Rust 1.97.1, the SDK/WASM host tests passed (4 SDK units, 6 contract tests and 30 WASM units). All 7 contract tests also passed with the native feature enabled, including the script-isolation guard.
- The arm64 Node addon built locally. Its npm tarball installed offline outside the checkout under Node 25.9.0 and produced the authoring example. All 55 Rust and installed-Node reports matched on diagnostics, inspection and SVG. The 17 resulting PPTX archives passed ZIP integrity checks and had identical unpacked parts except for the excluded core metadata part. There were no artifacts on the 37 denials. The strict TypeScript consumer initially failed because `SlideSpec` was re-exported but not imported; it passed against the repacked and reinstalled tarball after the fix.
- The first macOS Python wheel and browser WASM builds stopped with `No space left on device`. See the completed local retest below. The local Homebrew Node 22 could not load its `libsimdjson` dependency; Node 24 was not retested. No package was published, and no commits were pushed.

## Local qualification retest — 2027-01-01

On Apple M1 Pro / macOS 27.2.1, the `wasm-release` compiler with debug hooks and separate QuickJS WASI worker built using wasm-bindgen 0.2.130. The unmodified Maturin wheel built against the installed macOS 26.5 SDK, installed offline in an isolated CPython 3.12.13 environment, and passed the authoring example and smoke test (including the four legacy APIs). The wheel built against the default macOS 27.2 SDK failed at import with `mis-aligned LINKEDIT string pool`; the same wheel build with `SDKROOT` selecting 26.5 loaded and passed. See the [installation workaround](../../examples/sdk/README.md#python).

| Check | Result |
|---|---|
| Installed Python wheel, Node tarball, browser worker and Rust | All 55 requests matched (including 17 native exports and 37 rejections with no output); maximum measured geometry delta 0 pt. The native-only run also passed. Node 25.9.0 and Playwright 1.66.0 used locally. |
| Rust workspace and strict Clippy | 769 passed, 0 failed, 2 ignored. Strict workspace/all-target Clippy passed. |
| Playground production build and tests | Both bundles built; 582 unit and WASM comparison tests passed using the freshly built feature CLI. Chromium E2E ran 94 tests with two skips; the scripted CLI parity and release-only no-debug-hook tests passed separately. The authored-worker E2E passed on Chromium, Firefox and WebKit. |
| CLI and docs | All 60 example decks behaved as expected; the skill check and SDK rustdoc passed. |
| Benchmark | The 1/10/50-slide installed-wheel smoke benchmark ran with the same methods as the [Windows sample](benchmark.md). |

This closes the local four-host qualification gap. The previous Windows PowerPoint checks remain historical, and hosted execution of the corrected workflow is pending. There is no new package publication or claim of support for wheels built with the default macOS 27.2 SDK.

## Integration into `release/v0.12.0` — 2027-01-01

The merge into release base `58ced911918e53d8a109a3b1c369dc9db898bc35838e15536387a93c022e359c` retains the release branch's project-aware scanner, static components and resource limits, while keeping static SDK requests from enabling scripts through Cargo feature unification. A new contract test requires a located diagnostic for a script in an included file and confirms no output is returned. On the merged source, 48 focused SDK and WASM tests passed with the native feature enabled. The full merged workspace test build hit local disk limits; the feature-branch totals above are not merged-workspace results.

## Reproducing the gate

Use a clean interpreter with the wheel for SDK_PY and an absolute isolated directory containing the installed addon for STAGE. Start at the workspace root with an empty target/sdk-input directory. Build the WASM and script workers and install pinned browser dependencies as in the [staging workflow](https://github.com/Siddharthgolecha/presentlib/blob/main/.github/workflows/sdk.yml). On Windows add .exe to the example path if necessary.

```sh
cargo build --locked -p presentlib-sdk --example conformance
node examples/sdk/generate-types.cjs --check
"$SDK_PY" -I examples/sdk/corpus.py target/sdk-input
node examples/sdk/hosts.cjs "$STAGE" target/sdk-input target/sdk-parity
"$SDK_PY" -I examples/sdk/parity.py target/sdk-input target/sdk-parity target/debug/examples/conformance
"$SDK_PY" -I examples/sdk/benchmark.py
```

On a Windows Office workstation use only the locally generated rust subdirectory as input:

```powershell
& ./examples/sdk/powerpoint.ps1 target/sdk-parity/rust
& ./examples/sdk/visual-check.ps1 target/sdk-parity/rust
```

The first script renders the controls and saves an edited copy for reopening. The second compares decoded pixels on two native pairs. This verification needs the same build of PowerPoint and a consistent font set on both sides of each comparison. Geometry, native output structure, font metrics and visual identity remain separate assertions.
