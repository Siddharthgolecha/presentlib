# 6. Structure and presentation behavior

A deck is more than slide content. Presenters and viewers need to find their way around it, repeat the same header and footer on every slide, read notes while presenting, and see content appear at the right moment. This chapter covers the parts of a deck that control navigation and playback: sections, headers and footers, slide numbers, speaker notes, links, transitions, element animation, Zoom, and Studio.

- [Why structure matters](#why-structure-matters)
- [Minimal example](#minimal-example)
- [Full example](#full-example)
- [Sections](#sections)
- [Headers, footers and slide numbers](#headers-footers-and-slide-numbers)
- [Speaker notes](#speaker-notes)
- [Links](#links)
- [Transitions](#transitions)
- [Element animation](#element-animation)
- [Zoom navigation](#zoom-navigation)
- [Studio: Inspect and Present](#studio-inspect-and-present)
- [Before and after: flat deck versus navigable deck](#before-and-after-flat-deck-versus-navigable-deck)
- [Edge cases and important considerations](#edge-cases-and-important-considerations)
- [Running the examples](#running-the-examples)
- [See also](#see-also)

## Why structure matters

A deck of four slides needs none of this. A deck of forty slides that several people present in different orders does. Without sections, a presenter scrolls a flat list. Without links or Zoom, going back to the agenda means stepping through every slide in between. Without notes, the script lives in a separate document.

The features in this chapter map to native PowerPoint objects, so they keep working after the `.pptx` is opened, edited and presented in PowerPoint:

| Feature | Compiles to |
|---|---|
| `<section>` | A native PowerPoint section (slide sorter and sidebar) |
| `<header>`, `<footer>`, `<slide-number />`, `<slide-count />` | Ordinary slide content, plus live number and count fields |
| `<notes>`, `notes` | The notes pane |
| `<a href="#name">` | A native slide-jump action |
| `transition` | A slide transition |
| `animate` | A native animation timing tree |
| `<zoom>` | A native PowerPoint Zoom object |

The diagram shows how the source features reach the three people who use a deck: the editor, the presenter and the audience.

```mermaid
flowchart LR
  Src[deck.html] --> Sec[section]
  Src --> Hf[header, footer and slide numbers]
  Src --> Nt[notes]
  Src --> Lk[links and zoom]
  Src --> Tr[transition and animate]
  Sec --> Sorter[Sections in the slide sorter]
  Hf --> Fields[Live number and count fields]
  Nt --> Pane[Notes pane and Studio Present]
  Lk --> Jump[Native slide jumps and Zoom objects]
  Tr --> Show[Slide Show playback]
  Sorter --> Editor[Editor]
  Fields --> Audience[Audience]
  Pane --> Presenter[Presenter]
  Jump --> Audience
  Show --> Audience
```

## Minimal example

Four attributes and elements cover most needs: a section, a footer with a live slide number, notes, and a link.

```html
<deck title="Mini">
  <footer><caption color="muted">Slide <slide-number /> of <slide-count /></caption></footer>
  <section name="Intro">
    <slide name="Welcome" notes="Greet the audience.">
      <h1>Welcome</h1>
      <p><a href="#Details">Skip to the details</a></p>
    </slide>
  </section>
  <section name="Body">
    <slide name="Details"><h1>Details</h1></slide>
  </section>
</deck>
```

This is a complete deck. It produces two native sections, a footer whose number stays correct when slides are reordered in PowerPoint, speaker notes on the first slide, and a link that jumps to the slide named `Details`.

## Full example

[`deck.html`](../../examples/guide/06-structure-and-presentation/deck.html) has five slides in three sections and uses every feature in the first half of this chapter:

| Slide | Section | Demonstrates |
|---|---|---|
| `Title` | Opening | `no-master` (no header, no footer), `transition="none"`, a rich `<notes>` child |
| `Agenda` | Opening | `#Name`, `#slide-4` and external links, the `notes` attribute |
| `Reveal` | Motion | Three animated cards with `animate-order`, `animate-trigger`, `animate-dir`, `animate-delay` |
| `Slide transitions` | Motion | `transition="push"` with `transition-dir` and `transition-duration`, overriding the deck default |
| `Closing` | Appendix | `no-footer` (header kept), and a section that has no effect on layout |

The deck header and footer, the deck-wide `transition="fade"`, and a deck-level `<style>` are declared once at the top. Slides override them only where needed. The Zoom example is a separate file, [`zoom-handoff.html`](../../examples/guide/06-structure-and-presentation/zoom-handoff.html), described in [Zoom navigation](#zoom-navigation).

The next sections explain each feature and point out what was checked by compiling the example.

## Sections

```html
<deck title="Review">
  <section name="Opening">
    <slide name="Title"> ... </slide>
    <slide name="Agenda"> ... </slide>
  </section>
  <section name="Motion">
    <slide name="Reveal"> ... </slide>
  </section>
</deck>
```

- `<section>` goes directly inside `<deck>` and wraps one or more slides.
- It compiles to a native PowerPoint section. For `deck.html` the generated `presentation.xml` contains one `<p14:section>` entry each for `Opening`, `Motion` and `Appendix`.
- Slides outside any section stay ungrouped.
- Section names are also Zoom targets (see [Zoom navigation](#zoom-navigation)), so keep them unique.

Sections organize a long deck for the people editing and presenting it. They have no effect on layout. The [edge cases](#edge-cases-and-important-considerations) show how this was verified.

## Headers, footers and slide numbers

```html
<header>
  <row align="center"><caption color="muted">Structure and presentation</caption></row>
</header>
<footer>
  <row align="center">
    <caption color="muted">Example Co</caption>
    <spacer />
    <caption color="muted">Slide <slide-number /> of <slide-count /></caption>
  </row>
</footer>
```

- A `<header>` is added to the top of every slide and a `<footer>` to the bottom. Both are declared once on `<deck>`.
- `<slide-number />` and `<slide-count />` are void elements. They become live fields, so the numbers stay correct when slides are reordered, added or removed in PowerPoint.
- A slide opts out with a bare attribute:

| Attribute | Effect |
|---|---|
| `no-header` | Skip the deck `<header>` |
| `no-footer` | Skip the deck `<footer>` |
| `no-master` | Skip both |

In `deck.html`, the `Title` slide uses `no-master`, the `Closing` slide uses `no-footer`, and every other slide shows both. In the compiled file the `Title` slide has no slide-number field, and the `Agenda` slide has one.

**The footer follows the content. It is not pinned to the bottom.** A slide is a column, and the footer is its last child. On a short slide the footer therefore sits right under the content. Compiling two one-line slides with the same footer showed this in the layout output (`presentlib inspect --layout`):

| Slide | Last element | Footer `y` |
|---|---|---|
| Content only | `<p>` | 55 pt |
| Content followed by `<spacer />` | `<spacer />` | 526 pt |

End slides with a `<spacer />`, or give the content `flex="1"`, so the footer sits at the bottom. `deck.html` does both: the `Reveal` slide gives its row `flex="1"`, and the others end with `<spacer />`. The slides without either (`Title`) have no footer, so it does not matter there.

![Preview of a slide with three links, a header, and a footer with a live slide number and count](../images/guide/06-structure-and-presentation/links-and-footer.png)

*The `Agenda` slide of `deck.html`: the header text on top, and the footer with `Slide 2 of 5` at the bottom. This is a preview rendered by presentlib, not a PowerPoint screenshot.*

## Speaker notes

Two forms exist. Use whichever matches the notes you have.

```html
<!-- Short plain text: an attribute -->
<slide name="Agenda" notes="Walk through the links.">

<!-- Formatted text: a child element -->
<slide name="Title">
  <notes>
    <p>Pause here. This slide opts out with <b>no-master</b>.</p>
    <ul>
      <li>Notes accept <b>bold</b>, <i>italic</i> and <code>code</code>.</li>
    </ul>
  </notes>
</slide>
```

- A `<notes>` child can hold `<p>`, `<ul>`, `<ol>`, `<li>`, and the inline tags `b i u s code mark a`. They become formatted paragraphs and real bullets in the notes pane.
- `notes="..."` on `<slide>` sets plain text. If both are present, the `<notes>` child overrides the attribute.
- In `deck.html`, three slides carry notes, so the file contains three notes slides. `presentlib inspect --layout` shows the rich runs, including the bold run `no-master` in the `Title` notes.

Speaker notes are also what Studio's Present view shows (see [Studio](#studio-inspect-and-present)).

## Links

```html
<a href="#Reveal">By slide name</a>
<a href="#slide-4">By slide number</a>
<a href="https://example.com/handbook">An external link</a>
```

| `href` | Result |
|---|---|
| `#Name` | Native slide jump to the slide with that `name` |
| `#slide-N` | Native slide jump to slide `N` (1-based) |
| anything else | An ordinary hyperlink |

In the compiled file, the two `#` links on the `Agenda` slide carry `ppaction://hlinksldjump` actions, and the external link is a normal hyperlink relationship.

Use unique slide names so a name resolves to one slide. Use `#slide-N` when you want to link by position. It will point to a different slide if you insert slides before it.

## Transitions

```html
<deck transition="fade"> ... </deck>

<slide name="Slide transitions" transition="push" transition-dir="left" transition-duration="700ms"> ... </slide>
<slide name="Title" transition="none"> ... </slide>
```

`transition` on `<deck>` is the default for every slide. A slide overrides it, and `none` turns it off for that slide.

| Attribute | Values | Notes |
|---|---|---|
| `transition` | `fade`, `push`, `wipe`, `cut`, `zoom`, `morph`, `split`, `reveal`, `cover`, `none` | On `<deck>` or `<slide>` |
| `transition-dir` | `left`, `right`, `up`, `down` | For directional transitions: `push`, `wipe`, `cover`, `reveal` |
| `transition-duration` | Milliseconds, optional `ms` suffix. Default `500`. | Written as one of PowerPoint's speed settings (see below) |

Checked in the compiled XML: `fade` becomes `<p:fade/>`, `push` with `transition-dir="left"` becomes `<p:push dir="l"/>`, `wipe` with `down` becomes `<p:wipe dir="d"/>`, and `cut`, `zoom`, `split`, `cover` also compile. `reveal` with `up` compiled to `<p:pull dir="u"/>`. `morph` compiles to PowerPoint's morph extension with a fallback. A slide with `transition="none"` has no transition element.

`transition-duration` is written as PowerPoint's `fast`, `med` or `slow` speed. A test deck with `200ms`, `700ms` and `1500` produced `fast`, `med` and `slow`. Do not expect an exact duration in the file.

## Element animation

Animate any element with the attributes below. They work on every element that becomes a slide node.

```html
<box class="card" animate="fade" animate-order="1"> ... </box>
<box class="card" animate="fly-in" animate-dir="up" animate-trigger="after-previous" animate-order="2"> ... </box>
<box class="card" animate="zoom" animate-trigger="with-previous" animate-delay="300ms" animate-order="3"> ... </box>
```

### Effects

`animate` accepts these values. The PowerPoint class column was read from the compiled timing tree of a test slide with one box per effect.

| `animate` | PowerPoint class | Companion attribute |
|---|---|---|
| `appear` | Entrance | |
| `fade` | Entrance | |
| `fly-in` (aliases `fly_in`, `fly`) | Entrance | `animate-dir` |
| `wipe` | Entrance | `animate-dir` |
| `zoom` | Entrance | |
| `float-in` | Entrance | |
| `split` | Entrance | |
| `fade-out` | Exit | |
| `disappear` | Exit | |
| `pulse` | Emphasis | |
| `grow` | Emphasis | |

### Companion attributes

| Attribute | Values | Default |
|---|---|---|
| `animate-trigger` | `on-click`, `with-previous`, `after-previous` (aliases `click`, `with`, `after`) | `on-click` |
| `animate-order` | Integer playback order | document order |
| `animate-dir` | `left`, `right`, `up`, `down` (for `fly-in` and `wipe`) | none |
| `animate-delay` | Milliseconds, optional `ms` suffix | `0` |
| `animate-duration` | Milliseconds | `400` |

### Order and triggers

Playback follows `animate-order`, not the position in the source. A test slide with three boxes written in the order `order=3`, `order=1`, `order=2` produced a timing tree that targeted the `order=1` box first, then `order=2`, then `order=3`. Give every animated element an `animate-order` whenever the sequence matters.

The trigger sets when each step starts relative to the previous one:

| Trigger | Starts |
|---|---|
| `on-click` | On the presenter's next click. Each `on-click` step is a new click. |
| `with-previous` | Together with the previous step |
| `after-previous` | When the previous step finishes |

The `Reveal` slide in `deck.html` shows all three. The first card appears on click (`clickEffect` in the timing tree), the second flies in after it (`afterEffect`), and the third zooms in with the second after a 300 ms delay (`withEffect`). The presenter clicks once and the whole sequence plays.

```mermaid
sequenceDiagram
  participant P as Presenter
  participant C1 as First card
  participant C2 as Second card
  participant C3 as Third card
  P->>C1: click, on-click
  C1-->>C2: after-previous, starts when the first step ends
  C2-->>C3: with-previous, starts together with the second after a 300 ms delay
```

![Preview of a slide with three cards that are animated in PowerPoint, shown in their final state](../images/guide/06-structure-and-presentation/animated-cards.png)

*The `Reveal` slide shows all three cards at once. This is a preview rendered by presentlib, not a PowerPoint screenshot, and the preview does not play animation.*

Use animation to control pacing, for example to reveal a list one point at a time. Do not animate every box.

## Zoom navigation

A Zoom is a native PowerPoint object that shows a thumbnail and jumps to a slide or section. It suits a visual agenda, a training deck where the audience chooses the order, or a hub-and-spoke deck.

[`zoom-handoff.html`](../../examples/guide/06-structure-and-presentation/zoom-handoff.html) is an incident handoff training deck. It opens with an agenda that offers three kinds of Zoom, followed by two sections:

```html
<slide name="Agenda">
  <h1>Incident handoff training</h1>
  <zoom type="summary" width="650pt" height="196pt">
    <zoom target="section:Prepare" />
    <zoom target="section:Hand off" />
  </zoom>
  <row gap="20pt">
    <zoom type="section" target="Hand off" width="220pt" height="124pt" />
    <zoom target="Escalation" width="220pt" height="124pt" no-return-to-zoom />
  </row>
</slide>
```

| Zoom | Markup | What it does |
|---|---|---|
| Summary | `<zoom type="summary">` with child `<zoom target="section:Name" />` entries | One object that shows a thumbnail for each listed section |
| Section | `<zoom type="section" target="Name">` | Opens the first slide of the section |
| Slide | `<zoom target="Name">` (a slide name or 1-based slide number) | Opens that slide directly |

Rules:

- A Summary Zoom is explicit. It lists the sections you give it and does not add every section implicitly.
- Targets must resolve to exactly one existing slide or section. Use unique names.
- Zoom returns to its parent by default. `no-return-to-zoom` turns that off. In the compiled `Agenda` slide, three Zoom objects return to the parent (`returnToParent="1"`) and the one with `no-return-to-zoom` does not (`returnToParent="0"`).
- Use `no-return-to-zoom` when playback should continue from the target, for example a direct jump to a slide in the middle of the deck.
- The PPTX uses Microsoft's Zoom extensions with a linked-picture fallback. The SVG preview shows linked thumbnails. Return to Zoom and navigation work in PowerPoint Slide Show mode. They were not tested in PowerPoint here.

For a simple text jump that does not need thumbnails, use a plain link: `<a href="#Escalation">Escalation</a>`.

```mermaid
flowchart TD
  Agenda[Agenda slide]
  Agenda --> Sum[Summary Zoom]
  Agenda --> SecZ[Section Zoom: Hand off]
  Agenda --> SlideZ[Slide Zoom: Escalation, no-return-to-zoom]
  Sum --> Prep[Section Prepare]
  Sum --> Hand[Section Hand off]
  SecZ --> Esc[Escalation, first slide of Hand off]
  SlideZ --> Esc
  Prep --> Back[Return to Agenda by default]
  Hand --> Back
```

No slide preview is shown for the Zoom example. The presentlib preview draws only small linked thumbnails, so it does not show how Zoom navigation behaves. Zoom navigation works in PowerPoint Slide Show mode.

The deck also contains a flowchart `<diagram>` and notes. Move a flowchart node in PowerPoint to see the attached connectors follow it. See [chapter 3](03-content.md) for diagrams.

## Studio: Inspect and Present

`presentlib dev` starts Studio, a live preview that rebuilds when files change.

```bash
presentlib dev examples/guide/06-structure-and-presentation/deck.html
```

By default, Studio listens on `http://127.0.0.1:3030`. Use `-p`/`--port` to change the port. It watches the deck's directory for changes to `.html`, `.htm`, `.css`, `.pcss`, `.js`, `.json` and `.csv` files, and a rebuild error appears in Studio. Stop it with Ctrl+C.

| Mode | Use it to |
|---|---|
| Inspect | Click a slide object to see its bounds, computed CSS and source location. A layout diagnostic jumps to the affected slide and selects the object when Studio can identify it unambiguously. |
| Present | Show the current slide, the next slide, speaker notes and a timer. Use the arrow keys to move and Escape to return to the editing view. |

Group the slide list by section to move through a long deck quickly, and use Present to rehearse notes and timing.

```mermaid
flowchart LR
  Files[Edit html, css, js, json or csv] --> Watch[Studio watches the deck directory]
  Watch --> Rebuild[Rebuild the deck]
  Rebuild -->|Error| Msg[Error shown in Studio]
  Rebuild -->|Success| View[Updated preview]
  View --> Inspect[Inspect: bounds, CSS, source location]
  View --> Present[Present: current slide, next slide, notes, timer]
  Msg --> Files
  Inspect --> Files
```

What was checked here: the `dev` command started on a spare port, compiled `deck.html` (5 slides, 0 warnings), served a page that contains the Inspect and Present controls, and served `/api/download.pptx`. It was then stopped. The interactive behavior in the table was not exercised in a browser.

## Before and after: flat deck versus navigable deck

[`flat-deck.html`](../../examples/guide/06-structure-and-presentation/flat-deck.html) is four slides with no structure:

```html
<deck title="Onboarding">
  <slide name="Welcome"> ... </slide>
  <slide name="Accounts"> ... </slide>
  <slide name="Tools"> ... </slide>
  <slide name="First task"> ... </slide>
</deck>
```

[`navigation-deck.html`](../../examples/guide/06-structure-and-presentation/navigation-deck.html) is the same content with structure added:

```html
<deck title="Onboarding">
  <footer> ... <slide-number /> / <slide-count /> ... </footer>
  <section name="Start">
    <slide name="Welcome" notes="Introduce the three parts and jump to any of them from here.">
      ...
      <li><a href="#Accounts">Accounts</a></li>
      <li><a href="#slide-4">First task</a></li>
    </slide>
  </section>
  <section name="Setup"> <slide name="Accounts"> ... </slide> <slide name="Tools"> ... </slide> </section>
  <section name="Practice"> <slide name="First task"> ... <a href="#Welcome">Back to the start</a> </slide> </section>
</deck>
```

| | Flat deck | Navigable deck |
|---|---|---|
| Native sections in the `.pptx` | none | `Start`, `Setup`, `Practice` |
| Jump to a slide | Step through the slides | Click a link (native slide jump) |
| Slide numbers | none | Live `n / total` field in the footer |
| Speaker notes | none | On the first slide |

The structure costs about a dozen lines and no layout work. Both versions pass `lint --strict` and `build --strict`.

![Preview of the navigable onboarding deck with links to three slides and a slide number footer](../images/guide/06-structure-and-presentation/navigation-deck.png)

*The first slide of `navigation-deck.html`: each list item is a native slide jump, and the footer shows `1 / 4`. This is a preview rendered by presentlib, not a PowerPoint screenshot.*

## Edge cases and important considerations

**Sections do not affect layout.** Compiling `deck.html` and a copy with every `<section>` line removed gave identical slide layout output. The only differences in the `inspect --layout` JSON were the `sections` list (three entries versus none) and source line numbers in the nodes, which shift when lines are removed. The compiled `presentation.xml` has `<p14:sectionLst>` in the first file and none in the second.

**A Zoom target that does not exist fails the build.** Misspelling the slide target in `zoom-handoff.html` (`Escalaton` instead of `Escalation`) gave:

```text
error: invalid Zoom markup: slide target "Escalaton" was not found
```

A missing section target (`Nope`) gave `section target "Nope" was not found`. `build` exited with status 1 and wrote nothing. `lint --strict` reported `ok: no layout warnings` for the same file. Lint does not check Zoom targets, so run `build` to catch them.

**A link to a missing slide is not an error.** `<a href="#Missing">` and `<a href="#slide-99">` passed `lint --strict` and `build --strict`. They compiled to external hyperlinks with the literal target `#Missing`, not to slide jumps. Only a link to an existing slide produced `ppaction://hlinksldjump`. Check that every `#` link works in Slide Show mode, and keep slide names unique and stable.

**`<style>` belongs on the deck.** A `<style>` inside a `<slide>` is ignored. With `h1 { color: red; }` inside the slide, the compiled slide kept the default text colour (`161616`). The same rule at deck level produced the red colour (`FA4D56`). Neither version gave a warning. Put every `<style>` and `<link rel="stylesheet">` directly inside `<deck>`.

**Unknown names are ignored.** A test deck with `transition="sparkle"` and `animate="bogus"` built with `--strict` and produced no transition and no animation, with no warning. Check values against the tables in this chapter.

**Header and footer take space.** They are part of the slide column, so a tall body leaves less room between them. Use `no-header`, `no-footer` or `no-master` on slides that need the full page.

**Animation without `animate-order`.** When the sequence matters, number every animated element. Playback follows the number, not the source order.

**Slide layouts and corporate templates.** A deck-level `<layout>` with `<slot />` and the `layout` attribute on a slide are covered in [chapter 7](07-templates-and-reuse.md).

## Running the examples

Run these from the repository root. Each example passes `lint --strict` and `build --strict`.

```bash
cd examples/guide/06-structure-and-presentation

presentlib lint deck.html --strict --accessibility
presentlib build deck.html --strict -o /tmp/structure.pptx --svg /tmp/structure-svg

presentlib lint zoom-handoff.html --strict --accessibility
presentlib build zoom-handoff.html --strict -o /tmp/handoff.pptx --svg /tmp/handoff-svg

presentlib build flat-deck.html --strict -o /tmp/flat.pptx
presentlib build navigation-deck.html --strict -o /tmp/navigation.pptx
```

Add `--show-boxes` with `--svg` to draw the layout boxes. Open the `.pptx` in PowerPoint Slide Show mode to test links, Zoom, transitions and animation. The previews do not play them. Opening the files in PowerPoint was not done as part of writing this chapter.

## See also

- [HTML reference: document structure](../html-reference.md#document-structure), including [`<zoom>`](../html-reference.md#zoom), [`<slide>`](../html-reference.md#slide), [`<section>`](../html-reference.md#section) and [attributes on every element](../html-reference.md#attributes-on-every-element)
- [API reference: `dev`](../api-reference.md#dev-input) and [diagnostics](../api-reference.md#diagnostics)
- [CSS reference](../css-reference.md) for deck-level styles
- [JS and templates](../js-templates.md) for generating repeated slides and sections
- Previous: [5. Data-driven decks](05-data-driven-decks.md)
- Next: [7. Templates and reuse](07-templates-and-reuse.md)
