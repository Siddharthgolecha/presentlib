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
- [Rehearse animations and transitions](#rehearse-animations-and-transitions)
- [Motion storytelling patterns](#motion-storytelling-patterns)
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
| CSS `animation` and `animate-sequence` | A native animation timing tree |
| `<zoom>` | A native PowerPoint Zoom object |

The diagram shows how the source features reach the three people who use a deck: the editor, the presenter and the audience.

```mermaid
flowchart LR
  Src[deck.html] --> Sec[section]
  Src --> Hf[header, footer and slide numbers]
  Src --> Nt[notes]
  Src --> Lk[links and zoom]
  Src --> Tr[Transitions and object animations]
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
| `Reveal` | Motion | Three grouped cards with CSS entrance presets, ordered triggers and a delay |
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

A transition plays when you enter a slide. Set a default on `<deck>` and customize the destination slide.

```html
<deck title="Route briefing" transition="fade" transition-duration="350ms">
  <slide name="Title" transition="none"><h1>Route briefing</h1></slide>
  <slide name="Pilot" transition="push" transition-dir="left" transition-duration="650ms">
    <h1>West Pier to Market</h1>
  </slide>
  <slide name="Handoff"><h1>Dispatch on channel 6</h1></slide>
</deck>
```

The first slide enters immediately, the second pushes left over 650 ms, and the third uses the deck's 350 ms fade. A slide can override just the duration to keep the inherited effect. When it names a new effect, that effect starts with its own defaults. Set `transition="none"` to clear the visual effect while keeping the advance settings.

| Attribute | Values | Notes |
|---|---|---|
| `transition` | See the [effect catalog](../transitions.md). Use `none` to clear the incoming effect. | On `<deck>` or `<slide>` |
| `transition-dir` | Direction where the effect supports it. | For example, Push, Wipe, Cover, and Uncover |
| `transition-option` | Effect-specific choice such as `words` or `through-black`. | See the effect catalog |
| `transition-duration` | Whole milliseconds or decimal seconds. | Exported as exact duration in current PowerPoint |
| `advance-on-click`, `advance-after` | Click advance and an optional timer such as `4s`. | Inherited independently of the effect. Use `advance-after="none"` to clear the timer. |

For Morph, give the matching objects the same `morph-id` on consecutive slides. Set `transition="morph"` and `transition-option="objects"`, `words` or `characters` on the destination. Each name must be unique within its slide. The [transition reference](../transitions.md) lists effects, options and browser playback behavior.

## Element animation

Object animations play within a slide. Apply a `pptx-` preset to a text box, shape or other native object. Add `group` to a container such as `<box>` to animate its background and contents as one object.

```html
<deck title="Departure checklist">
  <style>
    .checks { animation: pptx-entrance-appear; animation-build: paragraph; }
  </style>
  <slide>
    <h1>Departure checklist</h1>
    <ol class="checks"><li>Clear the ramp</li><li>Check the radio</li></ol>
  </slide>
</deck>
```

`animation-build: paragraph` reveals one list item per advance. For a timed effect, write `animation: pptx-entrance-fade 350ms 100ms` to fade in over 350 ms after a 100 ms delay. Separate multiple effects with commas. The [`animate` attributes](../html-reference.md#attributes-on-every-element) are also available for simple effects.

### Order and triggers

Use `animation-order` to set where a step sits in the slide's sequence and `animation-trigger` to set when it begins.

| Trigger | Starts |
|---|---|
| `on-click` | On the next advance. This is the default. |
| `with-previous` | When the previous effect starts, plus any delay |
| `after-previous` | When the previous effect finishes, plus any delay |
| `click(#object-id)` | When the presenter clicks the visible object with that ID on the same slide |

On the `Reveal` slide in `deck.html`, one advance fades in the first card. The second flies in from the bottom when the fade ends. The third starts zooming in 300 ms after the second starts.

```mermaid
sequenceDiagram
  participant P as Presenter
  participant C1 as First card
  participant C2 as Second card
  participant C3 as Third card
  P->>C1: click, on-click
  C1-->>C2: after-previous, starts when the first step ends
  C2-->>C3: with-previous, starts 300 ms after the second starts
```

![Preview of a slide with three cards that are animated in PowerPoint, shown in their final state](../images/guide/06-structure-and-presentation/animated-cards.png)

*The static `Reveal` preview shows all three cards. Open Present to see them arrive in order.*

Use `animate-sequence` when individual effects need their own settings or when you generate steps from deck data. It accepts a JSON array and takes precedence over CSS on that object. See the [animation reference](../animations.md) for motion paths, chart and SmartArt builds, and the JavaScript timeline example.

## Rehearse animations and transitions

Open **Harbor shuttle rehearsal** from the Playground examples menu and select **Fullscreen**, or run the same [deck source](../../playground/src/examples/shuttle-rehearsal/deck.html) in Studio from the repository root.

```bash
presentlib dev playground/src/examples/shuttle-rehearsal/deck.html
```

In Studio, choose **Present**. Start on `Crew checks` and follow the rehearsal in order.

1. Advance three times to reveal the checklist one item at a time.
2. Advance again. `Pilot route` pushes in from the right as the slide moves left.
3. Advance to `Extended route`. Morph lengthens the route line and moves the shuttle to Market. Click **Rehearse route** to send the shuttle to Library along its motion path.
4. Press Right Arrow to enter `Departure cue`. Wait four seconds for it to advance to `Radio handoff`.

The shuttle keeps `morph-id="shuttle"` across the two route slides. Its motion path on `Extended route` uses `click(#rehearse)` to identify the clickable shape by its HTML `id`. The path moves the shuttle 432 CSS pixels, or 324 pt, to the right. The departure cue uses `advance-after="4s"` with `advance-on-click="false"`, so a click on the stage leaves the cue in place until the timer fires.

![Static preview of the extended route from West Pier through Market to Library, with the shuttle at Market](../images/guide/06-structure-and-presentation/shuttle-route.png)

Export the deck and rehearse it in PowerPoint Slide Show to check the native effects. PowerPoint exposes slide effects on the **Transitions** tab and object effects in the **Animation Pane**. The editor thumbnails and exported SVG, PNG and PDF files show the slide artwork as stills.

```bash
presentlib build playground/src/examples/shuttle-rehearsal/deck.html --strict -o shuttle.pptx
presentlib verify --native playground/src/examples/shuttle-rehearsal/deck.html
```

Native verification compares transition and animation settings after a decompile and rebuild. Slide Show lets you judge how the pacing and effects feel live.

## Motion storytelling patterns

Find the four static examples in the Playground's **Motion** category. Open **Fullscreen** to rehearse them.

### Interactive tab navigation

Give the active highlight a stable `morph-id` and place it behind the selected tab on each slide. Wrap each tab shape in a link to the slide it opens.

```html
<shape kind="rounded" x="52pt" y="188pt" width="176pt" height="45pt"
       fill="#7dd3fc" morph-id="active-pill" />
<a href="#tab-2">
  <shape x="52pt" y="188pt" width="176pt" height="45pt"
         fill="transparent" morph-id="tab-2">Layout</shape>
</a>
```

Click any tab in Playground fullscreen, Studio Presenter, or PowerPoint Slide Show. The destination slide supplies the transition. The first time the deck opens, Structure appears immediately. Returning to it from another tab plays its Morph transition. [Interactive 5-tab deck](../../playground/src/examples/morph-tabs/deck.html)

### Persistent category blocks

Give each data category one shape with a stable `morph-id`, and reuse that shape wherever the category appears. In the **Annual results review** ([cookbook scenario 6](10-cookbook.md#scenario-6-annual-results-review-from-published-statements)), the iPhone block is a segment of the proportional cover bar, the first node of the income flow, the header band of its product column and a legend chip on the trend slide. Morph resizes the same shape between those roles, so each colour keeps its meaning from slide to slide. Everything else enters after the Morph.

```html
<!-- Cover: the segment width is the category's share of net sales. -->
<shape class="cat" morph-id="cat-1" x="32pt" y="376pt" width="471.226pt" height="56pt" fill="#b84a14" decorative />
<!-- Product slide: the same shape becomes the column header. -->
<shape class="cat" morph-id="cat-1" x="32pt" y="88pt" width="168pt" height="26pt" fill="#b84a14" decorative />
```

[Annual results review](../../examples/guide/10-cookbook/annual-review/deck.html). A deck script computes every figure, and every block position, from the published statements.

### Film grammar

A self-running film is a chain of automatic scenes. A few devices do most of the work:

- **Letterbox iris.** Use two black bars with stable `morph-id` values. They are closed on the first and last slide and open everywhere else, and Morph moves them between the two states. The bars also hold the chapter, the year and the narration.
- **Subtitle track.** Every caption sits at the same position in the lower bar. Each one fades in at its cue and out before the next. The last caption stays.
- **Layered reveals.** The hero visual comes first, then its numbered annotations, then the stats. Each label appears while the caption names it, so a dense scene never arrives all at once.
- **Push-in and pull-back.** Morph a small object into a full-frame version of itself on the next slide, or the reverse. Use `allow-offslide` on a target that deliberately extends beyond the frame.
- **Countdown chains.** Stack the numbers at one position and enter and exit each one a second apart.
- **Persistent tiles.** Give a few shapes stable `morph-id` values and recast them in every scene. In the launch film, five tiles start as scattered boxes. They become lines of code, an editor and its preview, a full-frame stage that shrinks back into a slide for the reveal, a fanned stack of cards, the slides a template generates, a terminal and runtime pills, and finally settle on the logo. Morph turns each cut into a move.
- **Flank match cuts.** Hold one word and a card at fixed positions, then change only the card's content and the word beside it on each beat, as in "Real [chart] charts." and "Real [equation] math.".
- **Timed advance.** Set `advance-after` to the full scene length, including any final hold. The timer starts after the incoming transition. With Previous effects run on the same slide clock.

```css
slide * { animation-trigger: with-previous; }
.bar   { position: absolute; left: 0; width: 960pt; height: 40pt; background: #000000; }
.bar.t { top: 0; }
.bar.b { top: 500pt; }
.bar.t.x { height: 270pt; }               /* closed */
.bar.b.x { top: 270pt; height: 270pt; }
.cap   { position: absolute; left: 60pt; top: 509pt; width: 840pt; text-align: center;
         animation: pptx-entrance-fade 320ms, pptx-exit-fade 260ms; }
.cap.l { animation: pptx-entrance-fade 320ms; }  /* the last caption stays */
```

```html
<!-- Closed bars and one caption. The slide runs for 8.5 seconds. -->
<slide name="open" transition="none" advance-after="8.5s">
  <shape class="bar t x" morph-id="bar-top" /><shape class="bar b x" morph-id="bar-bottom" />
  <p class="cap l" style="animation-delay: 900ms">Kazakhstan, a few seconds before 19:28 UTC.</p>
</slide>

<!-- The same bars without .x: Morph opens the iris. One delay per animation: in, then out. -->
<slide name="sputnik" transition="morph" transition-option="objects" transition-duration="1400ms" advance-after="21.8s">
  <shape class="bar t" morph-id="bar-top" /><shape class="bar b" morph-id="bar-bottom" />
  <p class="cap" style="animation-delay: 900ms, 7120ms">Sputnik 1 is a polished aluminium sphere, 58 cm across.</p>
  <!-- hero, hotspots and stats at their cues -->
</slide>
```

The Playground's [Escape Velocity trailer](../../playground/src/examples/cinematic-timeline/deck.html) writes nine scenes this way. The full 33-scene film in the [Cookbook](10-cookbook.md#scenario-5-self-running-cinematic-film) generates the same timing from its narration, so editing a caption retimes the whole scene.

### Continuous scroll and camera pans

A Push moves the outgoing slide off one edge while the next slide follows from the opposite edge, so the pair travels like a camera pan. With `transition-dir="left"` the outgoing slide leaves to the left. During the move, a point at x on the incoming slide sits at x + 960 pt on the outgoing one. Objects that cross the shared edge line up, so a filmstrip that runs off one slide continues on the next.

```html
<!-- Outgoing: the card drifts 320pt right (426.7 CSS px), ending at x = 960pt -->
<slide name="strip-a" advance-after="3300ms">
  <shape x="640pt" y="233pt" width="132pt" height="74pt" fill="#3A5A66"
         animate-sequence='[{"effect":"motion-path-custom","trigger":"with-previous","delayMs":300,"durationMs":2900,"path":"M 0 0 L 426.7 0"}]' />
</slide>
<!-- Incoming: the same card continues from x = 0 -->
<slide name="strip-b" transition="push" transition-dir="left" transition-duration="1200ms">
  <shape x="0pt" y="233pt" width="132pt" height="74pt" fill="#3A5A66" />
</slide>
```

Keep the static positions inside the frame and let the motion path carry objects past the edge. A strict lint then stays clean. Vertical scrolls work the same way with `transition-dir="up"`: match the outgoing bottom edge to the incoming top edge, and carry the same background across slides.

### Generating Morph decks from data

A deck script can compute coordinates and names from each data row. Use `p-for` to fill the same slide template with every state. Edits to the rows then update the tabs, timeline nodes, and progress together.

```html
<slide p-for="s in slides" name="{{ s.slug }}" transition="morph"
       transition-option="objects" transition-duration="750ms">
  <shape x="50pt" y="{{ s.pillY }}pt" width="194pt" height="48pt"
         fill="{{ s.accent }}" morph-id="active-pill" />
</slide>
```

Run the generated deck in the CLI or Studio, where the build-time script can read its JSON file. [Chapter 10, Scenario 4](10-cookbook.md#scenario-4-data-driven-interactive-morph-deck)

| Guardrail | What to check |
|---|---|
| Timing | Start with 650–850 ms for Morph or Push. Rehearse consecutive slides before settling on a duration. |
| In-bounds staging | Keep the whole object within the slide in every state, including when it is dimmed. Run `lint --strict` after changing coordinates. |
| Morph names | Reuse a `morph-id` across slides and use it only once on each slide. |
| Playback fidelity | Studio and Playground recreate PowerPoint effects in the browser. Inspect the exported deck in PowerPoint Slide Show for native rendering and pacing. |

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
| Present | Rehearse transitions, object animations and timed advances with the current slide, the next slide, speaker notes and a timer. Use Right Arrow to advance a step, Left Arrow to go back and Escape to return to Inspect. |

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

**Unknown transition names produce a warning.** Check the [effect catalog](../transitions.md) for the supported names.

**Header and footer take space.** They are part of the slide column, so a tall body leaves less room between them. Use `no-header`, `no-footer` or `no-master` on slides that need the full page.

**Explicit animation order.** Give each effect a unique `animation-order` in CSS or `order` in `animate-sequence` when the order matters. Effects with explicit values run first, in ascending order. Effects without a value follow in document order.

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

Add `--show-boxes` with `--svg` to draw the layout boxes. Open the `.pptx` in PowerPoint Slide Show mode to test links, Zoom, transitions and animation. Studio Presenter and Playground fullscreen also play transitions and object animations.

## See also

- [HTML reference: document structure](../html-reference.md#document-structure), including [`<zoom>`](../html-reference.md#zoom), [`<slide>`](../html-reference.md#slide), [`<section>`](../html-reference.md#section) and [attributes on every element](../html-reference.md#attributes-on-every-element)
- [API reference: `dev`](../api-reference.md#dev-input) and [diagnostics](../api-reference.md#diagnostics)
- [CSS reference](../css-reference.md) for deck-level styles
- [Slide transition reference](../transitions.md) and [object animation reference](../animations.md)
- [JS and templates](../js-templates.md) for generating repeated slides and sections
- Previous: [5. Data-driven decks](05-data-driven-decks.md)
- Next: [7. Templates and reuse](07-templates-and-reuse.md)
