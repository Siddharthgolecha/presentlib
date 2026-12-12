# 2. Layout and styling

This chapter covers how presentlib places things: flex rows and columns, grids, stacks and absolute positioning. It also covers the colour and styling tools you use on those boxes. Layout is the main advantage over placing shapes by hand, so it is worth learning well.

- [The layout model](#the-layout-model)
- [Rows, columns, flex and gap](#rows-columns-flex-and-gap)
- [Aligning and distributing](#aligning-and-distributing)
- [Grid](#grid)
- [Stack](#stack)
- [Absolute positioning and z-index](#absolute-positioning-and-z-index)
- [Colour, variables and gradients](#colour-variables-and-gradients)
- [Flow layout against fixed coordinates](#flow-layout-against-fixed-coordinates)
- [Edge cases](#edge-cases)
- [See also](#see-also)

All slides below come from [`examples/guide/02-layout.html`](../../examples/guide/02-layout.html). Build it with `presentlib build examples/guide/02-layout.html --svg out --show-boxes` to see every layout box as a dashed outline.

## The layout model

Every element is a box. A container decides how its children are placed:

| Element | Children are placed |
|---|---|
| `<slide>`, `<col>`, `<box>` | top to bottom |
| `<row>` | left to right |
| `<grid columns="...">` | in rows of tracks |
| `<stack>` | on top of each other |

Space is shared with `flex`, spaced with `gap`, and framed with `padding`. This is the same model as CSS Flexbox, and the compiler resolves it to fixed points at build time. The result is exact PowerPoint geometry.

## Rows, columns, flex and gap

```html
<row gap="14pt" flex="1">
  <col class="tile" width="220pt">...</col>   <!-- fixed width -->
  <col class="tile-b" flex="1">...</col>      <!-- takes 1 share of what is left -->
  <col class="tile" flex="2">...</col>        <!-- takes 2 shares -->
</row>
```

- A child with `width` keeps it. Children with `flex` divide the remaining space in proportion to their numbers.
- A `<spacer />` is a child with `flex-grow: 1`. Put one between two items in a `row` to push them to opposite ends.
- `flex="1"` on a child of a slide makes it fill the height that is left after the headings, so content areas size themselves.

## Aligning and distributing

`justify` works along the container's main axis. `align` works across it. The attributes are shortcuts for `justify-content` and `align-items`.

| Attribute | Values |
|---|---|
| `justify` | `start center end space-between space-around space-evenly` |
| `align` | `start center end stretch baseline` |

The default for `align` is `stretch`, which is why sibling cards in a row come out the same height with no extra code. The example slide shows `space-between`, `end`, `center` and `stretch` side by side.

A common surprise: `align="center"` does not centre text. It centres the children across the container. For text use `text-align="center"`.

## Grid

```html
<grid columns="4" gap="12pt" flex="1">
  <box class="kpi" span="2">Revenue</box>   <!-- two of four tracks -->
  <box class="kpi">Customers</box>
  <box class="kpi">Churn</box>
  <box class="kpi">NPS</box>
  <box class="kpi" span="3">Fills the rest of the row</box>
</grid>

<grid columns="2 1 1" gap="12pt">           <!-- weights: first track is twice as wide -->
  ...
</grid>
```

- `columns="3"` makes three equal tracks. `columns="2 1 1"` (or `"2fr 1fr 1fr"`) makes three tracks with those weights.
- `span="N"` makes a child cover N tracks. It counts tracks, not weights. In a four-track grid, `span="2"` is half the width.
- Items flow row by row. When a row is full, the next item starts a new one.

**CSS works too.** `grid-template-columns` and `grid-column: span N` do the same as the attributes, on a `<grid>` tag and on a `<box>` with `display: grid`. CSS accepts `fr` weights, lengths and percentages (`200pt 1fr 25%`), and `repeat(N, ...)`. It overrides the `columns` attribute. Only the forms in the [CSS reference](../css-reference.md#properties) are understood. If a track is not (for example `max-content`, or `repeat(auto-fill, ...)`), the whole declaration is ignored and the grid keeps its `columns` attribute, or two equal columns when it has none.

## Stack

A `<stack>` overlaps its children, and later children paint on top.

```html
<stack flex="1">
  <box class="hero">...</box>
  <text class="badge" wrap="false">NEW</text>
</stack>
```

```css
.badge { position: absolute; right: 16pt; top: 16pt; }
```

Without `position: absolute`, a non-background child stretched to fill the stack in my test: an overlay row I tried first became a tall bar over the whole hero box. Position overlays explicitly so their size and place do not depend on the stack.

## Absolute positioning and z-index

```css
.canvas { position: relative; flex: 1; }
.pin    { position: absolute; }
.pin-a  { left: 6%;  top: 12%; }
.under  { position: absolute; left: 26%; top: 66%; width: 30%; height: 22%; opacity: 0.35; z-index: 1; }
.pin-c  { left: 30%; top: 72%; z-index: 2; }
```

- Put `position: absolute` on the child. Offsets are relative to the parent box.
- `top`, `left`, `right`, `bottom`, `width` and `height` accept percentages here. Elsewhere `%` is not accepted for `gap`, `padding` and `margin`.
- `z-index` is an integer that sorts sibling paint order.
- The HTML shortcuts `x` and `y` set `left` and `top` and switch the element to absolute.
- `opacity` applies to fills and lines. The translucent panel in the example lets the canvas show through.

Use absolute positioning for annotations on a picture or chart, and use flow layout for everything else.

## Colour, variables and gradients

```css
:root { --accent: #0F62FE; --accent-2: #8A3FFC; }

.card  { background: surface; border: 1pt solid border; border-radius: 8pt; padding: 14pt; }
.tile  { background: primary; color: white; }
.hero  { background: linear-gradient(135deg, #0F62FE 0%, #8A3FFC 100%); }
.kicker { color: var(--accent); letter-spacing: 1pt; text-transform: uppercase; }
```

- **Theme tokens** (`primary`, `surface`, `border`, `muted`, `text`, `teal`, and others) follow the deck theme. Use them for anything that should change with `theme="dark"`.
- **`:root` variables** name your own values. `var(--accent)` works in stylesheets, inline styles and attributes. A variable whose value is a valid colour also becomes a theme token, so after `--accent: #0F62FE` you can write `color="accent"`.
- **Gradients** are native PowerPoint fills, not pictures, and they stay editable. `linear-gradient` takes an angle such as `135deg`, or `to right`, and two or more stops.
- **Other visuals:** `border-radius` takes one value, `box-shadow` is `x y [blur] [colour]`, and `opacity` is `0` to `1`.

## Flow layout against fixed coordinates

The last slide builds the same list twice.

| | Flow | Fixed coordinates |
|---|---|---|
| Markup | Three `<box>` children in a `<col>` with a gap | Three `position: absolute` boxes, each with `top` and `height` |
| Longer text in item two | The box grows, and item three moves down | You edit item two's height and item three's `top` |
| Adding an item | Add one element | Recompute every offset below it |

Both look the same when the text fits. The flow version stays correct when content changes, and that is what you need for data-driven decks (chapter 5).

## Edge cases

- **Properties not in the supported list are ignored without a warning.** That includes `calc()`, `em`, `rem`, `vh`, `vw`, `@media`, `outline` and `white-space`.
- **Only `:root` variables work.** A `--name` declared on any other selector is not read.
- **Padding, margin and gap take absolute lengths.** Percentages are only for sizes and offsets.
- **`min-width` and `box-shadow` are not HTML attributes.** Set them in a stylesheet or in `style="..."`.
- **Selectors match internal names.** Write `column`, `image` and `divider` in CSS, even when the markup says `col`, `img` or `hr`.
- **Specificity is limited.** Selectors can be tag, class, ID, `:first-child`, `:last-child`, `:nth-child(N)`, descendant, child and list. Attribute selectors and `+`/`~` are not supported.
- **Check the boxes.** Whenever a layout surprises you, run `build --svg DIR --show-boxes` and look at the dashed outlines before changing the CSS.

## See also

- [CSS reference: properties](../css-reference.md#properties)
- [HTML reference: layout containers](../html-reference.md#layout-containers)
- Previous: [1. Getting started](01-getting-started.md)
- Next: [3. Text, media and shapes](03-text-media-shapes.md)
