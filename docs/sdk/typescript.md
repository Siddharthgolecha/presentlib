# TypeScript and Node

Install the wrapper and matching platform tarball together as described in [npm packaging](npm-packaging.md). Use Node 18+ with TypeScript 5.6 or newer for the examples. CommonJS and ECMAScript imports share the same constructors. The portable API also ships with [the browser worker](browser.md).

```ts
import { Deck, chart, h1, row, kpiCard } from "@presentlib/native";
const deck = new Deck("Regional sales");
deck.addSlide("review", {notes: "Discuss regional targets", gap: 12}).add(
  h1("Regional sales", {id: "heading", size: 32}),
  row({gap: 16}, kpiCard("East", "$112M"), kpiCard("West", "$104M")),
  chart({ categories: ["Paris, France", "Tokyo"], series: [
    {name:"Plan",values:[100,104]}, {name:"Actual",values:[112,106]}
  ]}, {kind:"column",height:200})
);
const result = await deck.compile({ outputs: ["pptx", "layout", "svg"] });
console.log(result.boxOf("heading"), result.diagnostics);
await result.savePptx("regional.pptx");
```

## Ownership and units

Numbers used as lengths denote points. Pass explicit strings for other engine units. Supply a frame for placement and use row, column or grid for flow. Factories return detached values. Add a group of siblings in one add call. Deck owns copies and assigns deterministic IDs. Use slide.get, update, move and remove for edits. Keep an explicit ID for layout queries. Reacquire slide handles after removal. Use Deck.fromJSON with a snapshot for a new independent copy. Application code must supply virtual assets again at compile time.

Chart categories are ordered strings. Use explicit date formatting such as date.toISOString() and choose a rounding policy before converting large integers. Reject nonfinite, missing or unsafe numeric data before sending JSON. For a CSV export, use a CSV parser that retains quoted commas, map numeric fields explicitly and pass records to chartFromRecords or tableFromRecords. Pass a table header via headers.

## Async compilation

Request pptx for binary bytes, svg for per-slide previews, layout for geometry and lint for validation. Catch CompileError and inspect code and diagnostics. Request strict mode to reject warnings. Use pptxBytes() to require that artifact. savePptx writes via a temporary sibling and rename. writePptx ends the supplied writable and can leave partial output on failure. For HTTP responses, set the presentation content type before writing.

The default compiler runs two jobs and queues four more per JS instance. A separate Compiler accepts concurrency up to four and maxQueued up to sixteen. close rejects waiting work and drains active tasks. AbortSignal abandons a running result while its native work continues to occupy a slot. Resource limits apply per job and per compiler. Account separately for engine memory and copies retained by callers.

Use compileDeck for explicit static projects. Read permitted files with your own host code, pass bytes in assets keyed by virtual names, and supply entry and files in the source input. Templates create new decks. The legacy Presentation builder retains mutable references and compile retains JSON responses.

See [authoring signatures](../../crates/presentlib-node/author.d.ts), [native signatures](../../crates/presentlib-node/index.d.ts) and the [generated contract](../../crates/presentlib-node/spec.d.ts).
