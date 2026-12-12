# 8. Quality and pitfalls

presentlib accepts almost any input, so a deck can build cleanly and still look wrong. This chapter covers the tools that catch problems before an audience does, then the mistakes that tools cannot catch.

- [The checking tools](#the-checking-tools)
- [Lint and strict mode](#lint-and-strict-mode)
- [Looking at the layout](#looking-at-the-layout)
- [Rendering with LibreOffice](#rendering-with-libreoffice)
- [Controlling text fit](#controlling-text-fit)
- [A broken deck and its fix](#a-broken-deck-and-its-fix)
- [Silent failures](#silent-failures)
- [A CI check](#a-ci-check)
- [Edge cases](#edge-cases)
- [See also](#see-also)

The examples are [`examples/guide/08-pitfalls-broken.html`](../../examples/guide/08-pitfalls-broken.html) and [`examples/guide/08-pitfalls-fixed.html`](../../examples/guide/08-pitfalls-fixed.html). The first is intentionally broken. Do not copy it.

## The checking tools

| Tool | Answers | Needs |
|---|---|---|
| `presentlib lint` | Does text overflow, or does anything fall off the slide? | Nothing |
| `presentlib build --svg DIR` | What does it look like? | Nothing |
| `--show-boxes` | Where did each element end up? | Nothing |
| `presentlib inspect --layout` | What exact numbers did layout produce? | Nothing |
| `presentlib verify` | What does a second renderer make of the `.pptx`? | LibreOffice |

Use them in that order. The first four run in milliseconds.

## Lint and strict mode

```bash
presentlib lint deck.html            # report warnings, exit 0
presentlib lint deck.html --strict   # report warnings, exit 1 if there are any
presentlib build deck.html --strict  # same check, and write nothing on failure
```

On the broken example:

```text
warning [slide 1 (20:5)]: <p> text overflows box vertically (needs 38.8pt, has 16.0pt)
warning [slide 2 (26:5)]: <box> extends outside slide bounds (44.0, 77.0, 1200.0x80.0 vs 960x540)
warning [slide 2 (26:52)]: <p> extends outside slide bounds (56.0, 89.0, 1176.0x20.0 vs 960x540)
warning [slide 4 (42:3)]: <slide> references unknown layout 'Title Slide'
```

Each warning names the slide and the `line:column` in the source. The numbers say how far off you are: the first one needs 38.8 pt and has 16.0 pt.

On the fixed example:

```text
ok: no layout warnings (3 slides)
```

Without `--strict`, warnings never change the exit code. Parse and script errors always do. With `--strict`, `build` exits 1 and writes no `.pptx`, so a CI job cannot publish a deck that has warnings.

## Looking at the layout

Render SVG previews with dashed boxes around every element:

```bash
presentlib build deck.html -o deck.pptx --svg preview/ --show-boxes
```

The boxes show where the layout engine placed things, which is usually enough to see why two cards differ in height or why a footer is not at the bottom.

When you need numbers, dump the resolved layout tree as JSON:

```bash
presentlib inspect deck.html --layout > layout.json   # positions and sizes after layout
presentlib inspect deck.html > ir.json                # the parsed deck, before layout
```

The output is long, so write it to a file and search it. Laid-out nodes carry `x`, `y` and `width` in points, so a script can assert that an element sits where you expect.

## Rendering with LibreOffice

The SVG preview is presentlib's own rendering. PowerPoint draws from the `.pptx`, so `verify` checks that file with a different renderer:

```bash
presentlib verify deck.html -o verify/
# writes verify/deck.pptx and verify/deck.pdf
```

It needs LibreOffice. Differences between the SVG and the PDF are worth a look. For example, chart axis steps and legend wrapping in the SVG preview are approximations of what PowerPoint and LibreOffice draw.

## Controlling text fit

Lint reports a text element whose own box is too small. Two attributes change how text behaves in a box:

| Attribute | Effect |
|---|---|
| `autofit` (bare or `true`) | Shrinks the font so the text fits the box |
| `wrap="false"` | Turns off line wrapping |

Adding `autofit` to the overflowing paragraph from the broken example makes lint report nothing. That is the intended trade: the text gets smaller instead of overflowing. Check the result on screen, because a long paragraph in a small box becomes hard to read.

## A broken deck and its fix

The broken deck packs six problems into four slides. The fixed deck is the same content, corrected.

**1. A text element that is too short.**

```html
<!-- broken -->
<p class="card" height="40pt">A long paragraph…</p>

<!-- fixed: no fixed height, so the element grows to fit -->
<p class="card">A long paragraph…</p>
```

Remove the fixed height, or use `autofit` when the box size is a design requirement.

**2. A child larger than the slide.**

```html
<!-- broken: the slide is 960 pt wide -->
<box class="card" width="1200pt" height="80pt">…</box>

<!-- fixed -->
<box class="card" width="800pt" height="80pt">…</box>
```

Lint reports both the box and its text.

**3. A CSS selector that never matches.**

```css
/* broken: "col" is the markup name */
col { background: surface; padding: 12pt; }

/* fixed: CSS uses the internal name */
column { gap: 8pt; }
```

CSS selectors match the internal element name. `col` is `column`, `img` is `image` and `hr` is `divider`.

**4. `calc()`.**

```css
/* broken: the declaration is dropped */
.wide { width: calc(100% - 40pt); }

/* fixed */
.wide { width: 800pt; }
```

There is no `calc()`, `em`, `rem`, `vh` or `vw`. Use an absolute length, or let `flex="1"` share the space.

**5. `align` used for text.**

```html
<h1 align="center">Centred?</h1>          <!-- broken: positions children, text is unchanged -->
<p text-align="center">Centred text</p>   <!-- fixed -->
```

`align` is `align-items`: it places children across the container. In the fixed deck the card's text is centred only after the change to `text-align`.

**6. An unknown layout.**

```html
<slide layout="Title Slide">    <!-- warns: unknown layout -->
```

A layout name must match a layout the deck or template defines. This is one of the few mistakes lint does report.

The fixed deck also moves `theme` and `size` to the `<deck>` element, drops the `<style>` block from inside the slide, removes `quick-style="fancy"`, and replaces `**bold**` with `<b>bold</b>`. None of those triggered a warning in the broken deck.

## Silent failures

Lint covers geometry. It does not check that your markup or CSS was understood. These all build with no warning:

| You write | What happens | Do this instead |
|---|---|---|
| `<style>` or `<script>` inside a `<slide>` | `<style>` ignored, `<script>` produces no output | Put both at deck level |
| `size` or `theme` on `<slide>` | Ignored | Put them on `<deck>` |
| `align="center"` to centre text | Centres children across the container | `text-align="center"` |
| CSS selector `col`, `img`, `hr` | Never matches | `column`, `image`, `divider` |
| `**bold**` or `{color:text}` | Printed literally | `<b>` and `color` |
| `quick-style="fancy"` | Ignored | A listed value |
| `<legend>`, `<donut>` outside a chart | Generic container | Use inside `<chart>` only |
| An unsupported tag such as `<header>` or `<h4>` inside a slide | Treated as a generic container | A supported element |
| `calc()`, `@media`, `@import`, `@keyframes`, `em`, `rem`, `vh`, `vw` | Dropped | Fixed units, attributes, `flex` |
| Attribute selectors, `+` and `~` combinators, pseudo-elements, `:hover`, `:not()` | Not applied | Classes |
| `outline`, `filter`, `white-space` | Not applied | `border`, `wrap="false"` |
| A supported property with an invalid value | Skipped, the previous value stays | Check the value in the CSS reference |

A passing lint is necessary, not sufficient. Look at a render.

### A gap in lint

Lint only flags a text element whose own box is too small. In testing, a long `<p>` inside a fixed-height `<box>` produced no warning, while the same `<p>` carrying its own `height` did. Put the fixed height on the text element when you want lint to check it, and look at the render for any container with a fixed size.

## A CI check

```bash
#!/usr/bin/env bash
set -euo pipefail

presentlib lint deck.html --strict               # fail on layout warnings
presentlib build deck.html -o deck.pptx --strict
```

`build --strict` runs the same check and writes nothing on failure, so the lint step mostly gives a faster, clearer message. Add `verify` when the runner has LibreOffice and you want a PDF to review:

```bash
presentlib verify deck.html -o artifacts/
```

Exit codes are `0` on success and `1` on any error, or when `--strict` finds a warning. Errors print as `error: <message>`.

## Edge cases

- **Lint cannot see everything.** It covers text overflow, elements outside the slide, SmartArt text that does not fit, and unknown layout names. Everything in the [silent failures](#silent-failures) table passes.
- **`--strict` writes nothing.** On a warning, `build --strict` exits 1 and produces no `.pptx`.
- **`autofit` hides overflow from lint.** That is by design, but it also means a too-small box stays quiet. Review autofit text on screen.
- **`wrap="false"`** gives no warning when the line runs past the slide edge. Check it in the render.
- **Large `inspect` output.** Redirect to a file. Piping into `head` can make the CLI print a harmless broken-pipe error.
- **A broken fixture.** Keep a deliberately broken deck, like the one in this chapter, as a test input and assert that lint still reports it. That confirms your CI check works.

## See also

- [API reference: CLI](../api-reference.md): every flag and the exit codes
- [HTML reference: common mistakes](../html-reference.md#common-mistakes)
- [CSS reference: not supported](../css-reference.md#not-supported)
- Previous: [7. Integration](07-integration.md)
- Next: [9. Cookbook](09-cookbook.md)
