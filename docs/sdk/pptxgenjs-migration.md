# Migrating reports from PptxGenJS

Run the paired generator from examples/typescript/migration after npm ci and installation of the two [staged native archives](npm-packaging.md). The pinned competitor is a development fixture. Use Node 22 or newer for the benchmark harness.

```sh
node report.cjs native data 10
node report.cjs pptxgenjs data 10
```

Run both engines for basic and data at 1, 10 and 50 slides before running python check.py. Use two slides for the remaining scenarios. The generator writes the final iteration to the current directory, with the engine, scenario and slide count in the file name. Capture JSON lines from stdout. The wire engine compares the compatibility JSON transport. For baseline set BASELINE_DIR to the extracted v0.12.0 Node wrapper with its locally built release addon.

| Case | Migration choice |
| --- | --- |
| basic | Convert inches to points by multiplying by 72. Replace data URLs with explicit virtual binary images. Map speaker notes to the slide options. |
| data | Move labels into categories once. Preserve series order and values. Use rows for editable tables and pass both parts to the slide in one operation. |
| corporate | Replace recurring master text with reusable authored content and a shared stylesheet for new decks. Keep PptxGenJS when a programmatically constructed master is the actual requirement. |
| responsive | Supply a variable-length title and table. PptxGenJS uses named coordinates in inches. PresentLib uses a column and engine layout. Inspect diagnostics and layout on each content change. Automatic HTML table pagination needs separate evaluation. |
| technical | Compare math input with a text approximation. Inspect the native package manually for equation editing and playback. |
| browser | See the [Vite consumer](../../examples/typescript/browser-app/main.ts). Budget for worker startup and same-origin WASM. PptxGenJS can write the file in page code with fewer serving requirements. |

## Measuring the export

[Windows observations](../../examples/typescript/migration/windows.jsonl) record milliseconds, output bytes and process peak KiB. The release addons used Node 26.15.1 on Windows x64 with bundled engine fonts. One process per engine, case and size ran one initial trial plus five warm repeats. The baseline uses the same JS authoring code to produce a request for the predecessor addon. Compile includes conversion, rendering and byte extraction. Total also includes construction and writing the file. Import is separate. Historical baseline import times include loading the current factories too. The updated harness separates the legacy import. The libraries use different fonts and package defaults, so compare logical content and inspect the resulting parts.

Warm median compile times in milliseconds, rounded to one decimal place.

| Workload | v0.12 JSON | Current JSON | Direct native | PptxGenJS 4.0.1 |
| --- | ---: | ---: | ---: | ---: |
| Basic 1 | 12.0 | 14.9 | 24.8 | 6.9 |
| Basic 10 | 36.1 | 34.6 | 65.9 | 12.8 |
| Basic 50 | 64.4 | 75.7 | 155.2 | 44.9 |
| Data 1 | 19.0 | 23.0 | 56.2 | 18.3 |
| Data 10 | 66.2 | 94.1 | 345.4 | 83.8 |
| Data 50 | 372.9 | 488.8 | 497.9 | 386.1 |

Native compilation exceeded the 15% regression threshold on every workload in this run. A concurrent workspace build and test run occupied the machine during the initial native trials. The JSON control also varied substantially against the baseline. Repeat on an idle host with interleaved engine order before attributing a difference to transport. The data case at 50 slides produced approximately 305 KB with PresentLib and 2.09 MB with PptxGenJS. ZIP compression and duplicated package parts influence that difference.


### Repeat after the Rust builds

After compilation finished, the workspace tests were still running. We reversed the order on ten-slide workloads. The six native medians now ranged from 12% faster to 10.4% slower than the predecessor. None exceeded the 15% time threshold. PptxGenJS compiled faster on all six workloads. With 50 data slides, native peak memory was 77.3 MiB and the competitor used 175.8 MiB. Both observations are process high-water marks. The native binary path avoids base64 but the 50-slide data export took longer than the current JSON control. A causal explanation requires an isolated profiler.

Reproduce from the consumer directory with BASELINE_DIR set, using node run.cjs trials.jsonl and python summary.py trials.jsonl. See [raw repeat observations](../../examples/typescript/migration/repeat.jsonl). The maximum is the slowest of five warm trials.

| Case | Slides | Engine | Compile median / max ms | Total median ms | Peak MiB | Bytes |
| --- | ---: | --- | ---: | ---: | ---: | ---: |
| basic | 1 | baseline | 10.9 / 12.0 | 12.6 | 54.8 | 7822 |
| basic | 1 | native | 10.0 / 11.0 | 11.8 | 53.9 | 7822 |
| basic | 1 | pptxgenjs | 7.0 / 8.5 | 8.8 | 59.6 | 45876 |
| basic | 1 | wire | 11.4 / 11.7 | 13.5 | 54.8 | 7822 |
| basic | 10 | baseline | 32.5 / 35.4 | 34.6 | 58.1 | 28615 |
| basic | 10 | native | 33.4 / 39.8 | 37.6 | 58.0 | 28615 |
| basic | 10 | pptxgenjs | 12.9 / 15.6 | 14.9 | 63.5 | 100639 |
| basic | 10 | wire | 33.6 / 46.6 | 36.6 | 57.4 | 28615 |
| basic | 50 | baseline | 71.6 / 76.7 | 77.9 | 64.5 | 121372 |
| basic | 50 | native | 62.9 / 67.6 | 69.4 | 64.0 | 121372 |
| basic | 50 | pptxgenjs | 33.5 / 49.3 | 37.2 | 83.7 | 344759 |
| basic | 50 | wire | 66.3 / 67.9 | 74.0 | 63.5 | 121372 |
| data | 1 | baseline | 20.1 / 22.7 | 23.3 | 60.2 | 11194 |
| data | 1 | native | 20.6 / 21.8 | 22.9 | 59.8 | 11194 |
| data | 1 | pptxgenjs | 11.8 / 12.4 | 14.0 | 64.9 | 77563 |
| data | 1 | wire | 18.7 / 22.9 | 22.7 | 59.8 | 11194 |
| data | 10 | baseline | 79.5 / 88.4 | 89.7 | 65.2 | 65135 |
| data | 10 | native | 87.7 / 89.0 | 94.8 | 61.0 | 65135 |
| data | 10 | pptxgenjs | 61.8 / 86.4 | 64.5 | 96.2 | 449793 |
| data | 10 | wire | 90.9 / 96.3 | 100.9 | 65.2 | 65135 |
| data | 50 | baseline | 396.8 / 410.6 | 427.5 | 78.9 | 304964 |
| data | 50 | native | 396.4 / 402.0 | 429.1 | 77.3 | 304964 |
| data | 50 | pptxgenjs | 237.2 / 274.6 | 249.9 | 175.8 | 2090903 |
| data | 50 | wire | 373.4 / 391.2 | 399.5 | 90.9 | 304964 |
