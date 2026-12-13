# 2. Layout and styling

This chapter covers the presentlib layout system and visual styling capabilities. You learn how to arrange elements with flexbox rows and columns, CSS grid tracks, layered stacks, and absolute positioning. It also covers theme tokens, `:root` custom properties, linear and radial gradients, borders, shadows, and transforms.

- [The layout model](#the-layout-model)
- [Flex rows, columns, and spacing](#flex-rows-columns-and-spacing)
- [Alignment and distribution](#alignment-and-distribution)
- [Grid layouts and track sizing](#grid-layouts-and-track-sizing)
- [Layering with stack and absolute positioning](#layering-with-stack-and-absolute-positioning)
- [Box model, sizing, and units](#box-model-sizing-and-units)
- [Theme tokens and custom properties](#theme-tokens-and-custom-properties)
- [Visual styling and decorations](#visual-styling-and-decorations)
- [Before and after: Flow layout vs. fixed coordinates](#before-and-after-flow-layout-vs-fixed-coordinates)
- [Selectors, internal names, and specificity](#selectors-internal-names-and-specificity)
- [Ignored CSS properties and rules](#ignored-css-properties-and-rules)
- [Edge cases and considerations](#edge-cases-and-considerations)
- [See also](#see-also)

All code snippets in this chapter are taken from the runnable sample deck in [`examples/guide/02-layout-and-styling/deck.html`](../../examples/guide/02-layout-and-styling/deck.html). Build and inspect the deck with:

```bash
presentlib lint examples/guide/02-layout-and-styling/deck.html --strict
presentlib build examples/guide/02-layout-and-styling/deck.html --strict -o /tmp/ch02-layout.pptx --svg /tmp/ch02-svg --show-boxes
```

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

```html
<row gap="14pt" flex="1">
  <col class="tile-fixed" width="220pt">
    <h3>Fixed Width</h3>
    <p>Explicit 220pt reserved first.</p>
  </col>
  <col class="tile-flex" flex="1">
    <h3>flex: 1</h3>
    <p>Takes 1 share of leftover space.</p>
  </col>
  <col class="tile-flex" flex="2">
    <h3>flex: 2</h3>
    <p>Takes 2 proportional shares.</p>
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
  <text class="note">Pinned to left boundary</text>
  <spacer />
  <text class="note">Pushed to right boundary via &lt;spacer /&gt;</text>
</row>
```

![Flex containers and spacing preview](../images/guide/02-layout-and-styling/flex-layout.png)
*Slide preview rendered by presentlib, showing fixed width and proportional flex columns alongside spacer element distribution.*

![Flex layout with bounding boxes preview](../images/guide/02-layout-and-styling/layout-boxes.png)
*Slide preview rendered by presentlib with layout bounding boxes enabled, illustrating computed box model boundaries.*

---

## Alignment and distribution

Alignment controls how children sit across the cross-axis, while distribution controls spacing along the main axis.

You can set alignment with HTML presentational attributes (`align`, `justify`) or CSS properties (`align-items`, `justify-content`):

| HTML attribute | CSS property | Accepted values | Default | Axis |
|---|---|---|---|---|
| `align` | `align-items` | `start` (`flex-start`), `center`, `end` (`flex-end`), `stretch`, `baseline` | `stretch` | Cross axis |
| `align-self` | `align-self` | `start`, `center`, `end`, `stretch`, `baseline` | `auto` | Child override |
| `justify` | `justify-content` | `start` (`flex-start`), `center`, `end` (`flex-end`), `space-between`, `space-around`, `space-evenly` | `start` | Main axis |

### Centering and distributing items

```html
<style>
  .process-row {
    display: flex;
    flex-direction: row;
    align-items: center;
    justify-content: space-between;
    height: 60pt;
    background: surface;
    border-radius: 6pt;
    padding: 0 16pt;
  }
</style>

<box class="process-row">
  <shape kind="rect" width="80pt" height="36pt" valign="middle">Plan</shape>
  <shape kind="rect" width="110pt" height="48pt" valign="middle">Develop</shape>
  <shape kind="rect" width="90pt" height="40pt" valign="middle">Deliver</shape>
</box>
```

- `align-items: center` vertically aligns shapes of unequal heights along a shared centreline.
- `justify-content: space-between` distributes shapes evenly across the available horizontal width.
- `align-items: stretch` (the default) ensures sibling cards in a row match the height of the tallest card automatically.

![Alignment and distribution preview](../images/guide/02-layout-and-styling/alignment.png)
*Slide preview rendered by presentlib, demonstrating cross-axis alignment and main-axis justify-content spacing.*

---

## Grid layouts and track sizing

The `<grid>` element creates a two-dimensional grid layout. You can configure grid tracks using the `columns` attribute or the CSS `grid-template-columns` property.

```mermaid
flowchart TD
  subgraph Grid[2D Grid Container with gap]
    subgraph Row1[Row 1]
      K1[KPI Card 1: span 2 tracks]
      K2[KPI Card 2: 1 track]
      K3[KPI Card 3: 1 track]
    end
    subgraph Row2[Row 2]
      K4[Full-width Summary Card: span 4 tracks]
    end
  end
```

### Grid columns and track definitions

```html
<!-- Four equal columns -->
<grid columns="4" gap="12pt" flex="1">
  <box class="kpi" span="2">
    <p class="note">Total Revenue (span="2")</p>
    <p class="kpi-num">$14.2M</p>
  </box>
  <box class="kpi">
    <p class="note">Active Accounts</p>
    <p class="kpi-num">2,450</p>
  </box>
  <box class="kpi">
    <p class="note">Retention Rate</p>
    <p class="kpi-num">98.4%</p>
  </box>
  <box class="kpi" span="4">
    <p class="note">span="4" spans the entire four-column width across the second row.</p>
  </box>
</grid>
```

### Advanced CSS grid tracks

You can define track sizing in CSS with `fr` fraction weights, fixed lengths, percentages, `repeat()`, and `minmax()`:

```css
.grid-advanced {
  display: grid;
  grid-template-columns: repeat(2, 1fr) minmax(120pt, 200pt);
  gap: 12pt;
}
```

```html
<box class="grid-advanced" height="85pt">
  <box class="card" justify="center"><h3>Track 1 (1fr)</h3></box>
  <box class="card" justify="center"><h3>Track 2 (1fr)</h3></box>
  <box class="card" justify="center"><h3>minmax(120pt, 200pt)</h3></box>
</box>
```

- **Track weights:** `columns="2 1 1"` or `grid-template-columns: 2fr 1fr 1fr` creates three tracks where the first track is twice as wide as the others.
- **Track spans:** `span="N"` or `grid-column: span N` causes an item to span N tracks (minimum 1).
- **Track functions:** `repeat(N, tracks)` repeats track patterns N times; `minmax(min, max)` uses the maximum size for initial track allocation.
- **Fallback:** If an unsupported track token is provided (such as `auto-fill` or `max-content`), the declaration is ignored and the layout falls back to the HTML `columns` attribute, or 2 equal columns.

![Grid layout preview](../images/guide/02-layout-and-styling/grid-layout.png)
*Slide preview rendered by presentlib, showing four-column KPI metrics with spanning items and minmax tracks.*

---

## Layering with stack and absolute positioning

When content requires overlapping elements, badges, or precise pin overlays, use `<stack>` and `position: absolute`.

```mermaid
flowchart TD
  subgraph Stack[Stack: overlapping layers in document order]
    Layer1[Base Layer: Hero Banner background]
    Layer2[Foreground Layer: Featured Badge Pill]
  end
  subgraph Canvas[Relative Canvas: absolute coordinate offsets]
    PinA[Pin A: left 8% top 16%]
    PinB[Pin B: right 12% top 22%]
    PinC[Pin C: left 32% top 58% z-index 2]
  end
```

### Stack containers

A `<stack>` places its children directly on top of each other. Later children in document order paint on top of earlier children:

```html
<stack>
  <box class="hero-banner" justify="center" gap="8pt">
    <h2 color="white">Hero Banner Layer</h2>
    <p color="white">Base container fills stack area.</p>
  </box>
  <text class="badge-pill" wrap="false">FEATURED</text>
</stack>
```

### Absolute positioning and z-index

Set `position: relative` on a parent canvas container and `position: absolute` on children to place items using coordinate offsets:

```css
.canvas-board {
  position: relative;
  flex: 1;
  background: surface;
  border: 1pt dashed border;
  border-radius: 8pt;
}

.pin {
  position: absolute;
  background: var(--accent);
  color: white;
  font-size: 11pt;
  padding: 6pt 10pt;
  border-radius: 4pt;
}

.pin-top-left   { left: 8%; top: 16%; }
.pin-top-right  { right: 12%; top: 22%; }
.pin-foreground { left: 32%; top: 58%; z-index: 2; background: var(--accent-purple); }

.overlay-backdrop {
  position: absolute;
  left: 28%;
  top: 50%;
  width: 36%;
  height: 38%;
  background: primary;
  opacity: 0.25;
  border-radius: 6pt;
  z-index: 1;
}
```

```html
<box class="canvas-board">
  <text class="pin pin-top-left" wrap="false">Pin A (8%, 16%)</text>
  <text class="pin pin-top-right" wrap="false">Pin B (Right: 12%)</text>
  <box class="overlay-backdrop"></box>
  <text class="pin pin-foreground" wrap="false">Pin C (z-index: 2)</text>
</box>
```

- **Offsets (`top`, `right`, `bottom`, `left`):** Accept absolute lengths (`pt`, `px`, `cm`, `in`) or percentages (`%`) relative to the parent box dimensions.
- **HTML shortcuts (`x`, `y`):** Writing `x="40pt"` or `y="10%"` sets `left` or `top` and automatically switches the element to `position: absolute`.
- **`z-index`:** An integer that controls the stacking order of siblings in PPTX shape trees and SVG output.
- **`opacity`:** A decimal value from `0` to `1` applied to shape fills, text, and borders.

![Stack and absolute layering preview](../images/guide/02-layout-and-styling/stack-and-layers.png)
*Slide preview rendered by presentlib, showing layered stack cards and absolutely positioned pins with z-index stacking.*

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
| `%` | Percentage | Allowed for `width`, `height`, `min-*`, `max-*`, `top`, `right`, `bottom`, `left`. |
| `auto` | Automatic sizing | Sizes element based on intrinsic content or layout rules. |

*Note:* Standard slide dimensions in presentlib are 960 x 540 pt for 16:9 widescreen decks, and 720 x 540 pt for 4:3 standard decks.

### Sizing and spacing properties

```css
.card {
  width: 300pt;
  min-height: 120pt;
  max-width: 100%;
  padding: 16pt 20pt;       /* vertical horizontal */
  margin: 10pt 0 14pt 0;    /* top right bottom left */
}
```

- `padding` and `margin` accept 1 to 4 absolute length values following standard CSS shorthand order.
- Per-side properties (`padding-top`, `padding-right`, `margin-bottom`, etc.) are fully supported.
- Percentages are **not** accepted for `padding`, `margin`, or `gap`.

---

## Theme tokens and custom properties

presentlib provides semantic theme tokens that adapt automatically when switching deck themes (`<deck theme="default | plex | dark">`).

### Built-in theme colour tokens

| Token | `default` / `plex` | `dark` | Description |
|---|---|---|---|
| `background` (`bg`) | `#FFFFFF` | `#161616` | Slide canvas background |
| `surface` | `#F4F4F4` | `#262626` | Card and panel backgrounds |
| `text` | `#161616` | `#F4F4F4` | Primary body text |
| `muted` | `#525252` | `#C6C6C6` | Secondary labels and notes |
| `subtle` | `#8D8D8D` | `#8D8D8D` | Placeholder and tertiary text |
| `border` | `#E0E0E0` | `#393939` | Dividers and box borders |
| `primary` | `#0F62FE` | `#4589FF` | Primary accent blue |
| `primary_light` | `#70A1FF` | `#A6C8FF` | Light tint accent |
| `purple` | `#A56EFF` | `#A56EFF` | Accent purple |
| `navy` | `#002D5C` | `#0043CE` | Deep blue |
| `teal` | `#009D9A` | `#08BDBA` | Teal / cyan |
| `green` | `#198038` | `#42BE65` | Success green |
| `red` | `#FA4D56` | `#FA4D56` | Danger / error red |
| `orange` | `#FF832B` | `#FF832B` | Warning orange |
| `neutral` | `#DCDCDC` | `#8D8D8D` | Neutral gray |

Theme tokens can be written with hyphens or underscores (`primary-light` or `primary_light`).

### Declaring `:root` custom properties

Define variables within a `:root` block:

```css
:root {
  --accent: #0F62FE;
  --accent-purple: #8A3FFC;
  --accent-teal: #009D9A;
  --font-heading: "Helvetica Neue";
  --font-body: "Helvetica Neue";
  --font-mono: "Menlo";
}
```

- **Usage:** Retrieve values using `var(--name)` or with a fallback `var(--name, #000)`. Works in CSS rules, inline `style="..."`, and HTML attributes (`color="var(--accent)"`).
- **Token generation:** Any custom property with a valid colour value (such as `--accent`) also becomes a usable theme token keyword (`color="accent"`).
- **Theme typography overrides:** Setting `--font-heading`, `--font-body`, or `--font-mono` overrides the deck's default theme font families.

---

## Visual styling and decorations

### Gradients

presentlib supports native linear and radial gradients that compile into vector fills in PowerPoint and `<linearGradient>` / `<radialGradient>` in SVG previews:

```css
/* Linear gradient with angle */
.hero-linear {
  background: linear-gradient(135deg, #0F62FE 0%, #8A3FFC 100%);
  color: white;
  border-radius: 8pt;
  padding: 16pt;
}

/* Radial gradient with focal center */
.hero-radial {
  background: radial-gradient(circle at 30% 30%, #3b82f6 0%, #0f62fe 60%, #002d9c 100%);
  color: white;
  border-radius: 8pt;
  padding: 16pt;
}
```

- **Linear gradients:** Accept angles (`135deg`, `45deg`) or directional keywords (`to right`, `to bottom`, `to top`, `to left`).
- **Radial gradients:** Accept shapes (`circle`, `ellipse`) and center positions (`at X% Y%`, `at center`, `at top left`).

### Borders and corners

```css
/* Uniform border */
.card-bordered {
  border: 1pt solid border;
  border-radius: 8pt;
}

/* Per-side accent border */
.card-accent-border {
  background: surface;
  border-left: 4pt solid var(--accent);
  border-radius: 4pt;
  padding: 12pt 14pt;
}
```

- `border-style` supports `solid`, `dashed`, and `dotted`.
- Per-side borders (`border-top`, `border-right`, `border-bottom`, `border-left`) render as crisp edge rules.
- `border-radius` takes a single length value applied uniformly to all four corners.

### Box shadows and 2D transforms

```css
/* Drop shadow */
.card-shadow {
  background: white;
  border: 1pt solid border;
  border-radius: 8pt;
  box-shadow: 2pt 4pt 10pt rgba(0, 0, 0, 0.12);
}

/* 2D Rotation */
.rotated-tag {
  transform: rotate(-6deg);
  background: var(--accent-teal);
  color: white;
  padding: 4pt 10pt;
  border-radius: 4pt;
  font-size: 10pt;
  font-weight: bold;
}
```

- `box-shadow` uses the format `x y [blur] [colour]`. The blur defaults to `8pt` and color to `rgba(0,0,0,0.15)` when omitted.
- `transform: rotate(<n>deg)` rotates shapes and text containers in degrees.

![Visual styling decorations preview](../images/guide/02-layout-and-styling/visual-styling.png)
*Slide preview rendered by presentlib, demonstrating linear and radial gradients, accent borders, shadows, and 2D rotations.*

---

## Before and after: Flow layout vs. fixed coordinates

When building presentation slides, authoring with flow layout is significantly more maintainable than hardcoding fixed coordinates.

### Comparison

```html
<!-- Flow Layout (Recommended) -->
<col gap="8pt" flex="1">
  <box class="card"><p>Item 1: Overview and objectives.</p></box>
  <box class="card"><p>Item 2: Extended detail paragraph that wraps onto multiple lines without requiring manual recalculation of sibling positions.</p></box>
  <box class="card"><p>Item 3: Next steps and timeline.</p></box>
</col>

<!-- Fixed Coordinates (High Maintenance) -->
<box class="fixed-wrapper">
  <box class="card" style="position: absolute; left: 0; top: 0; width: 100%; height: 32pt;">
    <p>Item 1: Overview and objectives.</p>
  </box>
  <box class="card" style="position: absolute; left: 0; top: 40pt; width: 100%; height: 56pt;">
    <p>Item 2: Extended detail paragraph that wraps onto multiple lines.</p>
  </box>
  <box class="card" style="position: absolute; left: 0; top: 104pt; width: 100%; height: 32pt;">
    <p>Item 3: Next steps and timeline.</p>
  </box>
</box>
```

| Task | Flow layout (`<row>`, `<col>`, `<grid>`) | Fixed coordinates (`position: absolute`) |
|---|---|---|
| **Text length changes** | Box expands naturally; subsequent items shift down automatically. | Item overflows or truncates; you must manually resize height and recalculate every downstream `top` offset. |
| **Adding a new item** | Add one `<box>` element; layout container adapts spacing and heights. | Must recalculate offsets for every existing item and verify total bounds. |
| **Changing card widths** | Adjust `width="200pt"` or `flex="2"`; siblings rebalance space. | Manually recompute `left` and `width` coordinates for every item. |
| **Template and data reuse** | Works seamlessly with data loops (`p-for`) and dynamic text. | Impractical for dynamic data due to unpredictable content lengths. |

---

## Selectors, internal names, and specificity

### Supported selectors

| Selector | Pattern | Matching rule |
|---|---|---|
| Tag | `slide`, `column`, `h1`, `shape` | Matches the internal node name. |
| Universal | `*` | Matches any element. |
| Class | `.card`, `.card.wide` | Matches class attribute tokens. |
| ID | `#hero` | Matches id attribute. |
| Pseudo-classes | `:first-child`, `:last-child`, `:nth-child(N)` | `nth-child` takes a 1-based integer index. |
| Descendant | `slide .card p` | Matches any descendant child. |
| Child | `row > .card` | Matches direct child element. |
| Selector list | `h1, h2, h3` | Applies rule to multiple selectors. |
| `:root` | `:root { ... }` | Evaluates custom properties only. Other properties are discarded. |

### Internal element name mapping

CSS tag selectors match against internal element names rather than HTML aliases:

| HTML markup tag | Internal selector name |
|---|---|
| `<col>`, `<column>` | `column` |
| `<img>`, `<image>` | `image` |
| `<hr>`, `<divider>` | `divider` |
| `<box>`, `<div>`, `<card>`, `<section>`, `<group>` | matched by their respective tag name |
| `<slide>` | `slide` |
| `<layout>` (in deck templates) | `layout` |
| `<slot />` | `slot` |

### Specificity calculation

Specificity is calculated as a three-part tuple `(IDs, Classes + Pseudo-classes, Tags)`. Declarations apply in order:

1. Built-in defaults for the element type.
2. Stylesheet rules without `!important` (sorted by specificity, stylesheet order, rule order).
3. HTML presentational attributes.
4. Inline `style="..."` attributes.
5. Stylesheet rules with `!important`.
6. Inline `style` declarations with `!important`.

---

## Ignored CSS properties and rules

presentlib implements a targeted CSS subset designed for presentation slides. Unsupported CSS features are parsed and silently ignored without raising errors:

| Unsupported feature | Example | Correct approach / Alternative |
|---|---|---|
| Relative font/viewport units | `1.5rem`, `2em`, `50vw`, `80vh` | Use `pt`, `px`, or `%`. |
| Math expressions | `calc(100% - 20pt)` | Use flexbox fractions (`flex="1"`), `gap`, or grid tracks (`1fr`). |
| Media queries & keyframes | `@media (...)`, `@keyframes (...)` | Omit; presentation slides have fixed aspect ratios. Use `animate` attributes for motion. |
| Complex combinators | `div + p`, `div ~ p` | Use parent container classes or child selectors (`row > col`). |
| Attribute selectors | `input[type="text"]`, `[data-role]` | Use class (`.role-name`) or ID selectors. |
| Pseudo-elements | `::before`, `::after` | Use explicit HTML elements (`<text>`, `<shape>`, `<box>`). |
| Pseudo-classes | `:hover`, `:focus`, `:not(...)` | Unsupported; ignored by compiler. |
| Non-root variables | `.card { --card-bg: red; }` | Define all custom properties in `:root`. |
| Advanced transforms | `scale()`, `translate()`, `matrix()` | Use width/height and layout positioning; only `rotate(<n>deg)` is supported. |
| Outline | `outline: 2pt solid red` | Use `border` or nested containers. |
| White-space control | `white-space: nowrap` | Use the HTML `wrap="false"` attribute on text elements. |

---

## Edge cases and considerations

1. **HTML attributes vs. CSS properties:** Attributes like `align`, `justify`, `bg`, `radius`, `line`, and `valign` are convenience shortcuts. Advanced styling like `box-shadow`, `min-width`, `display`, and `transform` must be defined in `<style>` blocks or inline `style="..."`.
2. **Padding and gap restrictions:** `padding`, `margin`, `gap`, `row-gap`, and `column-gap` only accept absolute lengths (`pt`, `px`, `cm`, `in`). Percentages on padding or gaps are not supported.
3. **Variable scope:** Only custom properties declared in `:root` are evaluated. Variables declared on classes or child tags are not read.
4. **Stack overlay sizing:** Elements inside a `<stack>` that are not positioned with `position: absolute` will expand to fill the stack container. Position badges and pins explicitly with `position: absolute; right: ...; top: ...;`.
5. **Layout inspection:** If a container does not size as expected, run `presentlib build <file> --svg <dir> --show-boxes` to inspect the bounding boxes of every rendered node.

---

## See also

- [HTML reference](../html-reference.md) — Tag dictionary and layout containers
- [CSS reference](../css-reference.md) — Complete property index and token values
- [JavaScript and templates reference](../js-templates.md) — Dynamic data bindings and components
- [API reference](../api-reference.md) — CLI commands and flags
- Previous: [1. Getting started](01-getting-started.md)
- Next: [3. Content](03-content.md)
