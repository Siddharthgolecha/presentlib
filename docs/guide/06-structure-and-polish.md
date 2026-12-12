# 6. Structure and polish

This chapter covers what sits around the slide content: sections, headers and footers, speaker notes, links between slides, reusable layouts, transitions and animations, and corporate templates. These features are cheap to add and make a deck feel finished.

- [Sections](#sections)
- [Headers and footers](#headers-and-footers)
- [Speaker notes](#speaker-notes)
- [Links](#links)
- [Reusable layouts](#reusable-layouts)
- [Transitions](#transitions)
- [Animation](#animation)
- [Corporate templates](#corporate-templates)
- [Edge cases](#edge-cases)
- [See also](#see-also)

The example is [`examples/guide/06-polish.html`](../../examples/guide/06-polish.html). Opening the compiled file shows two sections, notes on two slides, a slide-number field in the footer, slide-jump links, and animation timing on the third slide. Those were checked in the `.pptx` XML.

## Sections

```html
<deck title="Structure and Polish">
  <section name="Opening">
    <slide name="Divider"> ... </slide>
    <slide name="Agenda"> ... </slide>
  </section>
  <section name="Motion">
    <slide name="Reveal"> ... </slide>
  </section>
</deck>
```

`<section>` becomes a native PowerPoint section, which shows in the slide sorter and sidebar. It has no effect on layout. Slides outside any section stay ungrouped. Sections are for navigating and reorganising a long deck.

## Headers and footers

```html
<footer>
  <row align="center">
    <caption color="muted">Example Co</caption>
    <spacer />
    <caption color="muted">Slide <slide-number /> of <slide-count /></caption>
  </row>
</footer>
```

- A `<header>` is added to the top of every slide and a `<footer>` to the bottom. They are ordinary content, so they take part in layout.
- `<slide-number />` and `<slide-count />` are live fields. They stay correct when slides are reordered in PowerPoint.
- A slide opts out with `no-header`, `no-footer`, or `no-master` for both.
- **The footer follows the content, it is not pinned to the bottom.** A slide is a column, and the footer is its last child. On a short slide the footer therefore sits right under the content. Give the content `flex="1"`, or end the slide with a `<spacer />`, so the footer is pushed down. The example does both. A first version without them had the footer floating under a row of cards.

## Speaker notes

```html
<notes>
  <p>Walk the audience through the sections.</p>
  <ul>
    <li>Notes accept <b>bold</b>, <i>italic</i> and <code>code</code>.</li>
  </ul>
</notes>
```

- A `<notes>` child can hold `<p>`, `<ul>`, `<ol>`, `<li>` and the inline tags `b i u s code mark a`. They become formatted paragraphs and real bullets in the notes pane.
- For short plain notes, use the attribute: `<slide notes="Speaker notes">`. A `<notes>` child overrides it.

## Links

```html
<a href="#Reveal">Build up a slide step by step</a>
<a href="#slide-4">Transitions, by slide number</a>
<a href="https://example.com/handbook">An external link</a>
```

A link that starts with `#` jumps to a slide, by name or as `#slide-N`. It compiles to a native slide-jump action (`ppaction://hlinksldjump` in the file). Anything else is an ordinary hyperlink.

## Reusable layouts

A deck-level `<layout>` defines a layout that several slides share. A `<slot />` inside it marks where the slide's content goes:

```html
<layout name="divider">
  <box bg="primary" flex="1" justify="center"><slot /></box>
</layout>

<slide name="Divider" layout="divider" no-header no-footer justify="center">
  <p color="white" size="12" weight="bold">PART ONE</p>
  <h1 color="white">Structure</h1>
</slide>
```

In the compiled file the layout becomes its own slide layout, and each slide that names it is attached to it. The example's divider fills the whole page. The slide's text is laid out inside the band, with the heading centred vertically.

How layouts behave:

- **The slot is a region, and the slide is laid out inside it.** The layout is laid out first. The slide's own box then takes the slot's position and size, so the slide's `padding`, `gap`, `justify` and `align` apply inside the slot.
- **A slot grows to fill free space** (`flex="1"`) unless you give it a `flex`, `width` or `height`. It is an ordinary box, so it can also be padded, aligned or placed inside other boxes. Use a single `<slot />`. When a layout has several, only the first receives slide content and the build warns.
- **A layout without a slot is a backdrop.** Its elements are drawn first, then the slide's own elements, and the slide fills the whole page.
- **The layout root is not a slide.** Its tag is `layout`, so a deck-wide rule such as `slide { padding: 30pt 44pt }` does not apply to it. Style the layout with a `layout { ... }` rule or with attributes on `<layout>`.
- **A slide's `bg` fills the slot, not the page.** The layout's own background and shapes sit behind it.
- **The slot's size is fixed by the layout.** Slide content cannot make the slot larger. Content that does not fit shows up in `presentlib lint` as overflow. The slide's shapes are placed at fixed positions, so editing the layout in PowerPoint does not move them.
- **A layout cannot be combined with a corporate template.** With a template active, a slide that names a deck layout produces a warning, and `build` fails with an incompatible-layout error. Use the template's own layouts instead (next section).

## Transitions

```html
<deck transition="fade"> ... </deck>

<slide name="Slide transitions" transition="push" transition-dir="left" transition-duration="700ms"> ... </slide>
<slide name="Divider" transition="none"> ... </slide>
```

- `transition` on `<deck>` is the default for every slide. A slide overrides it, and `none` turns it off.
- Values: `fade`, `push`, `wipe`, `cut`, `zoom`, `morph`, `split`, `reveal`, `cover`, `none`. `push`, `wipe`, `cover` and `reveal` take `transition-dir` (`left`, `right`, `up`, `down`).
- `transition-duration` is in milliseconds and defaults to 500.
- The compiled slide with `transition="push" transition-dir="left"` contains `<p:push dir="l"/>`. An unrecognised transition name is ignored silently.

## Animation

```html
<box class="card" animate="fade" animate-order="1"> ... </box>
<box class="card" animate="fly-in" animate-dir="up" animate-trigger="after-previous" animate-order="2"> ... </box>
<box class="card" animate="zoom" animate-trigger="with-previous" animate-delay="300ms" animate-order="3"> ... </box>
```

| Attribute | Values |
|---|---|
| `animate` | `appear fade fly-in wipe zoom float-in split fade-out disappear pulse grow` |
| `animate-trigger` | `on-click` (default), `with-previous`, `after-previous` |
| `animate-order` | Integer playback order |
| `animate-dir` | `left right up down`, for `fly-in` and `wipe` |
| `animate-delay`, `animate-duration` | Milliseconds. Defaults `0` and `400` |

The slide with these three cards compiles to a native PowerPoint timing tree (a `<p:timing>` element in the slide XML). Use animation to control pacing, not for decoration: reveal a list one point at a time, not every box.

## Corporate templates

A `.pptx` or `.potx` can supply the theme colours, fonts, masters and layouts:

```html
<deck template="brand.pptx">
  <slide layout="Title Slide">
    <h1 placeholder="title">Q4 Results</h1>
  </slide>
</deck>
```

or on the command line: `presentlib build deck.html --template brand.pptx`, which takes precedence over the attribute.

- The template's colours and heading and body fonts become the deck theme, unless the deck sets `theme`. Its masters, layouts and media are copied into the output unchanged.
- `layout="Title Slide"` picks a template layout by name, ignoring case. If a slide has no `layout`, the deck uses `Title and Content` when present, or the first layout.
- `placeholder="title"`, `subTitle`, `body`, `pic`, `tbl` or `idx:N` places an element at that placeholder's position and size and marks it as a native placeholder. Other elements lay out normally.
- Templates are read from disk, so they are not available in the WebAssembly build.

A template does not have to come from PowerPoint. I used a deck that presentlib itself built as the template, and the output reused its master, layout and theme. That deck has one layout, named `Blank`, so `layout="Title Slide"` produced the warning `<slide> references unknown layout 'Title Slide'`. When you reference a layout name, make sure it exists in the file. List the names in your template before you rely on them.

## Edge cases

- **Unknown names are ignored or warned.** An unknown `transition` value is ignored without a warning. An unknown `layout` name gives a warning.
- **Header and footer take space.** They are part of the column, so a tall slide body leaves less room for the content in between.
- **`color` on `<li>` has no visible effect.** Put the colour on an inline element inside it.
- **Layout and template are exclusive.** Do not mix `<layout>` definitions with `template`.
- **A `<style>` inside a slide is ignored.** Put styles at deck level.
- **Animation order.** Give every animated item an `animate-order` when the sequence matters, as the example does.

## See also

- [HTML reference: document structure](../html-reference.md#document-structure), [attributes on every element](../html-reference.md#attributes-on-every-element), [templates](../html-reference.md#templates)
- Previous: [5. Data-driven decks](05-data-driven-decks.md)
- Next: [7. Integration](07-integration.md)


## Inspect and present in Studio

Open `presentlib dev deck.html` to preview the deck as it rebuilds. Collapse
groups in the slide list to navigate by section. Select **Inspect**, then click
a slide object to see its bounds, computed CSS, and source location. A layout
diagnostic jumps to the affected slide and selects the object when Studio can
identify it unambiguously.

Select **Present** for the current slide, next slide, notes, and timer. Use the
arrow keys to navigate and Escape to return to the editing view.
