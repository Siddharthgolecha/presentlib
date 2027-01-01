# Phase 2.3 local qualification

Started from clean release/v0.12.0 at abe28b899d363db4dab022df685f5c07d114f8d95a21382cab7c300181904667. The predecessor used git archive of that commit with a separate locked release build. The checkout previously contained an ignored 0.11 addon and Python extension. Both had to be rebuilt. The review branch stages unpublished 0.12.0 packages.

## Contract and support

[ADR](adr-003-typescript-sdk.md) · [host coverage](typescript-coverage.md) · [authoring](typescript.md) · [worker](browser.md) · [migration results](pptxgenjs-migration.md) · [npm staging](npm-packaging.md)

The new builders live alongside the legacy bindings. Document version and schema remain v1. The new SDK Rust entry point accepts owned binary assets and hands both transports to the same validation and compilation path. The Node binding returns metadata and a byte buffer. The JSON adapter still uses base64. Source and document input both use the untrusted compiler context. Binary limits bound transport separately from rendering memory. See native.test.cjs for cancellation, output and sliced buffer behavior.

## Windows x64 results

The full locked Rust workspace rerun passed 919 tests with zero failures. The two ignored cases were a font-dependent golden comparison and a fonts example. The earlier failed hard-link test passed in the full 53-test decompiler suite after running with ordinary filesystem access. The initial CLI release corpus failed on a custom-show hyperlink. Named shows already undergo validation in the parser. The lint correction and CLI regression test brought scripts/check-examples.sh to 65/65 expected results using the rebuilt release executable. Formatting, Clippy with warnings denied, native SDK contracts (8/8), generated declaration checks and WASM target checks passed.

The clean Python wheel installed offline. All 86 discovery tests and the object smoke script passed. The ignored local Python extension was stale and had produced different diagnostics. Rebuilding the extension and conformance example resolved the discrepancy.

Installed Windows npm tarballs passed all three integration tests and the ESM and CommonJS identity smoke on each of Node 18.20.8, 22.24.0, 24.24.0 and 26.15.1. The loader rejected missing, corrupt and version-skewed dependencies. Five authoring tests and strict declaration checks passed. TypeScript 5.6.3 and 7.1.2 checked installed consumers. See [the offline procedure](npm-packaging.md) for npm, pnpm and the platform-local Yarn fixture. Yarn Classic requires foreign optional metadata for the general wrapper.

### Cross-host qualification

Generate the base requests with examples/sdk/corpus.py and the ten typed fixtures with examples/typescript/corpus.cjs. The [workflow](../../.github/workflows/sdk.yml) runs hosts.cjs then parity.py with the Rust conformance executable. The 55 inherited cases and ten authored fixtures passed on Rust, Python, installed Node and Chrome with zero points maximum layout delta. Normalization checks real package parts and workbook values. A ChartEx shape and its mutually exclusive fallback can share an ID. Both branches still enforce unique IDs internally and against other shapes.

The installed worker agreed with the Playground across all 65 cases, including 37 expected errors, 17 layouts, 15 SVG preview sets and 27 exported presentations. Chrome checked standalone ESM and Vite consumers, version skew, missing resources, timeouts, worker recovery, asset replay, stale previews, disposal, simultaneous requests, isolated scripting and script policy. The compiler build used the WASM release profile without debug hooks. The Playground typecheck and 15 lifecycle tests passed. The [browser measurements](pptxgenjs-migration.md) cover both libraries on a paired chart download.

### Office editing and playback

PowerPoint 16.0 build 20625 on Microsoft Windows NT 10.0.26300.0. The [Office test](../../examples/typescript/office.ps1) opened ten new decks, exported slide images, saved copies and reopened them. It checked title, chart value and table edits, two combination series, a trendline, error bars, a waterfall chart, and two native SmartArt nodes. Replacing a SmartArt label in an active drawing window persisted after reopening. Earlier hidden-window edits failed on this build. The separate windowed slide show advanced to animation 1. The icon test initially yielded only a title. Passing the icon name as an engine attribute produced an actual picture shape with SVG and PNG fallback. The SVG fixture produced both formats too. The equation fixture was checked for Office math markup. Other builds and every possible template or Office editor remain outside this single-host check.

### Performance and migration

The pinned competitor ran all five paired cases in a clean install after a lockfile install, repeat offline install and separate offline native tarball install. The [package inspector](../../examples/typescript/migration/check.py) passed twelve presentations at one, ten and fifty slides. [Measurements](pptxgenjs-migration.md) include the noisy run, the repeat, Windows release profiles, browser payloads and output sizes. [Node stress tests](node-limits.md) cover capacity, abort behavior and recovery.

## Staged artifacts

| Archive | Bytes | SHA-256 |
| --- | ---: | --- |
| presentlib-native-0.12.0.tgz | 16942 | deb51ccdb9fada401ba19f257d23ddbbcfded21991fb9ece5c03ec6e6b0ce423 |
| presentlib-native-win32-x64-0.12.0.tgz | 8502122 | add82039950ce324a04a293036bad58c365d7da580a7030b491f2a9424a22557 |
| presentlib-browser-0.12.0.tgz | 4718187 | f8aa8b051cff250b397ba13b4046fca930d312f3aa085df119501dda132bb4d0 |

