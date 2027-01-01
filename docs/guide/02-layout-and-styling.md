# 2. Layout and styling

This chapter covers the presentlib layout system and visual styling capabilities. You learn how to arrange elements with flexbox rows and columns, CSS grid tracks and named areas, layered stacks, and absolute positioning. It also covers sizing with `aspect-ratio`, background images, slide-size `@media` rules, theme tokens, `:root` custom properties, linear and radial gradients, borders, shadows, and rotation.

- [The layout model](#the-layout-model)
- [Flex rows, columns, and spacing](#flex-rows-columns-and-spacing)
- [Alignment and distribution](#alignment-and-distribution)
- [Grid layouts and track sizing](#grid-layouts-and-track-sizing)
- [Layering with stack and absolute positioning](#layering-with-stack-and-absolute-positioning)
- [Box model, sizing, and units](#box-model-sizing-and-units)
- [Aspect ratio, background images, and media queries](#aspect-ratio-background-images-and-media-queries)
- [Theme tokens and custom properties](#theme-tokens-and-custom-properties)
- [Visual styling and decorations](#visual-styling-and-decorations)
- [Other supported properties](#other-supported-properties)
- [Before and after: Flow layout vs. fixed coordinates](#before-and-after-flow-layout-vs-fixed-coordinates)
- [Putting it together](#putting-it-together)
- [Selectors, internal names, and specificity](#selectors-internal-names-and-specificity)
- [Ignored CSS properties and rules](#ignored-css-properties-and-rules)
- [Edge cases and considerations](#edge-cases-and-considerations)
- [See also](#see-also)

The code snippets in this chapter come from the sample deck in [`examples/guide/02-layout-and-styling/deck.html`](../../examples/guide/02-layout-and-styling/deck.html); a `…` marks lines left out. The deck shows World Bank figures on access to electricity and the internet for the World and the seven World Bank regions. [`access.js`](../../examples/guide/02-layout-and-styling/access.js) computes every number and bar from [`data/access.csv`](../../examples/guide/02-layout-and-styling/data/access.csv), and [`SOURCES.md`](../../examples/guide/02-layout-and-styling/SOURCES.md) lists the data and photo sources. Build and inspect the deck with:

```bash
presentlib lint examples/guide/02-layout-and-styling/deck.html --strict --accessibility --typography
presentlib build examples/guide/02-layout-and-styling/deck.html --strict -o layout.pptx --svg layout-preview --show-boxes
```

`lint` prints `ok: no layout warnings (8 slides)`.

---

## The layout model

In presentlib, every slide element is a rectangular box. The parent container determines how its child boxes are sized and positioned:

| Container | Flow direction / Arrangement | Default behavior |
|---|---|---|
| `<slide>`, `<column>` (`<col>`), `<box>`, `<div>`, `<card>`, `<section>` | Top to bottom | Vertical column flex container |
| `<row>` | Left to right | Horizontal row flex container |
| `<grid>` | Rows and columns | 2-dimensional grid tracks |
| `<stack>` | Overlapping layers | Children paint in document order |

Layout is computed at build time using exact font metrics and standard Flexbox and Grid algorithms. The compiler resolves every element to fixed point (`pt`) coordinates and writes native, editable PowerPoint objects into the `.pptx` file. Content never reflows or shifts when opened in different presentation viewers.

---

## Flex rows, columns, and spacing

Use `<row>` to lay out elements side-by-side, `<column>` (or `<col>`) for vertical stacks, and `<box>` for generic containers.

```mermaid
flowchart LR
  subgraph Row[Row container with gap]
    Col1[Fixed column: width 220pt]
    Col2[Flex 1 column: 1 share of remaining space]
    Col3[Flex 2 column: 2 shares of remaining space]
  end
```

### Minimal example

The first panel of slide 1 puts one fixed-width tile and two flex tiles in a row:

```css
.tile { border-radius: 6pt; padding: 10pt 12pt; gap: 2pt; }
.tile h3, .tile p { color: white; }
.tile-fixed { background: navy; }
.tile-flex  { background: primary; }
```

```html
<row gap="14pt">
  <col class="tile tile-fixed" width="220pt">
    <h3>width="220pt"</h3>
    <p>Reserved before anything else.</p>
  </col>
  <col class="tile tile-flex" flex="1">
    <h3>flex="1"</h3>
    <p>One share of what is left.</p>
  </col>
  <col class="tile tile-flex" flex="2">
    <h3>flex="2"</h3>
    <p>Two shares of what is left.</p>
  </col>
</row>
```

### How space distribution works

1. **Fixed dimensions (`width`, `height`):** Elements with explicit dimensions retain their fixed size.
2. **Flexible space (`flex`, `flex-grow`):** Elements with `flex="N"` divide the remaining container space in proportion to their numeric weights.
3. **Gap spacing (`gap`, `row-gap`, `column-gap`):** Sets the empty space between sibling items. Gaps are subtracted before flex shares are calculated.
4. **`<spacer />` element:** A dedicated empty element with `flex-grow: 1`. Placing a `<spacer />` between items pushes preceding items to the start and following items to the end:

```html
<row gap="10pt" align="center">
  <p class="code">Pinned to the left</p>
  <spacer />
  <p class="code">Pushed to the right by &lt;spacer /&gt;</p>
</row>
```

`presentlib inspect deck.html --layout` reports the three tiles as 220, 207 and 389 pt wide. The row is 844 pt wide, so 596 pt are left after the fixed tile and the two 14 pt gaps. Each flex tile keeps its 24 pt of horizontal padding, and the remaining 548 pt split one to two: 183 and 365 pt of content width.

### Wrapping with `flex-wrap`

A row keeps its children on one line unless it has `flex-wrap: wrap`. With it, an item that does not fit starts a new line, and `gap` spaces both the items and the lines:

```css
.chips { flex-wrap: wrap; gap: 6pt; }
.chip  { background: white; border: 1pt solid border; border-radius: 12pt; padding: 4pt 11pt; }
.chip p { font-size: 13pt; white-space: nowrap; }
```

```html
<row class="chips">
  <box class="chip" p-for="name in regionNames"><p>{{ name }}</p></box>
</row>
```

The seven region names wrap onto three lines in the 401 pt the panel leaves. `white-space: nowrap` keeps each name on one line inside its chip.

### Reordering with `order`

`order` moves an item within its Flexbox or Grid container without moving it in the source. The bar list on slide 1 is written in the publisher's alphabetical order, and each row's `order` is its rank:

```html
<col class="bars">
  <row class="bar-row" p-for="r in byName" style="order: {{ r.order }}">
    <p class="bar-name">{{ r.name }}</p>
    <box class="track"><box class="fill {{ r.fill }}" width="{{ r.width }}"></box></box>
    <p class="bar-value">{{ r.value }}</p>
  </row>
</col>
```

```js
// Source order stays alphabetical; CSS `order` places each row by its internet rank.
const internetRank = ranked("internet");
const byName = regions.map((r) => ({
  name: r.name, fill: r.fill, value: pct(r.internet), width: r.internet.toFixed(1) + "%",
  order: internetRank.indexOf(r) + 1,
}));
```

The slide shows North America first, at 95.6%, and Sub-Saharan Africa last, at 35.7%. Only the positions follow `order`: in the `.pptx` the shapes stay in source order, with East Asia & Pacific's row first.

![Slide 1 of the layout deck: a navy 220 pt tile and two blue flex tiles in a row, region names wrapping onto three lines as chips, and internet use by region as a bar list ranked from North America at 95.6% to Sub-Saharan Africa at 35.7%](../images/guide/02-layout-and-styling/flex-layout.png)
*Slide 1: a fixed width and two flex shares, a spacer, `flex-wrap` and `order`.*

![The same slide with layout boxes drawn: dashed outlines around every box, including the three tiles, the labels either side of the spacer, each chip and each bar row](../images/guide/02-layout-and-styling/layout-boxes.png)
*Slide 1 built with `--show-boxes`, which outlines every box the layout computed.*

---

## Alignment and distribution

Alignment controls how children sit across the cross-axis, while distribution controls spacing along the main axis.

You can set alignment with HTML presentational attributes (`align`, `justify`) or CSS properties (`align-items`, `justify-content`):

| HTML attribute | CSS property | Accepted values | Default | Axis |
|---|---|---|---|---|
| `align` | `align-items` | `start` (`flex-start`), `center`, `end` (`flex-end`), `stretch`, `baseline` | `stretch` | Cross axis |
| `align-self` | `align-self` | `start`, `center`, `end`, `stretch`, `baseline` | `auto` | Child override |
| `justify` | `justify-content` | `start` (`flex-start`), `center`, `end` (`flex-end`), `space-between`, `space-around`, `space-evenly` | `start` | Main axis |

Slide 2 shows each value. Each `align` demo is a row of three blocks, 16, 30 and 44 pt tall; with `stretch`, the blocks have no height and each fills the row:

```html
<row class="lane" align="center"><box class="blk blk-1"></box><box class="blk blk-2"></box><box class="blk blk-3"></box></row>
```

The `justify` demos come from one loop over the six values:

```html
<row class="strip" p-for="j in ['start', 'center', 'end', 'space-between', 'space-around', 'space-evenly']">
  <p class="code">justify="{{ j }}"</p>
  <row class="lane-h" justify="{{ j }}"><box class="dot"></box><box class="dot"></box><box class="dot"></box></row>
</row>
```

### Centering and distributing items

```css
.process-row {
  display: flex;
  flex-direction: row;
  align-items: center;
  justify-content: space-between;
  height: 84pt;
  background: white;
  border-radius: 6pt;
  padding: 0 16pt;
}
.process-row > shape {
  background: primary;
  color: white;
  text-align: center;
}
```

```html
<box class="process-row">
  <shape kind="rect" width="120pt" height="32pt" valign="middle">fetch_data.py</shape>
  <shape kind="rect" width="140pt" height="64pt" valign="middle">data/access.csv</shape>
  <shape kind="rect" width="120pt" height="46pt" valign="middle">deck.pptx</shape>
</box>
```

- `align-items: center` vertically aligns shapes of unequal heights along a shared centreline.
- `justify-content: space-between` puts the first shape at the start, the last at the end, and equal space between them.
- `align-items: stretch` (the default) ensures sibling cards in a row match the height of the tallest card automatically.

![Slide 2 of the layout deck: blocks of three heights aligned to the start, centre and end of a row and stretched to fill it, three teal dots in six justify-content arrangements, and three blue shapes of different heights centred and spread across a white row](../images/guide/02-layout-and-styling/alignment.png)
*Slide 2: `align` on the cross axis, `justify` on the main axis, and both at once.*

---

## Grid layouts and track sizing

The `<grid>` element creates a two-dimensional grid layout. You can configure grid tracks using the `columns` attribute or the CSS `grid-template-columns` property.

### Grid columns and spans

Slide 1 is a two-column grid. Its first panel spans both columns, and the next two fill the second row:

```html
<grid columns="2" gap="var(--gap)" flex="1">
  <box class="panel" span="2">
    <h3>One fixed width and two flex shares in a row</h3>
    …
  </box>

  <box class="panel">
    <h3>flex-wrap: wrap starts a new line when the next item does not fit</h3>
    …
  </box>

  <box class="panel">
    <h3>order ranks the rows; the source stays alphabetical</h3>
    …
  </box>
</grid>
```

### Named areas with `grid-template-areas`

Slide 3 is a dashboard. `grid-template-areas` draws the layout as rows of names, and each panel takes its place with `grid-area`. The World panel spans both rows because its name appears in both:

```css
.dashboard {
  display: grid;
  grid-template-columns: 196pt 1fr 1fr;
  grid-template-rows: 1fr 1fr;
  grid-template-areas:
    "world electricity rural"
    "world internet    without";
  gap: 12pt;
  flex: 1;
}
.world       { grid-area: world; justify-content: space-between; }
.electricity { grid-area: electricity; }
.rural       { grid-area: rural; }
.internet    { grid-area: internet; }
.without     { grid-area: without; }
```

```html
<box class="dashboard">
  <box class="panel world">
    <h3>World</h3>
    <col class="stat" p-for="s in worldStats">
      …
    </col>
  </box>

  <box class="panel electricity">
    <h3>Access to electricity, % of people, {{ E }}</h3>
    <col class="bars">
      <row class="bar-row" p-for="r in electricityBars">
        …
      </row>
    </col>
  </box>
  …
</box>
```

The order of the panels in the source does not matter; the area names place them. `flex: 1` lets the grid fill the slide below the title, and the two `1fr` rows split that height: the World panel is 196 × 412 pt, and the four chart panels are 326 × 200 pt each. Areas must be rectangles.

### Track sizes

You can define track sizing in CSS with `fr` fraction weights, fixed lengths, percentages, `min-content`, `max-content`, `repeat()`, and `minmax()`. The dashboard mixes a fixed 196 pt column with two `1fr` columns, and slide 8 uses `grid-template-rows: max-content 1fr` so the first row is as tall as its content.

- **Track weights:** `columns="2 1 1"` or `grid-template-columns: 2fr 1fr 1fr` creates three tracks where the first track is twice as wide as the others.
- **Track spans:** `span="N"` or `grid-column: span N` causes an item to span N tracks (minimum 1).
- **Track functions:** `repeat(N, tracks)` repeats track patterns N times; `minmax(min, max)` uses the maximum size for initial track allocation.
- **`auto` tracks:** An explicit `auto` track is one fraction, the same as `1fr`. Use `max-content` for a track sized to its content.
- **Automatic track count:** `grid-template-columns: repeat(auto-fit, minmax(160pt, 1fr))` fits as many columns as the available width allows, then divides spare width among occupied columns. Use `auto-fill` to reserve empty columns too. Each track on the axis must have a fixed length or percentage in at least one size bound.
- **Fallback:** An unsupported track token skips the declaration with an advisory. Columns fall back to the HTML `columns` attribute or two equal columns.

![Slide 3 of the layout deck: a tall World panel with four headline figures beside four bar-list panels for access to electricity, rural access, internet use and people without electricity, with Sub-Saharan Africa in orange and the other regions in grey](../images/guide/02-layout-and-styling/grid-layout.png)
*Slide 3: a dashboard placed with `grid-template-areas`. The title states the finding: 88% of people without electricity live in Sub-Saharan Africa.*

### Subgrids

Use `grid-template-columns: subgrid` when a grid item spans multiple columns and its children should align with those same columns. The child inherits the column gap. Its contents can contribute to the parent's intrinsic track sizes; its row sizing stays independent.

```html
<grid style="grid-template-columns: minmax(min-content, 1fr) 100pt; gap: 12pt">
  <box style="display: grid; grid-template-columns: subgrid; grid-column: 1 / 3">
    <p>Depot</p><p>Queue time</p>
  </box>
  <box style="display: grid; grid-template-columns: subgrid; grid-column: 1 / 3">
    <p>North terminal</p><p>8 minutes</p>
  </box>
</grid>
```

Column subgrids require explicit parent columns. They do not support subgrid line names, leading implicit parent columns, or horizontal padding, borders or margins on the subgrid itself. Put horizontal decoration on its children instead.

For aligned rows, use `grid-template-rows: subgrid` on a direct grid child that spans explicit parent rows. The child inherits those row sizes and the parent's row gap; its descendants contribute their intrinsic heights to the matching parent rows.

```html
<grid style="grid-template-columns: 1fr 1fr; grid-template-rows: max-content max-content max-content; row-gap: 10pt">
  <box style="display:grid; grid-template-rows:subgrid; grid-row:1 / 4; grid-column:1">
    <box style="grid-row:1"><p>Short label</p></box>
    <box style="grid-row:3"><p>A taller explanation that determines the third row</p></box>
  </box>
  <box style="grid-row:2; grid-column:2"><p>Content in the otherwise empty second row</p></box>
</grid>
```

Row subgrids require explicit parent rows; auto-repeat parent rows, leading implicit parent rows, and vertical padding, borders or margins on the subgrid itself are unsupported. Put vertical decoration on its children. Combining row and column subgrid on the same element is unsupported; mixed row and column subgrid layouts have not been verified.

---

## Layering with stack and absolute positioning

When content requires overlapping elements, badges, or precise pin overlays, use `<stack>` and `position: absolute`.

```mermaid
flowchart TD
  subgraph Stack["stack.globe: 384 x 384 pt"]
    Credit["1. .credit: absolute, right 0, bottom 0, z-index 2"]
    Photo["2. img: fills the stack"]
    PinA["3. .pin-focus: left 39%, top 31%"]
    PinB["4. .pin-mena: left 44%, top 9%"]
  end
```

### Stack containers

A `<stack>` places its children directly on top of each other. Later children in document order paint on top of earlier children. Slide 4 stacks a photograph of Earth, two pins and a photo credit:

```html
<stack class="globe">
  <box class="credit"><p>Photo: NASA/JSC, AS17-148-22727</p></box>
  <img src="assets/earth-blue-marble.png" fit="contain" alt="The Blue Marble photograph of Earth from Apollo 17, showing Africa, the Arabian Peninsula and Antarctica" />
  <row class="pin pin-focus"><box class="pin-dot"></box><box class="pin-label"><p>{{ pinned[0].name }}: {{ pinned[0].electricity }}</p></box></row>
  <row class="pin pin-mena"><box class="pin-dot"></box><box class="pin-label"><p>{{ pinned[1].name }}: {{ pinned[1].electricity }}</p></box></row>
</stack>
```

### Absolute positioning and z-index

Children of a `<stack>`, or of a container with `position: relative`, can use `position: absolute` and coordinate offsets:

```css
.globe { width: 384pt; aspect-ratio: 1 / 1; align-self: center; }
.credit {
  position: absolute;
  right: 0;
  bottom: 0;
  z-index: 2;
  background: navy;
  padding: 3pt 6pt;
  border-radius: 4pt;
}
.credit p { font-size: 8.5pt; color: white; }
.pin { position: absolute; gap: 5pt; align-items: center; }
```

```css
.pin-focus { left: 39%; top: 31%; }
.pin-mena  { left: 44%; top: 9%; }
```

The credit comes first in the source, so without `z-index` the photo would cover it. With `z-index: 2` it paints last, and the `.pptx` lists it after the picture. The pins resolve against the 384 pt stack: `left: 39%` is 150 pt from its left edge.

- **Offsets (`top`, `right`, `bottom`, `left`):** Accept absolute lengths (`pt`, `px`, `cm`, `in`) or percentages (`%`) relative to the parent box dimensions.
- **HTML shortcuts (`x`, `y`):** Writing `x="40pt"` or `y="10%"` sets `left` or `top` and automatically switches the element to `position: absolute`.
- **`z-index`:** An integer that controls the stacking order of siblings in PPTX shape trees and SVG output.
- **`opacity`:** A decimal value from `0` to `1` applied to shape fills, text, and borders.

![Slide 4 of the layout deck: the Blue Marble photograph with two pinned labels, Sub-Saharan Africa at 55.1% and Middle East and North Africa at 96.8%, a navy photo credit in the corner, and two panels of figures for the pinned regions](../images/guide/02-layout-and-styling/stack-and-layers.png)
*Slide 4: a stack with a photo, pins at percentage offsets, and a credit lifted by `z-index`.*

---

## Box model, sizing, and units

```mermaid
flowchart TD
  subgraph Margin[Margin: Outer spacing around box]
    subgraph Border[Border: Stroke style and width]
      subgraph Padding[Padding: Inset between border and content]
        Content[Content Area: Text, shapes, and nested containers]
      end
    end
  end
```

### Supported units

| Unit | Definition | Usage notes |
|---|---|---|
| `pt` | Point (1/72 inch) | Default presentation unit. Bare numbers (`14`) default to points. |
| `in` | Inches | 1 in = 72 pt |
| `cm` | Centimetres | 1 cm = 28.346 pt |
| `mm` | Millimetres | 1 mm = 2.835 pt |
| `px` | CSS reference pixel | 1 px = 0.75 pt (96 px = 1 inch = 72 pt) |
| `%` | Percentage | Allowed for sizes, offsets, `padding`, `margin`, `gap` and grid tracks. |
| `em`, `rem` | Font-relative | `em` is the element's font size (the parent's, inside `font-size`), `rem` the deck's default body font size. |
| `vw`, `vh`, `vmin`, `vmax` | Slide-relative | 1% of the slide width, height, smaller side or larger side. |
| `auto` | Automatic sizing | Sizes element based on intrinsic content or layout rules. |

`calc()`, `min()`, `max()` and `clamp()` resolve lengths, numbers and percentages, such as `calc(2em + 4pt)`. For sizes and positional offsets, mixed expressions such as `width: calc(100% - 20pt)` use the containing width or height to resolve their percentage during layout. See [CSS reference: units](../css-reference.md#units).

*Note:* Standard slide dimensions in presentlib are 960 x 540 pt for 16:9 widescreen decks, and 720 x 540 pt for 4:3 standard decks.

### Sizing and spacing properties

Every panel in the deck uses one rule. `padding` takes the vertical value first, then the horizontal one:

```css
.panel {
  background: surface;
  border-radius: var(--radius);
  padding: 12pt 14pt;
  gap: 10pt;
}
```

The bar track on slide 3 takes its width from `flex: 1` and sets only a height:

```css
.track { flex: 1; height: 8pt; background: white; border-radius: 4pt; }
```

- `padding` and `margin` accept 1 to 4 lengths or percentages following standard CSS shorthand order. `margin` also accepts `auto`.
- Per-side properties (`padding-top`, `padding-right`, `margin-bottom`, etc.) are fully supported.
- Percentages on `padding` and `margin` resolve against the width of the containing box, on all four sides, as in CSS.
- `width` and `height` take lengths, percentages or `auto`; `min-width`, `min-height`, `max-width` and `max-height` take lengths, percentages, `min-content`, `max-content` or `fit-content()`.

`fit-content(length or %)` in a min or max size clamps its argument between the content's narrowest and widest sizes:

```css
/* As wide as its words, up to 180pt. Longer text wraps at 180pt. */
.tag { max-width: fit-content(180pt); padding: 4pt 8pt; background: surface; }
```

In a column, a `.tag` with two words shrinks to their width instead of stretching across the column. A tag whose text is wider than 180 pt stops at 180 pt and wraps.

---

## Aspect ratio, background images, and media queries

Slide 5 sizes photo frames with `aspect-ratio`, fills them with `background-image`, and describes the `@media` rule that rearranges slide 8.

### `aspect-ratio`

`aspect-ratio` derives one dimension from the other. Each frame sets only a width:

```css
.ratio-16-9 { aspect-ratio: 16 / 9; }
.ratio-4-3  { aspect-ratio: 4 / 3; }
.ratio-1-1  { aspect-ratio: 1 / 1; }
```

```html
<row gap="12pt" align="start">
  <col gap="4pt" p-for="f in frames">
    <box class="photo {{ f.cls }}" width="{{ FRAME_W }}pt" alt="Sunrise over Earth's limb, photographed from the International Space Station"></box>
    <p class="code">aspect-ratio: {{ f.ratio }}</p>
    <p class="note">{{ f.height }} pt tall</p>
  </col>
</row>
```

`FRAME_W` is 150, so the frames are 84, 113 and 150 pt tall. Layout rounds box edges to whole points, so the 16:9 frame is 84 pt rather than 84.375 pt. The row has `align="start"`: an item stretched across a row takes its height from the row and ignores `aspect-ratio`. The globe on slide 4 sets `align-self: center` for the same reason.

### Background images

`background-image` fills a box with a picture. In the `.pptx` the box stays one shape with a picture fill, and `alt` on the box becomes the shape's description:

```css
.photo {
  background-image: url("assets/iss-sunrise-limb.jpg");
  background-size: cover;
  border-radius: 6pt;
}
.photo-contain { background-size: contain; background-color: navy; }
.photo-stretch { background-size: stretch; }
```

- `cover` (the default) scales the picture to fill the box and crops what is left over, using the native picture crop.
- `contain` shows the whole picture. `background-color` fills the space around it.
- `stretch` fills the box without keeping the picture's proportions.

`background-position` chooses which part of the picture a `cover` crop keeps. It takes one or two keywords (`left`, `center`, `right`, `top`, `bottom`), lengths or percentages, and defaults to `50% 50%`:

```css
.photo-low { background-position: 50% 80%; }  /* keep the horizon near the bottom of the photo */
.photo-top { background-position: top; }
```

The picture is drawn once, without tiling, and the offset needs a local image whose size presentlib can read. One gradient can also go over the picture, as in the hero on slide 8: `background: linear-gradient(...), url(...)` (see [Putting it together](#putting-it-together)).

### Slide-size `@media` rules

`@media` rules test the slide's width, height or orientation, using absolute units. This rule rearranges the grid on slide 8 when the slide is 800 pt wide or narrower:

```css
.together {
  display: grid;
  grid-template-columns: 300pt 1fr;
  grid-template-rows: max-content 1fr;
  grid-template-areas:
    "hero gap"
    "hero trend";
  gap: 12pt;
  flex: 1;
}
@media (max-width: 800pt) {
  .together {
    grid-template-columns: 1fr 1fr;
    grid-template-rows: max-content 1fr;
    grid-template-areas:
      "gap  gap"
      "hero trend";
  }
}
```

The deck is 960 pt wide, so the rule does not match: the photo fills the left column and the two charts share the right one. Change the `<deck>` line to `size="4:3"`, which is 720 pt wide, and the rule matches: the urban and rural chart spans the top of slide 8, and the photo and the trend chart share the row below. At 4:3, `lint --typography` reports nothing on slide 8. The other slides are laid out for 16:9: at 4:3, lint reports boxes that run below their containers or off the slide on slides 1, 3, 4, 5 and 7, and `--typography` reports short text that wraps on slides 1 to 6.

![Slide 5 of the layout deck: three sunrise photos 150 pt wide at 16:9, 4:3 and 1:1, the same photo at 4:3 with cover, contain and stretch, and a panel with two diagrams of slide 8 at 16:9 and 4:3](../images/guide/02-layout-and-styling/sizing-and-media.png)
*Slide 5: `aspect-ratio`, `background-size`, and what the `@media` rule changes.*

---

## Theme tokens and custom properties

presentlib provides semantic theme tokens that adapt automatically when switching deck themes (`<deck theme="default | plex | dark">`).

### Built-in theme colour tokens

The colour tokens are `background` (alias `bg`), `surface`, `text`, `muted`, `subtle`, `border`, `primary`, `primary_light`, `purple`, `navy`, `teal`, `green`, `red`, `orange` and `neutral`. Their values in each theme are listed in [CSS reference: colours and theme tokens](../css-reference.md#colours-and-theme-tokens).

Theme tokens can be written with hyphens or underscores (`primary-light` or `primary_light`).

### Declaring `:root` custom properties

Define deck-wide variables in a `:root` block. The sample deck declares its spacing, its corner radius, two colours and its fonts:

```css
:root {
  --gap: 14pt;
  --radius: 8pt;
  --focus: orange;   /* Sub-Saharan Africa, wherever it appears */
  --others: subtle;  /* every other region */
  --font-heading: "Helvetica Neue";
  --font-body: "Helvetica Neue";
}
```

`--focus` and `--others` hold theme tokens, so they become tokens too. Every bar and pin for Sub-Saharan Africa uses `focus`, and every other region uses `others`:

```css
.focus  { background: focus; }
.others { background: others; }
```

Change `--focus` once and the region changes colour on every slide.

- **Usage:** Retrieve values using `var(--name)` or with a fallback `var(--name, #000)`. Works in CSS rules, inline `style="..."`, and HTML attributes (`gap="var(--gap)"` on the deck's grids).
- **Scope:** A variable declared on another selector, such as `.hero { --radius: 0pt; }`, overrides `var(--radius)` for the matching elements and their descendants. A token made from a `:root` property keeps its `:root` value.
- **Token generation:** Any `:root` custom property with a valid colour value (such as `--focus`) also becomes a usable theme token keyword (`background: focus`).
- **Theme typography overrides:** Setting `--font-heading`, `--font-body`, or `--font-mono` overrides the deck's default theme font families.

---

## Visual styling and decorations

### Gradients

presentlib supports native linear and radial gradients that compile into vector fills in PowerPoint and `<linearGradient>` / `<radialGradient>` in SVG previews. The stops can be theme tokens:

```css
.hero-linear {
  background: linear-gradient(135deg, navy 0%, primary 100%);
  border-radius: 8pt;
  padding: 16pt;
}
.hero-radial {
  background: radial-gradient(circle at 30% 30%, teal 0%, navy 100%);
  border-radius: 8pt;
  padding: 16pt;
}
.hero-linear p, .hero-radial p { color: white; }
```

- **Linear gradients:** Accept angles (`135deg`, `45deg`), cardinal directions (`to right`, `to bottom`, `to top`, `to left`), and diagonal corner directions in either order (`to top right` or `to right top`). Corner directions account for the painted box aspect ratio in editable PowerPoint fills and SVG previews.
- **Radial gradients:** Accept shapes (`circle`, `ellipse`) and center positions (`at X% Y%`, `at center`, `at top left`).

### Borders and corners

```css
.card-bordered { border: 1pt solid border; border-radius: 8pt; }
.card-dashed   { border: 1pt dashed subtle; border-radius: 8pt; }
.card-corners  { border: 1pt solid border; border-radius: 4pt 16pt 4pt 16pt; }
```

A single side makes a rule between table rows:

```css
.table-row { border-bottom: 1pt solid border; padding: 3pt 0; gap: 8pt; }
```

- `border-style` supports `solid`, `dashed`, and `dotted`.
- Per-side borders (`border-top`, `border-right`, `border-bottom`, `border-left`) render as crisp edge rules.
- `border-radius` takes one to four lengths or percentages, so corners can differ (`border-radius: 4pt 12pt 0 20pt`). The per-corner properties, such as `border-top-left-radius`, and the elliptical `/` form also work.

### Box shadows and 2D transforms

```css
.card-shadow {
  background: white;
  border: 1pt solid border;
  border-radius: 8pt;
  box-shadow: 2pt 4pt 10pt rgba(0, 0, 0, 0.12);
  padding: 16pt;
}
.rotated-tag {
  transform: rotate(-6deg);
  background: focus;
  color: text;
  padding: 4pt 10pt;
  border-radius: 4pt;
  font-size: 10pt;
  font-weight: bold;
}
```

Rotation applies to text, shapes and pictures, and to an explicit `<group>` as a whole (see [Modern CSS](#modern-css)). The tag is a `<text>` element, and `align-self="start"` keeps it as wide as its words instead of stretching it across the card:

```html
<text class="rotated-tag" align-self="start">Sub-Saharan Africa</text>
```

- `box-shadow` uses the format `[inset] x y [blur] [colour]`. The blur defaults to `8pt` and color to `rgba(0,0,0,0.15)` when omitted. A comma-separated list can hold one outer and one `inset` shadow. A spread value must be `0`.
- `transform: rotate(<n>deg)` rotates shapes, pictures and text containers in degrees. On an explicit `<group>`, `rotate()` and a uniform `scale()` turn the whole group around its `transform-origin`, and its children stay editable. `translate()`, `scale()` and flips are also supported; [CSS reference: visual](../css-reference.md#visual) lists which objects each applies to.

![Slide 6 of the layout deck: a navy-to-blue linear gradient card with 657 million people without electricity, a teal-to-navy radial gradient card with 73.6% internet use, a white card with a drop shadow and a rotated orange tag reading Sub-Saharan Africa, and four border samples below](../images/guide/02-layout-and-styling/visual-styling.png)
*Slide 6: gradients, a shadow, a rotated tag and four border styles. Each one is a native PowerPoint fill, outline or rotation.*

The [sunrise briefing example](../../examples/guide/02-layout-and-styling/editable-paint.html) combines a diagonal gradient, `drop-shadow()` on a solid shape, and an elliptical crop on a photo. The fill, shadow, and picture mask remain editable in PowerPoint.

![Sunrise briefing with a rectangular diagonal gradient, a shadow under a white label, and an elliptical image of Earth's horizon](../images/guide/02-layout-and-styling/editable-paint.png)

The [wetland restoration briefing](../../examples/guide/02-layout-and-styling/balanced-title-picture-shadow.html) uses `text-wrap: balance` on the title and `drop-shadow()` on a transparent marker. The title, picture, crop and shadow stay editable in PowerPoint.

![Wetland restoration briefing with a three-line title and a green diamond marker casting a shadow](../images/guide/02-layout-and-styling/balanced-title-picture-shadow.png)

---

## Modern CSS

A second deck, [`modern-css.html`](../../examples/guide/02-layout-and-styling/modern-css.html), shows the same World Bank figures styled with newer CSS: imported stylesheets, cascade layers, `:has()`, container queries, auto-fit grids, logical spacing, CSS counters, a polygon clip, a gradient over a photo and a rotated group. Its stylesheet is [`modern-css/styles.css`](../../examples/guide/02-layout-and-styling/modern-css/styles.css):

```bash
presentlib lint examples/guide/02-layout-and-styling/modern-css.html --strict --accessibility --typography --fail-on-unsupported
presentlib build examples/guide/02-layout-and-styling/modern-css.html --strict -o modern-css.pptx --svg modern-css-preview
```

### Imports and cascade layers

```css
/* The layer order comes first, so it holds for the imported files too. Imports come next. */
@layer base, components;

@import "tokens.css";
@import "base.css";
```

- `@import` works in a linked stylesheet (`<link rel="stylesheet">` or `--css`), not in an inline `<style>`. The path resolves from the importing file. Imports must come before every other rule. Only a `@layer` order statement may precede them, and it sets the precedence of the layers the imported files use.
- [`base.css`](../../examples/guide/02-layout-and-styling/modern-css/base.css) wraps its rules in `@layer base`, and the deck's own rules sit in `@layer components`. A later layer wins over an earlier one whatever the specificity, and rules outside any layer win over both.
- [`tokens.css`](../../examples/guide/02-layout-and-styling/modern-css/tokens.css) declares the theme tokens and `counter-reset: figure` on `:root`.

A file you do not control, such as a vendor stylesheet, can be imported into a layer of its own. `@supports` keeps a rule only when presentlib accepts a declaration, and `revert-layer` hands a property back to the layer below:

```css
@layer vendor, deck;
@import "vendor.css" layer(vendor);   /* every rule in vendor.css is in the vendor layer */

@layer deck {
  .card { background: surface; padding: 12pt; }
  .card.plain { background: revert-layer; }   /* use vendor.css's background instead */
}

@supports (text-wrap: balance) {
  h2 { text-wrap: balance; }
}
```

- `layer(vendor)` puts the imported rules, including the file's unlayered ones, in `vendor`. A `@layer reset` block inside `vendor.css` becomes `vendor.reset`, beneath `vendor`. Important declarations reverse the layer order, as in the [specificity rules](#specificity-calculation).
- `@supports` tests declarations: `(property: value)`, combined with `not`, `and` and `or`. It asks whether presentlib supports the declaration, not a browser. Other conditions, such as `selector(...)`, print `unsupported CSS @supports condition` and the block is skipped.
- `revert-layer` works on any supported property and on custom properties. It takes the value from the previous layer that sets one; an unlayered rule reverts to the last layer. `revert` is not supported: `unsupported CSS declaration`.

### Relational selectors and container queries

```css
/* Unlayered rules beat every layer: the narrow-card size wins over .value above. */
@container card (max-width: 180pt) {
  .value { font-size: 20pt; }
}

/* A card that holds a flag is the one the slide is about. */
.card:has(.flag) { background: white; border: 1.5pt solid focus; }
```

- Every `.card` is a container (`container-type: inline-size; container-name: card`). The three World cards on slide 1 are wider than 180 pt and keep 28 pt figures. The seven region cards are narrower and drop to 20 pt. The query tests the card's laid-out width, after Grid has sized it.
- Only the Sub-Saharan Africa card contains a `<p class="flag">`, so `:has(.flag)` outlines it without a second class in the markup.

### Auto-fit tracks, logical spacing and intrinsic sizes

```css
.regions { display: grid; grid-template-columns: repeat(auto-fit, minmax(160pt, 1fr)); gap: var(--gap); }
```

```css
.chip { flex-basis: content; flex-grow: 1; min-width: min-content; padding-block: 6pt; padding-inline: 10pt;
        background: surface; border-radius: var(--radius); gap: 1pt; }
```

- The same `.regions` rule makes five columns for seven region cards and three for the three World cards. `auto-fit` collapses the tracks no card uses and gives their space to the cards; `auto-fill` would keep the empty tracks.
- Each gap chip on slide 2 starts at the width of its own text (`flex-basis: content`) and grows into the space left over. `min-width: min-content` stops it shrinking below its longest word.
- `padding-inline`, `padding-block`, `margin-inline-end` and `padding-inline-start` follow the text direction, so the same rules mirror in a right-to-left deck.
- `width: calc(50% - 6pt)` mixes a percentage and a length. The percentage resolves against the same width as `width: 50%`.

### Counters, fallback faces and pictures

```css
.figure { counter-increment: figure; gap: 6pt; }
.figure-title::before { content: "Figure " counter(figure) ". "; font-weight: bold; }
```

```css
.hero {
  background-image: linear-gradient(180deg, rgba(0, 0, 47, 0.1) 0%, navy 100%), url("../assets/iss-sunrise-limb.jpg");
  background-size: cover;
  border-radius: var(--radius);
  padding: 16pt;
  gap: 4pt;
}
```

```css
.earth { clip-path: polygon(50% 0%, 93% 25%, 93% 75%, 50% 100%, 7% 75%, 7% 25%); }
/* An explicit group turns as one editable PowerPoint group, connector included. */
.change { flex-direction: row; transform: rotate(-4deg); transform-origin: 50% 50%; gap: 24pt; align-items: center; }
```

- The figure titles number themselves 1 to 6 across the three slides, in document order, and export as editable text. `counter()` prints decimal numbers.
- `.serif` lists `"Iowan Old Style", Georgia, "Times New Roman", serif`. Presentlib uses the first face that is installed and has the glyphs, in measurement, previews and the PowerPoint runs.
- The hero box paints the photograph, then the gradient on top. In PowerPoint the two stay separate editable layers, grouped with the box. A `url()` in a stylesheet resolves from the stylesheet's folder.
- `clip-path: polygon()` cuts the Earth photo to a hexagon. PowerPoint keeps it as a picture with an editable mask.
- `.change` is a `<group>`, so `rotate(-4deg)` turns the two shapes and the connector between them as one native group, and the connector stays attached. Lint prints an advisory that the rotated group's stacking order is not isolated from the column around it; it does not change the slide.
- Text shortening with `text-overflow: ellipsis` or `line-clamp` is not in the deck: shortening text is a warning, so a deck that uses it fails `--strict`. See [Typography](../css-reference.md#typography).

`verify --native --fail-on-loss` on this deck reports no losses.

---

## Other supported properties

These are supported but not covered in detail in this chapter:

| Feature | What it does | Reference |
|---|---|---|
| `grid-auto-flow` | Fills rows or columns first (`row`, `column`, optionally `dense`). | [Layout](../css-reference.md#layout) |
| `inset` | Sets `top`, `right`, `bottom` and `left` of a positioned element in one declaration. | [Box model and position](../css-reference.md#box-model-and-position) |
| `object-fit`, `object-position` | Fits or crops an `<img>` using the native picture crop. | [Visual](../css-reference.md#visual) |
| `allow-offslide` attribute | Lets an object extend past the slide edge without a bounds warning. | [HTML reference](../html-reference.md#shapes-images-dividers-math) |
| `text-overflow: ellipsis`, `line-clamp` | Shortens fixed-width text to one or N lines, keeping the visible text editable. Shortening is reported as a warning. | [Typography](../css-reference.md#typography) |
| `text-indent` | Indents the first line of a text box or a labeled shape. | [Typography](../css-reference.md#typography) |
| `text-wrap: balance` | Evens out the lines of a two- or three-line heading. | [Typography](../css-reference.md#typography) |

`text-indent` takes a signed length or a percentage of the text box width, and is inherited:

```css
.lead { text-indent: 18pt; }
```

The first line starts 18 pt in, and the lines that wrap after it start at the left edge. PowerPoint keeps the indent as an editable paragraph setting. List items ignore it; use `hanging-indent` and `first-line-indent` there ([chapter 3](03-content.md#native-paragraph-controls)). In the SVG preview, line breaks can differ from PowerPoint's, because preview wrapping uses the full box width.

`text-wrap: balance` needs a heading that wraps to two or three lines at its width. A heading that fits on one line, or needs four, gets the warning `balanced headings must resolve to two or three lines`, which fails `--strict`.

---

## Before and after: Flow layout vs. fixed coordinates

When building presentation slides, authoring with flow layout is significantly more maintainable than hardcoding fixed coordinates. Slide 7 shows the same five findings both ways.

### Comparison

```css
.finding { background: white; border: 1pt solid border; border-radius: 6pt; padding: 8pt 10pt; }
.fixed-wrapper { position: relative; height: 282pt; }
```

```html
<col class="compare" flex="1">
  <h3>Flow layout</h3>
  <col gap="8pt">
    <box class="finding" p-for="f in findings"><p>{{ f }}</p></box>
  </col>
  …
</col>

<col class="compare" flex="1">
  <h3>Fixed coordinates</h3>
  <box class="fixed-wrapper">
    <box class="finding" style="position: absolute; left: 0; top: 0; width: 100%; height: 50pt;">
      <p>{{ findings[0] }}</p>
    </box>
    <box class="finding" style="position: absolute; left: 0; top: 58pt; width: 100%; height: 50pt;">
      <p>{{ findings[1] }}</p>
    </box>
    <box class="finding" style="position: absolute; left: 0; top: 116pt; width: 100%; height: 50pt;">
      <p>{{ findings[2] }}</p>
    </box>
    …
  </box>
  …
</col>
```

Each fixed card is 50 pt tall, room for two lines. To see the difference, append the sentence `In 2012 the region was home to 55% of the people without electricity.` to the second finding in `access.js` and rebuild with `--png`. On the left, the second card grows to three lines and the cards below it move down. On the right, the third line runs past the bottom of its card. `lint` flags the paragraph that extends below its card, `warning [slide 7 (592:13)]: <p> extends 7.6pt below the <box>`, and exits with `1` under `--strict`. Render the slide to see where it overlaps the next card.

| Task | Flow layout (`<row>`, `<col>`, `<grid>`) | Fixed coordinates (`position: absolute`) |
|---|---|---|
| **Text length changes** | Box expands naturally; subsequent items shift down automatically. | Item overflows or truncates; you must manually resize height and recalculate every downstream `top` offset. |
| **Adding a new item** | Add one `<box>` element; layout container adapts spacing and heights. | Must recalculate offsets for every existing item and verify total bounds. |
| **Changing card widths** | Adjust `width="200pt"` or `flex="2"`; siblings rebalance space. | Manually recompute `left` and `width` coordinates for every item. |
| **Template and data reuse** | Works seamlessly with data loops (`p-for`) and dynamic text. | Impractical for dynamic data due to unpredictable content lengths. |

![Slide 7 of the layout deck: five findings about electricity and internet access as flow-layout cards on the left and as fixed-position cards of equal height on the right](../images/guide/02-layout-and-styling/before-and-after.png)
*Slide 7: the same findings in flow layout and at fixed coordinates.*

---

## Putting it together

Slide 8 combines the chapter: the `.together` grid with named areas and its `@media` rule, a stack with a background photo under a gradient scrim, and two charts drawn with flex rows and absolute positions.

```css
.hero-photo {
  background: linear-gradient(to bottom, transparent 25%, navy 85%), url("assets/iss-sunrise-limb.jpg");
  background-size: cover;
  border-radius: var(--radius);
}
```

```html
<box class="together">
  <stack class="hero">
    <box class="hero-photo" alt="Sunrise over Earth's limb, photographed from the International Space Station"></box>
    <col class="hero-text">
      <p class="big">{{ heroFigure }}</p>
      <p>{{ heroText }}</p>
      <p class="source" color="white">Photo: NASA/JSC, ISS028-E-007274</p>
    </col>
  </stack>

  <box class="panel gap">
    …
  </box>

  <box class="panel trend">
    …
  </box>
</box>
```

- **The hero** stacks the photo and the text. One `background` paints the photo and, above it, a `linear-gradient(to bottom, transparent 25%, navy 85%)` scrim that darkens the lower part so white text stays readable. In PowerPoint the picture and the gradient are two editable layers, grouped with the box. `justify-content: end` puts the text at the bottom.
- **The urban and rural chart** is a dumbbell plot. Each region is a row with a white track; the two dots and the line between them are absolutely positioned at `left` percentages that `access.js` computes. Each dot is 10 pt wide, so `style="left: calc({{ r.rural }} - 5pt);"` centres it on its value. The `50` gridline label uses `top: calc(50% - 6pt)` the same way.
- **The trend chart** is a row of 25 columns, one per year from 2000 to 2024, each with `flex: 1` and a bar whose `height` is the rural access percentage. The source has no rural estimate for Sub-Saharan Africa in 2002, so that column has no bar (`p-if="c.value !== null"`), and the chart says so. The axis title is a text box rotated with `transform: rotate(-90deg)`.

![Slide 8 of the layout deck: a photo of sunrise over Earth's limb with the figure 579 million, a dumbbell chart of rural and urban access to electricity by region, and orange columns showing rural access in Sub-Saharan Africa rising from 11.7% in 2000 to 35.7% in 2024](../images/guide/02-layout-and-styling/putting-it-together.png)
*Slide 8: named grid areas, a photo under a gradient scrim, and two charts built from boxes.*

---

## Selectors, internal names, and specificity

### Supported selectors

| Selector | Pattern | Matching rule |
|---|---|---|
| Tag | `slide`, `column`, `h1`, `shape` | Matches the node name or a supported alias. |
| Universal | `*` | Matches any element. |
| Class | `.card`, `.card.wide` | Matches class attribute tokens. |
| ID | `#hero` | Matches id attribute. |
| Attribute | `[data-kind]`, `[data-kind="callout"]` | Matches attribute presence or value. |
| Pseudo-classes | `:first-child`, `:last-child`, `:nth-child(2n + 1)`, `:nth-last-child(even)` | `nth-child` takes an integer, `An+B`, `odd` or `even`, counting from 1. |
| Selector functions | `:not(.skip)`, `:is(h1, h2)`, `:where(...)` | `:where()` adds no specificity. |
| Relational | `.card:has(> img)`, `h2:has(+ p)` | Matches an element with a matching descendant, child or later sibling. |
| Generated text | `.card::before`, `.card::after` | `content` accepts quoted text, `attr(name)` or `none`. |
| Descendant | `slide .card p` | Matches any descendant child. |
| Child | `row > .card` | Matches direct child element. |
| Sibling | `.label + p`, `.label ~ p` | Matches the next sibling, or any later sibling, in source order. |
| Selector list | `h1, h2, h3` | Applies rule to multiple selectors. |
| `:root` | `:root { ... }` | Keeps custom properties and `counter-reset`/`counter-increment`. Other properties are discarded. |

The [CSS reference](../css-reference.md#selectors) lists the remaining pseudo-classes and attribute operators.

### Internal element name mapping

These tag selectors accept both names:

| HTML markup tag | CSS selectors |
|---|---|
| `<col>`, `<column>` | `col`, `column` |
| `<img>`, `<image>` | `img`, `image` |
| `<hr>`, `<divider>` | `hr`, `divider` |
| `<box>`, `<div>`, `<card>`, `<section>`, `<group>` | matched by their respective tag name |
| `<slide>` | `slide` |
| `<layout>` (in deck templates) | `layout` |
| `<slot />` | `slot` |

### Specificity calculation

Specificity is calculated as a three-part tuple `(IDs, Classes + Pseudo-classes, Tags)`. Declarations apply in order:

1. Built-in defaults for the element type.
2. Stylesheet rules without `!important` (sorted by cascade layer, then specificity, stylesheet order, rule order). Layers apply in the order `@layer` declares them, and rules outside any layer come last, so they win.
3. HTML presentational attributes.
4. Inline `style="..."` attributes.
5. Stylesheet rules with `!important`. Here the layer order reverses: the first layer wins, and unlayered rules lose.
6. Inline `style` declarations with `!important`.

---

## Ignored CSS properties and rules

presentlib implements a CSS subset designed for presentation slides. Unsupported CSS is skipped, and `lint` and `build` report most of it as an `advisory` line. Advisories do not fail `--strict`, so read them, or add `--fail-on-unsupported` to make them fail. The [CSS reference](../css-reference.md) lists what is supported, and its [compatibility table](../css-reference.md#compatibility-and-editability) shows how each feature maps to PowerPoint.

| Unsupported feature | Example | What happens / Alternative |
|---|---|---|
| Skipped at-rules and conditions | `@keyframes`, `@supports selector(:has(img))` | Advisory. Use [PowerPoint animation presets](../animations.md) instead of `@keyframes`. `@supports` with declaration conditions, `@import`, `@layer` and `@container` are supported; see [Modern CSS](#modern-css). |
| Non-slide media queries | `@media print` | Advisory. `@media` on slide width, height or orientation is supported. |
| Browser states | `:hover`, `:focus` | Advisory; the rule is skipped. `:has()` is supported. |
| Other pseudo-elements | `::first-line` | Advisory; only `::before` and `::after` are supported. |
| Mixed-unit CSS math outside sizes and offsets | `padding: calc(10% + 5pt)` | Advisory. Use a single unit for padding or move the calculation into a supported size or offset. |
| Matrix and skew transforms | `matrix()`, `skew()` | Advisory. `translate()`, `rotate()` and `scale()` are supported. |
| Outline | `outline: 2pt solid red` | Advisory. Use `border` or nested containers. |
| Shadow spread | `box-shadow: 0 2pt 4pt 3pt #000` | Advisory. Use a spread of `0` or omit it. |
| Filters, blending, and other background layers | `filter: blur(2pt)`, two `drop-shadow()` filters in one `filter`, `mix-blend-mode`, or an image placed on top of a gradient | Advisory. One `filter: drop-shadow(...)` on an opaque solid `<shape>` or a picture, and one gradient on top of one local image, are supported. |
| Browser-only properties | `float`, `overflow`, `transition`, `cursor`, `text-shadow` | Advisory. |

---

## Edge cases and considerations

1. **HTML attributes vs. CSS properties:** Attributes like `align`, `justify`, `bg`, `radius`, `line`, and `valign` are convenience shortcuts. Advanced styling like `box-shadow`, `min-width`, `display`, and `transform` must be defined in `<style>` blocks or inline `style="..."`. As attributes they have no effect. `box-shadow` and `min-width` print `CSS property 'box-shadow' on <box> is ignored as an attribute. Use a stylesheet or style="…".`, and `display` and `transform` are ignored without an advisory. A common misspelling such as `aling` prints `Unrecognized attribute 'aling' on <row>. Did you mean 'align'?`, and `layout="row"` on a `<box>` prints `'layout' on <box> is ignored. Use a container such as <row> or <column>.`
2. **Percentage padding and gaps:** Percentages on `padding` and `margin` resolve against the containing box's width, even for top and bottom. A percentage `column-gap` resolves against the container's width and a percentage `row-gap` against its height.
3. **Variable scope:** Custom properties cascade and inherit like other CSS properties, so a variable set on `.card` applies inside every card. Only `:root` variables create theme tokens and override theme fonts.
4. **Stack overlay sizing:** Elements inside a `<stack>` that are not positioned with `position: absolute` will expand to fill the stack container. Position badges and pins explicitly with `position: absolute; right: ...; top: ...;`.
5. **Stretched items and `aspect-ratio`:** In a row with the default `align="stretch"`, an item's height comes from the row, and `aspect-ratio` has no effect. Set `align="start"` on the row or `align-self` on the item.
6. **`auto` grid tracks:** `grid-template-rows: auto 1fr` gives two equal rows, because an explicit `auto` track is one fraction. Write `max-content 1fr` for a first row sized to its content.
7. **Layout inspection:** If a container does not size as expected, run `presentlib build <file> --svg <dir> --show-boxes` to inspect the bounding boxes of every rendered node, or `presentlib inspect <file> --layout` for the computed coordinates.

---

## See also

- [HTML reference](../html-reference.md) — Tag dictionary and layout containers
- [CSS reference](../css-reference.md) — Complete property index and token values
- [JavaScript and templates reference](../js-templates.md) — Dynamic data bindings and components
- [API reference](../api-reference.md) — CLI commands and flags
- Previous: [1. Getting started](01-getting-started.md)
- Next: [3. Content](03-content.md)
