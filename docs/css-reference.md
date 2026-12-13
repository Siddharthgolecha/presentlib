# CSS Reference

presentlib supports a **subset** of CSS that maps onto PowerPoint. This page lists what is applied (`crates/presentlib-parse/src/css.rs`, `crates/presentlib-style/src/declarations/`). Anything not listed here is parsed and silently ignored, with no error or warning. For the elements you can style, see the [HTML Reference](html-reference.md).

- [Where styles come from](#where-styles-come-from)
- [Selectors](#selectors)
- [Cascade and inheritance](#cascade-and-inheritance)
- [Units](#units)
- [Colours and theme tokens](#colours-and-theme-tokens)
- [Custom properties and var()](#custom-properties-and-var)
- [Properties](#properties)
- [SmartArt properties](#smartart-properties)
- [Not supported](#not-supported)

## Where styles come from

1. `<style>` blocks and `<link rel="stylesheet">` in the deck, in document order.
2. Files passed with the CLI `--css` flag (applied after the deck's own sheets).
3. HTML presentational attributes such as `gap="16pt"` and `bg="surface"` ([list](html-reference.md#attributes-on-every-element)).
4. Inline `style="..."`.

```html
<link rel="stylesheet" href="theme.css" />
<p style="color: var(--accent); font-size: 18pt">Hello</p>
```

## Selectors

| Selector | Example | Notes |
|---|---|---|
| Tag | `slide`, `h1`, `column` | Matches the internal element name. See below. |
| Universal | `*` | Counts as no tag for specificity. |
| Class | `.card` | Several allowed: `.card.wide`. |
| ID | `#title` | |
| Pseudo-classes | `:first-child`, `:last-child`, `:nth-child(3)` | `nth-child` takes a number only (counts from 1). |
| Descendant | `slide .card p` | |
| Child | `row > .card` | |
| List | `h1, h2` | |
| `:root` | `:root { --accent: #0F62FE; }` | Only its `--custom` properties are used. Other declarations in a `:root` rule are discarded. |

**Tags are matched against the internal name, not the source tag:**

| Source tag | Selector |
|---|---|
| `col`, `column` | `column` |
| `img`, `image` | `image` |
| `hr`, `divider` | `divider` |
| `box`, `div`, `card`, `section`, `group` | the same name |
| `h1 h2 h3 p text span subtitle caption ul ol bullets row grid stack shape spacer math chart table smartart` | the same name |
| the deck's slides | `slide` |
| the root of a deck `<layout>` | `layout` |
| a `<slot />` inside a `<layout>` | `slot` |

Unsupported selector features are not errors. Other pseudo-classes (`:hover`, `:not()`) are dropped and the rest of the selector still matches. Attribute selectors (`[x]`), `+` and `~` combinators and pseudo-elements are not supported.

At-rules other than `@font-face` (`@import`, `@media`, `@charset` and so on) are skipped together with their blocks. `@import` is not followed. Use multiple `<link>` tags. See [`@font-face`](#font-face) for custom fonts.

## Cascade and inheritance

```mermaid
flowchart TD
    A[1. Kind defaults] --> B[2. Stylesheet rules]
    B --> C[3. HTML attributes]
    C --> D[4. Inline style]
    D --> E[5. Important stylesheet rules]
    E --> F[6. Important inline style]
    F --> G[Computed style]
    P[Parent typography] -.->|inherited first| A
```

Declarations are applied in this order, and later steps win:

1. Built-in defaults for the element kind (for example, rows are horizontal flex containers and `spacer` has `flex-grow: 1`).
2. Stylesheet rules without `!important`, ordered by specificity, then stylesheet order, then rule order.
3. HTML presentational attributes.
4. Inline `style`.
5. Stylesheet rules with `!important`.
6. Inline declarations with `!important`.

Specificity is `(ids, classes plus pseudo-classes, tags)` summed over the whole selector and compared in that order.

**Inherited properties:** `color`, `font-family`, `font-size`, `font-weight`, `font-style`, `line-height`, `text-align`, `vertical-align`. Every other property starts from its default on each element and is not inherited.

The slide root takes the theme background, and its width and height are fixed to the deck size.

## Units

| Unit | Meaning |
|---|---|
| `pt` | Point. The native unit. 1 pt = 1/72 in. |
| `in` | Inches. |
| `cm`, `mm` | Centimetres, millimetres. |
| `px` | 0.75 pt (CSS reference pixel, 96 px = 1 in). |
| `%` | Percentage. Only for `width`, `height`, `min-*`, `max-*`, `top`, `right`, `bottom`, `left`. |
| (none) | A bare number is points. |
| `auto` | Automatic size. |

A 16:9 slide is 960 x 540 pt. There is no `em`, `rem`, `vh`, `vw` or `calc()`. The `fr` unit is accepted in the `columns` attribute of `<grid>` and `<slide layout="grid">`, and in the CSS `grid-template-columns` property.

## Colours and theme tokens

A colour value can be:

- A theme token: `primary`, `primary_light`, `purple`, `navy`, `teal`, `green`, `red`, `orange`, `neutral`, `text`, `muted`, `subtle`, `border`, `surface`, `background` (alias `bg`). Hyphens and underscores are interchangeable (`primary-light`).
- A hex colour: `#rgb`, `#rrggbb`, `#rrggbbaa`.
- `rgb(r, g, b)` or `rgba(r, g, b, a)` with `r g b` 0-255 and `a` 0-1.
- `white`, `black`, `gray` (`grey`), `transparent`, `none`.
- `var(--name)`.

```mermaid
flowchart LR
    T[deck theme attribute] --> K[Theme tokens and fonts]
    X[template pptx colours and fonts] --> K
    R[root custom properties] -->|replace or add| K
    K --> C[color, background, border values]
    K --> F[font-family heading, body, mono]
```

![Preview of a slide styled by a theme stylesheet with a badge and three cards](images/reference/hello-theme.png)

*Preview of [`examples/hello.html`](../examples/hello.html), slide 1. Its [`hello.css`](../examples/hello.css) sets `--accent`, `--surface`, `--border` and `--muted` in `:root` and uses them with `var()`. Previews approximate PowerPoint.*

Token values depend on the deck theme (`<deck theme="default | plex | dark">`):

| Token | `default` / `plex` | `dark` |
|---|---|---|
| `background` | `#FFFFFF` | `#161616` |
| `surface` | `#F4F4F4` | `#262626` |
| `text` | `#161616` | `#F4F4F4` |
| `muted` | `#525252` | `#C6C6C6` |
| `subtle` | `#8D8D8D` | `#8D8D8D` |
| `border` | `#E0E0E0` | `#393939` |
| `primary` | `#0F62FE` | `#4589FF` |
| `primary_light` | `#70A1FF` | `#A6C8FF` |
| `purple` | `#A56EFF` | `#A56EFF` |
| `navy` | `#002D5C` | `#0043CE` |
| `teal` | `#009D9A` | `#08BDBA` |
| `green` | `#198038` | `#42BE65` |
| `red` | `#FA4D56` | `#FA4D56` |
| `orange` | `#FF832B` | `#FF832B` |
| `neutral` | `#DCDCDC` | `#8D8D8D` |

Fonts: `default` and `dark` use Helvetica Neue, `plex` uses IBM Plex Sans, and monospace is Menlo. In `font-family`, the words `heading`, `body` and `mono` refer to the theme fonts.

## Custom properties and var()

Declare variables in a `:root` rule:

```css
:root {
  --accent: #0F62FE;
  --font-heading: "IBM Plex Sans";
  --color-brand-mint: #00CC88;
}
```

- `var(--accent)` and `var(--accent, #000)` (with fallback) work in stylesheet values, inline styles and attribute values. The fallback ends at the first `)`, so a fallback that itself contains parentheses (for example `rgb(...)`) is not supported.
- Only `:root` variables exist. Variables declared on other selectors are not read.
- **Theme overrides.** Variables also reshape the theme:
  - Fonts: `--font-heading` (or `--heading-font`), `--font-body` (`--body-font`, `--font-sans`), `--font-mono` (`--mono-font`).
  - Colours: any `--name` or `--color-name` whose value is a valid colour becomes a theme token `name`. After `--accent: #0F62FE`, you can write `color="accent"` in HTML. `--primary: #FF5500` replaces the `primary` token. `--bg` or `--background` also sets the slide background.
  - Text styles are rebuilt with the new fonts and colours.

## Properties

### Layout

| Property | Values | Notes |
|---|---|---|
| `display` | `flex`, `grid`, `stack`, `block`, `none` | `none` hides the element in layout, SVG and PPTX output. |
| `flex-direction` | `row`, `column` | |
| `flex-wrap` | `wrap` | Any other value means no wrap. |
| `flex` | number | The first number sets `flex-grow`. Other values in the shorthand are ignored. |
| `flex-grow`, `flex-shrink` | number | |
| `align-items` | `start` (`flex-start`), `center`, `end` (`flex-end`), `stretch`, `baseline` | Cross axis. |
| `align-self` | same as `align-items` | |
| `justify-content` | `start` (`flex-start`), `center`, `end` (`flex-end`), `space-between`, `space-around`, `space-evenly` | Main axis. |
| `gap` | one length, or two (`row column`) | Absolute lengths only (no `%`). |
| `row-gap`, `column-gap` | length | |
| `grid-template-columns` | tracks: `fr` weights or bare numbers (`1fr 2fr 1fr`), lengths and percentages (`200pt 1fr 25%`), `minmax(min, max)` (the max is used), `auto` (one `fr`), and `repeat(N, tracks)` | Applied when `display: grid`, which `<grid>` sets itself. Overrides the `columns` attribute. If any track is not understood (for example `max-content` or `repeat(auto-fill, ...)`), the whole declaration is ignored. |
| `grid-column` | `span N` | Minimum 1. |

Grid columns and spans can also be set with HTML attributes: `<grid columns="3">` and `span="2"` on a child.

### Box model and position

| Property | Values | Notes |
|---|---|---|
| `width`, `height` | length, `%`, `auto` | |
| `min-width`, `max-width`, `min-height`, `max-height` | length, `%` | |
| `padding`, `margin` | 1 to 4 lengths (CSS shorthand order) | Absolute lengths only. |
| `padding-top`, `padding-right`, `padding-bottom`, `padding-left` | length | |
| `margin-top`, `margin-right`, `margin-bottom`, `margin-left` | length | |
| `position` | `relative`, `absolute` | |
| `top`, `right`, `bottom`, `left` | length, `%` | Used with `position: absolute`. |
| `z-index` | integer | Stable-sorts sibling paint order in PPTX and SVG. |

### Visual

| Property | Values | Notes |
|---|---|---|
| `background`, `background-color` | colour, `linear-gradient(...)`, `radial-gradient(...)`, `url(...)`, `none`, `transparent` | See below. |
| `background-image` | `url("file.png")`, `none` | Embedded as a picture fill (PPTX) and clipped `<image>` (SVG). |
| `background-size` | `cover` (default), `contain`, `stretch` | Used with `background-image`. |
| `border` | `none`, or width, style (`solid`, `dashed`, `dotted`), and colour (`1pt dashed #E0E0E0`) | |
| `border-style` | `solid`, `dashed`, `dotted` | |
| `border-width` | length | |
| `border-color` | colour | Sets the width to `1pt` if it was `0`. |
| `border-top`, `border-right`, `border-bottom`, `border-left` | `none`, or width/style/colour shorthand (plus `-width`, `-color`, `-style` longhands) | Per-side borders render as crisp edge lines. |
| `border-radius` | length | One value only. |
| `box-shadow` | `none`, or `x y [blur] [colour]` | Blur defaults to `8pt` and colour to `rgba(0,0,0,0.15)`. Spread and `inset` are not supported. |
| `opacity` | `0` to `1` | Applied to fills and lines. |
| `transform` | `rotate(<n>deg)` | The only supported transform. |

**Gradients:** `linear-gradient([angle,] stop, stop, ...)` and `radial-gradient([circle|ellipse] [at X% Y%,] stop, stop, ...)`.

- The linear angle is `<n>deg`, `to right` (90), `to left` (270), `to bottom` (180, the default), or `to top` (0).
- A radial gradient centre is `at <x>% <y>%` (or `center`, `left`, `right`, `top`, `bottom`); the default is `50% 50%`. It maps to `<a:path path="circle">` in PPTX and `<radialGradient>` in SVG.
- A stop is a colour with an optional `%` position. Stops without a position are spread evenly. Any number of stops (two or more) is allowed.
- Write colours as tokens, hex, `var()`, or `rgb()`/`rgba()`.

```css
.accent-panel { background: linear-gradient(135deg, #0F62FE 0%, #8A3FFC 100%); }
.spotlight   { background: radial-gradient(circle at 20% 25%, #3b82f6 0%, #0f62fe 55%, #002d9c 100%); }
.photo       { background-image: url("assets/sample.png"); background-size: cover; }
```

### `@font-face`

```css
@font-face {
  font-family: "Brand Sans";
  src: url("fonts/BrandSans-Regular.ttf");
  font-weight: normal;   /* light | normal | medium | semibold | bold */
  font-style: normal;    /* normal | italic */
  font-embed: auto;      /* auto (default) | none */
}
```

Local `.ttf`/`.otf` files are loaded into the layout engine so text is measured with the real glyph metrics, and are inlined as base64 in SVG previews. Unless `font-embed: none`, they are also embedded in the `.pptx` (`ppt/fonts/*.fntdata` + `<p:embeddedFontLst>`). A warning is reported when the font file is missing or its OS/2 `fsType` forbids embedding. Font files are not read in the WebAssembly build.

### Typography

| Property | Values | Notes |
|---|---|---|
| `color` | colour | Inherited. |
| `font-family`, `font` | family name, or `heading` / `body` / `mono` | Only the first family in a list is used. Inherited. |
| `font-size` | length | A bare number is points. Inherited. |
| `font-weight` | `light` (300), `normal`/`regular` (400), `medium` (500), `semibold` (600), `bold` (700, 800, 900) | Inherited. |
| `font-style` | `italic` | Anything else clears italic. Inherited. |
| `line-height` | number (a multiplier such as `1.35`) | Lengths are not accepted. Inherited. |
| `text-align` | `left` (`start`), `center`, `right` (`end`), `justify` | Inherited. |
| `vertical-align` | `top`, `middle` (`center`), `bottom` | Position of text inside its box. Inherited. |
| `letter-spacing` | length (or `normal`) | Supports negative values. Inherited. |
| `text-transform` | `none`, `uppercase`, `lowercase`, `capitalize` | Inherited. |
| `text-decoration` | `none`, `underline`, `line-through` | Inherited. |

## SmartArt properties

A container (`row`, `column`, `grid`, `box`, `stack`) or a list (`ul`, `ol`, `bullets`) becomes a SmartArt diagram when it has a `smartart` value. Its children or `<li>` items become the diagram items.

| Property | Values |
|---|---|
| `smartart` (aliases `smartart-layout`, `-presentlib-smartart`) | A layout name (see the [layout table](html-reference.md#layouts)) or `none`. |
| `smartart-style` (aliases `smartart-quick-style`, `-presentlib-smartart-style`) | `flat`, `subtle`, `elevated`, `outline`, `gradient` |
| `smartart-colors` (aliases `smartart-color-scheme`, `-presentlib-smartart-colors`) | `colorful`, `monochrome`, `accent-gradient`, `dark-outline` |
| `gap` / `column-gap` / `row-gap` | Space between shapes. The column gap is used first, then the row gap. |

```css
.css-steps  { smartart: steps;  smartart-style: outline; gap: 14pt; }
.css-matrix { smartart: matrix; smartart-style: subtle;  gap: 10pt; }
```

```html
<row class="css-steps" height="125pt">
  <box><p>Phase 1</p><p>Foundation</p></box>
  <box><p>Phase 2</p><p>Core layouts</p></box>
</row>
```

- Other SmartArt settings, such as `colors`, `direction`, `x-axis` and `y-axis`, come from HTML attributes on the same element ([attribute list](html-reference.md#container-attributes)).
- For an explicit `<smartart>` element, `smartart-style` and `smartart-colors` only apply while the element's own `quick-style` or `color-scheme` is still the default (`flat` or `colorful`), including when it is not set.
- **Per-item styling.** For explicit `<item>` elements, selectors match the item's tag, class and id. These properties are used: `background` (fill), `color` (text), `border-color`, `border-width`, `border-radius`.

```css
.highlight { background: #6929c4; color: #ffffff; }
```

See [`examples/smartart_gallery.css`](../examples/smartart_gallery.css).

## Not supported

These are not applied. They are ignored without a warning:

- `@media`, `@import`, `@keyframes`, `calc()`, `em`/`rem`/`vh`/`vw`
- Attribute selectors, `+` and `~` combinators, pseudo-elements, `:hover` and `:not()`
- Cascading custom properties (only `:root` variables)
- `outline`
- `white-space` (use the `wrap` attribute)
- `font-weight` values other than those listed, `font-family` fallbacks
- `transform` functions other than `rotate`, `filter`, `repeating-*-gradient`, `conic-gradient`, `background-repeat`/`-position`

A property that is supported can still have an invalid value. Invalid values are skipped and the previous value stays in force.
