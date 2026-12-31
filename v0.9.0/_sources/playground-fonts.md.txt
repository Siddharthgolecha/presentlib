# Web Fonts and Preview Fidelity in presentlib Playground

This document details how font resolution, WOFF2 conversion, SVG preview rendering, and PowerPoint (`.pptx`) export work together in `presentlib` and the web playground.

---

## 1. Overview & Shipped Web Fonts

The `presentlib` playground runs the full Rust compiler in WebAssembly inside the browser. Layout shaping and line breaking are executed headlessly using `cosmic-text` and `rustybuzz`.

To ensure that the browser's rendered SVG slide previews match the compiler's measured metrics down to the sub-pixel level, the playground bundles metric-compatible WOFF2 web fonts generated deterministically from vendored TrueType fonts in `crates/presentlib-fonts/fonts/`.

### Shipped Font Families (20 Faces Total)

| Family Name | Metric Compatible With | Weights | Styles | Format | Total Size (WOFF2) |
|---|---|---|---|---|---|
| **Liberation Sans** | Arial, Helvetica, Helvetica Neue | 400 (Regular), 700 (Bold) | Normal, Italic | WOFF2 | ~237 KB |
| **Liberation Serif** | Times New Roman, Times | 400 (Regular), 700 (Bold) | Normal, Italic | WOFF2 | ~221 KB |
| **Liberation Mono** | Courier New, Courier | 400 (Regular), 700 (Bold) | Normal, Italic | WOFF2 | ~199 KB |
| **Carlito** | Calibri, Calibri Light | 400 (Regular), 700 (Bold) | Normal, Italic | WOFF2 | ~345 KB |
| **Caladea** | Cambria | 400 (Regular), 700 (Bold) | Normal, Italic | WOFF2 | ~70 KB |

- **Total TTF Source Size:** 2,912,224 bytes (~2.91 MB)
- **Total WOFF2 Web Font Size:** 1,071,920 bytes (~1.07 MB, **63.2% size reduction**)
- **Build Tool:** `scripts/build-web-fonts.py` (using `fontTools.ttLib` and `brotli`)
- **OpenType Preservation:** All glyph metrics (`hmtx`, `head`, `OS/2`, `hhea`) and OpenType layout features (`GPOS`, `GSUB`, `kern`, `GDEF`) are preserved identically to match `rustybuzz` shaping.

### CSS `@font-face` & Preloading

1. **`playground/src/styles/fonts.generated.css`**:
   Declares `@font-face` rules for all 20 faces with `font-display: block`.
   - `font-display: block` avoids fallback flashes and layout jumps while web fonts load.
   - Font source URLs are emitted as `/fonts/<Name>.woff2`. In Vite development mode, these resolve to `playground/public/fonts/`. In production builds with `base: "./"`, Vite automatically rewrites absolute public-dir URLs in CSS relative to the emitted CSS file (`url(../fonts/<Name>.woff2)`), guaranteeing zero broken paths when deployed to GitHub Pages or sub-path URLs.
2. **`playground/index.html` Preloading**:
   The HTML shell includes:
   ```html
   <link rel="preload" href="./fonts/LiberationSans-Regular.woff2" as="font" type="font/woff2" crossorigin>
   <link rel="preload" href="./fonts/LiberationSans-Bold.woff2" as="font" type="font/woff2" crossorigin>
   ```
   This ensures the primary presentation typography is available immediately on first paint.

---

## 2. Licences & Distribution

The bundled web fonts are open-source fonts licensed for free redistribution and embedding:

| Family | Copyright Holders | Licence | Included File |
|---|---|---|---|
| **Liberation (Sans, Serif, Mono)** | Copyright 2012 Red Hat, Inc.; Digitized data copyright 2010 Google Corp. | SIL Open Font License 1.1 (OFL-1.1) | `LICENSES/LICENSE-Liberation.txt` |
| **Carlito** | Copyright 2013 The Carlito Project Authors | SIL Open Font License 1.1 (OFL-1.1) | `LICENSES/LICENSE-Carlito.txt` |
| **Caladea** | Copyright 2012 The Caladea Project Authors (Carolina Giovagnoli & Andrés Torresi) | SIL Open Font License 1.1 / Apache 2.0 | `LICENSES/LICENSE-Caladea.txt`, `LICENSES/LICENSE-Caladea-Apache-2.0.txt` |

