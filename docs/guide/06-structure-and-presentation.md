# 6. Structure and presentation behavior

A deck is more than slide content. Presenters and viewers need to find their way around it, repeat the same header and footer on every slide, read notes while presenting, and see content appear at the right moment. This chapter covers the parts of a deck that control navigation and playback: sections, headers and footers, slide numbers, speaker notes, links, transitions, element animation, sound, Zoom, and Studio.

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
- [Sound](#sound)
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
| `<a href="#name">` | A native slide-jump action; use [`#show:Name`](../html-reference.md#custom-show) to start a named custom show, with `?return=true` to return afterward |
| `transition` | A slide transition |
| CSS `animation` and `animate-sequence` | A native animation timing tree |
| `transition-sound`, `animation-sound`, `background-audio` | Native transition and effect sounds, and an audio object that plays across slides |
| `<zoom>` | A native PowerPoint Zoom object |
| `<custom-show>` | A named PowerPoint custom show: a subset of slides in its own order |
| `<deck kiosk show-loop>`, `<slide hidden>` | Slide Show settings: kiosk mode, looping, and slides the show skips |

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

Four attributes and elements cover most needs: a section, a footer with a live slide number, notes, and a link. This sketch is not one of the example files:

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

The examples for this chapter tell one story: NASA's Artemis II mission, which flew four astronauts around the Moon and back in April 2026. [`artemis-ii.json`](../../examples/guide/06-structure-and-presentation/artemis-ii.json) holds the figures as NASA published them, in miles, feet and pounds, with a source key for each. The shared deck script [`artemis.js`](../../examples/guide/06-structure-and-presentation/artemis.js) converts them to metric when a deck builds. [`SOURCES.md`](../../examples/guide/06-structure-and-presentation/SOURCES.md) lists every NASA page and photograph.

[`deck.html`](../../examples/guide/06-structure-and-presentation/deck.html) is a five-slide talk in three sections and uses every feature in the first half of this chapter:

| Slide | Section | Demonstrates |
|---|---|---|
| `Title` | Opening | `no-master` (no header, no footer), `transition="none"`, a rich `<notes>` child |
| `Agenda` | Opening | `#Name`, `#slide-4` and external links, the `notes` attribute |
| `Trajectory` | Flight | Three grouped cards with CSS entrance presets, ordered triggers and a delay, and a link back to the agenda |
| `Record` | Flight | `transition="push"` with `transition-dir` and `transition-duration`, overriding the deck default, and a sound cue on an entrance |
| `Sources` | Appendix | `no-footer` (header kept), and links to the NASA pages behind every figure |

The deck header and footer, the deck-wide `transition="fade"`, and a deck-level `<style>` are declared once at the top. Slides override them only where needed. Three more examples use the same data. [`flat-deck.html`](../../examples/guide/06-structure-and-presentation/flat-deck.html) and [`navigation-deck.html`](../../examples/guide/06-structure-and-presentation/navigation-deck.html) are the [before and after](#before-and-after-flat-deck-versus-navigable-deck) of adding structure. [`zoom-handoff.html`](../../examples/guide/06-structure-and-presentation/zoom-handoff.html) is described in [Zoom navigation](#zoom-navigation), and [`motion-deck.html`](../../examples/guide/06-structure-and-presentation/motion-deck.html) in [Script the timing with `presentlib.motion`](#script-the-timing-with-presentlibmotion).

The next sections explain each feature and what it compiles to in the example.

## Sections

The sections of `deck.html`, abridged:

```html
<section name="Opening">
  <slide name="Title" no-master transition="none" ...> ... </slide>
  <slide name="Agenda" notes="..."> ... </slide>
</section>
<section name="Flight">
  <slide name="Trajectory" notes="..."> ... </slide>
  <slide name="Record" transition="push" ...> ... </slide>
</section>
<section name="Appendix">
  <slide name="Sources" no-footer> ... </slide>
</section>
```

- `<section>` goes directly inside `<deck>` and wraps one or more slides.
- It compiles to a native PowerPoint section. For `deck.html` the generated `presentation.xml` contains one `<p14:section>` entry each for `Opening`, `Flight` and `Appendix`.
- PowerPoint puts every slide in a section once a deck has any. A slide outside your sections goes into a section named `Default Section`, and each run of such slides gets its own. In `zoom-handoff.html`, the `Agenda` slide comes before the first `<section>`, so the compiled file starts with a `Default Section`.
- Section names are also Zoom targets (see [Zoom navigation](#zoom-navigation)), so keep them unique.

Sections organize a long deck for the people editing and presenting it. They have no effect on layout. The [edge cases](#edge-cases-and-important-considerations) compare the layout of a deck with and without sections.

## Headers, footers and slide numbers

From `deck.html`:

```html
<!-- Repeated on every slide unless the slide opts out. -->
<header>
  <row align="center">
    <caption color="muted">Artemis II, the first crew sent toward the Moon since 1972</caption>
  </row>
</header>
<footer>
  <row align="center">
    <caption color="muted">Figures from NASA mission updates, listed on the last slide</caption>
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

In `deck.html`, the `Title` slide uses `no-master`, the `Sources` slide uses `no-footer`, and the three slides between them show both. In the compiled file the `Title` and `Sources` slides have no slide-number field, the `Agenda` slide has one, and `Sources` still carries the header line.

**The footer follows the content. It is not pinned to the bottom.** A slide is a column, and the footer is its last child. On a short slide the footer therefore sits right under the content. The layout output (`presentlib inspect --layout`) of two one-line slides with the same footer and no slide padding shows this:

| Slide | Last element | Footer `y` |
|---|---|---|
| Content only | `<p>` | 20 pt |
| Content followed by `<spacer />` | `<spacer />` | 526 pt |

End slides with a `<spacer />`, or give the content `flex="1"`, so the footer sits at the bottom. In `deck.html`, the `Agenda`, `Trajectory` and `Record` slides give their main row `flex="1"`. The `Title` slide has no footer. A `<spacer />` in its text column pushes the photo credit to the bottom instead.

![Preview of the Artemis II agenda slide: three link cards on the left, a crew photo and the four crew names on the right, a header line on top and a footer reading Slide 2 of 5](../images/guide/06-structure-and-presentation/links-and-footer.png)

*The `Agenda` slide of `deck.html`: the header line on top, three link cards, and the footer with `Slide 2 of 5` at the bottom. This is a preview rendered by presentlib, not a PowerPoint screenshot.*

### Hidden slides and the first slide number

[`backup-slides.html`](../../examples/guide/06-structure-and-presentation/backup-slides.html) numbers its slides from 0 and keeps a backup slide out of the show:

```html
<deck title="Artemis II: re-entry and splashdown" author="presentlib examples" theme="default" size="16:9"
      transition="fade" start-slide-number="0">
```

```html
<slide name="Conversions" hidden>
```

- `start-slide-number="0"` makes the title slide 0, so the first content slide reads `Slide 1`. It changes the displayed numbers only. `#slide-N` links and Zoom targets still count slides from 1 in file order.
- A `hidden` slide stays in the file and keeps its number, but Slide Show steps over it. The `Re-entry` slide links to it with `<a href="#Conversions">`, so it is there for questions. `hidden="false"` keeps a slide in the show.
- Both settings survive `decompile`: the rebuilt deck has `<deck start-slide-number="0">` and `<slide hidden>`. `verify --native` compares them, and `--fail-on-loss` fails if either changes.

## Speaker notes

Two forms exist. Use whichever matches the notes you have. From `deck.html`:

```html
<!-- Short plain text: an attribute -->
<slide name="Agenda" notes="Each link jumps. The first two are slide jumps that work in Slide Show; the third opens NASA's mission page in a browser.">

<!-- Formatted text: a child element of the Title slide -->
<notes>
  <p>Open on the launch: <b>{{ A.launch.local }} on 1 April 2026</b>, from {{ A.launch.site }}.</p>
  <ul>
    <li>The crew named their Orion capsule <i>Integrity</i>.</li>
    <li>Every figure in the talk is listed with its NASA source on the last slide.</li>
  </ul>
</notes>
```

- A `<notes>` child can hold `<p>`, `<ul>`, `<ol>`, `<li>`, and the inline tags `b i u s code mark a`. They become formatted paragraphs and real bullets in the notes pane.
- Template expressions work in notes. The `Title` notes read "Open on the launch: **6:35 p.m. EDT on 1 April 2026**, from Launch Complex 39B, Kennedy Space Center."
- `notes="..."` on `<slide>` sets plain text. If both are present, the `<notes>` child overrides the attribute.
- In `deck.html`, four slides carry notes (`Title`, `Agenda`, `Trajectory` and `Record`), so the file contains four notes slides. `presentlib inspect --layout` shows the rich runs, including the bold launch time and the italic *Integrity* in the `Title` notes.

Speaker notes are also what Studio's Present view shows (see [Studio](#studio-inspect-and-present)).

## Links

The three link cards on the `Agenda` slide of `deck.html`:

```html
<h3><a href="#Trajectory">The flight</a></h3>
<h3><a href="#slide-4">The record</a></h3>
<h3><a href="{{ src('mission').url }}">NASA's mission page</a></h3>
```

| `href` | Result |
|---|---|
| `#Name` | Native slide jump to the slide with that `name` |
| `#slide-N` | Native slide jump to slide `N` (1-based) |
| anything else | An ordinary hyperlink |

`src('mission').url` comes from `artemis.js` and is the address of NASA's Artemis II mission page. In the compiled file, the two `#` links on the `Agenda` slide carry `ppaction://hlinksldjump` actions, and the external link is a normal hyperlink relationship. The `Trajectory` slide ends with `<a href="#Agenda">Back to the agenda</a>`, a third slide jump.

Use unique slide names so a name resolves to one slide. Use `#slide-N` when you want to link by position. It points to a different slide if you insert slides before it.

### Custom shows

A custom show is a named list of the deck's slides, in an order of its own, that PowerPoint plays as a separate show. One file then serves a short version and a full one. [`custom-show.html`](../../examples/guide/06-structure-and-presentation/custom-show.html) is a four-slide supplier briefing:

```html
<deck title="Supplier decision" theme="plex">
  <custom-show name="Executive" slides="Decision,Next steps" />
  <slide name="Menu" padding="48pt" gap="16pt">
    <h1>Supplier pilot briefing</h1>
    <p><a href="#show:Executive?return=true">Play the executive briefing and return here</a></p>
    <p><a href="#Analysis">Open the full-deck analysis</a></p>
  </slide>
  …
</deck>
```

- `<custom-show>` goes directly inside `<deck>`. `slides` lists slide names or 1-based slide numbers, in the order the show plays them. The Executive show plays Decision and then Next steps, although Next steps comes first in the file, and it leaves out Analysis. The deck itself is unchanged.
- `<a href="#show:Executive">` starts the show in Slide Show. `?return=true` comes back to the slide with the link when the show ends, PowerPoint's Show and Return setting. Without it, PowerPoint does not come back to the link's slide.
- An unknown slide in `slides`, a repeated show name, or a link to an unknown show fails the build. Decompile writes the show back with slide numbers.
- In PowerPoint, the show is listed under Slide Show > Custom Slide Show, where it can also be started or edited.
- Lint currently reports each `#show:` link as `slide link target "#show:Executive?return=true" was not found`, a warning, so `lint --strict` and `build --strict` fail on this example although the link is written correctly. Build it without `--strict` for now, and check the rest of the deck with lint.

## Transitions

A transition plays when you enter a slide. Set a default on `<deck>` and customize the destination slide. From `deck.html`, abridged:

```html
<deck title="Artemis II: four people around the Moon" ... transition="fade">
  ...
  <slide name="Title" no-master transition="none" layout="row" padding="0" gap="0">
  ...
  <slide name="Record" transition="push" transition-dir="left" transition-duration="700ms"
         notes="The push enters from the right. The record figure zooms in with the slide and plays a short chime.">
```

The `Title` slide enters with no effect. `Record` pushes in from the right over 700 ms, and the other three slides use the deck's fade, which lasts 500 ms when no duration is set. A slide can override just the duration to keep the inherited effect. When it names a new effect, that effect starts with its own defaults. Set `transition="none"` to clear the visual effect while keeping the advance settings.

| Attribute | Values | Notes |
|---|---|---|
| `transition` | See the [effect catalog](../transitions.md). Use `none` to clear the incoming effect. | On `<deck>` or `<slide>` |
| `transition-dir` | Direction where the effect supports it. | For example, Push, Wipe, Cover, and Uncover |
| `transition-option` | Effect-specific choice such as `words` or `through-black`. | See the effect catalog |
| `transition-duration` | Whole milliseconds or decimal seconds. | Exported as exact duration in current PowerPoint |
| `advance-on-click`, `advance-after` | Click advance and an optional timer such as `4s`. | Inherited independently of the effect. Use `advance-after="none"` to clear the timer. |
| `transition-sound` | A PCM WAV file such as `boarding.wav`. | Plays with the incoming slide's transition. See [Sound](#sound). |

### Kiosk mode and looping

A deck on a lobby screen runs by itself. [`kiosk-loop.html`](../../examples/guide/06-structure-and-presentation/kiosk-loop.html) shows two slides for five seconds each and starts again:

```html
<deck title="Pilot status display" kiosk="true" show-loop="true" advance-on-click="false" advance-after="5s">
```

- `kiosk="true"` makes PowerPoint present the file full screen in kiosk mode ("Browsed at a kiosk"), where clicks do not advance it, so every slide needs `advance-after`.
- `show-loop="true"` restarts the show after the last slide. Esc ends the show in either mode.
- Both settings are written to the file's Slide Show settings and survive decompile. Browser playback in Studio and the Playground does not apply kiosk mode or loop.
- `hidden` slides are skipped in the loop too (see [Hidden slides and the first slide number](#hidden-slides-and-the-first-slide-number)).

For Morph, give the matching objects the same `morph-id` on consecutive slides. Set `transition="morph"` and `transition-option="objects"`, `words` or `characters` on the destination. Each name must be unique within its slide. The [transition reference](../transitions.md) lists effects, options and browser playback behavior.

## Element animation

Object animations play within a slide. Apply a `pptx-` preset to a text box, shape or other native object. Add `group` to a container such as `<box>` to animate its background and contents as one object.

The `Crew checks` slide of the Playground's [shuttle rehearsal](../../playground/src/examples/shuttle-rehearsal/deck.html) builds its checklist one item per advance (abridged):

```html
<style>
  .checklist { animation: pptx-entrance-appear; animation-build: paragraph; }
</style>
...
<ul class="checklist" item-gap="12pt">
  <li>Confirm the West Pier boarding ramp is clear.</li>
  <li>Check the radio with the Market landing crew.</li>
  <li>Count passengers before releasing the line.</li>
</ul>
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

The `Trajectory` slide of `deck.html` styles its three cards, each a `<box ... group>`, with:

```css
/* Trajectory: one click starts the chain. */
#launch { animation: pptx-entrance-fade 350ms; animation-order: 1; }
#burn {
  animation: pptx-entrance-fly 450ms;
  animation-effect-direction: bottom;
  animation-trigger: after-previous;
  animation-order: 2;
}
#flyby {
  animation: pptx-entrance-zoom 350ms 300ms;
  animation-trigger: with-previous;
  animation-order: 3;
}
```

One advance fades in the launch card. The burn card flies in from the bottom when the fade ends. The far-side card starts zooming in 300 ms after the burn card starts.

```mermaid
sequenceDiagram
  participant P as Presenter
  participant C1 as Launch card
  participant C2 as Burn card
  participant C3 as Far-side card
  P->>C1: click, on-click
  C1-->>C2: after-previous, starts when the fade ends
  C2-->>C3: with-previous, starts 300 ms after the burn card starts
```

![Preview of the Trajectory slide: three cards for launch, the translunar injection burn and the far side, above a row of ten flight-day tiles with the key days in dark blue](../images/guide/06-structure-and-presentation/animated-cards.png)

*The static `Trajectory` preview shows all three cards and the ten flight days. Open Present to see the cards arrive in order.*

Use `animate-sequence` when individual effects need their own settings or when you generate steps from deck data. It accepts a JSON array and takes precedence over CSS on that object. See the [animation reference](../animations.md) for motion paths, chart and SmartArt builds, and the JavaScript timeline example.

### Script the timing with presentlib.motion

`presentlib.motion` is a set of deck-script helpers that write `animate-sequence` steps for you. Every step runs With Previous at a delay counted from the start of its slide, so a slide's automatic effects form one timeline and `end()` can tell you how long the slide needs.

[`motion-deck.html`](../../examples/guide/06-structure-and-presentation/motion-deck.html) is a self-running deck of three slides: Orion's free-return path, the ten flight days, and the four minutes under parachutes. The second slide's script:

```js
// Slide 2: the ten flight days in order, with the key days pulsing as they arrive.
const days = A.flightDays.map((d, i) => {
  const at = 500 + i * 450;
  return Object.assign({}, d, { seq: seq(enter(at, "fade", 300), d.key && emphasis("pulse", at + 300, 500)) });
});
const elapsed = enter(end(days.map((d) => d.seq)) + 300, "zoom", 450, { sound: "audio/ping.wav" });
const daysMs = end(elapsed) + HOLD;
```

And the slide that uses it:

```html
<slide name="Flight days" advance-after="{{ daysMs }}ms">
  <h1>Ten flight days, from launch on 1 April to splashdown on 10 April</h1>
  <grid columns="5" gap="10pt" flex="1">
    <column p-for="d in days" class="{{ d.key ? 'day key' : 'day' }}" animate-sequence="{{ d.seq }}" group>
      <p class="dayno">Flight day {{ d.day }}</p>
      <p size="24pt" weight="bold">{{ d.date }}</p>
      <spacer />
      <p size="13pt">{{ d.event }}</p>
    </column>
  </grid>
  <row gap="28pt" align="end">
    <column gap="2pt" animate-sequence="{{ elapsed }}" group>
      <p class="stat" size="36pt" color="primary">{{ fig.met }}</p>
      <p class="label">from liftoff at {{ A.launch.local }} to splashdown at {{ A.splashdown.local }}</p>
    </column>
    <p class="label" flex="1">About four days out and four days back, with flight day 6 for the far side. Dark tiles mark the days of launch, the translunar injection burn, the flyby and splashdown.</p>
  </row>
  <notes>The tiles arrive one per 450 ms. The elapsed time zooms in last, with a chime.</notes>
</slide>
```

- `enter(at, kind, duration)` and `emphasis(kind, at, duration)` each return one step. `enter(500, "fade", 300)` fades the tile in over 300 ms, starting 500 ms into the slide.
- `seq()` joins steps and skips falsy items, so `d.key && emphasis("pulse", ...)` adds a pulse to the four key days only.
- `end()` returns the time the last step finishes. The deck sets each slide's `advance-after` to `end()` plus a 1.5 s hold. The compiled timers are 11.8 s, 7.6 s and 8.65 s, and the deck also sets `advance-on-click="false"` so it runs on its own. `presentlib lint --strict` warns when an effect outlasts its slide's timer.
- The last argument adds fields to the step. `{ sound: "audio/ping.wav" }` plays the chime as the elapsed time zooms in. `harbor.html` below uses the same argument for `order` and `trigger`.

The other two slides move objects. On `Free return`, `along()` flies a dot through the same points that the slide draws as a dotted path:

```js
const orion = along(FLY_AT, FLY_MS, route);
```

```html
<shape kind="ellipse" x="{{ route[0][0] - 7 }}pt" y="{{ route[0][1] - 7 }}pt" width="14pt" height="14pt" fill="primary"
       animate-sequence="{{ orion }}" aria-label="Orion" />
```

A motion path is measured from the object's position on the slide, so the dot is centred on the first route point. A second path on the same object starts from that position again, not from where the first path ended. Give each path the whole route from the object's position. The labels fade in as Orion passes them: the deck script measures the distance along the curve to each label's point. On `Descent`, `glide()` slides the capsule along a time axis, and `kenburns()` grows the parachute photo slowly to 106%.

![Preview of the Free return slide: Earth on the left, the Moon on the right, a dotted figure-eight path between them, four dated labels and the 406,771 km record](../images/guide/06-structure-and-presentation/motion-free-return.png)

*The static preview of `Free return` shows the slide after its effects: every label, with Orion at its starting point by Earth. In Present, Orion flies the dotted path in nine seconds.*

[`examples/animations/harbor.html`](../../examples/animations/harbor.html) mixes the helpers with CSS presets and clicks. Its first slide interleaves steps from two objects with `order`, and its second starts a motion path when the presenter clicks the Dispatch button:

```js
const heading = seq(
  enter(0, "fade", 350, { order: 1 }),
  emphasis("spin", 1400, 700, { order: 3, options: { amount: 12 } }),
);
const landing = enter(700, "zoom", 400, { order: 2 });
```

```js
const run = along(0, 2400, channel, { trigger: "click(#dispatch)" });
```

The [motion helpers reference](../js-templates.md#motion-helpers) lists every helper, including `leave`, `life`, `loop` and the caption `track`.

## Rehearse animations and transitions

Open **Harbor shuttle rehearsal** from the Playground examples menu and select **Present**, or run the same [deck source](../../playground/src/examples/shuttle-rehearsal/deck.html) in Studio from the repository root.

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

Static previews show every object by default. Add `--initial-preview` to `build` to leave out objects whose first visibility effect is an entrance, so the SVG, PNG or PDF shows each slide as it opens. `presentlib lint` warns when a slide's automatic effects run past its `advance-after` timer, because the timer advances the slide and cuts them off.

## Motion storytelling patterns

The Playground's **Motion** category has four examples: **Harbor shuttle rehearsal**, **Interactive 5-tab deck**, **Escape Velocity: a self-running film** and **presentlib: the launch film**. Open one and select **Present** to rehearse it. The launch film is also in [`examples/transitions/presentlib-trailer/`](../../examples/transitions/presentlib-trailer/deck.html), with its built deck and movie export. The annual results review below is a cookbook example and is not in the Playground.

### Interactive tab navigation

Build the tabs as an accordion of panels. Each panel's background, bar and number keep the same `morph-id` on every slide, and only the choice of open panel changes from slide to slide. The open panel takes the class `open` and the remaining width. A transparent `.hit` shape covers each closed panel, inside a link to the slide that opens it. From the [Interactive 5-tab deck](../../playground/src/examples/morph-tabs/deck.html), abridged:

```html
<box class="panel p2">
  <shape class="bg" morph-id="panel-2" />
  <shape class="bar" morph-id="bar-2" />
  <p class="num" morph-id="num-2">02</p>
  ...
  <a href="#tab-2"><shape class="hit" /></a>
</box>
```

```css
.panel { position: relative; width: 72pt; height: 540pt; }
.panel.open { flex: 1; }
.panel .hit { position: absolute; left: 0; top: 0; width: 72pt; height: 540pt; background: transparent; }
```

Click any tab in Playground fullscreen, Studio Presenter, or PowerPoint Slide Show. The destination slide supplies the transition. The first time the deck opens, Structure appears immediately. Returning to it from another tab plays its Morph transition.

### Persistent category blocks

Give each data category one shape with a stable `morph-id`, and reuse that shape wherever the category appears. In the **Annual results review** ([cookbook scenario 1](10-cookbook.md#scenario-1-annual-results-review-from-published-statements)), the iPhone block is a segment of the proportional cover bar, the first node of the income flow, the header band of its product column and its FY2026 segment of the stacked trend chart. Morph resizes the same shape between those roles, so each colour keeps its meaning from slide to slide. Everything else enters after the Morph.

The deck script derives each `morph-id` from the category name, such as `cat-iphone`, so the ID follows the category and not its rank. Every slide places the blocks with `p-for`. The cover bar and the product column headers:

```html
<shape p-for="b in coverBar()" class="cat" morph-id="{{ b.c.morph }}" x="{{ b.x }}pt" y="376pt" width="{{ b.w }}pt" height="56pt" fill="{{ b.c.color }}" decorative />
<shape p-for="col in productColumns()" class="cat" morph-id="{{ col.c.morph }}" x="{{ col.x }}pt" y="88pt" width="168pt" height="26pt" fill="{{ col.c.color }}" decorative />
```

[Annual results review](../../examples/guide/10-cookbook/annual-review/deck.html). A deck script computes every figure, and every block position, from the published statements.

### Film grammar

A self-running film chains automatic scenes. Letterbox bars Morph open and closed, captions fade in and out on one subtitle track, labels arrive while the narration names them, and a few persistent shapes are recast in every scene. The [motion design patterns](../animations.md#motion-design-patterns) in the animation reference describe each device with the CSS and markup of the Playground's Escape Velocity film. The [launch film](../../examples/transitions/presentlib-trailer/deck.html) and the 33-scene film in [chapter 10](10-cookbook.md#scenario-2-self-running-cinematic-film) draw on them.

### Generating Morph decks from data

A deck script can compute names and styles from each data row. Use `p-for` to fill the same slide template with every state. In the cookbook's climate explorer, one slide repeats per view, and on each slide every indicator's panel repeats with its `morph-id` built from the row. Edits to the rows then update every view and slide together. From the [cookbook deck](../../examples/guide/10-cookbook/morph-tabs/deck.html), abridged:

```html
<slide p-for="(view, active) in VIEWS" name="{{ view.slug }}"
       transition="morph" transition-option="objects" transition-duration="700ms">
  ...
  <row class="accordion">
    <column p-for="(p, i) in PANELS"
            class="{{ active === 0 ? 'panel card' : (i + 1 === active ? 'panel open' : 'panel') }}">
      <shape class="bg" morph-id="panel-{{ p.id }}" decorative />
      <p class="name" morph-id="name-{{ p.id }}">{{ p.tab }}</p>
      ...
      <a p-if="i + 1 !== active" href="#{{ p.slug }}" title="Open {{ p.tab }}"><shape class="hit" decorative /></a>
      ...
    </column>
  </row>
</slide>
```

Run the generated deck in the CLI or Studio, where the build-time script can read its data files. [Chapter 10, Scenario 9](10-cookbook.md#scenario-9-kiosk-explorer-for-public-climate-records) builds the whole deck.

| Guardrail | What to check |
|---|---|
| Timing | Start with 650–850 ms for Morph or Push. Rehearse consecutive slides before settling on a duration. |
| In-bounds staging | Keep the whole object within the slide in every state, including when it is dimmed. Run `lint --strict` after changing coordinates. |
| Morph names | Reuse a `morph-id` across slides and use it only once on each slide. |
| Playback fidelity | Studio and Playground recreate PowerPoint effects in the browser. Inspect the exported deck in PowerPoint Slide Show for native rendering and pacing. |

## Sound

A deck can play three kinds of sound. Each is exported as editable PowerPoint audio and plays in Studio Presenter and Playground fullscreen.

| Setting | Set it on | Plays |
|---|---|---|
| `transition-sound` | A slide, as an attribute or in CSS | A PCM WAV cue with the slide's incoming transition |
| `animation-sound` | An animated object in CSS, or `sound` on an `animate-sequence` step | A PCM WAV cue when the effect starts, after its trigger and delay |
| `background-audio`, `background-audio-slides`, `background-audio-loop` | A slide, as attributes or in CSS | MP3, PCM WAV or AAC M4A music from that slide across a range of slides |

The [West Pier rehearsal](../../examples/animations/audio/deck.html) uses all three:

```css
slide.opening {
  background-audio: url("harbor-loop.mp3");
  background-audio-slides: 2;
  background-audio-loop: true;
}
slide.boarding { transition-sound: url("boarding.wav"); }
.status.open {
  animation: pptx-entrance-fade 350ms 650ms;
  animation-trigger: with-previous;
  animation-sound: url("gate.wav");
}
```

- `background-audio-slides` counts the declaring slide and defaults to 1. Use `end` to play through the last slide. Looping defaults to `false`. A slideshow that starts inside a range plays the music only if the current slide declares the track.
- A list of `animation-sound` values cycles across the CSS effects, and `none` keeps a step silent. A step plays its cue once, even when its visual motion repeats.
- In the PowerPoint editor the music is an editable audio object, and its icon is hidden during Slide Show. The transition cue is on the **Transitions** tab.
- On PowerPoint for Mac, Slide Show plays the transition cue, but an MP4 export omits it while keeping the animation cues and the background music. For a deck that will become a video, put the cue on an `animation-sound` of an entrance that starts `with-previous` on the incoming slide, or mix it into the movie after export ([Put the cue back in the MP4](../transitions.md#put-the-cue-back-in-the-mp4)).

The `Record` slide of `deck.html` takes the first route. Its chime rides on the record figure's entrance, which starts as the slide opens:

```css
/* Record: the cue rides on an entrance that starts with the slide, so an MP4 export keeps it. */
.record {
  animation: pptx-entrance-zoom 400ms 250ms;
  animation-trigger: with-previous;
  animation-sound: url("audio/ping.wav");
}
```

The compiled slide plays `ping.wav` from the timing tree of that entrance. `motion-deck.html` sets the same cue with `{ sound: "audio/ping.wav" }` on a `presentlib.motion` step.

The [transition reference](../transitions.md#transition-sounds-and-background-music) and the [animation reference](../animations.md#animation-sounds) cover the settings in full.

### Turn a deck into a video

A deck that runs on its own can be exported as a movie.

- Give every slide an `advance-after` timer, so the deck runs without clicks. The timer starts after the incoming transition, so set it to the full length of the slide's automatic effects. `presentlib lint` warns when an effect outlasts it.
- A video that plays on click stays on its poster in the exported movie. To play it in the movie, set `autoplay` on the `<video>` and give the slide an `advance-after` at least as long as the clip.
- Export the built deck with PowerPoint's movie export.
- Measure times in the exported movie rather than summing the authored timers. The export runs on a frame clock of about 33 ms, and transitions, delays and advance timers each round up to whole frames. The Escape Velocity film's [`tools/timeline.py`](../../examples/guide/10-cookbook/escape-velocity/tools/timeline.py) models this clock.
- PowerPoint's movie export fails on a presentation with more than 100 sounds, counting each background track as one. Mix repeated cues into a slide range's background track to stay under the limit.
- To narrate a video without putting audio in the deck, keep the deck silent, export it, and mix the narration or cues into the movie with ffmpeg at the measured times. Copy the video stream and encode only the audio. The [transition cue recipe](../transitions.md#put-the-cue-back-in-the-mp4) shows the ffmpeg command for a movie that already has an audio track.

`motion-deck.html` is ready for this: every slide has an `advance-after` timer computed with `end()`, and its one sound is an animation cue. The [Escape Velocity film](10-cookbook.md#scenario-2-self-running-cinematic-film) in chapter 10 keeps all its sound in the deck. It mixes the narration and the repeated effects into background tracks that each span a run of one to five slides, which keeps it under the sound limit.

## Zoom navigation

A Zoom is a native PowerPoint object that shows a thumbnail and jumps to a slide or section. It suits a visual agenda, a training deck where the audience chooses the order, or a hub-and-spoke deck.

[`zoom-handoff.html`](../../examples/guide/06-structure-and-presentation/zoom-handoff.html) covers the last hours of Artemis II: entry, the descent under parachutes, the recovery at sea and the crew's return to Houston. It opens with an agenda that offers all three kinds of Zoom, followed by four sections. The Zoom objects on its `Agenda` slide, abridged:

```html
<zoom type="summary" width="640pt" height="180pt">
  <zoom target="section:Entry" />
  <zoom target="section:Descent" />
</zoom>
...
<zoom type="section" target="Recovery" width="278pt" height="156pt" />
...
<zoom type="section" target="Home" width="278pt" height="156pt" />
...
<zoom target="Blackout" width="278pt" height="156pt" no-return-to-zoom />
```

| Zoom | Markup | What it does |
|---|---|---|
| Summary | `<zoom type="summary">` with child `<zoom target="section:Name" />` entries | One object that shows a thumbnail for each listed section |
| Section | `<zoom type="section" target="Name">` | Opens the first slide of the section |
| Slide | `<zoom target="Name">` (a slide name or 1-based slide number) | Opens that slide directly |

Rules:

- A Summary Zoom is explicit. It lists the sections you give it and does not add every section implicitly.
- Targets must resolve to exactly one existing slide or section. Use unique names.
- Zoom returns to its parent by default. `no-return-to-zoom` turns that off. In the compiled `Agenda` slide, the Summary Zoom's two entries and both Section Zooms return to the parent (`returnToParent="1"`), and the Slide Zoom with `no-return-to-zoom` does not (`returnToParent="0"`).
- Use `no-return-to-zoom` when playback should continue from the target. After `Blackout`, the deck plays on into `Parachutes`.
- The PPTX uses Microsoft's Zoom extensions with a linked-picture fallback. Zoom navigation and Return to Zoom work in PowerPoint Slide Show mode.

For a simple text jump that does not need thumbnails, use a plain link. The agenda's last line ends with `<a href="#Parachutes">open the parachute descent</a>`.

```mermaid
flowchart TD
  Agenda[Agenda slide]
  Agenda --> Sum[Summary Zoom]
  Agenda --> RecZ[Section Zoom: Recovery]
  Agenda --> HomeZ[Section Zoom: Home]
  Agenda --> SlideZ[Slide Zoom: Blackout, no-return-to-zoom]
  Sum --> Entry[Section Entry: Separation, Blackout]
  Sum --> Descent[Section Descent: Parachutes]
  RecZ --> Rec[Section Recovery: Handover]
  HomeZ --> Home[Section Home: Back in Houston]
  SlideZ --> Black[Blackout, then on to Parachutes]
  Entry --> Back[Return to Agenda by default]
  Descent --> Back
  Rec --> Back
  Home --> Back
```

![Preview of the zoom agenda: a wide Summary Zoom showing the Entry and Descent slides, and below it three thumbnails for the recovery at sea, the crew in Houston and the blackout slide, each with a caption](../images/guide/06-structure-and-presentation/zoom-agenda.png)

*The `Agenda` slide of `zoom-handoff.html`. In the preview each Zoom is a thumbnail of its target. Click a thumbnail in PowerPoint Slide Show to jump. This is a preview rendered by presentlib, not a PowerPoint screenshot.*

The deck also contains a flowchart `<diagram>` and notes. Move a flowchart node in PowerPoint to see the attached connectors follow it. See [chapter 3](03-content.md) for diagrams.

## Studio: Inspect and Present

`presentlib dev` starts Studio, a live preview that rebuilds when files change.

```bash
presentlib dev examples/guide/06-structure-and-presentation/deck.html
```

By default, Studio listens on `http://127.0.0.1:3030`. Use `-p`/`--port` to change the port. It watches the deck's directory for changes to `.html`, `.htm`, `.css`, `.pcss`, `.js`, `.json` and `.csv` files, images and diagram sources, and a rebuild error appears in Studio. Stop it with Ctrl+C.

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

[`flat-deck.html`](../../examples/guide/06-structure-and-presentation/flat-deck.html) is a four-slide Artemis II briefing with no structure. Abridged:

```html
<deck title="Artemis II briefing">
  <slide name="Overview"> ... </slide>
  <slide name="Crew"> ... </slide>
  <slide name="Rocket"> ... </slide>
  <slide name="Splashdown"> ... </slide>
</deck>
```

[`navigation-deck.html`](../../examples/guide/06-structure-and-presentation/navigation-deck.html) is the same content with structure added. Abridged:

```html
<deck title="Artemis II briefing">
  <footer> ... <slide-number /> / <slide-count /> ... </footer>
  <section name="Start">
    <slide name="Overview" notes="Introduce the three parts and jump to any of them from here.">
      ...
      <li><a href="#Crew">Crew: who flew, and what they had flown before</a></li>
      <li><a href="#Rocket">Rocket: SLS, by the numbers</a></li>
      <li><a href="#slide-4">Return: splashdown and recovery</a></li>
      ...
    </slide>
  </section>
  <section name="Mission"> <slide name="Crew"> ... </slide> <slide name="Rocket"> ... </slide> </section>
  <section name="Return"> <slide name="Splashdown"> ... <a href="#Overview">Back to the start</a> </slide> </section>
</deck>
```

| | Flat deck | Navigable deck |
|---|---|---|
| Native sections in the `.pptx` | none | `Start`, `Mission`, `Return` |
| Jump to a slide | Step through the slides | Click a link (native slide jump) |
| Slide numbers | none | Live `n / total` field in the footer |
| Speaker notes | none | On the first slide |

Apart from the comment at the top, the structure adds 17 lines, three of them blank, and changes four. It needs no layout work. Both versions share [`briefing.css`](../../examples/guide/06-structure-and-presentation/briefing.css) and pass `lint --strict` and `build --strict`.

![Preview of the navigable Artemis II briefing: a lead paragraph, three linked list items and four figure cards beside a photo of Earth setting behind the Moon, with a footer reading 1 / 4](../images/guide/06-structure-and-presentation/navigation-deck.png)

*The first slide of `navigation-deck.html`: each list item is a native slide jump, and the footer shows `1 / 4`. This is a preview rendered by presentlib, not a PowerPoint screenshot.*

## Edge cases and important considerations

**Sections do not affect layout.** `deck.html` and a copy with every `<section>` line removed have identical slide layout output. The only differences in the `inspect --layout` JSON are the `sections` list (three entries versus none) and source line numbers in the nodes, which shift when lines are removed. The compiled `presentation.xml` has `<p14:sectionLst>` in the first file and none in the second.

**A Zoom target that does not exist fails the build.** A misspelt slide target in `zoom-handoff.html` (`Blackot` instead of `Blackout`) gives:

```text
error: invalid Zoom markup: slide target "Blackot" was not found
```

A Section Zoom with a missing target (`Nope`) gives `section target "Nope" was not found`, and a Summary Zoom entry `section:Nope` gives `section target "section:Nope" was not found`. Both `lint` and `build` report the invalid target and exit with status 1.

**Lint reports a link to a missing slide.** `<a href="#Missing">` and `<a href="#slide-99">` give `warning [slide 1 (3:21)]: slide link target "#Missing" was not found` and the same for `#slide-99`, so `lint --strict` exits with status 1. They compile to underlined text with no hyperlink and no slide jump. Only a link to an existing slide produces `ppaction://hlinksldjump`. Check that every `#` link works in Slide Show mode, and keep slide names unique and stable.

**`<style>` belongs on the deck.** A `<style>` inside a `<slide>` is ignored. With `h1 { color: red; }` inside the slide, the compiled slide keeps the default text colour (`161616`). The same rule at deck level produces the red colour (`FA4D56`). `build` and `lint` both print an advisory, `advisory [slide 1 (3:5)]: <style> inside <slide> is ignored. Move it to deck level.`, and still exit 0, even with `--strict`. A `<script>` inside a `<slide>` still runs, but as a deck script, so its variables reach every slide. It prints `<script> inside <slide> has no slide scope. Move it to deck level.` Put every `<style>`, `<script>` and `<link rel="stylesheet">` directly inside `<deck>`.

**Unknown transition names produce a warning.** `transition="swirly"` gives `Unknown slide transition 'swirly'.` Plain `build` writes the file anyway; `lint --strict` and `build --strict` exit with status 1. Check the [effect catalog](../transitions.md) for the supported names.

**Header and footer take space.** They are part of the slide column, so a tall body leaves less room between them. Use `no-header`, `no-footer` or `no-master` on slides that need the full page.

**Explicit animation order.** Give each effect a unique `animation-order` in CSS or `order` in `animate-sequence` when the order matters. Effects with explicit values run first, in ascending order. Effects without a value follow in document order. On the first slide of `harbor.html`, the CSS status step has no order, so it plays after the three ordered steps.

**Slide layouts and corporate templates.** A deck-level `<layout>` with `<slot />` and the `layout` attribute on a slide are covered in [chapter 7](07-templates-and-reuse.md).

## Running the examples

Run these from the repository root. Each example except `custom-show.html` passes `lint --strict --accessibility --typography` and `build --strict`. `OUT` can be any folder outside the repository. `build` creates it.

```bash
OUT=~/presentlib-out/chapter-6
cd examples/guide/06-structure-and-presentation

presentlib lint deck.html --strict --accessibility --typography
presentlib build deck.html --strict -o "$OUT/structure.pptx" --svg "$OUT/structure-svg"

presentlib lint zoom-handoff.html --strict --accessibility --typography
presentlib build zoom-handoff.html --strict -o "$OUT/zoom.pptx" --svg "$OUT/zoom-svg"

presentlib lint backup-slides.html --strict --accessibility --typography
presentlib build backup-slides.html --strict -o "$OUT/backup-slides.pptx"

presentlib lint kiosk-loop.html --strict --accessibility --typography
presentlib build kiosk-loop.html --strict -o "$OUT/kiosk-loop.pptx"

# Not --strict: lint reports the #show: link as a missing slide (see Custom shows).
presentlib build custom-show.html -o "$OUT/custom-show.pptx"

presentlib lint motion-deck.html --strict --accessibility --typography
presentlib build motion-deck.html --strict -o "$OUT/motion.pptx"

presentlib build flat-deck.html --strict -o "$OUT/flat.pptx"
presentlib build navigation-deck.html --strict -o "$OUT/navigation.pptx"
```

Add `--show-boxes` with `--svg` to draw the layout boxes. Open the `.pptx` in PowerPoint Slide Show mode to test links, Zoom, transitions and animation. Studio Presenter and Playground fullscreen also play transitions and object animations.

## See also

- [HTML reference: document structure](../html-reference.md#document-structure), including [`<zoom>`](../html-reference.md#zoom), [`<deck>`](../html-reference.md#deck), [`<slide>`](../html-reference.md#slide), [`<section>`](../html-reference.md#section), [`<custom-show>`](../html-reference.md#custom-show) and [attributes on every element](../html-reference.md#attributes-on-every-element)
- [API reference: `dev`](../api-reference.md#dev-input) and [diagnostics](../api-reference.md#diagnostics)
- [CSS reference](../css-reference.md) for deck-level styles
- [Slide transition reference](../transitions.md) and [object animation reference](../animations.md)
- [JS and templates](../js-templates.md) for generating repeated slides and sections, and its [motion helpers](../js-templates.md#motion-helpers)
- [Sources for the Artemis II examples](../../examples/guide/06-structure-and-presentation/SOURCES.md)
- Previous: [5. Data-driven decks](05-data-driven-decks.md)
- Next: [7. Templates and reuse](07-templates-and-reuse.md)
