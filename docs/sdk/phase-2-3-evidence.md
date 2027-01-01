# Phase 2.3 local qualification

Started from clean release/v0.12.0 at abe28b899d363db4dab022df685f5c07d114f8d95a21382cab7c300181904667. The predecessor used git archive of that commit with a separate locked release build. The checkout previously contained an ignored 0.11 addon and Python extension. Both had to be rebuilt. Use git log -1 --format=%H -- crates/presentlib-node to identify the implementation revision. The review branch stages unpublished 0.12.0 packages.

Implementation commit 75bc79e0f645567bb3c5d528c329971a996f309188cf630e90543686a619b968. The subsequent documentation commit records this identifier. The two ignored workspace cases were the host-font golden manifest and a fonts documentation example.

## Contract and support

[ADR](adr-003-typescript-sdk.md) · [host coverage](typescript-coverage.md) · [authoring](typescript.md) · [worker](browser.md) · [migration results](pptxgenjs-migration.md) · [npm staging](npm-packaging.md)

The new builders live alongside the legacy bindings. Document version and schema remain v1. The new SDK Rust entry point accepts owned binary assets and hands both transports to the same validation and compilation path. The Node binding returns metadata and a byte buffer. The JSON adapter still uses base64. Source and document input both use the untrusted compiler context. Binary limits bound transport separately from rendering memory. See native.test.cjs for cancellation, output and sliced buffer behavior.

## Windows x64 runs

- Node 26.15.1. The four author tests and three transport tests passed together. All three native integration tests also passed on Node 18.20.8 with the same Windows release archive. The esm consumer checks shared constructor identity with require and requests layout, preview and export together.
- Packed wrapper and binary installed together into a fresh temporary directory using npm install --offline --omit=dev --ignore-scripts --no-audit --no-fund. CJS and ESM passed. The TypeScript quickstart passed strict NodeNext as mts and cts and strict bundler resolution. Generated declarations passed the drift check. Direct tests cover type failures and nullable integers.
- cargo test --locked -p presentlib-sdk --features native --test contract passed 8. cargo check --locked -p presentlib-wasm --target wasm32-unknown-unknown passed. Workspace clippy with warnings denied completed with incremental cache filesystem warnings.
- Python unittest discovery passed 86 with a newly built debug extension and checkout Python modules. A stale extension initially reported different diagnostics for an unsupported transition. Rebuilding the extension and the Rust conformance example resolved the mismatch. A fresh isolated pip wheel build, offline install, 86 unit tests and the object smoke suite then passed.
- Generated the 55 previous cases with examples/sdk/corpus.py and added three authored fixtures via examples/typescript/corpus.cjs. Ran examples/sdk/hosts.cjs and examples/sdk/parity.py on all 58 requests across Rust, Python, Node and Chrome. Maximum layout deviation was zero points.
- Installed browser worker and Playground agreed on 58 cases including 37 negative requests. Compared diagnostics, 10 layouts, 8 preview sets and 20 exported package part lists and bytes excluding core properties. Chrome tests covered offline subpath installation, concurrent requests, disposal, startup timeout, missing resources, disabled scripts, isolated execution, timeout replay and preview supersession. Playground typecheck and 15 lifecycle tests passed.
- In a production-only local browser consumer a cold page and worker took 712 ms. An export including preview decode and reading the resulting download took 2837 ms. The downloaded file was 9841 bytes. Compiler WASM was about 11300 KB raw and 4233 KB gzip. Isolated runtime WASM was 1090 KB raw and 457 KB gzip. Entry JS was 26 KB raw and 8 KB gzip. These are single-host observations.
- Executed five paired workloads with PptxGenJS and checked 12 exports using check.py for slide count, editable shape, notes, picture, table, chart, workbook and data references. See the benchmark report for both warm runs, the predecessor baseline and the impact of host load.

## Staged artifacts

| Archive | Bytes | SHA-256 |
| --- | ---: | --- |
| presentlib-native-0.12.0.tgz | 16583 | f47c868429d9164dadf71cb0a3e7917ec20664caa2a75f8af342ae9bf84b2f3d |
| presentlib-native-win32-x64-0.12.0.tgz | 8502122 | add82039950ce324a04a293036bad58c365d7da580a7030b491f2a9424a22557 |
| presentlib-browser-0.12.0.tgz | 4712264 | b28a3a06c598ec2af01eec7b9dd2f28138044924e1f6d1902e2a6ad3cc36ff3a |

## Manual inspection and outstanding gates

Open native-data-10.pptx and native-basic-10.pptx in PowerPoint. Edit a text box and a table cell, change a chart value via Edit Data, verify the comma-bearing label and notes, save a copy and reopen it. Use ts-chart.pptx to check the transition in Slide Show. Record the exact Office build and platform before claiming interactive verification.

Still open are actual Office interaction, CLI release corpus beyond workspace tests, hosted platform binaries and glibc floor, pnpm and Yarn, browser competitor payload comparison, deliberate worker version skew, full adversarial resource profiling. Broader authoring parity is itemized in the coverage table. No package was published.


### Workspace regression

cargo test --workspace --locked --no-fail-fast reported 917 passed, one failed and two ignored. The decompiler attempted to create a Windows hard link and received Access Denied. Re-running the exact test with ordinary filesystem permissions passed. Rerunning the whole 53-test library with those permissions was blocked by approval-service quota. The targeted rerun of the similarly named CLI test selected zero tests. The Rust formatting check passed.

The Windows release smoke also passed on 18.20.8. In a separate eight-request trial using ten chart slides per job, one, two and four worker slots completed 30.9, 72.0 and 87.6 exports per second with zero failures. The corresponding event-loop p99 values were 19.4, 17.8 and 17.1 ms. These short trials use the same process over successively warmer runs. [Raw queue measurements](../../examples/typescript/migration/parallel.jsonl) include batch authoring costs.
