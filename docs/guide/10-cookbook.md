# 10. Cookbook

The earlier chapters teach one feature family at a time. This chapter combines them into three complete decks you can copy and adapt, then points to two larger reference decks.

| I need to... | Scenario | Chapters combined |
|---|---|---|
| Refresh a recurring report from a data extract | [Quarterly report from CSV](#scenario-1-quarterly-report-from-csv) | [05](05-data-driven-decks.md), [04](04-data-visualization.md), [06](06-structure-and-presentation.md), [02](02-layout-and-styling.md) |
| Tell a story and make an ask | [Pitch deck](#scenario-2-pitch-deck) | [02](02-layout-and-styling.md), [03](03-content.md), [04](04-data-visualization.md), [06](06-structure-and-presentation.md) |
| Deliver decks that must use the company template | [Branded deck on a template](#scenario-3-branded-deck-on-a-template) | [07](07-templates-and-reuse.md), [02](02-layout-and-styling.md), [06](06-structure-and-presentation.md) |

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
```

**Features combined.**

- Dark theme, one `:root` accent variable and a small set of classes ([chapter 2](02-layout-and-styling.md)).
- `row` and `column` with `flex` for the card rows and the chart plus statistics split ([chapter 2](02-layout-and-styling.md)).
- A `benefit` component using `<icon>` ([chapters 3](03-content.md) and [5](05-data-driven-decks.md)).
- A Mermaid `<diagram>` that becomes native shapes and connectors ([chapter 3](03-content.md)).
- A line chart and `stat` figures ([chapter 4](04-data-visualization.md)).
- A native `<smartart>` roadmap ([chapter 4](04-data-visualization.md)).
- Deck-wide `fade` transition, per-slide `push` and `cut`, element `animate` with ordering and triggers, and `<notes>` on every slide ([chapter 6](06-structure-and-presentation.md)).

### Key fragments

```html
<!-- Cards that appear one after another, without extra clicks -->
<box class="card" flex="1" animate="fade" animate-order="1">...</box>
<box class="card" flex="1" animate="fade" animate-trigger="after-previous" animate-order="2">...</box>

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
| Transitions: `fade` default, `push` into Solution and Traction, `cut` into the ask | Movement marks the story beats, and the ask lands without effect. |
| Icons marked `decorative` | The card heading already names each benefit, so a screen reader should skip the glyph. |
| `alt` on the diagram, chart and SmartArt | `lint --accessibility` flags these without a description. |
| SmartArt for the roadmap, shapes for the flow | A process list fits SmartArt. A branching flow needs connectors, so it is a diagram. |

### Alternative: hand-placed shapes

Drawing the flow with positioned boxes and connectors needs coordinates for every node and rerouted arrows when a label grows. The `<diagram>` form states only the relationships. See the before and after in [chapter 3](03-content.md).

### Edge cases

- **Row alignment changes card height.** With `align="start"` on a row, cards are only as tall as their content, so cards with different text lengths end up uneven. The Problem row omits it so the cards stretch to the same height, and omits `flex="1"` so the row does not fill the slide. This was found by reviewing the rendered slides.
- **Check playback order in PowerPoint.** `animate-order` sets the order and `animate-trigger` sets when each effect starts. Play the slide once in slide show view.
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
