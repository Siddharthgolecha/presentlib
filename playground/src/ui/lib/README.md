# `src/ui/lib`

Pure TypeScript modules for the playground UI. No framework, no DOM except where stated. Each module is unit-tested in `tests/ui-lib`.

| Module | Purpose |
| --- | --- |
| `sanitize-svg.ts` | DOM-free allow-list SVG sanitiser (`sanitizeSvg`, `svgToObjectUrl`) |
| `project.ts` | `defaultProject`, `projectFromExample`, `validateProject`, `normalizeAssetPath` (port of the Rust function), limits |
| `persistence.ts` | IndexedDB, then localStorage, then memory behind `KeyValueStore`; `createAutosaver`; never throws |
| `share.ts` | `#p=<base64url(deflate(json))>` links: `encodeShare`, `decodeShare`, `shareUrl` |
| `archive.ts` | `.zip` export/import with `project.json` manifest and hostile-archive limits |
| `download.ts` | `downloadBlob`, `safeFileName`, `readFileAsBytes` |
| `diagnostics-view.ts` | Sorting, grouping, one-line labels and counts for the Problems panel |
| `theme-pref.ts` | `resolveTheme`, `watchTheme`, `applyTheme`, `reducedMotion` |
| `encoding.ts` | Internal base64 / base64url / UTF-8 length helpers |

## Sanitiser security properties (`sanitizeSvg`)

`sanitizeSvg(svg, { idPrefix? }) -> { svg, removed }` never throws.

### How it works

A hand-written tokeniser reads the input and a serialiser **builds new markup**. Nothing from the input is
copied verbatim: element names come from a fixed table (canonical case), attribute names come from a fixed
table, values are entity-decoded, validated, then re-escaped with `& < > " '`, always double-quoted. Text is
decoded and re-escaped. Because the output is generated rather than filtered, differences between this
tokeniser and the browser's parser (mutation XSS) cannot turn input into extra tags or attributes.

### What the output is guaranteed to contain

For any input string (all of this is covered by the hostile-payload table in `tests/ui-lib/sanitize-svg.test.ts`):

1. Exactly one `<svg>` root. Anything after the root closes is dropped; no root yields an empty `<svg>`.
2. Only these elements: `svg g defs rect circle ellipse line polyline polygon path text tspan image a title desc clipPath mask linearGradient radialGradient stop pattern marker symbol use filter` and the `fe*` primitives except `feImage`. Everything else is removed **with its whole subtree** (so `script`, `style`, `foreignObject`, `iframe`, `object`, `embed`, `animate*`, `set`, `textPath`, HTML/MathML never appear).
3. No `on*` attributes, no namespaced attributes other than `xlink:href`, `xml:space` and the two fixed `xmlns` declarations, no `src`, `target`, `ping`, `download`, `xml:base`, `class`.
4. `href` / `xlink:href` only as `#fragment`; on `<image>` additionally `data:image/(png|jpeg|jpg|gif|webp);base64,...` or `data:image/svg+xml` (re-sanitised recursively one level and re-emitted as base64; deeper nesting is dropped). `data:text/html`, `javascript:`, `vbscript:`, http(s), protocol-relative and relative URLs are removed, including entity-encoded and whitespace/control-character obfuscations (the value is decoded and normalised before it is classified).
5. No external URL in any other attribute: `url()` is only accepted as `url(#id)`; only a short list of harmless functions (colour, transform, filter functions) may appear; `javascript:`, `data:`, `://`, `expression(`, `@import`, `-moz-binding` are rejected after CSS comment/escape normalisation.
6. `style` attributes are reduced to an allow-list of presentation properties without `url()`; `<style>` elements are removed entirely.
7. No comments, CDATA, DOCTYPE, entity declarations or processing instructions.
8. Resource bounds: input over 8 MiB is replaced by an empty `<svg>` with a note; depth ≤ 256; ≤ 300 000 source elements; ≤ 128 kept attributes per element; `<use>` ≤ 1024 per document. Nested acyclic `<use>` references are retained when their estimated local-reference expansion fits the 300 000-element budget. The estimate follows percent-decoded local `href`/`xlink:href` (excluding `<a>` navigation) and CSS `url(#id)` references, including resources such as clip paths. Percent-encoded references that decode to a permitted ID spelling are emitted in plain form so browser rendering and playback scene filtering resolve the same target. The estimate counts references throughout the retained document, including unused definitions, as a conservative bound. Cyclic local-reference graphs and over-budget graphs replace the document with an empty SVG and receive distinct notes. The first occurrence of an `id` is retained; later duplicate `id` attributes are removed, matching first-in-tree-order fragment resolution. `id` values must match `[A-Za-z_][A-Za-z0-9_.:-]{0,127}`.
9. Valid compiler output is preserved byte for byte (regression test with text, tspans, gradients, clip paths, a base64 PNG, an `<a href="#slide-1">`, a nested icon `<svg>`), and sanitising is idempotent.