The playground build outputs these license files to `playground/public/fonts/LICENSES/` alongside a top-level notice at `playground/public/fonts/LICENSES.txt`.

---

## 3. Why Liberation, Carlito, and Caladea?

Proprietary desktop fonts like *Arial*, *Helvetica Neue*, *Calibri*, *Cambria*, and *Times New Roman* cannot be redistributed in open-source libraries or browser web bundles.

- **Liberation Sans, Serif, and Mono** (developed by Red Hat / Google) provide exact metric compatibility with Arial/Helvetica, Times New Roman, and Courier New respectively.
- **Carlito** (developed by Google / Lukáš Tinkl) provides exact metric compatibility with Microsoft's default presentation font, *Calibri*.
- **Caladea** (developed by Huerta Tipográfica) provides exact metric compatibility with Microsoft's default serif font, *Cambria*.

"Metric-compatible" means every glyph has the exact same character advance width, line ascender, descender, and bounding box ratios as its proprietary counterpart.

---

## 4. Font Resolution & Alias Table

In `crates/presentlib-fonts/src/catalog.rs`, the compiler implements a deterministic fallback hierarchy for any requested `font-family` name:

1. **Installed / Bundled Face:** An exact match (case-insensitive, quotes and whitespace stripped) uses the installed face.
2. **CSS Generics:** Generic keywords map to standard bundled faces:
   - `sans-serif`, `system-ui`, `ui-sans-serif`, `-apple-system`, `blinkmacsystemfont`, `cursive`, `fantasy` $\rightarrow$ **Liberation Sans**
   - `serif`, `ui-serif` $\rightarrow$ **Liberation Serif**
   - `monospace`, `ui-monospace` $\rightarrow$ **Liberation Mono**
3. **Well-Known Aliases:**
   - **Liberation Sans:** `helvetica neue`, `helvetica`, `arial`, `arial nova`, `segoe ui`, `inter`, `roboto`, `sf pro`, `sf pro text`, `sf pro display`, `san francisco`, `verdana`, `tahoma`, `trebuchet ms`, `open sans`, `lato`, `noto sans`, `source sans pro`, `ibm plex sans`
   - **Carlito:** `calibri`, `calibri light`
   - **Caladea:** `cambria`
   - **Liberation Serif:** `times new roman`, `times`, `georgia`, `garamond`, `palatino`, `palatino linotype`, `book antiqua`, `baskerville`, `constantia`, `ibm plex serif`
   - **Liberation Mono:** `menlo`, `consolas`, `courier new`, `courier`, `monaco`, `sf mono`, `lucida console`, `cascadia code`, `cascadia mono`, `fira code`, `fira mono`, `jetbrains mono`, `source code pro`, `ibm plex mono`, `dejavu sans mono`
4. **Fallback:** Any unknown or unmapped family defaults to **Liberation Sans**.

---

## 5. Layout, SVG Preview, and PPTX Relationships

```
+---------------------------------------------------------------------------------+
|                                 Author Input                                    |
|                         font-family: "Helvetica Neue"                           |
+---------------------------------------------------------------------------------+
                                       |
                                       v
+---------------------------------------------------------------------------------+
|                         Compiler Layout (cosmic-text)                          |
|             Resolves to: Liberation Sans (metrics = Helvetica Neue)             |
|                  Calculates line wraps, box sizes, baseline offsets             |
+---------------------------------------------------------------------------------+
                       /                               \
                      /                                 \
                     v                                   v
+----------------------------------------+   +------------------------------------+
|            SVG Slide Preview           |   |            PPTX Package            |
|  CSS Stack:                            |   |  DrawingML:                        |
|  "Liberation Sans", "Helvetica Neue",  |   |  <a:latin typeface="Helvetica      |
|  sans-serif                            |   |                    Neue"/>         |
|  Renders via bundled WOFF2 web font    |   |  Uses target system's native font; |
|  with identical metrics to layout.     |   |  preserves requested typeface name.|
+----------------------------------------+   +------------------------------------+
```

### PPTX Font Embedding Specifics

