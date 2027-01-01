# Phase 2.3 local qualification

Started from clean release/v0.12.0 at abe28b899d363db4dab022df685f5c07d114f8d95a21382cab7c300181904667. The predecessor used git archive of that commit with a separate locked release build. The checkout previously contained an ignored 0.11 addon and Python extension. Both had to be rebuilt. The review branch stages unpublished 0.12.0 packages.

The final implementation revision is `b3c83654808f6af712e020cc3facf907bf320863466fa32f96b661c42990ce62`. A separate evidence-only commit records this identifier. The delivery archive pins the complete review revision and immutable package checksums.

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

The final archives include font notices in the platform and browser packages. npm pack compared wrapper and addon files to the expected allowlist. The installed consumer requires no build script. All artifacts are staged locally.

## Gates outside this host

The Linux and macOS binaries, minimum working glibc and hosted runners need qualification on matching machines. Windows x64 was available locally. CI stages unpublished archives for those other targets. No registry promotion, remote push or tag was requested. The [support matrix](typescript-coverage.md) describes optional subsystems and Office limits. The installed package covers sampled templates and diagram workflows. It does not guarantee every Office object on every host.

### Queue measurements

In a separate eight-request trial using ten chart slides per job, one, two and four worker slots completed 30.9, 72.0 and 87.6 exports per second with zero failures. The corresponding event-loop p99 values were 19.4, 17.8 and 17.1 ms. These short trials use the same process over successively warmer runs. [Raw queue measurements](../../examples/typescript/migration/parallel.jsonl) include batch authoring costs.
