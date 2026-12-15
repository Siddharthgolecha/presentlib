# 7. Templates and reuse

This chapter covers how to build upon existing presentation assets. You can inherit themes, slide masters, and layouts from corporate PowerPoint `.pptx` or `.potx` files, bind elements to template placeholders, encapsulate reusable slide chrome with `<layout>` and `<slot />`, reuse approved slides directly from external decks, and decompile existing presentations back into editable HTML and CSS.

- [Corporate templates](#corporate-templates)
- [Placeholders](#placeholders)
- [Reusable HTML layouts](#reusable-html-layouts)
- [Slide reuse](#slide-reuse)
- [Decompiling PowerPoint presentations](#decompiling-powerpoint-presentations)
- [Edge cases and considerations](#edge-cases-and-considerations)
- [See also](#see-also)

The diagram shows how a template reaches the slides. The template supplies a theme and layouts, each layout has placeholders (slots), and a slide picks a layout and binds its elements to those placeholders.

```mermaid
flowchart LR
  T[Template .pptx or .potx] --> Th[Theme colors and fonts]
  T --> M[Slide masters]
  M --> L1[Layout: Title Slide]
  M --> L2[Layout: Content]
  L1 --> P1[title and subTitle placeholders]
  L2 --> P2[title and body placeholders]
  P1 --> S1[Slide with layout Title Slide]
  P2 --> S2[Slide with layout Content]
  Th --> S1
  Th --> S2
```

The layout names in the diagram are examples. A real template has its own layout names, which a slide selects with `layout="..."`.

## Corporate templates

When building presentations for an organization, you often need to adhere to an existing corporate identity: exact color palettes, approved typography, logo placements, and predefined master layouts. Rather than recreating these styles manually in CSS, presentlib can ingest an existing `.pptx` or `.potx` template.

### Attaching a template

Attach a template using the `template` attribute on `<deck>`, or via the `--template` flag on the command line:

```html
<!doctype html>
<deck title="Regional Q3 Executive Briefing" template="corporate-template.pptx">
  <slide layout="Blank" padding="60pt 80pt">
    <h1>Regional Q3 Briefing</h1>
    <p>EMEA Performance and Governance Update</p>
  </slide>
</deck>
```

You can also pass the template at build time:

```bash
presentlib build deck.html --template corporate-template.pptx -o output.pptx --strict
```

The `--template` command-line argument takes precedence over the `template` attribute in the HTML source.

### What is inherited

When a template is loaded, presentlib extracts and applies the following visual and structural systems:

| Asset | Inherited behavior | Override mechanism |
|---|---|---|
| **Theme colors** | Extracted from `ppt/theme/theme1.xml` and mapped to color tokens (`--primary`, `--muted`, `--surface`, etc.). | Setting `theme="..."` on `<deck>` overrides template colors. |
| **Fonts** | Extracted from the template's theme major (heading) and minor (body) font declarations. | CSS font declarations (such as `font-family` or `@font-face`). |
| **Slide masters and layouts** | Slide masters, layout shapes, logos, and background graphics are copied into the output package. | Selecting specific layouts via `<slide layout="...">`. |
| **Media assets** | Embedded images, vectors, and branding artwork referenced by masters are preserved. | Retained automatically. |
| **Slide size** | The template's slide width and height (typically 16:9 or 4:3) become the deck's default dimensions. | Setting `size="WxH"` on `<deck>` overrides template size. |

### Selecting template layouts

To use a layout from the corporate template, specify its name in the `layout` attribute on `<slide>`:

```html
<slide name="Executive Title" layout="Title Slide" padding="60pt 80pt" justify="center" gap="18pt">
  <h1 placeholder="title">Regional Q3 Briefing</h1>
  <p placeholder="subTitle">EMEA Performance and Governance Update</p>
</slide>
```

Use a layout name from your template. This example assumes the template has a `Title Slide` layout with title and subtitle placeholders.

Layout lookup is case-insensitive. presentlib resolves layout names using these rules:

1. Exact match against the layout's internal name (defined in `p:cSld name="..."`).
2. Match against the layout part file stem (for example, `slideLayout1` matching `ppt/slideLayouts/slideLayout1.xml`).
3. If no layout is specified on the slide, presentlib looks for a layout named `Title and Content`.
4. If `Title and Content` is not found, presentlib uses the first layout in the template.

If a slide names a layout that does not exist in the template, lint and build emit a warning and fall back to the default template layout.

## Placeholders

Corporate templates define layout placeholders—designated bounding boxes for titles, subtitles, body copy, tables, and images. Binding elements to placeholders positions them within the template's native geometry and marks them as native PowerPoint placeholders.

### Placeholder types and binding

Add a `placeholder` attribute to a compatible HTML element. The slide must select a PowerPoint layout that defines the named placeholder.

```html
<slide layout="Title and Content" padding="48pt 60pt" gap="20pt">
  <h1 placeholder="title">EMEA Performance Summary</h1>
  <box placeholder="body" flex="1">
    <p>Revenue expanded by 28.4% across enterprise accounts.</p>
  </box>
</slide>
```

presentlib supports the standard placeholder types and alias fallbacks:

| Placeholder attribute | Target placeholder type | Fallback / Aliases |
|---|---|---|
| `placeholder="title"` | Primary slide title (`title`) | Falls back to centered title (`ctrTitle`). |
| `placeholder="subTitle"` | Subtitle (`subTitle`) | Falls back to body (`body`) on title layouts. |
| `placeholder="body"` | Body text container (`body`) | Falls back to object (`obj`) or placeholder with `idx="1"`. |
| `placeholder="pic"` | Picture placeholder (`pic`) | Binds an `<img>` or `<box>` to the picture area. |
| `placeholder="tbl"` | Table placeholder (`tbl`) | Binds a `<table>` to the designated table area. |
| `placeholder="idx:N"` | Explicit index (e.g. `idx:1`, `idx:2`, or `1`) | Matches `<p:ph idx="N" />` exactly. |

Elements without a `placeholder` attribute participate in normal Flexbox or Grid layout around the placed elements.

### Inspecting template structure

Use `presentlib inspect` to examine the parsed document intermediate representation, verify template inheritance, and check resolved layout structures:

```bash
presentlib inspect deck.html
```

To inspect how an external template applies without modifying the HTML source:

```bash
presentlib inspect deck.html --template corporate-template.pptx --layout
```

The `--layout` flag dumps the resolved `LayoutTree` as JSON, showing the exact point coordinates and computed bounds for each node.

## Reusable HTML layouts

When authoring decks without a corporate `.pptx` template, you can define shared slide layouts directly in HTML using `<layout>` and `<slot />`. This lets you create reusable page chrome—such as headers, category banners, footers, and background panels—once at the deck level.

### Defining layouts with `<slot />`

Declare `<layout name="...">` inside `<deck>`. The `<slot />` tag marks where each slide's unique content will be injected:

```html
<!doctype html>
<deck title="Platform Architecture Review" theme="plex" size="16:9">
  <!-- Define reusable layout with chrome -->
  <layout name="branded-content">
    <box layout="column" flex="1" padding="36pt 48pt" gap="16pt">
      <!-- Fixed Header -->
      <box layout="row" justify="space-between" align-items="center" border-bottom="1pt solid #cbd5e1" padding-bottom="10pt">
        <p style="font-size: 12pt; font-weight: bold; color: var(--primary);">PLATFORM ARCHITECTURE REVIEW</p>
        <p style="font-size: 11pt; color: var(--muted);">Confidential</p>
      </box>

      <!-- Content Slot -->
      <slot flex="1" />

      <!-- Fixed Footer -->
      <box layout="row" justify="space-between" align-items="center" border-top="1pt solid #e2e8f0" padding-top="8pt">
        <p style="font-size: 10pt; color: var(--muted);">Core Infrastructure Group</p>
        <p style="font-size: 10pt; color: var(--muted);">Slide <slide-number /> / <slide-count /></p>
      </box>
    </box>
  </layout>

  <!-- Slide applying the layout -->
  <slide name="Service Mesh" layout="branded-content" gap="14pt">
    <h2>Service Mesh Latency</h2>
    <p>P99 latency decreased following protocol buffers migration.</p>
  </slide>
</deck>
```

Key rules for `<layout>` and `<slot />`:

- **Slot expansion:** A `<slot />` defaults to `flex="1"`, expanding to fill the container's available space unless given an explicit `width`, `height`, or `flex` property.
- **Single active slot:** Only the first `<slot />` in a layout receives slide content. Subsequent slots are ignored.
- **Backdrop layouts:** A `<layout>` without a `<slot />` acts as a static background layer drawn behind the slide.
- **CSS styling:** The root element of a layout is matched by the `layout` CSS selector (not `slide`). Style slot boxes using the `slot` selector.

### Before and after: manual repetition vs `<layout>`

Consider a presentation where every slide requires an engineering header and footer.

#### Before: repeating chrome across slides

```html
<!-- Slide 1 -->
<slide padding="36pt 48pt">
  <box layout="row" justify="space-between" border-bottom="1pt solid #cbd5e1">
    <p>ENGINEERING REVIEW</p><p>Confidential</p>
  </box>
  <h2>Service Mesh Latency</h2>
  <p>P99 latency dropped by 18ms.</p>
  <box layout="row" justify="space-between" border-top="1pt solid #e2e8f0">
    <p>Core Infra</p><p><slide-number /> / <slide-count /></p>
  </box>
</slide>

<!-- Slide 2 -->
<slide padding="36pt 48pt">
  <box layout="row" justify="space-between" border-bottom="1pt solid #cbd5e1">
    <p>ENGINEERING REVIEW</p><p>Confidential</p>
  </box>
  <h2>Cluster Utilization</h2>
  <p>Memory headroom stabilized above 35%.</p>
  <box layout="row" justify="space-between" border-top="1pt solid #e2e8f0">
    <p>Core Infra</p><p><slide-number /> / <slide-count /></p>
  </box>
</slide>
```

#### After: single `<layout>` definition

```html
<layout name="branded-content">
  <box layout="column" flex="1" padding="36pt 48pt" gap="16pt">
    <box layout="row" justify="space-between" border-bottom="1pt solid #cbd5e1">
      <p>ENGINEERING REVIEW</p><p>Confidential</p>
    </box>
    <slot flex="1" />
    <box layout="row" justify="space-between" border-top="1pt solid #e2e8f0">
      <p>Core Infra</p><p><slide-number /> / <slide-count /></p>
    </box>
  </box>
</layout>

<slide layout="branded-content">
  <h2>Service Mesh Latency</h2>
  <p>P99 latency dropped by 18ms.</p>
</slide>

<slide layout="branded-content">
  <h2>Cluster Utilization</h2>
  <p>Memory headroom stabilized above 35%.</p>
</slide>
```

Changes to header styling, border rules, or metadata placement now require editing only one `<layout>` block.

![Preview of a slide that uses a deck-level layout with a fixed header and footer around a content slot](../images/guide/07-templates-and-reuse/layout-slide.png)

*A slide from `layouts.html` rendered through the `branded-content` layout: the layout's header text above, the slide's own content in the slot, and the layout's footer with the slide number below. This is a preview rendered by presentlib, not a PowerPoint screenshot.*

### Template and layout exclusivity

A deck cannot combine deck-level `<layout>` tags with an active corporate `.pptx` template. Corporate templates use native PowerPoint slide masters and layouts, whereas `<layout>` defines an internal HTML-based layout hierarchy.

If a deck references an HTML `<layout>` while a `template` is active, the build halts with an error:

```text
warning [slide 1 (15:3)]: HTML layout 'custom-frame' cannot be used with a corporate template
error: HTML layout 'custom-frame' cannot be used with a corporate template
```

When working with corporate templates, use the template's native layouts (such as `layout="Blank"` or `layout="Title Slide"`) rather than defining HTML `<layout>` tags.

## Slide reuse

In corporate environments, certain slides must be included verbatim from previously certified presentations—for example, legal disclaimers, compliance policies, or executive sign-offs.

presentlib supports direct slide reuse via the `pptx` and `slide-number` attributes on `<slide>`.

### Importing an approved slide

```html
<!doctype html>
<deck title="Regional Q3 Executive Briefing" template="corporate-template.pptx">
  <slide name="Executive Title" layout="Blank" padding="60pt 80pt">
    <h1 placeholder="title">Regional Q3 Briefing</h1>
  </slide>

  <!-- Reused slide from certified policy presentation -->
  <slide name="Mandatory Governance"
         pptx="corporate-template.pptx"
         slide-number="3"
         preview="template-svg/slide-3.svg" />
</deck>
```

### Requirements for reused slides

1. **Local `.pptx` source:** The `pptx` attribute must reference a valid, accessible `.pptx` file.
2. **Positive slide index:** The `slide-number` attribute is 1-based and must be a positive integer matching a slide in the source deck.
3. **Empty element:** A reused `<slide>` must be empty (self-closing or containing only whitespace). Placing HTML child nodes inside a reused slide produces a parse error: `error: a reused slide must be empty`.
4. **Preview asset:** When exporting directly or running preview tools, the `preview` attribute must point to a readable SVG, PNG, JPEG, or WebP image representing the imported slide.

## Decompiling PowerPoint presentations

presentlib includes a built-in decompiler that translates existing `.pptx` presentations into clean HTML, CSS, and asset files. This allows teams to migrate legacy PowerPoint decks into version-controlled presentlib projects.

The decompile, edit and rebuild loop:

```mermaid
flowchart LR
  A[Existing .pptx] -->|presentlib decompile| B[deck.html and styles.css]
  B --> C[Edit HTML and CSS]
  C -->|presentlib build --strict| D[New .pptx]
  B -->|--verify-roundtrip| E[Report: text retention and position drift]
  D --> F[Review preview]
  F --> C
```

### Decompile command and options

Run `presentlib decompile` against any `.pptx` file:

```bash
presentlib decompile presentation.pptx -o decompiled/ --verify-roundtrip --report report.json
```

Available command options:

| Flag | Purpose | Default |
|---|---|---|
| `-o, --output <DIR>` | Target project directory for decompiled files. | `<input-stem>-decompiled` |
| `--split-slides` | Emits each slide as a standalone file in `slides/slide-NN.html` referenced via `<include>`. | Single `deck.html` file |
| `--exact` | Uses pure absolute positioning (`position: absolute; x: ...; y: ...`), skipping layout inference. | Semantic flex/grid layout |
| `--exact-overrides` | Emits semantic flex/grid HTML plus an `exact-overrides.css` layer for pixel-level positioning overrides. | Off |
| `--report <PATH>` | Writes a structured JSON fidelity and warning report. | None |
| `--verify-roundtrip` | Automatically recompiles the generated deck and verifies text retention and coordinate drift. | Off |
| `--strict` | Fails with non-zero exit code if unsupported OOXML features are encountered. | Off |

### Real decompile workflow and output

Running `decompile` with `--verify-roundtrip` on the generated corporate template produces the following output:

```text
$ presentlib decompile corporate-template.pptx -o decompiled --verify-roundtrip --report decompile-report.json
decompiled corporate-template.pptx -> decompiled (3 slides, 960x540pt in 148.1ms)
  elements: 9 text, 1 shapes, 0 images, 0 tables, 0 charts, 0 groups (0 transitions, 0 animations)
  round-trip: OK (3 slides, 10576 bytes .pptx, 100.0% text retention, 0.8pt mean drift, 0 layout warnings)
  wrote report: decompile-report.json

Next steps:
  presentlib dev decompiled/deck.html
  presentlib build decompiled/deck.html
```

The resulting `decompile-report.json` records element counts, text retention percentages, and coordinate drift:

```json
{
  "slide_count": 3,
  "slide_size_pt": [960.0, 540.0],
  "stats": {
    "text_boxes": 9,
    "shapes": 1,
    "images": 0,
    "tables": 0,
    "charts": 0,
    "smartart": 0,
    "groups": 0,
    "transitions": 0,
    "animations": 0
  },
  "warnings": [],
  "roundtrip": {
    "compile_ok": true,
    "error": null,
    "original_slides": 3,
    "recompiled_slides": 3,
    "recompiled_pptx_bytes": 10576,
    "layout_warnings": [],
    "overall_text_retention_pct": 100.0,
    "overall_mean_pos_drift_pt": 0.76666665
  }
}
```

### Round-trip rounding limits

PowerPoint stores geometry internally in English Metric Units (EMU, where `1 pt = 12,700 EMU`) and font sizes in hundredths of a point (`pt * 100`).

When decompiling OOXML into floating-point CSS lengths and recompiling back into EMU coordinates, slight floating-point rounding is normal. The decompiler's `--verify-roundtrip` check reports `mean_pos_drift_pt`, which measures average coordinate variance across recompiled nodes. Clean decks typically achieve `100.0%` text retention and sub-point mean position drift (`< 1.0pt`).

## Complete example: template generation, consumption, and reuse

The companion directory [`07-templates-and-reuse/`](../../examples/guide/07-templates-and-reuse) provides a complete, executable workflow.

No template `.pptx` is stored in the repository, because `.pptx` files are build output. Generate `corporate-template.pptx` first (step 1, or run [`build.sh`](../../examples/guide/07-templates-and-reuse/build.sh) in step 3). Building `deck.html` before the template exists fails, because its `template` attribute and its reused slide both point at that file.

### 1. Template source deck

The source deck supplies the theme and the approved policy slide. Its generated `Blank` layout has no native placeholders. The source and consuming decks use their HTML layout to position content. [Template source](../../examples/guide/07-templates-and-reuse/template-source.html)

```html
<!doctype html>
<deck title="Acme Corporate Master Template" theme="plex" size="16:9">
  <slide name="Title" layout="column" padding="60pt 80pt" justify="center" gap="18pt">
    <h1 style="font-size: 38pt; font-weight: bold; color: primary;">Acme Corporation</h1>
    <p style="font-size: 20pt; color: muted;">Global Operations and Strategy Review</p>
  </slide>

  <slide name="Standard Content" layout="column" padding="48pt 60pt" gap="20pt">
    <h1 style="font-size: 28pt; font-weight: bold; color: primary;">Operating Model</h1>
    <box flex="1" layout="column" gap="14pt">
      <p style="font-size: 16pt;">Core delivery principles across distributed teams:</p>
      <ul>
        <li>Standardize data interfaces and reporting schemas.</li>
        <li>Automate verification in continuous integration pipelines.</li>
        <li>Maintain consistent branding through shared slide templates.</li>
      </ul>
    </box>
  </slide>

  <slide name="Approved Policy" layout="column" padding="48pt 60pt" gap="20pt">
    <h1 style="font-size: 28pt; font-weight: bold; color: primary;">Data Governance Policy</h1>
    <box flex="1" layout="column" gap="12pt">
      <p style="font-size: 15pt; line-height: 1.5;">This approved slide defines mandatory baseline requirements for all external client reporting.</p>
    </box>
    <notes>Verified by Corporate Compliance.</notes>
  </slide>
</deck>
```

Compile the template to `.pptx` and generate SVG previews:

```bash
presentlib build template-source.html --strict -o corporate-template.pptx --svg template-svg
```

![Preview of the Standard Content slide from the template source deck, with a title, an intro line, and three bullets](../images/guide/07-templates-and-reuse/template-source-content.png)

*The `Standard Content` slide of `template-source.html`, one of the three slides that become the template. This is a preview rendered by presentlib, not a PowerPoint screenshot. The consuming deck's slides are not previewed here because they need the generated `corporate-template.pptx`, and the preview does not draw template artwork reliably (see [chapter 10](10-cookbook.md#scenario-3-branded-deck-on-a-template)).*

### 2. Consuming deck with slide reuse

[`deck.html`](../../examples/guide/07-templates-and-reuse/deck.html) inherits the template and imports the approved policy slide:

```html
<!doctype html>
<deck title="Regional Q3 Executive Briefing" template="corporate-template.pptx">
  <slide name="Executive Title" layout="Blank" padding="60pt 80pt" justify="center" gap="18pt">
    <h1 style="font-size: 36pt; font-weight: bold; color: primary;">Regional Q3 Briefing</h1>
    <p style="font-size: 18pt; color: muted;">EMEA Performance and Governance Update</p>
  </slide>

  <slide name="Regional Highlights" layout="Blank" padding="48pt 60pt" gap="20pt">
    <h1 style="font-size: 28pt; font-weight: bold; color: primary;">EMEA Performance Summary</h1>
    <grid columns="2" gap="20pt" flex="1">
      <box bg="surface" padding="20pt" border="1pt solid #cbd5e1" border-radius="4pt" gap="10pt">
        <p style="font-size: 13pt; font-weight: bold; color: muted;">REVENUE GROWTH</p>
        <p style="font-size: 32pt; font-weight: bold; color: primary;">+28.4%</p>
        <p style="font-size: 13pt; color: muted;">Exceeded quarterly regional target across enterprise accounts.</p>
      </box>
      <box bg="surface" padding="20pt" border="1pt solid #cbd5e1" border-radius="4pt" gap="10pt">
        <p style="font-size: 13pt; font-weight: bold; color: muted;">RETENTION RATE</p>
        <p style="font-size: 32pt; font-weight: bold; color: primary;">99.2%</p>
        <p style="font-size: 13pt; color: muted;">Net revenue retention sustained across key banking partners.</p>
      </box>
    </grid>
    <notes>Highlight EMEA expansion drivers and customer renewal metrics.</notes>
  </slide>

  <slide name="Mandatory Governance" pptx="corporate-template.pptx" slide-number="3"
         preview="template-svg/slide-3.svg" />
</deck>
```

Compile and validate:

```bash
presentlib lint deck.html --strict
presentlib build deck.html --strict -o deck.pptx --svg deck-svg
```

### 3. Automated build script

Run [`build.sh`](../../examples/guide/07-templates-and-reuse/build.sh) to execute the complete pipeline:

```bash
./examples/guide/07-templates-and-reuse/build.sh
```

## Edge cases and considerations

- **Relative template paths:** File paths supplied to `template="..."` or `pptx="..."` resolve relative to the deck HTML file.
- **Template and layout exclusivity:** Never combine `<layout>` definitions with a `template` attribute. Use template layouts when working with `.pptx` templates.
- **Empty reused slides:** A `<slide pptx="...">` tag must not contain child markup. Any child text or elements trigger a parse error.
- **Preview required for direct export:** Reused slides require a valid `preview` attribute pointing to an existing image file (SVG, PNG, JPEG, WebP) when compiling with `--svg`, `--png`, `--pdf`, or running Studio.
- **WebAssembly limitations:** Browser-based WebAssembly builds have no file system access and cannot load external `.pptx` templates or reused slides. WebAssembly decks should use standard HTML layouts, inline styles, or embedded CSS.

## See also

- [HTML Reference: Document Structure and Templates](../html-reference.md#document-structure)
- [HTML Reference: Template and Layout Attributes](../html-reference.md#templates)
- [CSS Reference: Layout and Slot Selectors](../css-reference.md#selectors)
- [Command line reference: build, inspect and decompile](../api-reference.md#command-line)
- [Integration: Multi-file Decks and Components](08-integration.md)
