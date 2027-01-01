# 9. Quality, accessibility and pitfalls

presentlib accepts almost any input. A deck can build without a message and still look wrong, because most mistakes are not errors. This chapter covers the commands that catch problems before an audience does, the accessibility check, and one reference of the constructs that are skipped with only an advisory, or with no message at all.

- [The checking tools](#the-checking-tools)
- [Lint and strict mode](#lint-and-strict-mode)
- [A broken deck and its fix](#a-broken-deck-and-its-fix)
- [Looking at the layout](#looking-at-the-layout)
- [Exporting previews](#exporting-previews)
- [Text fit](#text-fit)
- [Accessibility](#accessibility)
- [Timed slides and awkward wraps](#timed-slides-and-awkward-wraps)
- [Rendering with LibreOffice](#rendering-with-libreoffice)
- [Skipped and ignored input](#skipped-and-ignored-input)
- [A CI check](#a-ci-check)
- [Edge cases](#edge-cases)
- [See also](#see-also)

The examples are in [`examples/guide/09-quality-and-pitfalls/`](../../examples/guide/09-quality-and-pitfalls/):

| File | Purpose |
|---|---|
| [`broken.html`](../../examples/guide/09-quality-and-pitfalls/broken.html) | **Intentionally failing.** Three slides on global temperature with five mistakes: a skipped `calc()`, text taller than its box, `layout="row"` on a `<box>`, a cramped label and a child wider than the slide. Do not copy it. |
| [`fixed.html`](../../examples/guide/09-quality-and-pitfalls/fixed.html) | The same slides, corrected. Passes `lint --strict --accessibility --typography` and `build --strict`. |
| [`accessibility.html`](../../examples/guide/09-quality-and-pitfalls/accessibility.html) | A chart and a NASA photograph with descriptions, decorative icons, and a slide that compares weak and useful alt text. Passes `lint --accessibility --strict`. |
| [`timing-and-wraps.html`](../../examples/guide/09-quality-and-pitfalls/timing-and-wraps.html) | **Intentionally failing.** A slide that advances too early, a cramped label and a number split from its unit, each followed by its fix. |
| [`ci.sh`](../../examples/guide/09-quality-and-pitfalls/ci.sh) | The CI script from [A CI check](#a-ci-check). |
| [`make-data.py`](../../examples/guide/09-quality-and-pitfalls/make-data.py), [`temperature.csv`](../../examples/guide/09-quality-and-pitfalls/temperature.csv), [`SOURCES.md`](../../examples/guide/09-quality-and-pitfalls/SOURCES.md) | `make-data.py` writes `temperature.csv` from the HadCRUT5 data and checks every figure the decks quote. `SOURCES.md` lists the sources and licences. |

The figures are real: HadCRUT5 global temperature from the Met Office Hadley Centre, through Our World in Data, given as the difference from the 1861 to 1890 average.

Run the commands from the repository root.

## The checking tools

| Tool | Answers | Needs |
|---|---|---|
| `presentlib lint` | Does text overflow, does anything fall off the slide, and does `advance-after` cut off an effect? | Nothing |
| `presentlib lint --accessibility` | Do informative visuals have a description? | Nothing |
| `presentlib lint --typography` | Does short text wrap, does a title break at a hyphen, are numbers separated from their units, or is table text too small for the canvas? | Nothing |
| `presentlib dev` | What does it look like while I edit? | A browser |
| `presentlib build --svg DIR` (and `--png`, `--pdf`) | What does it look like? | Nothing |
| `--initial-preview` | What does the slide show before its entrance animations play? | Nothing |
| `--show-boxes` | Where did each element end up? | Nothing |
| `presentlib inspect --layout` | What exact positions did layout produce? | Nothing |
| `presentlib inspect --native` | Which native PowerPoint attributes does the deck use, and which template layouts and placeholders exist? | Nothing |
| `presentlib verify --native` | Do the native package features survive a decompile and rebuild? | Nothing |
| `presentlib verify` | What does a second renderer make of the `.pptx`? | LibreOffice (`soffice`) |

Run strict lint first, then look at a render. Use `inspect --layout` when you need coordinates, and `verify --native` before you hand a deck to someone who will edit it.

```mermaid
flowchart LR
  A[Edit deck] --> B[lint --strict --accessibility --typography]
  B -->|Warnings| A
  B -->|Clean| C[build --strict]
  C --> D[Look at --svg or --png preview]
  D -->|Looks wrong| A
  D -->|Looks right| E[verify --native, or verify with LibreOffice]
  E --> F[Open in PowerPoint and check]
```

Lint covers geometry, slide timing, missing files and template placeholders. With the flags, it also checks descriptions and awkward wraps. The preview step stays in the sequence because the advisories in [skipped and ignored input](#skipped-and-ignored-input) allow lint to pass.

## Lint and strict mode

Problem: a warning scrolls past in the terminal and the build still succeeds, so a bad deck gets published.

```bash
presentlib lint deck.html            # print warnings, exit 0
presentlib lint deck.html --strict   # print warnings, exit 1 if there are any
presentlib build deck.html --strict  # same check, and write nothing on failure
```

| Situation | Exit code |
|---|---|
| Clean deck | `0`, prints `ok: no layout warnings (N slides)` |
| Advisories only, with or without `--strict` | `0`, prints the advisories, then `ok: no layout warnings (N slides)` |
| Warnings, no `--strict` | `0` |
| Warnings, `--strict` | `1` |
| An error on an element, such as a diagram provider that cannot run, with or without `--strict` | `1`, prints `error [slide N (line:col)]: <message>` |
| Parse error, script error, missing input or included file | `1`, prints `error: <message>` |

A script error and a missing input file, as run:

```text
error: Script error: JavaScript error: boom.html:1:7: boom
error: I/O error reading 'missing.html': No such file or directory (os error 2)
```

Both exit with `1` even without `--strict`. Warnings print as `warning [slide N (line:col)]: <message>`, where `line:col` is where the tag starts in the source file and slides are numbered from 1. Errors on an element use the same form with `error`. [`providers/deck.html`](../../examples/guide/08-integration/providers/deck.html) from chapter 8 prints one when no diagram provider is configured, and plain `lint` exits `1` on it:

```text
error [slide 2 (47:5)]: <diagram engine="steps">: external diagram providers require a configured CLI or Studio host
```

Advisories print as `advisory [line:col]: <message>`, with a slide number as well when they belong to an element. They report input that presentlib skipped or replaced: CSS it cannot apply, a `var()` that is never declared, an unknown value such as `theme="nonesuch"`, a deck setting or `<style>` block placed on a slide, a CSS property written as an attribute, a misspelt attribute, or an unrecognised HTML tag. `lint` and `build` print them, but `--strict` does not count them, so a deck with only advisories passes `lint --strict` and `build --strict`. Read them anyway: each one is something in your source that has no effect, or not the effect you wrote. To make the advisories for unsupported HTML tags and CSS selectors, declarations and values fail the command, add `--fail-on-unsupported` to `lint` or `build`.

## A broken deck and its fix

[`broken.html`](../../examples/guide/09-quality-and-pitfalls/broken.html) is **intentionally failing**. Its header comment says so. It is a test input, not a template.

```bash
presentlib lint examples/guide/09-quality-and-pitfalls/broken.html --strict
```

```text
advisory [slide 2 (42:5)]: 'layout' on <box> is ignored. Use a container such as <row> or <column>.
advisory [18:5]: unsupported CSS declaration `width: calc(100% * 40pt)`
warning [slide 1 (32:7)]: <p> text overflows box vertically (needs 122.5pt, has 8.0pt)
warning [slide 2 (44:9)]: <p> extends 20.4pt below the <column>
warning [slide 2 (45:9)]: <p> extends 63.2pt below the <column>
warning [slide 2 (46:9)]: <p> extends 87.1pt below the <column>
warning [slide 2 (49:9)]: <p> extends 20.4pt below the <column>
warning [slide 2 (50:9)]: <p> extends 44.3pt below the <column>
warning [slide 2 (51:9)]: <p> extends 68.2pt below the <column>
warning [slide 2 (54:9)]: <p> extends 20.4pt below the <column>
warning [slide 2 (55:9)]: <p> extends 44.3pt below the <column>
warning [slide 2 (56:9)]: <p> extends 68.2pt below the <column>
warning [slide 3 (80:5)]: <box> extends outside slide bounds (44.0, 79.0, 1200.0x402.0 vs 960x540)
warning [slide 3 (81:7)]: <chart> extends outside slide bounds (44.0, 79.0, 1200.0x402.0 vs 960x540)
```

Strict lint exits `1` on the warnings. The two advisories do not count for `--strict`. Without `--strict` the same lines print and the exit code is `0`. `build --strict` on this deck exits `1` and writes no `.pptx`. The first paragraph needs 122.5 pt. Its 40 pt frame has 16 pt of padding at the top and bottom, leaving 8 pt for text.

With `--typography`, lint also flags the cramped label:

```text
warning [slide 2 (45:9)]: <p> short text wraps onto 2 lines ("2024, the" / "warmest year"); widen or shorten it, or break it with <br>
```

The fixed deck:

```bash
presentlib lint examples/guide/09-quality-and-pitfalls/fixed.html --strict --accessibility --typography
```

```text
ok: no layout warnings (3 slides)
```

On slide 2, the `layout="row"` advisory explains why the cards stack in a column. The fixed-height box squeezes the three cards, and the warnings identify the paragraphs that spill below them. The typography warning identifies a label that also wraps in the preview.

### Warned: text taller than its box

```html
<!-- broken: 40pt is not enough for the text -->
<p class="card note" width="280pt" height="40pt">The global average for 2020 to 2025 is 1.33&nbsp;°C above …</p>

<!-- fixed: no fixed height, so the element grows to fit -->
<p class="card note" width="280pt">The global average for 2020 to 2025 is 1.33&nbsp;°C above …</p>
```

The paragraphs are shortened here. Remove the fixed height, or use [`autofit`](#text-fit) when the box size is a design requirement.

![Preview of the corrected overflow slide: a column chart of global temperature by decade from the 1950s to 2020 to 2025, beside a note card that grows to fit its text](../images/guide/09-quality-and-pitfalls/fixed-overflow.png)

*Slide 1 of `fixed.html`: with no fixed height, the note card grows to hold its six lines. This is a preview rendered by presentlib, not a PowerPoint screenshot.*

### Warned: a child wider than the slide

```html
<!-- broken: the slide is 960pt wide -->
<box width="1200pt" flex="1">

<!-- fixed: no width, so the box fills the slide's content area -->
<box flex="1">
```

Lint reports both the box and the chart inside it.

### Warned: an unknown layout name

```html
<slide layout="Title Slide">   <!-- warns when the deck or template has no such layout -->
```

A deck with no layout of that name prints `warning [slide 1 (2:1)]: <slide> references unknown layout 'Title Slide'`. Unknown layouts, template placeholders and transitions can fail strict lint. Unknown values for chart types and other enumerated settings produce [advisories](#unknown-values-of-enumerated-settings). For layouts and placeholders, see the [templates chapter](07-templates-and-reuse.md).

### Warned with `--typography`: a label in a narrow box

```html
<!-- broken: 90pt is too narrow, so the label wraps -->
<p class="label" width="90pt">2024, the warmest year</p>

<!-- fixed: the label has the card's full width -->
<p class="label">2024, the warmest year</p>
```

A wrapped label still fits inside the card, so plain lint has nothing to report. See [Timed slides and awkward wraps](#timed-slides-and-awkward-wraps) for the typography check.

### Advisories for unsupported CSS values and misplaced settings

```css
/* 1. CSS math multiplication requires a unitless operand. */
.cards { width: calc(100% * 40pt); gap: 16pt; }
```

```css
/* 1. Multiply by a unitless number, or mix units (calc(100% - 40pt)), or set no width: a row already fills the slide's content box. */
.cards { gap: 16pt; }
```

`calc()` itself is supported. `calc(800pt - 40pt)` gives 760 pt and `calc(100% - 10%)` gives 90% of the parent. `width: calc(100% - 40pt)` subtracts 40 pt from the containing width. The broken example multiplies a percentage by a length, so the compiler skips the declaration and the element keeps its default width.

```html
<box layout="row" class="cards" height="200pt">   <!-- broken: a box is always a column -->
<row class="cards" height="200pt">                <!-- fixed -->
```

`<box>` has no `layout` attribute. The advisory names the attribute, and the cards stay in a column. Use `<row>`, `<column>` or `<grid>` to choose the direction.

```html
<h1 align="center">Centred?</h1>          <!-- broken: align positions children, text is unchanged -->
<p text-align="center">Centred text</p>   <!-- fixed -->

<slide size="4:3" theme="dark">           <!-- broken: ignored on a slide -->
<deck size="16:9" theme="dark">           <!-- fixed -->
```

`size` and `theme` on a `<slide>` print `'size' on <slide> is ignored. Set it on <deck>.` and the same for `theme`. `align` on a heading prints nothing, because it is a valid attribute that positions children. The heading text stays where it was.

Advisories do not fail `--strict`; add `--fail-on-unsupported` to make the ones for unsupported HTML and CSS fail. A selector that matches no elements still produces no diagnostic.

## Looking at the layout

Render SVG previews with a dashed box around every element:

```bash
presentlib build deck.html -o deck.pptx --svg preview/ --show-boxes
```

The boxes show where layout placed things, which usually explains why two cards differ in height or why a footer is not at the bottom. On the first slide of [`accessibility.html`](../../examples/guide/09-quality-and-pitfalls/accessibility.html), the boxes show that the chart and the picture column share one row that fills the height between the lead and the source line. The picture keeps its own 200 by 203 pt size, so the space under the caption belongs to the column, not to the picture. The boxes appear in the SVG, PNG and PDF previews, not in the `.pptx`.

![Preview with dashed layout boxes drawn around the title, lead, decade chart, Earth photograph, caption and source line](../images/guide/09-quality-and-pitfalls/show-boxes.png)

*The first slide of `accessibility.html` built with `--show-boxes`: the dashed rectangles are the boxes layout computed. This is a preview rendered by presentlib, not a PowerPoint screenshot.*

When you need numbers, dump the resolved layout as JSON:

```bash
presentlib inspect deck.html --layout > layout.json   # positions and sizes after layout
presentlib inspect deck.html > ir.json                # the parsed deck, before layout
```

For [`fixed.html`](../../examples/guide/09-quality-and-pitfalls/fixed.html) the layout JSON is about 850 KB and the pre-layout JSON about 140 KB, so write them to a file. The layout JSON has the top-level keys `title`, `metadata`, `sections`, `kiosk_mode`, `show_loop`, `theme`, `width_pt`, `height_pt`, `layouts`, `slides` and `diagnostics`. Each slide has a `root`. Each node has `rect` (`x`, `y`, `width`, `height` in points), `node` (with `tag`), `style` and `children`. A script can assert positions:

```python
import json, subprocess

out = subprocess.run(["presentlib", "inspect", "deck.html", "--layout"],
                     capture_output=True, text=True, check=True).stdout
deck = json.loads(out)

def walk(node):
    yield node
    for child in node.get("children", []):
        yield from walk(child)

for slide in deck["slides"]:
    for node in walk(slide["root"]):
        r = node["rect"]
        assert r["x"] + r["width"] <= deck["width_pt"] + 1, node["node"]["tag"]
```

Run against `fixed.html`, this checks 3 slides at 960 x 540 pt and finds nothing outside the slide. Run against `broken.html`, it stops with `AssertionError: box`, the 1,200 pt box on slide 3. The `+ 1` mirrors the 1 pt tolerance in the [diagnostics table](../api-reference.md#diagnostics).

## Exporting previews

Build the fixed deck in four formats from one layout pass:

```bash
presentlib build examples/guide/09-quality-and-pitfalls/fixed.html --strict -o checked.pptx \
  --svg checked-svg --png checked-png --pdf checked.pdf
```

| Flag | Output |
|---|---|
| `--svg DIR` | `slide-1.svg`, `slide-2.svg`, … |
| `--png DIR` | `slide-1.png`, … (`--png-scale N` sets the scale relative to 96 dpi) |
| `--pdf FILE` | One multi-page vector PDF |
| `--show-boxes` | Dashed layout boxes in the SVG, PNG and PDF previews |

The command writes all four outputs. Use the PDF for a static review, PNGs for a handout, and keep the `.pptx` for editing. The previews are presentlib's own rendering, not PowerPoint's: native chart layout, Zoom behaviour, transitions and media playback depend on the viewer.

PNG and PDF export can use fonts loaded by the deck or installed on the host. If the requested family is unavailable, the renderer can use a bundled Liberation font and keep PDF text selectable.

## Text fit

Lint flags text that does not fit its own box. Two attributes change how text behaves in a box:

| Attribute | Effect |
|---|---|
| `autofit` (bare or `true`) | Shrinks the font so the text fits the box |
| `wrap="false"` | Turns off line wrapping |

Same paragraph, 300 pt wide and 40 pt tall, with and without `autofit`:

```html
<p width="300pt" height="40pt">This paragraph is much longer than the height it was given, so the text needs more room than the box has.</p>
<p width="300pt" height="40pt" autofit>This paragraph is much longer than the height it was given, so the text needs more room than the box has.</p>
```

Each paragraph alone on a slide, run through `lint --strict`:

```text
(first)   warning [slide 1 (3:5)]: <p> text overflows box vertically (needs 57.7pt, has 40.0pt)   exit 1
(second)  ok: no layout warnings (1 slides)                                                      exit 0
```

In the SVG output the text is 14 pt without `autofit` and 12.24 pt with it. The text got smaller instead of overflowing. That is the intended trade, but a long paragraph in a small box becomes hard to read, so review it on screen.

## Accessibility

Problem: a chart, an icon or a picture is read as nothing, or as noise, by a screen reader. Add `alt` to a visual that carries information, and `decorative` to one that does not. Both end up in the PowerPoint Reading Order pane, and the SVG preview carries the matching accessible label.

[`accessibility.html`](../../examples/guide/09-quality-and-pitfalls/accessibility.html) uses both:

```html
      <!-- informative: the description states the point, not "a chart" -->
      <chart kind="column" flex="1" show-legend="false" gap-width="40"
             categories="1850s, 1860s, 1870s, 1880s, 1890s, 1900s, 1910s, 1920s, 1930s, 1940s, 1950s, 1960s, 1970s, 1980s, 1990s, 2000s, 2010s, 2020s"
             alt="Column chart of decade averages. From the 1850s to the 1910s they stay within 0.1 °C of the 1861 to 1890 average. They reach 0.34 °C in the 1940s, then rise every decade from the 1960s, to 1.09 °C in the 2010s and 1.33 °C in 2020 to 2025.">
```

```html
        <image src="assets/earth-apollo-17.png" width="200pt" height="203pt" fit="contain"
               alt="Earth photographed from Apollo 17: Africa, the Arabian Peninsula and Madagascar under scattered cloud, with the Antarctic ice cap at the bottom." />
```

```html
        <!-- decorative: no alt, excluded from the reading order -->
        <icon name="flame" size="26pt" color="primary" decorative />
        <p class="fact" flex="1"><b>2024</b> was the warmest year on record, 1.53&nbsp;°C above 1861 to 1890.</p>
```

The deck has three slides. Slide 1 gives a column chart of global temperature by decade and the Apollo 17 photograph of Earth an `alt` each. Slide 2 marks three icons `decorative`, because the text beside each says the same, and gives a SmartArt process an `alt`, because its steps are not in the text. Slide 3 sets weak descriptions beside useful ones. The `alt` attribute is accepted on pictures, SVG, icons, shapes, charts, SmartArt and diagrams.

![Preview of a column chart of global temperature by decade from the 1850s to 2020 to 2025 beside the Apollo 17 photograph of Earth, both given descriptions in the source](../images/guide/09-quality-and-pitfalls/accessible-visuals.png)

*The chart and the photograph on the first slide of `accessibility.html` each carry an `alt` in the source. The descriptions are not visible on the slide: the chart's says what the bars show, and the photograph's says what is in the picture. This is a preview rendered by presentlib, not a PowerPoint screenshot.*

The check:

```bash
presentlib lint examples/guide/09-quality-and-pitfalls/accessibility.html --accessibility --strict
```

```text
ok: no layout warnings (3 slides)
```

### What the check reports

A variant of the deck with the chart's `alt` removed and `alt="Flame icon"` added to the decorative flame icon:

```text
$ presentlib lint acc-bad.html --accessibility --strict
warning [slide 1 (23:7)]: <chart> informative visuals need alt text or a decorative attribute
warning [slide 2 (44:9)]: <icon> decorative objects should omit alt text
```

Exit code `1`. The two messages behave differently:

| Message | Needs `--accessibility`? |
|---|---|
| `informative visuals need alt text or a decorative attribute` | Yes. Without the flag the same deck reports only the second message. |
| `decorative objects should omit alt text` | No. It is reported on every `lint` run. |

The missing-description check covers images, SVG, icons, diagrams, SmartArt, charts and media. Shapes accept `alt` but are not checked for a missing one. The check does not look inside a `decorative` object or inside a diagram. An element with `display: none` is skipped.

SmartArt is checked like any other visual. Without its `alt`, the SmartArt on slide 2 of `accessibility.html` passes plain `lint --strict` but fails `lint --accessibility --strict` with `warning [slide 2 (57:5)]: <smartart> informative visuals need alt text or a decorative attribute`.

Important considerations:

- Lint checks that a description exists. It cannot check that the description is true or useful, or that the reading order is right. `alt="Chart"` passes. Slide 3 of the example lists such weak descriptions next to useful ones. Open the Reading Order pane in PowerPoint.
- A whitespace-only `alt` counts as missing.
- A bare `decorative` attribute works. So do `decorative="true"` and `decorative="1"`.
- Describe what a reader would miss without the visual. For a chart, that is the pattern and the key values. For a photograph, it is what the picture shows, not its file name.

## Timed slides and awkward wraps

Problem: a self-running slide moves on while an effect is still playing, or a label that looked fine breaks in an odd place.

[`timing-and-wraps.html`](../../examples/guide/09-quality-and-pitfalls/timing-and-wraps.html) has one slide of each, each followed by the same slide fixed:

```bash
presentlib lint examples/guide/09-quality-and-pitfalls/timing-and-wraps.html --strict --typography
```

```text
warning [slide 1 (22:3)]: advance-after is 3000ms but the automatic effects run until 3600ms; the slide advances on the timer and cuts off effects still running. Set advance-after to at least 3600ms
warning [slide 3 (57:9)]: <p> short text wraps onto 2 lines ("Warmest year on" / "record"); widen or shorten it, or break it with <br>
warning [slide 3 (68:5)]: <p> "1.53" and "°C" are split across lines ("The 2024 global average was the first a…" / "°C above the 1861 to 1890 average."); join them with &nbsp;
```

Exit code `1`. Without `--typography`, the same run prints only the first warning. Slides 2 and 4, the fixed versions, produce nothing.

### Effects cut off by `advance-after`

The timer starts when the incoming transition ends. PowerPoint advances when it fires, even if effects are still running, and Studio and Playground do the same. Lint runs this check on every deck, with no flag.

- It times the automatic effects: those set to With Previous or After Previous before the first click. An After Previous effect starts when the longest effect before it ends. On slide 1, the title and the chart fade in together over 600 ms. The paragraph below them starts after them at 600 ms, then adds a 2,400 ms delay and a 600 ms fade, so it ends at 3,600 ms:

  ```html
  <slide name="Timer too short" advance-after="3000ms">
  ```

  ```html
  <p class="lead" animate-sequence='[{"effect":"entrance-fade","trigger":"after-previous","delayMs":2400,"durationMs":600}]'>2020 to 2025 averaged 1.33&nbsp;°C above 1861 to 1890. The warmest single year was 2024, at 1.53&nbsp;°C.</p>
  ```

  Slide 2 is the same slide with `advance-after="6000ms"`: the effects end at 3.6 s, and the paragraph gets 2.4 s of reading time after that.
- Repeat counts and auto-reverse are included. An effect that repeats until the slide ends or the next click is left out, because it is meant to be cut off. On-click effects are left out too.
- A timed caption that only fades in still needs reading time after it appears, and lint cannot know how long that is. Leave that time in `advance-after` yourself. [`presentlib.motion`](../js-templates.md#motion-helpers) computes both from the same steps.

### Wraps, with `--typography`

The flag reports two things:

- **Short text that wraps.** Six words or fewer on more than one line, in a heading, paragraph or shape. These are usually labels, where a wrap is rarely planned.
- **A number split from its unit.** A line that ends with a number while the next starts with a unit such as `m`, `km`, `t`, `%`, `°C` or `million`. This is reported for text of any length.

The check uses the line breaks of the SVG previews. PowerPoint measures text itself, so a label that only just fits in the preview can break at a different place in PowerPoint. Give a label room, or break it yourself.

![Preview of the slide before the fix: the label Warmest year on record wraps onto two lines and 1.53 is split from °C at a line end](../images/guide/09-quality-and-pitfalls/wraps-before.png)

*Slide 3 of `timing-and-wraps.html`, before the fix. The first card's label is 120 pt wide and wraps, and "1.53" ends one line while "°C" starts the next.*

![Preview of the slide after the fix: every card label fits on one line and 1.53 °C stays together](../images/guide/09-quality-and-pitfalls/wraps-after.png)

*Slide 4, after the fix. The label has the card's full width, and `&nbsp;` keeps each number with its unit. These are previews rendered by presentlib, not PowerPoint screenshots.*

The two slides differ only in these lines:

```html
<!-- before -->
<p class="label" width="120pt">Warmest year on record</p>
<p class="lead" width="560pt">The 2024 global average was the first above 1.5 °C: it came in at 1.53 °C above the 1861 to 1890 average.</p>

<!-- after -->
<p class="label">2024, the warmest year</p>
<p class="lead" width="560pt">The 2024 global average was the first above 1.5&nbsp;°C: it came in at 1.53&nbsp;°C above the 1861 to 1890 average.</p>
```

| To fix | Do |
|---|---|
| A label that wraps by accident | Widen the box, or shorten the text. The example drops the fixed width, so the label has the whole card. |
| A label that should take two lines | Put a `<br />` where it should break. Lint does not report authored breaks. |
| A number and its unit | Join them with `&nbsp;`, as in `1.53&nbsp;°C`. The non-breaking space is kept in the `.pptx`. |

The flag is off by default because a short title on two lines is a common, deliberate choice. Lists, tables, charts, SmartArt, rotated text and slide layouts are not checked.

## Rendering with LibreOffice

The SVG preview is presentlib's rendering. PowerPoint draws from the `.pptx`, so `verify` checks that file with a different renderer:

```bash
presentlib verify examples/guide/09-quality-and-pitfalls/fixed.html -o verify/
```

`soffice` must be on `PATH`. The command prints:

```text
wrote verify/fixed.pptx
rendered ground-truth PDF in verify/
```

Exit code `0`. `verify/` then holds `fixed.pptx` (about 17 KB) and `fixed.pdf` (about 95 KB). LibreOffice can also print Fontconfig warnings on stderr. Compare the PDF with the SVG preview yourself: `verify` renders it but does not compare the two.

Use `verify --template corporate.pptx --css overrides.css deck.html` to check a build that uses a template or extra stylesheets. Repeat `--css` for each stylesheet, in build order.

Without LibreOffice on `PATH`, `verify` still writes the `.pptx`, then fails with `error: LibreOffice verification failed: could not start soffice: No such file or directory (os error 2)` and exit code `1`. `verify --native` needs no LibreOffice. Its feature report compares visible corner radii and treats omitted arrowheads and explicit `type="none"` alike. It also reports whether each slide's transition and advance settings and its animation timeline survive. For SmartArt it compares diagram layouts, quick styles, colour schemes, palettes and item counts. For charts it compares data labels, number formats, label colours, gaps and value-axis settings. Animation steps are matched to their targets by content and position, not by their order in the shape tree. For `timing-and-wraps.html`:

```bash
presentlib verify --native examples/guide/09-quality-and-pitfalls/timing-and-wraps.html
```

```text
Slide 1 transition and advance settings preserved
Slide 2 transition and advance settings preserved
Slide 1 animation timeline preserved
Slide 2 animation timeline preserved
Native slide XML features (emitted / rebuilt / lost)
advance {"onClick":true,"afterMs":3000}: 1 / 1 / 0
advance {"onClick":true,"afterMs":6000}: 1 / 1 / 0
animEffect transition=in filter=fade: 6 / 6 / 0
cTn presetID=10 presetClass=entr nodeType=afterEffect: 2 / 2 / 0
cTn presetID=10 presetClass=entr nodeType=withEffect: 4 / 4 / 0
roundRect corner-radius=6.00pt: 22 / 22 / 0
roundRect corner-radius=8.00pt: 6 / 6 / 0
```

`verify` prints layout warnings but not lint's timer and typography checks, and it stops only on errors, so this deck's timer problem does not appear here. On a deck with a corporate template, the report names any inherited artwork or placeholder bindings that decompile could not retain (see [what decompile keeps](07-templates-and-reuse.md#what-decompile-keeps)). A completed rebuild can report lost features while returning exit code `0`. Differences between the SVG and the PDF are worth a look. For example, chart axis steps and legend wrapping in the SVG are approximations of what PowerPoint and LibreOffice draw.

## Rendering in PowerPoint

LibreOffice measures text, draws equations and lays out charts differently from PowerPoint, and it substitutes fonts it does not have. When the audience will open the deck in PowerPoint, check that rendering too:

1. Copy the `.pptx` to a new, uniquely named file, such as `deck-review-20261230.pptx`. Work on the copy, never the original.
2. Open the copy in PowerPoint and export it to PDF (**File > Export** on macOS, **File > Export > Create PDF/XPS** on Windows).
3. Close only that copy, without saving. Leave every other open presentation alone.
4. Review the PDF pages next to the SVG or PNG previews. A contact sheet of all the pages shows the rhythm of the deck.

PowerPoint for Mac is sandboxed. The first time it opens a file, it may ask for access to it. Grant access only to the copy you made. If you script these steps, act on the presentation whose full path is the copy's, never on whichever presentation is active, and stop if PowerPoint shows a dialog you did not expect.

## Skipped and ignored input

These inputs build in strict mode. Check the advisory lines for skipped declarations, misplaced settings and fallbacks, then inspect the rendered slide.

### CSS skipped with an advisory

`lint` and `build` print an advisory for each of these, and the rest of the stylesheet still applies.

| You write | What happens | Do this instead |
|---|---|---|
| `@keyframes` | The rule is skipped: `unsupported CSS at-rule`. The next rule still applies. | [PowerPoint animation presets](../animations.md) |
| `@supports selector(...)` or another condition that is not a declaration | The block is skipped: `unsupported CSS @supports condition`. `@supports (property: value)` with `not`, `and` and `or` works. | A declaration condition, such as `@supports (text-wrap: balance)` |
| `@import` in an inline `<style>`, or after another rule | Nothing is imported: `CSS @import … cannot be resolved from an embedded stylesheet` or `CSS @import must precede all rules at the top level`. Only a `@layer` order statement may come before the imports. | Put the `@import` lines at the top of a linked stylesheet (`<link rel="stylesheet">` or `--css`) |
| `:hover` and other browser states, or `:has()` inside `:is()`, `:not()` or `:where()` | The whole rule is skipped: `unsupported or invalid CSS selector`. | A plain class, or `:has()` at the top level of the selector |
| `outline`, `filter: blur()` and other filters, or two `drop-shadow()` in one `filter` | The declaration is skipped: `unsupported CSS declaration`. | `border` for an outline. One `filter: drop-shadow(...)` works on an opaque solid `<shape>` or a picture. |
| `filter: drop-shadow(...)` on text or a `<box>` | Not applied: `unsupported CSS filter: drop-shadow() supports editable shapes and images; other filters are not supported`. | A `<shape>`, or `box-shadow` on the box |
| `filter: drop-shadow(...)` on a `<shape>` with a semi-transparent fill or a `box-shadow` | Not applied: `unsupported CSS filter: drop-shadow() requires an opaque solid shape without box-shadow`. | An opaque fill, and one of the two shadows |
| A supported property with an invalid value (`padding: banana`) | The declaration is skipped: `unsupported CSS declaration`. The previous value stays. | Check the value in the [CSS reference](../css-reference.md) |
| `calc()` that multiplies two dimensions (`calc(100% * 40pt)`) | The declaration is skipped. The previous value stays. | Multiply a dimension by a unitless number, such as `calc(100% * 0.4)`. |
| `var(--name)` that is never declared, such as `var(--primary)` | An `unresolved or unsupported CSS value for` advisory, and the property is reset to its initial or inherited value, as in CSS, rather than keeping an earlier declaration. | Declare `--name`, add a fallback (`var(--name, primary)`), or write the bare token (`primary`) |
| `transform: scale(2)` on text | Not applied: `CSS transform cannot be expressed for this editable element`. | A larger `font-size`, `width` and `height` |
| `grid-template-columns: repeat(auto-fit, 1fr)` | The declaration is skipped because auto-repeat needs a definite length or percentage for each track. | Use `repeat(auto-fit, minmax(160pt, 1fr))` to fit columns with a minimum width. |

These work as in a browser and need no workaround: `calc()`, `min()`, `max()` and `clamp()`, including percentages mixed with lengths in sizes and offsets; project-local `@import` (including `layer(name)`), `@layer`, `revert-layer` and `:has()`; `@supports` declaration conditions, which test what presentlib supports; `@container` width queries, and height queries on a `container-type: size` ancestor; `repeat(auto-fit, minmax(…))`; logical margins and padding; `font-family` fallback lists; CSS counters; `em`, `rem`, `vw`, `vh`, `vmin` and `vmax`; `@media` on the slide size and orientation; attribute selectors; the `+` and `~` combinators; `:not()`, `:is()` and `:where()`; `::before` and `::after` with `content`; `white-space`; `transform: scale()` on shapes and pictures; and custom properties declared on any selector, not only `:root`. The [CSS reference](../css-reference.md) lists the accepted values, and its [compatibility table](../css-reference.md#compatibility-and-editability) lists what is skipped.

### Misplaced attributes and elements

| You write | What happens | Do this instead |
|---|---|---|
| `<style>` inside a `<slide>` | Advisory: `<style> inside <slide> is ignored. Move it to deck level.` Its rules are ignored. | Put `<style>` at deck level |
| `<script>` inside a `<slide>` | Advisory: `<script> inside <slide> has no slide scope. Move it to deck level.` The script still runs, in the shared deck scope, when scripting is enabled. | Put `<script>` at deck level |
| `theme` or `size` on `<slide>` | Advisory: `'size' on <slide> is ignored. Set it on <deck>.` The deck settings apply. | Put them on `<deck>` |
| `align="center"` to centre text | Centres children across the container, text is unchanged | `text-align="center"` |
| A CSS name as an attribute: `box-shadow="…"`, `min-width="…"`, `border-bottom="…"`, `padding-top="…"` | Advisory: `CSS property 'box-shadow' on <box> is ignored as an attribute. Use a stylesheet or style="…".` | A stylesheet or `style="..."` |
| `layout="row"` on a `<box>` | Advisory. The box stays a column. | `<row>` |
| A swapped-letter spelling such as `widht="300pt"` | Advisory: `Unrecognized attribute 'widht' on <p>. Did you mean 'width'?` Other unknown names, such as `bakground`, also report an advisory. | Check the spelling against the [HTML reference](../html-reference.md) |
| `**bold**`, `{color:text}` | Printed literally | `<b>` and `color` |
| `<legend>` outside a `<chart>` or `<fieldset>` | Generic container | Use it inside `<chart>` or `<fieldset>` |

### Misspelt or unsupported tags

| You write | What happens | Do this instead |
|---|---|---|
| `<headr>` | Generic container, with the advisory `HTML element <headr> is not recognized and was lowered as a generic box` | A supported element from the [element index](../html-reference.md) |
| `<custom-typo>` with no matching component | Generic container, with the advisory `Undefined component <custom-typo> was lowered as a generic box` | A supported element, or a [component](05-data-driven-decks.md) |
| `<icon name="no-such-icon">` | Advisory: `Unknown name='no-such-icon' on <icon> (the icon will not render)`. With `--fail-on-unsupported` it is an error. A simple typo gets a suggestion: `Unknown name='calender' on <icon> (the icon will not render). Did you mean 'calendar'?` | A built-in icon name |

### Selector aliases

Use either spelling in CSS for columns (`col` or `column`), images (`img` or `image`), and dividers (`hr` or `divider`).

Unknown attributes on supported elements report advisories. Author-defined `data-*` hooks remain available for CSS selectors. The chart-specific `data-labels` mistake reports an advisory pointing to `show-values`.

### Unknown values of enumerated settings

Each unknown value prints an advisory that names the fallback, such as `Unknown kind='sparkly' on <chart> (using column)`, and uses the fallback shown below.

| You write | What happens |
|---|---|
| `<deck theme="nonesuch">` | `default` theme |
| `<deck size="banana">` | 16:9 |
| `<chart kind="sparkly">` | `column` chart |
| `<smartart quick-style="fancy">` | Default quick style (`flat`) |
| `<smartart color-scheme="rainbow">` | Default colour scheme (`colorful`) |
| `<smartart type="nonsense">` | Default layout (`chevron`) |
| `<shape kind="blorp">` | Same as `rect` |
| `<p text-style="giant">` | Inherited typography |

### What lint does report

| Mistake | Message |
|---|---|
| Text taller than its own box by more than 2.5 pt | `<tag> text overflows box vertically (needs Npt, has Mpt)` |
| Text wider than its own box by more than 2.5 pt, as with `wrap="false"` | `<tag> text overflows box horizontally (needs Npt, has Mpt)` |
| An in-flow child more than 2.5 pt below its parent | `<tag> extends Npt below the <parent>` |
| An in-flow child more than 2.5 pt below a grid or slide's padded area | `<tag> extends Npt below the <parent> content area` |
| An element past the slide edge by more than 1 pt | `<tag> extends outside slide bounds (…)` |
| SmartArt text or shapes that do not fit | SmartArt messages |
| An unknown `layout` name | `<slide> references unknown layout '…'` |
| A `placeholder` that the slide's template layout does not have | `cannot bind placeholder '…': no match on the selected layout` |
| A `placeholder` on the wrong kind of element, such as a `<box>` on a picture placeholder | `placeholder 'pic' is incompatible with <box>` |
| An HTML `<layout>` used in a deck with a corporate template | `HTML layout '…' cannot be used with a corporate template`. `build` also stops with this error. |
| An image, video or audio file that cannot be read | `missing-asset: image '…' could not be read: …`, or `media` for video and audio |
| An unknown transition, such as `<deck transition="swirl">` | `Unknown slide transition 'swirl'.` |
| A link to a slide that doesn't exist, such as `<a href="#Missing">` | `slide link target "#Missing" was not found` |
| An automatic effect still running when `advance-after` fires | `advance-after is Nms but the automatic effects run until Mms; …` |
| With `--accessibility` | The two accessibility messages above |
| With `--typography` | The two wrap messages above |

### Intentional overlap and autofit

Lint checks the in-flow children of a container even when the container is absolutely positioned. To fix a paragraph that spills below its card, make room for the text or let the card grow. Intentional overlays can use absolute positioning. Review those overlaps in a preview.

With `autofit`, lint checks whether the text fits at the reduced font size. Review the preview to see whether that size is readable.

## A CI check

[`ci.sh`](../../examples/guide/09-quality-and-pitfalls/ci.sh) runs strict lint (with `--accessibility` and `--typography`), a strict build and `verify --native` on the decks that must stay clean. It then asserts that the two intentionally failing decks still fail, and that a failed strict build writes nothing, so a regression in the check itself cannot go unnoticed. An excerpt:

```bash
# Decks that must stay clean. Add yours here.
for deck in fixed.html accessibility.html; do
  # fail on layout, accessibility and typography warnings
  "$PRESENTLIB" lint "$deck" --strict --accessibility --typography
  "$PRESENTLIB" build "$deck" --strict -o "$OUT/${deck%.html}.pptx" --svg "$OUT/${deck%.html}-svg"
  # check the package and compare a decompile and rebuild (no LibreOffice needed)
  "$PRESENTLIB" verify --native "$deck" -o "$OUT/${deck%.html}-verify"
done

# The intentionally broken decks must keep failing, which proves the check still works.
if "$PRESENTLIB" lint broken.html --strict >/dev/null 2>&1; then
  echo "error: broken.html passed strict lint, so the CI check is not catching problems" >&2
  exit 1
fi
```

Run as `PRESENTLIB=/path/to/presentlib ./ci.sh` (default: `presentlib` on `PATH`). Each clean deck prints `ok: no layout warnings`, the files it wrote, and the `verify --native` table of package features (emitted, rebuilt after a decompile, and lost). The script ends with `ci: all checks passed`.

Exit code `0`. `set -euo pipefail` makes the first failing command fail the job. `build --strict` writes nothing when it fails, so a job cannot publish a deck with warnings. If the runner has LibreOffice, `presentlib verify deck.html -o artifacts/` (without `--native`) also keeps a PDF as a build artifact.

The repository runs the same idea over every example: [`scripts/check-examples.sh`](../../scripts/check-examples.sh) lints and builds each deck under `examples/` in CI, and expects the five decks that demonstrate a failure to fail with their intended message.

## Edge cases

- **`--strict` writes nothing on failure.** On a warning, `build --strict` exits `1` and reports that it did not write a new `.pptx`. If the output path already contains a file, that file remains unchanged. Check the exit code before publishing it. Advisories alone do not stop the build.
- **Errors always fail.** Both `lint` and `build` exit `1` on errors, including a diagram provider failure. Warnings cause a failure with `--strict`. Advisories allow the command to complete.
- **`autofit` hides overflow from lint.** Review autofit text on screen.
- **`--accessibility` is opt-in for missing descriptions.** The conflict check (`decorative` plus `alt`) runs on every `lint`.
- **`verify` needs LibreOffice.** Without `soffice`, `verify` fails after writing the `.pptx`. `verify --native` needs no LibreOffice.
- **Empty animated text does not survive a round trip.** Decompile drops empty text shapes, so an effect on an empty `<p>` is reported lost (`Effect 2 effect: present -> (missing)`). This often comes from a `p-for` row whose last item is an empty string. Filter empty items out, or leave empty labels unanimated.
- **Large `inspect` output.** `inspect --layout` on the chapter 3 deck writes about 3.9 MB of JSON. Redirect it to a file, or pipe it into `head` or `jq`: `inspect` stops quietly with status 0 when the reader closes the pipe.
- **Keep a broken fixture.** A deliberately broken deck, asserted in CI, proves the check still catches problems.
- **A render is still required.** Everything in the [skipped and ignored input](#skipped-and-ignored-input) tables passes `--strict`. Look at `--svg` or `--png` output before sharing a deck.

## See also

- [API reference: CLI](../api-reference.md) lists every flag and the exit codes.
- [API reference: diagnostics](../api-reference.md#diagnostics) lists the lint messages.
- [HTML reference: accessibility metadata](../html-reference.md#accessibility-metadata)
- [HTML reference: common mistakes](../html-reference.md#common-mistakes)
- [CSS reference: not supported](../css-reference.md#compatibility-and-editability)
- Previous: [8. Integration](08-integration.md)
- Next: [10. Cookbook](10-cookbook.md)
