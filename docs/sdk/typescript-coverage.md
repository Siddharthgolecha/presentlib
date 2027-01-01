# TypeScript coverage by host

The engine still accepts version 1. The portable authoring layer projects deck intent to the generated document input and requests the rich-document and structured-chart capabilities. The same factories ship in the Node and worker packages. The exact supported attributes are in [the generated declarations](../../crates/presentlib-node/spec.d.ts). A factory constructs a node. Rust decides whether that combination can render.

| Area | Route and scope | Output and evidence |
| --- | --- | --- |
| P0 text and layout | Headings, plain and linked runs, lists, rows, columns, grid, stack, cards, explicit frames, theme, notes | Editable text and shapes where supported. [Authoring tests](../../crates/presentlib-node/author.test.cjs) and [installed consumer](../../examples/typescript/installed.mjs) |
| P0 deck edits | Batch insert, snapshot, reorder, ID lookup, update and removal in authored tree | JS structure and identity checks precede engine validation. Reusing a factory with explicit ID requires changing that ID. [Mutation tests](../../crates/presentlib-node/author.test.cjs) |
| P0 structured reports | Ordered chart data, records, typed numeric vectors, chart series options, table widths, header and span metadata | Native charts and embedded XLSX, editable tables. [Migration package inspection](../../examples/typescript/migration/check.py) |
| P0 assets and geometry | Byte views, explicit project files, image, shape, connector, layout and preview | Native media references and layout nodes. [Node transport tests](../../crates/presentlib-node/native.test.cjs) |
| P0 browser | Dedicated module worker, bundled fonts, static projects and downloads | [Installed app](../../examples/typescript/browser-app/smoke.mjs) |
| P0 technical content | Math, formatted code, diagrams, SmartArt, motion and transitions | Rendering depends on engine backend. The technical migration tests generation only. Office playback and native equation or SmartArt editability remain unqualified. |
| P1 uncommon chart options | Use raw typed element children for axes, annotations and chart extensions where the contract supports them | ChartEx variants, error bars and trendlines lack a full host-by-host inspection matrix. |
| P1 template and advanced media | Static source and virtual files for engine-supported templates, placeholders and media | Verify the specific backend and asset policy. Asset bytes confer no permission to read host paths. |
| Outside scope | Arbitrary package patching, HTML table pagination, JSX runtime, script execution from the portable builder | Use the separate Playground script sandbox for existing script workflows. |

For strict builds check both consumer declarations and the generator. The generated wire types include nullable numbers. Keep the portable package free of Node globals. Build and run the examples before expanding platform claims.