The final archives include font notices in the platform and browser packages. npm pack compared wrapper and addon files to the expected allowlist. The installed consumer requires no build script. The checksums above identify the local Windows and browser builds. The hosted ZIP digests are recorded separately.

## Hosted SDK conformance

**[All 13 jobs passed](https://github.com/Siddharthgolecha/presentlib/actions/runs/53198006406)** on commit [`d5ebc3c79d42`](https://github.com/Siddharthgolecha/presentlib/commit/d5ebc3c79d421dee42309e6d8092a19617745890264314f8c5e02d8477a59ff1) from the Phase 2.3 push. The workflow uploaded 13 unpublished artifacts. [Job links, artifact sizes and GitHub archive digests](hosted-qualification.json) pin that run. The staging window is seven days. The artifact ZIP digest covers the entire download and differs from the individual npm tarball digests.

### Checkout failure and correction

On the [initial push](https://github.com/Siddharthgolecha/presentlib/actions/runs/53197768497) at `d947fa2e3d78`, nine jobs failed before compiling. For example the [Apple Silicon checkout](https://github.com/Siddharthgolecha/presentlib/actions/runs/53197768497/job/164737645597) could not fetch the 64-character commit ID. Only the installed-package job group had initialized Git with the repository's object format. Moving GIT_DEFAULT_HASH=sha256 to the workflow environment let the release and wheel runners resolve that same format. The other four original jobs completed successfully. The [fix](https://github.com/Siddharthgolecha/presentlib/commit/d5ebc3c79d421dee42309e6d8092a19617745890264314f8c5e02d8477a59ff1) changed only the workflow.

### Native release consumers

Each production job built the locked release addon, packed the matching binary and wrapper, installed both offline without development dependencies or install scripts, then ran the ESM and CommonJS consumer, loader rejection checks and three native transport tests on Node 24.24.0.

| Host | Artifact target | Hosted result |
| --- | --- | --- |
| Ubuntu 26.04 on ubuntu-latest | linux-x64 glibc | [Passed](https://github.com/Siddharthgolecha/presentlib/actions/runs/53198006406/job/164738400417) |
| Ubuntu 24.04 ARM | linux-arm64 glibc | [Passed](https://github.com/Siddharthgolecha/presentlib/actions/runs/53198006406/job/164738400365) |
| macOS 15 Apple Silicon | darwin-arm64 | [Passed](https://github.com/Siddharthgolecha/presentlib/actions/runs/53198006406/job/164738400592) |
| macOS 15 Intel | darwin-x64 | [Passed](https://github.com/Siddharthgolecha/presentlib/actions/runs/53198006406/job/164738400490) |
| Windows latest | win32-x64 | [Passed](https://github.com/Siddharthgolecha/presentlib/actions/runs/53198006406/job/164738400426) |

### Installed packages and wheels

- Linux x64 [Node 22.24.0](https://github.com/Siddharthgolecha/presentlib/actions/runs/53198006406/job/164738400471) and [Node 24.24.0](https://github.com/Siddharthgolecha/presentlib/actions/runs/53198006406/job/164738400442) each passed 65 requests across Rust, Python, Node and the real browser worker. Both logged a maximum layout difference of 0 pt. Each installed browser package matched the Playground on every case. Isolated script execution passed. Each installed Python consumer passed 86 tests.
- Windows x64 [Node 22](https://github.com/Siddharthgolecha/presentlib/actions/runs/53198006406/job/164738400461) and [Node 24](https://github.com/Siddharthgolecha/presentlib/actions/runs/53198006406/job/164738400090) passed the installed native checks. The browser step runs on Linux.
- The Python release jobs passed on [Ubuntu 24.04 x64](https://github.com/Siddharthgolecha/presentlib/actions/runs/53198006406/job/164738400682), [macOS arm64](https://github.com/Siddharthgolecha/presentlib/actions/runs/53198006406/job/164738400444), [macOS Intel](https://github.com/Siddharthgolecha/presentlib/actions/runs/53198006406/job/164738400564) and [Windows 2022](https://github.com/Siddharthgolecha/presentlib/actions/runs/53198006406/job/164738400324). The Linux manylinux_2_28 tag belongs to the Python wheel. The Node addon requires its own glibc compatibility checks.

### Release scope

These runs qualify the tested hosts. The minimum Linux glibc version for the Node binary remains unmeasured. Additional Mac Node versions, musl and Windows ARM64 have no qualification in this run. See the [host matrix](npm-packaging.md) and [authored coverage](typescript-coverage.md). The archives remain unpublished.

 with zero failures. The corresponding event-loop p99 values were 19.4, 17.8 and 17.1 ms. These short trials use the same process over successively warmer runs. [Raw queue measurements](../../examples/typescript/migration/parallel.jsonl) include batch authoring costs.
