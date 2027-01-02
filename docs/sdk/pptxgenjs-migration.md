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
| technical | Compare math, an editable chevron diagram, a slide transition and an object animation with literal text and separately positioned chevrons. Inspect the native package manually for equation editing and playback. |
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

### Clean consumer and browser checks

Copy the migration folder to a clean directory. Use npm ci --ignore-scripts for the benchmark dependencies and npm install --no-save --offline --ignore-scripts with the absolute local wrapper and addon archives. The manifest and lock file keep PptxGenJS out of the customer packages. Run the pinned dependency install again with --offline after populating the cache. Declaring the unreleased wrapper in a permanent lock before staging every platform can produce missing optional-package entries. The native tarballs are installed as a separate fixture step.

The clean consumer exported both versions of all five reports at two slides. The technical example now uses native equation markup, SmartArt, a transition and animation XML. The paired script uses editable shapes and text for the diagram and a Unicode approximation of the equation. Both generate slides without having to run a presentation player.

The [browser report](../../examples/typescript/browser-app/README.md) passes identical categories and a title into two separately served clients. The locally installed PresentLib browser package used 11,347,516 raw bytes of visited JS and WASM (4,247,664 gzip), and PptxGenJS used 461,021 (158,332 gzip). Cold navigation to ready was 101.8 ms and 77.9 ms respectively. Three local generate and download observations were 166.0, 71.2 and 71.1 ms for PresentLib and 116.7, 74.2 and 75.0 ms for PptxGenJS. Export sizes were 9,512 and 67,617 bytes. For a bandwidth-sensitive page needing just one positioned chart, the smaller competitor runtime is attractive. Cold results are single samples and browser automation adds scheduling overhead.

The second [installed app run](browser-results.json) recorded a cold start and three exports per library on the final font-license-complete archive. The local cache and CPU activity can affect these samples.

## Matched authoring examples

From a clean consumer with both packages installed, run `python ../../examples/typescript/migration/pairs.py` and `python ../../examples/typescript/migration/check.py --pairs` when the consumer is two levels under the repository. The first command produces fourteen presentations. The second inspects their Open XML. Both use the same CSV rows, including quoted commas and Unicode.

|Intent|PresentLib|PptxGenJS|
|---|---|---|
|Branding|Repeat the heading with a stylesheet rule|Define a Report master and select it per slide|
|Horizontal inset|24 points of slide padding|Approximately 0.33 inches from the left|
|Image width|36 points|0.5 inches|
|Chart height|200 points|200 / 72 inches|
|Text size|26 points|26 points|
|Mixed styles|richText containing two run objects|addText with two text and options objects|
|Review process|SmartArt, Office Math, fade and click animation|Two labeled chevrons and Unicode formula text|

The branded example creates new slides in both tools. PptxGenJS provides an explicit reusable master here. PresentLib repeats the authored heading and applies a shared style. The technical comparison checks the equation, diagram relationship and timing markup in PresentLib. The PptxGenJS approximation needs separate PowerPoint work for native equations or motion.

The responsive pair varies category count from three to six with a longer title. The overflow pair repeats a title thirty times and prints the native diagnostic array to stderr. Inspect both slides for clipping. A successful file export alone cannot establish readability. The CSV pair uses Python's CSV parser and explicitly splits twelve records into groups of five, five and two with repeated headings. This policy assumes short single-line cells. PptxGenJS users who need automatic table splitting should evaluate its autoPage option separately. These runs exercise manual row budgeting and omit DOM table import. Package checks cover structure and content. Interactive playback and visual review require PowerPoint.
