# 10. Cookbook

The earlier chapters teach one feature family at a time. This chapter combines them into seven complete decks you can copy and adapt, then points to two larger reference decks.

| I need to... | Scenario | Chapters combined |
|---|---|---|
| Refresh a recurring report from a data extract | [Quarterly report from CSV](#scenario-1-quarterly-report-from-csv) | [05](05-data-driven-decks.md), [04](04-data-visualization.md), [06](06-structure-and-presentation.md), [02](02-layout-and-styling.md) |
| Tell a story and make an ask | [Pitch deck](#scenario-2-pitch-deck) | [02](02-layout-and-styling.md), [03](03-content.md), [04](04-data-visualization.md), [06](06-structure-and-presentation.md) |
| Deliver decks that must use the company template | [Branded deck on a template](#scenario-3-branded-deck-on-a-template) | [07](07-templates-and-reuse.md), [02](02-layout-and-styling.md), [06](06-structure-and-presentation.md) |
| Keep an interactive roadmap current as milestones change | [Data-driven interactive Morph deck](#scenario-4-data-driven-interactive-morph-deck) | [02](02-layout-and-styling.md), [05](05-data-driven-decks.md), [06](06-structure-and-presentation.md) |
| Play a long, sourced story on its own, like a film | [Self-running cinematic film](#scenario-5-self-running-cinematic-film) | [02](02-layout-and-styling.md), [03](03-content.md), [05](05-data-driven-decks.md), [06](06-structure-and-presentation.md) |
| Present a company's published results with dense infographics | [Annual results review from published statements](#scenario-6-annual-results-review-from-published-statements) | [04](04-data-visualization.md), [05](05-data-driven-decks.md), [02](02-layout-and-styling.md), [06](06-structure-and-presentation.md) |
| Ask a director to choose between a pilot and a change to the release plan | [Decision brief for a test pilot](#scenario-7-decision-brief-for-a-test-pilot) | [04](04-data-visualization.md), [05](05-data-driven-decks.md), [06](06-structure-and-presentation.md) |

Every scenario folder is self-contained. It copies nothing from other chapters, so you can copy a folder out of the repository and build it. All commands below run from the repository root with `presentlib` on `PATH`.

```mermaid
flowchart LR
  subgraph S1[Scenario 1: Quarterly report]
    A1[metrics.csv] --> A2[script derives figures] --> A3[charts, table and insights]
  end
  subgraph S2[Scenario 2: Pitch deck]
    B1[Theme and components] --> B2[Diagram, chart and SmartArt] --> B3[Animation, transitions and notes]
  end
  subgraph S3[Scenario 3: Branded deck]
    C1[template-source.html] --> C2[brand-template.pptx] --> C3[Slides bound to placeholders]
  end
  subgraph S4[Scenario 4: Interactive Morph deck]
    D1[tabs.json] --> D2[script computes slide states] --> D3[Linked slides with Morph]
  end
  subgraph S5[Scenario 5: Self-running film]
    E1[Narration and facts in JSON] --> E2[reading time sets every cue] --> E3[Scenes that advance on their own]
  end
  subgraph S6[Scenario 6: Annual results review]
    G1[Statement lines in JSON] --> G2[script reconciles and derives figures] --> G3[Flows, map, charts and table]
  end
  subgraph S7[Scenario 7: Decision brief]
    G1[CI timing data] --> G2[Causes and fixes] --> G3[Pilot or revised release plan]
  end
```

## Scenario 1: Quarterly report from CSV

**Problem.** A report is rebuilt every period from a spreadsheet export. Retyping figures, redrawing charts and re-checking totals by hand wastes time and introduces mismatches between slides.

**Files.** [`deck.html`](../../examples/guide/10-cookbook/quarterly-report/deck.html) and [`metrics.csv`](../../examples/guide/10-cookbook/quarterly-report/metrics.csv).

```sh
presentlib lint  examples/guide/10-cookbook/quarterly-report/deck.html --strict --accessibility
presentlib build examples/guide/10-cookbook/quarterly-report/deck.html --strict \
  -o report.pptx --svg report-preview
```

**Features combined.**

- `loadCSV` and one `<script>` that derives every figure ([chapter 5](05-data-driven-decks.md)).
- A custom `insight` component with a `<slot />`, plus built-in `stat` ([chapter 5](05-data-driven-decks.md)).
- `p-if` to switch the churn sentence between two states, and `p-for` to generate table rows.
- Native column and line charts with `alt` text, and a table ([chapter 4](04-data-visualization.md)).
- `<section>`, `<footer>` with `<slide-number />`, and speaker notes ([chapter 6](06-structure-and-presentation.md)).

### The core: load once, derive everything

```html
<script>
  export const rows = loadCSV("metrics.csv");
  const sum = (key) => rows.reduce((total, r) => total + r[key], 0);
  export const margin = Math.round(((sum("revenue") - sum("cost")) / sum("revenue")) * 100);
  export const months = rows.map(r => r.month).join(", ");
  export const revenueSeries = rows.map(r => r.revenue).join(", ");
  export const watch = rows.filter(r => r.churned > 12);
</script>

<chart kind="column" categories="{{ months }}" alt="...">
  <series name="Revenue ($M)" values="{{ revenueSeries }}" />
</chart>
<tr p-for="t in table"><td>{{ t.month }}</td><td>{{ t.margin }}%</td></tr>
```

The script runs at build time. The `.pptx` contains no JavaScript, only the resulting text, native charts and table cells. Chart `categories` and `values` take comma-separated text, so the script joins arrays into strings.

```mermaid
flowchart LR
  Csv[metrics.csv] -->|loadCSV| Rows[rows]
  Rows --> Derived[growth, margin, best month, watch list]
  Derived --> Text[Headline and insight cards]
  Derived --> Chart[Native charts]
  Derived --> Table[Table rows with p-for]
  Text --> Pptx[report.pptx]
  Chart --> Pptx
  Table --> Pptx
```

![Preview of the trend slide of the quarterly report, a native column chart of revenue and cost](../images/guide/10-cookbook/quarterly-trend.png)

*The trend slide of the quarterly report: revenue and cost columns for six months, produced from `metrics.csv`. This is a preview rendered by presentlib, not a PowerPoint screenshot.*

### What the example does and why it matters

- **Headline from data.** The title `Revenue grew {{ growth }}% across the half` is computed. When the CSV changes, the claim changes with it, so a headline can no longer disagree with the chart.
- **Best month and churn watch-list from data.** `best` and `watch` are found by `reduce` and `filter`. The churn threshold is one constant, `churnLimit`.
- **Two `p-if` paragraphs with opposite conditions.** There is no `else` in the template language, so the example writes `watch.length > 0` and `watch.length == 0`.
- **Sections.** The slides are grouped into `Summary`, `Trends` and `Detail`, which shows as native PowerPoint sections. Sections do not change layout.

Result with the supplied CSV: 4 slides, `$27.7M` revenue, 47% growth, 29% margin, 61 customers lost, and April flagged as the only month above the churn limit of 12.

### Design decisions

| Decision | Reason |
|---|---|
| One script block at the top, no logic in the slides | The slides stay readable markup. A reviewer checks arithmetic in one place. |
| Derived columns computed once in `table` | `toFixed` and margin rounding happen once, so every slide that shows them agrees. |
| Native chart instead of an image | Recipients can open **Edit Data** in PowerPoint. Edits that should survive the next build belong in the CSV. |
| `alt` on charts | `lint --accessibility` reports charts without a description. The text can use `{{ }}`. |
| `insight` as a component | The two cards share one structure and style. A third card is one more tag. |

### Alternative: no data loading

Without the script, the same deck needs the numbers typed in four places (cards, headline, chart attributes and table rows). Each period you edit all four, and nothing stops them drifting. With the CSV the edit is one file. A misspelt column name is not an error: a missing property on an object gives an empty string (see [JavaScript and templates](../js-templates.md#errors)), so check the rendered numbers after any rename. See the before and after in [chapter 5](05-data-driven-decks.md).

### Edge cases

- **Empty CSV cells stay `""`.** `loadCSV` converts only values that parse as numbers. `total + ""` concatenates text in JavaScript, so guard or convert a column before summing it if it can be empty.
- **Paths are relative to the main deck.** `loadCSV("metrics.csv")` resolves against `deck.html`'s directory. Absolute paths and paths containing `..` are rejected.
- **The script has a 500 ms budget** for the whole expansion. Pre-aggregate very large extracts before they reach the deck.
- **The `p-for` table has a fixed slide height.** Six rows fit in the supplied CSV. If the period grows, check the slide with `build --svg`, or split the table over two slides with a second `p-for` over a slice, such as `table.slice(0, 6)`.
- **`{{ }}` is never interpolated in `<style>`.** To colour from data, set the value in an attribute, as the `insight` component does with `color="{{ accent }}"`.
- **Component attributes named like JavaScript reserved words** (`class`, `for`, `default`) can fail. The `insight` props are `label`, `value` and `accent` for that reason.

### Adaptation checklist

1. Replace `metrics.csv`. Keep the column names, or rename them in the script in one pass.
2. Keep rows in chronological order. `first` and `last` depend on it.
3. Update the title, `author`, `company` and footer text.
4. Change `--accent` in `:root` and the series colours to your palette.
5. Decide the churn threshold, or replace the watch-list with the exception that matters to you.
6. Re-read every narrative sentence. A computed headline is still an editorial claim.
7. Run `lint --strict --accessibility`, then `build --strict --svg` and look at every slide.

## Scenario 2: Pitch deck

**Problem.** A pitch has few slides and a lot of design. It must stay consistent, show a product flow and a roadmap, and carry the presenter's script.

**Files.** [`deck.html`](../../examples/guide/10-cookbook/pitch-deck/deck.html).

```sh
presentlib lint  examples/guide/10-cookbook/pitch-deck/deck.html --strict --accessibility
presentlib build examples/guide/10-cookbook/pitch-deck/deck.html --strict \
  -o pitch.pptx --svg pitch-preview
presentlib dev examples/guide/10-cookbook/pitch-deck/deck.html
```

**Features combined.**

- Dark theme, one `:root` accent variable and a small set of classes ([chapter 2](02-layout-and-styling.md)).
- `row` and `column` with `flex` for the card rows and the chart plus statistics split ([chapter 2](02-layout-and-styling.md)).
- A `benefit` component using `<icon>` ([chapters 3](03-content.md) and [5](05-data-driven-decks.md)).
- A Mermaid `<diagram>` that becomes native shapes and connectors ([chapter 3](03-content.md)).
- A line chart and `stat` figures ([chapter 4](04-data-visualization.md)).
- A native `<smartart>` roadmap ([chapter 4](04-data-visualization.md)).
- A deck-wide Fade transition, per-slide Push with an exact duration, and grouped cards with CSS animation presets. Each slide has `<notes>` ([chapter 6](06-structure-and-presentation.md)).

### Key fragments

```html
<style>
  .problem-card { animation: pptx-entrance-fade 350ms; }
  .follow-on { animation-trigger: after-previous; }
</style>

<!-- Inside the Problem slide -->
<box class="card problem-card" flex="1" group style="animation-order: 1">...</box>
<box class="card problem-card follow-on" flex="1" group style="animation-order: 2">...</box>

<!-- Roadmap as native, editable SmartArt -->
<smartart type="chevron" quick-style="gradient" color-scheme="colorful" height="130pt"
          alt="Roadmap in four steps: pilot, launch, scale and break-even.">
  <item title="Q1: Pilot">Five carriers live</item>
  ...
</smartart>
```

```mermaid
flowchart LR
  P[Problem: three cards fade in] --> S[Solution: three benefit cards]
  S --> A[Architecture: flowchart diagram]
  A --> T[Traction: chart and stats]
  T --> R[Roadmap: SmartArt]
```

![Preview of the pitch deck architecture slide, a flowchart drawn from text as shapes and connectors](../images/guide/10-cookbook/pitch-architecture.png)

*The architecture slide of the pitch deck: a flowchart written as text and laid out by presentlib. This is a preview rendered by presentlib, not a PowerPoint screenshot.*

![Preview of the pitch deck roadmap slide, a four-step chevron SmartArt](../images/guide/10-cookbook/pitch-roadmap.png)

*The roadmap slide of the pitch deck: four chevron steps from native SmartArt. This is a preview rendered by presentlib, not a PowerPoint screenshot.*

### What the example does and why it matters

- **Slide 2, Problem.** Three big-number cards fade in in order. The first card starts on click, the others follow it automatically (`after-previous`), so the presenter clicks once.
- **Slide 3, Solution.** One `benefit` component is used three times. Changing the card style means editing the component.
- **Slide 4, Architecture.** The flowchart is text in the file. The layout engine places and routes it, and the result is editable shapes in PowerPoint.
- **Slide 5, Traction.** A chart takes two thirds and three `stat` figures one third. The numbers carry the claim and the chart carries the shape.
- **Slide 6, Roadmap.** SmartArt lets a non-author change the text in PowerPoint when dates move, without rebuilding.
- **Speaker notes.** Every slide has `<notes>`. The slide shows the point and the notes hold what to say.

### Design decisions

| Decision | Reason |
|---|---|
| Animation only on the Problem slide | Reveal where the sequence is the message. Elsewhere it adds clicks. |
| `after-previous` for the second and third card | One click reveals the whole sequence. |
| 350 ms Fade by default, 550 ms Push into Solution and Traction, `transition="none"` on Ask | The two pushes mark changes in the topic, and the final ask appears immediately. |
| Icons marked `decorative` | The card heading already names each benefit, so a screen reader should skip the glyph. |
| `alt` on the diagram, chart and SmartArt | `lint --accessibility` flags these without a description. |
| SmartArt for the roadmap, shapes for the flow | A process list fits SmartArt. A branching flow needs connectors, so it is a diagram. |

### Alternative: hand-placed shapes

Drawing the flow with positioned boxes and connectors needs coordinates for every node and rerouted arrows when a label grows. The `<diagram>` form states only the relationships. See the before and after in [chapter 3](03-content.md).

### Edge cases

- **Row alignment changes card height.** With `align="start"` on a row, cards are only as tall as their content, so cards with different text lengths end up uneven. The Problem row omits it so the cards stretch to the same height, and omits `flex="1"` so the row does not fill the slide. This was found by reviewing the rendered slides.
- **Rehearse the Problem slide.** In Studio Presenter or PowerPoint Slide Show, advance once and check that all three cards fade in as complete groups. `animation-order` sets their order. `animation-trigger` lets the second and third cards follow automatically.
- **Mermaid is a subset.** A Mermaid syntax error is reported as a lint warning (see [chapter 3](03-content.md)). Keep `--strict` on.
- **Unknown icon names render nothing.** The names in the example are built-in Lucide names.
- **Component props arrive as strings.** `{{ icon }}` is passed through as text.
- **SmartArt text must fit.** `lint` reports items whose text does not fit, so shorten labels or raise `height`.

### Adaptation checklist

1. Replace the copy and the three problem statistics. Keep each number on one line.
2. Change `--accent` and the `theme` (`default`, `plex` or `dark`).
3. Rewrite the flowchart. Keep node labels short.
4. Replace the traction numbers, the chart categories and the `stat` figures together, and keep their units consistent.
5. Rewrite the notes last. They are the part reviewers skip.
6. Run `lint --strict --accessibility` and review each SVG.

## Scenario 3: Branded deck on a template

**Problem.** The organisation requires its own `.pptx` template. Slides must inherit its theme, fonts, masters and layouts, and text must land in native placeholders instead of free-floating text boxes.

**Files.** In [`branded-deck/`](../../examples/guide/10-cookbook/branded-deck/deck.html):

| File | Role |
|---|---|
| [`deck.html`](../../examples/guide/10-cookbook/branded-deck/deck.html) | The content deck. It sets `template="brand-template.pptx"`. |
| [`template-source.html`](../../examples/guide/10-cookbook/branded-deck/template-source.html) | A presentlib deck that defines three `<layout>` elements. |
| [`make-template.py`](../../examples/guide/10-cookbook/branded-deck/make-template.py) | Adds placeholders and brand colours and fonts to the built file. |
| [`make-template.sh`](../../examples/guide/10-cookbook/branded-deck/make-template.sh) | Runs the two steps above. |
| `brand-template.pptx` | The generated template. It is build output and is not stored in the repository. Generate it with `make-template.sh` before building `deck.html`, and regenerate it instead of editing it by hand. |

**Features combined.** `template=`, `<slide layout="...">` by template layout name, `placeholder="title"`, `subTitle`, `body` and `idx:N`, theme inheritance, and `<layout>` as the way to author a template ([chapter 7](07-templates-and-reuse.md), [chapter 2](02-layout-and-styling.md) and [chapter 6](06-structure-and-presentation.md) for notes and transitions).

### Generating the template

No hand-made binary is committed. The template is built from a presentlib deck, so run this step first. `deck.html` fails to build until `brand-template.pptx` exists:

```sh
# From the repository root, with presentlib on PATH
bash examples/guide/10-cookbook/branded-deck/make-template.sh
```

which runs:

```sh
presentlib build examples/guide/10-cookbook/branded-deck/template-source.html --strict -o "$work/base.pptx"
python3 examples/guide/10-cookbook/branded-deck/make-template.py "$work/base.pptx" \
  examples/guide/10-cookbook/branded-deck/brand-template.pptx
```

Why two steps. In this run, a deck-level `<layout name="Content">` was written to the file as a real slide layout (`ppt/slideLayouts/slideLayout2.xml`, `<p:cSld name="Content">`) with its shapes, such as the thin colour rail. But the layout contained no placeholder shapes, and the theme used presentlib's own colours and fonts. A corporate template needs both, so `make-template.py` (standard library only) adds:

- `title`, `subTitle` and `body` placeholders with fixed positions to each layout, selected by layout name.
- Brand values for `accent1`, `accent5` and `accent6` in the theme, and `Georgia` and `Arial` as heading and body fonts.

If you already have a corporate `.pptx` or `.potx`, skip this section and point `template=` at it.

```mermaid
flowchart LR
  Src[template-source.html with three layout elements] -->|presentlib build| Base[base.pptx]
  Base -->|make-template.py adds placeholders, colours and fonts| Tpl[brand-template.pptx]
  Tpl -->|template attribute| Deck[deck.html]
  Deck -->|presentlib build --strict| Out[Branded deck.pptx]
```

No slide preview is shown for this scenario. The generated template is not stored in the repository, and in this run the preview did not draw the template layout's artwork (see the edge cases below), so a preview would not show what PowerPoint shows.

### The content deck

```html
<deck title="Project Atlas: steering update" template="brand-template.pptx" size="16:9">
  <slide name="Title" layout="Title Slide">
    <h1 placeholder="title" font-size="40">Project Atlas steering update</h1>
    <p placeholder="subTitle" class="lead">Programme status for the quarter</p>
  </slide>

  <slide name="Next steps" layout="Two Content">
    <h1 placeholder="title">Decisions needed</h1>
    <box placeholder="idx:1" class="card">...</box>
    <box placeholder="idx:2" class="card">...</box>
  </slide>
</deck>
```

### What the example does and why it matters

- **Theme inheritance.** The deck has no `theme` attribute, so the template's theme colours and fonts become the deck theme. The `primary` token resolves to the template's `accent1` (`#0B6E69`), `orange` to `accent6` and `red` to `accent5`. The headings render in Georgia and the body in Arial, with no font declarations in the deck.
- **Layout by name.** `layout="Title Slide"` selects the template layout, case-insensitively. Layouts and masters are copied unchanged into the output.
- **Placeholders.** `placeholder="title"` places the element at the layout placeholder's position and size and writes it as a native placeholder. Slide 3 uses `idx:1` and `idx:2` for the two content areas. Elements without a `placeholder` lay out normally.
- **Result.** Slide 1 has `title` and `subTitle` placeholders, slide 2 a `title`, and slide 3 a `title` plus `body` idx 1 and 2 (checked in `ppt/slides/slideN.xml`).
- **Why it matters.** Restyling the brand means regenerating or replacing one file. The content deck does not change.

### Design decisions

| Decision | Reason |
|---|---|
| Template generated from a deck | The workflow is reviewable text, and the template can be rebuilt in CI. |
| Layout names match standard PowerPoint names (`Title Slide`, `Content`, `Two Content`) | Readers and tools expect these names. |
| Content deck holds no theme, font or colour overrides | Overrides would fight the template. The `.card` class uses only theme tokens. |
| `placeholder` on the heading and the body container | The title becomes a native title placeholder. A `box` with children can fill a body placeholder. |

### Alternative: no template, one deck-level `<layout>`

When PowerPoint masters are not required, define `<layout name="content"><slot /></layout>` in the deck and use `<slide layout="content">`. That is the same mechanism that `template-source.html` uses to author the template, but the output has no corporate theme or placeholders. Choose a template when the organisation provides one. Choose a deck-level `<layout>` for repeated structure in a standalone deck. See [chapter 7](07-templates-and-reuse.md).

### Edge cases

Observed in this environment, with `presentlib lint ... --strict`:

- **Unknown layout name.** `<slide layout="Nope">` with a template gave `warning: <slide> references unknown layout 'Nope'` and exit code 1 under `--strict`.
- **Template and deck layout together.** A deck with `template=` and a `<layout>` used by a slide gave `warning: HTML layout 'x' cannot be used with a corporate template` and exit code 1. Use the template's layouts or drop the template.
- **Theme tokens beyond the six accents keep built-in values.** `green`, `neutral` and others are not mapped from the template. The deck's `stat` figure for `green` still uses the built-in green. Set a custom token in `:root` (for example `--green: #...`) if you need it to match.
- **Preview versus PowerPoint.** In this run the SVG and PNG preview from `build --svg` and `--png` did not draw the template layout's rail shape. A LibreOffice render made by `presentlib verify` did. Judge template artwork in the real viewer, not only in the preview.
- **Templates are read from disk.** They are not available in the WebAssembly build.
- **`--template FILE` overrides** `<deck template>`, so CI can swap the template without editing the deck.

`presentlib verify` needs LibreOffice. It was run on this deck in this environment (`soffice` was present) and produced a PDF with the layout, fonts and placeholders as expected.

### Adaptation checklist

1. Start from your own `.pptx` or `.potx`, or edit `template-source.html` and `make-template.py` for the layouts, positions, colours and fonts you need.
2. Keep layout names unchanged between the template and every `<slide layout>`.
3. Put `placeholder` on exactly the elements that should become native placeholders.
4. Remove `theme`, font and colour overrides from the content deck.
5. Rebuild the template after any brand change, then run `lint --strict` on the deck.
6. Open the result in PowerPoint and confirm the text sits in the placeholders you expect.

## Scenario 4: Data-driven interactive Morph deck

**Problem.** A roadmap uses the same tabs and milestones across five slides. Editing each slide by hand can leave highlights out of place, links pointing to old destinations, and PowerPoint's `!!` names out of sync.

**Files.** [`deck.html`](../../examples/guide/10-cookbook/morph-tabs/deck.html) and [`tabs.json`](../../examples/guide/10-cookbook/morph-tabs/tabs.json).

```sh
presentlib lint examples/guide/10-cookbook/morph-tabs/deck.html --strict --accessibility
presentlib build examples/guide/10-cookbook/morph-tabs/deck.html --strict \
  -o orbital-relay.pptx --svg orbital-relay-svg --png orbital-relay-png
presentlib verify --native examples/guide/10-cookbook/morph-tabs/deck.html
presentlib dev examples/guide/10-cookbook/morph-tabs/deck.html
```

**Features combined.**

- Flexbox accordion layout (`.panel` at `72pt` vs. `.panel.open` at `flex: 1`) with layered `box-shadow` depth and gradients ([chapter 2](02-layout-and-styling.md)).
- A `loadJSON` script and nested `p-for` / `p-if` loops to generate the cover and all five accordion states with zero coordinate math ([chapter 5](05-data-driven-decks.md)).
- Full-height clickable tab spines (`<a href="#...">`), object Morph, and speaker notes ([chapter 6](06-structure-and-presentation.md)).

### The core: let Flexbox compute accordion geometry, loop slides with `p-for`

Each JSON row describes one phase, including its tonal gradient stops, accent, summary, two KPI figures, and speaker notes. Instead of calculating `x` coordinates in JavaScript, a Flexbox `<row class="accordion">` lays out all five `<box>` panels: collapsed panels use `.panel` (`width: 72pt`) and the active panel adds `.open` (`flex: 1`). Every panel carries stable `morph-id` values (`panel-{{ t.id }}`, `bar-{{ t.id }}`, `num-{{ t.id }}`, `vlabel-{{ t.id }}`), so PowerPoint and Studio sweep the vertical curtains across the canvas smoothly.

```html
<script>
  export const tabs = loadJSON("tabs.json").map((t) => ({
    ...t,
    grad: `linear-gradient(165deg, ${t.bgTop} 0%, ${t.bgBottom} 100%)`,
  }));
</script>

<slide p-for="(active, activeIdx) in tabs" name="{{ active.slug }}"
       transition="morph" transition-option="objects" transition-duration="750ms">
  <row class="accordion">
    <box p-for="(t, idx) in tabs" class="{{ idx === activeIdx ? 'panel open' : 'panel' }}">
      <shape class="bg" style="background: {{ t.grad }};" morph-id="panel-{{ t.id }}" />
      <shape class="bar" fill="{{ t.accent }}" morph-id="bar-{{ t.id }}" />
      <p class="num" morph-id="num-{{ t.id }}">{{ t.num }}</p>
      <a p-if="idx !== activeIdx" href="#{{ t.slug }}"><shape class="hit" /></a>
      <!-- Editorial content rendered inside the active panel with p-if -->
    </box>
  </row>
</slide>
```

```mermaid
flowchart LR
  Data[tabs.json] --> Script[Build tonal gradients]
  Script --> Loop[Generate five slides with p-for]
  Loop --> Flex[Flexbox sizes .panel vs .panel.open]
  Loop --> Links[Link each collapsed spine to its slug]
  Loop --> Morph[Reuse Morph names across states]
  Flex --> Deck[Editable PowerPoint deck]
  Links --> Deck
  Morph --> Deck
```

![Orbital Relay Phase 03 expanded between two collapsed vertical tabs on the left and two on the right](../images/guide/10-cookbook/morph-tabs.png)

*Phase 03 of the Orbital Relay accordion. In Studio Presenter or PowerPoint Slide Show, click any vertical strip to sweep the panels left or right and open that phase.*

### What the example does and why it matters

- **Closed-book cover.** All five color-graded vertical tabs park along the right edge (`600..960pt`) alongside the hero title. Advancing or clicking **Open Phase 01** sweeps the first panel open across the canvas.
- **Five full-height accordion slides.** Every slide renders all five `540pt`-tall panels with cast shadows (`box-shadow`) and rotated vertical spine labels. Switching tabs slides the intervening curtains across the entire slide.
- **Editorial content band.** The active panel renders a giant tonal watermark numeral, headline, summary, dual KPI figures, and a `← COVER` return link, while speaker notes give the presenter a discussion cue.

### Design decisions

| Decision | Reason |
|---|---|
| Use Flexbox `.panel` / `.panel.open` instead of manual `x` math | Adding or resizing a tab updates every slide automatically without coordinate drift. |
| Put `morph-id` on `<shape class="bg">` inside `<box class="panel">` | `presentlib` requires `morph-id` on a single editable element or explicit `<group>`, not a layout container. |
| Use each row's `slug` for slide names and full-height `<a href>` hitboxes | Clicking anywhere along a collapsed vertical strip jumps straight to that phase, even if phases are reordered. |
| Derive `morph-id` values from each row's `id` | Editing a title or label leaves its PowerPoint `!!` Morph match intact. |

### Alternative: static Morph in Playground

The **Interactive 5-tab deck** uses the same `.panel` / `.panel.open` Flexbox accordion pattern with each slide written out statically in HTML and CSS. Choose that version when you want to edit and present directly in Playground. [Static example](../../playground/src/examples/morph-tabs/deck.html)

### Edge cases

- **Duplicate Morph names.** Duplicate `morph-id` values on a single slide fail strict builds. Prefix every Morph ID by role (`panel-`, `bar-`, `num-`, `vlabel-`) plus the row's unique `id`.
- **Objects outside the slide.** Keep every bounding box within the 960 by 540 pt canvas. Rotated vertical labels are wrapped in in-bounds `72pt × 160pt` inline `<svg>` elements so `lint --strict` passes with zero warnings.
- **Build-time scripts in the browser.** Playground compiles hand-written states. Generate the JSON-driven slides with the CLI or Studio.
- **Rehearsal versus round trip.** `verify --native` checks the saved transition settings after decompiling and rebuilding the PPTX. Test the tab destinations and pacing in a presenter.

### Adaptation checklist

1. Replace the five rows in `tabs.json` with your phases. Keep their `id` and `slug` values unique and stable.
2. Adjust each row's `bgTop`, `bgBottom`, `watermark`, and `accent` colors to match your brand's tonal ramp.
3. Keep `shortLabel` concise enough to fit inside the vertical `160pt` spine.
4. Run strict lint and native verification, then click through the vertical tabs in Studio Present and PowerPoint Slide Show.

## Scenario 5: Self-running cinematic film

**Problem.** A history, a launch review or a product story has to play on its own: in a lobby, before a keynote or as a recorded walk-through. It still has to carry dozens of facts per scene. If every fact appears at once, nobody can read the scene. If every effect is timed by hand, the timing breaks as soon as one sentence changes.

**Files.** [`deck.html`](../../examples/guide/10-cookbook/escape-velocity/deck.html) links one scene file, stylesheet and script per chapter from [`chapters/`](../../examples/guide/10-cookbook/escape-velocity/chapters) and one JSON file per chapter from [`data/`](../../examples/guide/10-cookbook/escape-velocity/data).
- [`film.js`](../../examples/guide/10-cookbook/escape-velocity/film.js) holds the film's timeline, reading-time and path helpers, built on [`presentlib.motion`](../js-templates.md#motion-helpers).
- [`art.js`](../../examples/guide/10-cookbook/escape-velocity/art.js) draws the vector artwork.
- [`components.html`](../../examples/guide/10-cookbook/escape-velocity/components.html) defines the letterbox, narration track and starfield.
- [`assets/`](../../examples/guide/10-cookbook/escape-velocity/assets) holds 25 NASA photographs and a public-domain Statue of Liberty cut-out from Wikimedia Commons, each listed in [`CREDITS.md`](../../examples/guide/10-cookbook/escape-velocity/assets/CREDITS.md).
- [`deck.pptx`](../../examples/guide/10-cookbook/escape-velocity/deck.pptx) is the built film, ready to open in PowerPoint. The build command below refreshes it; run it after editing the deck.

```sh
presentlib lint  examples/guide/10-cookbook/escape-velocity/deck.html --strict --accessibility --typography
presentlib build examples/guide/10-cookbook/escape-velocity/deck.html --strict \
  -o examples/guide/10-cookbook/escape-velocity/deck.pptx
presentlib verify --native examples/guide/10-cookbook/escape-velocity/deck.html -o /tmp/escape-velocity-verify
presentlib dev examples/guide/10-cookbook/escape-velocity/deck.html
```

**Features combined.**

- **Data** ([chapter 5](05-data-driven-decks.md)): JSON holds each scene's captions, stats, hotspots and source keys. Build-time JavaScript turns them into timing, and components are linked with `rel="component"`.
- **Motion** ([chapter 6](06-structure-and-presentation.md)): every effect runs With Previous at an absolute delay. The film adds motion paths, Ken Burns emphasis and timed advance. It uses Morph within a chapter and Fade through black between chapters. Speaker notes are generated from the captions and sources.
- **Layout and images** ([chapter 2](02-layout-and-styling.md), [chapter 3](03-content.md)): absolute positioning, a fixed type scale, explicit tonal colours, photographs as cropped plates and inline SVG silhouettes.

### The core: the narration sets the clock

A scene's captions are its script. `readMs()` gives each caption time to be read at 200 words a minute, and never less than 3 s. The caption track therefore decides when everything else happens. Each fact pins itself to a caption with `"at": [caption, offsetMs]`:

```json
{ "id": "saturn-v", "year": "1967 – 1973", "lead": 800,
  "captions": ["To reach the Moon, NASA built the Saturn V: 110.6 metres tall, higher than the Statue of Liberty.", "..."],
  "hots":  [{ "m": 5, "at": [1, 300], "b": "Escape tower", "t": "pulls the capsule clear if the rocket fails" }],
  "stats": [{ "v": "33.4", "u": "MN", "l": "THRUST AT LIFTOFF", "at": [2, 600] }],
  "sources": ["nasa-saturn-v", "nasa-f1", "nps-liberty"] }
```

```js
const WPM = 200;
function readMs(text) { return Math.max(3000, Math.round(text.split(/\s+/).length * 60000 / WPM) + 1100); }
const track = memo(function (id) {
  const b = beat(id);
  let t = b.lead === undefined ? 900 : b.lead;
  return b.captions.map((text, i) => {
    const start = t;
    t += readMs(text) + ((b.linger && b.linger[i]) || 0);
    return { text, start, end: t, i };
  });
});
function cue(id, i) { return track(id)[i].start; }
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

![Preview of the Saturn V scene: the rocket beside the Statue of Liberty with seven numbered stages, an F-1 engine photograph and four stats](../images/guide/10-cookbook/escape-velocity.png)

*A static preview of the Saturn V scene. Static previews show every animated state at once, so all four narration captions are stacked in the lower bar. In Studio Presenter or PowerPoint Slide Show, they play in order:*
1. *The rocket wipes up beside the Statue of Liberty.*
2. *Each numbered hotspot and its key line appear as the second caption names that part.*
3. *The F-1 photograph and the stats follow the third and fourth captions.*

### What the example does and why it matters

- **The film runs for about 17 minutes across 33 scenes.** A prologue (Sputnik, Newton's cannon and the title) leads into four chapters: the Moon race, living in orbit, seeing further (Hubble, Voyager and Webb), and Mars and the return to the Moon with Artemis II. A finale of seventy years in numbers and a credits roll closes it.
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
  - A countdown chains into liftoff.
  - Spacecraft follow motion paths generated from the same points as the trajectories drawn beneath them.
- **Sourced facts.** Each scene's speaker notes repeat its narration and cite its sources. Approximate values carry ≈. The closing credits roll lists each chapter's photographs and sources.

### Design decisions

| Decision | Reason |
|---|---|
| Captions set scene length through `readMs()` | Edit the narration and the reveals, the scene length and the advance all follow. No effect is retimed by hand. |
| Every effect runs With Previous at an absolute delay, and `advance-after` sets the scene length | PowerPoint and the browser use the same timing. A click skips ahead. |
| Pin reveals to captions with `"at": [caption, offsetMs]` | Each label appears while the narration names it. |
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

## Scenario 6: Annual results review from published statements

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

## Scenario 7: Decision brief for a test pilot

An engineering director has to choose between moving an April milestone to fund a four-week test pilot and keeping the roadmap while moving gated releases to the next business day. The deck uses fictional CI timings and costs to show how to present that choice.

[Deck source](../../examples/guide/10-cookbook/decision-brief/deck.html) · [Timing and cost data](../../examples/guide/10-cookbook/decision-brief/decision.json)

![The pilot decision compares $24,000 in internal time with keeping the April roadmap and delaying gated releases](../images/guide/10-cookbook/decision-brief.png)

```sh
deck=examples/guide/10-cookbook/decision-brief/deck.html
presentlib lint "$deck" --strict --accessibility --typography
presentlib build "$deck" --strict -o decision-brief.pptx --png decision-previews
presentlib verify --native "$deck"
```

The first slide shows weekly median runtime against the release cutoff. The second slide uses a run trace to distinguish database setup from serial browser tests. The third builds one fix per cause from the same JSON array and carries the numerals across with Morph. The fourth gives the decision owner, deadline, internal cost and consequence of each option.

The script checks that the measured components add up to the latest weekly median and that every cause has a fix. The projected runtime comes from illustrative component replays. The slide asks the team to verify it against ten complete runs. When adapting the deck, update the data, rewrite the claims and notes, and keep the alternative something the decision owner could choose.

## Larger references: the showcase decks

The curated decks in [`examples/showcase/`](../../examples/showcase/README.md) show how the same features support a decision, not only a layout. They use invented companies and figures, and the README explains how the preview images were produced.

- **Harbor Market, operating review.** [Source](../../examples/showcase/harbor/deck.html), [CSV data](../../examples/showcase/harbor/metrics.csv) and [PowerPoint](../../examples/showcase/harbor/deck.pptx). Build-time CSV and JavaScript, a native chart and table, a flow diagram, speaker notes and custom styling. It extends scenario 1.
- **Clinic access, service-design proposal.** [Source](../../examples/showcase/clinic/deck.html) and [PowerPoint](../../examples/showcase/clinic/deck.pptx). A journey, a native bar chart and a measurement table. Its pilot target is a hypothesis, not a result.

## Choosing what to automate

Generate charts, table rows and calculated figures from the source that owns them. Write the claims and the speaker notes by hand, because they need judgement. A native chart lets recipients edit data in PowerPoint, but those edits do not survive the next build. Apply changes that should persist to the CSV or other source.

## See also

- [HTML reference](../html-reference.md): elements, templates and layouts, accessibility metadata.
- [CSS reference](../css-reference.md): theme tokens, `:root` variables and layout properties.
- [JavaScript and templates](../js-templates.md): `loadCSV`, `p-for`, `p-if`, components and sandbox limits.
- [API reference](../api-reference.md): `build`, `lint`, `inspect`, `verify` and their flags.
- [Chapter 2](02-layout-and-styling.md), [3](03-content.md), [4](04-data-visualization.md), [5](05-data-driven-decks.md), [6](06-structure-and-presentation.md), [7](07-templates-and-reuse.md) and [8](08-integration.md) for each feature in depth.
