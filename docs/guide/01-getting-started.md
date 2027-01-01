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

Install the CLI first. The [download page](https://siddharthgolecha.github.io/presentlib/download/) picks the file for your system and shows how to install it. Each [release](https://github.com/Siddharthgolecha/presentlib/releases) has these installers and a `SHA256SUMS` file:

| Platform | File |
|---|---|
| Windows x64 | `presentlib-x86_64-pc-windows-gnu-setup.exe`, which installs for the current user and adds presentlib to the user `PATH`. A ZIP of the binary is also available. |
| macOS, Apple Silicon or Intel | `presentlib-aarch64-apple-darwin.pkg` or `presentlib-x86_64-apple-darwin.pkg`, which install `/usr/local/bin/presentlib`. Or use Homebrew: `brew install siddharthgolecha/presentlib/presentlib` |
| Linux x86-64 or ARM64 | `presentlib-x86_64-linux-gnu.deb` or `.rpm`, and `presentlib-aarch64-linux-gnu.deb` or `.rpm`. They need glibc 2.39 or newer. |

The Windows and macOS installers are not signed yet, so the system may warn before opening them. Check the install with `presentlib --version`.

To build from source instead, run this from the repository root with a current Rust toolchain, and add the binary to your shell's search path:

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
wrote my-deck/deck.pptx (1 slides in 72.4ms)

$ presentlib dev my-deck/deck.html
compiled my-deck/deck.html (1 slides in 34.5ms, 0 warnings)
presentlib Studio running at http://127.0.0.1:3030
watching my-deck for changes...
```

Timings vary by machine. What each command does:

- **`init [DIR]`** writes `theme.css` and `deck.html`. It does not overwrite existing files: a second `init` into the same folder prints only the `Next steps` block.
- **`dev`** starts the Studio, a live SVG preview at `http://127.0.0.1:3030` (change it with `-p`). It watches the deck's folder recursively for changes to `.html`, `.htm`, `.css`, `.pcss`, `.js`, `.json` and `.csv` files, images and diagram sources, so editing a data file also refreshes the preview. A rebuild error is printed and shown in the Studio. Stop it with Ctrl+C before running other commands in the same terminal.
- **`lint`** writes nothing. It prints `ok: no layout warnings (N slides)` when clean, and prints each problem as `warning [slide 1 (15:5)]: <message>` on stderr otherwise. `--accessibility` also checks that informative visuals have alt text, and `--typography` flags short text that wraps and numbers split from their units. Their findings are warnings, so `--strict` fails on them.
- **`build`** writes `<input>.pptx` next to the input unless you pass `-o`, then prints `wrote <file> (N slides in X ms)`. Add `--svg DIR` to write `slide-1.svg`, `slide-2.svg` and so on. `--png DIR` and `--pdf FILE` are also available. Add `--show-boxes` to draw dashed layout boxes in the SVG files when a box is not where you expect it.
- **`inspect`** prints the parsed deck as JSON. With `--layout` it prints the laid-out tree with the exact position of every box.
- **`--strict`** turns warnings into failures: the command exits with `1` and `build` writes nothing. Parse and script errors always fail, with or without `--strict`.
- **Advisories** are a third diagnostic level, printed as `advisory [...]: <message>`. They report input that was accepted but skipped or lowered, such as an unrecognised tag, an unknown theme, an unsupported CSS declaration or a CSS property written as an attribute. Advisories never fail a command, even with `--strict`.

[Chapter 9](09-quality-and-pitfalls.md#the-checking-tools) covers the checking tools in depth.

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

[`deck.html`](../../examples/guide/01-getting-started/deck.html) tells presentlib's own release story in two slides: a title slide with one column per release, and six stat cards. It shows deck settings, a stylesheet with variables and theme tokens, and flex and grid layout. The figures come from presentlib's `CHANGELOG.md` and git tags ([`SOURCES.md`](../../examples/guide/01-getting-started/SOURCES.md)). The whole file:

```html
<!doctype html>
<deck title="presentlib releases" author="presentlib docs" theme="default" size="16:9">
  <script src="releases.js"></script>
  <style>
    :root { --gap: 16pt; }

    slide { padding: 36pt 48pt; gap: var(--gap); }

    .lead   { font-size: 18pt; color: muted; }
    .source { font-size: 10pt; color: muted; }

    .release { gap: 4pt; }
    .bar     { background: primary; border-radius: 3pt; }
    .count   { font-size: 14pt; font-weight: bold; }
    .version { font-size: 12pt; font-weight: bold; }
    .date    { font-size: 11pt; color: muted; }

    .card {
      background: surface;
      border: 1pt solid border;
      border-radius: 8pt;
      padding: 14pt;
      gap: 4pt;
    }
    .value   { font-size: 34pt; font-weight: bold; }
    .change  { font-size: 12pt; font-weight: bold; }
    .context { font-size: 12pt; color: muted; }
  </style>

  <slide name="Title" justify="center">
    <h1 text-style="display">{{ headline }}</h1>
    <p class="lead">{{ lead }}</p>
    <row align="end" gap="8pt">
      <col class="release" p-for="r in releases" flex="1">
        <p class="count">{{ r.total }}</p>
        <box class="bar" height="{{ r.bar }}pt"></box>
        <p class="version">{{ r.tag }}</p>
        <p class="date">{{ r.day }}</p>
      </col>
    </row>
    <p class="source">{{ source }}</p>
  </slide>

  <slide name="What changed">
    <h1>{{ title }}</h1>
    <grid columns="3" gap="var(--gap)" flex="1">
      <box class="card" p-for="c in cards" justify="space-between">
        <col gap="4pt">
          <h3>{{ c.label }}</h3>
          <p class="value">{{ c.value }}</p>
          <p class="change">{{ c.change }}</p>
          <p class="context">{{ c.context }}</p>
        </col>
        <p class="source">{{ c.source }}</p>
      </box>
    </grid>
  </slide>
</deck>
```

The `{{ ... }}` expressions and the `p-for` loops take their values from [`releases.js`](../../examples/guide/01-getting-started/releases.js), which reads [`data/releases.json`](../../examples/guide/01-getting-started/data/releases.json) and computes every number on the slides. This excerpt defines the slide title and the first card:

```js
const title = `${biggest.tag} was the biggest release so far`;
const cards = [
  { label: "Releases shipped", value: String(releases.length),
    change: `plus ${DATA.candidates.length} release candidates`,
    context: `${first.tag} on ${first.day} to ${last.tag} on ${last.day}`, source: "Source: git tags" },
```

Chapter 5 covers scripts and templates. What each part of the deck does, and why it matters:

1. **`<deck>` carries document-level settings.** `title` and `author` become document properties. `theme` and `size` are read only from `<deck>`; on a `<slide>` they have no effect.
2. **`<style>` sits at deck level.** `<style>` blocks and `<link rel="stylesheet">` are collected in document order. A `<style>` inside a `<slide>` is ignored and reports an advisory.
3. **`:root` variables name your design values.** `var(--gap)` works in stylesheets, inline styles and attribute values (here, `gap="var(--gap)"`). `:root` holds deck-wide values; a rule on another selector can override a variable for the elements it matches and their descendants.
4. **`slide { padding; gap }` styles every slide at once.** `gap` spaces the slide's children.
5. **Theme tokens such as `primary`, `surface`, `border` and `muted` are colour names.** They resolve against the deck theme, so the same CSS follows a theme change.
6. **`justify="center"` on the first slide** centres its content vertically. In a column container the main axis is vertical.
7. **`<row align="end">` lines the release columns up at the bottom**, so bars of different heights share one baseline. Each `<col flex="1">` takes an equal share of the row's width, and each bar's `height` is computed from that release's entry count. Chapter 2 covers alignment.
8. **`<grid columns="3" flex="1">`** makes three equal columns and takes all the height the slide has left. Six cards fill two rows, and the cards in a row stretch to equal height with no extra code.
9. **`justify="space-between"` on a card** keeps the source line at the bottom of the card, however long the text above it is.
10. **`text-style="display"`** selects the theme's 44 pt bold style. Headings, `subtitle` and `caption` pick the style that matches their tag name automatically.

Run it and keep the previews:

```bash
presentlib lint examples/guide/01-getting-started/deck.html --strict
presentlib build examples/guide/01-getting-started/deck.html --strict -o releases.pptx --svg releases-preview
```

```text
ok: no layout warnings (2 slides)
wrote releases.pptx (2 slides in 53.1ms)
wrote releases-preview/slide-1.svg
wrote releases-preview/slide-2.svg
```

![Title slide reading "8 releases in 9 days" above eight blue columns, one per release from v0.1.0 to v0.8.0, sized by changelog entries](../images/guide/01-getting-started/first-deck-title.png)
*The title slide. The display heading and the lead sit above a row of release columns aligned to one baseline. v0.8.0, with 46 entries, is the tallest.*

![Six grey stat cards in a three-column grid under the title "v0.8.0 was the biggest release so far"](../images/guide/01-getting-started/first-deck-cards.png)
*The second slide. Each card has a label, a value, a change, context and a source, and the cards stretch to equal height in each grid row.*

Open `releases.pptx` in PowerPoint and edit a card's text. Each card is a native shape with native text, not a picture: the slide XML of the second slide contains 37 `<p:sp>` shapes, text runs such as `<a:t>Releases shipped</a:t>`, and no `<p:pic>` element. Open the SVG files in a browser for a quick look at the layout.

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
<deck title="presentlib releases" author="presentlib docs" theme="dark" size="4:3">
```

[`deck-dark.html`](../../examples/guide/01-getting-started/deck-dark.html) is that variant: the `<deck>` line is the only difference. It passes strict lint and build. On the 720 pt slide the release columns and the cards narrow, and five of the six cards wrap their context onto a second line. Hard-coded colours such as `#0F62FE` do not change with the theme, so use tokens for anything that should follow it.

## Before and after

**Alternative 1: absolute positions.** [`absolute-positions.html`](../../examples/guide/01-getting-started/absolute-positions.html) builds the second slide of the example with `x`, `y`, `width` and `height` on every object. It loads the same `releases.js`, looks the same as the flow version and passes strict lint. The first card:

```html
    <box class="card" x="48" y="87" width="277" height="200"></box>
    <h3 x="62" y="101" width="249" height="21">{{ cards[0].label }}</h3>
    <p class="value" x="62" y="126" width="249" height="47">{{ cards[0].value }}</p>
    <p class="change" x="62" y="177" width="249" height="17">{{ cards[0].change }}</p>
    <p class="context" x="62" y="198" width="249" height="34">{{ cards[0].context }}</p>
    <p class="source" x="62" y="259" width="249" height="14">{{ cards[0].source }}</p>
```

Now make one edit that both decks see: in `releases.js`, replace the first card's `context` with a longer sentence, `"Each release is an annotated git tag named after its CHANGELOG.md heading, and each tag is dated the same day as its heading"`.

| Deck | Result of `lint --strict` | What you must do |
|---|---|---|
| `deck.html` (flow) | `ok: no layout warnings (2 slides)` | Nothing. The paragraph wraps, and the first grid row grows to fit it. |
| `absolute-positions.html` | `warning [slide 1 (21:5)]: <p> text overflows box vertically (needs 49.6pt, has 34.0pt)`, exit code 1 | Recalculate `height` for that paragraph, then move the source line and resize the card. |

The absolute version is not wrong: sometimes you want exact coordinates (chapter 2 covers `position: absolute` and `z-index`). It makes every content change a layout task, and the lint warning is what finds the problem.

**Alternative 2: theme and size.** `deck.html` and `deck-dark.html` differ only in the `<deck>` line, and both pass strict lint. The same markup, stylesheet and script yield a light 16:9 deck and a dark 4:3 deck.

![The six stat cards on a dark 4:3 slide, with narrower cards and wrapped context lines](../images/guide/01-getting-started/deck-dark.png)
*The second slide of `deck-dark.html`. The tokens resolve to the dark theme's colours, and the three-column grid reflows into the 720 pt wide slide with the same wording.*

## Edge cases and important considerations

[`edge-cases.html`](../../examples/guide/01-getting-started/edge-cases.html) contains every mistake below on purpose. It is the one example in this chapter whose point is that it still passes `lint --strict` and `build --strict`: advisories allow the build to finish, and the preview shows how the fallback was rendered.

- **Unknown `theme` or invalid `size` print advisories and use defaults.** `theme="midnight" size="widescreen"` prints `Unknown theme='midnight' on <deck> (using the default theme)` and `Unknown size='widescreen' on <deck> (using 16:9)`, and renders with the `default` theme at 960 × 540 pt. Valid forms are the three themes and `16:9`, `4:3` or `WxH`.
- **A size that parses is used as written.** `size="16x9"` is a valid `WxH`, so the slide is 16 x 9 pt, not 16:9. Lint then warns that the `<h1>` extends outside slide bounds (`... vs 16x9`). Use a colon for an aspect ratio and `x` only for points.
- **Unknown attribute names are reported.** A typo such as `widht` prints an advisory. Author-defined `data-*` attributes are available for CSS selectors.
- **`theme` and `size` belong on `<deck>`.** A slide-level setting prints an advisory, such as `'theme' on <slide> is ignored. Set it on <deck>.` The slide in `edge-cases.html` sets `theme="dark" size="4:3"`, and the output stays light and 960 x 540.
- **`<style>` inside a `<slide>` prints an advisory.** The `h1 { color: red; }` rule inside the slide leaves the heading in the text colour (`#161616`). The same rule at deck level makes it `#fa4d56`, the `red` theme token.
- **Misspelt or unsupported tags become generic containers.** `<headr>` builds, and its text renders as ordinary body text. Lint and build print `advisory [...]: HTML element <headr> is not recognized and was lowered as a generic box`, which does not fail `--strict`. `presentlib inspect` shows it as `"tag": "headr"` with kind `box`. `<h4>` is a supported heading and uses the theme's `h4` text style. Check the [element index](../html-reference.md#element-index) for the supported names.
- **`align` is not text alignment.** On a container, `align="center"` centres children across the cross axis. It does not centre the text in a `<p>`. Use `text-align="center"`.
- **Selectors accept markup aliases.** `col` and `column` match the same column elements. The same applies to `img` and `image`, and to `hr` and `divider`.
- **Warnings are not errors by default.** Without `--strict`, `lint` and `build` exit `0` and still write the file even when they print warnings. In scripts and CI, always pass `--strict`.
- **Errors always fail.** A missing input prints `error: I/O error reading 'nonexist.html': No such file or directory (os error 2)`, and a stray `<`, as in `<slide>< </slide>`, prints `error: HTML parse error at <line>:<column>: expected tag name after '<'`. Both exit with `1`.
- **`verify` renders through LibreOffice.** `presentlib verify deck.html` writes `deck.pptx` and a PDF made by `soffice` to `./verify/deck/` (change it with `-o DIR`), and fails if `soffice` is not on `PATH`. It prints `wrote verify/deck/deck.pptx` and `rendered ground-truth PDF in verify/deck`. Fontconfig warnings on stderr are harmless. Use it as a second opinion on how another renderer draws the file. `verify --native` needs no LibreOffice: it checks the generated package, decompiles and rebuilds it, and prints which slide XML features were emitted, rebuilt and lost.

Chapter 9 lists skipped inputs and their advisories, with a broken deck and its fixed version.

## See also

- [HTML reference: document structure](../html-reference.md#document-structure) and [`<deck>`](../html-reference.md#deck)
- [HTML reference: common mistakes](../html-reference.md#common-mistakes)
- [CSS reference: colours and theme tokens](../css-reference.md#colours-and-theme-tokens)
- [CSS reference: units](../css-reference.md#units)
- [API reference: command line](../api-reference.md#command-line)
- Next: [2. Layout and styling](02-layout-and-styling.md)
