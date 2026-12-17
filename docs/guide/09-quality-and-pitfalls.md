# 9. Quality, accessibility and pitfalls

presentlib accepts almost any input. A deck can build without a message and still look wrong, because most mistakes are not errors. This chapter covers the commands that catch problems before an audience does, the accessibility check, and one table of the constructs that are ignored silently.

- [The checking tools](#the-checking-tools)
- [Lint and strict mode](#lint-and-strict-mode)
- [A broken deck and its fix](#a-broken-deck-and-its-fix)
- [Looking at the layout](#looking-at-the-layout)
- [Exporting previews](#exporting-previews)
- [Text fit](#text-fit)
- [Accessibility](#accessibility)
- [Timed slides and awkward wraps](#timed-slides-and-awkward-wraps)
- [Rendering with LibreOffice](#rendering-with-libreoffice)
- [Silently ignored input](#silently-ignored-input)
- [A CI check](#a-ci-check)
- [Edge cases](#edge-cases)
- [See also](#see-also)

The examples are in [`examples/guide/09-quality-and-pitfalls/`](../../examples/guide/09-quality-and-pitfalls/):

| File | Purpose |
|---|---|
| [`broken.html`](../../examples/guide/09-quality-and-pitfalls/broken.html) | **Intentionally failing.** Packs six mistakes into four slides. Do not copy it. |
| [`fixed.html`](../../examples/guide/09-quality-and-pitfalls/fixed.html) | The same content, corrected. Passes strict lint and build. |
| [`accessibility.html`](../../examples/guide/09-quality-and-pitfalls/accessibility.html) | Informative and decorative visuals. Passes `lint --accessibility --strict`. |
| [`timing-and-wraps.html`](../../examples/guide/09-quality-and-pitfalls/timing-and-wraps.html) | **Intentionally failing.** A slide that advances too early, a cramped label and a number split from its unit, each beside its fix. |
| [`ci.sh`](../../examples/guide/09-quality-and-pitfalls/ci.sh) | The CI script from [A CI check](#a-ci-check). |

Commands below were run from the repository root with the CLI built from this repository. Output is copied from those runs.

## The checking tools

| Tool | Answers | Needs |
|---|---|---|
| `presentlib lint` | Does text overflow, does anything fall off the slide, and does `advance-after` cut off an effect? | Nothing |
| `presentlib lint --accessibility` | Do informative visuals have a description? | Nothing |
| `presentlib lint --typography` | Does short text wrap, or a number land on a different line from its unit? | Nothing |
| `presentlib build --svg DIR` (and `--png`, `--pdf`) | What does it look like? | Nothing |
| `--show-boxes` | Where did each element end up? | Nothing |
| `presentlib inspect --layout` | What exact positions did layout produce? | Nothing |
| `presentlib verify` | What does a second renderer make of the `.pptx`? | LibreOffice (`soffice`) |

Run strict lint first, then look at a render. Use `inspect --layout` when you need coordinates.

```mermaid
flowchart LR
  A[Edit deck] --> B[lint --strict --accessibility --typography]
  B -->|Warnings| A
  B -->|Clean| C[build --strict]
  C --> D[Look at --svg or --png preview]
  D -->|Looks wrong| A
  D -->|Looks right| E[verify with LibreOffice, optional]
  E --> F[Open in PowerPoint and check]
```

Lint covers geometry and slide timing. With the flags, it also checks descriptions and awkward wraps. The preview step stays in the sequence because the silent table below passes lint.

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
| Warnings, no `--strict` | `0` |
| Warnings, `--strict` | `1` |
| Parse error, script error, missing file | `1`, prints `error: <message>` |

A script error and a missing input file, as run:

```text
error: Script error: JavaScript error: boom
error: I/O error reading 'missing.html': No such file or directory (os error 2)
```

Both exit with `1` even without `--strict`. Warnings print as `warning [slide N (line:col)]: <message>`, where `line:col` is where the tag starts in the source file.

## A broken deck and its fix

[`broken.html`](../../examples/guide/09-quality-and-pitfalls/broken.html) is **intentionally failing**. Its header comment says so. It is a test input, not a template.

```bash
presentlib lint examples/guide/09-quality-and-pitfalls/broken.html --strict
```

```text
warning [slide 1 (20:5)]: <p> text overflows box vertically (needs 38.8pt, has 16.0pt)
warning [slide 2 (26:5)]: <box> extends outside slide bounds (44.0, 77.0, 1200.0x80.0 vs 960x540)
warning [slide 2 (26:52)]: <p> extends outside slide bounds (56.0, 89.0, 1176.0x20.0 vs 960x540)
warning [slide 4 (42:3)]: <slide> references unknown layout 'Title Slide'
```

Exit code `1`. Without `--strict` the same warnings print and the exit code is `0`. `build --strict` on this deck exits `1` and writes no `.pptx`. The first number in each message is the distance to fix: the paragraph needs 38.8 pt and has 16.0 pt.

The fixed deck:

```bash
presentlib lint examples/guide/09-quality-and-pitfalls/fixed.html --strict
```

```text
ok: no layout warnings (3 slides)
```

Three problems produce the four warnings above: the overflow, the out-of-bounds box (reported for the box and its paragraph) and the unknown layout. The problems on slide 3 produce nothing.

### Warned: text taller than its box

```html
<!-- broken: 40pt is not enough for the text -->
<p class="card" height="40pt">A long paragraph…</p>

<!-- fixed: no fixed height, so the element grows to fit -->
<p class="card">A long paragraph…</p>
```

Remove the fixed height, or use [`autofit`](#text-fit) when the box size is a design requirement.

![Preview of the corrected overflow slide, where the paragraph grows to fit its text](../images/guide/09-quality-and-pitfalls/fixed-overflow.png)

*The corrected slide from `fixed.html`: with no fixed height the card grows to hold both lines. This is a preview rendered by presentlib, not a PowerPoint screenshot.*

### Warned: a child wider than the slide

```html
<!-- broken: the slide is 960pt wide -->
<box class="card" width="1200pt" height="80pt">…</box>

<!-- fixed -->
<box class="card" width="800pt" height="80pt">…</box>
```

Lint reports both the box and the paragraph inside it.

### Warned: an unknown layout name

```html
<slide layout="Title Slide">   <!-- warns when the deck or template has no such layout -->
```

This is the only "wrong name" that lint reports. See the [templates chapter](07-templates-and-reuse.md).

### Silent: a selector that never matches, `calc()`, `align`, deck settings on a slide

```css
/* broken: col is the markup alias, CSS matches the internal name */
col { background: surface; padding: 12pt; }
/* fixed */
column { gap: 8pt; }

/* broken: the declaration is dropped */
.wide { width: calc(100% - 40pt); }
/* fixed */
.wide { width: 800pt; }
```

```html
<h1 align="center">Centred?</h1>          <!-- broken: align positions children, text is unchanged -->
<p text-align="center">Centred text</p>   <!-- fixed -->

<slide size="4:3" theme="dark">           <!-- broken: ignored on a slide -->
<deck size="16:9" theme="dark">           <!-- fixed -->
```

The broken deck also puts a `<style>` block inside a slide, sets `quick-style="fancy"` and writes `**bold**`. None of these warned. The fixed deck moves each one to where it takes effect, and the render shows the result:

- `theme="dark"` and `size="16:9"` sit on `<deck>`.
- `text-align="center"` centres the first card's text.
- `<b>bold</b>` replaces the asterisks.

Why it matters: lint covers geometry. It does not tell you that your markup or CSS was understood. The [silent table](#silently-ignored-input) lists the rest.

## Looking at the layout

Render SVG previews with a dashed box around every element:

```bash
presentlib build deck.html -o deck.pptx --svg preview/ --show-boxes
```

The boxes show where layout placed things, which usually explains why two cards differ in height or why a footer is not at the bottom. [`accessibility.html`](../../examples/guide/09-quality-and-pitfalls/accessibility.html) was reviewed this way. The boxes showed that the first slide's chart is 240 pt tall and leaves the lower half of the slide empty, which is a design choice you can only see in a render. The boxes appear in the SVG and PNG output.

![Preview with dashed layout boxes drawn around the title, chart, picture, and icon row](../images/guide/09-quality-and-pitfalls/show-boxes.png)

*The first slide of `accessibility.html` built with `--show-boxes`: the dashed rectangles are the boxes layout computed. This is a preview rendered by presentlib, not a PowerPoint screenshot.*

When you need numbers, dump the resolved layout as JSON:

```bash
presentlib inspect deck.html --layout > layout.json   # positions and sizes after layout
presentlib inspect deck.html > ir.json                # the parsed deck, before layout
```

For [`fixed.html`](../../examples/guide/09-quality-and-pitfalls/fixed.html) the layout JSON is about 118 KB and the pre-layout JSON about 25 KB, so write them to a file. The layout JSON has the top-level keys `title`, `metadata`, `sections`, `theme`, `width_pt`, `height_pt`, `layouts`, `slides` and `diagnostics`. Each slide has a `root`. Each node has `rect` (`x`, `y`, `width`, `height` in points), `node` (with `tag`), `style` and `children`. A script can assert positions:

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

Run against `fixed.html`, this checks 3 slides at 960 x 540 pt and finds nothing outside the slide. The `+ 1` mirrors the 1 pt tolerance in the [diagnostics table](../api-reference.md#diagnostics).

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
| `--show-boxes` | Dashed layout boxes in the SVG files |

These runs wrote the PNG and PDF files. Use the PDF for a static review, PNGs for a handout, and keep the `.pptx` for editing. The previews are presentlib's own rendering, not PowerPoint's: native chart layout, Zoom behaviour, transitions and media playback depend on the viewer.

PNG and PDF export can use fonts loaded by the deck or installed on the host. If the requested family is unavailable, the renderer can use a bundled Liberation font and keep PDF text selectable.

## Text fit

Lint flags text that does not fit its own box. Two attributes change how text behaves in a box:

| Attribute | Effect |
|---|---|
| `autofit` (bare or `true`) | Shrinks the font so the text fits the box |
| `wrap="false"` | Turns off line wrapping |

Same paragraph, 300 pt wide and 40 pt tall, with and without `autofit`:

```html
<p width="300pt" height="40pt">This paragraph is much longer than the height…</p>
<p width="300pt" height="40pt" autofit>This paragraph is much longer than the height…</p>
```

```text
(first)   warning [slide 1 (5:5)]: <p> text overflows box vertically (needs 57.7pt, has 40.0pt)   exit 1
(second)  ok: no layout warnings (1 slides)                                                      exit 0
```

In the SVG output the text is 14 pt without `autofit` and 9.62 pt with it. The text got smaller instead of overflowing. That is the intended trade, but a long paragraph in a small box becomes hard to read, so review it on screen.

## Accessibility

Problem: a chart, an icon or a picture is read as nothing, or as noise, by a screen reader. Add `alt` to a visual that carries information, and `decorative` to one that does not. Both end up in the PowerPoint Reading Order pane, and the SVG preview carries the matching accessible label.

[`accessibility.html`](../../examples/guide/09-quality-and-pitfalls/accessibility.html) uses both:

```html
<!-- informative: the description states the point, not "a chart" -->
<chart kind="line" categories="Jan, Feb, Mar, Apr, May" width="430pt" height="240pt"
       alt="Weekly demand rises from 120 units in January to 310 units in May.">
  <series name="Units" values="120, 160, 210, 260, 310" color="primary" />
</chart>

<!-- decorative: no alt, excluded from the reading order -->
<box class="rule" decorative />
<image src="../../assets/badge.svg" width="32pt" height="32pt" decorative />
```

The deck has a line chart, a picture, an icon and a SmartArt diagram with `alt`, and a divider line and a badge with `decorative`. The `alt` attribute is accepted on pictures, SVG, icons, shapes, charts, SmartArt and diagrams.

![Preview of a line chart, a picture, and an icon with a label, all given descriptions in the source](../images/guide/09-quality-and-pitfalls/accessible-visuals.png)

*The chart, picture and icon on the first slide of `accessibility.html` each carry an `alt` in the source. The descriptions are not visible on the slide. This is a preview rendered by presentlib, not a PowerPoint screenshot.*

The check:

```bash
presentlib lint examples/guide/09-quality-and-pitfalls/accessibility.html --accessibility --strict
```

```text
ok: no layout warnings (2 slides)
```

### What the check reports

A variant of the deck with the chart's `alt` removed and an `alt` added to a `decorative` image:

```text
$ presentlib lint acc-bad.html --accessibility --strict
warning [slide 1 (14:7)]: <chart> informative visuals need alt text or a decorative attribute
warning [slide 2 (38:9)]: <image> decorative objects should omit alt text
```

Exit code `1`. Observed behaviour of the two messages:

| Message | Needs `--accessibility`? |
|---|---|
| `informative visuals need alt text or a decorative attribute` | Yes. Without the flag the same deck printed only the second message. |
| `decorative objects should omit alt text` | No. It is reported on every `lint` run. |

The missing-description check covers images, SVG, icons, diagrams, SmartArt, charts and media. Shapes accept `alt` but are not checked for a missing one. The check does not look inside a `decorative` object or inside a diagram. An element with `display: none` is skipped.

The first run of the chapter's own `fixed.html` shows the check on a real deck. Before its SmartArt got an `alt`, `lint --accessibility --strict` reported `<smartart> informative visuals need alt text or a decorative attribute` while plain `lint --strict` passed. That is why `fixed.html` now has `alt` on its SmartArt.

Important considerations:

- Lint checks that a description exists. It cannot check that the description is true or useful, or that the reading order is right. Open the Reading Order pane in PowerPoint.
- A whitespace-only `alt` counts as missing.
- A bare `decorative` attribute works. So do `decorative="true"` and `decorative="1"`.
- The badge in the example is a white-stroke SVG, so it sits on a coloured `<box>`. On a white slide it would be invisible, and nothing would warn you.

## Timed slides and awkward wraps

Problem: a self-running slide moves on while an effect is still playing, or a label that looked fine breaks in an odd place.

[`timing-and-wraps.html`](../../examples/guide/09-quality-and-pitfalls/timing-and-wraps.html) has one of each, next to the fixed version:

```bash
presentlib lint examples/guide/09-quality-and-pitfalls/timing-and-wraps.html --strict --typography
```

```text
warning [slide 1 (15:3)]: advance-after is 3000ms but the automatic effects run until 3600ms; the slide advances on the timer and cuts off effects still running. Set advance-after to at least 3600ms
warning [slide 2 (24:5)]: <p> short text wraps onto 2 lines ("LEAVING THE" / "PAD"); widen or shorten it, or break it with <br>
warning [slide 2 (28:5)]: <p> "406,771" and "km" are split across lines ("A record distance of 406,771" / "km from Earth."); join them with &nbsp;
```

Exit code `1`. Without `--typography`, the same run prints only the first warning.

### Effects cut off by `advance-after`

The timer starts when the incoming transition ends. PowerPoint advances when it fires, even if effects are still running, and Studio and Playground do the same. Lint runs this check on every deck, with no flag.

- It times the automatic effects: those set to With Previous or After Previous before the first click. An After Previous effect starts when the longest effect before it ends. On slide 1, the second paragraph starts at 600 ms, after the title, and adds a 2,400 ms delay and a 600 ms fade, so it ends at 3,600 ms.
- Repeat counts and auto-reverse are included. An effect that repeats until the slide ends or the next click is left out, because it is meant to be cut off. On-click effects are left out too.
- A timed caption that only fades in still needs reading time after it appears, and lint cannot know how long that is. Leave that time in `advance-after` yourself. [`presentlib.motion`](../js-templates.md#motion-helpers) computes both from the same steps.

### Wraps, with `--typography`

The flag reports two things:

- **Short text that wraps.** Six words or fewer on more than one line, in a heading, paragraph or shape. These are usually labels, where a wrap is rarely planned.
- **A number split from its unit.** A line that ends with a number while the next starts with a unit such as `m`, `km`, `t`, `%` or `million`. This is reported for text of any length.

The check uses the line breaks of the SVG previews. PowerPoint measures text itself, so a label that only just fits in the preview can break at a different place in PowerPoint. Give a label room, or break it yourself.

| To fix | Do |
|---|---|
| A label that wraps by accident | Widen the box, or shorten the text. The example uses `FUELLED MASS` in a wider box. |
| A label that should take two lines | Put a `<br />` where it should break. Lint does not report authored breaks. |
| A number and its unit | Join them with `&nbsp;`, as in `406,771&nbsp;km`. The non-breaking space is kept in the `.pptx`. |

The flag is off by default because a short title on two lines is a common, deliberate choice. Lists, tables, charts, SmartArt, rotated text and slide layouts are not checked.

## Rendering with LibreOffice

The SVG preview is presentlib's rendering. PowerPoint draws from the `.pptx`, so `verify` checks that file with a different renderer:

```bash
presentlib verify examples/guide/09-quality-and-pitfalls/fixed.html -o verify/
```

`soffice` was found on `PATH` here (`/opt/homebrew/bin/soffice`), so this was executed:

```text
wrote /tmp/09/verify/fixed.pptx
convert /tmp/09/verify/fixed.pptx as a Impress document -> /private/tmp/09/verify/fixed.pdf using filter : impress_pdf_Export
rendered ground-truth PDF in /tmp/09/verify
```

Exit code `0`. `verify/` held `fixed.pptx` (13 KB) and `fixed.pdf` (40 KB). The command also printed Fontconfig warnings on stderr, which came from the LibreOffice environment. The PDF was produced but **not visually compared** with the SVG preview for this chapter.

Without LibreOffice on `PATH`, `verify` fails with a message. In that case, treat the step as not executed. Differences between the SVG and the PDF are worth a look. For example, chart axis steps and legend wrapping in the SVG are approximations of what PowerPoint and LibreOffice draw.

## Silently ignored input

Lint does not check that the markup or CSS was understood. Everything below builds with no warning, in strict mode too, except where the last column says so. This is the single reference table for the guide; other chapters link here.

Each row was verified by building a pair of minimal decks, one with the construct and one without or with the corrected form, and comparing the SVG and slide XML. "No warning" was checked with `build` and `lint --strict`.

### Unsupported CSS

| You write | What happens | Do this instead |
|---|---|---|
| `calc()` | The declaration is dropped, the default applies | A fixed length, `%`, or `flex` |
| `em`, `rem`, `vw`, `vh` units | Dropped. A 960 pt wide box stayed 960 pt wide. | `pt`, `px` or `%` |
| `@media` | The block is skipped, its rules do not apply | Separate decks or build-time script |
| `@import`, `@keyframes` | The statement is skipped. The next rule still applies and nothing is imported. | `<link rel="stylesheet">`, [PowerPoint animation presets](../animations.md) |
| Attribute selectors (`[height]`) | Rule not applied | A class |
| `+` and `~` combinators (`.k + .k`) | Rule not applied | A class |
| `:hover`, `:not()` | The pseudo-class is dropped and the rest of the selector still matches. In testing, `.k:hover { background: red }` made every `.k` red. | A plain class |
| `::before`, `::after` | The pseudo-element is dropped. In testing, `.k::before { background: red }` also coloured `.k` itself. | A real child element |
| `outline`, `filter`, `white-space` | Not applied | `border`, `wrap="false"` |
| `transform` other than `rotate` (`scale(2)`) | Not applied | A larger `width` and `height` |
| A custom property declared outside `:root` | `var(--c)` does not resolve, the property is skipped | Declare it on `:root` |
| `grid-template-columns` with a track it cannot read (`repeat(auto-fill, 100pt)`) | The whole declaration is ignored | `fr`, lengths, percentages, `minmax()`, `repeat(N, …)` |
| A supported property with an invalid value (`padding: banana`) | Skipped, the previous value stays | Check the value in the [CSS reference](../css-reference.md) |

### Misplaced attributes and elements

| You write | What happens | Do this instead |
|---|---|---|
| `<style>` inside a `<slide>` | Ignored. Its rules never applied in testing. | Put `<style>` at deck level |
| `<script>` inside a `<slide>` | Produces no output | Put `<script>` at deck level |
| `theme` or `size` on `<slide>` | Ignored | Put them on `<deck>` |
| `align="center"` to centre text | Centres children across the container, text is unchanged | `text-align="center"` |
| A CSS name as an attribute: `box-shadow="…"`, `min-width="…"` | Ignored. Output identical to leaving it out. | A stylesheet or `style="..."` |
| A misspelt attribute (`widht="300pt"`) | Ignored | Check the spelling against the [HTML reference](../html-reference.md) |
| `**bold**`, `{color:text}` | Printed literally | `<b>` and `color` |
| `<legend>` outside a `<chart>` or `<fieldset>` | Generic container | Use it inside `<chart>` or `<fieldset>` |

### Misspelt or unsupported tags

| You write | What happens | Do this instead |
|---|---|---|
| `<headr>`, `<custom-typo>` | Generic container. Standard HTML tags that are unsupported emit an `Advisory` diagnostic with line/column. | A supported element from the [element index](../html-reference.md) |
| `<icon name="no-such-icon">` | Renders nothing (an `alt` still creates an empty labelled group) | A built-in icon name |

### Internal selector names

CSS matches the internal element name, not the markup alias.

| Markup | CSS selector | Verified |
|---|---|---|
| `<col>` | `column` | `col { … }` did not match. `column { … }` filled the box. |
| `<img>` | `image` | `img { border-radius: 999pt }` was not applied. `image { … }` clipped the picture to a circle. |
| `<hr>` | `divider` | Per the [CSS reference](../css-reference.md). Not run for this chapter. |

### Unknown values of enumerated settings

In each case the output was identical to the default, and nothing was printed.

| You write | What happens |
|---|---|
| `<deck theme="nonesuch">` | `default` theme |
| `<deck size="banana">` | 16:9 |
| `<chart kind="sparkly">` | `column` chart |
| `<smartart quick-style="fancy">` | Default quick style (`flat`) |
| `<smartart color-scheme="rainbow">` | Default colour scheme (`colorful`) |
| `<smartart type="nonsense">` | Default layout (`chevron`) |
| `<shape kind="blorp">` | Same as `rect` |
| `<deck transition="swirl">` | No transition |
| `<p text-style="giant">` | Body text style |

### What lint does report

| Mistake | Message |
|---|---|
| Text taller than its own box by more than 2.5 pt | `<tag> text overflows box vertically (needs Npt, has Mpt)` |
| An element past the slide edge by more than 1 pt | `<tag> extends outside slide bounds (…)` |
| SmartArt text or shapes that do not fit | SmartArt messages |
| An unknown `layout` name | `<slide> references unknown layout '…'` |
| An automatic effect still running when `advance-after` fires | `advance-after is Nms but the automatic effects run until Mms; …` |
| With `--accessibility` | The two accessibility messages above |
| With `--typography` | The two wrap messages above |

### Gaps in lint

- **A fixed-height container.** A long `<p>` with no height of its own inside a `<box height="40pt">` produced `ok: no layout warnings`. Put the fixed height on the text element when you want lint to check it, and look at the render for any container with a fixed size.
- **`wrap="false"`.** A one-line paragraph far longer than the slide produced `ok: no layout warnings`. Check it in the render.
- **`autofit`.** It removes the overflow warning because the text shrinks. A box that is too small stays quiet.

A one-slide deck with a 300 pt wide, 40 pt tall `<box>` holding a long paragraph, run through `lint --strict`, printed:

```text
ok: no layout warnings (1 slides)
```

## A CI check

[`ci.sh`](../../examples/guide/09-quality-and-pitfalls/ci.sh) runs strict lint (with `--accessibility`) and strict build on the decks that must stay clean. It then asserts that the intentionally broken deck still fails, so a regression in the check itself cannot go unnoticed.

```bash
for deck in fixed.html accessibility.html; do
  "$PRESENTLIB" lint "$deck" --strict --accessibility
  "$PRESENTLIB" build "$deck" --strict -o "$OUT/${deck%.html}.pptx" --svg "$OUT/${deck%.html}-svg"
done

if "$PRESENTLIB" lint broken.html --strict >/dev/null 2>&1; then
  echo "error: broken.html passed strict lint" >&2; exit 1
fi
```

Run as `PRESENTLIB=/path/to/presentlib ./ci.sh` (default: `presentlib` on `PATH`). The run for this chapter:

```text
ok: no layout warnings (3 slides)
wrote …/fixed.pptx (3 slides in 159.4ms)
wrote …/fixed-svg/slide-1.svg
wrote …/fixed-svg/slide-2.svg
wrote …/fixed-svg/slide-3.svg
ok: no layout warnings (2 slides)
wrote …/accessibility.pptx (2 slides in 131.9ms)
wrote …/accessibility-svg/slide-1.svg
wrote …/accessibility-svg/slide-2.svg
ci: all checks passed
```

Exit code `0`. `set -euo pipefail` makes the first failing command fail the job. `build --strict` writes nothing when it fails, so a job cannot publish a deck with warnings. If the runner has LibreOffice, add `presentlib verify deck.html -o artifacts/` to keep a PDF as a build artifact.

## Edge cases

- **`--strict` writes nothing.** On a warning, `build --strict` exits `1` and produces no `.pptx`. Verified: no file existed after the broken deck's strict build.
- **Without `--strict`, warnings do not fail.** Only errors (parse, script, missing file) change the exit code.
- **`autofit` hides overflow from lint.** Review autofit text on screen.
- **`--accessibility` is opt-in for missing descriptions.** The conflict check (`decorative` plus `alt`) runs on every `lint`.
- **`verify` needs LibreOffice.** If `soffice` is missing, state the step as not executed rather than skipping it silently.
- **Large `inspect` output.** Redirect to a file. Piping into `head` can print a harmless broken-pipe error.
- **Keep a broken fixture.** A deliberately broken deck, asserted in CI, proves the check still catches problems.
- **A render is still required.** Everything in the silent table passes lint. Look at `--svg` or `--png` output before sharing a deck.

## See also

- [API reference: CLI](../api-reference.md) lists every flag and the exit codes.
- [API reference: diagnostics](../api-reference.md#diagnostics) lists the lint messages.
- [HTML reference: accessibility metadata](../html-reference.md#accessibility-metadata)
- [HTML reference: common mistakes](../html-reference.md#common-mistakes)
- [CSS reference: not supported](../css-reference.md#compatibility-and-editability)
- Previous: [8. Integration](08-integration.md)
- Next: [10. Cookbook](10-cookbook.md)