- **Requested Typeface Preserved:** PPTX packages preserve the author's requested font name in `<a:latin typeface="..."/>` (e.g. `<a:latin typeface="Helvetica Neue"/>`). When opened in PowerPoint on macOS or Windows, PowerPoint renders the native system font.
- **Bundled Fonts are NOT Embedded:** The 5 bundled Liberation/Carlito/Caladea fonts are never embedded into generated `.pptx` archives (saving ~1-3 MB per presentation file).
- **User-Uploaded Fonts Embedding:** When an author loads custom fonts via CSS `@font-face`:
  - `embed` defaults to `true` (unless `font-embed: none` is set).
  - Valid `.ttf` and `.otf` font binaries are written directly into `ppt/fonts/font{N}.fntdata` with content type `application/x-fontdata` and registered in `ppt/presentation.xml` under `<p:embeddedFontLst>`.
  - **No Obfuscation:** Font bytes are written raw without XOR/DRM scrambling.
  - **Restricted License Check:** If the font's `OS/2.fsType` bit indicates restricted embedding (`0x0002`), the compiler emits a diagnostic warning because PowerPoint may refuse to load restricted fonts.

---

## 6. What PowerPoint Does if Fonts are Missing

When opening a presentation on a system where a requested font is absent (for example, opening a deck with `Helvetica Neue` or `Menlo` on Windows):

1. **Font Substitution Table:** PowerPoint consults its internal substitution table and maps missing fonts to system fallbacks (e.g., `Helvetica Neue` $\rightarrow$ `Arial`, `Menlo` $\rightarrow$ `Consolas`).
2. **Metric Differences:**
   - While `Arial` is metric-compatible with `Helvetica Neue`, `Consolas` is **not** metric-compatible with `Menlo` (different character advances and x-heights).
   - Non-metric-compatible substitutions can cause lines to wrap differently or overflow text boxes.

---

## 7. Browser Preview vs PowerPoint Rendering Differences

| Dimension | Playground SVG Preview | PowerPoint Desktop (Office) | Mitigation in presentlib |
|---|---|---|---|
| **Font Face** | Bundled WOFF2 (Liberation / Carlito / Caladea) | Local System Font (Arial / Calibri / Cambria) | Bundled faces are strictly metric-compatible with standard Office fonts. |
| **Advance Width Safety** | Browser SVG subpixel float advance | PowerPoint GDI / DirectWrite shaping | `presentlib-layout` applies `WIDTH_SAFETY_FACTOR = 1.02` (~2% safety margin) + 2.0 pt pad to text frames to absorb subtle engine rounding and prevent re-wrapping. |
| **Line-Height & Vertical Metrics** | SVG CSS line-box and baseline positioning | DrawingML line spacing (EMU) and font ascender/descender tables | Layout explicitly computes paragraph heights and inter-paragraph margins using font metrics. |
| **Kerning & Hinting** | Browser text shaping (HarfBuzz / CoreText / DirectWrite) | Office text shaping (DirectWrite / GDI) | Layout shapes with default OpenType features; safety margins buffer sub-pixel kerning deltas. |
| **Visual Effects & Filters** | SVG `<filter>`, CSS drop-shadow, linear/radial gradients | Native DrawingML shapes, bevels, 3D extrusions | Core visual effects map to native DrawingML equivalents where possible. |

---

## 8. User-Uploaded Fonts in the Playground

When custom fonts are added in the playground (via uploaded `.ttf`/`.otf` assets or markdown `@font-face` rules):

1. **In-Memory Wasm Loading:** The Wasm compiler loads font bytes into its `FontSystem` database, registering the font family for layout measurement and text shaping.
2. **Dynamic Browser FontFace:** The UI shell injects the font into the browser's `document.fonts` via `new FontFace(family, binaryUrl).load()`, allowing immediate live SVG preview.
3. **PPTX Export:** The compiler includes the font as an embedded `fontdata` part in the downloaded `.pptx` bundle (unless `font-embed: none` is configured), ensuring fidelity when the PPTX is opened on machines without the font installed.

---

## 9. Guidance for Authors

1. **Universal Families for Maximum Predictability:**
   Use standard cross-platform font families for identical rendering between the playground preview and PowerPoint desktop:
   - Sans-serif: `Calibri`, `Arial`, `Segoe UI`, `Trebuchet MS`, `Verdana`
   - Serif: `Cambria`, `Times New Roman`, `Georgia`
   - Monospace: `Courier New`, `Consolas`
2. **macOS-specific Fonts:**
   Avoid relying on `Helvetica Neue` or `Menlo` for tight multi-line layouts if your audience will open the `.pptx` on Windows, as PowerPoint's fallback substitution may alter text wrapping.
3. **Custom Brand Fonts:**
   When custom branding typography is required, declare an explicit `@font-face` rule with TrueType/OpenType files. The compiler will embed the font directly into your PPTX deck.
