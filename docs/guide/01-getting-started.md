# 1. Getting started

presentlib is a compiler from HTML and CSS to native, editable PowerPoint. This chapter explains the compile model, walks through the four commands you use every day (`init`, `dev`, `lint`, `build`), builds a first deck, and covers the deck-level settings you choose before writing any slide: title, theme and slide size.

- [The compile model](#the-compile-model)
- [The workflow](#the-workflow)
- [Minimal deck](#minimal-deck)
- [A complete first deck](#a-complete-first-deck)
- [Theme and slide size](#theme-and-slide-size)
- [Before and after](#before-and-after)
- [Edge cases and important considerations](#edge-cases-and-important-considerations)
- [See also](#see-also)

## The compile model

**The problem.** A coordinate-based tool asks you to place every text box and shape by hand. Adding one line of text means moving everything below it. A WYSIWYG editor does the same work with a mouse. Neither is easy to review, diff or regenerate.

**The approach.** You write a slide-oriented dialect of HTML and CSS. The compiler produces two outputs from the same layout:

- An editable `.pptx` file with native text, shapes, tables, charts and SmartArt.
- SVG previews, one per slide. PowerPoint can render fonts, charts and other native objects slightly differently from the preview.

Layout is computed at build time with Flexbox and Grid rules and real glyph metrics. The compiler writes every box into the `.pptx` at a fixed position in points, so nothing reflows when someone opens the file. This is why `lint` matters: when text would overflow a box, the compiler knows before PowerPoint does.

```mermaid
flowchart LR
  A[deck.html and CSS] --> B[Parse]
  B --> C[Style and layout]
  C --> D[deck.pptx]
  C --> E[slide-N.svg]
```

| Approach | You specify | Consequence |
|---|---|---|
| Coordinate API or manual editing | `x`, `y`, `width`, `height` of every object | Adding a line of text means moving everything below it. |
| presentlib | Containers, `gap`, `flex`, `padding` | Content flows. The compiler recomputes positions on every build. |

## The workflow

Build the CLI once from the repository root and add it to your shell's search path. Use a current Rust toolchain with Cargo.

```bash
cargo build --locked -p presentlib-cli
export PATH="$PWD/target/debug:$PATH"
```

Then scaffold, preview, check and build:

```mermaid
flowchart TD
  Init[presentlib init my-deck] --> Scaffold[Scaffold deck.html and theme.css]
  Scaffold --> Dev[presentlib dev: Live Studio preview at port 3030]
  Dev --> Edit[Edit HTML, CSS, or data files]
  Edit --> Dev
  Edit --> Lint[presentlib lint --strict: Validate bounds and layout]
  Lint -->|Warnings found| Edit
  Lint -->|Clean| Build[presentlib build --strict: Compile native deck]
  Build --> Output[deck.pptx and optional SVG or PNG previews]
```

```bash
presentlib init my-deck                        # scaffold deck.html and theme.css
presentlib dev my-deck/deck.html               # live preview, rebuilds on save
presentlib lint my-deck/deck.html --strict     # fail on any layout warning
presentlib build my-deck/deck.html --strict    # write my-deck/deck.pptx
```

These are the messages the commands print (captured by running them in an empty directory):

```text
$ presentlib init my-deck
created my-deck/theme.css
created my-deck/deck.html

Next steps:
  presentlib dev my-deck/deck.html
  presentlib build my-deck/deck.html --strict

$ presentlib lint my-deck/deck.html --strict
ok: no layout warnings (1 slides)

$ presentlib build my-deck/deck.html --strict
wrote my-deck/deck.pptx (1 slides in 190.9ms)

$ presentlib dev my-deck/deck.html
compiled my-deck/deck.html (1 slides in 80.6ms, 0 warnings)
presentlib Studio running at http://127.0.0.1:3030
watching my-deck for changes...
```

Timings vary by machine. What each command does:

- **`init [DIR]`** writes `theme.css` and `deck.html`. It does not overwrite existing files: a second `init` into the same folder prints only the `Next steps` block.
- **`dev`** starts the Studio, a live SVG preview at `http://127.0.0.1:3030` (change it with `-p`). It watches the deck's folder recursively for `.html`, `.htm`, `.css`, `.pcss`, `.js`, `.json` and `.csv` changes, so editing a data file also refreshes the preview. A rebuild error is printed and shown in the Studio. Stop it with Ctrl+C before running other commands in the same terminal.
- **`lint`** writes nothing. It prints `ok: no layout warnings (N slides)` when clean, and prints each problem as `warning [slide 1 (15:5)]: <message>` on stderr otherwise.
- **`build`** writes `<input>.pptx` next to the input unless you pass `-o`, then prints `wrote <file> (N slides in X ms)`. Add `--svg DIR` to write `slide-1.svg`, `slide-2.svg` and so on. `--png DIR` and `--pdf FILE` are also available. Add `--show-boxes` to draw dashed layout boxes in the SVG files when a box is not where you expect it.
- **`--strict`** turns warnings into failures: the command exits with `1` and `build` writes nothing. Parse and script errors always fail, with or without `--strict`.

The scaffold from `init` is a one-slide deck that uses a `<script>` block and `p-for` (chapter 5). You can delete those parts and start with the minimal deck below.

## Minimal deck

[`minimal.html`](../../examples/guide/01-getting-started/minimal.html) is the smallest useful deck: a title and one slide, with no stylesheet.

```html
<!doctype html>
<deck title="Minimal">
  <slide name="Hello">
    <h1>Hello, presentlib</h1>
    <p>One slide, no stylesheet.</p>
  </slide>
</deck>
```

It passes `presentlib lint minimal.html --strict` and builds with `presentlib build minimal.html --strict -o minimal.pptx`. The `<deck>` element is optional, but it is the only place to set the title, theme and size, so start with it. A slide is a vertical (column) flex container the size of the page, so the two children stack from the top.

## A complete first deck

[`deck.html`](../../examples/guide/01-getting-started/deck.html) is a two-slide deck with a title slide and a three-card summary. It shows deck settings, a stylesheet with variables and theme tokens, and flex and grid layout. Its structure:

```html
<!doctype html>
<deck title="Team Update" author="Docs Team" theme="default" size="16:9">
  <style>
    :root { --gap: 16pt; }

    slide { padding: 36pt 48pt; gap: var(--gap); }

    .eyebrow { color: primary; font-size: 12pt; font-weight: bold; letter-spacing: 1pt; text-transform: uppercase; }
    .lead    { font-size: 18pt; color: muted; }

    .card {
      background: surface;
      border: 1pt solid border;
      border-radius: 8pt;
      padding: 16pt;
      gap: 6pt;
    }
  </style>

  <slide name="Title" justify="center">
    <p class="eyebrow">Quarterly update</p>
    <h1 text-style="display">Shipping faster, with fewer surprises</h1>
    <p class="lead">One HTML file in, one editable PowerPoint file out.</p>
  </slide>

  <slide name="What changed">
    <h1>What changed this quarter</h1>
    <grid columns="3" gap="var(--gap)" flex="1">
      <box class="card">
        <p class="eyebrow">Speed</p>
        <h2>Release cycle</h2>
        <p>Cut from <b>14 days</b> to <b>4 days</b>.</p>
      </box>
      <!-- two more cards: Quality and Reach -->
    </grid>
  </slide>
</deck>
```

What each part does, and why it matters:

1. **`<deck>` carries document-level settings.** `title` and `author` become document properties. `theme` and `size` are read only from `<deck>`; on a `<slide>` they have no effect.
2. **`<style>` sits at deck level.** `<style>` blocks and `<link rel="stylesheet">` are collected in document order. A `<style>` inside a `<slide>` is ignored.
3. **`:root` variables name your design values.** `var(--gap)` works in stylesheets, inline styles and attribute values (here, `gap="var(--gap)"`). Only `:root` variables are read.
4. **`slide { padding; gap }` styles every slide at once.** `gap` spaces the slide's children.
5. **Theme tokens such as `primary`, `surface`, `border` and `muted` are colour names.** They resolve against the deck theme, so the same CSS follows a theme change.
6. **`justify="center"` on the first slide** centres the title block vertically. In a column container the main axis is vertical.
7. **`<grid columns="3" flex="1">`** makes three equal columns and takes all the height the slide has left. The cards stretch to equal height with no extra code.
8. **`text-style="display"`** selects the theme's 44 pt bold style. Headings, `subtitle` and `caption` pick the style that matches their tag name automatically.

Run it and keep the previews:

```bash
presentlib lint examples/guide/01-getting-started/deck.html --strict
presentlib build examples/guide/01-getting-started/deck.html --strict -o team-update.pptx --svg team-update-preview
```

```text
ok: no layout warnings (2 slides)
wrote team-update.pptx (2 slides in 153.4ms)
wrote team-update-preview/slide-1.svg
wrote team-update-preview/slide-2.svg
```

![Title slide preview](../images/guide/01-getting-started/first-deck-title.png)
*Slide preview rendered by presentlib, showing the title slide with centered layout, display typography, and theme tokens.*

![Summary cards slide preview](../images/guide/01-getting-started/first-deck-cards.png)
*Slide preview rendered by presentlib, showing the three summary cards laid out in an equal-width three-column grid.*

Open `team-update.pptx` in PowerPoint and edit a card's text. Each card is a native shape with native text, not a picture: the slide XML of the second slide contains 13 `<p:sp>` shapes, text runs such as `<a:t>Release cycle</a:t>`, and no `<p:pic>` element. Open the SVG files in a browser for a quick look at the layout. This chapter's output was checked through the SVG and PNG previews and a LibreOffice render. It was not opened in PowerPoint.

## Theme and slide size

Both are set on `<deck>` and apply to every slide.

| `theme` | Fonts | Background | Use it for |
|---|---|---|---|
| `default` | Helvetica Neue | `#FFFFFF` | General decks |
| `plex` | IBM Plex Sans | `#FFFFFF` | Same colours, different typeface |
| `dark` | Helvetica Neue | `#161616` | Dark decks. Token colours shift so contrast holds. |

| `size` | Slide area |
|---|---|
| `16:9` (default) | 960 x 540 pt |
| `4:3` | 720 x 540 pt |
| `WxH` | Custom, in points. For example `1280x720`. |

Unit reminders: a bare number is points, and `px` is 0.75 pt. With a corporate template, the template's own slide size is used unless `size` is set (chapter 7).

Because the example's colours are tokens and its layout is flex-based, you can switch theme and size by changing one line and rebuilding:

```html
<deck title="Team Update" author="Docs Team" theme="dark" size="4:3">
```

[`deck-dark.html`](../../examples/guide/01-getting-started/deck-dark.html) is exactly that variant. It passes strict lint and build, the cards reflow into the narrower slide, and the text in all three cards wraps onto a second line. Hard-coded colours such as `#0F62FE` do not change with the theme, so use tokens for anything that should follow it.

## Before and after

**Alternative 1: absolute positions.** [`absolute-positions.html`](../../examples/guide/01-getting-started/absolute-positions.html) builds the second slide of the example with `x`, `y`, `width` and `height` on every object. It looks the same as the flow version and passes strict lint:

```html
<box class="card" x="48" y="92" width="272" height="412"></box>
<p class="eyebrow" x="64" y="108" width="240" height="18">Speed</p>
<h2 x="64" y="130" width="240" height="28">Release cycle</h2>
<p x="64" y="164" width="240" height="40">Cut from <b>14 days</b> to <b>4 days</b>.</p>
```

Now make the same edit in both files: replace the card text with a longer sentence ("Cut from 14 days to 4 days after we automated the packaging, signing and rollout checks for every service team.").

| Deck | Result of `lint --strict` | What you must do |
|---|---|---|
| `deck.html` (flow) | `ok: no layout warnings (2 slides)` | Nothing. The paragraph wraps, and the card is a stretching grid cell. |
| `absolute-positions.html` | `warning [slide 1 (15:5)]: <p> text overflows box vertically (needs 76.6pt, has 40.0pt)`, exit code 1 | Recalculate `height` for that paragraph, and move anything below it. |

The absolute version is not wrong: sometimes you want exact coordinates (chapter 2 covers `position: absolute` and `z-index`). It makes every content change a layout task, and the lint warning is what finds the problem.

**Alternative 2: theme and size.** `deck.html` and `deck-dark.html` differ only in the `<deck>` line, and both pass strict lint. The same markup yields a light 16:9 deck and a dark 4:3 deck.

![Dark theme 4:3 variant preview](../images/guide/01-getting-started/deck-dark.png)
*Slide preview rendered by presentlib, showing the same markup automatically adapted to the dark theme and 4:3 slide aspect ratio.*

## Edge cases and important considerations

[`edge-cases.html`](../../examples/guide/01-getting-started/edge-cases.html) contains every mistake below on purpose. It is the one example in this chapter whose point is that it still passes `lint --strict` and `build --strict`: these mistakes are silent, so review the preview after changing deck settings or adding unusual tags.

- **Unknown `theme` or invalid `size` fall back silently.** `theme="midnight" size="widescreen"` built with no warning. The SVG output was byte-identical to a deck with `theme="default" size="16:9"`, and the slide stayed 960 x 540 pt. Valid forms are the three themes and `16:9`, `4:3` or `WxH`.
- **A size that parses is used as written.** `size="16x9"` is a valid `WxH`, so the slide is 16 x 9 pt, not 16:9. Lint then warns `<h1> extends outside slide bounds (0.0, 0.0, 16.0x135.0 vs 16x9)`. Use a colon for an aspect ratio and `x` only for points.
- **`theme` and `size` on a `<slide>` are ignored.** The slide in `edge-cases.html` sets `theme="dark" size="4:3"`, and the output stays light and 960 x 540.
- **`<style>` inside a `<slide>` is ignored.** A `h1 { color: red; font-size: 40pt; }` rule inside the slide left the heading at 28 pt in the text colour (`#161616`). Moving the same rule to deck level gave 40 pt and `#fa4d56`.
- **Misspelt or unsupported tags become generic containers.** `<h4>` and `<headr>` built with no warning, and their text rendered as ordinary body text. `presentlib inspect` shows them as `"tag": "h4"` and `"tag": "headr"` with kind `box`, which is a quick way to find a typo. Check the [element index](../html-reference.md#element-index) for the supported names.
- **`align` is not text alignment.** On a container, `align="center"` centres children across the cross axis. It did not centre the text in a `<p>`. Use `text-align="center"`.
- **Selectors use internal names.** `col` is matched as `column` and `img` as `image`, so a rule written as `col { ... }` never matches.
- **Warnings are not errors by default.** Without `--strict`, `lint` and `build` exit `0` and still write the file even when they print warnings. In scripts and CI, always pass `--strict`.
- **Errors always fail.** A missing input prints `error: I/O error reading 'nonexist.html': No such file or directory (os error 2)`, and a stray `<` prints `error: HTML parse error at 1:19: expected tag name after '<'`. Both exit with `1`.
- **`verify` renders through LibreOffice.** `presentlib verify deck.html -o DIR` writes `deck.pptx` and a PDF made by `soffice`, and fails if `soffice` is not on `PATH`. Running it on `deck.html` printed `wrote DIR/deck.pptx` and `rendered ground-truth PDF in DIR`. Fontconfig warnings on stderr are harmless. Use it as a second opinion on how another renderer draws the file.

Chapter 9 collects the silent behaviours in one table, with a broken deck and its fixed version.

## See also

- [HTML reference: document structure](../html-reference.md#document-structure) and [`<deck>`](../html-reference.md#deck)
- [HTML reference: common mistakes](../html-reference.md#common-mistakes)
- [CSS reference: colours and theme tokens](../css-reference.md#colours-and-theme-tokens)
- [CSS reference: units](../css-reference.md#units)
- [API reference: command line](../api-reference.md#command-line)
- Next: [2. Layout and styling](02-layout-and-styling.md)
