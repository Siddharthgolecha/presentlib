# 1. Getting started

This chapter explains what presentlib does, walks through the command-line workflow, and builds a first deck. It also covers the deck-level settings you choose before writing any slide: theme and slide size.

- [The model](#the-model)
- [The workflow](#the-workflow)
- [A first deck](#a-first-deck)
- [Theme and slide size](#theme-and-slide-size)
- [Edge cases](#edge-cases)
- [See also](#see-also)

## The model

presentlib is a compiler. You write a slide-oriented dialect of HTML and CSS. It produces two outputs:

- A **`.pptx` file** whose contents are native PowerPoint objects. Text is text, shapes are shapes, and charts, tables and SmartArt stay editable.
- **SVG previews**, one per slide, drawn from the same layout result, so the preview matches the file.

Layout is computed at build time with real Flexbox and Grid rules and real glyph metrics. The compiler places every box at a fixed position in points, and PowerPoint then displays those positions. Nothing reflows when someone opens the file. This is why the lint step matters: if text would overflow a box, the compiler knows before PowerPoint does.

```mermaid
flowchart LR
  A[deck.html and CSS] --> B[Parse]
  B --> C[Style and layout]
  C --> D[deck.pptx]
  C --> E[slide-N.svg]
```

Compare this with writing a deck by hand in PowerPoint, or generating it with a library that takes coordinates:

| Approach | You specify | Consequence |
|---|---|---|
| Manual or coordinate API | `x`, `y`, `width`, `height` of every object | Adding a line of text means moving everything below it. |
| presentlib | Containers, `gap`, `flex`, `padding` | Content flows. The compiler recomputes positions on every build. |

## The workflow

Four commands cover day-to-day work. Build the binary once with `cargo build --release -p presentlib-cli`.

```bash
presentlib init my-deck                        # scaffold deck.html and theme.css
presentlib dev my-deck/deck.html               # live preview, rebuilds on save
presentlib lint my-deck/deck.html --strict     # fail on any layout warning
presentlib build my-deck/deck.html -o deck.pptx --strict
```

- `dev` serves a preview at `http://127.0.0.1:3030`. It watches the deck's folder for `.html`, `.css`, `.js`, `.json` and `.csv` changes, so editing a data file also refreshes the preview.
- `lint` writes nothing. It prints `ok: no layout warnings (N slides)` when clean.
- `build --strict` writes nothing if there is any warning. Use it in scripts so a layout problem cannot slip into a delivered file.
- `build --svg DIR` also writes `slide-1.svg`, `slide-2.svg` and so on. Add `--show-boxes` to draw dashed layout boxes, which helps when a box is not where you expect it.

Parse errors and script errors always fail, with or without `--strict`.

## A first deck

[`examples/guide/01-first-deck.html`](../../examples/guide/01-first-deck.html) is a complete two-slide deck. Its structure:

```html
<!doctype html>
<deck title="Team Update" author="Docs Team" theme="default" size="16:9">
  <style>
    :root { --accent: #0F62FE; }
    slide { padding: 36pt 48pt; gap: 16pt; }
    .eyebrow { color: var(--accent); font-size: 12pt; font-weight: bold; }
    .card { background: surface; border: 1pt solid border; border-radius: 8pt; padding: 16pt; gap: 6pt; }
  </style>

  <slide name="Title" justify="center">
    <p class="eyebrow">Quarterly update</p>
    <h1 text-style="display">Shipping faster, with fewer surprises</h1>
  </slide>

  <slide name="What changed">
    <h1>What changed this quarter</h1>
    <grid columns="3" gap="16pt" flex="1">
      <box class="card"> ... </box>
      <box class="card"> ... </box>
      <box class="card"> ... </box>
    </grid>
  </slide>
</deck>
```

What each part does, and why:

1. **`<deck>` carries document-level settings.** `title` and `author` become document properties. `theme` and `size` are read only from here. Putting them on a `<slide>` has no effect.
2. **`<style>` sits at deck level.** Style blocks and `<link rel="stylesheet">` are collected in document order. A `<style>` inside a `<slide>` is ignored.
3. **`:root` variables name your design values.** `var(--accent)` works in stylesheets, inline styles and attributes. Only `:root` variables are read.
4. **`slide { padding; gap }` styles every slide at once.** A slide is a vertical (column) flex container the size of the page, so `gap` spaces its children.
5. **Theme tokens like `surface`, `border` and `muted` are colour names.** They resolve against the deck theme, so the same CSS follows a theme change.
6. **`justify="center"` on the first slide** centres the title block vertically. In a column container the main axis is vertical.
7. **`<grid columns="3" flex="1">`** gives three equal columns and takes all the height the slide has left. The cards inside stretch to equal height with no extra code.
8. **`text-style="display"`** selects the theme's 44 pt bold style. Headings, `subtitle` and `caption` pick a style from their tag name automatically.

Run it:

```bash
presentlib dev examples/guide/01-first-deck.html
presentlib build examples/guide/01-first-deck.html -o team-update.pptx --strict
```

Open `team-update.pptx` and click a card. It is a native shape with native text, not a picture.

## Theme and slide size

Both are set on `<deck>` and apply to every slide.

| `theme` | Fonts | Background | Use it for |
|---|---|---|---|
| `default` | Helvetica Neue | white | General decks |
| `plex` | IBM Plex Sans | white | Same colours, different typeface |
| `dark` | Helvetica Neue | `#161616` | Dark decks. Token colours shift so contrast holds. |

| `size` | Slide area |
|---|---|
| `16:9` (default) | 960 x 540 pt |
| `4:3` | 720 x 540 pt |
| `WxH` | Custom, in points. For example `1280x720`. |

Because colours in the example are tokens and layout is flex-based, you can change the deck line and rebuild without editing anything else:

```html
<deck title="Team Update" theme="dark" size="4:3">
```

Running `presentlib lint --strict` on the example with `theme="dark" size="4:3"`, and again with `size="1280x720"`, reports no warnings. The cards reflow into the new width. Hard-coded colours such as `#0F62FE` do not change with the theme, so prefer tokens for anything that should follow it.

An unknown `theme` falls back to `default`, and an invalid `size` falls back to `16:9`. Neither prints a warning, so check the preview after changing them.

## Edge cases

- **Misplaced attributes are silent.** `size` or `theme` on a `<slide>`, a `<style>` inside a slide, and a misspelt tag all build without error. A misspelt or unsupported tag becomes a generic container.
- **`align` is not text alignment.** `align="center"` centres children across the container. For text use `text-align="center"`.
- **Selectors use internal names.** `col` is matched as `column`, and `img` as `image`. A rule written as `col { ... }` never matches.
- **Units.** A bare number is points. `px` is 0.75 pt. There is no `em`, `rem` or `calc()`.
- **Warnings are not errors by default.** `lint` without `--strict` exits `0` even when it prints warnings.

Chapter 8 collects these in one table with a broken deck and its fixed version.

## See also

- [HTML reference: document structure](../html-reference.md#document-structure)
- [CSS reference: colours and theme tokens](../css-reference.md#colours-and-theme-tokens)
- [API reference: command line](../api-reference.md#command-line)
- Next: [2. Layout and styling](02-layout-and-styling.md)
