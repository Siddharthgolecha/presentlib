# Node compilation limits

Deck.compile and compileDeck share one compiler per loaded Node adapter. Each additional Compiler has independent admission. Defaults allow two running jobs and four queued. Set concurrency from 1 to 4 and maxQueued from 0 to 16. Budget across instances and isolates at the service boundary. Legacy calls bypass admission.

The adapter snapshots JSON and asset slices synchronously. The transport accepts 12 MiB JSON and 64 paths. Portable asset conversion limits the combined bytes to 8 MiB. Source text has a separate 2 MiB Rust budget. The native worker rejects combined metadata and PPTX exceeding 128 MiB after rendering. Rendering, intermediate copies and retained results consume additional memory. Bound incoming bodies before parsing and use a separate resource-limited process for hard memory and time limits.

A full queue rejects with busy. AbortSignal removes queued jobs immediately. Running jobs reject with aborted and retain their slot through native completion. close rejects pending and future jobs with closed and lets active work finish. No background save runs during compilation. savePptx writes a sibling temporary file then renames it. writePptx ends its destination and can leave partial bytes on errors.

## Local stress sample

Run `node examples/typescript/node-stress.cjs` with the staged addon and `node --test crates/presentlib-node/native.test.cjs` for streaming and output checks. Windows x64 Node 26.15.1, ten SVG slides per job, four queue slots. Each burst abandons one active job, cancels one queued job, checks rejection at capacity, and verifies isolated text in every surviving preview. The harness also checks cyclic input, asset count, oversized binary and source inputs, and subsequent successful compilation.

|Concurrency|Completed|Elapsed ms|Initial RSS bytes|Highest sample bytes|Timer ticks|
|---|---|---|---|---|---|
|1|4|33|58253312|58867712|4|
|2|5|19|58916864|59904000|3|
|4|7|13|59621376|61054976|2|

These are sequential bursts in one process with a 5 ms sampler. Short peaks between samples can be missed. Job counts differ and caches warm across bursts.
