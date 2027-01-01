# HTML Reference

presentlib reads a slide-oriented HTML dialect and compiles it to native `.pptx`. This page lists every element and attribute the parser (`crates/presentlib-parse/src/html/`) understands. For styling see [CSS Reference](css-reference.md). For data, loops and components see [JS and Templates](js-templates.md).

- [Parsing rules](#parsing-rules)
- [Document structure](#document-structure)
- [Composing files](#composing-files)
- [Attributes on every element](#attributes-on-every-element)
- [Element index](#element-index)
- [Text and inline markup](#text-and-inline-markup)
- [Lists](#lists)
- [Shapes, images, dividers, math](#shapes-images-dividers-math)
- [Vector graphics, icons and media](#vector-graphics-icons-and-media)
- [Diagrams](#diagrams)
- [Tables](#tables)
- [Charts](#charts)
- [SmartArt](#smartart)
- [Common mistakes](#common-mistakes)

## Parsing rules

- The parser is lenient. Tag and attribute names are case-insensitive. Values can use `"`, `'`, or no quotes. A bare attribute has the value `""` (for example `zebra` or `autofit`).
- Void elements never need a closing tag: `img image hr divider br link meta spacer include slide-number slide-count connector ref-line trendline icon input source wbr`. Any tag can self-close with `/>`. (Note: `<slot>` is not void so it can hold fallback content inside a `<component>` or `<template>`; write `<slot />` for empty slots.)
- The content of `<style>`, `<script>`, `<math>`, `<m>`, `<codeblock>`, `<svg>`, `<diagram>`, and `<pre>` (or `<pre><code>`) is raw text and is not parsed as HTML.
- HTML comments and `<!doctype>` are ignored.
- Supported named references include `&amp; &lt; &gt; &quot; &apos; &nbsp; &mdash; &ndash; &ge; &le;`. Use a trailing semicolon for decimal and hexadecimal numeric references such as `&#169;` and `&#xA9;`. Use `&nbsp;` or `&#160;` for a non-breaking space.
- A `<` that is not followed by a tag name is a parse error that reports the line and column.

## Document structure

```html
<!doctype html>
<deck title="Quarterly Review" theme="default" size="16:9">
  <link rel="stylesheet" href="theme.css" />
  <style> .note { color: muted; } </style>

  <header> ... </header>   <!-- added to the top of every slide -->
  <footer> ... </footer>   <!-- added to the bottom of every slide -->

  <slide name="Intro" notes="Speaker notes" transition="fade">
    ...
  </slide>
</deck>
```

How the elements nest. `<header>` and `<footer>` repeat on every slide, `<section>` groups slides without affecting layout, and everything below `<slide>` is laid out by the container elements.

```mermaid
flowchart TD
    deck[deck]
    deck --> head[style and link]
    deck --> hf[header and footer]
    deck --> lay[layout with slot]
    deck --> sec[section]
    deck --> slide[slide]
    sec --> slide
    slide --> notes[notes]
    slide --> cont[row, col, grid, stack, box]
    cont --> leaf[text, list, shape, img, icon]
    cont --> rich[table, chart, smartart, diagram, math, codeblock]
    cont --> cont
```

### `<zoom>`

Add a native PowerPoint Zoom navigation object inside a slide. A slide Zoom uses a slide name or 1-based slide number; a section Zoom uses a section name (or `section:Name`). Targets must resolve to exactly one existing slide or section. Zoom returns to its parent by default; `no-return-to-zoom` disables that behavior.

```html
<zoom target="Deep dive" width="240pt" height="135pt" />
<zoom type="section" target="Overview" width="240pt" height="135pt" />
```

A Summary Zoom is explicit: list the section targets as child `<zoom target="section:Name" />` entries. It does not implicitly include every section.

```html
<zoom type="summary" width="480pt" height="270pt">
  <zoom target="section:Overview" />
  <zoom target="section:Details" />
</zoom>
```

The PPTX uses Microsoft's MS-PPTX section 2.2.15 `mc:AlternateContent` Zoom extensions and a linked picture fallback. The SVG preview shows linked thumbnails. In PowerPoint, the native objects support navigation and Return to Zoom. Decompile recovers native Zoom targets and return settings. Unresolved targets or mixed return settings inside one Summary Zoom produce a warning and retain the linked thumbnails.

`<deck>` is optional and can sit inside `<html>`/`<body>`. Without it, top-level `<slide>`, `<style>` and `<link>` elements are used directly.

### `<deck>`

| Attribute | Values | Default |
|---|---|---|
| `title` | text. Falls back to `<title>` in `<head>`. | none |
| `theme` | `default`, `plex`, `dark`. Unknown names use `default`. | `default` |
| `size` | `16:9` (960x540 pt), `4:3` (720x540 pt), or `WxH` in points such as `1280x720`. Invalid values use 16:9. With `template`, the template's slide size is used unless `size` is set. | `16:9` |
| `kiosk` | `true` presents the PowerPoint file in kiosk mode: full screen, and a click does not advance. Give each slide `advance-after`. Browser playback ignores it. See [kiosk mode and slideshow loop](transitions.md#kiosk-mode-and-slideshow-loop). | `false` |
| `show-loop` | `true` restarts the PowerPoint slide show after the last slide. Browser playback ignores it. | `false` |
| `start-slide-number` | First displayed slide number for `<slide-number />` and native slide-number fields, an integer from 0 to 32767. Other values are ignored without a warning. Hyperlinks and Zoom targets still use physical slide order. Decompile keeps it, and `verify --native` compares it. | `1` |
| `author`, `subject`, `company`, `description`, `keywords` | Document properties written to `docProps/core.xml` and `docProps/app.xml`. | none |
| `template` | Path to a corporate `.pptx` or `.potx`. Its theme colours and fonts become the deck theme (unless `theme` is set), and its slide masters, layouts and media are copied into the output. See [Templates](#templates). | none |
| `footers` | `template`: every slide whose template layout has a footer or slide-number placeholder, and that binds neither itself, gets one, with the footer text the layout holds (such as the company name) and a live slide number. A slide marked `no-footer` or `no-master` is left out. `none` adds nothing. | `none` |
| `bind` | `auto`: bind each slide's first heading, subtitle, charts, tables, pictures and text to its template layout's placeholders, when the slide doesn't bind them itself. `explicit`: only `placeholder=` binds. | `explicit` |
| `template-fidelity` | `off` skips the template conformance checks of `lint --strict` and `build --strict` for this deck. Decompile writes it, because a decompiled deck's template is the file it came from. | `on` |

### `<slide>`

| Attribute | Meaning |
|---|---|
| `name` | Slide name. |
| `hidden` | Omit this slide from sequential presentation. It remains in the editable deck and can still be selected or linked to directly. `hidden="false"` keeps it visible. Decompile keeps it, and `verify --native` compares it. |
| `notes` | Speaker notes. A `<notes>` child overrides it. |
| `layout` | `column` (default), `row`, `grid`, `stack`. |
| `columns` | Grid track definition when `layout="grid"`. See [`<grid>`](#layout-containers). |
| `transition` | Native slide effect or `none`. See the [effect catalog and supported options](transitions.md). Set on `<deck>` to supply a deck-wide default. |
| `transition-dir` | Direction of the effect. `transition-direction` is an alias. |
| `transition-option` | Effect-specific choice, such as `words` for Morph, `through-black` for Fade, or `double` for Page Curl. |
| `transition-duration` | Whole milliseconds such as `850` or `850ms`, or seconds such as `0.85s`. |
| `transition-speed` | Legacy `fast`, `medium`, or `slow` timing. |
| `advance-on-click` | `true` or `false`. Defaults to `true`. |
| `advance-after` | Time from the end of the incoming transition to automatic slide advance, or `none`. Object animations run during this interval. |
| `transition-sound` | Local PCM WAV cue for the incoming slide. Use `none` to clear a matching CSS declaration. |
| `background-audio` | Local MP3, PCM WAV, or AAC M4A track. Use `none` to clear a matching CSS declaration. |
| `background-audio-slides` | Number of slides to play across, including this slide, or `end`. Defaults to `1`. |
| `background-audio-loop` | `true` repeats the track while in range. Defaults to `false`. |
| `layout` | Container mode (`column`, `row`, `grid`, `stack`) or the name of a `<layout name="...">` template defined on `<deck>`. |
| `no-header`, `no-footer`, `no-master` | Skip the deck `<header>`, `<footer>`, or both. |
| `src` | Load the slide body from a file. See [Composing files](#composing-files). |

A slide is a node, so it also accepts the [attributes on every element](#attributes-on-every-element), such as `class`, `padding` and `gap`. Slides default to a column layout of the full slide size.

`<notes>Text</notes>` inside a slide sets the speaker notes. `<notes>` also accepts rich content: `<p>`, `<ul>`/`<ol>`/`<li>`, and the inline tags `b i u s code mark a`. These become formatted paragraphs and bullet lists in the PowerPoint notes pane.

### `<section>`

Wrap slides in `<section name="Part 1">...</section>` directly inside `<deck>` to create native PowerPoint sections (shown in the slide sorter and sidebar). Slides outside any section are left ungrouped. Sections do not affect layout.

```html
<deck title="Review" author="A. Author" company="Acme">
  <section name="Overview">
    <slide name="Intro"> ... </slide>
  </section>
  <section name="Details">
    <slide name="Deep dive"> ... </slide>
  </section>
</deck>
```

### `<custom-show>`

Use `<custom-show name="Executive" slides="decision,intro" />` directly inside `<deck>` to define a named subset for PowerPoint playback. List unique slide names or 1-based physical slide numbers in playback order. Show names must be unique. Unknown or ambiguous references fail the build. Decompile writes the show with physical slide numbers.

Link to a show by name with `<a href="#show:Executive">Run the short version</a>`. Add `?return=true` to return to the slide containing the link after the custom show ends: `<a href="#show:Executive?return=true">Run and return</a>`. ASCII letters match without regard to case; match other characters exactly. An unknown show or invalid `return` value fails the build. Percent-encode reserved characters in a show name. PowerPoint's return behavior corresponds to [`Hyperlink.ShowAndReturn`](https://learn.microsoft.com/en-us/office/vba/api/powerpoint.hyperlink.showandreturn).

Try the [supplier decision deck](../examples/guide/06-structure-and-presentation/custom-show.html): its Executive show plays Decision and then Next steps, skipping Analysis without removing it from the deck.

### Reuse slides from PowerPoint

Use `<slide pptx="approved.pptx" slide-number="2" name="Policy" />` to reuse a
one-based slide from a local presentation with the same page size. Source
masters, layouts, media, notes, and editable objects come with the slide. If it
links to another slide in that source deck, include the target slide as well.

Supply `preview="policy.png"` to show an imported slide in Studio and export it
to SVG, PNG, or PDF. The preview is only used for static rendering. SVG, PNG,
JPEG, and WebP previews are supported.

### Templates

`<deck template="brand.pptx">` (or the CLI `--template FILE` flag on `build`, `lint`, `dev` and `inspect`) inherits a corporate template:

- Theme colours (`dk1`, `lt1`, `accent1..6`) and heading/body fonts become the presentlib theme.
- The template's masters, layouts, theme and media are copied unchanged into the output.
- `--template FILE` takes precedence over the deck's `template` attribute.
- `<slide layout="Title Slide">` selects a template layout by name (case-insensitive), or `Master/Layout` when more than one master has the name. When omitted, the deck uses `Title and Content` if available, or the first template layout.
- `placeholder="title"`, `subTitle`, `body`, `pic`, `tbl`, or `idx:N` on any element places it at that layout placeholder's position and size and marks it as a native PowerPoint placeholder. `placeholder="none"` keeps an element out of `bind="auto"`. Other elements lay out normally.
- Theme tokens (`accent1` to `accent6`, `text`, `background`, `muted`, `surface`) are written as references to the template's theme, and text with no `font-family`, or `heading`/`body`, as its theme fonts. Hex colours and named faces stay literal.
- `muted` is the template's secondary dark colour, which can be black. Use `subtle` for lower-emphasis text: on a template it uses the theme's text colour at 62% opacity without changing the template palette.
- Text in a placeholder starts from the layout's text style, not the HTML defaults of its tag: the size, weight, slant, font, colour, alignment, vertical anchor, line spacing and insets the layout, master and theme give it. An `<h1 placeholder="title">` is not bold at 2em; it is whatever the layout's title is. CSS that targets the element still wins. Only the properties the CSS sets are written to the slide XML, even when they equal the layout's, and the frame is left out when the element sits where the layout puts it, so PowerPoint keeps inheriting the rest from the layout.
- `<deck footers="template">` adds each layout's footer and slide-number placeholders to the slides that do not bind them.
- `lint --strict` and `build --strict` check the deck against its template. `template-exception="rule: reason"` on an element, a container or a slide accepts a finding of that rule there. Separate several with `;`. See [Conformance](guide/07-templates-and-reuse.md#conformance).
- Inside a `<layout name="..." type="obj" master="Dark">`, an element with `placeholder=` declares a placeholder. `presentlib template build` writes such layouts into a copy of a template. See [Extending a template](guide/07-templates-and-reuse.md#extending-a-template).

The CLI and Python read templates from disk. The [Playground](playground.md#using-a-powerpoint-template) and the browser SDK read an uploaded `.potx` or `.pptx` from the project, so `template`, `bind` and `footers="template"` work there too. Reusing a slide with `<slide pptx=...>`, the `template` commands, and conformance checks need the CLI.

`<layout name="section">` on `<deck>` defines a reusable slide layout referenced via `<slide layout="section">`. `<slot />` marks where slide content sits: the slide is laid out inside the slot's rectangle, so slide padding, gap and alignment apply there. A slot grows to fill free space (`flex="1"`) unless it has a `flex`, `width` or `height`. Only the first `<slot />` in a layout is used. A layout without a slot is a backdrop drawn behind a full-page slide. The layout root is matched by the `layout` CSS selector, not `slide`. Use corporate layouts for PPTX export when a corporate template is active.

### `<style>` and `<link>`

- `<style>` and `<link rel="stylesheet" href="x.css">` are collected at the deck level, in document order. A `<style>` placed inside a `<slide>` is ignored.
- Stylesheets passed with the CLI `--css` flag are applied after those in the file.
- `@import "file.css"` works in linked and `--css` stylesheets, resolved from the importing file inside the project. It is not resolved from an inline `<style>`. See [CSS reference: at-rules](css-reference.md#selectors).
- A `<link>` with no `rel` is treated as a stylesheet.

## Composing files

| Syntax | Effect |
|---|---|
| `<include src="partials/footer.html" />` | Replaced by the parsed file. Nesting is limited to 16 levels. |
| `<slide src="slides/02.html" name="X" transition="fade" />` | Loads the file as the slide body. If the file contains its own `<slide>`, the attributes of the referencing tag are merged in without overriding. |
| `<link rel="component" href="components.html" />` | Loads `<component>` definitions (see [JS and Templates](js-templates.md)). |
| `<script src="scripts/data.js"></script>` | Loads a script (see [JS and Templates](js-templates.md)). |
| `<script type="module" src="scripts/main.js" namespace="report"></script>` | Loads an ES module. Relative `import`s resolve from the importing file; the entry's exports are available to deck expressions, or under `moduleExports.report` with `namespace`. See [ES modules](js-templates.md#es-modules). |

Paths are relative to the file that contains the reference, except script and data-file paths, which are relative to the main deck (see [JS and Templates](js-templates.md#sandbox)). Includes are resolved before scripts and templates run. Example: [`examples/guide/08-integration/multifile/`](../examples/guide/08-integration/multifile/deck.html).

## Attributes on every element

These work on any element that becomes a slide node.

| Attribute | Purpose |
|---|---|
| `id`, `class` | Targets for CSS selectors. `class` accepts several space-separated names. |
| `style` | Inline CSS declarations. |
| `hidden` | Bare or `true`: removes an element from layout, SVG, and PPTX output. `hidden="false"` keeps it. On `<slide>`, `hidden` instead skips the slide in sequential presentation. |
| `lang` | Language tag (e.g. `en-GB`, `ar-SA`), inherited by descendants and emitted as OOXML `<a:rPr lang="...">`. |
| `dir` | Text direction (`ltr` or `rtl`), inherited by descendants and emitted as OOXML `<a:pPr rtl="1">` when `rtl`. |
| `title` | Tooltip text attached to links (`a:hlinkClick`) and `<abbr>` spans. |
| `aria-label`, `aria-hidden` | Accessibility parity with `alt` and `decorative`. |
| `morph-id` | Match an editable object or explicit group to the object with the same name on an adjacent slide. |
| `group` | Emit the element's children as one PowerPoint group. `group="false"` turns it off. The `<group>` tag does the same. A CSS `rotate()` or uniform `scale()` on a group turns the whole group around its `transform-origin`, with its children and connectors still editable; a flip or non-uniform scale on a group is skipped with an advisory. |
| `animate` | `appear`, `fade`, `fly-in` (`fly_in`, `fly`), `wipe`, `zoom`, `float-in`, `split`, `fade-out`, `disappear`, `pulse`, `grow`. |
| `animate-trigger` | `on-click` (default), `with-previous`, `after-previous` (aliases `click`, `with`, `after`). |
| `animate-delay` | Delay in milliseconds (optional `ms` suffix). Default `0`. |
| `animate-dir` | `left`, `right`, `up`, `down` (for `fly-in` and `wipe`). |
| `animate-order` | Integer playback order. |
| `animate-duration` | Milliseconds. Default `400`. |

Presentational attributes are shortcuts for CSS properties. They override stylesheet rules and are overridden by inline `style`.

| Attribute | CSS property |
|---|---|
| `width`, `height`, `flex`, `gap`, `padding`, `margin`, `margin-top`, `margin-bottom`, `line-height`, `opacity`, `border` | same name |
| `row-gap`, `column-gap` (also with `_`) | same name |
| `align` | `align-items` (cross axis, not text alignment) |
| `justify` | `justify-content` |
| `align-self` | `align-self` |
| `bg`, `fill` | `background` |
| `color` | `color` |
| `size` | `font-size` |
| `weight` | `font-weight` |
| `font` | `font-family` |
| `text-align` | `text-align` |
| `valign` | `vertical-align` |
| `radius` | `border-radius` |
| `line` | `border-color` |
| `line-width` | `border-width` |
| `span` | Number of grid columns the element spans (minimum 1). |
| `x`, `y` | Absolute position (`left`, `top`). Setting either switches the element to `position: absolute`. |

Only the attributes in this table work. Other CSS property names, such as `min-width`, `box-shadow`, `display` or `transform`, are ignored when written as attributes. Set them in a stylesheet or in `style="..."`. The long CSS names `background`, `font-size`, `font-weight`, `font-family`, `border-radius`, `border-color`, `border-width`, `align-items`, `justify-content`, `vertical-align`, `left` and `top` are also accepted as attributes. Values can use theme colour tokens and `var(--name)`.

## Element index

| Element | Becomes | Details |
|---|---|---|
| `custom-show` | Named PowerPoint slide subset | [Custom shows](#custom-show) |
| `row` | Horizontal flex container | [Layout containers](#layout-containers) |
| `col`, `column` | Vertical flex container | [Layout containers](#layout-containers) |
| `grid` | Grid container | [Layout containers](#layout-containers) |
| `stack` | Overlapping layers | [Layout containers](#layout-containers) |
| `box`, `div`, `card`, `section`, `group`, `header`, `footer`, `main`, `article`, `aside`, `nav`, `address`, `figure`, `blockquote`, `dl` | Semantic & generic containers | [Layout containers](#layout-containers) |
| `h1` `h2` `h3` `h4` `h5` `h6` `p` `text` `span` `subtitle` `caption` `figcaption` `dt` `dd` `cite` `time` | Text & semantics | [Text](#text-and-inline-markup) |
| `a` | Inline or block-level hyperlink (`href`, `title`) | [Text](#text-and-inline-markup) |
| `ul`, `ol`, `bullets` | List | [Lists](#lists) |
| `progress`, `meter`, `fieldset`, `label`, `input` | Native editable HTML5 widgets (`input type="checkbox"`) | [HTML5 widgets](#html5-widgets) |
| `details`, `summary` | Disclosure block: with `static`, the summary only; with `static open`, the summary and the body | [Common mistakes](#common-mistakes) |
| `picture`, `source` | Responsive/fallback image container | [Shapes](#shapes-images-dividers-math) |
| `shape` | Native shape | [Shapes](#shapes-images-dividers-math) |
| `img`, `image` | Picture | [Shapes](#shapes-images-dividers-math) |
| `hr`, `divider` | Rule | [Shapes](#shapes-images-dividers-math) |
| `connector` | Native connector line/arrow | [Shapes](#shapes-images-dividers-math) |
| `svg` | Inline vector graphic (native `asvg:svgBlip`) | [Vector graphics](#vector-graphics-icons-and-media) |
| `icon` | Built-in Lucide icon | [Vector graphics](#vector-graphics-icons-and-media) |
| `video`, `audio` | Embedded media with poster | [Vector graphics](#vector-graphics-icons-and-media) |
| `track` | Caption or subtitle track nested in a video | [Vector graphics](#vector-graphics-icons-and-media) |
| `model3d` | Editable PowerPoint 3D model with a static poster | [3D model](#model3d) |
| `diagram` | Mermaid flowchart / sequence diagram as native shapes | [Diagrams](#diagrams) |
| `spacer` | Flexible gap | [Shapes](#shapes-images-dividers-math) |
| `math` | LaTeX equation | [Shapes](#shapes-images-dividers-math) |
| `codeblock`, `pre` | Syntax-highlighted code block | [Code blocks](#code-blocks) |
| `table` | Native table | [Tables](#tables) |
| `chart` | Native chart | [Charts](#charts) |
| `smartart` | Native SmartArt | [SmartArt](#smartart) |
| `<component>`, `<template>` | Reusable static/scripted components with attribute forwarding & named slots | [Composing files](#composing-files) |
| any other tag | Generic container (unsupported HTML tags emit a non-fatal advisory) | See [Common mistakes](#common-mistakes) |

Text placed directly inside a container, outside any element, becomes a body-style text node.

### Layout containers

| Element | Default behaviour | Notes |
|---|---|---|
| `<row>` | Children laid out left to right. | Use `gap`, `align`, `justify`. |
| `<col>` / `<column>` | Children laid out top to bottom. | CSS selects it as `column`. |
| `<grid columns="...">` | Children fill a grid. | `columns` is an integer (`3` = three equal columns) or a list of weights separated by spaces or commas (`"1 2 1"`, `"2fr 1fr"`). The default is two equal columns. `gap` sets spacing. Children can use `span`. |
| `<stack>` | Children overlap, later ones on top. | Use for badges, overlays and centred text on a chart. |
| `<box>`, `<div>`, `<card>`, `<section>`, `<group>` | A column container. | `<group>` also groups its children in PowerPoint. |

Typical attributes: `flex="1"` (grow), `gap="16pt"`, `align="center"`, `justify="space-between"`, `padding="20pt"`. Accepted values for `align` are `start center end stretch baseline`, and for `justify` are `start center end space-between space-around space-evenly`.

CSS selectors match the internal element name. `col` is `column`, `img` is `image`, `hr` is `divider`, and `box`, `div`, `card`, `section` keep their own names.

## Text and inline markup

Elements: `h1 h2 h3 h4 h5 h6 p text span subtitle caption figcaption dt dd cite time`. Block semantic containers: `blockquote` (theme-accent left border + italic default), `figure`, `dl`, `header`, `footer`, `main`, `article`, `aside`, `nav`, `address`.

| Attribute | Meaning |
|---|---|
| `text-style` (alias `variant`) | Theme text style. Default is the tag name for `h1`–`h6`, `subtitle`, `caption`, `figcaption`, `dt`, `dd`, otherwise `body`. |
| `wrap` | `false` disables line wrapping. Default is wrapping. |
| `autofit` | Bare or `true`: shrink the font to fit the box. |

Block-level `<a href="..." title="...">` wrapping a card, box, shape, or image attaches native `a:hlinkClick` (with `tooltip` and `#slide-*` jump support) directly onto the shape/picture and descendant shapes without blocking text editability.

Theme text styles:

| Name | Size (pt) | Weight |
|---|---|---|
| `display` | 44 | bold |
| `title` | 34 | bold |
| `h1` | 28 | bold |
| `h2` | 20 | semibold |
| `h3` | 16 | semibold |
| `h4` | 14.5 | semibold |
| `h5` | 13 | semibold (muted) |
| `h6` | 11.5 | semibold (muted) |
| `subtitle` | 18 | regular (muted) |
| `lead` | 16 | regular |
| `body` | 14 | regular |
| `blockquote` | 14 | regular (muted) |
| `figcaption` | 11 | regular (muted) |
| `dt` | 14 | semibold |
| `dd` | 13.5 | regular (muted) |
| `legend` | 12 | semibold |
| `small` | 12 | regular (muted) |
| `caption` | 10.5 | regular (muted) |
| `label` | 11 | semibold (muted) |
| `stat` | 40 | bold |
| `stat_label` | 13 | regular (muted) |

Inline elements work inside any text-like element:

| Markup | Result |
|---|---|
| `<b>`, `<strong>` | Bold |
| `<i>`, `<em>`, `<cite>`, `<var>` | Italic |
| `<u>`, `<ins>` | Underline (`<ins>` marks inserted text) |
| `<s>`, `<del>` | Strikethrough |
| `<code>`, `<samp>` | Inline monospace with subtle background tint |
| `<kbd>` | Inline monospace keyboard key badge |
| `<small>` | Scaled smaller inline run (~85% of inherited size) |
| `<abbr title="...">` | Underlined abbreviation with tooltip |
| `<q>` | Wraps content in typographic double quotes |
| `<time>` | Inline/text timestamp container |
| `<wbr />` | Zero-width optional line-break opportunity |
| `<mark>` | Highlighted text (`bg="..."` or `style="background: ..."` to set color) |
| `<sup>`, `<sub>` | Superscript, subscript |
| `<a href="url" title="...">` | External hyperlink or internal slide jump (`#slide-3` or `#Slide Name`) with optional tooltip |
| `<br />` | New paragraph |
| `<br soft />` | Line break within the same native paragraph |
| `<m>x^2</m>` | Inline LaTeX |
| `<slide-number />`, `<slide-count />` | Live slide number, total slides |
| `color="primary"` or `style="color: #0F62FE"` on any inline element | Coloured run |

Whitespace is collapsed.

```html
<p size="14">Revenue grew <b color="green">+18%</b> in Q4<sup>1</sup>.
  <a href="https://example.com/report">Read the report</a></p>
```

## Lists

`<ul>`, `<ol>` and `<bullets>` contain `<li>` items. A `<ul>` or `<ol>` inside an `<li>` becomes a nested level.

| Attribute | Values | Default |
|---|---|---|
| `marker` | `bullet`, `number` (`numbered`), `dash`, `none` | `number` for `<ol>`, otherwise `bullet` |
| `type` | `1`, `a`, `A`, `i`, `I` (on `<ol>`) | `1` (`arabicPeriod`) |
| `start` | integer starting index (on `<ol>`) | `1` |
| `reversed` | bare or `true` counts downward (on `<ol>`) | off |
| `value` | integer override on an `<li>` item | sequential |
| `indent` | length | `16pt` |
| `item-gap` (alias `gap`) | length | `6pt` |

```html
<ul marker="dash" item-gap="4pt">
  <li><b>Parse</b> HTML and CSS</li>
  <li>Layout
    <ul><li>Flexbox</li><li>Grid</li></ul>
  </li>
</ul>
```

## Shapes, images, dividers, math

Use `allow-offslide` on an object or group when its placement intentionally extends beyond the canvas. Strict lint still checks text and table fit and warns about other out-of-bounds objects.

### `<shape>`

| Attribute | Values |
|---|---|
| `kind` (aliases `shape` and `type`) | `rect` (default), `rounded`, `ellipse`, `circle`, `chevron`, `pentagon`, `arrow`, `triangle`, `diamond`, `hexagon`, `octagon`, `trapezoid`, `parallelogram`, `star`, `plus`, `left-arrow`, `up-arrow`, `down-arrow`, `line`, `brace-left`, `brace-right`, `brace-up`, `brace-down` |

Children are the shape's label and use [inline markup](#text-and-inline-markup). Style with `bg`, `color`, `line`, `radius`, `text-align`, `valign`, `width`, `height`.

```html
<shape kind="chevron" bg="primary" color="white" text-align="center" valign="middle" width="140pt" height="48pt">Plan</shape>
```

Use `freeform-geometry` on a rectangular `<shape>` to retain an editable DrawingML
path. Its value is JSON with a `paths` array. Each path has a positive integer
`width` and `height` for its coordinate space and a `commands` array starting with
`{"move":[x,y]}`. Commands also accept `{"line":[x,y]}`,
`{"quadratic":[[cx,cy],[x,y]]}`,
`{"cubic":[[cx1,cy1],[cx2,cy2],[x,y]]}`, and `"close"`. Coordinates are
literal integers. Set `no_fill` or `no_stroke` to `true` to disable that paint
on an individual path. The shape's fill and outline apply to the other paths.
When its paths use literal coordinates, decompile can also retain supported
DrawingML guides, adjustment values, handles, connection sites, and custom text
bounds in `native-geometry`. A connector can preserve a native, zero-based site
index with `from-site` or `to-site`. A native path whose points are formulas
rather than literal numbers, or that uses `arcTo`, cannot be recovered: decompile
replaces the whole shape with its bounding rectangle and warns `Custom vector path
(<a:custGeom>) approximated as bounding rectangle`. When only the optional guides,
handles, sites or text bounds are unsupported, decompile keeps the path and warns
about the metadata it dropped.

### `<img>` / `<image>`

| Attribute | Values | Default |
|---|---|---|
| `src` | path relative to the deck | empty |
| `fit` | `contain`, `cover`, `stretch` | `contain` |
| `crop` | `top, right, bottom, left` percentages/fractions | none |

Positive crop values trim the source; negative values extend the source rectangle past the image edge. Use `fit="stretch"` to apply exactly the stated rectangle, or `fit="cover"` to allow additional aspect-ratio cropping.
| `mask-polygon`, `mask-path` | Written by decompile to keep a native picture mask: `mask-polygon` for straight-edged masks, `mask-path` for curved or compound ones. To clip a picture yourself, use CSS [`clip-path: polygon(...)`](css-reference.md#visual). | none |

A `src` ending in `.svg` is embedded as a native vector (see [Vector graphics](#vector-graphics-icons-and-media)). CSS `border-radius` clips the picture to a rounded rectangle, or to an ellipse/circle when the radius is at least half the shorter side (`border-radius: 999pt` makes a circular avatar).

Decompilation retains supported native picture masks as `mask-polygon` or
`mask-path`, including quadratic Bézier segments, without flattening the picture or
discarding its crop. A compound mask keeps its holes in the SVG preview; where
PowerPoint's knockout would differ, decompile reports it. A mask it cannot read
becomes the picture's bounding rectangle with a warning, which `--strict` rejects.
For literal mask paths, supported adjustment values, guides, XY handles, and polar
handles are retained in `native-geometry` and rebuilt as native picture geometry.
SVG previews draw the literal path. Formula-driven path vertices or arc parameters
are unsupported and produce a diagnostic; the picture and its crop still round-trip.

### `<picture>` and `<source>`

`<picture>` selects the first supported `<source>` (`image/svg+xml`, `image/png`, `image/jpeg`, `image/webp`) whose optional `media` query matches the slide size. Use width, height, and orientation conditions as in CSS `@media`. The chosen source's `srcset` can specify width (`480w`) or density (`2x`) candidates, but not both. Presentlib picks the smallest candidate that meets the target, or the largest if none does, regardless of source order. Width selection uses `sizes` when present or the resolved picture width. Export defaults to 1×. Use `presentlib build --image-density 2` or set `LayoutOptions::image_density` in Rust to select assets for a higher density. The child `<img>` provides a fallback and supplies `alt`, `fit`, and `crop`.

## HTML5 widgets

Standard HTML5 status and form-display widgets compile to grouped, directly editable native PowerPoint shapes (`<p:grpSp>`) and matching SVGs:

| Element | Attributes | Output |
|---|---|---|
| `<progress>` | `value`, `max` (default `1.0`) | Rounded track + proportional fill bar (styleable via CSS `accent-color`, `background`, `border-radius`). |
| `<meter>` | `value`, `min`, `max`, `low`, `high`, `optimum` | Rounded track + semantic green/orange/red zone fill (styleable via CSS `background`, `border-radius`, `accent-color`). |
| `<fieldset>` / `<legend>` | optional `<legend>` child | Bordered frame + masked editable legend text shape. |
| `<input type="checkbox">` | `checked`, optional `label`, or wrapped in `<label>...</label>` | Rounded checkbox square + checkmark + editable label text. Other `<input>` types emit an HTML advisory. |

## Vector graphics, icons and media

### `<svg>`

Inline SVG markup, including nested viewports. Give it `width` and `height` or let its `viewBox` determine the aspect ratio (default 120×120 pt). When the box and the `viewBox` differ in shape, PowerPoint draws the SVG the way a browser does: fitted and centred by `preserveAspectRatio` (default `xMidYMid meet`), or stretched with `preserveAspectRatio="none"`. Browser previews display the SVG as an image. Include its styles and artwork in the SVG itself.

```html
<svg width="48pt" height="48pt" viewBox="0 0 24 24">
  <circle cx="12" cy="12" r="10" fill="#0F62FE" />
</svg>
```

The PPTX stores the SVG vector and a PNG fallback for viewers that cannot show it. The fallback handles rounded rectangles, basic shapes and paths including elliptical arcs, local linear and radial gradients, and basic text with available local fonts. It does not reproduce effects such as filters, masks, clip paths, or complex `tspan` styling. Presentlib reports those limitations without removing the original vector from the deck.

### `<icon />`

| Attribute | Meaning | Default |
|---|---|---|
| `name` | Lucide icon name, e.g. `rocket`, `check-circle`, `bar-chart-2`. `_` and `-` are interchangeable. | none |
| `stroke-width` | Line weight | `2` |
| `color` | Stroke colour (theme token or hex), inherited from text colour | text colour |
| `width`, `height` | Size | `24pt` |

About 80 icons are built in (arrows, chevrons, status, charts, files, people, devices, commerce). An unknown name renders nothing and produces an advisory with its source location and a suggested name when available. `--fail-on-unsupported` treats it as an error. Icons are MIT-licensed [Lucide](https://lucide.dev) glyphs.

### `<model3d>`

Embed a local, self-contained binary glTF 2.0 file as an editable PowerPoint 3D model.

```html
<model3d src="cube.glb" poster="cube.png" yaw="35" pitch="-25"
  width="240pt" height="240pt" alt="Blue cube shown from above" />
```

`poster` points to a local PNG. It supplies the static SVG preview and the PowerPoint fallback. The Playground editor can render the GLB at its initial view; it keeps the poster if rendering is unavailable. Prepare the poster to match the initial view. `pitch`, `yaw`, and `roll` rotate about X, Y, and Z in degrees between -360 and 360. The default angle is zero on each axis.

Browser model animation is not supported, and static SVG exports always use the poster. `presentlib inspect --native deck.html` lists each model's identity, asset size and view, and `presentlib verify --native` compares them after a round trip.

The editable object and its camera and placement survive decompilation and rebuild. Decompilation writes an optional `native-view` with the recovered PowerPoint view values and supported scene lighting. It retains ambient, point, spot and directional lights, including their sRGB colors, enabled state, intensity or illuminance ratios, positions, radii and direction angles. `verify --native` compares these settings after rebuilding. Unsupported color encodings, lighting extensions and model-specific animations are reported by the decompiler.

The generated `native-view` JSON stores `lighting.ambient` and a `lighting.lights` array. Each light has a `type` (`point`, `spot` or `directional`), an optional `enabled` flag and its native integer settings. Point and spot lights use `intensity` and `radius`; spot lights also use `spot_angle` and `look_at`. Directional lights use `illuminance`, `angular_radius` and `look_at`. Ratios retain their `numerator` and `denominator`, while colors are three sRGB bytes in red, green, blue order. Static SVG previews continue to display the PNG poster.

[Runnable cube example](../examples/model3d/deck.html)

### `<video>` and `<audio>`

| Attribute | Meaning |
|---|---|
| `src` | Media file relative to the deck: `mp4`, `webm` or `mov` for `<video>`; `mp3`, `wav`, `m4a` or `ogg` for `<audio>` |
| `caption-placement` | `<video>` only: `media` (default) or `slide`, where PowerPoint draws the captions of a `<track>` |
| `poster` | Image shown before playback. A dark play-button card is generated when absent. |
| `autoplay` | Start automatically when the slide appears |
| `loop` | Repeat playback |
| `muted` | Mute audio |

The file is embedded in the `.pptx`, so the output can be large. Default size is 320x180 pt (video) and 260x56 pt (audio). The SVG preview shows the poster with a play button.

When `src` is omitted, list local `<source src="…" type="…">` children. Presentlib selects the first available file whose extension and optional MIME type are supported for that element. An explicit parent `src` takes precedence. This is compile-time selection; Presentlib does not test codecs, fetch remote URLs, or transcode the chosen file.

Add a local UTF-8 WebVTT file as a child of `<video>` to make captions selectable in PowerPoint and the Studio and Playground presenters.

PowerPoint caption placement is recorded as `caption-placement="media"` (default) or `"slide"` on `<video>`. Browser playback uses the video element's caption placement; it does not reproduce slide-wide placement.

| `<track>` attribute | Meaning |
|---|---|
| `src` (required) | Local `.vtt` file relative to the deck. |
| `label` (required) | Display name for the track. |
| `kind` | `captions` or `subtitles`; defaults to `subtitles`. |
| `srclang` | Language tag, such as `en` or `fr-CA`. |
| `default` | Select this track by default in browser playback. At most one track per video can be default. |

```html
<video src="apollo11-liftoff.mp4" poster="apollo11-liftoff-poster.jpg">
  <track kind="captions" src="apollo11-liftoff.en.vtt" srclang="en" label="English" default />
</video>
```

A track file that does not start with a `WEBVTT` header warns, so `--strict` fails. PowerPoint uses its own caption setting. Decompile preserves embedded WebVTT bytes, labels, and languages, and keeps the `kind` and `default` authored in Presentlib. [PowerPoint Track Part](https://learn.microsoft.com/en-us/openspecs/office_standards/ms-pptx/dc11428a-4c7e-4e40-a94d-e78631c54bd5)

## Diagrams

`<diagram>` defaults to compiling a Mermaid subset into native, editable PowerPoint shapes and connectors. The content is raw text, so `-->` is safe to write. The element fills its parent width and is 240 pt tall unless you set `height` or `flex`. CLI builds and Studio can also render diagrams with [draw.io, Mermaid, or a custom provider](diagram-providers.md).

```html
<diagram height="220pt">
  flowchart LR
    A[Client] -->|HTTPS| B{Gateway}
    B -->|ok| C[(Postgres)]
    B -.->|retry| A
    style C fill:#0F62FE,color:#FFFFFF
</diagram>
```

**Flowcharts** (`flowchart` or `graph`, directions `TD TB BT LR RL`):

| Syntax | Meaning |
|---|---|
| `A[text]` `A(text)` `A([text])` `A{text}` `A[(text)]` `A((text))` | Rectangle, rounded, pill, diamond, cylinder, circle |
| `-->` `---` `-.->` `==>` `<-->` | Arrow, line, dashed arrow, thick arrow, double arrow |
| `-->|label|`, `-- label -->` | Edge label |
| `A --> B --> C`, `A & B --> C` | Chained edges, fan-in/out |
| `subgraph Title` ... `end` | Titled group box |
| `style id fill:#hex,stroke:#hex,color:#hex`, `classDef`, `class`, `:::name` | Per-node colours |

Layout is automatic (layered, cycles are routed back, and edges that skip a layer are routed around the nodes between). Everything is scaled to fit the element, so very large graphs get small text.

**Sequence diagrams** (`sequenceDiagram`): `participant A as Name`, `actor`, messages `->>` (solid), `-->>` (dashed), `->`, `-->`, self-messages, `+`/`-` activation markers (`A->>+B: hi`, `B-->>-A: ok`), and `Note right of A: text`, `Note left of A: text`, `Note over A,B: text`.

Not supported: other Mermaid diagram types, `loop`/`alt`/`opt` blocks, click handlers and theming directives. An unrecognized diagram header, such as `classDiagram`, reports the lint warning `<diagram> failed to compile: unsupported or unrecognized diagram header` and renders an empty box. Inside a supported diagram, each `loop`, `alt`, `else`, `opt`, `par` or `end` line gives an advisory, such as `<diagram>: unsupported Mermaid sequence directive "loop"`, and the block's messages are drawn as plain messages. Advisories don't fail `lint --strict`.

### `<connector />`

Connects two elements by `id` (`from="#a" to="#b"`) or explicit coordinates (`x1`, `y1`, `x2`, `y2`):

| Attribute | Values | Default |
|---|---|---|
| `from`, `to` | Element IDs (optional leading `#`) | none |
| `from-anchor`, `to-anchor` | `top`, `right`, `bottom`, `left`, `center` | auto |
| `points` | Space-separated `x,y` pairs in slide points for an explicit polyline | none |
| `routing` | `straight`, `elbow` (`bent`), `curved` | `straight` |
| `elbow-bend` | Fraction from 0 to 1 along the first axis of a two-bend elbow | 0.5 |
| `arrow` | `end`, `start`, `both`, `none` | `end` |
| `dashed` | bare or `true` | off |
| `label` | midpoint text label | none |

Cardinal attachments on supported rectangles, rounded rectangles, ellipses,
diamonds, text boxes, and container boxes stay attached when you move their
targets in PowerPoint. Layout warnings identify ambiguous IDs and unsupported
attachment sites. Diagram routes that fit a PowerPoint connector preset can
attach too. Other diagram routes retain their authored paths.

### `<hr>` / `<divider>`

| Attribute | Values | Default |
|---|---|---|
| `orientation="vertical"` or bare `vertical` | vertical rule | horizontal |
| `thickness` | length | `1pt` |

Colour comes from `border-color`, which defaults to the theme `border` colour.

### `<spacer />`

Grows to fill free space (`flex-grow: 1`). Give it `width` or `height` for a fixed gap.

### `<math>`

Block LaTeX. The element text is the formula.

```html
<math>E = mc^2</math>
```

Set `:root { --font-math: "IBM Plex Math"; }` to choose the equation font. The face must be available to the renderer or provided as a local `@font-face`. This does not change the surrounding text or `\text{…}` inside equations. Without an override, PowerPoint runs use Cambria Math; previews fall back to Liberation Serif when Cambria Math is not available. Display math in a stretching column uses the column width, so `text-align: left` or `right` moves the equation to that edge. Supported forms include `\tfrac12`, `\bar{x}`, `\overset{n}{x}`, and `\xrightarrow{f}`.

Keep the rows of a derivation in one `\begin{aligned} … \end{aligned}` block, with an alignment tab written as `&amp;` before each equals sign. Rows of unequal length line up in PowerPoint, in the SVG preview and in width checks, and decompile keeps the tabs. In a template text slot, `margin-top` and `margin-bottom` on a display `<math>` set the space above and below it; both default to zero. See [Display equations in a template text slot](guide/03-content.md#display-equations-in-a-template-text-slot).

## Code blocks

`<codeblock>` and `<pre><code class="language-...">` render syntax-highlighted code as editable PowerPoint shapes and matching SVGs using a zero-dependency built-in tokenizer (`rust`, `python`, `javascript`, `typescript`, `html`, `css`, `json`, `bash`, `sql`, `yaml`, `toml`, `go`, `c`, `cpp`, `java`).

```html
<codeblock lang="rust" title="src/main.rs" line-numbers highlight="2,4-5">
  fn main() {
      println!("Hello, presentlib!");
  }
</codeblock>
```

| Attribute | Values | Default |
|---|---|---|
| `lang` (alias `language`, or `class="language-..."` on `<code>`) | language name | plain |
| `title` | optional header bar label (e.g., filename) | none |
| `line-numbers` | bare or `true` | off |
| `highlight` (alias `highlight-lines`) | 1-based lines/ranges, e.g. `"2,4-6"` | none |
| `theme` (alias `code-theme`) | `light`, `dark` | auto from deck theme |

## Accessibility metadata

Add `alt="description"` to an informative picture, SVG, icon, shape, chart,
SmartArt object, or diagram. Use `decorative` for an object that carries no
information. PowerPoint exposes these settings in its Reading Order pane, and
the SVG preview carries the corresponding accessible label or hidden state.
Giving a generated diagram accessibility metadata groups its native components
so the description applies to the diagram as a whole.

Run `presentlib lint deck.html --accessibility --strict` to check for missing
descriptions and conflicting attributes.

## Tables

```html
<table borders="horizontal" header-fill="surface" zebra col-widths="2, 1, 1">
  <caption>Quarterly summary</caption>
  <colgroup><col width="50%" /><col width="25%" /><col width="25%" /></colgroup>
  <thead><tr><th scope="col">Region</th><th align="right">Revenue</th><th align="right">Growth</th></tr></thead>
  <tbody>
    <tr><td>EMEA</td><td align="right">$4.2M</td><td align="right">+12%</td></tr>
  </tbody>
  <tfoot><tr><td>Total</td><td align="right">$4.2M</td><td align="right">+12%</td></tr></tfoot>
</table>
```

![Preview of a slide with two native tables: a ranked table of the ten largest electricity producers with total rows in its footer, and a UK table that merges its source groups into tall cells](images/reference/tables.png)

*Preview of the "Tables" slide in [`examples/guide/04-data-visualization/charts-tables.html`](../examples/guide/04-data-visualization/charts-tables.html). The left table uses `caption`, `colgroup`, `scope` and a two-row `tfoot`. The right table uses `borders="all"`, `header-fill="primary"`, `rowspan` group cells and a `colspan` total row. Previews approximate PowerPoint.*

| Attribute | Values | Default |
|---|---|---|
| `borders` | `all`, `none`. Any other value, including `horizontal`, gives horizontal rules. | horizontal |
| `header-fill` | colour or theme token | none |
| `zebra` | bare or `true` | off |
| `col-widths` | comma-separated numbers | equal |

Rows live in `tr` (inside `thead`, `tbody`, or `tfoot`, which sets PowerPoint `lastRow="1"`). `<caption>` adds an editable caption box above the table (or below with CSS `caption-side: bottom`). `<colgroup>` / `<col width="..." style="width: ...">` sets proportional column widths when `col-widths` is omitted. Cells are `th` (header, optional `scope="col|row"`) or `td`. Cells support `colspan`, `rowspan`, `bg` (fill), `color` (text color), `border-color`, and `align` (`left`, `center`, `right`). A cell with `rowspan="0"` extends through the remaining rows in its `thead`, `tbody`, or `tfoot` group, up to the 64-row span limit. Cell content is inline markup in a single paragraph.

For richer tables, use `col-widths="auto"`, cell `padding` and `valign`,
per-side `border-top-color`, `border-right-color`, `border-bottom-color`, and
`border-left-color` attributes, and multiple `<p>` elements in a cell.
Use a template expression in `bg` to apply a conditional fill at build time.

Place `<data-bar value="91" max="100" color="primary" />`, `<sparkline
values="78,84,83,88,91" color="primary" />`, or a visual such as a shape,
image, or chart inside a cell. The exported table remains native and the
visuals are editable slide objects. Reposition a visual if you resize a cell
after export.

## Charts

```html
<chart kind="column" categories="Q1, Q2, Q3, Q4" show-values="true" flex="1">
  <series name="Revenue" color="primary" values="12, 18, 24, 31" />
  <series name="Cost" color="neutral" values="8, 10, 13, 15" />
  <legend pos="bottom" />
</chart>
```

![Preview of the chart gallery's first slide, six native charts that compare categories: a column chart of global temperature by decade, a bar chart of under-5 mortality by region in 1990 and 2024, a stacked column chart of electricity by source in six countries, a stacked bar chart of published and unpublished major project cost, a 100 percent stacked column chart of the fossil share of power in seven countries and a 100 percent stacked bar chart of emergency department waits in eight Scottish health boards](images/reference/chart-gallery.png)

![Preview of the chart gallery's second slide, six native charts of change over time: a line chart of Scotland's monthly A&E four-hour performance against the 95% standard, an area chart of global sea-level rise since 1993, a stacked area chart of under-5 deaths by region, a combo chart of EU fossil and wind and solar generation on one axis, a waterfall of the change in TfL journeys from 2018/19 to 2025/26 and a radar chart of monthly CO₂ at Mauna Loa in 2025](images/reference/chart-gallery-2.png)

![Preview of the chart gallery's third slide, six native charts of parts and relationships: a pie chart of major project delivery ratings, a doughnut chart of TfL journeys by service with the total in the hole, a treemap of published project cost by category, a funnel of this repository's CI runs, a scatter chart of temperature against CO₂ with a linear trendline and a bubble chart of child mortality against life expectancy by region on a log axis](images/reference/chart-gallery-3.png)

*Previews of the first three slides of [`examples/charts_gallery.html`](../examples/charts_gallery.html), which draws all 21 chart kinds, one per card: the 15 `kind` values in the table below, the [waterfall, funnel and treemap](#waterfall-funnel-and-treemap) kinds, and on its fourth slide the [histogram, box-and-whisker and sunburst](#histogram-box-and-whisker-and-sunburst) kinds. Each card names the markup it uses, and every value comes from a data file committed under `examples/guide/`: public datasets and this repository's CI history. Each chart is a native PowerPoint chart with an embedded workbook. Previews approximate PowerPoint.*

### `<chart>` attributes

| Attribute | Values | Default |
|---|---|---|
| `kind` (alias `chart-type`) | `column`, `bar`, `stacked_column`, `stacked_bar`, `stacked_column_100`, `stacked_bar_100`, `line`, `area`, `stacked_area`, `pie`, `doughnut` (`donut`), `scatter`, `bubble`, `radar`, `combo`. Hyphens work in place of underscores. The ChartEx kinds `waterfall`, `funnel`, `treemap`, `histogram`, `box-whisker` and `sunburst` take [`<item>` children](#waterfall-funnel-and-treemap) instead. Unknown values give `column`. | `column` |
| `title` | text | none |
| `categories` (alias `labels`) | comma-separated list | none |
| `colors` | comma-separated colours or tokens, used per series or per slice | theme palette |
| `values` | comma-separated numbers. Shorthand for one series when there are no `<series>` children, used with `name`. | none |
| `show-legend` | `false` hides the legend | shown |
| `show-values` | bare or `true` shows data labels | off |
| `show-percent` | bare or `true` shows percentages on labels | off |
| `label-color` | colour for data labels | auto |
| `format` | number format for data labels | none |
| `hole` | doughnut hole size, 10 to 90, optional `%` | `65` |
| `gap-width` | Gap between categories as a percentage of one bar or column width, from 0 to 500. Also applies to columns in combo charts. | `80` |
| `first-angle` | pie and doughnut start angle in degrees | `0` |

### Child elements

| Element | Attributes |
|---|---|
| `<categories>` | Comma-separated labels, with optional CSV-style double quotes. |
| `<series>` | `name`, `color`, `values`, `kind` (`column`, `line`, `area` for `combo` charts), `axis` (`right` / `secondary`), `x` (alias `x-values`, for `scatter` and `bubble`), `sizes` (for `bubble`), `marker` (`none`, `circle`, `square`, `diamond`, `triangle`, `auto`), `smooth="true"` (curve line or scatter segments), `show-values` (`false` hides), `label-points` (0-based indices), `label-color`, `format`. `labels` and `colors` fill the chart-level lists if those are empty. Accepts `<trendline>` children. |
| `<trendline>` | Child of `<series>`: `type` (`linear`, `exponential`, `logarithmic`, `polynomial`, `power`, `moving-average`), `order` (polynomial degree 2–6), `period` (moving average window), `color`, `dashed` (`true` default), `label`, `display-eq`, `display-r2`. |
| `<axis>` | `pos` (`left` default, `bottom` or `x`, `top`, `right`), `title`, `visible`, `gridlines`, `major-gridlines`, `minor-gridlines`, `min`, `max`, `major-interval` (alias `major-unit`), `minor-interval` (alias `minor-unit`), `label-interval` (category axes: label every nth category, counting from the first; without it the preview leaves out overlapping labels, while PowerPoint may rotate every label or choose its own interval), `tick-direction` (`none`, `inside`/`in`, `outside`/`out`, `cross`), `minor-tick-direction`, `autoscale` (`locked` default vs `auto` for PowerPoint Edit Data rescaling), `scale` (`linear`, `log`), `log-base`, `gridline-color`, `gridline-width`, `gridline-dash` (`solid`, `dashed`, `dotted`). |
| `<ref-line>` | `axis` (`left`, `bottom`), `value`, `label`, `color`, `dashed` (`true` default). |
| `<legend>` | `visible`, `pos` (`bottom` default, `top`, `left`, `right`). |
| `<datalabels>` (alias `<data-labels>`) | `visible`, `color`, `show-percent`, `format`, `position` (`above`, `below`, `left`, `right`). Line and combo-line series default to `right`. Scatter series default to `above`. |
| `<plot-area>` | `x`, `y`, `w`, `h` as fractions of the full chart frame, including the space used by its legend and title (defaults `0.08 0.08 0.84 0.82`). |

For labels containing commas, use `categories='"Paris, France", London'` or `<categories>"Paris, France", London</categories>`. Double a quote inside a quoted label, as in `"A ""quoted"" label"`.

Standard chart text inherits `lang`, `dir`, and CSS `font-family`. On horizontal category axes, `dir="rtl"` puts the first category on the right. Use `<axis pos="right" />` to put a single vertical value axis on the right.

- Use `<series connect-points marker="diamond" … />` to draw both a line and markers in one scatter series. Without `connect-points`, scatter draws markers only, except `marker="none"` retains the line-only behavior. Use `smooth` to curve the line.
- Use `<series label-position="above" … />` to override the chart-wide label position on line (including combo-line), scatter, bubble, or radar series. Positions are `above`, `below`, `left`, and `right`. `label-points` selects which points show labels; `format` controls how their values are displayed.
- Use `<axis scale="log" format="0E+0" … />` to show a tick like `1E-6` without transforming the series values. Standard value axes also accept formats such as `0.000000` or `0%`. Native charts store the Excel number format; SVG previews support the numeric formats used by data labels, including simple scientific notation.
- Set `<ref-line label="Target" label-size="14pt" … />` to size its label independently of the axis tick labels.
- Standard chart data-label colours resolve to RGB when the deck builds. This preserves the displayed colour across native round trips, even when the rebuilt deck does not carry the original master.

For a locked value axis, presentlib records which bounds and intervals it computed. Decompile can then leave those settings implicit in the rebuilt source. Older PPTX files without this information retain the values stored in the package.

Charts are native OOXML charts. [`examples/charts_gallery.html`](../examples/charts_gallery.html) draws one chart of each kind, and [`examples/data_driven.html`](../examples/data_driven.html) fills a column chart from a CSV file when the deck builds.

### Chart uncertainty and category data

Inside a series, add `<error-bars type="fixed" value="2" />`,
`<error-bars type="percentage" value="10" />`, or
`<error-bars type="custom" plus="1,2" minus="0.5,1" />`.
A scatter series can declare one set per axis using `axis="x"` and `axis="y"`. The default uses the value axis. Use `direction="plus|minus|both"` to choose the sides, with `both` as the default.
Custom ranges have one slot per series point. Leave a slot blank for a missing point. A one-sided declaration can omit the unused range. Use `color` to set the stroke; clustered columns default to a darker shade of the series colour and put value labels at the base of the column, away from the uncertainty cap.
Previews draw error bars on scatter, column, bar, line, area and combo charts, including stacked category charts. Custom amounts are editable workbook columns in PowerPoint's Edit Data.

Add `<data-table />` to a category bar, column,
line, or area chart to show series values under the plot. A data table requires
one axis group and no per-series chart kind overrides.

### Waterfall, funnel, and treemap

Use `<chart kind="waterfall|funnel|treemap">` with `<item label="..." value="..." />`
children. Mark a waterfall total or subtotal with `total`. Funnel and treemap
values are nonnegative. For treemaps use `path="Group/Item"` to express
hierarchy. A treemap needs at least one positive value. PowerPoint 2016 or
later shows these as native charts with an embedded workbook. Earlier
versions display a placeholder.

### Histogram, box-and-whisker, and sunburst

These are ChartEx kinds too, with the same viewer support. PowerPoint computes
the bins, quartiles and ring totals from the editable workbook, and the
previews draw the same results.

| Kind | Data | Attributes |
|---|---|---|
| `histogram` | One `<series values="...">` of raw observations, or `values` on the chart | `bin-width`, a positive bin size. Native ChartEx does not support `<ref-line>`. |
| `box-whisker` | One `<item label="Ward A" value="12" />` per observation. Items with the same `label` form one box. | `quartile-method`: `inclusive` (default) or `exclusive` |
| `sunburst` | Nested `<item label="...">` elements with `value` on the leaves only, or flat `<item path="Food/Fruit/Apples" value="12" />` leaves. Use one form per chart. | `show-values` |

```html
<chart kind="histogram" bin-width="5" alt="Travel times in five-minute bins">
  <series name="Minutes" values="-2, 0, 1, 5, 9, 10" />
</chart>
```

A sunburst is at most 16 levels deep and 4,096 items. A `value` on an item
that has children, or nested items mixed with `path=` items, is ignored with
an advisory. [Chapter 4](guide/04-data-visualization.md#histogram) has an
example of each kind.

### Chart callouts

Add `<callout series="0" point="1" dx="12pt" dy="-20pt">Peak demand</callout>`
inside an ordinary column or line chart. The series and point indexes are
zero-based. Offsets are relative to the point. PowerPoint exports the leader
and label as editable slide objects. If you change chart data in PowerPoint,
reposition the callout as needed.

## SmartArt

SmartArt produces native, editable PowerPoint SmartArt diagrams. There are three ways to author one. The same layouts, styles and items apply to all three.

![Preview of a slide that draws the four stages of the presentlib compiler three ways: a chevron smartart element in the gradient quick style, an arrow-process list in the subtle quick style and a CSS-driven steps diagram in the outline quick style](images/reference/smartart-process.png)

*Preview of [`examples/smartart_gallery.html`](../examples/smartart_gallery.html), slide 1. It writes the same four items, the stages of the presentlib compiler, in the three authoring forms below: a `<smartart>` element (`chevron`, `gradient` quick style), a `smartart` attribute on a list (`arrow-process`, `subtle`) and CSS-driven SmartArt (`steps`, `outline`). Previews approximate PowerPoint.*

### 1. Explicit element

```html
<smartart type="chevron" quick-style="gradient" height="90pt" alt="The presentlib compiler in four stages">
  <item title="Parse">HTML and CSS into the IR</item>
  <item title="Style">Cascade and theme tokens</item>
  <item title="Layout">Flexbox, grid and text shaping</item>
  <item title="Write">Native PPTX and an SVG preview</item>
</smartart>
```

### 2. `smartart` attribute on a list

```html
<ul smartart="arrow-process" quick-style="subtle" colors="navy, primary, purple, teal" height="90pt">
  <li><p>Parse</p><p>HTML and CSS into the IR</p></li>
  <li><p>Style</p><p>Cascade and theme tokens</p></li>
  <li><p>Layout</p><p>Flexbox, grid and text shaping</p></li>
  <li><p>Write</p><p>Native PPTX and an SVG preview</p></li>
</ul>
```

### 3. CSS-driven

Put `smartart: <layout>;` on a container, list, or group of boxes in CSS. The children become the items. See the [CSS Reference](css-reference.md#smartart-properties).

```html
<row class="css-steps" height="98pt">
  <box><p>Parse</p><p>HTML and CSS into the IR</p></box>
  <box><p>Style</p><p>Cascade and theme tokens</p></box>
  <box><p>Layout</p><p>Flexbox, grid and text shaping</p></box>
  <box><p>Write</p><p>Native PPTX and an SVG preview</p></box>
</row>
```

```css
.css-steps { smartart: steps; smartart-style: outline; gap: 14pt; }
```

### Container attributes

| Attribute | Values | Default |
|---|---|---|
| `type` (aliases `kind`, `layout`) | A layout name from the table below. Used on `<smartart>` only. | `chevron` |
| `quick-style` (alias `preset`) | `flat`, `subtle`, `elevated`, `outline`, `gradient` | `flat` |
| `color-scheme` (alias `scheme`) | `colorful`, `monochrome`, `accent-gradient`, `dark-outline` | `colorful` |
| `colors` | Comma-separated theme tokens or hex colours, used to colour items in turn | `primary, purple, teal, navy, orange, red, neutral` |
| `direction` (alias `dir`) | `ltr`, `rtl` | `ltr` |
| `gap` | Space between shapes | layout default |
| `x-axis` (alias `top-label`), `y-axis` (alias `left-label`) | Axis titles for `titled-matrix`. Can be combined with individual row and column labels. | none |
| `x-axis-labels`, `y-axis-labels` | Two labels for the columns or rows of a titled matrix, separated by a vertical bar as in `x-axis-labels="Same unit &#124; Different units"` | none |
| `height` | Diagram height. When `auto`, the layout's default height is used. | `auto` |

Aliases accepted for the style and colour values:

- **Quick style:** `flat` (`simple`, `default`), `subtle` (`subtle-effect`, `soft`), `elevated` (`moderate`, `moderate-effect`, `shadow`, `card`), `outline` (`outlined`, `wireframe`), `gradient` (`polished`, `intense`).
- **Colour scheme:** `colorful` (`multi`, `default`), `monochrome` (`mono`, `tint`, `shades`), `accent-gradient` (`gradient`, `blend`, `ramp`), `dark-outline` (`outline`, `light`).

An unrecognised `quick-style` or `color-scheme` falls back to the default and prints an advisory, for example `Unknown quick-style='fancy' on <smartart> (using the default quick style)`. The advisory does not fail `--strict`.

### Item attributes

| Attribute | Meaning |
|---|---|
| `title` (alias `label`) | Item heading. If absent, an `h1` to `h6` child is used, otherwise the first paragraph of the item. |
| `role` | `node` (default) or `assistant` (alias `asst`). A bare `assistant` attribute also works. An assistant is a side branch in `org-chart`. |
| `img` (aliases `image`, `src`) | Image path. A child `<img src>` also works. Used by the picture layouts. |
| `href` | Hyperlink for the item. |
| `class`, `style` | Per-item styling, for example `.highlight { background: green; color: white; }`. |

Nested `<item>` (or `<li>`) elements are child items. The rest of an item's content, after the title, is the body text and supports [inline markup](#text-and-inline-markup).

### Layouts

Each layout has a canonical name plus aliases. Names are case-insensitive and `_` is treated as `-`.

| Family | Layout | Aliases | Default height (pt) |
|---|---|---|---|
| Process | `chevron` | `chevron-process`, `basic-chevron`, `basic-chevron-process` | 145 |
| Process | `arrow-process` | `process`, `basic-process`, `flow` | 145 |
| Process | `steps` | `stepped-process`, `step-process` | 145 |
| Process | `timeline` | `basic-timeline`, `circle-timeline` | 185 |
| List | `horizontal-list` | `h-list`, `horizontal-bullet-list` | 200 |
| List | `vertical-list` | `v-list`, `list`, `vertical-box-list` | 240 |
| List | `accent-list` | `vertical-accent-list`, `accent` | 240 |
| Hierarchy | `org-chart` | `orgchart`, `org`, `hierarchy`, `tree` | 260 |
| Hierarchy | `horizontal-hierarchy` | `h-hierarchy`, `horizontal-org-chart` | 260 |
| Cycle | `cycle` | `basic-cycle`, `ring`, `loop` | 270 |
| Cycle | `radial` | `radial-cycle`, `hub`, `hub-and-spoke` | 270 |
| Matrix | `matrix` | `basic-matrix`, `quadrant`, `grid-matrix`, `2x2` | 250 |
| Matrix | `titled-matrix` | `axis-matrix`, `quadrant-matrix` | 250 |
| Pyramid | `pyramid` | `basic-pyramid` | 250 |
| Pyramid | `inverted-pyramid` | `reverse-pyramid` | 250 |
| Pyramid | `funnel` | `basic-funnel` | 250 |
| Relationship | `venn` | `basic-venn`, `overlap` | 250 |
| Relationship | `converging` | `converging-arrows`, `relationship` | 250 |
| Relationship | `target` | `basic-target`, `concentric`, `bullseye` | 270 |
| Relationship | `equation` | `basic-equation`, `formula` | 145 |
| Picture | `picture-strips` | `picture-strip`, `photo-strips` | 240 |
| Picture | `captioned-pictures` | `picture-grid`, `photo-cards`, `pictures` | 200 |
| Picture | `picture-accent` | `picture-accent-list`, `avatar-list` | 240 |

Notes:

- `org-chart` uses nested items for reports and `role="assistant"` for assistants.
- `radial` puts the root item in the centre and its children around it.
- `titled-matrix` shows `x-axis` and `y-axis` labels.
- Picture layouts draw each item's image. An item without an image is drawn as an empty tile.
- `presentlib lint` reports SmartArt text that does not fit.

[`examples/smartart_gallery.html`](../examples/smartart_gallery.html) shows all 23 layouts, grouped by family over ten slides, and uses every quick style and colour scheme. Each diagram is captioned with the markup that draws it, and each slide names its sources. [`smartart_gallery.css`](../examples/smartart_gallery.css) holds the CSS-driven `steps` and `matrix` rules and a per-item `.highlight` rule.

## Common mistakes

The parser accepts almost anything, so mistakes often produce a slide that builds but looks wrong.

| Mistake | What happens | Fix |
|---|---|---|
| Unsupported HTML tag (such as `<canvas>`, `<iframe>`, `<form>`, `<select>`, `<input type="text">`) | Lowered as a generic box and reports a non-fatal `advisory` diagnostic with line/column | Use a supported native element from the [index](#element-index) |
| `<details>` | Unmarked details render expanded, with an advisory. `<details static>` renders only its first `<summary>` (or “Details” if omitted); `<details static open>` includes the body. | Choose the state at build time; there is no slide-show toggle. |
| `<style>` or `<script>` inside a `<slide>` | Advisory. The style is ignored. Scripts use the shared deck scope. | Put `<style>` and `<script>` at deck level |
| `size` or `theme` on `<slide>` | Advisory. The deck settings apply. | Put them on `<deck>` |
| `align="center"` expecting centred text | Aligns children across the container | Use `text-align="center"` for text |
| `borders="horizontal"` on a table | Works because it is the fallback | Use `all` or `none` for other styles |
| `**bold**`, `{color:text}` | Printed literally | Use `<b>` and `color` |
| `quick-style="fancy"` | Advisory. Uses the default quick style. | Use a listed value |
| `<legend>`, `<donut>`, `<stacked_bars>` outside a chart | Generic container | `<legend>` is only valid inside `<chart>`. For a legend entry use the `legend-item` component. |

Run `presentlib lint deck.html --strict` to catch text overflow and elements outside the slide. See the [API Reference](api-reference.md).

## Native PowerPoint authoring controls

| Target | Attributes |
|---|---|
| Text and lists | `paragraph-margin`, `first-line-indent`, and `hanging-indent` accept point lengths. `tab-stops="48pt:left,120pt:decimal"` sets native tab positions. `bullet-char` takes one character or `none`. `numbering` accepts `decimal`, `decimal-paren`, `lower-alpha`, `upper-alpha`, `lower-roman`, or `upper-roman` with optional `numbering-start`. |
| Text boxes and lists | `text-columns="2"` and `text-column-gap="16pt"` set native column flow. `text-writing` accepts `vertical`, `vertical-270`, and `stacked`. Give native text boxes an explicit height when setting column flow. |
| Text warp | Set `text-warp="arch-up"` or `text-warp="arch-down"` on editable text to write a native DrawingML warp. `text-warp-adjustment="adj=42%,adj2=77%"` sets or preserves named guide values in PowerPoint's 0–100 percent range. PowerPoint renders the warp; SVG and browser previews keep the text unwarped and report that difference as an advisory. |
| Animations | Use `animate-sequence` for a JSON array of ordered effects. See [object animations](animations.md) for CSS presets, object triggers and motion paths. Legacy `animate-by="paragraph"` and `animate-group="name"` still work. |
| Corporate layouts | `show-master-artwork="false"` toggles master artwork on a slide. Use a placeholder type or `idx:N` to bind a specific slot. `presentlib inspect --native` lists the template layouts and placeholder bounds. |
| Preset shapes | Set `corner-adjustment` on rounded rectangles up to 50%, `tip-adjustment` on chevrons and block arrows, and `shaft-adjustment` on block arrows up to 100%. Use a percentage. |
| Connectors | Set `line-cap="butt|round|square"` and `line-join="miter|round|bevel"`. `arrow-start` and `arrow-end` accept `none`, `triangle`, `stealth`, `diamond`, `oval`, or `open`. Add `-width` or `-length` with `small`, `medium`, or `large`. |

Use `presentlib inspect --native deck.html` to list authored native controls
with their slide, element, source position, and support status. An
`approximated` control has a static preview that differs from native PowerPoint
behavior. Unsupported values produce an advisory.

`presentlib verify --native deck.html` adds matching slide XML occurrences and
marks signatures retained or lost after a decompile and rebuild. Add `--json`
for machine readable output. This comparison counts matching XML signatures on
the same slide, so identical settings on different objects can share evidence.
Inspect the native PowerPoint slideshow for timing, editing, and text flow.

Keep the authored deck when you need to regenerate these controls. A decompile
and rebuild keeps text columns, writing modes, paragraph indents, tab stops,
list numbering, nested lists with their markers, preset shape adjustments and
paragraph animations. Run native
verification on your deck to see which signatures survive. [Extension example](../examples/guide/08-integration/extensions/README.md)