`removed` lists human-readable notes, de-duplicated with a `(×N)` count.

### What it deliberately does **not** protect against

- **A hostile document inside the same page is not sandboxed.** The sanitiser removes script-capable constructs; it is not a substitute for the page CSP (`script-src 'self'`, `base-uri 'none'`, `form-action 'none'`, ...), which must stay in place. Treat the CSP as the second layer.
- **`id` collisions / DOM clobbering.** Inline SVG ids live in the page's id namespace. Pass a distinct `idPrefix` per inlined SVG so ids and `url(#id)` references cannot collide with each other or with page ids; the sanitiser does not know about the host page.
- **Visual spoofing.** A hostile SVG can still draw anything inside its box (fake UI, misleading text, links to `#fragments` of the host page that scroll or navigate in-page). `<a href="#x">` is kept because the compiler emits slide links.
- **CPU/GPU exhaustion by rendering.** Huge blur radii, `feTurbulence`/`feMorphology` with extreme parameters, thousands of filtered elements, enormous `path` data or very large `width`/`height` are not limited beyond the element/attribute and `<use>` expansion caps. Expensive filter or path parameters can still freeze a tab; they cannot run script.
- **Embedded raster content.** Base64 PNG/JPEG/GIF/WebP data is checked for being well-formed base64 and the right MIME prefix only; the bytes are not decoded or scanned (image decoder bugs are the browser's concern).
- **Text content.** Text is escaped, not interpreted; no attempt is made to detect phishing text or bidi tricks inside `<text>`.
- **Fonts.** `@font-face` / `<style>` is removed, so fonts embedded in SVG output do not survive; the page supplies fonts.
- **Non-SVG consumers.** The output is meant for inline use in an HTML document or an `<img>`/Blob URL. It is not an XML-security tool (no schema validation, no canonicalisation).

## Other security-relevant behaviour

- `decodeShare` limits the fragment (512 KiB before any work), inflates with a streaming inflater that aborts as soon as output would pass **2 MiB**, then validates structure and every path with `checkProjectPath`. Sharing never includes assets or the project name.
- `importProjectZip` reads sizes from the central directory *before* inflating (per-text 2 MiB, per-asset 16 MiB, total 64 MiB, ≤ 512 entries, manifest ≤ 64 KiB) and re-checks the inflated length. It rejects traversal, absolute and drive paths, duplicates after normalisation, symlink/device/directory-with-data entries (Unix mode bits), and unsupported compression. It does not extract to disk. Note that `unzipSync` honours the central-directory size; a header that lies low is caught by the post-inflate size check and by fflate's own bounds.
- Paths follow `normalize_asset_path` in `crates/presentlib-ir/src/assets.rs`; `project.test.ts` reads that file and checks every literal in the Rust "rejected" test against the TypeScript port.
- Persistence never throws; stored records are re-validated with `validateProject` on load, so a tampered IndexedDB/localStorage entry cannot inject traversal paths.
