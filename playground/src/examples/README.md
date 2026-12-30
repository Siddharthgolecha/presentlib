# Playground examples

Verified example projects for the playground. Data only, no UI.

## Folder convention

Every example is one folder: `src/examples/<id>/`.

- Every regular file in the folder is a project file, keyed by its name relative to the folder.
- The entry file is always `deck.html`.
- Stylesheets are linked with `<link rel="stylesheet" href="styles.css" />`.
- `index.ts` imports each file with Vite's `?raw` suffix and lists it in `examples`, so the sources stay
  real HTML and CSS files. `scripts/check-examples-native.mjs` reads the same folders straight from disk.

When adding an example: create the folder, add the `?raw` imports and an entry to `index.ts`, then run

```sh
node scripts/check-examples-native.mjs
npx vitest run tests/examples
```

## Restrictions for bundled examples

The Playground itself can now run deck scripts in its QuickJS worker and use uploaded templates
(see [docs/playground.md](../../../docs/playground.md#supported-subset)). Bundled examples stay
simpler: each one is a set of text files loaded through `?raw` imports with no uploads, and keeps
to what the direct WebAssembly exports compile without a script engine.
`tests/examples/examples.test.ts` enforces the rules below.

- No scripting: no `<script>`, `p-for`, `p-if`, `{{ }}` expressions or `<component>`.
- No uploads or network: no `<include>`, no `template=` .pptx, no external URLs, no image files.
  Ship artwork as inline `<svg>` or CSS gradients.
- No system fonts. Only Liberation Sans/Serif/Mono, Carlito and Caladea exist. Use Calibri, Arial,
  Georgia, Times New Roman, Menlo, Consolas, or the theme default.
- Only a few entities are decoded (`&amp; &lt; &gt; &quot; &#39; &apos; &nbsp; &mdash; &ndash; &ge; &le;`).
  Write other characters such as `·` or curly quotes directly.
- Keep each example at or below 64 KiB and leave slack in layouts: text should not rely on exact wraps.
- Do not use diagram providers that need external binaries (`engine="mermaid"`, `engine="drawio"`, custom).
