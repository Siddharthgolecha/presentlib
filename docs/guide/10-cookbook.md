# 10. Cookbook

The earlier chapters teach one feature family at a time. This chapter combines them into ten complete decks you can copy and adapt.

| I need to... | Scenario | Chapters combined |
|---|---|---|
| Present a company's published results with dense infographics | [Annual results review from published statements](#scenario-1-annual-results-review-from-published-statements) | [04](04-data-visualization.md), [05](05-data-driven-decks.md), [02](02-layout-and-styling.md), [06](06-structure-and-presentation.md) |
| Play a long, sourced story on its own, like a film | [Self-running cinematic film](#scenario-2-self-running-cinematic-film) | [02](02-layout-and-styling.md), [03](03-content.md), [05](05-data-driven-decks.md), [06](06-structure-and-presentation.md) |
| Teach an algorithm step by step, with every number computed as the deck builds | [Quantum algorithm walkthrough, simulated as the deck builds](#scenario-3-quantum-algorithm-walkthrough-simulated-as-the-deck-builds) | [03](03-content.md), [04](04-data-visualization.md), [05](05-data-driven-decks.md), [06](06-structure-and-presentation.md) |
| Give a research talk whose numbers are recomputed from open data and checked against the papers | [Research talk on quantum error correction below threshold](#scenario-4-research-talk-on-quantum-error-correction-below-threshold) | [04](04-data-visualization.md), [05](05-data-driven-decks.md), [03](03-content.md), [06](06-structure-and-presentation.md) |
| Explain how a system works to engineers, with its own numbers | [Engineering conference talk from the repository](#scenario-5-engineering-conference-talk-from-the-repository) | [03](03-content.md), [04](04-data-visualization.md), [05](05-data-driven-decks.md), [06](06-structure-and-presentation.md) |
| Build the same deck in several languages, including a right-to-left one, in CI | [Child survival report in English, French and Arabic from one source](#scenario-6-child-survival-report-in-english-french-and-arabic-from-one-source) | [05](05-data-driven-decks.md), [03](03-content.md), [08](08-integration.md), [09](09-quality-and-pitfalls.md) |
| Refresh a recurring report from open data | [Transit ridership report from open data](#scenario-7-transit-ridership-report-from-open-data) | [05](05-data-driven-decks.md), [04](04-data-visualization.md), [06](06-structure-and-presentation.md), [02](02-layout-and-styling.md) |
| Ship one deck under more than one brand template | [Board pack on two brand templates](#scenario-8-board-pack-on-two-brand-templates) | [07](07-templates-and-reuse.md), [04](04-data-visualization.md), [05](05-data-driven-decks.md) |
| Run a touch-screen explorer of public data with no presenter | [Kiosk explorer for public climate records](#scenario-9-kiosk-explorer-for-public-climate-records) | [02](02-layout-and-styling.md), [04](04-data-visualization.md), [05](05-data-driven-decks.md), [06](06-structure-and-presentation.md) |
| Ask for a decision on a CI change, from the repository's own run history | [Decision brief for a CI pilot](#scenario-10-decision-brief-for-a-ci-pilot) | [04](04-data-visualization.md), [05](05-data-driven-decks.md), [06](06-structure-and-presentation.md) |

Every scenario folder is self-contained. It reads no files outside its folder, so you can copy a folder out of the repository and build it. The branded deck keeps identical copies of chapter 7's template source and data, and the two quantum talks keep identical copies of the circuit component in [`quantum-circuit/`](../../examples/guide/10-cookbook/quantum-circuit/README.md). CI checks that the copies still match. All commands below run from the repository root with `presentlib` on `PATH`.

```mermaid
flowchart LR
  subgraph S1[Scenario 1: Annual results review]
    N1a[Statement lines in JSON] --> N1b[script reconciles and derives figures] --> N1c[Flows, map, charts and table]
  end
  subgraph S2[Scenario 2: Self-running film]
    N2a[Narration and facts in JSON] --> N2b[reading time sets every cue] --> N2c[Scenes that advance on their own]
  end
  subgraph S3[Scenario 3: Quantum algorithm walkthrough]
    N3a[Circuits as JSON] --> N3b[state-vector simulation in the deck script] --> N3c[Circuits, Dirac states and probability charts]
  end
  subgraph S4[Scenario 4: QEC research talk]
    N4a[Zenodo decoder predictions in JSON] --> N4b[script fits Lambda and checks the papers] --> N4c[Log charts, circuits, equations and references]
  end
  subgraph S5[Scenario 5: Conference talk]
    N5a[Crate graph, builds, CI and releases in JSON] --> N5b[script checks layers and derives figures] --> N5c[Morph code walk, diagrams and a video demo]
  end
  subgraph S6[Scenario 6: Multilingual report]
    N6a[wdi.json and three locale files] --> N6b[script checks translations, reconciles and formats] --> N6c[English, French and Arabic decks from CI]
  end
  subgraph S7[Scenario 7: Ridership report]
    N7a[journeys.csv from fetch_data.py] --> N7b[script reconciles and derives figures] --> N7c[Baseline, small multiples, table and exceptions]
  end
  subgraph S8[Scenario 8: Board pack on two brands]
    N8a[template-source.html and a brand stylesheet] --> N8b[One template per brand] --> N8c[One deck built against each]
  end
  subgraph S9[Scenario 9: Kiosk explorer]
    N9a[Public climate data and tabs.json] --> N9b[script checks and derives figures] --> N9c[Linked slides with Morph]
  end
  subgraph S10[Scenario 10: Decision brief]
    N10a[Actions run history in JSON] --> N10b[script reconciles, traces and projects] --> N10c[Pilot or keep the workflows]
  end
```

## Scenario 1: Annual results review from published statements

**Problem.** A results review puts a hundred or more figures on ten slides: shares, margins, growth rates, per-dollar splits and a balance sheet. Every one must match the filing. Typed by hand, the figures drift apart from the charts and from each other, and next year's review starts from scratch.

**Files.** In [`annual-review/`](../../examples/guide/10-cookbook/annual-review/deck.html):

| File | Role |
|---|---|
| [`deck.html`](../../examples/guide/10-cookbook/annual-review/deck.html) | One template per slide. It reads names from `review.js` and has no arithmetic of its own. |
| [`data/statements.json`](../../examples/guide/10-cookbook/annual-review/data/statements.json) | Apple's reported statement lines for FY2023 to FY2026 in $ millions, with their sources. |
| [`data/segment-map.json`](../../examples/guide/10-cookbook/annual-review/data/segment-map.json) | Land cells for each reportable segment on a 3° grid. |
| [`review.js`](../../examples/guide/10-cookbook/annual-review/review.js) | Reconciliation checks, derived figures, the nodes and links of the two flows, the geometry of the map, waffles and bars, and every slide's motion timeline. |
| [`fonts/`](../../examples/guide/10-cookbook/annual-review/fonts/OFL.txt) | Latin subsets of Inter and Inter Display, under the SIL Open Font License. The build embeds them in the `.pptx`. |
| [`tools/segment-map.py`](../../examples/guide/10-cookbook/annual-review/tools/segment-map.py) | Rebuilds the map cells from Natural Earth country outlines. |
| [`deck.pptx`](../../examples/guide/10-cookbook/annual-review/deck.pptx) | The built review, ready to open in PowerPoint. |

```sh
presentlib lint  examples/guide/10-cookbook/annual-review/deck.html --strict --accessibility --typography
presentlib build examples/guide/10-cookbook/annual-review/deck.html --strict \
  -o examples/guide/10-cookbook/annual-review/deck.pptx
presentlib verify --native examples/guide/10-cookbook/annual-review/deck.html -o /tmp/annual-review-verify
presentlib dev examples/guide/10-cookbook/annual-review/deck.html
```

To export the review as a video file, see [Turn a deck into a video](06-structure-and-presentation.md#turn-a-deck-into-a-video) in chapter 6. The review's narrated video keeps the deck silent: its narration, captions and effects are made by the tools in [`video/`](../../examples/guide/10-cookbook/annual-review/video/README.md), and mixed into PowerPoint's export afterwards.

**Features combined.**

- **Data** ([chapter 5](05-data-driven-decks.md)): `loadJSON` reads the statements, and `p-for` repeats each chart, label, bar and table row.
- **Charts and tables** ([chapter 4](04-data-visualization.md)): native column and stacked charts with `format="0.0"` labels and fixed axis ranges, a table with sparklines in its cells, and inline SVG for the flows, the map and the waffles.
- **Layout and motion** ([chapter 2](02-layout-and-styling.md), [chapter 6](06-structure-and-presentation.md)): absolute positions on a 32 pt margin grid, Morph between slides, and `presentlib.motion` timelines for the opening zoom, the flows, the trend, the map, the bars and the close.
- **Fonts** ([chapter 3](03-content.md)): `@font-face` rules that point at the files in `fonts/`, so PowerPoint shows Inter without it being installed.

### The core: reconcile, then derive

`review.js` checks the statements before it computes anything. The categories and the segments must each sum to net sales. Net sales less cost of sales must equal gross margin, and the cash flow must run from net income to the change in cash. Assets must equal liabilities plus equity. A figure typed wrong stops the build:

```js
ST.years.forEach((y, i) => {
  check(sum(ST.categories.map((c) => c.sales[i])) === I.netSales[i], y + " categories sum to net sales");
});
```

```text
data/statements.json does not reconcile: FY2026 categories sum to net sales
```

Every number on the slides is then derived from those lines. The templates only place them:

```html
<h1 class="t" morph-id="title">How ${{ bn(T[3]) }}B of sales became ${{ bn(I.netIncome[3]) }}B of net income</h1>
<chart p-for="col in productColumns()" class="mini" x="{{ col.x }}pt" y="194pt" width="168pt" height="118pt" kind="column" categories="{{ YRS }}"
       gap-width="45" show-legend="false" alt="{{ col.alt }}" animate-sequence="{{ col.seq.chart }}">
  <series name="{{ col.c.name }}" color="{{ col.c.color }}" values="{{ col.c.values }}" format="0.0" show-values="true" />
  <axis pos="left" visible="false" gridlines="false" min="0" max="{{ col.top }}" />
</chart>
```

![Preview of the income flow slide: five product categories flow into products and services, net sales, gross margin, operating income and net income](../images/guide/10-cookbook/annual-income.png)

![Preview of the regions slide: a cell map of Apple's five segments shaded by growth, a to-scale bar of segment sales, and growth rankings](../images/guide/10-cookbook/annual-regions.png)

### Motion: one timeline per slide

Every entrance is a `presentlib.motion` step at a fixed time after the incoming Morph, so each slide plays the same way in PowerPoint and in the browser player. Titles, footers and category blocks keep their `morph-id`s and get no entrance of their own.

**The opening.** The deck starts on a dark map of the world with an emblem in the middle: a treemap of FY2026 net sales by category. Morph then flies into the iPhone block until it fills the frame, and the title fades in under the company's name and an "Independent financial review" kicker, so the cover says whose results these are without a logo. Morph moves each object in a straight line, so the zoom scales every block about one focal point and the blocks stay together at every frame. The dark backdrop leaves while the zoomed block covers it, so the pull-back to the cover reveals a white slide.

**The close plays the opening in reverse.** After the sources, a white page signs off. Morph then shrinks the page, a full-frame white shape, into the square the treemap fills, while the night map fades in around it. The square then fades out and the five category blocks show through, back on the deck's first frame, with "Made with presentlib" below.

The blocks appear under the page the moment the Morph ends. An object with an entrance stays hidden during a Morph. Without one, PowerPoint can draw a new object above a shrinking shape while it blends the two slides, whatever the z-order says:

```html
<shape p-for="b in opening().blocks" x="{{ b.x }}pt" y="{{ b.y }}pt" width="{{ b.w }}pt" height="{{ b.h }}pt"
       fill="{{ b.c.color }}" animate-sequence="{{ CLOSING.blocks }}" decorative />
<shape morph-id="sheet" x="{{ opening().square.x }}pt" y="{{ opening().square.y }}pt"
       width="{{ opening().square.w }}pt" height="{{ opening().square.h }}pt"
       fill="#ffffff" animate-sequence="{{ CLOSING.dissolve }}" decorative />
```

**The flows pour.** On the income and cash flow slides, every node first appears as a faint rail. Then the ribbons grow out of their sources one column at a time, and each node fills, with its label, as its first ribbon arrives. [`presentlib.sankey`](../js-templates.md#sankey-diagrams) lays out and times both diagrams. `review.js` only lists the statement lines as nodes and links. Links stack on each node in the order they are listed, and `align` puts the cost lines level with cost of sales:

```js
const flow = presentlib.sankey({
  columns: [150, 290, 430, 570, 710, 846], top: 100, scale: 0.70 / 1000, nodeWidth: NW,
  nodes: [
    ...order.map((c) => ({ id: c.name, color: c.color, gap: 5 })),
    { id: "p", color: KEPT }, { id: "s", color: KEPT, gap: 14 },
    // ...
    { id: "op", color: KEPT }, { id: "opex", color: SPENT, gap: 10 }, { id: "cp", color: SPENT, align: "cost", gap: 8 }, { id: "cs", color: SPENT, gap: 6 },
    // ...
  ],
  links: [
    ...order.map((c) => link(c.name, c.name === "Services" ? "s" : "p", c.v, { opacity: 0.38 })),
    link("p", "sales", prod, SPENT_FLOW), link("s", "sales", svc, SPENT_FLOW),
    // ...
  ],
});
```

Each ribbon is its own picture framed to that ribbon, so its wipe runs from its source to its target:

```html
<svg p-for="r in incomeFlow().ribbons" viewBox="{{ r.x }} {{ r.y }} {{ r.w }} {{ r.h }}" x="{{ r.x }}pt" y="{{ r.y }}pt" width="{{ r.w }}pt" height="{{ r.h }}pt"
     animate-sequence="{{ r.seq }}" decorative>{{ r.svg }}</svg>
```

**The map hands off to the bar.** The regions map builds one segment at a time, largest first. Each segment's part of the to-scale bar then zooms out of that segment's land and flies down into place. A motion path is measured in slide pixels from where the object rests, so a path from the land's offset to `0 0` ends exactly on the bar:

```js
const flight = fx("motion-path-custom", at, REGION.fly, { path: `M ${px(dx)} ${px(dy)} L 0 0`, options: { smoothStart: 20, smoothEnd: 70 } });
```

**The product bands become the trend.** Morph flies the five category bands at the top of the product slide down into the FY2026 column of the trend chart. There they land as blocks sized to each category’s share. The chart then builds by series with a wipe from the right, so each category spreads back from FY2026 to FY2023, iPhone first, with its legend entry. The chart has a fixed `<plot-area>`, so `review.js` can compute where PowerPoint draws the last column. The blocks sit under the chart, and each fades out once its layer has covered it:

```js
const trendBuild = enter(TREND.at, "wipe", TREND.layer, { direction: "right", build: "series" });
```

**Bars in parts sweep as one.** `sweep()` starts each part of a bar where the previous part ends, so the growth bridge, the split bars and each dollar of sales read as one stroke. The balance sheet stacks build from the top in the same way.

### What the example does and why it matters

- **Fourteen slides: a two-slide opening, ten infographics and a two-slide close:**
  - the opening emblem, then the zoom through iPhone into the title;
  - a cover with a proportional bar of sales by category;
  - the income statement as a flow from five categories to net income;
  - one column per category with a pictogram, a four-year chart and the September quarter;
  - a four-year stacked trend with three small multiples, which the five product bands fly into;
  - a world map of the segments shaded by growth, with a to-scale bar for size;
  - margin waffles and each dollar of sales;
  - the cash flow as a flow from net income to what the cash paid for;
  - the balance sheet as two stacks drawn to one scale;
  - a key-figures table with a sparkline per line;
  - sources and definitions;
  - the sign-off, which shrinks back into the opening emblem, with the presentlib credit.
- **Colour follows the entity.** Each product category keeps one hue on every slide, and its block keeps one `morph-id`, so Morph carries it from the cover bar to the flow, the column header and the legend. Segments use shades of one hue, darker for faster growth. Dark ink marks what is kept, warm greys what is spent.
- **The data table is part of the deck.** Every chart can be checked against the key-figures slide, and every chart has an `alt` text with its values.
- **It says what it is.** This is an independent demo built from Apple's published statements. It is not an official Apple presentation and is not affiliated with or connected to Apple. The opening, every footer, the sources slide and the closing frames say so.

### Design decisions

| Decision | Reason |
|---|---|
| Store reported lines only, in $ millions, and derive every share, margin and growth rate | A figure is typed once. A new year's statements rebuild every chart, label and headline number. |
| Reconcile before deriving | The statements are internally consistent, so a broken identity means a transcription error. Failing the build catches it before anyone presents it. |
| Keep the headline wording in `deck.html` and only the numbers in expressions | Headlines are claims that need judgement. Review them when the data changes. |
| Flows, map and waffles as inline SVG built in `review.js`; everything that reads as a chart is a native chart | The diagrams need exact geometry. Native charts stay editable in PowerPoint. |
| Draw the map as cells on a coarse grid, cut by one path of white lines | About 240 row runs draw the whole map, and the cut lines turn them into cells, so the map costs a few kilobytes. |
| Show segment size on a bar, not as map area | A map shows where a segment sells. The bar shows how much it sells. |
| Give each Morph block an ID from the category's name, not its rank | If the ranking changes next year, the colours and the Morph pairs still follow the category. |
| Draw the flows with `presentlib.sankey`, one picture per ribbon | The layout and the pour are the same for any flow diagram, so the deck lists only which line feeds which. A wipe covers its object's bounds, so a ribbon of its own grows from its source to its target. |
| Embed Inter, not Apple's SF Pro | Apple licenses SF Pro only for mock-ups of interfaces for its platforms, so it cannot be embedded in a deck. Inter is open source and close in feel. |
| Embed the light tagline face as its own family, `Inter Display Light` | PowerPoint embeds four faces per family: regular, bold, italic and bold italic. A light weight needs a family of its own. |
| Adapt the opening and the close, not the brand | The zoom-through and its reverse come from product-film openings, but the emblem is drawn from the deck's own data. A disclaimer covers affiliation, not use of a logo, so the deck uses no Apple logo or artwork. |

### Edge cases

- **Rounding.** Labels round millions to one decimal place in billions, so parts can differ from their total by 0.1. The sources slide says so. Reconcile on the unrounded millions, never on the labels.
- **Definitions.** Apple's Europe segment includes India, the Middle East and Africa. The map shades countries by the segment definitions, so it shows where each segment sells, not where sales happen. Map area does not represent sales.
- **Editorial headlines.** Expressions keep the numbers current, but words such as "record", "rose" and "fastest" are claims. Read every headline again after changing the data.
- **Label collisions.** Narrow segments need special handling. The cover breaks a long name, the Japan label moves above the segment bar, and flow labels keep a minimum gap. Check `lint --typography` and the PNG previews after each data change.
- **Map data.** `tools/segment-map.py` reads the Natural Earth 1:110m countries file, which is in the public domain. Keep its credit on the sources slide.
- **Trademarks.** Name the company and its products as the filings do, use none of its logos or artwork, and state that the deck is not an official presentation and is not affiliated with or endorsed by the company.
- **Fonts.** Check a typeface's licence before you embed it. Fonts under the SIL Open Font License, such as Inter, allow embedding; many system and brand fonts do not.

### Adaptation checklist

1. Replace `data/statements.json` with another company's or another year's statement lines, in millions, with their sources.
2. Rename the categories and segments in `COLOR`, `SHADE`, `PICTO` and `CALLOUT` in `review.js`, and update the reconciliation checks if the statements have different lines.
3. For a different segment map, edit `segment()` in `tools/segment-map.py` and regenerate `data/segment-map.json`.
4. Rewrite the headlines and notes in `deck.html` for the new figures.
5. Run strict lint with `--accessibility` and `--typography`, then build and native verification, and read every slide against the key-figures table.

## Scenario 2: Self-running cinematic film

**Problem.** A history, a launch review or a product story has to play on its own: in a lobby, before a keynote or as a recorded walk-through. It still has to carry dozens of facts per scene. If every fact appears at once, nobody can read the scene. If every effect is timed by hand, the timing breaks as soon as one sentence changes.

**Files.** [`deck.html`](../../examples/guide/10-cookbook/escape-velocity/deck.html) links one scene file, stylesheet and script per chapter from [`chapters/`](../../examples/guide/10-cookbook/escape-velocity/chapters) and one JSON file per chapter from [`data/`](../../examples/guide/10-cookbook/escape-velocity/data).
- [`film.js`](../../examples/guide/10-cookbook/escape-velocity/film.js) holds the film's timeline, reading-time and path helpers, built on [`presentlib.motion`](../js-templates.md#motion-helpers).
- [`art.js`](../../examples/guide/10-cookbook/escape-velocity/art.js) draws the vector artwork.
- [`components.html`](../../examples/guide/10-cookbook/escape-velocity/components.html) defines the letterbox, narration track and starfield.
- [`preview-still.css`](../../examples/guide/10-cookbook/escape-velocity/preview-still.css) is for still images of a scene only, such as the preview below: a still shows every caption of a scene at once, so it keeps the first. Pass it with `build --css`; the film never loads it.
- [`assets/`](../../examples/guide/10-cookbook/escape-velocity/assets) holds 25 NASA photographs and a public-domain Statue of Liberty cut-out from Wikimedia Commons, each listed in [`CREDITS.md`](../../examples/guide/10-cookbook/escape-velocity/assets/CREDITS.md).
- [`audio/`](../../examples/guide/10-cookbook/escape-velocity/audio) holds the sound: a narration clip per caption, four NASA Apollo 11 recordings, 38 effects and a mixed track per act, listed in [`audio/CREDITS.md`](../../examples/guide/10-cookbook/escape-velocity/audio/CREDITS.md). The narrator is a machine-generated voice.
- [`tools/`](../../examples/guide/10-cookbook/escape-velocity/tools) holds the Python scripts that make every sound; its [`README.md`](../../examples/guide/10-cookbook/escape-velocity/tools/README.md) gives the order to run them in.
- [`deck.pptx`](../../examples/guide/10-cookbook/escape-velocity/deck.pptx) is the built film, ready to open in PowerPoint. The build command below refreshes it; run it after editing the deck.

```sh
presentlib lint  examples/guide/10-cookbook/escape-velocity/deck.html --strict --accessibility --typography
presentlib build examples/guide/10-cookbook/escape-velocity/deck.html --strict \
  -o examples/guide/10-cookbook/escape-velocity/deck.pptx
presentlib verify --native examples/guide/10-cookbook/escape-velocity/deck.html -o /tmp/escape-velocity-verify
presentlib dev examples/guide/10-cookbook/escape-velocity/deck.html
```

To export the film as a video file, see [Turn a deck into a video](06-structure-and-presentation.md#turn-a-deck-into-a-video) in chapter 6. [`scripts/video/`](../../scripts/video/README.md) has the export, speech-check and mastering tools both cookbook videos use.

**Features combined.**

- **Data** ([chapter 5](05-data-driven-decks.md)): JSON holds each scene's captions, stats, hotspots and source keys. Build-time JavaScript turns them into timing, and components are linked with `rel="component"`.
- **Motion** ([chapter 6](06-structure-and-presentation.md)): every effect runs With Previous at an absolute delay. The film adds motion paths, Ken Burns emphasis and timed advance. It uses Morph within a chapter and Fade through black between chapters. Speaker notes are generated from the captions and sources.
- **Layout and images** ([chapter 2](02-layout-and-styling.md), [chapter 3](03-content.md)): absolute positioning, a fixed type scale, explicit tonal colours, photographs as cropped plates and inline SVG silhouettes.

### The core: the narration sets the clock

A scene's captions are its script. Each caption holds for its spoken clip plus a 450 ms breath, or for its reading time at 200 words a minute (never less than 2.5 s), whichever is longer. The caption track therefore decides when everything else happens. Each fact pins itself to a caption, either at an offset from the caption's start, `"at": [caption, offsetMs]`, or at the moment the narrator says a phrase, `"at": [caption, "phrase"]`:

```json
{ "id": "saturn-v", "year": "1967 – 1973", "lead": 800,
  "captions": ["To reach the Moon, NASA built the Saturn V: 110.6 metres tall, higher than the Statue of Liberty.", "..."],
  "hots":  [{ "m": 5, "at": [1, 300], "b": "Escape tower", "t": "pulls the capsule clear if the rocket fails" }],
  "stats": [{ "v": "33.4", "u": "MN", "l": "THRUST AT LIFTOFF", "at": [2, "thirty three point four"] }],
  "sources": ["nasa-saturn-v", "nasa-f1", "nps-liberty"] }
```

```js
const WPM = 200;
const BREATH = 450;
function readMs(text) { return Math.max(2500, Math.round(text.split(/\s+/).length * 60000 / WPM) + 500); }
const track = memo(function (id) {
  const b = beat(id);
  let t = b.lead === undefined ? 900 : b.lead;
  return b.captions.map((text, i) => {
    const start = t;
    // voiceMs() reads the clip lengths in audio/narration.json.
    t += Math.max(readMs(text), voiceMs(id, i) + BREATH) + ((b.linger && b.linger[i]) || 0);
    return { text, start, end: t, i };
  });
});
function cue(id, i) { return track(id)[i].start; }
// tools/align.py writes when each spoken word starts in its clip (audio/words.json).
// said() finds the phrase and returns its start, 150 ms early so the picture settles on the word.
const said = memo(function (id, i, phrase) { /* cue(id, i) + start of the phrase - SAY_LEAD */ });
const sceneMs = memo(function (id) {
  const tr = track(id);
  return tr[tr.length - 1].end + (beat(id).tail || 400);
});
// One effect, With Previous, at an absolute delay from the start of the slide.
const M = presentlib.motion;
function fx(effect, at, durationMs, extra) { return M.fx(effect, Math.max(0, at), durationMs, extra); }
```

Every scene ends with the `film-bars` component. It draws the letterbox and narration track. The slide sets `advance-after` to its narration length plus a 400 ms hold.

```html
<component name="film-bars">
  <shape class="bar top {{ props.state }}" morph-id="bar-top" decorative />
  <shape class="bar bottom {{ props.state }}" morph-id="bar-bottom" decorative />
  <p class="caption" p-for="c in captions(scene)" animate-sequence="{{ c.seq }}">{{ c.text }}</p>
  <notes>{{ beat(scene).captions.join(" ") }} Sources: ...</notes>
</component>

<slide name="saturn-v" class="ch-race" transition="morph" transition-option="objects"
       transition-duration="1100ms" advance-after="{{ sceneMs('saturn-v') + 400 }}ms">
  <shape kind="ellipse" class="hot" p-for="h in raceSaturnHots()" x="{{ h.x }}pt" y="{{ h.y }}pt"
         animate-sequence="{{ h.seq }}">{{ h.n }}</shape>
  <group class="stat" p-for="s in stats('saturn-v')" animate-sequence="{{ s.seq }}">...</group>
  <film-bars scene="saturn-v" />
</slide>
```

Edit a caption and everything pinned to it moves with it: hotspots, stats and photos. The scene's length and its advance adjust as well.

```mermaid
flowchart LR
  Data[data/*.json: captions, stats, hotspots, sources] --> Track[readMs builds the narration track]
  Track --> Cues[cue pins each reveal to a caption]
  Track --> Advance[sceneMs plus a 400 ms hold]
  Cues --> Block[With Previous effects]
  Block --> Deck
  Advance --> Deck[33 self-running scenes]
```

![Preview of the Saturn V scene: the rocket beside the Statue of Liberty with seven numbered parts, an F-1 engine photograph and four stats](../images/guide/10-cookbook/escape-velocity.png)

*A static preview of the Saturn V scene. Static previews show every animated state at once, so this one is built with `preview-still.css`, and the lower bar shows only the first of the scene's four narration captions. In Studio Presenter or PowerPoint Slide Show, they play in order:*
1. *The rocket wipes up beside the Statue of Liberty.*
2. *Each numbered hotspot and its key line appear as the second caption names that part.*
3. *The F-1 photograph and the stats follow the third and fourth captions.*

### What the example does and why it matters

- **The film runs for about 20 minutes across 33 scenes.** A prologue (Sputnik, Newton's cannon and the title) leads into four chapters: the Moon race, living in orbit, seeing further (Hubble, Voyager and Webb), and Mars and the return to the Moon with Artemis II. A finale of seventy years in numbers and a credits roll closes it.
- **Six information layers per scene:**
  - a hero visual (a diagram, cutaway or photograph);
  - numbered hotspots keyed to labels;
  - a row of stats;
  - a comparison against familiar objects;
  - the narration in the lower letterbox bar;
  - the chapter, year and scene number in the upper bar.

  The layers appear in reading order, so a dense scene never arrives all at once.
- **Film grammar:**
  - The letterbox bars close and reopen with Morph.
  - Photographs drift with a slow Ken Burns push.
  - The Moon pushes in until it fills the frame, and Earth pulls back to a single dot.
  - NASA's own launch commentary counts down to liftoff, and the big digits land on its words.
  - Spacecraft follow motion paths generated from the same points as the trajectories drawn beneath them.
- **Sound, embedded in the deck:**
  - each act's track is background audio on its first slide and plays across the act's slides. It holds the original score, the narration and the repeated effects such as blips, ticks and docking clunks;
  - four narration lines are NASA's Apollo 11 recordings: the launch countdown, the liftoff call, "The Eagle has landed" and "one small step";
  - 79 signature effects, such as liftoff, touchdown and the camera shutter, play on the animations of the elements they belong to.

  PowerPoint's movie export fails on a presentation with more than 100 sounds, counting each background track as one. So `tools/score.py` mixes the narration and the repeated effects into each act's track, at the times `tools/timeline.py` computes for PowerPoint's movie export. It also ducks the music under the voice, which PowerPoint can't do. The deck has 91 sounds.
- **Sourced facts.** Each scene's speaker notes repeat its narration and cite its sources. Approximate values carry ≈. The closing credits roll lists each chapter's photographs and sources.

### Design decisions

| Decision | Reason |
|---|---|
| Captions set scene length through `readMs()` and the length of each spoken clip | Edit the narration and the reveals, the scene length and the advance all follow. No effect is retimed by hand. |
| Mix the narration and repeated effects into one track per act, and keep the signature effects on their elements | PowerPoint's movie export fails above 100 sounds per presentation. One track per act carries 271 cues as 12 sounds, and the effects that mark single events stay editable on their elements. `MIXED_SFX` in `film.js` decides which effects are mixed in. |
| Every effect runs With Previous at an absolute delay, and `advance-after` sets the scene length | PowerPoint and the browser use the same timing. A click skips ahead. |
| Pin reveals to the spoken word with `"at": [caption, "phrase"]`, or to a caption with `"at": [caption, offsetMs]` | A number appears as the narrator says it. Re-narrate a line and its reveals move with the voice. |
| One JSON file and one HTML, CSS and JS file per chapter | Chapters can be written, previewed and fact-checked separately. `deck.html` only links them. |
| Draw each trajectory and its motion path from one point list (`svgD()` and `motionD()`, which wrap `svgPath()` and `motionPath()`) | A spacecraft always flies the line the viewer sees. |
| Wrap pure helpers in `memo()`, from `presentlib.motion` | Template expressions call the same helpers many times per slide, and deck scripts have a 500 ms budget by default. Caching computes each scene's tracks, paths and layouts once. |
| Space credits blocks `(height + gap) / speed` apart | PowerPoint's Credits entrance moves every block the same distance, from below the slide to above it. With equal durations, this spacing scrolls the whole list at one speed. |
| Use photographs as plates with their own credit line, and vectors for diagrams and silhouettes | Photographs carry the texture of the film, and vectors stay editable at any scale. |

### Alternative: static trailer in Playground

The **Escape Velocity: a self-running film** Playground example is a nine-scene trailer of the same film. It is written out statically in HTML and CSS to fit the Playground's 64 KiB limit. It keeps the film grammar: the letterbox iris, layered reveals, the countdown, motion paths along the mission profile and auto-advance. CSS animation presets with inline `animation-delay` values replace the generated timing, and inline SVG art replaces the photographs. [Static example](../../playground/src/examples/cinematic-timeline/deck.html)

### Edge cases

- **Script budget.** Deck scripts and template expansion share 500 ms of wall-clock time by default. Set `--script-timeout-ms` for a local build that needs more. Memoise helpers that template expressions call repeatedly.
- **Static previews.** By default, PNG, SVG and PDF previews draw every animated state at once: captions stack in the lower bar, and exits never run. `build --initial-preview` hides entrance-animated objects instead, which shows each scene's opening frame. Review timing in Studio Presenter (`presentlib dev`) or PowerPoint Slide Show.
- **Off-slide motion.** Strict lint rejects objects outside the slide unless they carry `allow-offslide`. Keep resting states inside the 960 × 540 pt canvas, and mark only objects that extend past the frame on purpose, such as an overscaled push-in.
- **Timing check.** `lint` warns when a slide's automatic effects outlast its `advance-after`. It cannot see reading time, which is why `sceneMs()` comes from the caption track.
- **Labels.** `lint --typography` reports short labels that wrap and numbers split from their units. The film breaks its two-line labels with `<br />` and joins numbers to units with `&nbsp;`.
- **Repeating effects.** A repeat that outlasts the scene is cut off when the slide advances. The `star-field` component takes a `scene` prop and ends its twinkles before `sceneMs()`.
- **JSON sequences.** An `animate-sequence` step without a `trigger` takes the CSS `animation-trigger` for that step, with click as the default. The JSON sequence supplies the effects. `fx()` always sets `trigger: "with-previous"`.
- **Photographs.** Keep each photograph's credit with the asset. NASA imagery is generally free of copyright, but it must not suggest NASA endorsement. [`CREDITS.md`](../../examples/guide/10-cookbook/escape-velocity/assets/CREDITS.md) lists every file.
- **Facts that change.** Label planned missions as planned and date their status. The film's last chapter reflects the programme as of December 2026.

### Adaptation checklist

1. Write each scene's narration first in `data/*.json`, one caption per idea. Give every stat and hotspot an `"at"` cue and a source key.
2. Keep `film.js` and `components.html`. Replace the chapter files with your own scenes, each with an `advance-after` value based on `sceneMs()` and a closing `<film-bars scene="..." />`.
3. Place each scene's layers on a fixed grid and reveal them in reading order from `cue()`.
4. Add your photographs to `assets/`, each with a credit line, and add their sources to the data.
5. Run strict lint with `--typography`, then build and native verification. Then watch the whole film in Studio Presenter and in PowerPoint Slide Show.

## Scenario 3: Quantum algorithm walkthrough, simulated as the deck builds

### The problem

A tutorial on quantum algorithms is full of numbers that are easy to get wrong: amplitudes, probabilities, kets, the optimal number of Grover iterations. Typed by hand they drift from the circuit diagrams, and the diagrams themselves are usually pictures that cannot be edited or animated gate by gate.

This deck walks through a Bell state and then Grover search on three qubits in 12 slides. A state-vector simulator in the deck script computes every number while the deck builds, from the same JSON description that draws each circuit. Circuits are native shapes and connectors, so Morph moves the highlighted column from step to step and changes the height of the amplitude bars.

**Files.** [`deck.html`](../../examples/guide/10-cookbook/quantum-tutorial/deck.html), [`tutorial.js`](../../examples/guide/10-cookbook/quantum-tutorial/tutorial.js) (the simulator and every derived number), [`styles.css`](../../examples/guide/10-cookbook/quantum-tutorial/styles.css), [`data/qiskit.json`](../../examples/guide/10-cookbook/quantum-tutorial/data/qiskit.json), [`tools/qiskit_check.py`](../../examples/guide/10-cookbook/quantum-tutorial/tools/qiskit_check.py) and [`SOURCES.md`](../../examples/guide/10-cookbook/quantum-tutorial/SOURCES.md). The circuit component is [`circuit.js`](../../examples/guide/10-cookbook/quantum-circuit/circuit.js) with [`circuit.html`](../../examples/guide/10-cookbook/quantum-circuit/circuit.html), documented in [its README](../../examples/guide/10-cookbook/quantum-circuit/README.md); the recipe keeps byte-identical copies next to its deck.

### The data

There is no external data. The deck computes its own:

- **Bell state.** |00⟩, then H on q0, then CNOT from q0 to q1, then measurement. The deck shows the state after each step, the product test c₀₀c₁₁ − c₀₁c₁₀ (0 after H, 0.5 after CNOT), both measurement branches, and ⟨ZZ⟩ + ⟨XX⟩, which is 2 for the Bell state and at most 1 for any separable state.
- **Grover search.** N = 8 items, marked item w = 110. The oracle is a phase flip of w; the diffuser is the inversion about the mean, a ↦ 2 × mean − a. With sin θ = 1/√N, θ = 20.7°, the optimal count is ⌊(π/4)√N⌋ = 2 and the success probability after k iterations is sin²((2k + 1)θ): 78.1% after one, 94.5% (121/128) after two, and 33.0% after an over-rotating third.
- **Qiskit cross-check.** Slide 11 shows both circuits as Qiskit code. `tools/qiskit_check.py` runs those listings as they appear in `deck.html` and records Qiskit's `Statevector` in `data/qiskit.json`. The deck compares it with its own simulation at build time: the largest difference is 3.9 × 10⁻¹⁵.

Bit order follows Qiskit: a bit string or ket lists q(n−1) … q0, so q0 is the rightmost character. Slide 2 says so once, and the kets, the chart categories and the code all use that order.

### Build it

```sh
presentlib lint  examples/guide/10-cookbook/quantum-tutorial/deck.html --strict --accessibility --typography
presentlib build examples/guide/10-cookbook/quantum-tutorial/deck.html --strict \
  -o quantum-tutorial.pptx --png quantum-tutorial-preview
```

The deck needs no network and no Python. To refresh the Qiskit results after editing a listing on slide 11:

```sh
cd examples/guide/10-cookbook/quantum-tutorial
python3 -m venv venv
venv/bin/python -I -m pip install qiskit
venv/bin/python -I tools/qiskit_check.py
```

![Opening slide: the Bell and Grover circuits side by side with their results and key figures](../images/guide/10-cookbook/quantum-tutorial-opening.png)

*The opening slide. Both circuits are drawn by the q-circuit component from the JSON that the simulator runs. This is a preview rendered by presentlib, not a PowerPoint screenshot.*

### The core: one description, drawn and simulated

The showpiece slide is three lines of deck script and two tags. `grover()` returns the circuit as JSON, `simulate()` multiplies the state vector through every gate, and the component and the chart read the results:

```html
  <script>
    const circuit = grover({ marked: "110", iterations: 2 });
    const state = simulate(circuit);
    const probs = state.probabilities();
  </script>
```

```html
    <q-circuit spec="{{ circuit }}" prefix="found"
               x="484" y="92" width="444" height="96" />
    <chart class="found" kind="column" alt="{{ chartAlt(state) }}"
           categories="{{ state.labels.join() }}" show-legend="false">
      <series name="P(x)" values="{{ probs.join() }}"
              format="0.0%" show-values="true" />
      <axis pos="left" visible="false" />
    </chart>
```

The slide's title, `Grover search finds {{ circuit.marked }} with probability {{ pct(state.probability(circuit.marked)) }} after …`, follows the same values, so changing the marked item or the iteration count changes the diagram, the chart and the claim together.

![The showpiece slide: the deck markup on the left, the circuit and a native chart of the outcome probabilities on the right](../images/guide/10-cookbook/quantum-tutorial-showpiece.png)

*Slide 9: the quoted markup is the markup that built the slide. The chart is a native PowerPoint chart with its data in the workbook.*

The simulator is exact and small. Basis state *i* has qubit *q* equal to bit *q* of *i*, so a gate on qubit q pairs amplitudes whose indices differ in that bit:

```js
// U on qubit q, applied only where every control bit is 1.
function applyU(amps, q, U, controls = []) {
  const out = amps.slice(), bit = 1 << q;
  const mask = controls.reduce((m, c) => m | (1 << c), 0);
  for (let i = 0; i < amps.length; i++) {
    if (i & bit || (i & mask) !== mask) continue;
    const j = i | bit, a = amps[i], b = amps[j];
    out[i] = cadd(cmul(U[0][0], a), cmul(U[0][1], b));
    out[j] = cadd(cmul(U[1][0], a), cmul(U[1][1], b));
  }
  return out;
}
```

Every column of gates is followed by a normalisation check, and the closed forms are checked against the simulation before any slide is drawn:

```js
const K_RANGE = Array.from({ length: 8 }, (_, k) => k);
const P_SIM = K_RANGE.map((k) => simulate(grover({ marked: MARKED, iterations: k })).probability(MARKED));
K_RANGE.forEach((k) => check(Math.abs(P_SIM[k] - P_SUCCESS(k)) < TOL, `k = ${k}: simulated ${P_SIM[k]}, sin^2((2k+1)theta) = ${P_SUCCESS(k)}`));
```

### The q-circuit component

`circuit.js` lays a circuit out from a description: `qubits` (wire labels, top to bottom) and `steps` (columns of simultaneous gates). Single-qubit gates are boxes with any short label; `CNOT` draws control dots, a vertical connector and a target circle, and takes `controls` for a Toffoli or more; `CZ` draws a dot on every qubit it touches; `BARRIER` is a dashed line; `M` is a meter, after which the wire turns double. A gate `on` several qubits is one tall box, which the tutorial uses for its Oracle and Diffuser blocks. Optional `highlight` tints columns and `groups` draws a labelled brace over a run of columns.

Every element gets a stable name from the component's `prefix`: `bell-wires`, `bell-label0`, `bell-hl0` for the tint, `bell-s1-cx01` for the CNOT in column 1 on qubits 0 and 1. Two slides that draw the same description with the same prefix therefore match every gate, and Morph slides the tint along as the highlighted column changes. The component also writes the circuit's alternative text from the description.

![The component gallery: a four-qubit circuit with every element, above a table of each gate's JSON, its drawing and its Morph name](../images/guide/10-cookbook/quantum-tutorial-circuit-gallery.png)

*[`gallery.html`](../../examples/guide/10-cookbook/quantum-circuit/gallery.html) shows every element on one slide. The table is generated from the same description as the circuit.*

### What it shows

![Bell step 2: the CNOT column tinted, the state and a column chart with 50% on 00 and 11](../images/guide/10-cookbook/quantum-tutorial-bell-cnot.png)

*Slide 3: after CNOT the product test is 0.5, not 0, so the state no longer factors. The tint has moved from the H column by Morph.*

![Bell step 3: measurement branches, joint outcomes and the correlation table](../images/guide/10-cookbook/quantum-tutorial-bell-measure.png)

*Slide 4: measuring q0 fixes q1. A shared random bit would match the ZZ column but not XX; only the Bell state exceeds the separable bound of 1.*

![Grover diffuser step: amplitude bars with outlines of the previous step and the mean line](../images/guide/10-cookbook/quantum-tutorial-grover-diffuser.png)

*Slide 7: the diffuser reflects every amplitude about the mean. The bars are native rectangles with the same names on slides 5 to 8, so Morph changes their heights; dashed outlines keep the previous step in view.*

![Iteration count: a rotation diagram and the success probability for k = 0 to 7](../images/guide/10-cookbook/quantum-tutorial-iterations.png)

*Slide 10: each iteration turns the state by 2θ. Two iterations reach 94.5%; a third turns past the marked state and the chance falls to 33.0%.*

![Qiskit slide: the two circuits as Qiskit code and a table comparing the probabilities](../images/guide/10-cookbook/quantum-tutorial-qiskit.png)

*Slide 11: the listings use only `QuantumCircuit` and `Statevector`. They were run with Qiskit 2.6.3 and 1.4.6, with identical results.*

The 12 slides: an opening with both circuits; three Bell steps (H, CNOT, measurement); four Grover steps (the uniform superposition, the oracle, the diffuser, the second iteration); the showpiece; the iteration count; the Qiskit code; and references with the list of build-time checks and a notation panel. Every slide has presenter notes, and every slide with numbers has a source line.

### Design decisions

| Decision | Reason |
|---|---|
| The simulator reads the drawing's own description | `qcircuit.gate()` normalises a gate once for both. A diagram cannot show a gate that the numbers did not use. |
| An exact state vector, not sampling | Two and three qubits are 4 and 8 complex amplitudes. Exact values let the deck write kets such as 1/(8√2)(−Σ\|x⟩ + 11\|110⟩) and check closed forms to 10⁻¹². |
| Kets written from the amplitudes | `dirac()` finds the exact form (integers over D or D√2) and groups the seven equal amplitudes into a sum. |
| The diffuser carries a global phase of π | The gates H X CCZ X H give −D. Adding the phase makes the bars show the inversion about the mean itself, and Qiskit's `global_phase=pi` makes its amplitudes, not only its probabilities, match. |
| Qiskit bit order everywhere | Practitioners will compare the slides with Qiskit output. q0 is the rightmost bit in kets, chart categories and code. |
| Qiskit results recorded, not run at build time | The deck builds without Python or a network. The tool reruns the listings exactly as quoted, so the recorded file cannot drift from the code on the slide unless someone forgets to rerun it, and then the build stops. |
| Bars as shapes, not a chart | Morph changes a shape's height smoothly between slides. A native chart would cross-fade. |
| One component, copied per recipe | A deck may not load `../` paths. The copies are byte-identical, and `check-examples.sh` compares them. |

### Edge cases

- **Kets in plain text.** Arial has no ⟩, ⟨, ⊗ or ⊕, so those glyphs come from a fallback font and look out of place beside the Arial around them. The deck writes bit strings in text and titles, and kets only in `<math>`, which sets them in the math font.
- **`<math>` is centred in its box** unless it has `text-align`. The state equations on the Bell slides are `text-align="left"`, so they line up with the State heading.
- **Equations morph by name.** |ψ₁⟩ carries `morph-id="psi1"` on slides 2 and 3, so it moves up and shrinks into the previous-state line instead of cross-fading. `morph-id` also works on connectors.
- **`p-for` items keep their identity.** A loop item is the script's own object, so its methods work in markup and `it === items[i]` holds. `tutorial.js` still stores the values the slides need, such as `b.then`, so the markup stays free of logic. A component prop written as `x="{{ obj }}"` arrives as a string: pass objects with `bind:x`.
- **A gate after a measurement on the same qubit stops the build.** So does any amplitude that is not real where the bars expect real values.
- **Changing the marked item** on slide 9 is safe. Changing `MARKED` in `tutorial.js` also changes the Qiskit comparison, so edit `marked` in `grover.py` on slide 11 and rerun the tool, or the build stops.

### Adaptation checklist

1. Write your circuit as a description: `qubits`, then one array of gates per column. Draw it with `<q-circuit>` and simulate it with `simulate()`.
2. Keep q0 as the rightmost bit, or change `makeState()`, the chart categories and the subtitle on slide 2 together.
3. Add a gate by giving it a matrix in `MATRIX`. Boxes with their own `steps` are simulated in place and drawn as one box.
4. For a different marked item, change `MARKED` in `tutorial.js`, `marked` in `grover.py` on slide 11 and the inline script on slide 9, then rerun `tools/qiskit_check.py`.
5. For more qubits, widen the circuits and the bars: `BARS` sets the bar panel, and `exactForm()` searches denominators up to 256.
6. Keep one prefix per circuit across the slides that should morph, and a different prefix for an unrelated circuit.
7. Run `lint --strict --accessibility --typography`, then `build --strict --png` and look at every slide.

## Scenario 4: Research talk on quantum error correction below threshold

### The problem

A talk that presents one paper has to carry every number, symbol and citation from it, and a
specialist audience will check them. Values copied by hand from a PDF lose their uncertainties and
drift from the source, and a summary figure such as Λ is easy to state and hard to check. The talk
also has to work twice: presented live, building each slide as the speaker reaches it, and read alone
as a demo, with each slide complete without the speaker.

This deck presents the 2025 surface-code memory experiment in 49 slides, as a hero's journey in six
parts, each opened by a divider that asks the part's question. It recomputes the paper's key numbers
from the open data at build time and stops the build if one does not match. The 2023 experiment
comes in as the trial on the way.

**Files.** [`deck.html`](../../examples/guide/10-cookbook/qec-threshold/deck.html) and the
[`slides/`](../../examples/guide/10-cookbook/qec-threshold/slides) it includes,
[`narrative.md`](../../examples/guide/10-cookbook/qec-threshold/narrative.md) (the story and the
slide plan), [`qec.js`](../../examples/guide/10-cookbook/qec-threshold/qec.js) (facts, fits and
checks), [`figures.js`](../../examples/guide/10-cookbook/qec-threshold/figures.js) (chart and
drawing geometry), [`parts.html`](../../examples/guide/10-cookbook/qec-threshold/parts.html)
(shared components), [`styles.css`](../../examples/guide/10-cookbook/qec-threshold/styles.css), the
[`data/`](../../examples/guide/10-cookbook/qec-threshold/data) folder,
[`references.json`](../../examples/guide/10-cookbook/qec-threshold/references.json), the
[`tools/`](../../examples/guide/10-cookbook/qec-threshold/tools) scripts and
[`SOURCES.md`](../../examples/guide/10-cookbook/qec-threshold/SOURCES.md).

The deck is an independent example. It is not affiliated with or endorsed by any cited group, and it
shows no lab or company logo.

### The data

| File | Contents | Source |
|---|---|---|
| `data/zenodo-logical-errors.json` | 858 rows of shots and logical errors, one per experiment, patch, basis, number of cycles and decoder | Two Zenodo records, CC BY 4.0 |
| `data/zenodo-patches.json` | Qubit coordinates of the 14 surface code patches on the 105-qubit processor | The 2025 Zenodo record |
| `data/published.json` | Values quoted from the papers, each with a `where` field naming the table, figure or section: SI Tables S1, S5, S6 and S7, Fig. S14 and the main text | The papers |
| `references.json` | 11 references with authors, title, journal, volume, pages, year, DOI and arXiv number | The papers |
| `assets/check-z.svg`, `check-x.svg` | The two stabiliser circuits, drawn by Qiskit | `tools/render_circuits.py` |

The Zenodo archives are 5.7 GB and 315 MB. `tools/fetch_zenodo.py` uses only the standard library.
It reads each zip's central directory with HTTP Range requests and fetches the 1,366 members it
needs, about 11 MB compressed, and checks every member against its CRC-32. The committed JSON is
88 KB, and the deck builds offline from it.

The 2025 article is CC BY-NC-ND 4.0, so the deck quotes its numbers and redraws none of its figures.
Every chart is drawn from the Zenodo data or from tabulated values.

### Build it

```sh
cd examples/guide/10-cookbook/qec-threshold
presentlib lint  deck.html --strict --fail-on-unsupported --accessibility --typography
presentlib build deck.html --strict --fail-on-unsupported -o qec.pptx --png qec-preview
presentlib build deck.html -o qec.pptx --svg qec-boxes --show-boxes   # layout review
python3 -I tools/fit_lambda.py
```

`fit_lambda.py` prints the same fits in Python. It exits with an error if a slide no longer quotes
one of its functions verbatim. `tools/stabilizer_qiskit.py` does the same for the circuit code and
needs Qiskit, and `tools/render_circuits.py` redraws the two circuit SVGs from the same function.
`SOURCES.md` gives the commands to refetch the data and to run all three.

### The core

**Facts, fits and checks.** `qec.js` fits Λ the way the paper does: a weighted least-squares fit of
ln ε_d against (d + 1)/2, where the slope is −ln Λ. It then compares the result with the published
value:

```js
function fitLambda(distances, eps, sigma) {
  const x = distances.map((d) => (d + 1) / 2);
  const f = weightedLine(x, eps.map(Math.log), eps.map((e, i) => (e / sigma[i]) ** 2));
  return { lambda: Math.exp(-f.m), sigma: Math.exp(-f.m) * f.sm, lnA: f.c, at: (d) => Math.exp(f.c + f.m * (d + 1) / 2) };
}
```

```js
const FIT_NN = fitLambda(D, NN.eps, NN.sigma);
check(within(FIT_NN.lambda, P25.lambda.nn.value, P25.lambda.nn.sigma),
  `Lambda fitted to SI Table S1 (neural network), ${FIT_NN.lambda.toFixed(3)}, is not ${P25.lambda.nn.value} ± ${P25.lambda.nn.sigma}`);
```

`check()` throws, and a throw stops the build. The same pattern covers every other figure:
- the Libra decoder's ε_d recomputed from 18.2 million Zenodo shots, against SI Table S1, and Λ from
  those values, against the published 2.04 ± 0.02;
- SI Table S7's per-grid values, which must average to Table S1;
- the 2023 distance-3 and distance-5 errors;
- the error budget of SI Table S6: each row's p × w, the sum that gives Λ = 2.25, the 14%
  overprediction and the 17% share of leakage and stray interactions the main text quotes;
- SI Table S5's coherence and cycle time against the main text;
- patch, shot and qubit counts, and the distance-27 extrapolation.

The fit gives Λ = 2.137 ± 0.021 from Table S1, where the paper reports 2.14 ± 0.02. The
recomputation gives 2.038 ± 0.020, where the paper reports 2.04 ± 0.02.

**The patch as native shapes.** The recurring figure is the distance-7 patch, placed from the Zenodo
qubit coordinates. `figures.js` draws each check as a freeform tile (a diamond through the four data
qubits of a weight-4 check, a triangle for a weight-2 one) and each qubit as an ellipse, and names
every shape by its coordinates:

```html
<component name="code-patch">
  <stack width="{{ props.g.size }}pt" height="{{ props.g.size }}pt" group>
    <shape p-for="t in props.g.tiles" x="{{ t.x }}pt" y="{{ t.y }}pt" width="{{ t.w }}pt" height="{{ t.h }}pt"
           freeform-geometry="{{ t.geom }}" fill="{{ t.lit ? 'lit' : t.fill }}" line="background" line-width="1.5pt"
           morph-id="{{ t.name }}" decorative />
    …
  </stack>
</component>
```

Because a qubit keeps its name from slide to slide, Morph zooms from one plaquette to the
distance-3 patch, grows it to distance 7 with every qubit in place, and lights the checks an error
flips. An inline `<svg>` would export as one picture, which Morph can only scale. The Zenodo metadata
gives positions but not check types, so the tiles follow the textbook CSS convention by row, labelled
on the slides; the 2025 device measures ZXXZ on every check, which differs by Hadamards on alternate
data qubits. The script checks that every Z check commutes with every X check on all 14 patches, and
that the logical operator it draws is a string no Z check sees.

**Circuits from Qiskit.** `tools/render_circuits.py` draws `stabilizer_circuit()` with Qiskit's
matplotlib drawer in the deck's palette and cleans the SVG so presentlib embeds it as a vector: it
removes the DOCTYPE, the style and clip-path elements and every id, and inlines the glyph references.
The drawing, the listing on the Qiskit slide and the parity checks all come from one function.

**Layout and motion.** Every content slide is a tree of flow containers from `styles.css`: `.page`
under the title, `.band` rows, `.pane` columns, `.block` for a heading and its text, `.fig` for a
visual and its caption. Fixed positions appear only inside a figure's `<stack>`, for chart overlays
and the patch. Motion is one effect class plus one step class, all With Previous:

```css
.fade { animation: pptx-entrance-fade 450ms; animation-trigger: with-previous; animation-order: 1; }
.t5 { animation-delay: 1000ms; }
```

```html
<col class="block fade t8" group>
```

so each slide builds itself in reading order within about four seconds, with no clicks. The one
question that holds its answer for a click uses `.reveal`, an on-click fade.

![Preview of the recomputed-result slide: logical error per cycle against code distance 3, 5 and 7 on a log scale, the published neural-network values in blue and the Libra values recomputed from Zenodo in teal, beside a table of both and the recomputed Lambda of 2.04 ± 0.02](../images/guide/10-cookbook/qec-threshold-distance.png)

*The main result, recomputed: Libra values from the Zenodo shots reproduce SI Table S1 and its Λ.
This is a preview rendered by presentlib, not a PowerPoint screenshot.*

![Preview of the detection slide: the distance-7 patch drawn as native tiles and qubits, one data qubit ringed in purple and the two Z checks beside it lit, with text on detection events and the 1,108 ns cycle](../images/guide/10-cookbook/qec-threshold-patch.png)

*The patch from the Zenodo coordinates, with one bit flip lighting the checks beside it. Every tile
and qubit is a named native shape, so the patch slides Morph. Preview.*

![Preview of the Z-check slide: the Qiskit drawing of the Z-type weight-4 check on wires q0 to q4, three numbered steps on reset, CNOTs and measurement, and a panel on what the check reports](../images/guide/10-cookbook/qec-threshold-stabiliser.png)

*The Z check, drawn by Qiskit from the same function the check script runs. Preview.*

![Preview of the fitting-code slide: error_per_cycle and fit_lambda from tools/fit_lambda.py in two code blocks beside three numbered method steps](../images/guide/10-cookbook/qec-threshold-fit.png)

*The two fits, quoted verbatim from `tools/fit_lambda.py`. Preview.*

![Preview of the extrapolation slide: measured logical error at distance 3, 5 and 7 and the fitted line carried to distance 27 in a shaded band marked extrapolation, not measured, crossing a dashed 10 to the minus 6 line, beside a table of distances, qubit counts and fitted errors](../images/guide/10-cookbook/qec-threshold-scaling.png)

*The fit carried to d = 27 inside a band marked as an extrapolation. Preview.*

![Preview of the 2023 slide: logical error per cycle of the 2023 distance-3 and distance-5 codes in orange, 3.03% and 2.91%, on the same log scale as the 2025 result, with Lambda of 1.04 ± 0.01 and the authors' reading that the device was close to threshold](../images/guide/10-cookbook/qec-threshold-step.png)

*2023 as the trial: Λ = 1.04 on the same vertical scale as the 2025 result. Preview.*

### What it shows

1. **Cover, contents and notation.** The point, Λ = 2.14 ± 0.02, and the distance-7 patch. The
   contents slide lists the six questions, each a link to its divider, and links to the 20-minute
   custom show with `#show:Short`. Slide 3 defines the six quantities the results are stated in: d,
   ε<sub>d</sub> per cycle, Λ, detection events, p<sub>th</sub>, and the decoder behind each number.
2. **Part 1: Why can't a qubit just keep its state?** Physical lifetimes against the 1.1 μs cycle, then
   component errors, the logical error and the 10⁻⁶ yardstick on one log axis, with the cycle count
   T/t<sub>cycle</sub> and the 3.2-decade gap worked out.
3. **Part 2: How do you check a qubit without looking at it?** The three-bit repetition code, its
   syndrome as XORs and its threshold, computed exactly and labelled as illustrations; bit and phase
   flips on a Bloch-sphere slice, with the Pauli matrices and the discretisation of errors; the Z and
   X checks drawn by Qiskit, with the parity map, HZH = X and why the two kinds commute; the Qiskit
   code; the plaquette, the distance-3 patch with its [[n, k, d]] and logical operator, the growth to
   distance 7; a detection event as a time strip with D<sub>t</sub> = m<sub>t</sub> ⊕ m<sub>t−1</sub>; and
   the decoder as a least-weight matching.
4. **Part 3: When does bigger help?** The scaling law and Λ built term by term; what Λ compounds to,
   drawn for Λ = 0.9, 1, 2 and 4; 2023's Λ = 1.04; and what changed between the processors.
5. **Part 4: Below threshold?** Memory decay, the two fits, the main result with its fitted line
   written out, the same result recomputed from Zenodo, the patch atlas, beyond breakeven, Λ by decoder and real-time decoding.
6. **Part 5: What stands in the way?** The extrapolation to distance 27, solved for d; what one
   logical qubit then costs, with the three patches' data qubits drawn to one scale and the check
   results the decoder reads each cycle; the 1/Λ error budget as Σ w<sub>i</sub>p<sub>i</sub>; leakage
   removal, rare bursts and the power of p under injected errors.
7. **Part 6: Is there a cheaper code?** A bivariate bicycle code against surface-code patches, to
   scale, with the net encoding rate k/2n and qubits per logical qubit, and the close, which brings back the cover's patch with the answer.
8. **Appendix.** SI Tables S1, S5 and S7, 2023 against 2025 in full, real-time decoding, the
   weighted line fit, and the references.

### Design decisions

| Decision | Reason |
|---|---|
| `narrative.md` written and approved before any slide | The story template, the carried question and the slide plan are fixed first, so the slides are checked against a plan rather than patched afterwards. |
| Hero's journey, with part dividers that ask each part's question | Read alone, the titles tell the story: the question, the trial of 2023, the result, the limits and the return. |
| Each slide complete on its own, with the reasoning as context blocks that build in last | The deck is presented, but as a demo it is also read alone. Speaker notes hold the spoken joins, "but" and "therefore". |
| Fit Λ in the deck script, and stop the build on disagreement | A typed Λ cannot be checked. A fitted one is checked against the paper on every build. |
| Values the deck cannot recompute live in `published.json` with a `where` field | A reviewer can find each quoted number in the paper and its SI tables. |
| Blue for the published neural-network results, teal for values recomputed from Zenodo, orange for 2023, purple for an error | Colour follows the source on every slide, and every series also has a direct label. |
| The patch as named native shapes, not an inline SVG | Morph can move each qubit; an inline SVG exports as one picture. |
| Circuits drawn by Qiskit, cleaned to a vector SVG | Qiskit's drawings read better than hand-placed gates, and the drawing comes from the checked function. |
| Log value axes hidden, with the 10ⁿ grid drawn in the chart's `<stack>` | A native log axis labels decades as 1E-3. The plot area is fixed with `<plot-area>`, so the drawn grid lines up in the preview and in PowerPoint. The category axis stays native. |
| Every explanation pairs a drawing with its equation | The talk teaches as well as reports: the Bloch slice sits by the Pauli matrices, the time strip by D<sub>t</sub>, the fan chart by ε<sub>d</sub> ∝ Λ<sup>−(d+1)/2</sup>, the drawn patches by 2d² − 1. Each number in an equation comes from the script. |
| Bars to scale as native shapes (`<scale-bars>` in `parts.html`) | Lifetimes, decoder Λ, time per cycle and leakage gains need their own labels and error whiskers, and the lifetime bars return with one more bar on the breakeven slide. |
| Extrapolation in a shaded band labelled "not measured" | The talk states what was measured and what is assumed. |
| Fitting and circuit code quoted verbatim, checked by the tools | Code blocks are not interpolated, so `fit_lambda.py` and `stabilizer_qiskit.py` compare the slide text with their own source. |
| `text-wrap: balance` only on titles that take two lines | Lint warns on a balanced heading that fits on one line or needs four. |
| Step numbers from a CSS counter, slide numbers from `<slide-number />` | A new step or slide renumbers the rest. |
| Slide numbers in text from `ORDER` in `figures.js` | The contents slide, the "same scale as slide 5" label and the appendix notes call `slideNo(name)`, so a new slide cannot leave a stale number. `ORDER` must list the `<slide name>`s in deck order. |
| The paper's six quantities defined on slide 3, and the less obvious symbols again beside their first formula | The audience knows quantum computing but not necessarily this paper. ε<sub>d</sub> is per cycle, fitted from the fidelity 1 − 2p<sub>L</sub>; Λ and p<sub>th</sub> are never the raw error rate. Captions define only what an intermediate reader might not know (T<sub>2,CPMG</sub>, w<sub>e</sub>, the budget weights w<sub>i</sub>, leakage), never kets, Paulis or circuit symbols. |
| Footnote numbers from the order of `references.json` | A new reference renumbers every slide consistently. |

### Edge cases

- **Balanced titles and `verify --native`.** Decompile preserves the native soft break and the
  space before it, so the title still matches its animation target on rebuild.
- **`#show:` links.** Strict lint accepts valid named custom-show links such as `#show:Short` and
  rejects unknown or malformed targets.
- **Kets in running text.** U+27E9 (⟩) is not in the default font, so a ket typed as plain text
  takes that glyph from a fallback font. The deck writes kets in an inline `<m>`.
- **A counter with two spaces.** `content: counter(step) "  "` loses a space on the round trip;
  the deck uses one en space.
- **A category with no value.** The 2023 series has values for d = 3 and 5 only. A blank third
  value keeps d = 7 on the axis, so the chart shares the 2025 chart's scale in PowerPoint too.
- **Connectors in a figure.** Give a `<connector>` with explicit coordinates no animation class of
  its own: animate the figure's `<stack>` as one group (the Bloch-sphere slide does).
- **Circuit SVGs.** PowerPoint draws hairlines along the edges of a full-size background rectangle
  in an SVG picture, so `render_circuits.py` drops Qiskit's white canvas.
- **Fit windows.** The 2025 fit uses cycles 10 to 250. The 13-cycle runs are decoder calibration
  data, and only Libra and correlated matching predictions are on Zenodo. The 2023 fit starts at
  t = 3, as in the paper.
- **The script budget.** Both scripts run well inside the default 500 ms budget (the deck still
  builds with `--script-timeout-ms 60`), because the heavy reading happens once in `fetch_zenodo.py`.

### Adaptation checklist

1. Write the narrative first: the story template, the carried question and one line per slide.
2. Fetch your own data with a script, and commit only the small derived JSON.
3. Put every quoted value in `published.json` with a `where` field. Add a `check()` for each value
   the deck can recompute.
4. Re-read every title. A computed number in a title is still an editorial claim.
5. Keep `ORDER` in `figures.js` in step with the `<slide name>`s: the contents slide, the part
   numbers and every slide number in the text come from it. `tools/fit_lambda.py` fails if it drifts.
6. Order `references.json` the way the footnotes should number.
7. After editing code shown on a slide, run `tools/fit_lambda.py`, `tools/stabilizer_qiskit.py` and
   `tools/render_circuits.py`.
8. Change the palette in `:root`, and the mirrored `INK` values in `qec.js` for the inline SVG.
9. Keep the disclaimer when the data comes from another group, and show no logos.
10. Run `lint --strict --fail-on-unsupported --accessibility --typography` and `build --strict`, look
    at every slide, and at the layout boxes with `--svg --show-boxes`.

## Scenario 5: Engineering conference talk from the repository

### The problem

An engineering talk about a system has to show how the system works and back each claim with a number. Slides made by hand go stale as the code changes. This recipe is a 14-slide talk, "Compiling HTML to native PowerPoint", built from presentlib's own repository: the crate graph, lines of code, tests, timed builds of the example decks, the decompile round trip, CI runs and releases. It follows one HTML element through the compiler to the DrawingML the CLI writes, with Morph moving the code highlights from step to step, and it plays a short video made from presentlib's own previews.

**Files.** In [`conference-talk/`](../../examples/guide/10-cookbook/conference-talk/deck.html): `deck.html`, `talk.js`, `styles.css`, `snippet/card.html`, `data/*.json`, `media/`, `fonts/`, `tools/fetch_repo_data.py`, `tools/make_demo_video.py` and [`SOURCES.md`](../../examples/guide/10-cookbook/conference-talk/SOURCES.md).

### The data

Every figure comes from the repository, read on 1 January 2027 from the `release/v0.12.0` branch before its tag. Two standard-library Python scripts write the JSON; the deck reads only the committed files, so it builds offline.

| File | Written by | From |
|---|---|---|
| `data/crates.json` | `tools/fetch_repo_data.py` | `cargo metadata --no-deps --format-version 1`, non-blank lines and `#[test]` attributes in `crates/*/src` and `crates/*/tests` |
| `data/examples.json` | `tools/fetch_repo_data.py` | One warm-up and 5 timed `target/release/presentlib build` runs of 12 example decks, the objects in each deck's slide XML, and `verify --native --json` on each deck |
| `data/releases.json` | `tools/fetch_repo_data.py` | `CHANGELOG.md` sections, git tags and commits |
| `data/ci.json` | `tools/fetch_repo_data.py` | `gh run list --json` and `gh run view --json jobs` for `ci.yml` (read only; `--skip-ci` keeps the committed file) |
| `data/drawingml.json` | `tools/fetch_repo_data.py` | `snippet/card.html`, built with `--strict`, an excerpt of its `ppt/slides/slide1.xml`, and `inspect --layout` |
| `data/demo.json` | `tools/make_demo_video.py` | The five rebuilds in `media/rebuild-demo.mp4` |

The line and test counts are of the working tree, and `data/crates.json` records the commit and how many files under `crates/` differ from it. When files differ, the source lines say "the working tree of commit …" rather than claiming the commit; for this snapshot none did, so they say "commit c5d32223". `talk.js` derives every figure and stops the build when the data does not reconcile: every crate is in exactly one stage and one layer, stage lines add up to the workspace, every dependency points down a layer, every deck has its five timed runs and decompiled cleanly, the census adds up per deck, and the snippet's geometry matches the EMU values in the XML excerpt.

### Build it

From the repository root:

```sh
presentlib lint   examples/guide/10-cookbook/conference-talk/deck.html --strict --accessibility --typography
presentlib build  examples/guide/10-cookbook/conference-talk/deck.html --strict \
  -o talk.pptx --png talk-preview
presentlib verify --native examples/guide/10-cookbook/conference-talk/deck.html
```

To refresh the data and the video (needs `target/release/presentlib`, the GitHub CLI for the CI data, and ffmpeg for the video):

```sh
python3 examples/guide/10-cookbook/conference-talk/tools/fetch_repo_data.py
python3 examples/guide/10-cookbook/conference-talk/tools/make_demo_video.py
```

`fetch_repo_data.py` exits with status 1 if the code blocks in `deck.html` no longer match `snippet/card.html` and the excerpt it just extracted.

### The core

**One element, four slides.** The walk-through follows this deck, `snippet/card.html`:

```html
<deck title="One card">
  <style>
    :root { --surface: #F7F9F8; --text: #172D38; }
    .card { width: 288pt; height: 120pt; padding: 16pt;
            background: surface; border-radius: 12pt; }
  </style>
  <slide>
    <box class="card" x="48pt" y="64pt">
      <h2>Parse once</h2>
      <p>Every box is a native shape.</p>
    </box>
  </slide>
</deck>
```

One `<slide p-for>` makes the four walk-through slides. Both code blocks are identical on each slide; only `highlight` changes. A `morph-id` on a code block also names its title, text and highlight bands (`code-html-highlight-9` and so on), so Morph pairs each block's bands only with the same block. The surrounding text has `morph-id`s, so the title, the step labels and the panel change in place. The start of the template:

```html
<!-- Four slides from one template. The two code blocks are identical on each; only their
     highlighted lines change. Each block's morph-id also names its title, text and highlight
     bands, so Morph pairs the bands of each block only with that block. -->
<slide p-for="s in WALK" name="{{ s.name }}" transition="morph" transition-option="objects" transition-duration="700ms" notes="{{ s.notes }}">
  <h1 class="t" morph-id="walk-title">{{ s.title }}</h1>
  <p p-for="(n, i) in STEPS" class="{{ i === s.step ? 'step on' : 'step' }}" morph-id="{{ 'walk-step-' + i }}" x="{{ 32 + i * 72 }}pt" y="56pt" width="70pt">{{ i + 1 }} {{ n }}</p>
  <p class="fine" morph-id="walk-crate" x="330pt" y="58pt" width="598pt">Stage {{ s.step + 1 }} of 4, in {{ s.crate }}. Left: the input. Right: an excerpt of the slide XML the CLI writes for it.</p>
  <codeblock morph-id="code-html" lang="html" title="snippet/card.html" line-numbers highlight="{{ s.html }}" x="32pt" y="80pt" width="404pt" height="214pt">
```

Each step names the lines to highlight in the HTML and in the XML, and its facts are computed from the data:

```js
{ name: "Walk 2 Style", step: 1, html: "3-5", xml: "18-22,28",
  title: `Style: the cascade turns "surface" into F7F9F8 and the radius into a preset adjustment`,
  crate: "presentlib-style",
  facts: [
    `.card sets background: surface, and :root defines --surface as #${SNIP.surface}, so the fill is <a:srgbClr val="${V.box.fill}"/>.`,
    `border-radius ${SNIP.radius}pt on a card with a shorter side of ${Math.min(SNIP.w, SNIP.h)}pt is ${pct(SNIP.radius, Math.min(SNIP.w, SNIP.h), 0)}. DrawingML counts 100,000 as 100%, so adj is ${fmt(V.box.adj)}.`,
    `The text colour comes from --text the same way: the run's fill is ${SNIP.text.toUpperCase()}. No border is set, so the outline is <a:noFill/>.`,
  ],
  notes: `This is the cascade. The class rule names a theme token, the root rule redefines the token, and the writer only ever sees the resolved colour. The radius is the interesting one: PowerPoint stores rounded corners as a fraction of the shorter side, so 12 points on a 120-point card is ten per cent, written as ten thousand.` },
```

The contents of a `<codeblock>` are raw text: `{{ }}` inside it is shown, not evaluated. So both blocks are literal copies in `deck.html`, and the fetch script compares them with the files they quote. The numbers the slides state about the XML are checked against the snippet:

```js
check(V.box.off[0] === SNIP.x * EMU_PER_PT && V.box.off[1] === SNIP.y * EMU_PER_PT, "card offset in EMU");
check(V.box.ext[0] === SNIP.w * EMU_PER_PT && V.box.ext[1] === SNIP.h * EMU_PER_PT, "card size in EMU");
check(V.h2.off[0] === (SNIP.x + SNIP.pad) * EMU_PER_PT && V.h2.off[1] === (SNIP.y + SNIP.pad) * EMU_PER_PT, "heading inset by the padding");
check(V.h2.ext[1] === L("h2").height * EMU_PER_PT, "heading height in EMU");
check(V.box.adj === Math.round(SNIP.radius / Math.min(SNIP.w, SNIP.h) * 100000), "corner radius as a preset adjustment");
check(V.box.fill === SNIP.surface.toUpperCase(), "surface token resolved to its colour");
check(V.h2.sz === DML.layout.find((b) => b.tag === "h2").fontSize * 100, "font size in hundredths of a point");
```

**The layer rule, checked at build time.** `talk.js` places each crate in a layer from `docs/rust-architecture.md` and checks every dependency from `cargo metadata`. The guide's table predates `presentlib-sdk`, `presentlib-node` and `presentlib-script-worker`, so `talk.js` places them by their dependencies: the SDK beside the reverse path, because the entry points depend on it, and the other two with the entry points. One edge runs sideways: the guide puts `presentlib-math` and `presentlib-fonts` among the engines, which may depend on layer 0 only, and math now measures equations with the bundled fonts. The edge is listed, and the build fails if it disappears or another one appears:

```js
const SIDEWAYS = ["presentlib-math -> presentlib-fonts"];
const EDGES = [];
CRATES.forEach((c) => c.deps.filter((d) => d.kind === "normal").forEach((d) => {
  const e = { from: c.name, to: d.name, optional: d.optional, id: c.name + " -> " + d.name };
  e.down = layerOf(d.name) < layerOf(c.name);
  check(e.down || SIDEWAYS.includes(e.id), e.id + " points down a layer");
  EDGES.push(e);
}));
check(SIDEWAYS.every((id) => EDGES.some((e) => e.id === id && !e.down)), "the known sideways edge is still there");
const DOWN = EDGES.filter((e) => e.down).length;
```

**Mermaid from the script.** The pipeline diagram is a string in `talk.js`. `<diagram>` text is expanded, unlike `<codeblock>`, so it can come from a variable. Classes name the deck's theme tokens:

```js
const PIPELINE = [
  "flowchart LR",
  "  src[deck.html] --> tok[Parse]",
  "  tok --> exp[Expand]",
  "  exp --> ir[IR]",
  "  ir --> sty[Style]",
  "  sty --> lay[Layout]",
  "  lay --> pptx[PPTX writer]",
  "  lay --> svg[SVG writer]",
  "  pptx --> out[(deck.pptx)]",
  "  svg --> png[PNG and PDF]",
  "  out -.-> dec[Decompile]",
  "  classDef write fill:ink,color:white,stroke:ink",
  "  classDef back fill:canvas,color:ink,stroke:plum",
  "  class pptx,svg write",
  "  class dec back",
].join("\n");
```

```html
<diagram x="32pt" y="80pt" width="896pt" height="146pt"
         alt="Flowchart of the presentlib pipeline: deck.html, CSS and data are parsed, expanded, lowered to the IR, styled and laid out; the layout feeds a PPTX writer and an SVG writer; the PPTX can be decompiled back to HTML.">{{ PIPELINE }}</diagram>
```

**SmartArt where the steps are a cycle.** `verify --native` runs build, count, decompile, rebuild and compare in turn, so the round-trip slide shows it as a native cycle beside the table:

```html
<smartart type="cycle" x="652pt" y="84pt" width="276pt" height="236pt" quick-style="flat" colors="ink, teal, mint, plum, slate"
          alt="Cycle of five steps that verify --native runs: build the deck, count native signatures, decompile to HTML, rebuild, compare per slide.">
  <item title="Build" />
  <item title="Count signatures" />
  <item title="Decompile" />
  <item title="Rebuild" />
  <item title="Compare" />
</smartart>
```

**The video demo.** `make_demo_video.py` builds five versions of one slide with `presentlib build --png`, builds a frames deck that shows each version's source, preview and terminal output, and joins the frames with ffmpeg: 11.4 s, 960 × 540, 177 KB, no audio track. `talk.js` checks that the file has only a video stream and is under 1 MB. The poster is the last frame, and a hairline frame keeps it apart from the slide:

```html
<shape class="frame" x="31.5pt" y="83.5pt" width="577pt" height="325pt" decorative />
<video src="media/rebuild-demo.mp4" poster="media/rebuild-demo-poster.png" x="32pt" y="84pt" width="576pt" height="324pt"
       alt="Video, {{ DEMO.video.seconds }} seconds, no sound: five versions of a slide and their presentlib previews, from a title to a styled chart in 4:3." />
```

**The footer.** A multi-root component draws the hairline, the source line and a live slide number on every slide:

```html
<component name="foot">
  <shape class="rule" x="32pt" y="505pt" width="896pt" height="0.75pt" decorative />
  <p class="src" x="32pt" y="511pt" width="824pt">{{ props.src }}</p>
  <p class="pn" x="864pt" y="511pt" width="64pt"><slide-number /></p>
</component>
```

### What it shows

![Preview of the pipeline slide of the conference talk: a Mermaid flowchart from deck.html through parse, expand, IR, style and layout to the PPTX and SVG writers, above a table of lines of Rust and tests per stage](../images/guide/10-cookbook/conference-talk-pipeline.png)

*The pipeline slide: a Mermaid flowchart laid out as native shapes, and a table that sizes each stage from its crates. This is a preview rendered by presentlib, not a PowerPoint screenshot.*

![Preview of the second code-walk slide: snippet/card.html with its style rules highlighted, beside the slide XML the CLI wrote for it with the fill and corner adjustment highlighted](../images/guide/10-cookbook/conference-talk-code-walk.png)

*The second of the four code-walk slides. The two code blocks stay in place; Morph moves their highlighted lines to the next step. This is a preview rendered by presentlib, not a PowerPoint screenshot.*

![Preview of the round-trip slide: native signatures, transitions and animated slides kept by verify --native for each of twelve example decks, beside a five-step SmartArt cycle](../images/guide/10-cookbook/conference-talk-round-trip.png)

*The round-trip slide: what `verify --native` keeps for each example deck, and the cycle it runs as native SmartArt. This is a preview rendered by presentlib, not a PowerPoint screenshot.*

The talk has five sections and a slide number on every slide. Every slide has speaker notes.

| Section | Slide | What it shows |
|---|---|---|
| Why native | 1. Cover | The headline counts (22 crates, 129,836 lines, 923 tests, 12 releases), the table of contents and the lines of Rust per compiler stage |
| | 2. Native objects | 95.3% of the 6,846 objects in 12 example decks are native text, shapes, charts and tables, as a 100% stacked bar per deck |
| The pipeline | 3. Pipeline | The Mermaid flowchart and the stage table with share-of-code data bars |
| | 4. Crate layers | Each crate as a box as wide as its code, in eight layers; 84 of 85 dependencies point down, and the sideways one is drawn in red |
| One box, end to end | 5–8. Parse, Style, Layout, Write | The same two code blocks with different highlighted lines, joined by Morph, and the facts of each stage |
| | 9. Demo | The rebuild video, the three steps that made it and the rebuild log |
| Keeping it honest | 10. Round trip | 94.2% of native signatures and all 102 transitions survive decompile and rebuild; 4 of 556 animated slides change |
| | 11. Tests and CI | Tests per crate, the steps of the latest CI run on main, and every CI run as a strip of squares |
| | 12. Build times | Median build time per deck, and time per slide |
| History and next | 13. Releases | Changelog entries per release by section, and commits per day. "next" is v0.12.0, dated in the changelog but not yet tagged |
| | 14. Next | v0.11.0, v0.12.0 and the two open gaps as a chevron SmartArt, the build commands, and the close |

### Design decisions

| Decision | Reason |
|---|---|
| A real snippet and the real XML, both quoted literally | The talk claims the compiler writes what a person would. Showing the CLI's own output, checked against the snippet, is the proof. |
| Morph only between the four walk-through slides | The code blocks stay put and only the highlights move, so the eye follows the step. Elsewhere a 300 ms Fade is the default, and a 500 ms Push opens three of the five sections. |
| Mermaid for the pipeline, SmartArt for the round trip and the roadmap | The pipeline is a graph with a branch, which needs connectors. The round trip is a fixed cycle and the roadmap a sequence of steps that someone may edit in PowerPoint. |
| Hand-drawn boxes and SVG edges for the crate layers | Box widths encode lines of code and rows encode layers, which a flowchart layout would not keep. |
| Bars for objects, not time, in the demo's rebuild log | Time hardly changes from step to step; the number of objects is what changes. The note states the time range. |
| No error bars on the build-time chart | The labels sit at the bar ends, where the whiskers would cross them. The note gives the spread instead: how far the furthest run strays from its deck's median. |
| Wall-clock time, with the CLI's own timer reported beside it | Wall time is what an engineer waits for. The median difference was 14 ms. The run sampled a one-minute system load of 8.73–12.49. |
| Closing panels enter with `after-previous` | The last slide builds itself without clicks while the speaker takes questions. |
| Inter for text and Liberation Mono for code, embedded | The slides look the same on any machine, and both fonts are under the SIL Open Font License. |

### Edge cases

- **Code blocks do not expand templates.** Writing `{{ }}` inside `<codeblock>` shows the braces, so the code cannot come from a variable. Keep it literal, and let the fetch script tell you when it drifts from the file it quotes.
- **Chart categories are a comma-separated list.** Quote a label such as `"Hello, 2 slides"` to keep it in one category. `timing()` uses the shorter "Hello (2)" for the chart.
- **A back edge reshapes a Mermaid layout.** A dashed edge from Decompile back to Parse put the flowchart on two rows. The pipeline runs one way and ends at Decompile; the round trip has its own slide.
- **The demo times are the CLI's own.** Each rebuild's time comes from the "N slides in X ms" line the CLI prints, so process start is not included; the build-time slide uses wall-clock time and says how much the two differ.
- **Timings belong to one machine.** Rerunning `fetch_repo_data.py` elsewhere changes the build-time slide. The numbers in the titles follow the data, but read the wording again.
- **A release is dated before it is tagged.** When `[Unreleased]` in the changelog is empty and the newest dated release has no tag, `talk.js` treats that release as "next" and counts the commits since the last tag as its own. After the tag, the check `the changelog has a release in preparation` stops the build until `[Unreleased]` has entries again.
- **Words the data cannot give.** The Next slide names what the last release and the next one brought from a short table in `talk.js`. A version missing from the table stops the build, so a rerun after a release asks for new words instead of repeating old ones.
- **Typography lint checks units.** `lint --typography` reports a number split from its unit, so the machine line joins "32 GB" with a non-breaking space in `talk.js`.
- **The talk's own round trip.** `verify --native` on this deck loses nothing: every signature, transition and the closing animation come back after decompile and rebuild.

### Adaptation checklist

1. Change `STAGES` and `LAYERS` in `talk.js` to your workspace and architecture document. The build fails until every crate is placed and every dependency points down.
2. Change `DECKS` in `tools/fetch_repo_data.py` to the inputs you want to time, then run it. Read every title again.
3. Replace `snippet/card.html` with your own example, run `fetch_repo_data.py --only drawingml`, paste the snippet and the new excerpt into the two code blocks, and update the `html` and `xml` line ranges in `WALK`.
4. Edit `steps()` in `tools/make_demo_video.py` and run it for a new demo video.
5. Rewrite the speaker notes last.
6. Run `lint --strict --accessibility --typography`, `build --strict` and `verify --native`, and look at every PNG.

## Scenario 6: Child survival report in English, French and Arabic from one source

### The problem

A report that goes out in several languages is usually kept as one deck per language. Each copy is edited by hand, so a corrected figure reaches one language and not the others, numbers are formatted the English way in every edition, and the right-to-left edition is a mirror image someone makes the day before it is due.

This scenario builds a six-slide report on child survival from the World Bank's World Development Indicators, in English, French and Arabic, from one deck source. Every visible string comes from a locale file, every number from one committed data file, and the deck script formats the numbers for each language. The Arabic edition reads right to left: text, rows, legends and chart categories are mirrored, and it embeds an Arabic typeface. A build script makes and checks all three editions, so CI can publish the three `.pptx` files on every change.

### The data

| File | Role |
|---|---|
| [`deck.html`](../../examples/guide/10-cookbook/multilingual/deck.html) | The one deck source: six slide templates. Built on its own, it is the English edition. |
| [`deck-fr.html`](../../examples/guide/10-cookbook/multilingual/deck-fr.html), [`deck-ar.html`](../../examples/guide/10-cookbook/multilingual/deck-ar.html) | Entry files for the French and Arabic editions. Each sets the locale and includes `deck.html`. |
| [`deck.js`](../../examples/guide/10-cookbook/multilingual/deck.js) | Locale checks, number and date formatting, plural forms, reconciliation and every figure. |
| [`locales/en.json`](../../examples/guide/10-cookbook/multilingual/locales/en.json), [`fr.json`](../../examples/guide/10-cookbook/multilingual/locales/fr.json), [`ar.json`](../../examples/guide/10-cookbook/multilingual/locales/ar.json) | Every visible string, the number conventions and the plural forms of each language. |
| [`styles.css`](../../examples/guide/10-cookbook/multilingual/styles.css), [`arabic.css`](../../examples/guide/10-cookbook/multilingual/arabic.css) | The type scale, region colours and mirrored rows; the Arabic typeface, linked by the Arabic edition only. |
| [`data/wdi.json`](../../examples/guide/10-cookbook/multilingual/data/wdi.json) | The World Bank extract: the world and seven regions from 1990 to 2024, and 196 economies in 2000, 2015 and 2024. |
| [`tools/fetch-wdi.py`](../../examples/guide/10-cookbook/multilingual/tools/fetch-wdi.py) | Rebuilds `wdi.json` from the World Bank API, using only the Python standard library. |
| [`fonts/`](../../examples/guide/10-cookbook/multilingual/fonts/) | Noto Sans, subset to Latin, and Noto Sans Arabic, with their SIL Open Font License files. |
| [`build.sh`](../../examples/guide/10-cookbook/multilingual/build.sh) | Lints, builds, previews and verifies all three editions into `build/`. |
| [`SOURCES.md`](../../examples/guide/10-cookbook/multilingual/SOURCES.md) | The API endpoints, the licences, the font releases and hashes, and the translation note. |

The source is the World Bank's World Development Indicators, under [Creative Commons Attribution 4.0](https://datacatalog.worldbank.org/public-licenses#cc-by). The fetch script reads each indicator's licence from its WDI metadata and stops if it is not CC BY 4.0. The deck uses seven indicators: the under-5 and neonatal mortality rates and death counts, estimated by the UN Inter-agency Group for Child Mortality Estimation, and the crude birth rate, population and life expectancy at birth. The committed file was retrieved on 19 December 2026, from the WDI update of 16 December 2026.

The French and Arabic text was translated for this example and has not been reviewed by a professional translator. `SOURCES.md` says so too.

### Build it

```sh
examples/guide/10-cookbook/multilingual/build.sh
```

`build.sh` runs the same three checks on each edition, then checks that the fonts are embedded:

```sh
  pl lint "$deck" --strict --accessibility --typography
  pl build "$deck" --strict -o "build/deck-$code.pptx" --png "build/png-$code"
  pl verify --native "$deck"
```

`pl` is the `presentlib` binary, or the one `PRESENTLIB` names. The output is `build/deck-en.pptx`, `build/deck-fr.pptx`, `build/deck-ar.pptx` and a folder of PNG previews for each. To build one edition, give its entry file to any command:

```sh
presentlib build examples/guide/10-cookbook/multilingual/deck-ar.html --strict -o deck-ar.pptx
```

To refresh the data, run the fetch script from the recipe folder, then `build.sh`, and read every title in all three languages again:

```sh
python3 -I tools/fetch-wdi.py data/wdi.json
```

```mermaid
flowchart LR
  Api[World Bank API] -->|fetch-wdi.py, by hand| Json[data/wdi.json]
  En[deck.html] --> Js[deck.js]
  Fr[deck-fr.html: LOCALE = fr] -->|include| En
  Ar[deck-ar.html: LOCALE = ar] -->|include| En
  Json --> Js
  Loc[locales/*.json] --> Js
  Js --> Check{Shapes match and data reconciles?}
  Check -->|no| Stop[build stops with a message]
  Check -->|yes| Out[deck-en, deck-fr, deck-ar .pptx]
```

### The core

**One source, the locale picked by path.** The CLI has no option that passes a value into the deck script, and the script cannot read the environment. So each edition is a two-line entry file that sets a constant and includes the shared deck. This is `deck-fr.html`:

```html
<!doctype html>
<!-- The French edition. It sets the locale, then includes deck.html, the one <deck> source for all three. -->
<script>const LOCALE = "fr";</script>
<include src="deck.html" />
```

The entry file's script runs before the included deck's script, so `deck.js` sees `LOCALE`. Built on its own, `deck.html` has no `LOCALE` and is the English edition:

```js
const CODE = typeof LOCALE === "string" ? LOCALE : "en";
const LOCALES = { en: loadJSON("locales/en.json"), fr: loadJSON("locales/fr.json"), ar: loadJSON("locales/ar.json") };
if (!LOCALES[CODE]) throw new Error(`Unknown locale '${CODE}': expected one of ${Object.keys(LOCALES).join(", ")}`);
const L = LOCALES[CODE];
```

Because the language is in the path, every command works on every edition without a wrapper: `lint`, `build`, `verify`, the docs image manifest and `scripts/check-examples.sh`, which finds the entry files by the `<deck` in their comment. The editions can build in parallel, and nothing is generated before the build. The Python module was the other route, but it is not on PyPI, and building it needs a Rust toolchain.

**Translations must match the English file.** `deck.js` loads all three locale files and compares the translation with the English one: the same keys, the same list lengths, and the same placeholders in every string. A missing key or a dropped `{yN}` stops the build with the path of the string. Then it checks each language's own rules. In French, a plain space before `: ; ! ? %` and a straight apostrophe are errors. In Arabic, Latin letters and the punctuation that Noto Sans Arabic lacks are errors, in the locale file and again in every formatted string the slides show.

**Numbers formatted from the locale file.** The script sandbox has no `Intl`. `toLocaleString` knows English, Indian, German and French conventions, but other tags such as `ar` fall back to US English without an error, while `toLocaleDateString` supports numeric dates for a limited set of locales. So `deck.js` formats every number from the edition's `number` settings and checks the English and French results against `toLocaleString`:

```js
function num(x, d = 0) {
  if (!Number.isFinite(x)) throw new Error(`cannot format ${x}`);
  const [int, frac] = Math.abs(x).toFixed(d).split(".");
  const grouped = int.length > 3 ? int.replace(/\B(?=(\d{3})+$)/g, NF.group) : int;
  const negative = x < 0 && /[1-9]/.test(int + (frac || ""));   // no sign on a value that rounds to zero
  return (negative ? NF.minus : "") + grouped + (frac ? NF.decimal + frac : "");
}
```

| Edition | `decimal` | `group` | `percent` | `minus` |
|---|---|---|---|---|
| English | `.` | `,` | `{n}%` | U+2212 |
| French | `,` | U+202F | `{n}` U+202F `%` | U+2212 |
| Arabic | `.` | `,` | U+061C `{n}٪` | U+061C `-` |

Dates use the locale's month names and pattern. Counted nouns use the CLDR plural categories: one and other in English, the French rule that keeps 1,9 *million* singular, and the six Arabic forms, from *اقتصاد واحد* to *66 اقتصادًا*.

**Right to left.** The deck sets `lang` and `dir` for the edition. The Arabic paragraphs get `rtl="1"` and right alignment, and runs get `lang="ar"`. Rows follow the inline direction, and horizontal category axes place the first category on the right. The script keeps categories, values, and labelled point indices in the same data order for all three editions.

Data label positions do not mirror: `right` is right of the point in every edition. The trend chart puts its labels `above` their points, which reads the same both ways. The small line charts label each end beside its point, so `deck.js` sets `OUTWARD` to `right` for English and French and `left` for Arabic, and the 2024 label sits beyond the end of its line:

```html
          <data-labels position="{{ OUTWARD }}" />
```

Legends are slide objects in a row rather than the chart's own legend, so they mirror with the row.

**An Arabic typeface for the Arabic edition only.** `arabic.css` holds the `@font-face` rules for Noto Sans Arabic and the `:lang(ar)` rule that applies it. It also makes Noto Sans Arabic the theme's body and heading font, so charts and other shapes use the same face by default. The deck links the file only when the locale is Arabic, so the English and French files do not embed a typeface they never use:

```html
  <link rel="stylesheet" href="styles.css" />
  <link p-if="L.code === 'ar'" rel="stylesheet" href="arabic.css" />
```

**Reconcile, then claim.** Before it formats anything, `deck.js` checks that in every year from 1990 the seven regions reproduce the world: population, births and deaths within 0.1%, the birth-weighted under-5 rate within 2%, and life expectancy within 0.1%. Each title's claim is checked too, such as "rose in every region". The sources slide prints the latest year of these checks, so a reader sees them in their own language.

### What it shows

![English edition of the births and deaths slide: two 100 percent stacked columns on the left show Sub-Saharan Africa with 32 percent of live births and 60 percent of under-5 deaths in 2024, beside a region key with both shares and two figures](../images/guide/10-cookbook/multilingual-share-en.png)

![French edition of the same slide: the title reads 32 % and 60 % with a narrow no-break space before each percent sign, and figures use a decimal comma, such as 2,9 millions](../images/guide/10-cookbook/multilingual-share-fr.png)

![Arabic edition of the same slide, mirrored for right-to-left reading: the chart is on the right with the live births column rightmost, the key is on the left with each swatch to the right of its region name, and the text is set in Noto Sans Arabic](../images/guide/10-cookbook/multilingual-share-ar.png)

*The births and deaths slide in the three editions. Previews approximate PowerPoint.*

1. **Under-5 mortality fell by 60% between 1990 and 2024, to 37 per 1,000 live births.** World under-5 and neonatal rates since 1990 against the SDG target of 25. Beside the chart: 4.9 million deaths in 2024, 47% of them in the first 28 days, a yearly fall of 1.5% since 2015 against 3.8% from 2000 to 2015, and 7.5 million fewer deaths than the 1990 rate would give.
2. **Sub-Saharan Africa still has the highest rate, 71 per 1,000, after a fall of 53% since 2000.** Seven small column charts on one scale, ranked by the 2024 rate. The rate is 11 times the rate in North America, where it is lowest.
3. **Sub-Saharan Africa has 32% of the world's births but 60% of its under-5 deaths.** Births and deaths as two 100% columns. Its 2.9 million deaths outnumber those of all other regions together, and its share of births has risen from 17% in 1990.
4. **66 economies were still above the SDG target of 25 in 2024, 44 of them in Sub-Saharan Africa.** Economies above and below the target in 2000, 2015 and 2024, and one dot per economy still above it. At their 2015 to 2024 pace, 61 would miss the target in 2030; the median one needs a fall of 10.1% a year and managed 3.0%.
5. **Life expectancy at birth rose in every region since 2000, most in Sub-Saharan Africa: 11.2 years more.** Seven small line charts on one scale, with the 2021 dip and the recovery in 2022.
6. **Sources and notes.** The source and licence, the seven indicator codes, the method, and the 2024 reconciliation table.

![Arabic edition of the regions slide: seven small column charts run from Sub-Saharan Africa at the right to North America at the left, each with its 2000 column on the right and its 2024 column on the left](../images/guide/10-cookbook/multilingual-regions-ar.png)

*The Arabic regions slide. The rank runs from right to left, and so do the years inside each chart.*

![English sources slide: the source and licence, the seven World Bank indicator codes with their names, and a table of the 2024 reconciliation checks comparing the sum of the regions with the world for population, births, deaths, the under-5 rate and life expectancy](../images/guide/10-cookbook/multilingual-sources-en.png)

*The sources slide shows the checks the build ran, formatted for the edition.*

### Design decisions

- **Western digits in Arabic.** Native chart labels come from the chart's workbook numbers, so they show Western digits. Using Western digits in the text too keeps the figure in a sentence identical to the label on the chart. The percent sign is the Arabic `٪`.
- **A letter mark before Arabic percentages.** After Arabic letters, Western digits take the bidi class of Arabic numbers, and the sign moves after the number in reading order. A standalone figure has no letter before it, so it would show the sign on the other side. The Arabic letter mark (U+061C) at the start of the pattern makes both read the same.
- **No decimals or grouping in chart labels.** OOXML number formats use the viewer's system separators, not the deck's language, so a French label could show a decimal point. Chart labels are whole numbers with format `0`, and units go in the title or subtitle.
- **Region names outside the charts.** Previews fit category labels on one line, and the Arabic region names are long. Region names are slide text above each small chart, and the categories are only years or two short words.
- **No tables, no horizontal bars, no chart legends.** The deck uses rows to control the layout of its keys and checks, including their reading direction. The key on slide 3 and the checks on slide 6 are rows, which mirror. A native table would mirror too: in a right-to-left deck its first column is on the right, and PowerPoint gets a right-to-left table. The rows are a choice of layout, not a workaround.
- **Line breaks chosen by the translator.** Long region names in the narrow small-multiple headings break where the locale file puts a `\n`, with `white-space: pre-line`. Each language breaks its own names in a sensible place, and `lint --typography` does not report an unplanned wrap.
- **One colour per region on every slide.** The seven region colours are fixed by region, not by rank, and were checked for colour-vision separation. The lighter ones always have a direct label or a key with the value.

### Edge cases

- **Language and direction inherit from the deck.** Use `:lang(ar)` and `:dir(rtl)` to match the edition, and set either attribute on a slide or object to override it.
- **Some characters are missing from Noto Sans Arabic.** It has no Latin letters, no brackets and no `%` or `−`. The Arabic text avoids them, and the build stops if a translation or a formatted value uses one. Latin text in the Arabic edition, the indicator codes and the licence code, is set in Noto Sans with `class="latin"`. A fallback list, `font-family: "Noto Sans Arabic", "Noto Sans"`, would also find the Latin letters, but Noto Sans Arabic has the full stop and the digits, so `SH.DYN.MORT` and `4.0` would mix the two faces and split into several runs in PowerPoint.
- **Missing translations.** A key, list item or placeholder missing from `fr.json` or `ar.json` stops the build with its path, for example `locales/ar.json: share.both uses {...}, English uses {...}`.
- **The World Bank API was unreliable.** On 19 December 2026 most v2 indicator requests returned HTTP 502 or 503. `fetch-wdi.py` retries, can resume from `--cache`, and has `--api data360` for the same values from the Data360 API. The committed file came from Data360.
- **Region names in sentences.** French and Arabic region names need articles and prepositions that depend on the name. Each region has `name`, `the` and `in` forms in each locale file, and the templates use `{Top}`, `{top}` and `{inTop}`. The Arabic templates are phrased so that no adjective has to agree with a region.

### Adaptation checklist

1. Write `locales/en.json` first, then copy it for each language and translate the values. Keep the keys and placeholders.
2. Add an entry file per language that sets `LOCALE` and includes `deck.html`, and add it to `build.sh`.
3. Fill in `number`, `months`, `date`, `list` and `counts` for each language, and add its CLDR plural rule to `category()`. Set `number.builtin` only for a tag that `toLocaleString` supports.
4. For a right-to-left language, set `dir` to `rtl` on the deck and keep the chart lists in data order.
5. Choose a typeface that covers the script, check its licence and `fsType`, and list the characters it lacks in the glyph check.
6. Keep chart labels to whole numbers and short categories. Put units and long names in slide text.
7. Run `build.sh`, then read every slide of every edition in the preview, ideally with a native speaker.

## Scenario 7: Transit ridership report from open data

### The problem

A recurring report is rebuilt every month from a fresh extract. Each time, someone retypes the headline figures, redraws the charts, checks that the parts add up to the totals and decides what needs a comment. Typed by hand, the figures drift from the charts and from each other, and an unusual month is easy to miss.

This scenario builds a seven-slide ridership report for London's public transport from Transport for London's open data. A fetch script turns the download into one small CSV, which is committed. The deck loads that CSV once, checks it, and derives every figure, chart series, table row and exception from it. CI rebuilds the deck from the committed file, so a refresh is one command and a review of the headlines.

### The data

| File | Role |
|---|---|
| [`deck.html`](../../examples/guide/10-cookbook/transit-ridership/deck.html) | Seven slide templates. They place names from `ridership.js` and do no arithmetic of their own. |
| [`ridership.js`](../../examples/guide/10-cookbook/transit-ridership/ridership.js) | Reconciliation checks, the baseline and exception rules, and every derived figure. |
| [`styles.css`](../../examples/guide/10-cookbook/transit-ridership/styles.css) | The type scale and the colour tokens, one per mode. |
| [`data/journeys.csv`](../../examples/guide/10-cookbook/transit-ridership/data/journeys.csv) | Journeys by mode, in millions, for every four-week period since April 2018. |
| [`data/fetch_data.py`](../../examples/guide/10-cookbook/transit-ridership/data/fetch_data.py) | Rebuilds `journeys.csv` from TfL's download, using only the Python standard library. |
| [`ci.sh`](../../examples/guide/10-cookbook/transit-ridership/ci.sh) | Lints, builds and verifies the deck from the committed data. |
| [`SOURCES.md`](../../examples/guide/10-cookbook/transit-ridership/SOURCES.md) | The dataset, its licence, the corrections the fetch script makes, and the datasets considered and not used. |

The source is TfL's [Public Transport Journeys by Type of Transport](https://data.london.gov.uk/dataset/public-transport-journeys-by-type-of-transport-ep8ow) on the London Datastore, under the Open Government Licence v2.0. It counts journeys on the bus, Underground, Elizabeth line, Overground, DLR, tram and cable car. TfL reports by financial year, 1 April to 31 March, in 13 reporting periods of about four weeks, so the report covers a period rather than a calendar month. The committed file was retrieved on 19 December 2026 and runs to period 8 of 2026/27, which ended on 14 November 2026.

The MTA's daily ridership data for New York was considered first. Its datasets on data.ny.gov carry no licence, and the MTA's data feed terms forbid modifying the data, so it is not clearly open for reuse. `SOURCES.md` gives the details.

The deck is an independent example. It is not TfL material and is not affiliated with or endorsed by Transport for London; every slide's footer says so. It uses no TfL logos or typefaces, and its mode colours are its own.

### Build it

```sh
presentlib lint  examples/guide/10-cookbook/transit-ridership/deck.html --strict --accessibility --typography
presentlib build examples/guide/10-cookbook/transit-ridership/deck.html --strict \
  -o ridership.pptx --png ridership-png
presentlib verify --native examples/guide/10-cookbook/transit-ridership/deck.html -o ridership-verify
```

`ci.sh` runs the same three checks, so CI can rebuild the report from the committed data:

```sh
PRESENTLIB=target/debug/presentlib examples/guide/10-cookbook/transit-ridership/ci.sh
```

To refresh the data, run the fetch script, then the checks, and read every headline again:

```sh
python3 -I examples/guide/10-cookbook/transit-ridership/data/fetch_data.py
examples/guide/10-cookbook/transit-ridership/ci.sh
```

The fetch stays manual. CI never downloads anything, so a build works offline and a change to the data arrives as a reviewed commit of `journeys.csv`.

```mermaid
flowchart LR
  Tfl[TfL download] -->|fetch_data.py, by hand| Csv[data/journeys.csv]
  Csv -->|loadCSV once| Rows[ROWS]
  Rows --> Check{Reconciles?}
  Check -->|no| Stop[build stops with a message]
  Check -->|yes| Derived[figures, series, rows, exceptions]
  Derived --> Slides[seven native slides]
  Csv -->|ci.sh in CI| Slides
```

### The core

**Load once, check first.** `ridership.js` reads the CSV in one call. Before it computes anything, it checks that every period has a number for each mode, that its day count matches its dates, and that each period starts the day after the one before it ends:

```js
const ROWS = loadCSV("data/journeys.csv");
```

```js
ROWS.forEach((r, i) => {
  const at = name(r);
  MODES.forEach((m) => check(typeof r[m.key] === "number" && r[m.key] >= 0, at + " has a number for " + m.name));
  check((time(r.end) - time(r.start)) / DAY + 1 === r.days, at + " has as many days as its dates");
  if (i === 0) {
    check(r.period === 1 && r.start === r.year + "-04-01", "the file starts on 1 April, in period 1");
    return;
  }
  const p = ROWS[i - 1];
  check(time(r.start) - time(p.end) === DAY, at + " starts the day after " + name(p) + " ends");
  check(r.period === p.period % 13 + 1 && r.year === p.year + (p.period === 13 ? 1 : 0), at + " follows " + name(p));
});
```

A row edited by hand, or a bad refresh, stops the build:

```text
error: Script error: JavaScript error: ridership.js (script at deck.html:16:3): data/journeys.csv does not reconcile: period 7 of 2026/27 has as many days as its dates
```

**Compare like with like.** Periods 1 and 13 vary in length, so every comparison uses journeys a day. The baseline is the same period of 2019/20, the last full year before the pandemic, except period 13, which ran into the first lockdown in March 2020:

```js
const BASE_YEAR = 2019;
const baseOf = (r) => row(r.period === 13 ? BASE_YEAR - 1 : BASE_YEAR, r.period);
const priorOf = (r) => row(r.year - 1, r.period);
```

```js
const daily = (s, r) => s.value(r) / r.days * 1000;                      // thousand journeys a day
const ofBase = (s, r) => daily(s, r) / daily(s, baseOf(r)) * 100;        // % of the 2019/20 level
const vsPrior = (s, r) => (daily(s, r) / daily(s, priorOf(r)) - 1) * 100; // % change on a year earlier
```

**Derived totals reconcile too.** The bridge from 2019/20 to now puts every mode in exactly one step, and its steps must add up to the change in all-mode journeys a day:

```js
check(Math.abs(start + sum(items.map((i) => i.value)) - end) < 1e-6, "the bridge steps add up to the change in journeys a day");
```

**One rule decides the exceptions.** A mode is flagged when its journeys a day move by more than 10% from the same period a year earlier. Modes with fewer than 0.5 million journeys in the period are not flagged, because TfL now publishes to the nearest 0.1 million and rounding alone can move them by 10%:

```js
const LIMIT = 10;
const WATCH_FROM = 5;
const MIN_JOURNEYS = 0.5;
```

```js
function statusOf(m) {
  if (m.value(NOW) < MIN_JOURNEYS) return STATUS.small;
  const change = vsPrior(m, NOW);
  if (change < -LIMIT) return STATUS.fell;
  if (change > LIMIT) return STATUS.rose;
  return STATUS.within;
}
```

The reason for 10% is computed and printed on the slide: over the previous 26 periods, all modes together moved by at most 6.0% on a year earlier. If the network's own range ever reaches the limit, the slide says so instead of repeating the reason.

**`p-if` shows a callout only when the rule fires.** The exceptions slide has two titles. `p-else` on the adjacent sibling gives the second one when there are no exceptions:

```html
    <h1 p-if="EXCEPTIONS.length > 0">{{ EXCEPTION_TITLE }}</h1>
    <h1 p-else>No mode moved by more than {{ LIMIT }}% on a year earlier in {{ PERIOD.name }}</h1>
```

Each small multiple gets a chart callout only when its mode is flagged:

```html
          <callout p-if="c.flagged" series="0" point="12" dx="-64pt" dy="18pt">{{ c.chip }}</callout>
```

**A native table with in-cell visuals.** Each mode's row has a data bar for its share of journeys, a sparkline of the last 13 periods and a status cell whose fill, ink and label come from the same rule:

```html
        <tr p-for="r in MODE_ROWS">
          <th scope="row">{{ r.name }}</th>
          <td align="right">{{ r.journeys }}</td>
          <td align="right">{{ r.daily }}</td>
          <td align="right">{{ r.share }}</td>
          <td><data-bar value="{{ r.shareValue }}" max="50" color="{{ r.color }}" track="border" /></td>
          <td align="right">{{ r.change }}</td>
          <td align="right">{{ r.key === "elizabeth" ? r.times + "×" : r.index + "%" }}</td>
          <td><sparkline values="{{ r.spark }}" color="{{ r.color }}" /></td>
          <td align="center" bg="{{ r.status.fill }}" color="{{ r.status.ink }}"><b p-if="r.flagged">{{ r.chip }}</b><span p-else>{{ r.status.label }}</span></td>
        </tr>
```

**The fetch script fixes the source, not the deck.** TfL's download labels the 13 periods of 2020/21 as 2019/20, and six of its day counts disagree with their dates. `fetch_data.py` takes the financial year and the day count from each period's dates, and prints what it changed:

```python
        year = start.year if start.month >= 4 else start.year - 1
        period, days = int(r[PERIOD]), (end - start).days + 1
        label = f"{period:02d}_{year % 100:02d}/{(year + 1) % 100:02d}"
```

**CI rebuilds from the committed file.** `ci.sh` checks that the fetch script still parses, then runs the three checks:

```sh
"$PRESENTLIB" "${budget[@]}" lint deck.html --strict --accessibility --typography
"$PRESENTLIB" "${budget[@]}" build deck.html --strict -o "$OUT/report.pptx"
# check the package and compare a decompile and rebuild (no LibreOffice needed)
"$PRESENTLIB" "${budget[@]}" verify --native deck.html -o "$OUT/verify"
```

### What it shows

Seven slides for period 8 of 2026/27, 18 October to 14 November 2026:

1. **Summary.** 276.1 million journeys, 87% of the same period in 2019/20 and 1.5% fewer a day than a year earlier. Four headline figures, a 13-period line against the 2019/20 level, a to-scale bar of journeys by mode, and three findings.
2. **Against 2019/20.** Journeys a day as a share of the same period in 2019/20 over 39 periods, between 85 and 94%, with a dashed reference line at the 2019/20 level. Beside it, journeys a day for the last 13 periods against the same periods of 2019/20.
3. **By mode.** Six small multiples, one per mode, each against a grey line for 2019/20. Buses run 20% below their 2019/20 level and the Underground 13%, while the Elizabeth line carries 4.1 times TfL Rail's load.
4. **Bridge.** A waterfall from 11.29 to 9.86 million journeys a day: buses account for 87% of the fall, and the Elizabeth line's gain more than makes up the Underground's loss. Beside it, shares of journeys then and now.
5. **Modes table.** Every mode with its journeys, share, change on a year, level against 2019/20, sparkline and exception status, with all modes and all modes without the Elizabeth line in the total rows.
6. **Exceptions.** Tram journeys fell 33% on a year earlier, the only mode past the ±10% limit. The tram's card and its 26-period line appear because the rule fired. The rule, its reason and a watch list of modes past 5% (the DLR, down 6.5%) are always shown.
7. **Sources and method.** The source and licence, the period and baseline definitions, the corrections, the exception rule and the refresh steps.

![Preview of the summary slide of the London ridership report: four headline figures for period 8 of 2026/27, a line of all-mode journeys as a share of 2019/20 over 13 periods, a to-scale bar of journeys by mode, and three findings](../images/guide/10-cookbook/transit-ridership-summary.png)

![Preview of the baseline slide: journeys a day as a share of the same period in 2019/20 over 39 periods, with a dashed reference line at the 2019/20 level, beside journeys a day for the last 13 periods against the same periods of 2019/20](../images/guide/10-cookbook/transit-ridership-baseline.png)

![Preview of the small multiples slide: six line charts of journeys a day for bus, Underground, Elizabeth line, Overground, DLR and tram, each against a grey line for 2019/20, with a callout on the tram's fall](../images/guide/10-cookbook/transit-ridership-by-mode.png)

![Preview of the modes table: a native table with journeys, journeys a day, a share data bar, the change on a year, the share of 2019/20, a 13-period sparkline and an exception cell for each mode, with total rows](../images/guide/10-cookbook/transit-ridership-table.png)

![Preview of the exceptions slide: a column chart of the change on a year by mode with dashed limits at plus and minus 10 percent, the tram column in red, an exception card for the tram and the rule that sets the limit](../images/guide/10-cookbook/transit-ridership-exceptions.png)

*Slide previews rendered by presentlib, not PowerPoint screenshots.*

The `.pptx` contains no JavaScript. Every chart is a native chart with its workbook, so its numbers open in Edit Data, and the table, data bars and sparklines are editable slide objects. Edits made in PowerPoint do not survive the next build, so make lasting changes in the data or the script.

### Design decisions

| Decision | Reason |
|---|---|
| Commit a small derived CSV and keep the fetch manual | Builds work offline and in CI, and a change to the data is a reviewed commit, not a side effect of a build. |
| Correct the download in the fetch script, and check the result in the deck | The fetch script knows the source's faults and reports what it changed. The deck checks the committed file, so a hand edit or a bad refresh stops the build. |
| Compare journeys a day, not journeys per period | Periods 1 and 13 vary in length, from 25 to 32 days in this file. |
| Use the same period of 2019/20 as the baseline, and 2018/19 for period 13 | It is the last full year before the pandemic, and it compares like seasons. March 2020 was partly in lockdown. |
| Show all modes with and without the Elizabeth line | The Elizabeth line's 2019/20 figures are TfL Rail's, so its growth is not a like-for-like recovery. |
| One exception rule with its reason on the slide | A reader can check why a mode was flagged. The reason is computed, so it stays true when the data changes, and the slide says so when it no longer holds. |
| A floor of 0.5 million journeys for exceptions | The cable car carries about 0.1 million a period, and rounding to 0.1 million moves it by up to 100%. |
| Colour follows the mode | Each mode keeps one colour token from the share bar to the small multiples and the table. The 2019/20 baseline is always grey, all modes are dark ink, and red only marks exceptions, always with a label. |
| Sentence titles built in the script, with two forms where a number could read wrongly | "Buses account for 87% of the fall" becomes "more than the net fall" if buses lose more than all modes together, instead of printing a share over 100%. |
| Separate charts with one value axis each | Index and journey counts have different scales, so they get two charts, never a dual axis. |

### Edge cases

- **Not a calendar month.** TfL's periods are four weeks long, and a period can span two months or two years. Say "period" in titles, and give the dates.
- **Source faults.** On 19 December 2026 the download labelled the 13 periods of 2020/21 as 2019/20 and had six day counts that disagree with their dates. `fetch_data.py` prints every period it relabels or recounts. Read that output after each refresh.
- **Rounding.** Since April 2025 every value is published to the nearest 0.1 million. Percentages for small modes are coarse, which is why the cable car has no panel and is never flagged.
- **More than one exception.** The cards drop their line charts when two or three modes are flagged, and a fourth or later is listed in a sentence. The deck passes strict lint with the data cut off at every period from period 4 of 2024/25 to period 8 of 2026/27, and at period 8 of 2023/24, including periods with no exceptions and with three.
- **A rebound is not news.** A large rise can follow a fall a year earlier, for example after a strike. The card then says that the comparison period was itself past the limit the other way.
- **"The lowest since".** The phrase only appears when the last period with as few journeys is more than a year back.
- **Editorial words.** Expressions keep the numbers current, but words such as "held", "furthest" and "more than make up" are claims. The deck computes the ones that can flip, and the rest need reading after each refresh.
- **Script budget.** The deck script runs inside the default 500 ms budget with a release build. `ci.sh` allows 5,000 ms, because debug builds and CI runners are slower; set `SCRIPT_TIMEOUT_MS=500` to test the default.
- **Empty values.** `loadCSV` keeps an empty cell as `""`, and the deck's first check rejects it. `fetch_data.py` stops on an empty cell rather than writing one.
- **Paths are relative to the main deck.** `loadCSV("data/journeys.csv")` resolves against `deck.html`'s directory. Absolute paths and paths containing `..` are rejected.

### Adaptation checklist

1. Point `fetch_data.py` at your source and write the same columns: `year`, `period`, `start`, `end` and `days`, then one column per series.
2. Rename the modes in `MODES` in `ridership.js`, and give each a colour token in `styles.css`.
3. Set `BASE_YEAR` and the exception rule (`LIMIT`, `WATCH_FROM`, `MIN_JOURNEYS`) for your data, and check that the reason printed on the exceptions slide still holds.
4. Change `STEPS` if your bridge groups series differently. The build stops if a series is missing from it.
5. Rewrite the titles and notes in `deck.html` and `ridership.js` for your story, and replace the disclaimer and source line with your publisher's attribution.
6. Run `ci.sh`, then build with `--png` and read every slide against the table.

## Scenario 8: Board pack on two brand templates

### The problem

A portfolio office writes one board pack, and it has to go out under more than one brand: the department's own template, and a partner's for a joint review. Each brand has its own theme colours, fonts and layouts. Copying the pack per brand means fixing every figure twice, and the copies drift. Recolouring by hand misses charts and tables. And a slide that fits in one brand can overflow in the other, because a different typeface is wider.

This recipe keeps one content deck with no colours or fonts of its own. It binds the content to the template's placeholders and names only theme tokens. The templates are generated from chapter 7's reviewable source, once per brand, and a CI script builds the same deck against both with `--template`. It lints both, verifies both and checks that the two decks carry the same slides and text under different themes.

### The data

In [`branded-deck/`](../../examples/guide/10-cookbook/branded-deck/deck.html):

| File | Role |
|---|---|
| [`deck.html`](../../examples/guide/10-cookbook/branded-deck/deck.html) | The board pack: six slides bound to the template's layouts and placeholders. It sets `template="corporate-template.pptx"` and uses theme tokens only. |
| [`pack.js`](../../examples/guide/10-cookbook/branded-deck/pack.js) | Reconciliation checks and every figure in the pack. Nothing in it depends on the brand. |
| [`brands/heritage.css`](../../examples/guide/10-cookbook/branded-deck/brands/heritage.css) | The second brand: a theme palette and two typefaces, applied to the template source with `--css`. |
| [`make-template.sh`](../../examples/guide/10-cookbook/branded-deck/make-template.sh) | Generates `corporate-template.pptx` and `.potx`, and `heritage-template.pptx` and `.potx`, next to the deck. Git ignores them. |
| [`ci.sh`](../../examples/guide/10-cookbook/branded-deck/ci.sh) | Builds and checks the deck against both templates. |
| [`template-source.html`](../../examples/guide/10-cookbook/branded-deck/template-source.html), [`portfolio.css`](../../examples/guide/10-cookbook/branded-deck/portfolio.css) | Chapter 7's template source, with its layouts and placeholders, and rating colours, copied byte for byte. |
| [`data/gmpp-2026.csv`](../../examples/guide/10-cookbook/branded-deck/data/gmpp-2026.csv), [`data/report-2026.json`](../../examples/guide/10-cookbook/branded-deck/data/report-2026.json), [`tools/derive-gmpp.py`](../../examples/guide/10-cookbook/branded-deck/tools/derive-gmpp.py) | Chapter 7's data and the script that derives it, copied byte for byte. |
| [`SOURCES.md`](../../examples/guide/10-cookbook/branded-deck/SOURCES.md) | Sources, licence, the shared files and what each figure means. |

The data is the UK Government Major Projects Portfolio at 31 March 2026: one row for each of its 189 projects from the NISTA Major Projects Annual Report 2025-26 data file, and the report's headline figures. It is published on GOV.UK under the [Open Government Licence v3.0](https://www.nationalarchives.gov.uk/doc/open-government-licence/version/3/) and was retrieved on 19 December 2026. Every slide carries the OGL attribution and "Not an official publication", and the sources slide says that the pack implies no endorsement by NISTA or any department.

**Why copies.** A deck reads files only inside its own folder; a path with `..` is refused. So `deck.html` cannot point at chapter 7's template source or data. The recipe could generate its templates from chapter 7's folder, but then it would stop building when copied out of the repository. It keeps identical copies instead, and `ci.sh` stops when one of them differs from chapter 7's:

```sh
  for f in template-source.html portfolio.css data/gmpp-2026.csv data/report-2026.json tools/derive-gmpp.py; do
    cmp -s "$dir/$f" "$ch7/$f" || { echo "$f differs from chapter 7's $f: copy it again" >&2; exit 1; }
  done
```

### Build it

Run the whole check from the repository root. It uses `$PRESENTLIB`, else `target/debug/presentlib`, else `presentlib` on PATH:

```sh
bash examples/guide/10-cookbook/branded-deck/ci.sh
```

It ends with:

```text
==> 4. Same slides and text, different theme colours and fonts
6 slides with the same text; accent1 00739C and 8A2846; fonts Arial / Arial and Georgia / Trebuchet MS
```

Step by step, generate the templates first; `deck.html` does not build until `corporate-template.pptx` exists. Then build in either brand:

```sh
dir=examples/guide/10-cookbook/branded-deck
bash "$dir/make-template.sh"
presentlib lint "$dir/deck.html" --strict --accessibility --typography
presentlib build "$dir/deck.html" --strict -o board-pack.pptx --png board-pack-png
presentlib lint "$dir/deck.html" --strict --accessibility --typography --template "$dir/heritage-template.potx"
presentlib build "$dir/deck.html" --strict --template "$dir/heritage-template.potx" -o board-pack-heritage.pptx
presentlib verify --native "$dir/deck.html" --template "$dir/heritage-template.potx" -o board-pack-verify
```

`verify` takes `--template` like `build`, so each brand is checked from the same `deck.html`.

### The core

**A second brand is a stylesheet.** Both templates come from the same `template-source.html`, so their layouts, placeholder names and positions are identical. The heritage brand adds `--css brands/heritage.css` to `presentlib template build`. An extra stylesheet overrides the source's `:root`, and the `:root` tokens become the template's theme colours and fonts:

```sh
for brand in corporate heritage; do
  css=()
  if [[ $brand != corporate ]]; then css=(--css "$dir/brands/$brand.css"); fi
  "$presentlib" build "$dir/template-source.html" --strict ${css[@]+"${css[@]}"} \
    -o "$out/$brand-source.pptx" --svg "$out/$brand-template"
  for ext in pptx potx; do
    "$presentlib" template build "$dir/template-source.html" ${css[@]+"${css[@]}"} \
      -o "$dir/$brand-template.$ext" >/dev/null
  done
done
```

```css
:root {
  --font-heading: "Georgia";
  --font-body: "Trebuchet MS";
  --text: #2A2522;
  --muted: #6B5F57;
  --background: #FFFFFF;
  --surface: #F4EEE8;
  --primary: #8A2846;
  --purple: #5D4B8A;
  --teal: #2F7F78;
  --navy: #46505E;
  --red: #B5462F;
  --border: #DDD2C6;
}
```

**The content deck names layouts, placeholders and tokens.** Each slide picks a template layout by name and binds its title, chart, table or list to a placeholder. Colours are theme tokens such as `primary` and `navy`, so they resolve to the template's theme in either brand:

```html
  <slide name="Cost by rating" layout="Two Content">
    <h1 placeholder="title">Amber projects are {{ PROJECT_SHARES[1] }}% of the portfolio but carry {{ COST_SHARES[1] }}% of its
      published cost</h1>
    <chart placeholder="idx:1" kind="column" categories="{{ RATINGS.join(', ') }}" gap-width="50" show-values
           format='0"%"' alt="{{ RATING_ALT }}">
      <series name="Share of projects" color="navy" values="{{ PROJECT_SHARES.join(', ') }}" />
      <series name="Share of published cost" color="primary" values="{{ COST_SHARES.join(', ') }}" />
      <axis pos="left" min="0" max="80" major-interval="20" title="Share (%)" />
      <legend pos="top" />
    </chart>
```

**Swap the template in CI.** `--template` overrides the deck's `template=` attribute, so the loop lints, builds and verifies the same file in each brand. A failure in either brand stops the script:

```sh
for brand in corporate heritage; do
  template="$dir/$brand-template.potx"
  echo "==> 3. Content deck on the $brand brand"
  "$presentlib" ${budget[@]+"${budget[@]}"} lint "$dir/deck.html" --strict --accessibility --typography --template "$template"
  "$presentlib" ${budget[@]+"${budget[@]}"} build "$dir/deck.html" --strict --template "$template" -o "$out/deck-$brand.pptx" --png "$out/$brand"
  "$presentlib" ${budget[@]+"${budget[@]}"} verify --native "$dir/deck.html" --template "$template" -o "$out/verify-$brand"
done
```

`budget` is empty unless `SCRIPT_TIMEOUT_MS` is set; a debug build on a slow CI runner may need `SCRIPT_TIMEOUT_MS=5000`.

The last step opens both `.pptx` files and compares the text of every slide, then reads `accent1` and the heading and body fonts from each theme. It fails if the text differs or if the two builds share a theme.

**Reconcile, then derive.** `pack.js` checks the project rows against the report before it computes anything. These are chapter 7's checks:

```js
check(PROJECTS.length === REPORT.projects, REPORT.projects + " projects");
check(DEPARTMENTS.length === REPORT.departments, REPORT.departments + " departments");
check(DEPARTMENTS.every((d) => REPORT.departmentNames[d]), "every department has a name");
RATINGS.forEach((r) => check(ofRating(PROJECTS, r) === REPORT.ratings[r], REPORT.ratings[r] + " rated " + r));
```

It also checks the claims the headlines make, such as "nearly three times as long" and "a third of it", and the totals of every table.

```mermaid
flowchart LR
  Src[template-source.html] -->|template build| T1[corporate-template.potx]
  Src -->|template build --css brands/heritage.css| T2[heritage-template.potx]
  Deck[deck.html and pack.js] -->|build --template| Out1[Corporate deck]
  Deck -->|build --template| Out2[Heritage deck]
  T1 --> Out1
  T2 --> Out2
  Out1 --> Check[Same slides and text, different themes]
  Out2 --> Check
```

### What it shows

![Preview of slide 2 of the major projects deck on the corporate template: teal columns of published cost by project size band beside a table of the ten largest projects, set in Arial](../images/guide/10-cookbook/branded-deck-corporate.png)

![The same slide on the heritage template: burgundy columns, Georgia headings and Trebuchet MS text, with the same figures in the same places](../images/guide/10-cookbook/branded-deck-heritage.png)

*Slide 2 in each brand. The content deck is the same file; only `--template` changes.*

The pack has six slides:

1. **Cover** (`Title Slide`). "Ten projects carry 51% of the £437.7bn of published whole-life cost." Four figures (189 projects, 20 departments, £924.2bn reported, £437.7bn published for 132 projects) and two bars that split the projects and the published cost by rating.
2. **Largest projects** (`Chart and Table`). "The ten largest projects carry 51% of the published cost; 8 of them are rated amber." Shares of published cost by size band, and the ten largest projects with totals that add back to £437.7bn.
3. **Cost by rating** (`Two Content`). "Amber projects are 57% of the portfolio but carry 73% of its published cost." Share of projects against share of cost for each rating, with four findings.
4. **Departments** (`Title and Content`). "Five departments run 60% of the projects, and Defence alone holds 16 of the 34 red ratings." Projects, ratings and published cost for the eleven departments with the most projects and the other nine together, with data bars for cost.
5. **Planned duration** (`Two Content`). "Military projects are planned to run a median 17.3 years, nearly three times as long as transformation programmes." Median planned duration by category with the middle half as error bars, and five findings.
6. **Sources and definitions** (`Title and Content`). Sources, rating definitions with their colours and the method, above a table that reconciles each category with the report.

### Design decisions

| Decision | Reason |
|---|---|
| Templates generated from `template-source.html` | The brand is reviewable text, and CI rebuilds it. No binary template is committed. |
| The second brand is a stylesheet applied with `--css` | Both templates get the same layouts and placeholder positions, so the content deck binds the same way in either. Only the theme differs. |
| Identical copies of chapter 7's files, checked with `cmp` | A deck cannot read outside its folder, and the recipe must build when copied out of the repository. The check keeps the copies from drifting. |
| Content deck with no `theme`, font or colour values | Anything set in the deck would override the template, and the two brands would no longer differ. |
| Rating colours in `portfolio.css`, the same in both brands | A theme has no slot for a delivery confidence rating, and red, amber and green must mean the same thing in every brand. Each colour appears beside its rating's name. |
| Lint in both brands | Trebuchet MS is wider than Arial. A slide that fits in one brand can overflow in the other, and only a lint in that brand finds it. |
| The department table is bound to the content placeholder | It takes the placeholder's position from each template. Its data bars are separate shapes over the cells and do not claim the placeholder. |
| The sources grid is not bound | Presentlib reports a diagnostic for `placeholder` on a `<grid>`. To bind content inside a grid, put the attribute on an editable child element. |
| No value labels on the duration bars | They overlapped the error bars. The medians and quartiles are in the findings. |
| No buttons | A board pack is read or presented in order. Slide numbers sit in the template's `sldNum` placeholder and sources in its `ftr` placeholder. |

### Edge cases

- **The template has not been generated.** `deck.html` fails with `Error: Template error: failed to read template 'corporate-template.pptx': No such file or directory (os error 2)`. Run `make-template.sh` first.
- **A slide fits in one brand only.** With the sources slide's notes at 10.5 pt, the corporate lint passes and the heritage lint fails with `warning [slide 6 (208:5)]: <table> extends 6.1pt below the <slide> content area`. The notes are 10 pt so that both brands fit.
- **Unknown layout name.** `layout="Two Columns"` gives `<slide> references unknown layout 'Two Columns'` and `cannot bind placeholder 'idx:2': no match on the selected layout`, and `--strict` exits with code 1. Both templates come from one source, so a layout name that works in one works in the other.
- **Placeholder bindings in the native report.** Decompile keeps `placeholder=` and the template's layouts, so `verify --native` lists every bound title, chart, table, footer and slide number with no losses, for example `ph type=title: 5 / 5 / 0` (see [what decompile keeps](07-templates-and-reuse.md#what-decompile-keeps)).
- **Chapter 7 changes.** When chapter 7's template source or data changes, `ci.sh` stops with `<file> differs from chapter 7's <file>: copy it again`.
- **Tokens the theme does not carry.** A template's theme has twelve colour slots. Tokens outside them, such as the rating colours, come from `portfolio.css` and stay the same in both brands.
- **Templates come from files.** The CLI reads them from disk. In the Playground, upload `corporate-template.pptx` or `heritage-template.pptx` as an asset; `ci.sh`'s strict conformance checks and `<slide pptx>` reuse still need the CLI.

### Adaptation checklist

1. Start from your own template, or edit the layouts and placeholders in `template-source.html`.
2. For each further brand, write a stylesheet with its `:root` theme tokens and add it to the loop in `make-template.sh`.
3. In the content deck, select layouts by name, bind titles, charts, tables and lists with `placeholder=`, and use theme tokens only.
4. Put colours that must not change between brands, such as status colours, in a shared stylesheet, and show each next to its label.
5. Add the brand to the loop in `ci.sh`, and keep the text comparison so a brand cannot change the content.
6. Run `ci.sh`, look at every slide in every brand, and fix overflow in the widest typeface.
7. Open each build in PowerPoint and check that the text sits in the placeholders you expect.

## Scenario 9: Kiosk explorer for public climate records

### The problem

A screen in a lobby or a museum runs one deck all day. Visitors touch a tab to open one record, read it, and touch another. Nobody presents it, so a touch on the stage must not move the deck on, and every state must look finished on its own. Each state is the same page with a different tab active and a different panel open. Built by hand, five copies of that page drift apart: a panel ends up a few points wider on one slide, a tab marker sits under the wrong label, a link still points at a slide that was renamed, and PowerPoint's `!!` names no longer match, so Morph fades instead of moving.

This recipe builds a climate explorer from four public records: carbon dioxide at Mauna Loa, global surface temperature, global mean sea level and Arctic sea ice. One slide template repeats once per tab, Flexbox sizes the tabs and the accordion, and Morph moves the panels and the tab marker between states. Every figure and every headline number is computed from the published data when the deck is built.

### The data

In [`morph-tabs/`](../../examples/guide/10-cookbook/morph-tabs/deck.html):

| File | Role |
|---|---|
| [`deck.html`](../../examples/guide/10-cookbook/morph-tabs/deck.html) | One slide template, repeated once per tab with `p-for`. It places the figures and has no arithmetic of its own. |
| [`tabs.json`](../../examples/guide/10-cookbook/morph-tabs/tabs.json) | One row per tab: its slug, label, colour token, headline, card text, facts, source line and speaker notes. A `{name}` in the text is a computed figure. |
| [`explorer.js`](../../examples/guide/10-cookbook/morph-tabs/explorer.js) | Reconciliation checks, the derived figures, the chart series and axes, and the wording filled in from `tabs.json`. |
| [`explorer.css`](../../examples/guide/10-cookbook/morph-tabs/explorer.css) | Theme tokens, one colour per record, and the Flexbox rules for the tabs and the accordion. |
| [`data/`](../../examples/guide/10-cookbook/morph-tabs/data/sea-ice.csv) | Five small CSV files derived from the published ones, values as published. |
| [`tools/fetch-data.py`](../../examples/guide/10-cookbook/morph-tabs/tools/fetch-data.py) | Downloads the six source files and rebuilds `data/`. Standard library only. |
| [`SOURCES.md`](../../examples/guide/10-cookbook/morph-tabs/SOURCES.md) | URLs, licences, citations, file hashes and how each figure is computed. |

| Record | Publisher | Licence | Shown |
|---|---|---|---|
| Carbon dioxide | NOAA Global Monitoring Laboratory, with Scripps Institution of Oceanography data before May 1974 | NOAA: public domain, CC0 1.0. Scripps: CC BY 4.0 | Annual means 1959 to 2025, the latest monthly mean, the seasonal swing, the rise per year by decade |
| Global temperature | NASA Goddard Institute for Space Studies, GISTEMP v4 | A NASA work, not subject to copyright in the United States; credit requested | Annual anomalies 1880 to 2025 against 1951 to 1980, the record, the months of 2026 published so far, decade averages |
| Sea level | NOAA Laboratory for Satellite Altimetry | A NOAA work; the data use policy asks for an acknowledgment, which the slide carries | Annual means 1993 to 2024, the rise since 1993, the rate in each decade |
| Arctic sea ice | National Snow and Ice Data Center, Sea Ice Index v4 | Listed as a US Government work; citing the data set is a condition of use, and the slide gives the citation | September extent 1979 to 2026, the 1981 to 2010 average, the record low, the trend, the March maximum |

All sources were retrieved on 19 December 2026. The deck reads only the committed files and needs no network access. It is an independent example, and each slide says that it is not an official NOAA, NASA or NSIDC product.

### Build it

```sh
deck=examples/guide/10-cookbook/morph-tabs/deck.html
presentlib lint "$deck" --strict --accessibility --typography
presentlib build "$deck" --strict -o climate-explorer.pptx --png climate-explorer-png
presentlib verify --native "$deck" -o climate-explorer-verify
```

To refresh the data, run the fetch script from the recipe folder. `--download` needs a new, empty folder, and `--from` reads files you downloaded yourself:

```sh
cd examples/guide/10-cookbook/morph-tabs
python3 -I tools/fetch-data.py --download ~/Downloads/climate-sources
```

Then rebuild and read every slide again.

### The core

**One slide, repeated per tab.** `VIEWS` has one entry per row of `tabs.json`, and the slide repeats over it. The index `active` says which tab is open. Each tab is a link to the slide named after its slug, and the active tab's marker is a child of that tab's column, so it is as wide as the label and underlines the whole word. The marker keeps one `morph-id` on every slide, so Morph slides it from tab to tab:

```html
  <slide p-for="(view, active) in VIEWS" name="{{ view.slug }}"
         transition="morph" transition-option="objects" transition-duration="700ms">
    <row class="top">
      <column>
        <p class="app" morph-id="app">Climate indicators</p>
        <p class="app-sub" morph-id="app-sub">Public records from NOAA, NASA and NSIDC</p>
      </column>
      <row class="tabs">
        <a p-for="(t, i) in TABS" href="#{{ t.slug }}" title="Open {{ t.tab }}">
          <column class="{{ i === active ? 'tab on' : 'tab' }}">
            <p morph-id="tab-{{ t.id }}">{{ t.tab }}</p>
            <shape p-if="i === active" class="marker" fill="{{ t.color }}" morph-id="marker" decorative />
          </column>
        </a>
      </row>
    </row>
```

**Flexbox computes the accordion.** The overview shows four equal cards. On the other slides one panel is open and the other three are closed. The class is the only thing that changes; the geometry comes from three rules:

```html
    <row class="accordion">
      <column p-for="(p, i) in PANELS"
              class="{{ active === 0 ? 'panel card' : (i + 1 === active ? 'panel open' : 'panel') }}">
        <shape class="bg" morph-id="panel-{{ p.id }}" decorative />
        <p class="name" morph-id="name-{{ p.id }}">{{ p.tab }}</p>
```

```css
.accordion { flex: 1; gap: 8pt; }
.panel { position: relative; width: 104pt; padding: 12pt 10pt 10pt; gap: 2pt; }
.panel.card { flex: 1; padding: 14pt 14pt 12pt; gap: 4pt; }
.panel.open { flex: 1; padding: 14pt 16pt 12pt; }
```

A closed panel keeps 104 pt and the open one takes the rest. Each panel's background shape and name keep their `morph-id`s on every slide, and a closed panel's value and sparkline keep theirs while it stays closed, so Morph moves and resizes them. Each closed panel or card links directly to its slide. Select its background, heading or value to open it.

**Kiosk advance.** The deck turns off click advance, so the tabs and the panels are the only way to move, and `kiosk="true"` sets PowerPoint's kiosk show type. In a kiosk show PowerPoint takes input only from links and action buttons, and returns to the first slide after five minutes without input. Esc still ends the show:

```html
<deck title="Climate indicators explorer" author="presentlib examples" size="16:9" lang="en"
      advance-on-click="false" kiosk="true">
```

No slide advances on a timer, so the deck does not set `show-loop`. Browser playback applies neither setting.

**Reconcile, then derive.** `explorer.js` checks each file before it computes anything. Each carbon dioxide annual mean must be the mean of its twelve monthly means, within the 0.01 that rounding allows. The sea level rate fitted to every 10-day value must agree with the rate the publisher states in the file:

```js
  const rate = fit(first, last);
  check(Math.abs(rate - PUBLISHED_SEA_LEVEL_RATE) < 0.1, "the fitted sea level rate matches the published " + PUBLISHED_SEA_LEVEL_RATE + " mm a year");
```

Headlines are sentences in `tabs.json` with named figures:

```json
    "title": "The {streak} warmest years since {firstYear} are the last {streak}, {streakFrom} to {lastYear}",
```

`streak` is the largest *k* for which the *k* warmest years are exactly the last *k*:

```js
  const isRun = (k) => ranked.slice(0, k).every((r) => r.year > last.year - k) && ranked[k].annual < ranked[k - 1].annual;
  const streak = Math.max(0, ...range(1, 40).filter(isRun));
  check(streak >= 5, "the last years are the warmest on record");
```

A claim that only holds for some data is checked too. "Three times as fast" comes from `times()`, which stops the build when the ratio is not close to a whole number:

```js
function times(ratio) {
  const n = Math.round(ratio);
  check(n >= 2 && n <= 5 && Math.abs(ratio - n) < 0.25, "a rate ratio of " + ratio.toFixed(2) + " has no plain name");
  return ["", "", "twice", "three times", "four times", "five times"][n];
}
```

**Charts.** Each open panel has a native line chart with one value axis, a fixed range and round steps, and one direct label above its point. `label-interval` labels every 10th or 20th year, so the preview and PowerPoint label the same years. The decade summary is a bar chart with value labels and a hidden value axis:

```html
          <chart class="full" kind="line" categories="{{ p.chart.categories }}" show-legend="false" alt="{{ p.chart.alt }}">
            <series name="{{ p.name }}" color="{{ p.color }}" values="{{ p.chart.values }}" marker="none"
                    label-points="{{ p.chart.labelPoint }}" format="{{ p.chart.format }}" />
            <axis pos="left" min="{{ p.chart.min }}" max="{{ p.chart.max }}" major-interval="{{ p.chart.step }}"
                  title="{{ p.chart.title }}" />
            <axis pos="bottom" label-interval="{{ p.chart.every }}" />
            <data-labels visible="false" position="above" />
            <ref-line p-if="p.chart.ref" axis="left" value="{{ p.chart.ref.value }}" label="{{ p.chart.ref.label }}" />
          </chart>
```

`visible="false"` keeps the value labels off every other point; the one `label-points` label still takes the position.

```mermaid
flowchart LR
  Src[Published CSV files] -->|tools/fetch-data.py| Data[data/*.csv]
  Data --> JS[explorer.js: checks and figures]
  Tabs[tabs.json: wording] --> JS
  JS --> Loop[One slide per tab with p-for]
  Loop --> Flex[Flexbox sizes the tabs and panels]
  Loop --> Links[Tabs and panels link to slugs]
  Loop --> Morph[Stable morph-id values]
  Flex --> Deck[Editable PowerPoint deck]
  Links --> Deck
  Morph --> Deck
```

### What it shows

![Preview of the climate indicators explorer with the Temperature tab underlined and its panel open: global temperature from 1880 to 2025 labelled at the 2024 record of 1.28 °C, three facts and decade averages, between collapsed panels for carbon dioxide, sea level and Arctic sea ice](../images/guide/10-cookbook/morph-tabs.png)

*The Temperature tab. In PowerPoint Slide Show, touch another tab or a closed panel to open it; Morph moves the panels and the marker.*

![Preview of the explorer's overview slide: four equal cards for carbon dioxide, temperature, sea level and Arctic sea ice, each with its latest value, change, sparkline and finding](../images/guide/10-cookbook/morph-tabs-overview.png)

The deck has five slides, one per tab:

1. **Overview.** "Four public records agree: more carbon dioxide, more heat, higher seas, less ice." Four cards, each with the latest value, the change, a sparkline and the record's finding.
2. **Carbon dioxide.** "Carbon dioxide at Mauna Loa is rising 2.6 ppm a year, three times as fast as in the 1960s." Annual means 1959 to 2025, the November 2026 monthly mean, the rise since 1959, the 2025 seasonal swing and the rise per year in each decade.
3. **Temperature.** "The 12 warmest years since 1880 are the last 12, 2014 to 2025." Annual anomalies 1880 to 2025, labelled at the 2024 record, with 2026 so far and decade averages from the 1970s.
4. **Sea level.** "The sea is 101 mm higher than in 1993 and has risen 3.8 mm a year since 2013." Annual means 1993 to 2024, the fitted rate and the rate in each decade.
5. **Arctic sea ice.** "Arctic sea ice in September covers 25% less ocean than its 1981–2010 average." September extent 1979 to 2026 against the 1981 to 2010 average, the 2012 record low, the trend per decade and the March maximum.

Every slide has a source line for its record and the "not an official product" note. The speaker notes on the four record slides explain how their figures are computed.

### Design decisions

| Decision | Reason |
|---|---|
| One slide template over `VIEWS`, not five written-out slides | Adding a record means adding a row to `tabs.json`, a data file and its figures in `explorer.js`. The tabs, panels, links and Morph names follow. |
| The marker is a child of the active tab's column | The tab is as wide as its label, so the marker underlines the whole word at every label length. It is the deck's only selection marker. |
| One `morph-id="marker"` on every slide | Morph moves and recolours one shape from tab to tab instead of fading one out and another in. |
| `advance-on-click="false"` and no buttons | A touch on the stage does nothing; the tabs and the panels are the navigation. |
| Closed panels show the value, a sparkline and the finding | A closed panel is a preview, not an empty strip, and its sparkline morphs with the panel. |
| One colour token per record, used by the tab marker, the sparkline and the charts | The colour follows the record on every slide. The four colours were checked for colour-vision separation on white, and the text stays in the text inks. |
| Headlines in `tabs.json`, figures from `explorer.js` | The wording can be edited without touching the computation, and the build stops if a sentence names a figure that does not exist. |
| Fixed axis ranges with round steps | Each chart reads at a glance, and a check stops the build when new data falls outside the range. |
| The temperature chart labels the 2024 record, not the latest year | The headline is about the warmest years. In the preview a label on 2025 also sat on the line from 2024. |
| Temperature decades start in the 1970s | A negative bar's value label lands on the category labels. The 1960s average is −0.03 °C, so a check requires every decade bar to be positive. |

### Edge cases

- **A missing figure.** A `{name}` in `tabs.json` that `explorer.js` does not compute stops the build. With `{hottest}` in the temperature title: `data/ does not reconcile: temperature.title uses {hottest}, which the data does not provide`.
- **Duplicate slugs.** Two tabs with the same slug would give two slides the same name. The script stops with `data/ does not reconcile: every tab has its own slug`.
- **A link to a slide that does not exist.** `<a href="#two">` with no slide named `two` fails `lint --strict` with `slide link target "#two" was not found`. The slugs here come from the same rows as the slide names, so they cannot drift apart.
- **Duplicate Morph names.** Two elements with the same `morph-id` on one slide fail `lint --strict` with `Invalid morph-id 'x'. Use each morph-id only once per slide.` Prefix each `morph-id` with its role and the row's `id`.
- **New data.** When a new year arrives, a figure can move out of a chart's range, or a ratio can stop being near a whole number. Both stop the build instead of producing a wrong slide. Read every headline after a refresh.
- **A year in progress.** GISTEMP publishes 2026 month by month. Only complete years are charted; the months published so far appear as a fact, and only the last year may be incomplete.
- **Category labels count from the first year.** `label-interval="10"` on the carbon dioxide chart labels 1959, 1969 and so on, because the record starts in 1959. Round decades need a series that starts on one, as the temperature record does in 1880. Without `label-interval`, the preview leaves out overlapping labels by itself and PowerPoint picks its own interval.
- **Keyboard navigation.** `advance-on-click="false"` stops clicks on the stage, but in an ordinary show the keyboard still moves to the next slide. `kiosk="true"` makes PowerPoint ignore it too. Decompile reads the setting back into the `<deck>` attributes; `verify --native` does not compare it, so check it in PowerPoint under Slide Show, Set Up Slide Show.
- **Round trip.** `verify --native` checks that each slide's Morph transition and advance settings survive a decompile and rebuild. Test the links and the pacing in Slide Show.

### Adaptation checklist

1. Put each data set's derived CSV in `data/`, and record its URL, licence and retrieval date in `SOURCES.md`.
2. Add a row to `tabs.json` with a unique `id` and `slug`, a colour token and the wording, using `{name}` for every figure.
3. In `explorer.js`, reconcile the new file against its own totals or published figures, compute the figures the row names, and add its axes to `AXES` and `DECADE_AXES`.
4. Add the colour token to `explorer.css`, and check it against the other record colours for colour-vision separation.
5. Keep the closed panel width so the labels and the finding still fit; with more than five tabs, narrow `.panel` and shorten the labels.
6. Run strict lint with `--accessibility` and `--typography`, build the previews and look at every slide.
7. Run `verify --native`, then touch every tab and panel in PowerPoint Slide Show.

## Scenario 10: Decision brief for a CI pilot

### The problem

A deck that asks for a decision has to survive the question "how do you know?". "CI is slow" and "the checks keep failing" are complaints. A decision needs the wait in minutes, where those minutes go, what fails and how often, what a change would save, what it costs, and what happens if nobody changes anything. Typed by hand, those figures go stale with the next run. And a projection presented as a measurement misleads the person who has to approve it.

This brief asks the presentlib maintainer to approve a 20-run pilot for this repository's own continuous integration. It is four slides, in the four beats of a decision deck: the situation and its consequence, two causes, one fix for each cause, and the decision between the pilot and keeping the workflows as they are. Every figure comes from the repository's GitHub Actions history.

### The data

In [`decision-brief/`](../../examples/guide/10-cookbook/decision-brief/deck.html):

| File | Role |
|---|---|
| [`deck.html`](../../examples/guide/10-cookbook/decision-brief/deck.html) | Four slides. They place the figures `brief.js` computes and hold the headlines, which are claims and are written by hand. |
| [`data/ci-history.json`](../../examples/guide/10-cookbook/decision-brief/data/ci-history.json) | Every CI, Playground and Docs run created before 19 December 2026, one run per line: job and step times, per-browser test results and the reason each failed CI run stopped. |
| [`decision.json`](../../examples/guide/10-cookbook/decision-brief/decision.json) | The ask: owner, deadline, pilot length, the causes with their fixes, and the pilot's measures. |
| [`brief.js`](../../examples/guide/10-cookbook/decision-brief/brief.js) | Reconciliation checks, derived figures, the critical-path phases of each run and the projection. |
| [`styles.css`](../../examples/guide/10-cookbook/decision-brief/styles.css) | Type scale and the colour tokens for the phases and the CI outcomes. |
| [`tools/fetch-ci.py`](../../examples/guide/10-cookbook/decision-brief/tools/fetch-ci.py) | Rebuilds the JSON with the GitHub CLI. It only reads. |
| [`SOURCES.md`](../../examples/guide/10-cookbook/decision-brief/SOURCES.md) | Sources, licences, the checks and how each figure is computed. |

The history covers 8 to 17 December 2026: 48 CI runs, 18 Playground runs and 50 Docs runs. `tools/fetch-ci.py` reads three things for each run:

- `gh run list` and `gh run view <id> --json jobs`: the trigger, branch, commit, conclusion, and every job's and step's start and end time;
- the log of each browser-test job: Playwright's list reporter prints one line per test, with its browser, outcome and duration;
- the log of each failed CI job: the Clippy lint, the files rustfmt would change, or the failing test, and the `rustc` version the job installed.

The history is short. Nine days hold 13 passing Playground runs and 5 pushes to main, so it cannot show a trend with confidence. It does show which job sets the wait, what each phase costs, and which checks fail. The brief therefore asks for a measured pilot with pass marks, not a permanent change.

### Build it

```sh
deck=examples/guide/10-cookbook/decision-brief/deck.html
presentlib lint "$deck" --strict --accessibility --typography
presentlib build "$deck" --strict -o decision-brief.pptx --png decision-previews
presentlib verify --native "$deck"
```

The build reads only the committed files. To refresh the history, run the fetch script from the recipe folder with the GitHub CLI signed in to github.com:

```sh
cd examples/guide/10-cookbook/decision-brief
python3 tools/fetch-ci.py --raw ~/Library/Caches/ci-history --until 2026-12-19
```

`--raw` keeps every download, and `--offline` rebuilds the JSON from it without the network. `--until` fixes the window. Move it forward to bring in newer runs, then read every headline again.

### The core

**Reconcile, then derive.** `brief.js` checks the history before it computes anything. Each run must end with its last job, and its runner time must equal the sum of its jobs. Playground stages must start after the stage they need. Each browser-test job's per-browser outcomes must add up to the number of tests Playwright announced and match Playwright's own summary:

```js
  stage("e2e").filter((j) => j.tests).forEach((j) => {
    const b = j.browsers, count = (k) => sum(BROWSERS.map((x) => b[x][k]));
    check(j.startS <= j.testStartS && j.testStartS <= j.testEndS && j.testEndS <= j.endS, id + " test step sits inside its job");
    check(count("passed") + count("flaky") + count("failed") + count("skipped") === j.tests, id + " " + j.variant + " outcomes add up to its tests");
    ["passed", "failed", "flaky", "skipped"].forEach((k) => {
      check(count(k) === (j.summary[k] || 0), id + " " + j.variant + " " + k + " matches Playwright's summary");
    });
```

A miscounted test stops the build:

```text
data/ci-history.json does not reconcile: Playground run 50070048976 release outcomes add up to its tests
```

**Split each run along its critical path.** The browser-test job that ends last sets the pace. A run becomes the time to the end of the WebAssembly stage, then the web stage, then that job's setup, its test step and whatever follows. The test step is divided between the three browsers by their share of summed test time. The phases must add up to the run exactly:

```js
function phases(r) {
  const stage = (s) => r.jobs.filter((j) => j.stage === s);
  const wasmEnd = max(stage("wasm").map((j) => j.endS)), webEnd = max(stage("web").map((j) => j.endS));
  const crit = stage("e2e").reduce((a, j) => (j.endS > a.endS ? j : a));
  const step = crit.testEndS - crit.testStartS, ms = sum(BROWSERS.map((b) => crit.browsers[b].ms));
  const chromium = Math.round(step * crit.browsers.chromium.ms / ms), firefox = Math.round(step * crit.browsers.firefox.ms / ms);
  const p = {
    wasm: wasmEnd, web: webEnd - wasmEnd, setup: crit.testStartS - webEnd,
    chromium, firefox, webkit: step - chromium - firefox, wrap: r.endS - crit.testEndS,
  };
  check(sum(Object.values(p)) === r.endS, "Playground run " + r.id + " phases add up to its duration");
  return Object.assign(p, { step, tests: crit.tests });
}
```

The trace on the causes slide is a native stacked bar chart, one series per phase, so it opens in PowerPoint's Edit Data with its numbers:

```html
        <chart kind="stacked_bar" morph-id="trace" flex="1" categories="{{ traceChart.categories }}" gap-width="35" alt="{{ traceChart.alt }}">
          <plot-area x="0.17" y="0.02" w="0.80" h="0.79" />
          <series p-for="s in traceChart.series" name="{{ s.name }}" color="{{ s.color }}" values="{{ s.values }}"
                  show-values="{{ s.labels ? 'true' : 'false' }}" label-color="text" format="0.0" />
          <axis pos="bottom" min="0" max="10" major-interval="1" gridline-color="border" />
          <legend pos="bottom" />
        </chart>
```

**State the projection's method next to it.** The pilot's saving is computed from the same runs, under stated assumptions: each of the six shards keeps its variant's observed setup and clean-up and runs its browser's share of the observed test step. The slide calls it a projection and prints the method in its footer:

```js
  stage("e2e").forEach((j) => {
    const step = j.testEndS - j.testStartS, ms = sum(BROWSERS.map((b) => j.browsers[b].ms));
    BROWSERS.forEach((b) => {
      const test = Math.round(step * j.browsers[b].ms / ms), setup = j.testStartS - webEnd, post = j.endS - j.testEndS;
      shards.push({ browser: b, variant: j.variant, setup, test, post, total: setup + test + post });
    });
  });
  const slow = shards.reduce((a, s) => (s.total > a.total ? s : a));
```

**Keep causes and fixes in one list.** `decision.json` holds each cause beside its fix, and `brief.js` stops the build if a cause has no fix or a `[TBD: …]` placeholder survives into a handover build:

```json
  "causes": [
    {
      "id": "browsers",
      "cause": "Each browser job runs three browsers in turn",
      "fix": "Run each browser as its own job",
      "fit": "A variant × browser matrix in playground.yml: six jobs instead of two, each running one Playwright project. No test changes."
    },
```

```js
const CAUSES = D.causes.map((c, i) => {
  if (!c.fix || !c.fit) throw new Error("decision.json: cause " + (i + 1) + " has no resolution");
  return Object.assign({ n: i + 1 }, c);
});
const OPEN = JSON.stringify(D).match(/\[TBD:[^\]]*\]/g) || [];
if (OPEN.length && !D.draft) throw new Error("decision.json is unresolved: " + OPEN.join(", "));
```

**Let Morph show what each fix changes.** The causes and resolution slides share their layout, and each object keeps its `morph-id`: the numerals, the headings, the chart and each of the 48 cells of the CI strip. On the resolution slide the rustfmt and Clippy cells change from a fill to an outline, so Morph shows which runs the second fix would have stopped:

```html
          <shape p-for="c in CELLS" morph-id="{{ c.morph }}" bg="{{ c.fill }}" height="25pt" decorative />
```

```html
          <shape p-for="c in CELLS" morph-id="{{ c.morph }}" bg="{{ c.after }}" line="{{ c.line }}" height="25pt" decorative />
```

### What it shows

![Preview of the situation slide: a column chart of the 13 passing Playground runs from 13 to 17 December, rising from 6.7 to 9.0 minutes, beside three figures: 225 browser tests, 14.4 runner-minutes a run and 14 of 48 CI runs passed](../images/guide/10-cookbook/decision-brief-situation.png)

![Preview of the causes slide: a stacked bar trace of the five pushes to main, split into build, setup, Chromium, Firefox and WebKit tests and publishing, beside a strip of all 48 CI runs coloured by the check that failed](../images/guide/10-cookbook/decision-brief-causes.png)

![Preview of the resolution slide: the same five pushes projected with one job per browser, the saved time shown as a pale segment, beside the CI strip with the 26 rustfmt and Clippy failures drawn hollow](../images/guide/10-cookbook/decision-brief-resolution.png)

![Preview of the decision slide: Option A runs a 20-run CI pilot for 3.9 extra runner-minutes a run, Option B keeps the current workflows, above a table of the pilot's four pass marks](../images/guide/10-cookbook/decision-brief.png)

- **Situation.** A change to `crates/` now waits 9.2 minutes for its last check, up from 7.2, because the Playground workflow finishes last in every commit that starts all three workflows. The browser suite grew from 171 to 225 tests on 17 December. Each Playground run uses 14.4 runner-minutes, against 2.2 for a passing CI run. Only 14 of 48 CI runs passed, and the longest failing streak ran 30 runs over 38 hours.
- **Causes.** The trace splits each push to main into its phases: the test step is 37 to 61 percent of the run, with Chromium, Firefox and WebKit queued inside one job, and WebKit takes 43 percent of all browser-test time. A footnote names the setup outliers: a wasm-bindgen cache miss and a slow install of the browsers' system packages. The strip shows that 26 of the 34 failures stopped at rustfmt or Clippy. All 15 Clippy failures were one lint, `clippy::chunks_exact_to_as_chunks`, from the stable toolchain that CI installs on every run (Rust 1.100.1), and the 11 rustfmt failures came within 19 minutes.
- **Resolution.** With one job per browser, the projected median of the 17 December runs falls from 9.2 to 5.9 minutes, and the saved time stays visible as a pale segment. A pinned toolchain and a pre-push hook would have stopped the 26 runs drawn hollow. The other 8 failures still belong in CI.
- **Decision.** Option A runs the pilot for 3.9 extra runner-minutes a run, which costs nothing on a public repository's standard runners. Option B keeps the workflows and states what that means: about 9.2 minutes per change and format failures reported by CI. A table sets the pass marks: the median run, the test count per variant, rustfmt and Clippy failures in CI, and the extra runner time. The slide names the owner and the date and gives a stop rule.

### Design decisions

| Decision | Reason |
|---|---|
| Use the repository's own Actions history, read with `gh` | The data is real, public and about the thing being decided. The fetch script only reads. |
| Commit one run per line, plus a fetch script with a download cache | The build stays offline and the diff of a refresh is readable. GitHub expires job logs, so the cache is what can rebuild old per-browser results. |
| Reconcile against Playwright's own summary | Counting test lines from a log is fragile. A second count from the same log catches a parsing error. |
| Split runs along the critical path, not by summing jobs | The release and debug jobs run side by side. Adding them would double-count the wait. |
| Label the projection and print its method on the slide | A saving that has not happened yet is an estimate. The pilot's pass marks test it. |
| Medians, not means | With 4 runs on the last day, one slow runner would move a mean. |
| Greys and sand for build and setup, three greens for the browsers | The browser tests read as one block, which is the first cause. Neighbouring colours were checked for colour-vision separation. |
| One cell per CI run, in time order | The strip shows how many runs failed, at which check and when. The rustfmt burst and the Clippy streak are visible without a second chart. |
| Morph between causes and resolution, with the same IDs | Each fix lands where its cause was, and only the cells the fix would stop change. |
| Option B is a real choice | Keeping the workflows saves runner time and leaves the toolchain alone. The slide names that cost and the wait it accepts. |
| No click-buttons and no eyebrow labels | The brief is read in order and may be forwarded. The decision slide names the owner, the date, the cost and the stop rule on its own. |

### Edge cases

- **A short history.** Nine days and 13 passing Playground runs support "which job sets the wait" and "which checks fail", not a growth rate. The brief compares the last day with the days before it and asks for a pilot. With a longer history, compare weeks instead.
- **The projection is conservative in one way and optimistic in another.** Each shard keeps the full setup, which installs system packages for all three browsers, so a single-browser shard is likely faster. It also assumes a browser's tests take the same time on their own as in a shared job, which runner contention can change. The pilot measures both.
- **The next long pole.** With sharding, the Rust job in the CI workflow (3.8 to 4.5 minutes on 17 December) is close behind the projected Playground run. Check it before you promise more.
- **Runner minutes are not free everywhere.** Standard GitHub-hosted runners are free for public repositories. A private repository pays per minute, so price the extra runner time before you adapt the cost line.
- **Times are UTC**, as GitHub reports them. Day boundaries in another time zone can move a run to the previous or the next day.
- **Editorial headlines.** The expressions keep the numbers current, but "now waits", "up from" and "the browsers run in turn" are claims. Read every headline again after a refresh.

### Adaptation checklist

1. Point `REPO` and `WORKFLOWS` in `tools/fetch-ci.py` at your repository and workflows, and change `CI_STEPS` and the stage names to match your jobs.
2. Run the fetch script with `--until` set to the date of your snapshot, and keep the `--raw` folder.
3. Replace the reconciliation checks in `brief.js` with the rules your workflows guarantee, such as `needs:` order or test counts.
4. Rewrite the causes, fixes and measures in `decision.json`. Set the owner, the date and the pass marks with the person who decides, and keep Option B something they could choose.
5. Rewrite the headlines and notes in `deck.html` for your figures, and keep the projection's method on the slide that shows it.
6. Run strict lint with `--accessibility` and `--typography`, then build and native verification, and read every slide against the data.

## Choosing what to automate

Generate charts, table rows and calculated figures from the source that owns them. Write the claims and the speaker notes by hand, because they need judgement. A native chart lets recipients edit data in PowerPoint, but those edits do not survive the next build. Apply changes that should persist to the CSV or other source.

## See also

- [HTML reference](../html-reference.md): elements, templates and layouts, accessibility metadata.
- [CSS reference](../css-reference.md): theme tokens, `:root` variables and layout properties.
- [JavaScript and templates](../js-templates.md): `loadCSV`, `p-for`, `p-if`, components and sandbox limits.
- [API reference](../api-reference.md): `build`, `lint`, `inspect`, `verify` and their flags.
- [Chapter 2](02-layout-and-styling.md), [3](03-content.md), [4](04-data-visualization.md), [5](05-data-driven-decks.md), [6](06-structure-and-presentation.md), [7](07-templates-and-reuse.md) and [8](08-integration.md) for each feature in depth.
