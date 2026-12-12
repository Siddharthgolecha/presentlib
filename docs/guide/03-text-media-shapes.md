# 3. Text, media and shapes

This chapter covers the content primitives: text and lists, code and equations, images, vector graphics and icons, native shapes with connectors, and Mermaid diagrams. For each one it explains what ends up in the `.pptx`, because that decides how editable the result is.

- [Text and lists](#text-and-lists)
- [Code and equations](#code-and-equations)
- [Images, SVG and icons](#images-svg-and-icons)
- [Shapes and connectors](#shapes-and-connectors)
- [Diagrams](#diagrams)
- [Custom fonts](#custom-fonts)
- [Edge cases](#edge-cases)
- [See also](#see-also)

All slides below come from [`examples/guide/03-content.html`](../../examples/guide/03-content.html).

## What becomes what

| You write | PowerPoint receives |
|---|---|
| `<p>`, `<h1>`, `<ul>` | Native, editable text with paragraphs and runs |
| `<codeblock>` | Editable PowerPoint shapes with syntax-highlighted text |
| `<math>`, `<m>` | A rendered equation, written from LaTeX source |
| `<img>` | A picture, cropped and clipped as asked |
| `<svg>`, `<icon>`, `<img src="x.svg">` | A native SVG vector with a small PNG fallback for older viewers |
| `<shape>`, `<connector>` | Native shapes and connector lines |
| `<diagram>` | Native shapes and connectors, one per node and edge |

## Text and lists

```html
<p>Revenue grew <b color="green">+18%</b> in Q4<sup>1</sup>, with <i>no</i> change in cost<sub>base</sub>.</p>
<p>The <mark bg="#FFF1A8">highlighted</mark> phrase, <s>struck text</s> and <code>inline_code()</code>.</p>
<p>Jump to <a href="#Math and code">the next slide</a> or visit <a href="https://example.com/report">a link</a>.</p>

<ul marker="dash" item-gap="4pt">
  <li><b>Parse</b> HTML and CSS</li>
  <li>Lay out
    <ul><li>Flexbox</li><li>Grid</li></ul>
  </li>
</ul>
```

- Inline markup (`b i u s code mark sup sub a`) works in any text element. `color="..."` on an inline element colours that run.
- A link whose `href` starts with `#` jumps to a slide, by slide name (`#Math and code`) or by number (`#slide-3`). Anything else is an external hyperlink.
- Heading tags pick a theme text style automatically. `text-style="display"`, `title`, `lead`, `small`, `label` and others select a style on any text element. The sizes are listed in the [HTML reference](../html-reference.md#text-and-inline-markup).
- A `<ul>` inside an `<li>` is a nested level. `marker` takes `bullet`, `number`, `dash` or `none`.
- `wrap="false"` keeps a label on one line. `autofit` shrinks the font to fit its box.

A pattern worth copying is the `.card` class, a `<col>` with a surface background, border and padding, holding a heading and paragraphs. The cards in the example are set to `align="start"` on their row so each is only as tall as its content. Without that, the default `stretch` makes both fill the slide.

## Code and equations

```html
<codeblock flex="1" lang="python" title="summarize.py" line-numbers highlight="3">
  def summarize(rows):
      total = sum(r["revenue"] for r in rows)
      return {"total": total, "count": len(rows)}
</codeblock>

<math>E = mc^2</math>
<p>The slope is <m>\frac{\Delta y}{\Delta x}</m> over the interval.</p>
```

- `<codeblock>` is raw text. Write `<`, `>` and `&` directly. In the example the block is indented to match the surrounding HTML, and the render shows the code aligned to the left edge of the block with its relative indentation kept.
- `lang` selects the highlighter (`rust python javascript typescript html css json bash sql yaml toml go c cpp java`). `title` adds a header bar. `line-numbers` turns on numbering, and `highlight="2,4-6"` shades lines.
- `<pre><code class="language-python">` is an equivalent spelling.
- `<math>` is a block equation and `<m>` is inline. Both are LaTeX and both are raw text, so a backslash needs no escaping.
- The code colours follow the deck theme, and `theme="light"` or `theme="dark"` on the block overrides that.

## Images, SVG and icons

```html
<img class="avatar" src="../assets/sample.png" fit="cover" width="110pt" height="110pt" />
<img src="../assets/sample.png" fit="cover" crop="10%, 10%, 10%, 10%" width="170pt" height="110pt" />

<svg width="110pt" height="110pt" viewBox="0 0 24 24">
  <circle cx="12" cy="12" r="10" fill="#0F62FE" />
  <polygon points="10,8 16,12 10,16" fill="#ffffff" />
</svg>

<icon name="rocket" color="primary" width="40pt" height="40pt" />
```

```css
.avatar { border-radius: 999pt; }   /* at least half the shorter side: a circle */
```

- `src` is relative to the deck file. The example reuses `examples/assets/sample.png` through `../assets/`.
- `fit` is `contain` (the default), `cover` or `stretch`. `crop` is `top, right, bottom, left`.
- `border-radius` on an image clips the picture itself. A radius of at least half the shorter side gives a circle or ellipse, which is the pattern for avatars.
- Inline `<svg>` and `.svg` files stay vectors in PowerPoint 2019 and Microsoft 365. The PNG fallback is drawn by a simple rasterizer that handles basic shapes and paths. Gradients, text and filters inside an SVG are missing from the fallback only, so put essential content in plain shapes if older viewers matter.
- `<icon>` draws a built-in Lucide icon. Colour follows the text colour unless you set `color`. An unknown name renders nothing and does not warn, so check the preview.

## Shapes and connectors

```html
<row gap="40pt" align="center" justify="center" flex="1">
  <shape id="s-plan"   kind="rounded" bg="navy"    width="150pt" height="64pt">Plan</shape>
  <shape id="s-build"  kind="rounded" bg="primary" width="150pt" height="64pt">Build</shape>
  <shape id="s-review" kind="diamond" bg="purple"  width="150pt" height="90pt">Review</shape>
</row>

<connector from="#s-plan"  to="#s-build"  routing="straight" />
<connector from="#s-build" to="#s-review" routing="straight" label="approved" />
```

- Shapes come in `rect rounded ellipse circle chevron pentagon arrow triangle diamond line` and four braces. Their children are the label and take inline markup.
- A connector joins two elements by `id`. It stays attached in PowerPoint, so moving a shape moves the line. `routing` is `straight`, `elbow` or `curved`, `arrow` is `end start both none`, and `dashed` and `label` are optional.
- You can also give a connector explicit coordinates (`x1 y1 x2 y2`).

Use shapes and connectors when you need control over each element. For a flowchart that is just nodes and arrows, a `<diagram>` is less work.

## Diagrams

```html
<diagram flex="1">
  flowchart LR
    A[Author] --> B{Valid?}
    B -->|yes| C[Build]
    B -->|no| D[Fix warnings]
    D --> B
    C --> E[(deck.pptx)]
    style E fill:#0F62FE,color:#FFFFFF
</diagram>

<diagram height="260pt">
  sequenceDiagram
    participant A as Author
    participant P as presentlib
    A->>+P: deck.html
    Note over A,P: Layout and OOXML
    P-->>-A: deck.pptx
</diagram>
```

- A diagram compiles to native shapes and connectors, laid out automatically. Cycles, such as the loop back from `Fix warnings`, are routed.
- Edges are drawn as right-angled lines that route around nodes, including edges that skip a layer. Each edge leaves its own point on a node, and its label sits on the line. In PowerPoint an edge is one freeform line, not a connector glued to its nodes, so it does not follow a node you move.
- The content is raw text, so `-->` and `->>` need no escaping.
- Supported: `flowchart` or `graph` with `TD TB BT LR RL`, node shapes `[]`, `()`, `([])`, `{}`, `[()]`, `(())`, edge styles, labels, `subgraph`, `style` and `classDef`, and `sequenceDiagram` with participants, messages, activations and notes.
- Not supported: other Mermaid diagram types, `loop`, `alt` and `opt` blocks, click handlers and theming directives. A syntax problem produces a lint warning and an empty box.
- The layout is scaled to fit the element, so a large graph in a small box gets small text. Give the diagram `flex="1"` or an explicit `height`.

## Custom fonts

```css
@font-face {
  font-family: "Brand Sans";
  src: url("fonts/BrandSans-Regular.ttf");
  font-weight: normal;
  font-embed: auto;
}
```

Local `.ttf` and `.otf` files are used to measure text, so wrapping matches what PowerPoint will draw. Unless `font-embed: none`, they are also embedded in the `.pptx`. A warning is reported if the file is missing or its licence flags forbid embedding. Font files are not read in the WebAssembly build.

Without a font file, text is measured against whichever font the theme names (Helvetica Neue by default). A viewer that lacks it substitutes another font, and line breaks can shift. For a deck that must look identical everywhere, embed the font.

## Edge cases

- **Diagram scope.** Only `flowchart`, `graph` and `sequenceDiagram` are supported. Anything else gives an empty box and a warning.
- **Image paths.** `src` resolves relative to the deck file. A wrong path leaves a gap, so run `lint` and look at the preview.
- **`align` on a row.** Cards in a `row` stretch to equal height by default. Use `align="start"` when you want them to hug their content.
- **SVG fallback.** The PNG fallback covers a subset of SVG. PowerPoint 2019 and Microsoft 365 draw the vector itself.
- **Escaping.** Inside `<codeblock>`, `<math>`, `<m>`, `<svg>` and `<diagram>` write characters directly. In ordinary text only `&amp; &lt; &gt; &quot; &#39; &apos; &nbsp; &mdash; &ndash; &ge; &le;` are decoded.
- **Inline markdown does not exist.** `**bold**` prints literally. Use `<b>`.

## See also

- [HTML reference: text](../html-reference.md#text-and-inline-markup), [shapes and images](../html-reference.md#shapes-images-dividers-math), [diagrams](../html-reference.md#diagrams), [code blocks](../html-reference.md#code-blocks)
- [CSS reference: `@font-face`](../css-reference.md#font-face)
- Previous: [2. Layout and styling](02-layout-and-styling.md)
- Next: [4. Data visualization](04-data-visualization.md)
