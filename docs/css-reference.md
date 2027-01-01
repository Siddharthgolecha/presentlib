# CSS Reference

PresentLib resolves CSS while building a deck and emits editable PowerPoint text, shapes, pictures, and tables. The slide stores resolved geometry. Moving or editing a PowerPoint object does not rerun the deck's stylesheet. See the [HTML Reference](html-reference.md) for deck elements and the [compatibility table](#compatibility-and-editability) for output limits.

- [Where styles come from](#where-styles-come-from)
- [Selectors](#selectors)
- [Cascade and inheritance](#cascade-and-inheritance)
- [Units](#units)
- [Colours and theme tokens](#colours-and-theme-tokens)
- [Custom properties and var()](#custom-properties-and-var)
- [Properties](#properties)
- [SmartArt properties](#smartart-properties)
- [Compatibility and editability](#compatibility-and-editability)

## Where styles come from

1. `<style>` blocks and `<link rel="stylesheet">` in the deck, in document order.
2. Files passed with the CLI `--css` flag (applied after the deck's own sheets).
3. HTML presentational attributes such as `gap="16pt"` and `bg="surface"` ([list](html-reference.md#attributes-on-every-element)).
4. Inline `style="..."`.

Relative `url()` values in linked stylesheets and CLI `--css` files resolve from that stylesheet's directory. Embedded styles continue to use the deck's asset directory. WASM supports embedded CSS and has no local filesystem for resolving linked CSS or loading local fonts and images.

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
| Attribute | `[data-kind]`, `[data-kind="callout" i]` | Presence; operators `=`, `~=`, `\|=`, `^=`, `$=`, and `*=`. Supports `i` and `s` flags. |
| Pseudo-classes | `:first-child`, `:last-child`, `:nth-child(2n + 1)`, `:nth-last-child(even)`, `:checked`, `:link`, `:dir(rtl)`, `:lang(en)` | Structural selectors count source elements from 1. `:checked` matches checked checkboxes, `:link` matches elements with `href`, `:dir()` matches inherited/authored `dir`, and `:lang()` matches BCP-47 prefixes. |
| Selector functions | `:is(...)`, `:not(...)`, `:where(...)` | Nested selector lists; `:where()` contributes no specificity. |
| Relational | `.card:has(> img)`, `h2:has(+ p)`, `li:has(~ li)` | Relative selectors with a descendant, `>`, `+` or `~` combinator. Specificity is that of its most specific argument. |
| Generated text | `.card::before`, `.card::after` | `content` accepts quoted text, `attr(name)`, `counter(name)`, or `none`. Generates runs for text elements or text boxes for layout containers. |
| Descendant | `slide .card p` | |
| Child | `row > .card` | |
| Adjacent / general sibling | `.label + p`, `.label ~ p` | Uses source order, including where Grid and Flexbox place items in a different order. |
| List | `h1, h2` | |
| `:root` | `:root { --accent: #0F62FE; }` | Its `--custom` properties and its `counter-reset` and `counter-increment` are used. Other declarations in a `:root` rule are discarded. |

**Tag selectors accept these aliases:**

| Source tag | Selector |
|---|---|
| `col`, `column` | `col`, `column` |
| `img`, `image` | `img`, `image` |
| `hr`, `divider` | `hr`, `divider` |
| `box`, `div`, `card`, `section`, `group` | the same name |
| `h1 h2 h3 h4 h5 h6 p text span subtitle caption figcaption dt dd cite time a ul ol bullets row grid stack shape spacer math chart axis table smartart progress meter fieldset legend label input` | the same name |
| the deck's slides | `slide` |
| the root of a deck `<layout>` | `layout` |
| a `<slot />` inside a `<layout>` | `slot` |

`:has()` matches child, descendant, and sibling relationships in the expanded deck, with up to 32 comma-separated arguments. It cannot appear inside another `:has()`, `:is()`, `:not()` or `:where()`, and one unsupported argument invalidates the whole selector. Runtime states such as `:hover`, and pseudo-elements beyond `::before` and `::after` are unsupported. An unsupported selector in an ordinary selector list causes the rule to be skipped with a CSS advisory. `:is()` and `:where()` accept valid members of a mixed selector list.

`@font-face` and slide-size `@media` rules are supported. Media queries accept `all` and `screen`, width and height (including `min-` and `max-`), and orientation. Dimensions use absolute units. Combine conditions with `and` and alternatives with commas. Media queries evaluate against the authored slide size. Use `@import "theme.css";` for project-local stylesheets and `@layer` for cascade ordering. A named import layer such as `@import "theme.css" layer(theme);` places the imported rules inside that layer; nested layers are prefixed beneath it. Normal declaration precedence follows layer order, and important declarations reverse that order. Import paths resolve relative to the importing file, which must be a linked or `--css` stylesheet; an `@import` inside an inline `<style>` is not resolved. Every `@import` must come before all style rules and `@layer` blocks; only a `@layer base, theme;` order statement may come before the first import, where it sets layer precedence across the imported files. Do not put layer statements between imports. A stylesheet can import at most 64 files. Remote and absolute paths, other import modifiers such as media lists, and cycles are not supported and are reported.

Use `@supports (property: value)` to check whether Presentlib accepts a declaration. Combine conditions with `not`, `and`, or `or`. `revert-layer` reveals the previous eligible layer for supported properties and custom properties. `revert` and general browser feature queries are not implemented.

Use `@container card (min-width: 240pt)` with an ancestor styled `container-type: inline-size; container-name: card`. Use `container-type: size` for `height` and `block-size` queries, for example `@container card (min-block-size: 120pt)`. An inline-size container cannot answer a height query, even if it has a fixed height. The compiler tests laid-out content sizes, including percentage, Flexbox, and Grid sizing. It repeats styling and layout up to four times; if the results do not settle, it keeps the last complete render and reports a warning. Use absolute lengths, optional `min-` or `max-` prefixes, and `and` to combine conditions. This is a size-query subset, not general CSS containment; comma-separated alternatives and orientation tests are not supported.

### Counters

Use `counter-reset: figure` to start a decimal counter at zero, `counter-increment: figure` to advance it, and `content: "Figure " counter(figure)` in a generated label. Both counter properties accept an optional integer after each name. Reset on `:root` to carry numbering across slides, or on a slide or container to restart it in that scope. `counter()` prints decimal numbers only; `counters()` and list-style arguments are not supported. The numbers export as editable text.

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
2. Stylesheet rules without `!important`, ordered by cascade layer, then specificity, then stylesheet order, then rule order. Layers apply in the order they are first declared, and rules outside any `@layer` come after every layer, so they win.
3. HTML presentational attributes.
4. Inline `style`.
5. Stylesheet rules with `!important`. For these the layer order is reversed: the first declared layer wins, and unlayered rules lose.
6. Inline declarations with `!important`.

Specificity is `(ids, classes plus pseudo-classes, tags)` summed over the whole selector and compared in that order.

**Inherited properties:** `color`, `font-family`, `font-size`, `font-weight`, `font-style`, `line-height`, `white-space`, `text-align`, `vertical-align`, `letter-spacing`, `text-transform`, `text-decoration`, `direction`, `accent-color`, `list-style-type`, and `caption-side`. Every other property starts from its default on each element and is not inherited.

The slide root takes the theme background, and its width and height are fixed to the deck size.

## Units

| Unit | Meaning |
|---|---|
| `pt` | Point. The native unit. 1 pt = 1/72 in. |
| `in` | Inches. |
| `cm`, `mm` | Centimetres, millimetres. |
| `px` | 0.75 pt (CSS reference pixel, 96 px = 1 in). |
| `%` | Percentage for supported sizing, positioning, spacing, Grid tracks, and paint values. |
| `em`, `rem` | Computed font size and the deck's default body font size. For `font-size`, `em` and percentages use the parent font size. |
| `vw`, `vh`, `vmin`, `vmax` | One percent of the authored slide width, height, smaller side, or larger side. |
| (none) | A bare number is points. |
| `auto` | Automatic size. |

A 16:9 slide is 960 × 540 pt. `calc()`, `min()`, `max()`, and `clamp()` resolve compatible numbers, lengths, or percentages. Width, height, min/max sizes and positional offsets also accept mixed percentages and lengths, such as `width: calc(100% - 20pt)`. Their percentage is resolved against the same containing box as a plain percentage on the property. The `fr` unit is available in Grid tracks and PresentLib's `columns` attribute.

## Colours and theme tokens

A colour value can be:

- A theme token: `primary`, `primary_light`, `purple`, `navy`, `teal`, `green`, `red`, `orange`, `neutral`, `text`, `muted`, `subtle`, `border`, `surface`, `background` (alias `bg`). Hyphens and underscores are interchangeable (`primary-light`).
- A hex colour: `#rgb`, `#rgba`, `#rrggbb`, `#rrggbbaa`.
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

![Preview of a slide styled by a theme stylesheet: a title with a licence badge, three cards for writing, checking and building a deck, and a table of what PowerPoint gets for each element](images/reference/hello-theme.png)

*Preview of [`examples/hello.html`](../examples/hello.html), slide 1. Its [`hello.css`](../examples/hello.css) sets `--accent`, `--surface`, `--border` and `--muted` in `:root` to theme tokens, such as `--accent: primary`, and uses them with `var()`, so the deck follows its theme. Previews approximate PowerPoint.*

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
  --accent: #B84A14;
  --font-heading: "Inter";
  --color-brand-mint: #00CC88;
}
```

- Custom properties cascade through matching selectors and inline declarations and inherit their computed values. Use `var(--accent, rgb(0, 0, 0))` or a nested fallback in CSS and presentational attributes.
- Define deck-wide defaults in `:root`. Other selectors can override individual elements and their descendants.
- **Theme overrides.** Variables also reshape the theme:
  - Fonts: `--font-heading` (or `--heading-font`), `--font-body` (`--body-font`, `--font-sans`), `--font-mono` (`--mono-font`).
  - Colours: any `--name` or `--color-name` whose value is a valid colour becomes a theme token `name`. After `--accent: #B84A14`, you can write `color="accent"` in HTML. `--primary: #FF5500` replaces the `primary` token. `--bg` or `--background` also sets the slide background.
  - Text styles are rebuilt with the new fonts and colours.

## Properties

### Layout

| Property | Values | Notes |
|---|---|---|
| `display` | `flex`, `grid`, `stack`, `block`, `none` | `none` hides the element in layout, SVG and PPTX output. |
| `flex-direction` | `row`, `column`, `row-reverse`, `column-reverse` | Rows follow the inherited inline direction. |
| `flex-flow` | Direction and wrapping | Shorthand for `flex-direction` and `flex-wrap`. |
| `flex-wrap` | `nowrap`, `wrap`, `wrap-reverse` | |
| `flex` | Grow, shrink, basis; `auto`, `none`, `initial` | A bare number retains PresentLib's legacy grow shorthand. |
| `flex-grow`, `flex-shrink` | Nonnegative numbers | |
| `flex-basis` | Length, percentage, `auto`, or `content` | `content` measures the item before flex grow or shrink, rather than using its authored main-axis size. |
| `order` | Integer | Flex/Grid placement. Source order breaks ties and remains the default PowerPoint object order. |
| `align-items` | `start` (`flex-start`), `center`, `end` (`flex-end`), `stretch`, `baseline` | Cross axis. |
| `align-self` | same as `align-items` | |
| `justify-content` | `start` (`flex-start`), `center`, `end` (`flex-end`), `space-between`, `space-around`, `space-evenly` | Main axis. |
| `align-content` | Like `justify-content`, plus `stretch` | Aligns Grid tracks or wrapped Flexbox lines. |
| `justify-items`, `justify-self` | Like `align-items` and `align-self` | Grid inline-axis alignment. |
| `gap`, `row-gap`, `column-gap` | Lengths or percentages | `gap` accepts one value or row and column values. |
| `grid-template-columns`, `grid-template-rows` | Length, percentage, `fr`, intrinsic size, `minmax()`, `repeat()`, or `subgrid` | `repeat(auto-fit, minmax(160pt, 1fr))` collapses empty tracks. `auto-fill` keeps them. Each track on an axis with auto-repeat needs a fixed length or percentage in at least one size bound. |
| `grid-auto-columns`, `grid-auto-rows` | Length, percentage, `fr`, intrinsic size, `minmax()`, or `repeat(N, tracks)` | Sets implicit track sizes. |
| `grid-row`, `grid-column`, `grid-row-start`, `grid-row-end`, `grid-column-start`, `grid-column-end` | Numbered lines, `span N`, `auto` | Negative indices count from the end of the explicit grid. |
| `grid-template-areas`, `grid-area` | Quoted rows and area names, or numbered placement for `grid-area` | Areas must be rectangular. |
| `grid-auto-flow` | `row`, `column`, optionally `dense` | Controls placement of otherwise unpositioned items. |

Grid columns and spans can also be set with HTML attributes: `<grid columns="3">` and `span="2"` on a child.

`grid-template-columns: subgrid` and `grid-template-rows: subgrid` share the corresponding tracks of an explicit parent grid spanned by a direct grid child. See [Subgrids](guide/02-layout-and-styling.md#subgrids) for the supported subsets.

An explicit `auto` track retains the PresentLib shorthand for one fraction. In `minmax()`, `auto` is intrinsic.

### Box model and position

| Property | Values | Notes |
|---|---|---|
| `width`, `height` | length, `%`, `auto` | |
| `min-width`, `max-width`, `min-height`, `max-height` | length, `%`, `min-content`, `max-content`, `fit-content(length or %)` | `fit-content()` clamps its argument between the measured min-content and max-content sizes. Percentages use the containing size for the corresponding axis. |
| `padding`, `margin` | 1 to 4 lengths or percentages | `margin` also accepts `auto`. |
| `aspect-ratio` | Positive ratio, such as `16 / 9` | Used during layout. |
| `box-sizing` | `border-box`, `content-box` | Applies to layout padding. PresentLib's decorative strokes are drawn over the box edge. |
| `padding-top`, `padding-right`, `padding-bottom`, `padding-left` | Length or percentage | |
| `margin-top`, `margin-right`, `margin-bottom`, `margin-left` | Length, percentage, or `auto` | |
| `margin-inline`, `margin-block`, `padding-inline`, `padding-block` | One value for both sides or two for start and end; also available as `*-start` and `*-end` longhands | In horizontal writing, inline sides follow the computed text direction. Logical and physical declarations obey the same cascade order. |
| `margin-inline-start`, `margin-inline-end`, `margin-block-start`, `margin-block-end` | Length, percentage, or `auto` | A single logical margin. |
| `padding-inline-start`, `padding-inline-end`, `padding-block-start`, `padding-block-end` | Length or percentage | A single logical padding. |
| `position` | `static`, `relative`, `absolute` | |
| `top`, `right`, `bottom`, `left`, `inset` | Lengths or percentages | Applied to relative or absolute positioning. |
| `z-index` | integer | Orders positioned elements and flex or grid items. Cases that would require breaking an editable group are diagnosed. |
| `container-type` | `normal`, `inline-size`, `size` | Opt in to content-width queries with `inline-size`, or width and height queries with `size`. |
| `container-name` | identifier list or `none` | Names a query container for its descendants. |

### Visual

| Property | Values | Notes |
|---|---|---|
| `background`, `background-color` | colour, `linear-gradient(...)`, `radial-gradient(...)`, `url(...)`, `none`, `transparent` | See below. |
| `background-image` | `url("file.png")`, one gradient above a URL, `none` | The picture stays editable in PPTX. SVG clips it to the painted geometry. |
| `background-size` | `cover` (default), `contain`, `stretch` | Used with `background-image`. |
| `background-position` | One or two `left`/`center`/`right`/`top`/`bottom` keywords, lengths, or percentages | Sets the image focal point when intrinsic image dimensions are readable; defaults to `50% 50%`. One image is drawn without tiling. |
| `border` | `none`, or width, style (`solid`, `dashed`, `dotted`), and colour (`1pt dashed #E0E0E0`) | |
| `border-style` | `solid`, `dashed`, `dotted` | |
| `border-width` | length | |
| `border-color` | colour | Sets the width to `1pt` if it was `0`. |
| `border-top`, `border-right`, `border-bottom`, `border-left` | `none`, or width/style/colour shorthand (plus `-width`, `-color`, `-style` longhands) | Per-side borders render as crisp edge lines. |
| `border-radius`, `border-top-left-radius`, `border-top-right-radius`, `border-bottom-right-radius`, `border-bottom-left-radius` | Lengths and percentages; elliptical shorthand with `/` | Rectangular shapes, text boxes, and picture geometry can retain independent corner radii. |
| `box-shadow` | One outer shadow and optionally one `inset` shadow | Each accepts offsets, optional blur and color, and zero spread. SVG uses filters and PowerPoint stores DrawingML effects. |
| `filter` | `none`, or one `drop-shadow(x y [blur] [color])` | Supported on an opaque solid-filled `<shape>` without `box-shadow`, or an `<img>` without an outer `box-shadow`. The color defaults to `currentColor`. SVG uses the clipped image's alpha; PPTX writes a native picture effect. Filter chains are unsupported. |
| `opacity` | `0` to `1` | Applied to fills and lines. |
| `transform`, `transform-origin` | 2D translate, rotate, scale, and flips | Translation can move a subtree. Explicit groups support rotation and uniform scaling about the chosen origin. Scaling and flips also apply to supported unlabeled shapes and pictures. Combinations that shear content are skipped. |
| `clip-path` | `inset()`, `polygon()`, `circle()`, or `ellipse()` on images | Rectangular insets use the native picture crop. Polygons and curves become editable masks intersected with the fitted picture. Circle and ellipse take explicit length or percentage radii, with an optional `at` position. Curves crossing the edge of the fitted picture use a bounded polygon approximation. `evenodd` fill and clipping non-picture elements are not supported. |
| `object-fit`, `object-position` | `fill`, `contain`, `cover`, `none`, `scale-down`; one or two position values, or three/four values with edge-relative offsets (for example, `right 12pt bottom 8pt`) | Uses native picture geometry and crop when the local image's intrinsic size can be read. |

**Gradients:** `linear-gradient([angle,] stop, stop, ...)` and `radial-gradient([circle|ellipse] [at X% Y%,] stop, stop, ...)`. Use `background: linear-gradient(180deg, transparent, #00000099), url("photo.png")` to draw a gradient above one local picture. `background-size` controls the picture and `background-position` moves its focal point; PPTX groups the two editable fills unless a native template placeholder needs to stay outside the group.

- The linear direction is `<n>deg`, `to right` (90), `to left` (270), `to bottom` (180, the default), or `to top` (0). Diagonal corner directions accept either order, such as `to top right` or `to right top`; their angle is resolved against the painted box width and height, retaining CSS magic-corner colors on non-square shapes. PowerPoint keeps these as editable gradient fills, and SVG previews use the same box-aware direction.
- A radial gradient centre is `at <x>% <y>%` (or `center`, `left`, `right`, `top`, `bottom`); the default is `50% 50%`. It maps to `<a:path path="circle">` in PPTX and `<radialGradient>` in SVG.
- A stop is a colour with an optional `%` position. Unpositioned endpoints default to `0%` and `100%`. Other unpositioned stops are spread evenly between their nearest positioned neighbors, and a descending explicit position is raised to the preceding position. Any number of stops (two or more) is allowed.
- Write colours as tokens, hex, `var()`, or `rgb()`/`rgba()`.

```css
.accent-panel { background: linear-gradient(135deg, #0F62FE 0%, #8A3FFC 100%); }
.spotlight   { background: radial-gradient(circle at 20% 25%, #3b82f6 0%, #0f62fe 55%, #002d9c 100%); }
.photo       { background-image: url("assets/sample.png"); background-size: cover; background-position: 72% 35%; }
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
| `font-family`, `font` | Comma-separated family names, generic families, or `heading` / `body` / `mono` | Tries the list in order for editable text, including when an available face lacks a glyph. Quote names containing commas. Inherited. |
| `font-size` | length | A bare number is points. Inherited. |
| `font-weight` | `light` (300), `normal`/`regular` (400), `medium` (500), `semibold` (600), `bold` (700, 800, 900) | Inherited. |
| `font-style` | `italic` | Anything else clears italic. Inherited. |
| `line-height` | Multiplier, length, percentage, or `normal` | Multipliers become proportional PowerPoint spacing (for example, `0.9` becomes 75% of single spacing). Lengths and percentages resolve to exact points. Presentlib reports when it raises spacing to its minimum of `0.25` or `1pt` respectively. Inherited by text and tables. |
| `text-overflow` | `clip`, `ellipsis` | `ellipsis` shortens fixed-width text to one line, even with `line-clamp` set; `overflow` and `white-space: nowrap` are not needed. Not inherited. |
| `line-clamp` | Positive line count or `none` | Limit a fixed-width text box to the given number of lines. Shortened runs remain editable; the HTML keeps the full text. `-webkit-line-clamp` is not accepted. Clamping works on single-column, unrotated text and warns elsewhere. Text that is actually shortened produces a warning, so `--strict` fails: clamp only where losing the end of the text is acceptable. Not inherited. |
| `white-space` | `normal`, `nowrap`, `pre`, `pre-wrap`, `pre-line` | Native text boxes retain the text and explicit line breaks. Inherited. |
| `text-wrap` | `wrap`, `balance` | [Balances short headings](features/text-wrap-balance.md) with two or three lines using the resolved text-box width. Text that fits on one line or needs four or more gets the warning `balanced headings must resolve to two or three lines`. Exports editable PowerPoint text with soft breaks; editing in PowerPoint does not recalculate balance. |
| `text-align` | `left`, `center`, `right`, `start`, `end`, `justify` | Inherited. `start` and `end` follow the text direction. |
| `text-indent` | Signed length or percentage | Inherited. Applies to ordinary text boxes and labeled shapes, not list items. Percentages resolve against the text box width. PowerPoint keeps the first-line indent editable. SVG shifts the first line, while preview wrapping still uses the full text box width, so wrapped lines can differ from PowerPoint. |
| `text-warp` | Native preset such as `arch-up` or `arch-down` | PowerPoint renders the warp; previews show unwarped text. |
| `text-warp-adjustment` | Named guide percentages such as `adj=42%` | Preserves editable PowerPoint warp guides. |
| `vertical-align` | `top`, `middle` (`center`), `bottom` | Position of text inside its box. Inherited. |
| `letter-spacing` | length (or `normal`) | Supports negative values. Inherited. |
| `text-transform` | `none`, `uppercase`, `lowercase`, `capitalize` | Inherited. |
| `text-decoration` | `none`, `underline`, `line-through` | Inherited. |
| `direction` | `ltr`, `rtl` | Inherited. Sets `a:pPr rtl="1"` and defaults `text-align` to `right` for `rtl`. |
| `list-style-type`, `list-style` | `none`, `disc`, `dash`, `decimal`, `lower-alpha`, `upper-alpha`, `lower-roman`, `upper-roman` | Inherited. Maps onto PowerPoint list bullets and `a:buAutoNum`. |
| `accent-color` | colour or `auto` | Inherited. Colors `<progress>` fills and checked `<input type="checkbox">` boxes (also honors `background` for track color and `border-radius`). |
| `caption-side` | `top`, `bottom` | Inherited. Places `<table><caption>` above or below the native table. |

### Chart axis gridline properties

Stylesheet rules targeting `axis` (such as `chart axis[pos="left"]`) and `:root` / `chart` custom properties style native PowerPoint chart gridlines and matching SVG lines:

| Property | Values | Notes |
|---|---|---|
| `gridline-color` | colour | Major gridline stroke colour (`--gridline-color` alias on `chart`). |
| `gridline-width` | length | Major gridline width in points (`--gridline-width` alias on `chart`). |
| `gridline-dash` | `solid`, `dashed`, `dotted` | Major gridline dash preset (`--gridline-dash` alias on `chart`). |
| `minor-gridline-color`, `minor-gridline-width`, `minor-gridline-dash` | same as major | Minor gridline styling (`--minor-gridline-*` aliases on `chart`). |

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
.css-matrix { smartart: matrix; smartart-style: subtle;  smartart-colors: accent-gradient; gap: 10pt; }
```

```html
<row class="css-steps" height="98pt">
  <box><p>Parse</p><p>HTML and CSS into the IR</p></box>
  <box><p>Style</p><p>Cascade and theme tokens</p></box>
  <box><p>Layout</p><p>Flexbox, grid and text shaping</p></box>
  <box><p>Write</p><p>Native PPTX and an SVG preview</p></box>
</row>
```

- Other SmartArt settings, such as `colors`, `direction`, `x-axis` and `y-axis`, come from HTML attributes on the same element ([attribute list](html-reference.md#container-attributes)).
- For an explicit `<smartart>` element, `smartart-style` and `smartart-colors` only apply while the element's own `quick-style` or `color-scheme` is still the default (`flat` or `colorful`), including when it is not set.
- **Per-item styling.** For explicit `<item>` elements, selectors match the item's tag, class and id. These properties are used: `background` (fill), `color` (text), `border-color`, `border-width`, `border-radius`.

```css
.highlight { background: green; color: white; }
```

[`examples/smartart_gallery.css`](../examples/smartart_gallery.css) uses these properties: `smartart`, `smartart-style` and `smartart-colors` for the gallery's CSS-driven `steps` and `matrix`, and a `.highlight` rule in theme tokens (`background: green; color: white`) for one item of its inverted pyramid.

## Object animation

Use `animation: pptx-entrance-fade 350ms` to apply a PowerPoint preset. The
[animation guide](animations.md) covers sequencing, triggers, builds and motion paths.

| Property | Purpose |
| --- | --- |
| `animation` | PowerPoint preset, duration, delay and iteration count |
| `animation-name` | Preset names with the `pptx-` prefix |
| `animation-duration`, `animation-delay` | Time in milliseconds or seconds |
| `animation-iteration-count` | Finite count or slide-end repeat |
| `animation-order` | Slide-wide step order |
| `animation-trigger` | Slide, object, or preceding effect trigger |
| `animation-effect-direction` | Direction of the native preset |
| `animation-effect-option` | A captured choice from the preset's Effect Options menu |
| `animation-build` | Text, chart, or SmartArt build |
| `animation-after-effect` | Visibility after the effect |
| `animation-repeat-until` | Repeat until next click or slide end |
| `animation-path` | SVG path in slide CSS pixels |
| `animation-sound` | List of local PCM WAV `url(…)` values or `none`. Plays each cue at the start of its effect. |

### Slide audio

Apply these properties to a `slide` selector or a slide’s inline style. See the [audio rehearsal](animations.md#animation-sounds).

| Property | Values |
| --- | --- |
| `transition-sound` | A local PCM WAV `url(…)` or `none`. |
| `background-audio` | A local MP3, PCM WAV, or AAC M4A `url(…)`, or `none`. |
| `background-audio-slides` | A positive slide count, including the slide declaring the track, or `end`. Defaults to `1`. |
| `background-audio-loop` | `true` or `false`. Defaults to `false`. |

## Compatibility and editability

PresentLib uses the [W3C CSS Snapshot](https://www.w3.org/TR/css/) as its compatibility baseline. The property and selector tables above list the accepted values. CSS diagnostics are advisories by default. Use `build --fail-on-unsupported` or `lint --fail-on-unsupported` to turn the advisories for unsupported or lowered HTML tags, CSS selectors, declarations, values, at-rules and `<source>` media queries, undefined components and invalid masks into errors with source locations. Notices about `@import` order, missing imported files, cycles and the import limit stay advisories. `--strict` checks layout warnings and errors.

| CSS feature | Applies to | SVG preview | PowerPoint and editability |
|---|---|---|---|
| Static selectors, `!important`, inheritance | Deck elements, supported text runs and table cells | Resolved styles | Editable resolved formatting |
| Custom properties, `var()`, relative lengths, CSS math | Supported declarations on matching elements | Resolved values | Editable resolved formatting and positions |
| `@media` with slide dimensions or orientation | Rules in the active stylesheet | Resolved at export | Editable objects at the authored slide size |
| `@font-face` with local fonts | Text | Embedded font when readable | Editable text, with embedding subject to font permissions |
| Flexbox, `order`, Grid tracks, named areas and auto-flow | Containers and layout items | Resolved positions | Native objects at fixed positions. Overlapping items with a CSS `order` override keep authored paint order unless `z-index` changes it. |
| Sizing, spacing, `aspect-ratio`, `position`, and `z-index` | Layout boxes | Resolved geometry and paint order | Native positions and paint order |
| `::before` / `::after` with strings, `attr()` or `counter()` | Text and layout containers | Text spans or text boxes | Editable runs or text boxes |
| `text-overflow: ellipsis`, `line-clamp` | Fixed-width, single-column text boxes | Shortened text | Editable visible text; truncation is reported as a warning |
| `white-space`, `line-height`, and inline typography | Text runs and paragraphs | Text spans and spacing | Editable text and paragraph spacing. Font substitution and later edits can change wrapping. |
| Cell fills, text formatting, and structural selectors | Native tables and cells | Cell fills and formatted text | Editable cells and retained merges |
| Item fills, borders, and text colour | Explicit SmartArt items | Styled items | Native SmartArt item styling |
| Solid and gradient backgrounds, `background-image` | Shape and box fills | SVG paint and clipped image | Native editable fills, grouped for a gradient-over-picture background |
| Border sides and independent corner radii | Boxes and supported shapes, text and picture outlines | Strokes and paths | Editable lines or freeform geometry |
| One outer and one inset `box-shadow` with zero spread | Supported shapes and boxes | SVG filters | Native editable effects |
| `opacity` | Fills and strokes | Paint alpha | Native paint transparency |
| `object-fit`, `object-position`, `clip-path: inset()`, `polygon()`, `circle()`, `ellipse()` | Pictures with known intrinsic dimensions | Positioned or clipped picture | Native editable picture crop and mask |
| `translate()`, supported `rotate()` / `scale()`, flips and origins | Supported shapes, text, pictures, explicit groups and translated subtrees | Transformed geometry | Uniform scaling of explicit groups stays editable. Unsupported text scaling and shear are diagnosed. |
| `:has()` | Static selectors | Resolved after expansion | Editable styled objects |
| `:hover` and other runtime browser states | Selectors | Skipped with an advisory | Objects retain their other supported styles |
| Project-local `@import`, including named `layer(name)`, and `@layer` | Stylesheet rules | Resolved during compilation | Editable styled objects |
| `@container` size queries | Stylesheet rules | Resolved against the container's laid-out content width or height, including percentage, Flexbox and Grid sizes | Editable styled objects |
| `@supports` declaration conditions | Stylesheet rules | Selects rules based on supported declarations | The selected rules style editable objects |
| `@keyframes` | Stylesheet rules | Skipped with an advisory | Supported rules still apply |
| Other layered backgrounds, filters, blending, masks, and arbitrary clips | Paint and compositing | Skipped with an advisory | Existing objects remain editable |
| Browser flow, scrolling, arbitrary CSS keyframes | Browser layout and runtime | Unsupported | Use [PowerPoint presets](animations.md) and [slide transitions](transitions.md) for presentation playback |

PowerPoint decompilation recovers supported resolved styles and geometry. It cannot reconstruct the originating CSS cascade, variable scopes, or layout rules from the slide.
