# 7. Templates and reuse

This chapter covers building on existing presentation assets. A deck can inherit the theme, slide masters and layouts of a corporate `.pptx` or `.potx` template, bind its elements to the template's placeholders, define reusable slide chrome with `<layout>` and `<slot />`, copy approved slides from another deck, and decompile a presentation back into editable HTML and CSS.

- [Corporate templates](#corporate-templates)
- [Placeholders](#placeholders)
- [Conformance](#conformance)
- [Reusable HTML layouts](#reusable-html-layouts)
- [Slide reuse](#slide-reuse)
- [Decompiling PowerPoint presentations](#decompiling-powerpoint-presentations)
- [Complete example: template generation, consumption, and reuse](#complete-example-template-generation-consumption-and-reuse)
- [Edge cases and considerations](#edge-cases-and-considerations)
- [See also](#see-also)

The diagram shows how a template reaches the slides. The template supplies a theme and layouts, each layout has placeholders (slots), and a slide picks a layout and binds its elements to those placeholders.

```mermaid
flowchart LR
  T[Template .pptx or .potx] --> Th[Theme colors and fonts]
  T --> M[Slide masters]
  M --> L1[Layout: Title Slide]
  M --> L2[Layout: Chart and Table]
  L1 --> P1[ctrTitle and subTitle placeholders]
  L2 --> P2[title, chart and tbl placeholders]
  P1 --> S1[Slide with layout Title Slide]
  P2 --> S2[Slide with layout Chart and Table]
  Th --> S1
  Th --> S2
```

The examples in this chapter come from [`examples/guide/07-templates-and-reuse/`](../../examples/guide/07-templates-and-reuse). It builds a corporate template from HTML, then a deck on that template about the UK Government Major Projects Portfolio. The [complete example](#complete-example-template-generation-consumption-and-reuse) shows how the parts fit together.

## Corporate templates

An organization's decks usually follow an existing corporate identity: an exact color palette, approved typography, logo placements and predefined master layouts. Rather than recreate these styles in CSS, presentlib can take an existing `.pptx` or `.potx` template.

### Attaching a template

Attach a template with the `template` attribute on `<deck>`, or with `--template` on the command line. The example deck attaches the template that its build generates:

```html
<deck title="Government Major Projects Portfolio: delivery confidence at 31 March 2026"
      author="Portfolio office" template="corporate-template.pptx" lang="en-GB">
  <link rel="stylesheet" href="portfolio.css" />
  <script src="portfolio.js"></script>
```

To pass the template at build time:

```text
$ presentlib build deck.html --strict --template corporate-template.potx -o build/deck-from-potx.pptx
wrote build/deck-from-potx.pptx (5 slides in 260.5ms)
```

The `--template` argument takes precedence over the `template` attribute. A `.potx` works wherever a `.pptx` template does. The output is always a `.pptx` presentation.

### Starting from a template

To start a new deck on a template, let `init` set the project up from it:

```text
$ presentlib init --template corporate-template.potx my-deck
created my-deck/template/corporate-template.potx
wrote my-deck/template/TEMPLATE.md
wrote my-deck/template/template.json
created my-deck/template/.gitignore
created my-deck/template-policy.json
created my-deck/theme.css
created my-deck/deck.html

Read my-deck/template/TEMPLATE.md before writing slides.
```

| File | What it holds | In git |
|---|---|---|
| `template/` | A copy of the template; `TEMPLATE.md`, the brief; `template.json`, the same brief as JSON; `previews/index.html`, a contact sheet of every layout | Ignored, because it is derived from the template. `--commit-template` tracks it. |
| `template-policy.json` | The template revisions the project accepts (by sha256), the default `fidelity_profile` (`"guided"` for a new project), font sizes approved per placeholder type, and sample slides approved for reuse | Tracked |
| `deck.html` | `template=`, `bind="auto"` and `footers="template"`, and one starter slide per layout family | Tracked |
| `theme.css` | A stub for colours the template lacks | Tracked |

The brief opens with the order to work in: a template layout first, then a sample slide, then a layout added to an extended copy of the template, and an exception only as a last resort. It then lists each master's fonts and colours. Layouts are grouped into families by master and placeholder signature, and each layout shows its placeholders with the `placeholder=` value to write, the frame, size and font, and its regions. The brief ends with the sample slides and the quirks, such as dark layouts and layout names that more than one master uses. The brief of the example template starts:

```text
# Template brief: corporate-template.potx

sha256 `e753a8afdcc4…` · 960 × 540 pt · 1 master · 6 layouts in 6 families · 1 sample slide
```

`presentlib template inspect corporate-template.potx -o template/` writes the same brief for a template without setting up a project. `--json` prints it as JSON.

When a sample slide already shows the content, start from it instead of an empty layout:

```text
$ presentlib template extract-slide template/corporate-template.potx 1
wrote template/samples/slide-01.html
wrote template/samples/slide-01.css
9 notes to resolve are at the top of template/samples/slide-01.html
```

The slide is decompiled, then normalized against its layout:

- text on a placeholder's frame is bound to the placeholder;
- sizes, fonts and colours equal to the layout's are removed;
- theme colours and fonts become tokens.

A comment at the top of the file lists what is left, such as a colour outside the theme. Resolve each item, then copy the `<slide>` into `deck.html` and its rules into the deck's CSS.

When a new revision of the template arrives, `presentlib init --refresh new.potx`, run in the project, puts it under `template/rev-<sha>/` beside the accepted one. The accepted revision stays current until the deck is migrated (see [Updating a template](#updating-a-template)).

### Rules in the sample slides

When a template includes authoring guidance in its samples, `template inspect` and `init --template` announce it. Read **Rules in the sample slides** in `TEMPLATE.md` before outlining the deck. The brief lists font sizes, line limits, and sentence case by layout and placeholder. Identical rules appear once per layout with all applicable slots and source samples. It quotes prose rules with their sample numbers and identifies source lines and numbered citations. Start from the closest sample with `template extract-slide`, including when it demonstrates a chart or diagram.

The brief can map a rule from a generic sample to the layouts it names. To correct the mapping, add `"guidance": {"1": ["Cover, plain", "Cover, imagery"]}` to the project's `template-policy.json`. The keys are 1-based sample numbers. An empty list suppresses that sample's mapping. When no stock layout fits, declare `<layout name="Custom" guidance-from="Title and Content">` in the HTML for `template build`. Its new PowerPoint layout carries the stock layout's guidance. A layout without a sample or copied guidance has no sample size or line rules.

Strict builds and lint runs report `guidance-size`, `guidance-lines`, `guidance-case`, `as-provided` and `source-citation`. Use `template-exception="rule: reason"` for an approved departure. For titles, `guidance-lines` counts visual lines at the largest rendered title size. Set smaller subtitles and presenter details in their own spans. The case check is advisory because proper names can resemble title case. The summary counts findings and exceptions separately. Read the remaining prose rules and review every slide visually.

`lint --typography` also points out large unused bands in content slots. It reports an advisory when occupied content leaves more than 35% and more than 200 pt unused below or beside it. Title-only layouts and layouts with guidance to leave space are exempt.

### What is inherited

When a template is loaded, presentlib extracts and applies these visual and structural systems:

| Asset | Inherited behavior | Override mechanism |
|---|---|---|
| **Theme colors** | Extracted from the template theme and mapped to the color tokens: `accent1` becomes `primary`, `dk1` `text`, `lt1` `background`, `dk2` `muted`, `lt2` `surface`, and `accent2` to `accent6` become `purple`, `teal`, `navy`, `red` and `orange`. The scheme names (`accent1`, `dk2`, …) also work as tokens. Write them bare in attributes and CSS (`color: primary`). `var(--primary)` resolves only if the deck declares `--primary`. | Setting `theme="..."` on `<deck>` replaces the template colors and fonts. |
| **Fonts** | Extracted from the template's theme major (heading) and minor (body) font declarations. The example template uses Arial for both. | CSS font declarations (such as `font-family` or `@font-face`). |
| **Slide masters and layouts** | Slide masters, layout shapes, logos, and background graphics are copied into the output package. | Selecting specific layouts via `<slide layout="...">`. |
| **Media assets** | Embedded images, vectors, and branding artwork referenced by masters are preserved. | Retained automatically. |
| **Slide size** | The template's slide width and height (typically 16:9 or 4:3) become the deck's default dimensions. | Setting `size="WxH"` on `<deck>` overrides template size. |

A theme has twelve color slots, so only the tokens in the **Theme colors** row come from the template. The others, such as `border`, `subtle`, `green` and `neutral`, keep presentlib's defaults. Declare any that the deck needs in its CSS. The example declares its rating colors and its hairline color in [`portfolio.css`](../../examples/guide/07-templates-and-reuse/portfolio.css):

```css
:root {
  --rating-red: #DC3C3D;
  --rating-amber: #FBB315;
  --rating-green: #0AAC23;
  --rating-exempt: #B4BCC5;
  --border: #D5DBE1;
}
```

### What follows the template

A deck built on a template should keep following it after delivery: when someone edits the master in PowerPoint, applies another layout, or moves the deck to the next revision of the template. What follows depends on how each object was written:

| Class | Example | Written as | Follows a master or theme edit |
|---|---|---|---|
| **A. Bound, inheriting** | `<h1 placeholder="title">` with no size, font or colour | A placeholder with no frame or text properties of its own | Frame, size, font and colour |
| **B. Bound, explicit** | The same title with `font-size: 36pt` | Every property the CSS sets | Only the properties left unset |
| **C. Free, theme-linked** | A shape coloured `accent1`, text with no `font-family` | Theme colour and theme font references | Colours and fonts. Position stays. |
| **D. Free, literal** | A `#0f62fe` fill, `font-family: Arial` | Fixed values | Nothing |
| **E. Template-supplied** | Footer, slide number, the master's artwork | Placeholders, or nothing | Everything |
| **F. Reused verbatim** | `<slide pptx="..." slide-number="1">` | The source slide's own parts | Only through a shared master |

- **Provenance decides, not the value.** presentlib writes every property the CSS sets, even when it equals the value the layout gives today. An explicit `font-size: 28pt` on a 28 pt title stays 28 pt when the template moves to 32 pt. To inherit a value, leave it unset.
- **Theme tokens are references.** On a template, `accent1` to `accent6`, `text`, `background`, `muted` and `surface` are written as theme colours, through each layout's colour map. `heading` and `body` as a `font-family`, or no `font-family` at all, are written as the theme's fonts. A slide on a second master takes that master's theme.
- **Hex values and named faces are literal.** They stay as written whatever the template does.

`lint --strict` and `build --strict` count each slide's objects by class (see [Conformance](#conformance)).

### Selecting template layouts

To use a layout from the template, put its name in the `layout` attribute on `<slide>`. The example template has six layouts: `Blank`, `Title Slide`, `Title and Content`, `Two Content`, `Chart and Table` and `Section Header`. The cover of `deck.html` uses `Title Slide` (abridged):

```html
<slide name="Cover" layout="Title Slide" padding="0 48pt 56pt" justify="end" gap="14pt">
  <h1 placeholder="title" class="cover-title">Three in four major projects are rated amber or red</h1>
  <p placeholder="subTitle" class="cover-subtitle">The Government Major Projects Portfolio at
    {{ REPORT.snapshot }}: delivery confidence, cost and schedule by department</p>
  <!-- Four figure tiles and the rating-mix bar, which have no placeholder -->
  <p placeholder="ftr" class="source">{{ SOURCE }} Not an official publication.</p>
</slide>
```

`Title Slide` has a centered title (`ctrTitle`) and no `title` placeholder, so `placeholder="title"` falls back to `ctrTitle`. The tiles and the bar have no placeholder, so they lay out in the slide's own flow, inside its padding. To list the layouts a template has, see [Inspecting template structure](#inspecting-template-structure).

Layout lookup is case-insensitive. presentlib resolves layout names using these rules:

1. Exact match against the layout's internal name (defined in `p:cSld name="..."`). In a template with more than one master, `Master/Layout` (for example `Dark/Title and Content`) names the layout of one master.
2. Match against the layout part file stem (for example, `slideLayout1` matching `ppt/slideLayouts/slideLayout1.xml`).
3. If no layout is specified on the slide, presentlib looks for a layout named `Title and Content`.
4. If `Title and Content` is not found, presentlib uses the first layout in the template.

If a slide names a layout that does not exist in the template, lint and build emit a warning and fall back to the default template layout. A bare name that more than one master uses also warns, and lists the candidates. Both warnings fail `--strict`.

## Placeholders

Corporate templates define layout placeholders: boxes set aside for titles, subtitles, body text, charts, tables and pictures. An element bound to a placeholder takes the placeholder's position and size and becomes a native PowerPoint placeholder.

### Placeholder types and binding

Add a `placeholder` attribute to a compatible element. The slide must select a layout that defines the placeholder. The `Who rates` slide of `deck.html` binds every element to the `Two Content` layout (three list items left out):

```html
<slide name="Who rates" layout="Two Content">
  <h1 placeholder="title">Independent reviews rate projects red almost three times as often as owners do</h1>
  <ul placeholder="body" class="findings" item-gap="20pt">
    <li>NISTA rated the {{ NISTA.projects }} projects it supported or reviewed in the six months to March 2026.
      Senior responsible owners rated the other {{ SRO.projects }}.</li>
  </ul>
  <chart placeholder="idx:2" kind="column" categories="Red, Amber, Green" gap-width="60" show-values
         format='0"%"' alt="{{ WHO_ALT }}">
    <series name="Rated by NISTA" color="primary" values="{{ NISTA.pct.join(', ') }}" />
    <series name="Rated by the project’s SRO" color="purple" values="{{ SRO.pct.join(', ') }}" />
    <axis pos="left" min="0" max="70" major-interval="10" title="Share of projects (%)" />
    <legend pos="top" />
  </chart>
  <p placeholder="ftr" class="source">{{ SOURCE }}</p>
  <p placeholder="sldNum" class="page"><slide-number /></p>
</slide>
```

`Two Content` has two untyped content placeholders, `idx="1"` on the left and `idx="2"` on the right. The layout has no `body` placeholder, so `placeholder="body"` falls back to the untyped placeholder with `idx="1"`, and the chart names the right-hand one by index. A bound element leaves the slide's flow, so a slide whose elements are all bound needs no padding.

presentlib supports the standard placeholder types, aliases and fallbacks. Names are case-insensitive.

| Placeholder attribute | Target placeholder type | Fallback and accepted elements |
|---|---|---|
| `placeholder="title"` | Slide title (`title`) | Falls back to the centered title (`ctrTitle`). |
| `placeholder="subTitle"` | Subtitle (`subTitle`) | Falls back to body (`body`). |
| `placeholder="body"` | Body text (`body`) | Falls back to a content placeholder (`obj`) or an untyped placeholder with `idx="1"`. |
| `placeholder="obj"` (aliases `object`, `content`) | Content placeholder (`obj`) | Falls back to an untyped placeholder. |
| `placeholder="pic"` (alias `picture`) | Picture placeholder (`pic`) | Accepts only `<img>`. A `<box>` warns `placeholder 'pic' is incompatible with <box>`. |
| `placeholder="tbl"` (alias `table`) | Table placeholder (`tbl`) | Accepts only `<table>`. |
| `placeholder="chart"` | Chart placeholder (`chart`) | Accepts only `<chart>`. |
| `placeholder="media"` | Media placeholder (`media`) | Accepts only `<video>` and `<audio>`. |
| `placeholder="ftr"`, `hdr`, `dt`, `sldNum` (aliases `footer`, `header`, `date`, `slide-number`) | Footer, header, date and slide-number placeholders | Accept only text elements such as `<p>`. |
| `placeholder="idx:N"` | Explicit index (e.g. `idx:1`, `idx:2`, or `1`) | Matches `<p:ph idx="N" />` exactly. `idx:0` also matches a placeholder without an index. |

Any other placeholder type in the layout, such as `ctrTitle`, can be named directly. When a name matches no placeholder on the layout, lint and build warn `cannot bind placeholder '…': no match on the selected layout`. When it matches more than one, the warning ends `matches several placeholders; use an explicit idx:N`. The element then lays out like any other element, and `--strict` fails.

A few details decide how bound elements look:

- **Text elements:** Bind body text with a text element such as `<p>` or `<ul>`. A `<box placeholder="body">` binds the box itself, including when it has no fill or border, and its children stay separate shapes.
- **Tables:** A bound table uses the placeholder's position and width by default. Its rows size to their content within the available height. Set an explicit height to size the table frame.
- **Text style:** Bound text starts from the layout's text style instead of the HTML defaults of its tag. The layout, the slide master's text styles and the theme decide its size, weight, font, colour, alignment, anchor, line spacing and insets, so `<h1 placeholder="title">` looks like the template's title, not a bold 2em heading. CSS that targets the element still wins: the example's `.page` rule sets `text-align: right` on the slide number. presentlib writes only the properties the CSS sets, and leaves out the frame of an element that sits where the layout puts it, so the slide keeps following the template when someone edits the layout in PowerPoint (see [What follows the template](#what-follows-the-template)).
- **Footer and slide number:** `<deck footers="template">` fills every layout footer and slide-number placeholder that a slide leaves empty, with the footer text the layout holds and a live slide number. Bind a placeholder yourself to replace it on one slide, or mark the slide `no-footer` to leave both out.

Elements without a `placeholder` attribute participate in normal Flexbox or Grid layout around the placed elements.

`lint --strict` and `build --strict` check that the deck keeps to its template. See [Conformance](#conformance).

Set `show-master-artwork="false"` on a `<slide>` to hide the slide master's background graphics, such as a logo or a band, on that slide.

### Automatic binding

`<deck bind="auto">`, which `init --template` writes, binds content that has no `placeholder` attribute:

1. The first top-level heading goes to the layout's title (`title` or `ctrTitle`), and on a title layout the next paragraph goes to the subtitle.
2. Charts, tables, pictures and media go to placeholders of their type.
3. Other content fills the content placeholders in `idx` order.

Explicit `placeholder=` bindings are reserved first. When two placeholders could take an element, or content is left over, it stays unbound and lint adds a note. `placeholder="none"` keeps an element out. An unstyled vertical container of text (no background, border, padding, size or row direction) becomes one text body in its placeholder, with its gaps and margins as paragraph spacing and nested lists as the layout's levels 2 to 9. A styled container stays a free shape.

Unbound content lays out in the layout's free content placeholders, never from the slide's top-left corner. In `presentlib inspect deck.html --layout`, an automatic binding has `"data-presentlib-bind": "auto"` among the node's attributes.

### Inspecting template structure

Use `presentlib inspect --native` to list the layouts of the deck's template and the type, index and bounds of each placeholder:

```bash
presentlib inspect --native deck.html
presentlib inspect --native deck.html --template corporate-template.potx
```

The input is the deck HTML, not the template. The `template_layouts` array in the JSON output has one entry per layout. This is the entry for `Two Content` in the example template, with one placeholder per line and each placeholder's `text` object left out:

```json
{
  "layout_num": 4,
  "name": "Two Content",
  "placeholders": [
    { "height_pt": 64.0, "ph_idx": null, "ph_type": "title", "width_pt": 864.0, "x_pt": 48.0, "y_pt": 24.0 },
    { "height_pt": 380.0, "ph_idx": "1", "ph_type": null, "width_pt": 420.0, "x_pt": 48.0, "y_pt": 100.0 },
    { "height_pt": 380.0, "ph_idx": "2", "ph_type": null, "width_pt": 420.0, "x_pt": 492.0, "y_pt": 100.0 },
    { "height_pt": 28.0, "ph_idx": "11", "ph_type": "ftr", "width_pt": 720.0, "x_pt": 48.0, "y_pt": 498.0 },
    { "height_pt": 28.0, "ph_idx": "12", "ph_type": "sldNum", "width_pt": 120.0, "x_pt": 792.0, "y_pt": 498.0 }
  ],
  "zip_path": "ppt/slideLayouts/slideLayout4.xml"
}
```

A placeholder with `"ph_type": null` is a content placeholder. Bind it with `body`, `obj` or `idx:N`. The output lists placeholder binding problems under `diagnostics`, which is empty for the example deck.

Each placeholder's `text` object is the text style bound elements start from, resolved through the layout, the master and the theme. For the title above it is:

```json
{ "align": "left", "anchor": "top", "bold": true, "color": { "a": 1.0, "b": 41, "g": 35, "r": 30 },
  "font_family": "Arial", "font_size_pt": 24.0, "insets_pt": [0.0, 0.0, 0.0, 0.0], "italic": false,
  "line_spacing_pct": 100000, "wrap": true }
```

A footer, header or date placeholder that holds text on the layout, such as a company name, also has a `default_text`.

Use `presentlib inspect` to examine the parsed document intermediate representation:

```bash
presentlib inspect deck.html
```

Add `--layout` to print the resolved `LayoutTree` as JSON, with the bounds in points of every node. A node bound to a placeholder also has a `placeholder_match`. Add `--template` to try another template without editing the HTML:

```bash
presentlib inspect deck.html --layout
presentlib inspect deck.html --template corporate-template.potx --layout
```

For the `Chart and Table` slide of the example deck, the bound nodes are:

| Element | `rect` (x, y, width, height in pt) | `placeholder_match` |
|---|---|---|
| `<h1>` | 48, 24, 864, 64 | `title` |
| `<chart>` | 48, 100, 408, 380 | `chart`, idx `1` |
| `<table>` | 480, 100, 432, 311 | `tbl`, idx `2` |
| `<p>` footer | 48, 498, 720, 28 | `ftr`, idx `11` |
| `<p>` slide number | 792, 498, 120, 28 | `sldNum`, idx `12` |

The chart fills its 380 pt placeholder. The table takes the placeholder's position and width, and its twelve rows, 26 pt each, give it a height of 311 pt.

## Conformance

Use `--fidelity=strict` to gate all enforceable template rules, `--fidelity=guided`
to keep brand and master requirements while treating layout departures as
advisories, or `--fidelity=brand-only` to check just palette, fonts and required
footers. The report separates Theme, Typography, Layout, and Master/Footer and
counts accepted exceptions separately. The profile comes from `--fidelity` when
you give it, otherwise `strict` under `--strict`, otherwise the
`fidelity_profile` in `template-policy.json` (`"strict"`, `"guided"` or
`"brand-only"`). `init --template` writes `"guided"`, so new template projects
use guided mode without `--strict`; existing `--strict` invocations still use
strict fidelity unless you explicitly select another profile. `--fidelity`
cannot be combined with `--no-template-fidelity`, or on `lint` with
`--template-fidelity`.

An intentional diagram or chart that does not fit a stock frame should use a
wider stock layout if one exists, then an extended layout if the pattern will
repeat. For a one-off departure, use a scoped `template-exception` with a reason
rather than disabling correctness checks or shrinking the content to fit.

`lint --strict` and `build --strict` check every slide of a templated deck against its template, and end with a summary. For the example deck:

```text
template conformance: 5/5 slides conform; exceptions: color 4, size 2; fidelity strict; dimensions: Theme accepted deviations only (4 exception(s)), Typography accepted deviations only (2 exception(s)), Layout passed (0 exception(s)), Master/Footer passed (0 exception(s)); objects: A 3 inheriting, B 7 with own values, C 29 theme-linked, D 4 literal, E 7 template-supplied, F 1 reused slides
```

Each finding starts with the id of its rule:

| Rule | Reports |
|---|---|
| `frame` | A placeholder moved or resized away from its layout's frame |
| `size` | Placeholder text at another size than the layout's, unless the policy approves the size |
| `footer` | A footer or slide-number placeholder that the slide leaves empty |
| `title` | A layout title that the slide leaves empty |
| `font` | A face that is not one of the theme's fonts |
| `color` | A colour that is not in the theme's palette |
| `safe-area` | Free content outside the layout's content region: its content placeholders, or on a layout with no content placeholder, the area between the title and the footer |
| `artwork` | Content over the master's or layout's artwork, such as a logo. A full-bleed background doesn't count. |
| `master-artwork` | `show-master-artwork="false"` |
| `blank` | A heading on a layout without a title, where a title layout fits |
| `theme` | `theme="..."` on `<deck>`, which replaces the template's theme |
| `drift` | A template revision that `template-policy.json` doesn't accept |
| `reuse` | A reused template slide without an approval for its current content |

A departure you mean is declared where it happens, with the rule and a reason. The cover of the example deck keeps its long title on two lines this way:

```html
<p placeholder="subTitle" class="cover-subtitle" template-exception="size: a smaller subtitle keeps the long title on two lines">
```

`template-exception` goes on an element, a container or a slide, and takes several entries separated by `;`. An exception that accepts nothing warns, so stale ones don't pile up. A size the template's owner allows on every slide goes in the policy instead:

```json
{ "approved_sizes": { "title": [36] } }
```

`--no-template-fidelity` turns the checks off for one run. `<deck template-fidelity="off">` turns them off for one deck, and `lint --template-fidelity` still runs them on request. Decompile writes the attribute, because a decompiled deck's template is the file it came from (see [Decompiling PowerPoint presentations](#decompiling-powerpoint-presentations)).

## Reusable HTML layouts

A deck without a corporate `.pptx` template can define shared slide layouts in HTML with `<layout>` and `<slot />`. Page chrome such as headers, footers, banners and background panels is written once at the deck level.

### Defining layouts with `<slot />`

Declare `<layout name="...">` inside `<deck>`. The `<slot />` tag marks where each slide's own content goes. [`layouts.html`](../../examples/guide/07-templates-and-reuse/layouts.html) puts a footer with the source and the page number on every slide that names its layout:

```html
<layout name="portfolio-page">
  <box flex="1" padding="28pt 48pt 14pt" gap="14pt">
    <slot />
    <row class="page-footer" justify="space-between" align-items="center">
      <p>{{ SOURCE }}</p>
      <p><slide-number /> of <slide-count /></p>
    </row>
  </box>
</layout>
```

The footer's rule and spacing are CSS, with bare color tokens:

```css
.page-footer { border-top: 0.75pt solid border; padding-top: 6pt; gap: 24pt; }
.page-footer p { font-size: 9pt; color: muted; }
```

A slide names the layout, and its children fill the slot, charts included:

```html
<slide name="Published cost" layout="portfolio-page" gap="14pt">
  <h1>Military projects publish less than a third of their whole-life cost</h1>
  <grid columns="2fr 1fr" gap="28pt" flex="1">
    <chart kind="column" categories="{{ CATEGORY_CHART.categories }}" gap-width="50" show-values
           format='"£"0"bn"' alt="{{ CATEGORY_ALT }}">
      <series name="Reported for the category" color="neutral" values="{{ CATEGORY_CHART.reported }}" />
      <series name="Published for individual projects" color="primary" values="{{ CATEGORY_CHART.published }}" />
      <axis pos="left" min="0" max="500" major-interval="100" title="Whole-life cost, £bn" />
      <legend pos="top" />
    </chart>
    <column>
      <p class="note">Share of each category’s reported whole-life cost that its projects publish.
        The rest is exempt from publication or not yet estimated.</p>
      <column p-for="c in CATEGORIES" class="share">
        <p class="share-value">{{ c.publishedShare }}%</p>
        <p class="share-label">{{ c.name }}: £{{ c.published }}bn of £{{ c.reported }}bn</p>
      </column>
    </column>
  </grid>
</slide>
```

Key rules for `<layout>` and `<slot />`:

- **Slot expansion:** A `<slot />` defaults to `flex="1"`, expanding to fill the container's available space unless given an explicit `width`, `height`, or `flex` property.
- **Single active slot:** Only the first `<slot />` in a layout receives slide content. Subsequent slots are ignored.
- **Backdrop layouts:** A `<layout>` without a `<slot />` acts as a static background layer drawn behind the slide.
- **CSS styling:** The root element of a layout is matched by the `layout` CSS selector (not `slide`). Style slot boxes using the `slot` selector.
- **Containers:** Only `<slide>` reads a `layout="row"` attribute. A `<box>` is always a column, so use `<row>` for a header or footer line. Side borders and side padding (`border-top`, `padding-top`) are CSS properties, not attributes, so set them in a stylesheet or in `style`.

### Before and after: manual repetition vs `<layout>`

Without a layout, every slide repeats the footer. This version of `layouts.html` is simplified: `…` stands for each slide's content.

#### Before: repeating chrome across slides

```html
<slide padding="28pt 48pt 14pt" gap="14pt">
  <h1>Military projects publish less than a third of their whole-life cost</h1>
  <grid columns="2fr 1fr" gap="28pt" flex="1">…</grid>
  <row class="page-footer" justify="space-between" align-items="center">
    <p>{{ SOURCE }}</p>
    <p><slide-number /> of <slide-count /></p>
  </row>
</slide>

<slide padding="28pt 48pt 14pt" gap="14pt">
  <h1>One in three military projects is rated red, twice the rate of any other category</h1>
  <grid columns="5fr 4fr" gap="28pt" flex="1">…</grid>
  <row class="page-footer" justify="space-between" align-items="center">
    <p>{{ SOURCE }}</p>
    <p><slide-number /> of <slide-count /></p>
  </row>
</slide>
```

#### After: single `<layout>` definition

```html
<layout name="portfolio-page">
  <box flex="1" padding="28pt 48pt 14pt" gap="14pt">
    <slot />
    <row class="page-footer" justify="space-between" align-items="center">
      <p>{{ SOURCE }}</p>
      <p><slide-number /> of <slide-count /></p>
    </row>
  </box>
</layout>

<slide layout="portfolio-page" gap="14pt">
  <h1>Military projects publish less than a third of their whole-life cost</h1>
  <grid columns="2fr 1fr" gap="28pt" flex="1">…</grid>
</slide>

<slide layout="portfolio-page" gap="14pt">
  <h1>One in three military projects is rated red, twice the rate of any other category</h1>
  <grid columns="5fr 4fr" gap="28pt" flex="1">…</grid>
</slide>
```

A change to the footer's text, rule or spacing now means editing one `<layout>` block.

![Preview of a slide built on a deck-level layout: a column chart of reported and published whole-life cost by category, the share each category publishes, and the layout's footer with the source and page number](../images/guide/07-templates-and-reuse/layout-slide.png)

*Slide 1 of `layouts.html`. The title, chart and share rows fill the slot, and the `portfolio-page` layout adds the footer with the source and the page number. This is a preview rendered by presentlib, not a PowerPoint screenshot.*

### Template and layout exclusivity

A deck cannot combine deck-level `<layout>` elements with a corporate template. Corporate templates use native PowerPoint slide masters and layouts, whereas `<layout>` defines an HTML layout hierarchy.

[`conflict-demo.html`](../../examples/guide/07-templates-and-reuse/conflict-demo.html) does both on purpose, and its build halts:

```text
$ presentlib build conflict-demo.html
warning [slide 1 (12:3)]: HTML layout 'portfolio-page' cannot be used with a corporate template
error: HTML layout 'portfolio-page' cannot be used with a corporate template
```

`lint` reports the same message as a warning, so `lint --strict` fails too. The example's `build.sh` checks that the deck fails with this message and not for another reason. With a corporate template, use the template's own layouts, such as `layout="Title and Content"`, rather than HTML `<layout>` elements.

The rule applies to a deck that uses a template, not to the deck that makes one. When a deck with `<layout>` elements is built to `.pptx`, each layout becomes a real PowerPoint slide layout with the same name and with the layout's chrome as layout shapes, next to a generated `Blank` layout. A deck that uses the built file as its template selects one with `layout="..."`. Elements with `placeholder=` inside a `<layout>` become the layout's placeholders, and `presentlib template build` writes such a deck as a template; the [complete example](#complete-example-template-generation-consumption-and-reuse) does this.

### Extending a template

When no layout of a corporate template fits, add one to an extended copy of the template rather than leaving it. Declare the layouts in a source deck and build them onto the template:

```html
<deck title="Brand extension">
  <style>
    .ph { position: absolute; }
    .t { left: 48pt; top: 32pt; width: 864pt; height: 60pt; }
    .q { left: 96pt; top: 140pt; width: 768pt; height: 220pt; font-size: 32pt; color: accent1; font-family: heading; }
  </style>
  <layout name="Quote" type="obj" master="Dark">
    <h1 class="ph t" placeholder="title">Click to edit title</h1>
    <p class="ph q" placeholder="body">Click to add the quotation</p>
  </layout>
</deck>
```

```text
$ presentlib template build template-source.html --base brand.potx -o template/brand-extended.potx
added layout 'Quote' (ppt/slideLayouts/slideLayout10.xml) under Dark
wrote template/brand-extended.potx (11 layouts, 3 sample slides, sha256 60b2292bc4b5)
```

- **The base is never written.** Everything in it (masters, theme, layouts, sample slides) is copied, and `-o` naming the base is refused.
- **`master="..."`** names the master by its name, as `template inspect` lists it, or by its number. Without it, the layout goes under the first master. A name the master already has is an error.
- **Only what you set is the layout's own.** The quotation's 32 pt, `accent1` and heading font become its text style. The title sets nothing, so it takes the master's title style, and both follow the base's theme.
- **Indexes follow the master.** A placeholder without an index takes the one the master's own layouts use for its type, so PowerPoint's Change Layout carries content between base and extended layouts.

Build decks on the extended copy with `template="template/brand-extended.potx"`. When the base changes, rebuild the extended copy from the new base first.

### Updating a template

When the owner publishes a new revision of the template, compare the two, then move the deck:

```text
$ presentlib template diff fixture-rev1.potx fixture-rev2.potx
Layouts of fixture-rev1.potx in fixture-rev2.potx:
  Light/Title Slide -> Light/Title Slide (name)
      ctrTitle: Arial -> Trebuchet MS
  Light/Title and Content -> Light/Title and Content (name)
      title: frame [48, 28, 800, 64] -> [48, 40, 800, 72]
      title: 28 -> 32 pt
      title: Arial -> Trebuchet MS
  Light/Two Content -> Light/Two Columns (signature)
  ...
```

The output above uses the two revisions of the test fixture in [`test-support/templates/`](../../test-support/templates). `diff` matches each old layout to a new one in this order:

1. by name, on the paired master;
2. by placeholder signature: the same content placeholders, by type and index;
3. by position among the master's layouts.

Each match says how it was found. Under each match, `diff` lists the placeholder changes, then the theme's colour and font changes. `--accept "Old=New"` maps a layout by hand, and `--json` prints the map as JSON.

`migrate` applies the same map to a deck. By default it is a dry run:

```text
$ presentlib template migrate deck.html --to fixture-rev2.potx
Migrating from fixture-rev1.potx to fixture-rev2.potx:
  slide 1: Title Only stays (name)
  slide 2: Title Only stays (name)
  slide 3: Two Content -> Two Columns (signature)
  slide 4: Two Content -> Two Columns (signature)
  edit deck.html: slide 3 layout="Two Content" -> "Two Columns"
  edit part.html: slide 4 layout="Two Content" -> "Two Columns"
  edit deck.html: the deck's template template="fixture-rev1.potx" -> "fixture-rev2.potx"
  keeps its own value (class B): slide 2 <h1>: size
on the new revision: template conformance: 3/4 slides conform; fidelity strict; dimensions: Theme passed (0 exception(s)), Typography failed: 1 (0 exception(s)), Layout passed (0 exception(s)), Master/Footer passed (0 exception(s)); objects: A 5 inheriting, B 1 with own values, C 0 theme-linked, D 0 literal, E 8 template-supplied, F 0 reused slides (1 finding)
  [size] placeholder 'title' sets font-size 28pt but layout 'Title Only' uses 32pt; remove the font-size, approve the size in template-policy.json, or declare template-exception="size: why"
contact sheet: ./build/migrate/index.html
dry run: nothing written. Run again with --write to apply the edits above
```

- **The contact sheet** (`build/migrate/index.html`) shows each slide before and after.
- **Conformance runs on the new revision.** Here it finds the one title that sets its own 28 pt. The inherited title on slide 1 takes the new 32 pt without an edit.
- **`--write`** changes only the `layout=`, `placeholder=` and `template=` values, in whichever file holds them, including `<include>`d files. Formatting and comments stay as written. It then replaces the old revision with the new one in `template-policy.json`.
- **What stops the run:**
  - a match found only by position, until `--accept "Old=New"` confirms it;
  - an ambiguous match;
  - a layout with no match;
  - a bound placeholder with no counterpart on the new layout.
- **Computed values** (`{{ }}`, `p-for`) are listed for a manual change, never rewritten.

Rebuild with `--strict` after the migration, and look at every slide.

## Slide reuse

In corporate environments, some slides must be included verbatim from approved presentations, such as legal disclaimers, compliance policies or definitions.

presentlib supports direct slide reuse via the `pptx` and `slide-number` attributes on `<slide>`.

### Importing an approved slide

`deck.html` copies the approved rating definitions slide from the template file:

```html
<!-- The approved definitions slide, copied unchanged from the template file. -->
<slide name="Rating definitions" pptx="corporate-template.pptx" slide-number="1"
       preview="build/template/slide-1.svg" />
```

The reused slide keeps its source formatting. When the source uses the same template parts as the destination, it shares the packaged master, layouts and theme. A source with different template parts carries its own master.

### Requirements for reused slides

1. **Local PowerPoint source:** The `pptx` attribute must reference a readable local `.pptx` or `.potx` file containing the selected slide.
2. **Positive slide index:** The `slide-number` attribute is 1-based and must be a positive integer matching a slide in the source deck.
3. **Empty element:** A reused `<slide>` must be empty (self-closing or containing only whitespace). Placing HTML child nodes inside a reused slide produces a parse error: `error: HTML parse error at <line>:<col>: a reused slide must be empty`.
4. **Preview asset:** For `--svg`, `--png`, `--pdf` and Studio, the `preview` attribute must point to a readable SVG, PNG, JPEG or WebP image of the slide. The example uses the SVG written when the template source is built.
5. **Approval, in a project with a policy:** when `template-policy.json` sits next to the deck, reusing one of the template's own slides needs that slide's approval. `presentlib template approve-slide corporate-template.pptx 1 --purpose "..."` records the slide and a hash of its content. A slide whose content has changed since then is refused until it is approved again. The example's policy approves the definitions slide.

## Decompiling PowerPoint presentations

presentlib includes a decompiler that translates existing `.pptx` presentations into HTML, CSS and asset files. Teams can use it to move existing PowerPoint decks into version-controlled presentlib projects.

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
| `--exact` | Uses pure absolute positioning (`position: absolute; left: ...; top: ...`), skipping layout inference. | Semantic flex/grid layout |
| `--exact-overrides` | Emits semantic flex/grid HTML plus an `exact-overrides.css` layer for pixel-level positioning overrides. | Off |
| `--report <PATH>` | Writes a structured JSON fidelity and warning report. | None |
| `--verify-roundtrip` | Automatically recompiles the generated deck and verifies text retention and coordinate drift. | Off |
| `--strict` | Fails with non-zero exit code if unsupported OOXML features are encountered. | Off |

### What decompile keeps

Besides text, shapes, pictures, tables, charts, SmartArt and groups, the decompiler writes PowerPoint formatting back as presentlib attributes, so a rebuild keeps it editable:

- Text columns, vertical writing modes, paragraph indents, tab stops and list numbering.
- Preset shape adjustments, such as the corner of a rounded rectangle (`corner-adjustment`).
- Slide transitions, including Morph names, object animations and legacy paragraph builds.
- Sounds: animation cues, transition sounds and background music, as `transition-sound`, `background-audio` and the related attributes, with the audio files in `assets/`.
- Hidden slides and the first slide number, as `<slide hidden>` and `<deck start-slide-number>`; WebVTT caption tracks; 3D models with their view; literal freeform paths as `freeform-geometry`; and picture masks as `mask-polygon` or `mask-path`. See the [HTML reference](../html-reference.md#shapes-images-dividers-math) for what each one cannot recover.

- **Layout and master shapes.** Decompile writes the native masters, layouts and their assets to `assets/template.pptx` when slides use inherited artwork or placeholder bindings. Keep this asset with the generated HTML and CSS. Each slide references its original layout. Use PowerPoint's Slide Master view on the rebuilt deck to edit shared artwork.
- **Placeholder bindings.** Decompile adds `placeholder` attributes to the corresponding elements and retains their slide positions. The report names any binding it could not restore. If it cannot carry the native template, it reports the reason and flattens supported inherited artwork onto the slides.

Run `presentlib verify --native deck.html` to build, decompile and rebuild a deck and compare the native package features. The chapter's corporate template retains the chart placeholder on slide 3:

```text
ph type=chart idx=1: 1 / 1 / 0
```

A completed rebuild can exit with status 0 while reporting losses. See [chapter 9](09-quality-and-pitfalls.md#the-checking-tools) for how to read the report.

### Real decompile workflow and output

The example's `build.sh` decompiles `layouts.pptx`, the deck it builds from `layouts.html`, and checks the round trip:

```text
$ presentlib decompile build/layouts.pptx -o build/decompiled --verify-roundtrip --report build/decompile-report.json
decompiled build/layouts.pptx -> build/decompiled (2 slides, 960x540pt in 40.3ms)
  elements: 16 text, 6 shapes, 0 images, 1 tables, 2 charts, 6 groups (0 transitions, 0 animations)
  round-trip: DIFFERS (2 slides, 17630 bytes .pptx, 100.0% text retention, 0.9pt mean drift, 0 layout warnings)
  wrote report: build/decompile-report.json

Next steps:
  presentlib dev build/decompiled/deck.html
  presentlib build build/decompiled/deck.html
```

`layouts.pptx` stores the `portfolio-page` footer in `slideLayout2.xml`. The decompiled project stores the same layout in `assets/template.pptx`, and the rebuilt slides still inherit the footer from it. The page number stays a live slide-number field.

The round-trip summary reports `OK` only when the slide count matches, text retention is at least 99%, and every slide keeps its element count with a maximum drift of 5 pt or less. Otherwise it reports `DIFFERS`. Here both slides keep their element counts, because the comparison counts the layout's footer on the original side too, and text retention is 100%. The deck still reports `DIFFERS` because slide 1 drifts 8.1 pt (see [Round-trip rounding limits](#round-trip-rounding-limits)).

A deck exported by presentlib carries its authored absolute positioning through decompile. For older decks and other PowerPoint sources, hybrid layout infers the intended arrangement. Use `--exact` to recover absolute coordinates throughout the slide.

The report records element counts, text retention and coordinate drift:

```json
{
  "slide_count": 2,
  "slide_size_pt": [960.0, 540.0],
  "stats": {
    "text_boxes": 16,
    "shapes": 6,
    "images": 0,
    "tables": 1,
    "charts": 2,
    "smartart": 0,
    "groups": 6,
    "transitions": 0,
    "animations": 0
  },
  "warnings": [],
  "roundtrip": {
    "compile_ok": true,
    "error": null,
    "original_slides": 2,
    "recompiled_slides": 2,
    "recompiled_pptx_bytes": 17630,
    "layout_warnings": [],
    "overall_text_retention_pct": 100.0,
    "overall_mean_pos_drift_pt": 0.92777634,
    "per_slide": [
      { "slide": 1, "original_elements": 18, "recompiled_elements": 18, "text_retention_pct": 100.0, "mean_pos_drift_pt": 1.8555527, "max_pos_drift_pt": 8.100037 },
      { "slide": 2, "original_elements": 7, "recompiled_elements": 7, "text_retention_pct": 100.0, "mean_pos_drift_pt": 0.0, "max_pos_drift_pt": 0.0 }
    ]
  }
}
```

The decompiled deck builds and lints with `--strict`. Its `<deck>` has `template-fidelity="off"`, because its template is the presentation it came from, so the [conformance checks](#conformance) don't treat its own values as departures. Use `verify --native` to compare the chart labels, number formats, bar gaps and axis settings across the round trip.

![Preview of the same slide after decompile and rebuild: the chart and four share figures remain editable and the footer comes from the original layout, with the share labels a few points lower](../images/guide/07-templates-and-reuse/layout-slide-roundtrip.png)

*Preview of slide 1 rebuilt from `build/decompiled/deck.html`. Compare it with the [original slide](#before-and-after-manual-repetition-vs-layout): the footer remains in the layout, and the share labels sit up to 8.1 pt lower, the drift the report measures.*

### Round trip through PowerPoint

A file that someone has opened and saved in PowerPoint is not the file presentlib wrote. To check that a deck still decompiles cleanly after an Office save:

1. Build the deck:

   ```bash
   presentlib build layouts.html --strict -o build/layouts.pptx
   ```

2. Open `build/layouts.pptx` in PowerPoint and save it under a new name, such as `build/layouts-office.pptx`. This step needs PowerPoint.
3. Decompile the saved file with a report:

   ```bash
   presentlib decompile build/layouts-office.pptx -o build/office --verify-roundtrip --report build/office-report.json
   ```

4. Rebuild the decompiled deck and check its native features:

   ```bash
   presentlib build build/office/deck.html --strict -o build/office-rebuilt.pptx
   presentlib verify --native build/office/deck.html -o build/office-verify
   ```

5. Compare `build/office-report.json` with the report for presentlib's own file. Element counts, text retention or drift that differ show what the save changed.

`build.sh` runs steps 1, 3 and 4 on presentlib's own file, `build/layouts.pptx`, without the PowerPoint save. Its report is the baseline for step 5.

### Round-trip rounding limits

PowerPoint stores geometry internally in English Metric Units (EMU, where `1 pt = 12,700 EMU`) and font sizes in hundredths of a point (`pt * 100`).

Converting OOXML into floating-point CSS lengths and back into EMU coordinates rounds slightly. The `--verify-roundtrip` check reports `overall_mean_pos_drift_pt`, and `mean_pos_drift_pt` and `max_pos_drift_pt` for each slide, which measure how far recompiled elements are from the originals. Rounding alone gives less than a point.

Larger figures mean an element moved. In the report above, slide 2 has no drift, and slide 1 has a mean of 1.86pt and a maximum of 8.1pt. The rules under the four share rows come back at their own coordinates. The share figures and their labels do not: the decompiler writes them as one column of headings and paragraphs with an even gap, so the labels come back up to 8.1pt lower than they were. Compare the rebuilt preview with the original for any slide with a large maximum.

## Complete example: template generation, consumption, and reuse

The companion directory [`07-templates-and-reuse/`](../../examples/guide/07-templates-and-reuse) builds a corporate template from HTML, a deck on that template, a deck with an HTML layout, and the conflict check:

| File | Role |
|---|---|
| [`template-source.html`](../../examples/guide/07-templates-and-reuse/template-source.html) | The template's theme, layouts with their placeholders, and approved slide |
| [`template-policy.json`](../../examples/guide/07-templates-and-reuse/template-policy.json) | The approved font sizes, and the approval for reusing the definitions slide |
| [`deck.html`](../../examples/guide/07-templates-and-reuse/deck.html) | Deck on the template that binds title, text, chart and table placeholders and reuses the approved slide |
| [`layouts.html`](../../examples/guide/07-templates-and-reuse/layouts.html) | Deck with an HTML `<layout>` and no template |
| [`conflict-demo.html`](../../examples/guide/07-templates-and-reuse/conflict-demo.html) | Deck that combines a `<layout>` and a template, and fails on purpose |
| [`portfolio.css`](../../examples/guide/07-templates-and-reuse/portfolio.css), [`portfolio.js`](../../examples/guide/07-templates-and-reuse/portfolio.js) | Colors the theme does not carry; the data, and the figures derived from it |
| [`data/`](../../examples/guide/07-templates-and-reuse/data), [`tools/derive-gmpp.py`](../../examples/guide/07-templates-and-reuse/tools/derive-gmpp.py) | The derived data, and the script that regenerates it from the published file |
| [`build.sh`](../../examples/guide/07-templates-and-reuse/build.sh) | Builds and checks everything |

The data is the Government Major Projects Portfolio at 31 March 2026, published with the NISTA Major Projects Annual Report 2025-26 under the Open Government Licence v3.0: 189 projects, 20 departments and £924.2bn of whole-life cost. [`SOURCES.md`](../../examples/guide/07-templates-and-reuse/SOURCES.md) lists the datasets and what was derived from them. `portfolio.js` checks the project-level data against the report's totals, and throws, failing the build, if they don't reconcile. The decks are not an official publication.

Generated files are not stored in the repository. `build.sh` writes the two template files next to the decks that use them, and everything else to `build/`, and git ignores both. Run it before building `deck.html` or `conflict-demo.html` by hand, because their `template` attribute and the reused slide point at `corporate-template.pptx`.

### 1. Template source deck

[`template-source.html`](../../examples/guide/07-templates-and-reuse/template-source.html) is an ordinary deck. Its `:root` variables become the template's theme colors and fonts, and each `<layout>` becomes a slide layout. Inside a layout, an element with `placeholder=` declares one of the layout's placeholders (excerpt):

```html
<style>
  /* The theme. These values become the template's theme colours and fonts. */
  :root {
    --font-heading: "Arial";
    --font-body: "Arial";
    --text: #1E2329;
    --muted: #5A6470;
    --background: #FFFFFF;
    --surface: #F1F4F6;
    --primary: #00739C;
    --purple: #8F5FD6;
    --teal: #13917C;
    --navy: #3A4D9A;
    --red: #D0482E;
    --orange: #C66A1C;
  }
  /* Layout chrome: a hairline above the footer on every slide that uses the layout. */
  .footer-rule { position: absolute; left: 48pt; top: 492pt; width: 864pt; height: 0.75pt; background: border; }

  /* Placeholders: the box is the frame, the font, size and colour are the text style slides
     inherit, and the text is the prompt PowerPoint shows in an empty placeholder. */
  .ph { position: absolute; font-family: body; font-size: 16pt; color: text; }
  h1.ph { font-family: heading; font-size: 24pt; font-weight: bold; color: text; }
  .ph-title { left: 48pt; top: 24pt; width: 864pt; height: 64pt; }
  .ph-chart { left: 48pt; top: 100pt; width: 408pt; height: 380pt; font-size: 14pt; color: muted; }
  .ph-table { left: 480pt; top: 100pt; width: 432pt; height: 380pt; font-size: 14pt; color: muted; }
  .ph-footer { left: 48pt; top: 498pt; width: 720pt; height: 28pt; font-size: 9pt; color: muted; }
  .ph-number { left: 792pt; top: 498pt; width: 120pt; height: 28pt; font-size: 9pt; color: muted; text-align: right; }
</style>

<layout name="Chart and Table" type="cust">
  <box class="footer-rule" />
  <h1 class="ph ph-title" placeholder="title">Click to edit title</h1>
  <p class="ph ph-chart" placeholder="chart:1">Click the icon to add a chart</p>
  <p class="ph ph-table" placeholder="tbl:2">Click the icon to add a table</p>
  <p class="ph ph-footer" placeholder="ftr:11"></p>
  <p class="ph ph-number" placeholder="sldNum:12"><slide-number /></p>
  <slot />
</layout>
<!-- Blank, Title Slide, Title and Content, Two Content and Section Header follow the same pattern. -->
```

Every layout except `Blank` and `Section Header` draws a hairline above the footer. The deck's one slide holds the approved rating definitions. It uses the `Title and Content` layout and places its title, content and footer where that layout's placeholders are. A slide shows its layout's artwork, never the placeholders' prompts.

```text
$ presentlib build template-source.html --strict -o build/template-source.pptx --svg build/template
wrote build/template-source.pptx (1 slides in 445.3ms)
wrote build/template/slide-1.svg
```

![Preview of the template's approved slide, which defines the green, amber, red and exempt delivery confidence ratings and says who gives them](../images/guide/07-templates-and-reuse/template-source-content.png)

*The approved slide of `template-source.html`, which `deck.html` reuses. Each rating color appears beside the rating's name. This is a preview rendered by presentlib, not a PowerPoint screenshot.*

### 2. Writing the template

`presentlib template build` writes the source deck as a template: its theme, each `<layout>` as a slide layout with its placeholders, and its slide as the template's sample slide. The output's extension picks the file type; the `.pptx` and the `.potx` differ only in the content type of `ppt/presentation.xml`:

```text
$ presentlib template build template-source.html -o corporate-template.pptx
wrote layout 'Blank' (ppt/slideLayouts/slideLayout1.xml) under ppt/slideMasters/slideMaster1.xml
wrote layout 'Title Slide' (ppt/slideLayouts/slideLayout2.xml) under ppt/slideMasters/slideMaster1.xml
...
wrote corporate-template.pptx (6 layouts, 1 sample slides, sha256 d33b19eb43c0)
$ presentlib template build template-source.html -o corporate-template.potx
```

`type="..."` on a `<layout>` sets its PowerPoint layout type. `placeholder=` takes a type (`title`, `ctrTitle`, `subTitle`, `body`, `chart`, `tbl`, `pic`, `ftr`, `sldNum`, `dt`), a type and an index (`ftr:11`), or `idx:N` for a content placeholder. What the element's CSS sets becomes the placeholder's text style, with nested list items giving the deeper levels. Theme tokens are written as references to the template's theme. A `<layout name="Blank">` replaces presentlib's built-in blank layout.

The template's six layouts:

| Layout | PowerPoint type | Placeholders |
|---|---|---|
| `Blank` | `blank` | footer, slide number |
| `Title Slide` | `title` | centered title (`ctrTitle`), subtitle, footer |
| `Title and Content` | `obj` | title, content (idx 1), footer, slide number |
| `Two Content` | `twoObj` | title, two contents (idx 1 and 2), footer, slide number |
| `Chart and Table` | `cust` | title, chart (idx 1), table (idx 2), footer, slide number |
| `Section Header` | `secHead` | title, body text (idx 1), full-height picture on the right (idx 2) |

The placeholders also carry their text styles and prompts, such as `Click to edit title`, so a slide added in PowerPoint looks like one presentlib builds. An element that binds a placeholder inherits its style and writes only what its own CSS sets.

To add layouts to a template someone else owns, give `template build` the template as `--base`. The base is copied, never changed, and `<layout master="...">` picks the master each layout goes under. See [Extending a template](#extending-a-template).

### 3. Consuming deck with slide reuse

[`deck.html`](../../examples/guide/07-templates-and-reuse/deck.html) has five slides: the cover on `Title Slide`, the reused definitions slide, and one slide each on `Chart and Table`, `Two Content` and `Title and Content`. The `Chart and Table` slide binds a chart and a table:

```html
<slide name="Ratings by department" layout="Chart and Table">
  <h1 placeholder="title">Defence holds {{ MOD_RED }} of the {{ REPORT.ratings.Red }} red ratings; the costliest red
    project is Defra’s farming programme</h1>
  <chart placeholder="chart" kind="stacked_bar" categories="{{ DEPT_CHART.categories }}" gap-width="45"
         alt="{{ DEPT_ALT }}">
    <series p-for="(r, i) in RATINGS" name="{{ r }}" color="{{ RATING_COLOR[r] }}" values="{{ DEPT_CHART.values[i] }}" />
    <axis pos="bottom" min="0" max="50" major-interval="10" />
    <legend pos="top" />
  </chart>
  <table placeholder="tbl" col-widths="4.6, 1.3, 1.3, 1.1" header-fill="surface">
    <thead>
      <tr><th>Red-rated project</th><th>Dept</th><th align="right">Cost, £bn</th><th align="right">Ends</th></tr>
    </thead>
    <tbody>
      <tr p-for="p in RED_TOP">
        <td>{{ p.project }}</td><td>{{ p.department }}</td><td align="right">{{ p.cost }}</td><td align="right">{{ p.ends }}</td>
      </tr>
    </tbody>
    <tfoot>
      <tr><td colspan="2">All {{ RED_PUBLISHED.length }} red projects that publish a cost</td>
        <td align="right">{{ RED_PUBLISHED_COST }}</td><td></td></tr>
    </tfoot>
  </table>
  <p placeholder="ftr" class="source">{{ SOURCE }} Cost is whole-life cost in 2024-25 prices.</p>
  <p placeholder="sldNum" class="page"><slide-number /></p>
</slide>
```

```text
$ presentlib build deck.html --strict -o build/deck.pptx
wrote build/deck.pptx (5 slides in 258.9ms)
```

![Preview of a slide on the corporate template: delivery confidence ratings by department as stacked bars in the chart placeholder, and the costliest red-rated projects in the table placeholder](../images/guide/07-templates-and-reuse/placeholder-slide.png)

*Slide 3 of `deck.html`. The chart fills the layout's chart placeholder. The table takes the position and width of the table placeholder, and its rows set its height. The title, source and slide number sit in the title, footer and slide-number placeholders. The hairline above the footer is template layout artwork. The native CLI draws supported layout artwork in SVG, PNG and PDF previews.*

### 4. Automated build script

Run [`build.sh`](../../examples/guide/07-templates-and-reuse/build.sh) to execute the complete pipeline:

```bash
bash examples/guide/07-templates-and-reuse/build.sh
```

It uses `$PRESENTLIB`, else the repository's `target/debug/presentlib`, else `presentlib` on `PATH`, and checks every deck with `lint --strict --accessibility --typography` before building it. In order, it:

1. Builds `template-source.html` for its preview, and writes `corporate-template.pptx` and `corporate-template.potx` with `presentlib template build`.
2. Builds `deck.html` with its `template` attribute, then again with `--template corporate-template.potx`.
3. Builds `layouts.html`.
4. Checks that `conflict-demo.html` fails, and fails with the layout and template message.
5. Decompiles `build/layouts.pptx`, rebuilds the result and runs `verify --native` on it.

Step 4 prints:

```text
==> 4. A layout and a template in one deck must fail
conflict-demo.html fails as intended: HTML layout 'portfolio-page' cannot be used with a corporate template
```

## Edge cases and considerations

- **Relative template paths:** File paths supplied to `template="..."` or `pptx="..."` resolve relative to the deck HTML file.
- **Template and layout exclusivity:** Never combine `<layout>` definitions with a `template` attribute. Use template layouts when working with `.pptx` templates.
- **Empty reused slides:** A `<slide pptx="...">` tag must not contain child markup. Any child text or elements trigger a parse error.
- **Preview required for direct export:** Reused slides require a valid `preview` attribute pointing to an existing image file (SVG, PNG, JPEG, WebP) when compiling with `--svg`, `--png`, `--pdf`, or running Studio.
- **Previews of template decks:** Native CLI SVG, PNG and PDF previews draw supported template layout and master shapes behind authored slide content.
- **WebAssembly templates:** Registered project assets can supply a corporate `.potx` or `.pptx`. The Playground supports native placeholders, automatic binding, and template footers in the export. Native CLI previews additionally draw supported inherited artwork. Verbatim slide reuse via `<slide pptx>` requires the native CLI.
- **`.potx` templates:** A PowerPoint template file (`.potx`) works wherever a `.pptx` template does, in `template="..."` and `--template`. The output is always a `.pptx` presentation. A reused slide's `pptx="..."` accepts either extension when the source contains the selected slide.

## See also

- [HTML Reference: Document Structure and Templates](../html-reference.md#document-structure)
- [HTML Reference: Template and Layout Attributes](../html-reference.md#templates)
- [CSS Reference: Layout and Slot Selectors](../css-reference.md#selectors)
- [Command line reference: build, inspect and decompile](../api-reference.md#command-line)
- [Integration: Multi-file Decks and Components](08-integration.md)
