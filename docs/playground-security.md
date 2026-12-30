# Playground security

The playground is a public web page that compiles text the visitor types, pastes, imports or opens
from a link. There is no server component: everything runs in the visitor's browser. This page is the
threat model, what defends against each threat, and which test backs each claim. It states what is
**not** covered as plainly as what is.

For the design overview see [Playground architecture](playground-architecture.md#security).

## What is protected

| Asset | Why it matters |
| --- | --- |
| The page's origin (`siddharthgolecha.github.io`) | Other GitHub Pages sites under the same user origin share `localStorage`, cookies and IndexedDB with the page |
| The visitor's presentation source and uploaded files | Private work; must not leave the browser unless the visitor shares it |
| The visitor's CPU and memory | A tab must stay usable after hostile input |

## Trust boundaries

```mermaid
flowchart LR
    Input["Untrusted input<br/>typed source, imported .html/.zip,<br/>share link, uploaded fonts and images"] --> Worker
    subgraph Worker["Web Worker (no DOM)"]
        Wasm["presentlib WebAssembly<br/>static compiler with resource limits"]
    end
    Worker -- "SVG strings, diagnostics, .pptx bytes" --> Sanitiser["Allow-list SVG sanitiser"]
    Sanitiser --> DOM["Page DOM (CSP-restricted)"]
```

Everything that crosses from the worker to the page is treated as untrusted, including the compiler's
own SVG. The compiler is not trusted to produce safe markup: the sanitiser is a separate layer.

## Threats and defences

### Script execution in the page (XSS)

| Vector | Defence | Evidence |
| --- | --- | --- |
| `<script>` in the deck | A separate worker runs QuickJS with only memory-backed input/output and bounded execution. Deck scripts have no browser or network APIs. | `playground/e2e/core.spec.ts` covers script isolation, data files, and recovery from a timeout. |
| Script, event handlers (`onload`, `onerror`, `onclick`), `foreignObject`, `javascript:` links in markup that reaches the SVG | The compiler's SVG goes through an allow-list sanitiser: only allow-listed elements and attributes survive, and every value is re-escaped. Removed items are reported, not silently dropped | `playground/tests/ui-lib/sanitize-svg.test.ts` (40+ hostile payloads); `e2e/security.spec.ts` "script, event handlers, external resources…" in three browsers |
| Inline script injected into the page | CSP `script-src 'self' 'wasm-unsafe-eval'`: no `'unsafe-inline'`, no `'unsafe-eval'` | `e2e/security.spec.ts` "the CSP meta tag is present…" (asserts the directives and that an injected inline `<script>` does not run) |
| Mutation XSS / namespace tricks in the sanitiser | The sanitiser parses to its own tree and serialises from allow-lists. It never hands the input string to `innerHTML` unchanged | Payload corpus in `sanitize-svg.test.ts` |
| Downloaded SVG opened directly | Downloads are the sanitised markup, so they contain no script either | `e2e/core.spec.ts` "downloads the current slide as SVG" |

### Network access and tracking

| Vector | Defence | Evidence |
| --- | --- | --- |
| External `<img src>`, CSS `url()`, `@import`, `@font-face src` in a deck | The WebAssembly build has no network and no file system. The sanitiser removes external `href` and `url()`. CSP `connect-src 'self'`, `img-src 'self' data: blob:`, `font-src 'self'`, `default-src 'none'` | `e2e/security.spec.ts` records every request during a hostile deck and asserts none left the origin |
| External relationships in corporate templates | The native package validator checks retained masters, layouts, themes, and their dependencies before preview or export. Disallowed external relationships produce an `invalid-template` error. | `crates/presentlib-wasm/src/tests.rs` |
| The page itself phoning home | No analytics, no upload path. Sharing is a URL fragment the visitor copies; fragments are not sent to servers | `e2e/app.spec.ts` "a share link round-trips … and never leaves the page" |

CSP is delivered through a `<meta>` tag because GitHub Pages cannot set response headers. A `<meta>` CSP
does not support `frame-ancestors`, `report-uri` or `sandbox`, so those protections are not available.

### Denial of service (the visitor's own tab)

| Vector | Defence | Evidence |
| --- | --- | --- |
| Huge source | 2 MiB of text per compile, enforced in Rust before parsing: `limit-exceeded` diagnostic | `e2e/security.spec.ts` "an oversized request…" |
| Deeply nested markup | Parser stops at 100 nested elements with an `html-parse` error (stack overflow in the parser or layout recursion would otherwise abort the module) | `crates/presentlib-wasm/src/tests.rs`; `e2e/security.spec.ts` "an enormous element depth…" |
| Many slides, assets, layout nodes | 200 slides, 16 MiB per asset, 64 MiB and 512 assets in total, 100 000 layout nodes | `playground/tests/wasm/wasm.test.ts` |
| Large rendered previews | 64 MiB across generated SVG slides and 8 MiB for each playback artwork response | `crates/presentlib-svg/src/lib.rs` |
| Infinite or very slow compile | Compilation runs in a worker; after 10 s the client terminates it and starts a new one, replaying assets and fonts | `e2e/core.spec.ts` "a hung worker is terminated after the timeout…" (real busy-loop in the worker) |
| WebAssembly trap | Panics abort the module; the client replaces the worker and shows `internal-panic` | `e2e/core.spec.ts` "a real wasm trap restarts the worker…" (debug build only) |
| Repeated compiles leaking memory | WebAssembly linear memory measured flat over 300 compiles | `playground/bench/bench.mjs` |
| Compression bomb in a share link | Fragment limited to 512 KiB before decoding; inflate is streamed and aborted at 2 MiB | `playground/tests/ui-lib/share.test.ts`; `e2e/app.spec.ts` "a decompression bomb…" |
| Zip bomb in a project import | Entry count, per-entry and total sizes are checked against the central directory **before** inflating; the inflated size is verified afterwards | `playground/tests/ui-lib/archive.test.ts`; `e2e/security.spec.ts` "a zip bomb is refused…" |
| Path traversal in a zip | Every entry path is validated; `..`, absolute and backslash paths are refused | `archive.test.ts`; `e2e/security.spec.ts` "a zip with a path-traversal entry…" |
| Oversized local file | The browser checks file size before reading ZIP, text, font, and asset inputs, then applies project-wide budgets before insertion. Overlapping asset changes and project replacements run in order | `playground/tests/ui-lib/dialog-import.test.ts`; `playground/tests/ui-lib/project-assets.test.ts` |
| Excessive 3D preview work | Main-thread GLB validation bounds scene depth, node visits, draw work, copied buffers, and embedded texture dimensions before decoding or rendering. Static previews skip animation decoding and release decoded textures after capture. Unsupported models keep their static poster | `playground/tests/ui/model3d-preview.test.ts`; `playground/e2e/model3d.spec.ts` |
| Malformed font or image | The font is parsed by the compiler and refused with an error if it is not a font; an unreadable image yields a diagnostic | `e2e/security.spec.ts` "a file that is not a font…", "a corrupt image asset…" |

Compilation runs off the main thread and the host terminates a compiler worker after 10 seconds. SVG parsing and animation playback also run on the main thread, where the preview size and playback limits bound the amount of artwork and animation state.

### Debug hooks

`Compiler.debugTrap()` deliberately aborts the module so the test suite can prove crash recovery
against a real trap. It exists only in a `debug-hooks` build.

- CI builds two variants. **Only the release variant (no hooks) is published.**
- `scripts/publish-playground.sh` refuses any build whose `build-info.json` lists a compiler feature.
  `scripts/test_publish_playground.py` covers it.
- The worker also refuses debug commands unless the page was opened with `?debug`, and tells the caller
  when the hook is not compiled in.
- `e2e/core.spec.ts` "the release build has no way to trap the compiler, even with ?debug" runs in the
  release variant.

### Local data

Projects are stored in the visitor's IndexedDB (with `localStorage` and memory as fallbacks) under the
page's origin. Any script on the same origin can read them. This is why the page must never execute
user-supplied script (above) and why `connect-src` is `'self'`. Other pages published under
`siddharthgolecha.github.io` share that origin's storage. This is inherent to GitHub Pages user sites and
is not mitigated by the playground; a custom domain would isolate it.

### Supply chain

- Fonts are vendored (Liberation, Carlito, Caladea; SIL OFL and Apache-2.0) and embedded in the module.
  There are no third-party requests at runtime.
- Browser dependencies include CodeMirror 6, `fflate`, Three.js, and the WASI shim. `npm audit` is not
  gated in CI today.
- The `wasm-bindgen` CLI is pinned to the version in `Cargo.lock`; the build fails on a mismatch.

## Known gaps

1. **`style-src 'unsafe-inline'`.** The compiler's SVG uses `style` attributes and CodeMirror injects
   styles. A strict style policy would need nonces, which a static `<meta>` CSP cannot supply. The
   sanitiser filters `style` attributes to a safe subset; CSS cannot execute script in current browsers,
   but this is the weakest part of the CSP.
2. **No `frame-ancestors`.** The playground can be framed by any site (clickjacking). Not mitigable with
   a `<meta>` CSP on GitHub Pages. The page holds no secrets or accounts, so the impact is low.
3. **Shared origin storage** on `github.io`, as described under Local data.
4. **Compile time, not CPU time, is limited.** The 10 s timeout is wall-clock. A hostile deck that takes
   9.9 s will use that much CPU on a core.
5. **Fuzzing is limited.** `crates/presentlib-wasm` tests and `tests/wasm/wasm.test.ts` include a small
   fuzz corpus, not a continuous fuzzer.
6. **Sanitiser review was done by tests and one independent read, not by an external audit.**
7. **Template scripts run in a separate worker.** Each expansion receives a fresh WASI instance
   with memory-backed input and output, and no preopened directories. The host fetches the engine
   binary. Project code runs exclusively in QuickJS.

## Reporting

Report a vulnerability privately through GitHub's "Report a vulnerability" on the repository's Security
tab rather than a public issue.
