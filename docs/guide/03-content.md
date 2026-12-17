# 3. Content

This chapter covers the content primitives available in presentlib: rich text, lists, syntax-highlighted code blocks, mathematical equations, images, vector graphics, icons, native shapes with dynamic connectors, Mermaid diagrams, embedded audio and video, and custom fonts. For every element, presentlib compiles HTML markup into native, editable PowerPoint objects wherever possible rather than static screenshots.

- [What becomes what](#what-becomes-what)
- [Headings, text styles, and inline markup](#headings-text-styles-and-inline-markup)
- [Lists and nested levels](#lists-and-nested-levels)
- [Code blocks and syntax highlighting](#code-blocks-and-syntax-highlighting)
- [Mathematical formulas](#mathematical-formulas)
- [Images, fitting modes, and cropping](#images-fitting-modes-and-cropping)
- [Vector graphics and icons](#vector-graphics-and-icons)
- [Native shapes and connectors](#native-shapes-and-connectors)
- [Mermaid diagrams](#mermaid-diagrams)
- [Before and after: Manual shapes vs. Mermaid diagrams](#before-and-after-manual-shapes-vs-mermaid-diagrams)
- [Embedded audio and video](#embedded-audio-and-video)
- [Custom fonts and font embedding](#custom-fonts-and-font-embedding)
- [Edge cases and important considerations](#edge-cases-and-important-considerations)
- [See also](#see-also)

All slides in this chapter come from [`examples/guide/03-content/deck.html`](../../examples/guide/03-content/deck.html) and [`examples/guide/03-content/media/deck.html`](../../examples/guide/03-content/media/deck.html).

## What becomes what

```mermaid
flowchart TD
  subgraph HTML[HTML Source Elements]
    T[Text: h1-h3, p, span, ul, ol]
    C[Code: codeblock, pre code]
    M[Math: math, m]
    I[Images and Vectors: img, svg, icon]
    S[Shapes and Flows: shape, connector, diagram]
    A[Media: audio, video]
  end

  subgraph Compiler[presentlib Compiler]
    Parser[HTML and CSS Parser] --> Layout[Box and Glyph Layout Engine]
  end

  subgraph PPTX[Native PowerPoint OpenXML]
    PT[Native Text Frames and Formatted Runs]
    PC[Syntax-Highlighted Code Shapes]
    PM[Rendered LaTeX Equation Objects]
    PI[Native Picture Shapes and asvg Vector Blips]
    PS[Native Preset Shapes and Glued Connectors]
    PA[Embedded Media Objects with Poster Frames]
  end

  T --> Parser
  C --> Parser
  M --> Parser
  I --> Parser
  S --> Parser
  A --> Parser

  Layout --> PT
  Layout --> PC
  Layout --> PM
  Layout --> PI
  Layout --> PS
  Layout --> PA
```

When presentlib builds a `.pptx` presentation, it maps each HTML element to an OpenXML construct:

| HTML Element | PowerPoint Representation | Editability |
|---|---|---|
| `<h1>`, `<h2>`, `<h3>`, `<p>`, `<span>`, `<ul>`, `<ol>` | Native text frames, paragraphs, and formatted text runs | Fully editable text |
| `<codeblock>`, `<pre><code>` | Native shapes with syntax-highlighted text runs | Fully editable code and titles |
| `<math>`, `<m>` | Native equation objects generated from LaTeX source | Rendered formula |
| `<img>`, `<image>` | Native picture shapes with crop and clip geometry | Scalable picture |
| `<svg>`, `<icon>` | Native SVG vector graphic (`asvg:svgBlip`) with PNG fallback | Vector in modern Office, raster in legacy |
| `<shape>` | Native geometric preset shapes with text labels | Fully editable shapes and labels |
| `<connector>` | Native connector lines bound to shape attachment points | Glued lines that move with shapes |
| `<diagram>` | Native shapes and connectors laid out automatically | Fully editable nodes and labels |
| `<audio>`, `<video>` | Embedded media objects with poster cards | Playable media in PowerPoint |
| `@font-face` | Embedded font data (`ppt/fonts/*.fntdata`) | Embedded typeface across machines |

## Headings, text styles, and inline markup

### Problem
Slide typography requires clear visual hierarchy, inline color accents, super/subscripts, and internal navigation links without creating dozens of manually aligned text boxes.

### Minimal example

```html
<p>Revenue grew <b color="green">+18%</b> in Q4<sup>1</sup> with <i>no</i> cost increases.</p>
```

### Full example

```html
<slide name="Text and inline formatting">
  <p class="kicker">Typography</p>
  <h1>Rich text and inline markup</h1>

  <row gap="16pt" align="start">
    <col class="card" flex="1">
      <h3>Inline formatting elements</h3>
      <p>Text supports <b>bold</b>, <i>italic</i>, <u>underline</u>, <s>strikethrough</s>, and <code>inline_code()</code>.</p>
      <p>Highlights use <mark bg="#FFF1A8">custom background colors</mark>, and metrics take <sup>superscript</sup> or <sub>subscripts</sub>.</p>
      <p>Runs support <span color="primary">theme color tokens</span> or <b color="#008060">direct hex values</b>.</p>
      <p>Jump to <a href="#Code and math">slide 3</a> or open <a href="https://example.com">external documentation</a>.</p>
    </col>

    <col class="card" flex="1">
      <h3>Text styles and slide counters</h3>
      <p text-style="lead">Lead paragraphs provide emphasis above standard body copy.</p>
      <p text-style="small">Small text works for disclaimers and secondary notes.</p>
      <p text-style="caption">Captions provide muted annotations beneath figures.</p>
      <p class="note">Slide <slide-number /> of <slide-count /> &mdash; counters update automatically.</p>
    </col>
  </row>
</slide>
```

### How it works
- **Inline markup:** `<b>`, `<strong>`, `<i>`, `<em>`, `<u>`, `<s>`, `<del>`, `<code>`, `<mark>`, `<sup>`, `<sub>`, `<small>`, `<kbd>`, `<samp>`, `<var>`, `<ins>`, `<abbr>`, `<cite>`, `<q>`, `<time>`, `<wbr>`, and `<a>` can be nested inside any text container. Block-level `<a href title>` wrapping containers or images also emits native PowerPoint hyperlinks with tooltips.
- **Semantic headings & containers:** `<h4>`–`<h6>`, `<blockquote>`, `<figure>`/`<figcaption>`, `<dl>`/`<dt>`/`<dd>`, `<header>`, `<footer>`, `<main>`, `<article>`, `<aside>`, `<nav>`, and `<address>` are supported natively, alongside HTML5 widgets (`<progress>`, `<meter>`, `<picture>`/`<source>`, `<fieldset>`/`<legend>`, and `<input type="checkbox">` / `<label>`). See [`examples/v060_features.html`](../../examples/v060_features.html).
- **Color runs:** Add `color="token"` or `style="color: #hex"` to any inline element to format specific text runs without breaking paragraph flow.
- **Text styles:** The `text-style` attribute (or `variant`) applies built-in typography presets: `display` (44pt bold), `title` (34pt bold), `h1` (28pt bold), `h2` (20pt semibold), `h3` (16pt semibold), `subtitle` (18pt muted), `lead` (16pt), `body` (14pt), `small` (12pt muted), `caption` (10.5pt muted), `label` (11pt semibold), `stat` (40pt bold), and `stat_label` (13pt muted).
- **Hyperlinks:** `href` values starting with `#` target slides by name (`#Code and math`) or 1-based index (`#slide-3`). Standard URLs create external hyperlinks.
- **Slide counters:** `<slide-number />` and `<slide-count />` emit native PowerPoint field codes that dynamically display the current slide number and deck total.
- **Fitting and wrapping:** By default, text wraps at the boundary of its container. Add `wrap="false"` to prevent line breaks, or `autofit` to automatically downscale font size when text exceeds its container bounds.

![Rich text and inline typography preview](../images/guide/03-content/rich-text.png)
*Slide preview rendered by presentlib, showing rich text runs, inline highlights, external hyperlinks, and dynamic slide counters.*

## Lists and nested levels

### Problem
Outlines, procedures, and agenda items need precise bullet styling, custom numbering, and clean indentation across nested levels.

### Minimal example

```html
<ul marker="dash" item-gap="4pt">
  <li>Parse input files</li>
  <li>Compile layout</li>
</ul>
```

### Full example

```html
<row gap="16pt" align="start">
  <col class="card" flex="1">
    <h3>Custom markers and spacing</h3>
    <ul marker="dash" item-gap="6pt">
      <li><b>Dash markers</b> with custom item spacing</li>
      <li><b>HTML parsing</b> creates native text frames</li>
      <li><b>Layout engine</b> computes exact boundaries</li>
    </ul>
    <p class="note">Marker options: <code>bullet</code>, <code>number</code>, <code>dash</code>, or <code>none</code>.</p>
  </col>

  <col class="card" flex="1">
    <h3>Ordered and nested levels</h3>
    <ol item-gap="4pt">
      <li>Compile HTML template</li>
      <li>Execute pipeline stages:
        <ul marker="bullet" item-gap="3pt">
          <li>Parse DOM and CSS cascade</li>
          <li>Measure text and layout trees</li>
        </ul>
      </li>
      <li>Package native OpenXML presentation</li>
    </ol>
  </col>
</row>
```

### How it works
- **List tags:** `<ul>`, `<ol>`, `<bullets>` (containing `<li>` elements), and definition lists (`<dl>` with `<dt>` and `<dd>`). `<ol>` supports `start`, `type` (`1`, `a`, `A`, `i`, `I`), and `reversed`, and `<li>` supports `value`.
- **Markers:** The `marker` attribute accepts `bullet` (default for `<ul>`), `number` (default for `<ol>`), `dash`, or `none`, or CSS `list-style-type` / `list-style`.
- **Spacing:** `item-gap` (or `gap`) controls vertical spacing between list items, and `indent` sets the tab stop width (default `16pt`).
- **Nesting:** Placing a `<ul>` or `<ol>` inside an `<li>` increases the outline depth and applies appropriate secondary bullet styling.

## Code blocks and syntax highlighting

### Problem
Displaying source code in technical presentations usually requires pasting formatted HTML or static screenshots that cannot be edited or adjusted later.

### Minimal example

```html
<codeblock lang="rust" line-numbers highlight="2">
  fn main() {
      println!("Hello world");
  }
</codeblock>
```

### Full example

```html
<codeblock flex="1" lang="rust" title="src/transform.rs" line-numbers highlight="3-4">
  pub fn calculate_metrics(values: &[f64]) -> Summary {
      let total: f64 = values.iter().sum();
      let mean = total / values.len() as f64;
      Summary { total, mean }
  }
</codeblock>
```

### How it works
- **Tokenizer:** presentlib includes a zero-dependency built-in syntax highlighter supporting `rust`, `python`, `javascript`, `typescript`, `html`, `css`, `json`, `bash`, `sql`, `yaml`, `toml`, `go`, `c`, `cpp`, and `java`.
- **Alternative tag:** `<pre><code class="language-rust">...</code></pre>` is fully supported as an alias for `<codeblock lang="rust">`.
- **Title header:** Adding `title="filename.rs"` renders a distinct title bar above the code block.
- **Line numbers:** Add `line-numbers` (or `line-numbers="true"`) to show right-aligned line numbers.
- **Line highlighting:** `highlight="3-4"` (or comma-separated `highlight="1,3-5"`) applies a subtle highlight tint behind key lines.
- **Theme control:** `theme="light"` or `theme="dark"` overrides the inherited deck theme colors for code syntax.
- **Raw text parsing:** Code blocks are parsed as raw text. Characters such as `<`, `>`, and `&` do not require entity escaping. Initial indentation matching surrounding HTML is automatically stripped while preserving relative indentation.

## Mathematical formulas

### Problem
Mathematical formulas need to render crisply at any presentation scale with standard LaTeX syntax.

### Minimal example

```html
<math>E = mc^2</math>
```

### Full example

```html
<col class="card" flex="1" gap="10pt">
  <h3>Equations from LaTeX</h3>
  <p class="note">Display equation block:</p>
  <math>\sigma = \sqrt{\frac{1}{N} \sum_{i=1}^{N} (x_i - \mu)^2}</math>
  <p>Inline formula: calculate <m>E = mc^2</m> or slope <m>\frac{\Delta y}{\Delta x}</m> directly within body text.</p>
</col>
```

### How it works
- **Display math:** `<math>` renders a standalone, centered equation block.
- **Inline math:** `<m>` renders mathematical expressions inline within running paragraph text.
- **Raw text parsing:** Mathematical content is parsed as raw text, so backslashes (such as `\frac` or `\sum`) do not require double escaping.

![Code blocks and mathematical formulas preview](../images/guide/03-content/code-and-math.png)
*Slide preview rendered by presentlib, showing syntax-highlighted Rust code with line numbers alongside LaTeX display equations.*

## Images, fitting modes, and cropping

### Problem
Slide layouts often require images to fill specific dimensions, crop out unnecessary margins, or display as circular portraits without preprocessing image files in external graphic software.

### Minimal example

```html
<img src="assets/sample.png" fit="cover" width="120pt" height="120pt" />
```

### Full example

```html
<row gap="16pt" flex="1" align="center">
  <col class="card" flex="1" align="center">
    <img class="avatar" src="assets/sample.png" fit="cover" width="100pt" height="100pt" />
    <p class="note"><code>border-radius: 999pt</code></p>
  </col>

  <col class="card" flex="1" align="center">
    <img class="rounded-pic" src="assets/sample.png" fit="cover" crop="10%, 10%, 10%, 10%" width="140pt" height="100pt" />
    <p class="note"><code>crop="10%, 10%, 10%, 10%"</code></p>
  </col>
</row>
```

```css
.avatar      { border-radius: 999pt; }
.rounded-pic { border-radius: 12pt; }
```

### How it works
- **Source resolution:** `src` resolves relative to the deck file location. Supported formats include PNG, JPEG, WebP, and SVG.
- **Fitting modes:**
  - `fit="contain"` (default): Scales the image to fit entirely within the box while preserving aspect ratio.
  - `fit="cover"`: Scales the image to fill the entire box, clipping overflowing edges.
  - `fit="stretch"`: Stretches the image directly to the box width and height.
- **Cropping:** `crop="top, right, bottom, left"` accepts percentage or fractional values (for example `crop="10%, 10%, 10%, 10%"`) to slice inwards from image edges before applying layout fitting.
- **Border radius:** CSS `border-radius` on `<img>` clips the picture shape itself. Setting `border-radius: 999pt` (or any radius greater than or equal to half the shorter side) clips the image to a perfect circle or ellipse.

## Vector graphics and icons

### Problem
Logos, icons, and custom vector diagrams must stay sharp when projected on high-resolution displays and when exported to PDF.

### Minimal example

```html
<icon name="rocket" color="primary" width="32pt" height="32pt" />
```

### Full example

```html
<row gap="16pt" flex="1" align="center">
  <col class="card" flex="1" align="center">
    <svg width="100pt" height="100pt" viewBox="0 0 24 24">
      <circle cx="12" cy="12" r="10" fill="#0F62FE" />
      <polygon points="10,8 16,12 10,16" fill="#ffffff" />
    </svg>
    <p class="note">Native SVG vector</p>
  </col>

  <col class="card" flex="1" align="center">
    <row gap="12pt">
      <icon name="rocket" color="primary" width="36pt" height="36pt" />
      <icon name="check-circle" color="green" width="36pt" height="36pt" />
      <icon name="bar-chart-2" color="purple" width="36pt" height="36pt" />
    </row>
    <p class="note">Lucide icon glyphs</p>
  </col>
</row>
```

### How it works
- **Inline SVG:** `<svg>` elements are packaged directly into the presentation bundle under `ppt/media/*.svg` and linked via `asvg:svgBlip`. Microsoft 365 and PowerPoint 2019 render the vector cleanly at any zoom level.
- **SVG raster fallback:** For legacy viewers that do not support embedded SVG blips, presentlib generates an automated PNG fallback using a built-in rasterizer supporting paths, polylines, polygons, rectangles, circles, and lines, with group styles and transforms.
- **Built-in icons:** `<icon>` provides access to roughly 80 built-in Lucide vector icons (such as `rocket`, `check-circle`, `bar-chart-2`, `server`, `database`, `shield`, `user`, `settings`).
- **Icon styling:** Icons inherit the current text color by default or accept explicit `color`, `stroke-width` (default `2`), `width`, and `height`. Hyphens and underscores in icon names are interchangeable.

![Images and vector graphics preview](../images/guide/03-content/images-and-vectors.png)
*Slide preview rendered by presentlib, illustrating image cropping, rounded avatar masks, inline SVG vector graphics, and icon glyphs.*

## Native shapes and connectors

### Problem
Diagrams built from manual cards or flowchart boxes need connector lines that remain glued to target shapes when edited or moved in PowerPoint.

### Minimal example

```html
<shape id="step1" kind="rounded" bg="primary" width="120pt" height="50pt">Step 1</shape>
<shape id="step2" kind="rounded" bg="navy" width="120pt" height="50pt">Step 2</shape>
<connector from="#step1" to="#step2" routing="straight" />
```

### Full example

```html
<row gap="30pt" align="center" justify="center" flex="1">
  <shape id="step-plan"   kind="rounded" bg="navy"    class="step-box" width="140pt" height="60pt">1. Plan</shape>
  <shape id="step-build"  kind="rounded" bg="primary" class="step-box" width="140pt" height="60pt">2. Build</shape>
  <shape id="step-verify" kind="diamond" bg="purple"  class="step-box" width="140pt" height="80pt">3. Verify</shape>
  <shape id="step-deploy" kind="ellipse" bg="teal"    class="step-box" width="140pt" height="60pt">4. Deploy</shape>
</row>

<connector from="#step-plan"   to="#step-build"  routing="straight" />
<connector from="#step-build"  to="#step-verify" routing="straight" />
<connector from="#step-verify" to="#step-deploy" routing="straight" label="passed" />
```

### How it works
- **Shape kinds:** The `kind` attribute (alias `shape`) supports `rect` (default), `rounded`, `ellipse`, `circle`, `chevron`, `pentagon`, `arrow`, `triangle`, `diamond`, `line`, `brace-left`, `brace-right`, `brace-up`, and `brace-down`.
- **Shape styling:** Style shapes with `bg` (fill color or gradient), `color` (label color), `line` (border width and color), `radius`, `text-align`, and `valign`. Shape text supports full inline formatting.
- **Connectors:** `<connector />` joins shapes by element ID (`from="#id" to="#id"`). Cardinal attachments on supported shape types (rectangles, rounded rectangles, ellipses, diamonds, text boxes, and container boxes) link to native PowerPoint connection sites. If you move a shape in PowerPoint, attached connector lines follow automatically.
- **Routing and arrows:** `routing` accepts `straight`, `elbow` (or `bent`), or `curved`. `arrow` accepts `end` (default), `start`, `both`, or `none`. Use `dashed` for dotted lines and `label="text"` to place a midpoint text label on the line.

![Native geometric shapes and connectors preview](../images/guide/03-content/shapes-and-connectors.png)
*Slide preview rendered by presentlib, showing native geometric shapes with labels linked by dynamic straight connectors.*

## Mermaid diagrams

### Problem
Hand-coding shapes and connectors for large flowcharts or sequence diagrams becomes tedious when nodes and branching logic change frequently.

### Minimal example

```html
<diagram height="180pt">
  flowchart LR
    A[Start] --> B(Process) --> C{Decision}
    C -->|Yes| D[(Database)]
</diagram>
```

### Full example

```html
<row gap="16pt" flex="1">
  <col class="card" flex="1">
    <diagram flex="1">
      flowchart LR
        In[Input HTML] --> Parser{Valid?}
        Parser -->|yes| Layout[Layout Engine]
        Parser -->|no| Warn[Lint Warning]
        Layout --> Out[(Deck PPTX)]
        style Out fill:#0F62FE,color:#FFFFFF
    </diagram>
  </col>

  <col class="card" flex="1">
    <diagram flex="1">
      sequenceDiagram
        participant User as Author
        participant CLI as presentlib
        User->>+CLI: build deck.html
        Note over CLI: Parse & Layout
        CLI-->>-User: output.pptx
    </diagram>
  </col>
</row>
```

### How it works
- **Compiler architecture:** `<diagram>` compiles a supported Mermaid subset directly into native PowerPoint shapes and connector lines at build time without requiring external browser runtimes or CLI tools.
- **Flowchart syntax (`flowchart` or `graph`):**
  - **Directions:** `TD`, `TB`, `BT`, `LR`, `RL`.
  - **Node shapes:** `A[Rectangle]`, `A(Rounded)`, `A([Pill])`, `A{Diamond}`, `A[(Database cylinder)]`, `A((Circle))`.
  - **Edges:** `-->` (arrow), `---` (line), `-.->` (dashed arrow), `==>` (thick arrow), `<-->` (bidirectional).
  - **Labels & chaining:** `A -->|label| B`, `A & B --> C` (fan-in/fan-out), and chained edges `A --> B --> C`.
  - **Subgraphs & styling:** `subgraph Title ... end`, inline `style A fill:#hex,stroke:#hex,color:#hex`, `classDef`, and `class`.
- **Sequence diagram syntax (`sequenceDiagram`):**
  - Participants and actors: `participant A as Name`, `actor User`.
  - Messages: `->>` (solid arrow), `-->>` (dashed arrow), `->`, `-->`.
  - Activation markers: `+` and `-` on message targets (e.g. `User->>+CLI: request` and `CLI-->>-User: response`).
  - Notes: `Note right of A: text`, `Note left of A: text`, `Note over A,B: text`.
- **Auto-scaling:** The diagram layout engine scales the generated diagram to fit the element box. Give the diagram `flex="1"` or an explicit `height`.

![Mermaid flowchart and sequence diagram preview](../images/guide/03-content/mermaid-diagrams.png)
*Slide preview rendered by presentlib, demonstrating declarative Mermaid flowchart and sequence diagrams compiled to native slide objects.*

## Before and after: Manual shapes vs. Mermaid diagrams

Both manual shape composition and automated Mermaid diagrams have distinct advantages depending on whether you need pixel-level control or rapid declarative authoring.

### Comparison

```html
<row gap="16pt" flex="1">
  <!-- Manual Approach -->
  <col class="card" flex="1">
    <h3>Manual: &lt;shape&gt; + &lt;connector&gt;</h3>
    <p class="note">Precise geometric placement with custom shape kinds and styling:</p>
    <row gap="20pt" align="center" justify="center" flex="1">
      <shape id="node-a" kind="rounded" bg="navy" class="step-box" width="110pt" height="48pt">Ingest</shape>
      <shape id="node-b" kind="rounded" bg="primary" class="step-box" width="110pt" height="48pt">Process</shape>
      <shape id="node-c" kind="ellipse" bg="teal" class="step-box" width="110pt" height="48pt">Store</shape>
    </row>
    <connector from="#node-a" to="#node-b" routing="straight" />
    <connector from="#node-b" to="#node-c" routing="straight" />
  </col>

  <!-- Automated Mermaid Approach -->
  <col class="card" flex="1">
    <h3>Automated: &lt;diagram&gt;</h3>
    <p class="note">Declarative graph text with automatic layout and edge routing:</p>
    <diagram flex="1">
      flowchart LR
        A[Ingest] --> B[Process]
        B --> C[(Store)]
        style C fill:#009D9A,color:#FFFFFF
    </diagram>
  </col>
</row>
```

| Criteria | Manual Shapes & Connectors (`<shape>` + `<connector>`) | Automated Diagrams (`<diagram>`) |
|---|---|---|
| **Authoring speed** | Manual alignment using Flexbox or Grid containers | Fast, declarative ASCII syntax |
| **Edge routing** | Explicit endpoints and attachment anchors | Automated cycle detection and obstacle routing |
| **PowerPoint behavior** | Connectors stay glued when shapes are moved | Nodes are editable shapes; routes are preserved vector paths |
| **Best suited for** | Custom step cards, UI mockups, tailored architecture diagrams | Process flows, state machines, sequence lifelines, decision trees |

![Manual shapes versus Mermaid diagram preview](../images/guide/03-content/manual-vs-mermaid.png)
*Slide preview rendered by presentlib, comparing manual shape and connector authoring against an automated declarative Mermaid diagram.*

## Embedded audio and video

### Problem
Presentations for asynchronous review or multimedia briefings require embedded audio recordings or video demonstrations that travel inside the single `.pptx` file.

### Full example

```html
<slide name="Audio check" padding="40pt" gap="16pt">
  <h1>Embedded audio player</h1>
  <p>Audio files are embedded directly in the PowerPoint presentation file.</p>
  <col class="card" width="400pt">
    <h3>System sound check</h3>
    <p class="note">Press play to verify speaker output before presenting:</p>
    <audio src="test-tone.wav" width="320pt" height="56pt" />
  </col>
  <notes>Verify audio levels with the test tone before beginning the presentation.</notes>
</slide>
```

### How to run the media example

Generate the sample tone with Python and compile the media presentation:

```bash
work=$(mktemp -d)
cp examples/guide/03-content/media/deck.html "$work/deck.html"
python3 examples/guide/03-content/media/make-tone.py "$work/test-tone.wav"
presentlib lint "$work/deck.html" --strict
presentlib build "$work/deck.html" --strict -o "$work/sound-check.pptx" --svg "$work/preview"
```

### How it works
- **Media embedding:** `<video>` and `<audio>` copy the source media file directly into the `.pptx` bundle. Supported formats include `.mp4`, `.webm`, `.mov`, `.mp3`, `.wav`, `.m4a`, and `.ogg`.
- **Playback attributes:**
  - `poster="image.png"`: Sets the placeholder preview image before playback starts. If omitted, presentlib generates a dark card with a play icon.
  - `autoplay`: Starts media automatically when the slide is displayed during a slide show.
  - `loop`: Loops media continuously.
  - `muted`: Mutes audio track by default.
- **Dimensions:** Default dimensions are 320x180pt for video and 260x56pt for audio.
- **Preview rendering:** In SVG previews, media elements render as styled poster cards with a centered play glyph.

## Custom fonts and font embedding

### Problem
Decks shared across different operating systems often experience broken text wrapping and awkward font substitutions when required brand fonts are missing on the viewing machine.

### Minimal example

```css
@font-face {
  font-family: "Brand Sans";
  src: url("fonts/BrandSans-Regular.ttf");
  font-weight: normal;
  font-style: normal;
  font-embed: auto;
}
```

### How it works
- **True layout measurement:** When an `@font-face` rule references a local `.ttf` or `.otf` file, presentlib's layout engine parses the actual font binary to calculate exact glyph metrics and line wrapping at build time.
- **Font embedding in PPTX:** Unless `font-embed: none` is specified, presentlib embeds font data into the presentation package (`ppt/fonts/*.fntdata` and `<p:embeddedFontLst>`). PowerPoint on any machine uses the embedded font without requiring manual font installation.
- **SVG embedding:** In SVG previews, custom fonts are inlined as base64 data URIs so previews render identically in all browsers.

## Edge cases and important considerations

- **Mermaid syntax errors become lint warnings:** If a `<diagram>` contains invalid syntax or unsupported directives (such as `classDiagram`, `erDiagram`, or `loop`/`alt` blocks), presentlib emits a lint warning and renders an empty placeholder box rather than crashing the build.
- **Image border-radius clipping:** `border-radius` on `<img>` clips the picture raster geometry. To create a circular profile avatar, set `border-radius: 999pt` on a square image.
- **Missing fonts and fallback metrics:** If an `@font-face` path cannot be resolved or font embedding is prohibited by the font's OS/2 `fsType` flag, presentlib issues a warning and falls back to theme system font metrics (e.g. Helvetica Neue or IBM Plex Sans).
- **Escaping rules and raw text blocks:**
  - Inside `<codeblock>`, `<math>`, `<m>`, `<svg>`, and `<diagram>`, text is parsed as raw character data. Characters like `<`, `>`, `&`, and `\` must be written directly without escaping.
  - In normal text paragraphs and headings, standard XML entities (`&amp;`, `&lt;`, `&gt;`, `&quot;`, `&#39;`, `&apos;`, `&nbsp;`, `&mdash;`, `&ndash;`, `&ge;`, `&le;`) are decoded.
  - Inline markdown (such as `**bold**` or `*italic*`) is not parsed; use standard HTML tags (`<b>`, `<i>`).
- **Connector attachment sites:** `<connector from="#a" to="#b">` connects to cardinal points on rectangles, rounded rectangles, ellipses, diamonds, text boxes, and container boxes. Attempting to attach connectors to non-standard shapes (such as chevrons or braces) triggers a lint warning.
- **SVG PNG fallback limitations:** Complex SVG features like gradients, embedded text, and CSS filter effects are preserved in the native SVG vector blip for modern viewers, but are omitted from the legacy PNG fallback image.

## See also

- [HTML Reference](../html-reference.md): comprehensive attribute listings for [text](../html-reference.md#text-and-inline-markup), [shapes and images](../html-reference.md#shapes-images-dividers-math), [vector graphics](../html-reference.md#vector-graphics-icons-and-media), [diagrams](../html-reference.md#diagrams), and [code blocks](../html-reference.md#code-blocks).
- [CSS Reference](../css-reference.md): supported properties, units, theme tokens, and [`@font-face`](../css-reference.md#font-face).
- [Diagram Providers](../diagram-providers.md): configuring external diagram engines (draw.io, Mermaid CLI, custom providers).
- [API Reference](../api-reference.md): CLI commands, flags, and build options.
- Previous: [2. Layout and styling](02-layout-and-styling.md)
- Next: [4. Data visualization](04-data-visualization.md)
