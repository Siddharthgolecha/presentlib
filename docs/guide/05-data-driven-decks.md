# 5. Data-driven decks

A data-driven deck separates slide content from visual structure. You load external datasets, shape and aggregate values with standard JavaScript, and use template directives to generate, repeat, and filter elements. All evaluation happens at build time, producing clean native PowerPoint output with no runtime scripts.

- [When templates run](#when-templates-run)
- [Loading and shaping data](#loading-and-shaping-data)
- [Expressions](#expressions)
- [Loops and conditions](#loops-and-conditions)
- [Generating dynamic slides](#generating-dynamic-slides)
- [Components and slots](#components-and-slots)
- [Built-in components](#built-in-components)
- [Before and after](#before-and-after)
- [Sandbox rules and limits](#sandbox-rules-and-limits)
- [Edge cases and considerations](#edge-cases-and-considerations)
- [Debugging with inspect](#debugging-with-inspect)
- [See also](#see-also)

The running example is [`examples/guide/05-data-driven-decks/deck.html`](../../examples/guide/05-data-driven-decks/deck.html). It reads two files. [`data/internet-use.csv`](../../examples/guide/05-data-driven-decks/data/internet-use.csv) holds the share of people using the internet in each of the seven World Bank regions and the world, for every year from 2005 to 2024. [`data/regions.json`](../../examples/guide/05-data-driven-decks/data/regions.json) adds access to electricity and GDP per capita for 2005 and 2024. Both come from the World Bank's World Development Indicators as republished by Our World in Data, under CC BY 4.0. [`data/SOURCES.md`](../../examples/guide/05-data-driven-decks/data/SOURCES.md) lists the datasets and what is derived from them, and [`data/fetch_data.py`](../../examples/guide/05-data-driven-decks/data/fetch_data.py) downloads them again. The script checks the two files against each other, ranks the regions and works out the highlights. The template then generates nine slides: an overview of all regions, one slide per region and a summary in French. No figure on the slides is typed by hand.

## When templates run

Template expansion runs after `<include>` files are merged and before CSS styling or layout calculations begin. The compiler activates the embedded QuickJS engine only when the deck contains at least one of the following:

- A `<script>` tag
- A `<component>` or `<template>` definition, or a use of a component, including the built-in ones
- A `p-for` or `p-if` attribute (`p-else-if` and `p-else` follow a `p-if`)
- A `{{ ... }}` template expression in text or attributes

Plain static slide decks skip JavaScript initialization entirely.

The CLI, Python bindings, and Playground expand deck templates. The Playground runs QuickJS in a separate worker and uses the project's uploaded scripts and data. The standalone WebAssembly compiler accepts static or pre-expanded decks.

```mermaid
flowchart TD
  subgraph DataSources[External data files]
    CSV[data/internet-use.csv]
    JSON[data/regions.json]
  end

  subgraph ScriptStage[Script execution and transformation]
    Script[deck script block: loadCSV and loadJSON]
    Aggregate[JS: reconcile the files, rank regions, derive highlights]
  end

  subgraph TemplateStage[Build-time template expansion]
    Interpolate[Expressions: evaluate double-brace values]
    Directives[Directives: p-for loops and p-if conditions]
    Components[Components: expand custom tags and slots]
  end

  subgraph RenderStage[Compile and emit]
    DOM[Evaluated HTML and CSS DOM]
    Compiler[Layout engine and OpenXML generator]
    Slides[Native deck.pptx and slide previews]
  end

  CSV --> Script
  JSON --> Script
  Script --> Aggregate
  Aggregate --> Interpolate
  Aggregate --> Directives
  Aggregate --> Components
  Interpolate --> DOM
  Directives --> DOM
  Components --> DOM
  DOM --> Compiler
  Compiler --> Slides
```

## Loading and shaping data

Place `<script>` tags at the deck level to load datasets, validate inputs, and compute derived variables. All `<script>` blocks run in document order within a single shared global scope. The example's script starts by loading both files and checking them before it builds anything:

```js
const profile = loadJSON("data/regions.json");
const rows = loadCSV("data/internet-use.csv");

export const [FIRST, LATEST] = profile.years;
export const years = [];
for (let y = FIRST; y <= LATEST; y++) years.push(y);
export const yearList = years.join(", ");

// A region keeps its colour on every slide. A region added to the data needs a colour here.
const COLOR = {
  "East Asia and Pacific": "teal",
  "Europe and Central Asia": "purple",
  "Latin America and Caribbean": "red",
  "Middle East, North Africa, Afghanistan and Pakistan": "orange",
  "North America": "navy",
  "South Asia": "primary",
  "Sub-Saharan Africa": "green",
  "World": "subtle",
};

// Reconcile first: the build stops with a message if the two files disagree.
function check(ok, what) {
  if (!ok) throw new Error("data does not reconcile: " + what);
}
const places = [...profile.regions, profile.world];
check(rows.length === places.length * years.length, `internet-use.csv has ${rows.length} rows`);

function shares(name) {
  return years.map(year => {
    const match = rows.filter(r => r.region === name && r.year === year);
    check(match.length === 1, `${match.length} rows for ${name} in ${year}`);
    check(match[0].share >= 0 && match[0].share <= 100, `${name} ${year} is not a percentage`);
    return match[0].share;
  });
}

function describe(place) {
  check(COLOR[place.name], `${place.name} has no colour`);
  const series = shares(place.name);
  const first = series[0];
  const latest = series[series.length - 1];
  return { ...place, color: COLOR[place.name], series, values: series.join(", "),
           first, latest, gain: latest - first };
}
export const world = describe(profile.world);
const regions = profile.regions.map(describe);
```

`loadJSON` returns the parsed file. `loadCSV` returns one object per row, so `r.year` and `r.share` are already numbers. The checks come first: the CSV must hold exactly one row for every place and year, every share must be a percentage, and every place needs a colour. `describe` turns a record into what the slides use, including `values`, the comma-separated text that a chart's `values` attribute takes.

The world is an average over the seven regions, so the script also checks that it lies between the lowest and the highest region: for internet use in every year, and for electricity and GDP per capita in both years. Then it ranks the regions and records the highlights:

```js
// The world is an average of the seven regions, so it must lie between the lowest and highest.
function between(value, all, what) {
  check(value >= Math.min(...all) && value <= Math.max(...all), `world ${what} is outside the regional range`);
}
years.forEach((year, i) => between(world.series[i], regions.map(r => r.series[i]), `internet use in ${year}`));
for (const key of ["electricity", "gdpPerCapita"]) {
  [0, 1].forEach(i => between(world[key][i], regions.map(r => r[key][i]), `${key} in ${profile.years[i]}`));
}

// Highlights, derived rather than typed. Each one is stored as a flag on its item, so the
// template reads it directly instead of repeating the comparison.
export const ranked = regions.slice().sort((a, b) => b.latest - a.latest);
const leader = ranked[0];
export const laggard = ranked[ranked.length - 1];
export const fastest = regions.reduce((a, b) => (b.gain > a.gain ? b : a));
ranked.forEach((r, i) => {
  r.rank = i + 1;
  r.gap = r.latest - world.latest;
  r.isLeader = r === leader;
  r.isLaggard = r === laggard;
  r.isFastest = r === fastest;
});
export const allRose = regions.every(r => r.gain > 0);
check(laggard.gap < 0 && leader.gap > 0, "the world average is not between the leader and the laggard");
```

If a check fails, the build stops before any slide is made. With one row deleted from the CSV, the build prints:

```text
error: Script error: JavaScript error: deck.html:25:3: data does not reconcile: internet-use.csv has 159 rows
```

Key rules for loading data:

- **`loadCSV(path)`** parses CSV text into an array of objects keyed by the header row. Values that parse as numbers are automatically cast to JavaScript numbers. Empty cells remain empty strings `""`. A duplicate header, a row with more fields than the header, or broken quoting stops the build with the file name and the record number, such as `data/internet-use.csv record 1: duplicate header 'year' at columns 2 and 3`.
- **`loadCSV(path, { strings: [...] })`** keeps the named columns as text. An identifier such as `00412` would otherwise become the number `412`:

  ```js
  // account_id,region,amount
  // 00412,North,12.5
  const accounts = loadCSV("data/accounts.csv", { strings: ["account_id"] });
  // accounts[0].account_id is "00412"; accounts[0].amount is 12.5
  ```

  A name that is not a header stops the build: `strings selector 'acount_id' does not match a header`.
- **`loadJSON(path)`** parses JSON files into structured objects or arrays.
- **`loadJSONBlock(id)`** parses an inline `<script type="application/json" id="...">` block in the deck, for a few values that do not need their own file. The block never runs as JavaScript. An unknown `id` stops the build with `Unknown JSON data block`, and malformed JSON reports the block's line and column.

  ```html
  <script type="application/json" id="targets">{ "world": 75, "regions": 7 }</script>
  <script>
    export const targets = loadJSONBlock("targets");
  </script>
  ```
- **Paths are relative** to the directory containing the main deck file, even when called from an included partial. Absolute paths and paths containing `..` are rejected by the sandbox.
- **Top-level declarations are globals.** Top-level `const`, `let`, `var`, and `function` declarations become accessible across all slide expressions. A leading `export ` at the beginning of a line is stripped automatically. Put each `export` on its own line. The example marks the names its slides use with `export`, and leaves it off names such as `profile` and `rows` that only the script reads. Both kinds are globals.
- **Validate before rendering.** Throw descriptive JavaScript errors during data transformation to halt the build if rows are missing or malformed.
- **Pre-format complex strings.** Join chart categories and series values into comma-separated strings in the script block (`series.join(", ")`), as chart attributes accept comma-separated text.
- **Format numbers for a locale.** `Number.prototype.toLocaleString` supports English, Indian English and Hindi grouping, German and French conventions, with `minimumFractionDigits`, `maximumFractionDigits`, `minimumIntegerDigits` and `useGrouping`. `(1234567.891).toLocaleString("de-DE", { maximumFractionDigits: 2 })` gives `1.234.567,89`, and `"en-IN"` with no fraction digits gives `12,34,568`. Other locale tags fall back to US English.

The example's last slide repeats the figures for French-speaking readers. Its formatters pass every number through `fr-FR`, which writes a decimal comma and groups thousands with a narrow no-break space (U+202F), so `frInt(73738)` gives `73 738` and `fr(71.2)` gives `71,2`:

```js
export const frName = r => FR[r.name][0];
export const frThe = r => FR[r.name][1];
export const fr = v => v.toLocaleString("fr-FR", { minimumFractionDigits: 1, maximumFractionDigits: 1 });
export const frInt = v => v.toLocaleString("fr-FR", { maximumFractionDigits: 0 });
```

![Preview of the French summary slide: three headline figures and a table of all seven regions and the world, with French number formatting such as 71,2 % and 73 738](../images/guide/05-data-driven-decks/french-summary.png)
*Slide preview rendered by presentlib: the French summary. The title, the three `stat` figures and every table cell come from the same data as the English slides, formatted with `toLocaleString("fr-FR")`.*

## Expressions

Use `{{ expression }}` anywhere in element text or attribute values.

```html
<p class="fact-note">{{ ordinal(r.rank) }} of {{ ranked.length }} regions</p>
<p class="panel-value">{{ pct(r.latest) }}</p>
<stat value="{{ fr(world.latest) }}&nbsp;%" label="Monde" detail="part de la population en {{ LATEST }}" value-size="30" />
```

- Expressions evaluate in JavaScript. Results are converted to text. `null` and `undefined` become empty strings. Objects and arrays format as JSON.
- An expression can call any function the script defines. `ordinal(r.rank)` turns the rank 5 into `5th`, and `pct(r.latest)` formats a share as `62.8%`.
- Literal characters around expressions are preserved. In `value="{{ pts(r.gain) }} pts"`, the trailing ` pts` remains plain text, producing `+60.7 pts` on the South Asia slide.
- Unclosed expressions like `{{ unclosed` are left as literal text without stopping the build.
- Content inside `<style>` tags is never interpolated. To parameterize styles from data, apply values via element attributes or inline `style` properties.

## Loops and conditions

### `p-for`

The `p-for` attribute repeats its host element once per collection item. The overview slide repeats one panel per region, then one for the world:

```html
<column class="panel" p-for="r in [...ranked, world]">
  <p class="panel-name">{{ r.short }}</p>
  <p class="panel-value">{{ pct(r.latest) }}</p>
  <p class="panel-note" p-if="r.isFastest"><b>{{ pts(r.gain) }} points since {{ FIRST }}, the largest rise</b></p>
  <p class="panel-note" p-else>{{ pts(r.gain) }} points since {{ FIRST }}</p>
  <chart kind="line" height="110pt" categories="{{ yearList }}"
         alt="Internet users in {{ r.name }}, {{ FIRST }} to {{ LATEST }}: {{ pct(r.first) }} rising to {{ pct(r.latest) }}.">
    <series p-for="s in lines(r)" name="{{ s.short }}" color="{{ s.color }}" values="{{ s.values }}" marker="none" />
    <axis pos="left" min="0" max="100" major-interval="50" />
    <axis pos="bottom" visible="false" />
    <legend visible="false" />
  </chart>
</column>
```

`[...ranked, world]` is an ordinary JavaScript expression, so a loop can run over any array the script can build.

| Directive form | Behavior |
|---|---|
| `p-for="item in expr"` | Iterates over each element of an array, or each value of a plain object. |
| `p-for="(item, i) in expr"` | Also provides the zero-based array index, or the object's key, as `i`. |
| `p-for="n in 5"` | Iterates numeric indices `0..4`. |

If the expression evaluates to `null`, `undefined`, a string or anything else that is not an array, plain object or number, the build stops with `Unsupported p-for input type`. Invalid loop syntax raises a build error: `Invalid p-for syntax`. Each `p-for` runs at most 5,000 times by default (500 in the Playground), over an array, an object or a number. A longer loop stops the build with `template expansion limit exceeded`. Set `--template-iterations` on `build`, `lint`, `inspect`, `dev` or `verify` to change the limit.

**Loop bindings keep their JavaScript identity.** The loop variable is the array's own item, not a copy. A template can call an item method, compare an item to a saved object using `===`, or follow a reference from one item to another, even a circular one. This example computes the highlight flag in the deck script alongside the rest of the derived data.

### `p-if`, `p-else-if` and `p-else`

The `p-if` attribute conditionally includes the host element when the JavaScript expression evaluates to a truthy value. The overview title has two versions, and `p-else` on the second keeps it when the first condition fails:

```html
<h1 p-if="allRose">Internet use rose in every region since {{ FIRST }}, but {{ laggard.short }} is still {{ num(laggard.gap) }} points below the world</h1>
<h1 p-else>{{ laggard.short }} is {{ num(laggard.gap) }} points below the world average in internet use</h1>
```

Each region slide's title has five versions. The build keeps the first whose condition holds:

```html
<h1 p-if="r.isFastest">{{ r.short }} added {{ num(r.gain) }} points since {{ FIRST }}, more than any other region</h1>
<h1 p-else-if="r.isLeader">{{ r.short }} has the highest internet use of any region: {{ pct(r.latest) }} of people in {{ LATEST }}</h1>
<h1 p-else-if="r.isLaggard">{{ r.short }} has the lowest internet use, {{ num(r.gap) }} points below the world average</h1>
<h1 p-else-if="r.gap > 0">{{ r.short }} rose {{ num(r.gain) }} points to {{ pct(r.latest) }}, {{ num(r.gap) }} above the world average</h1>
<h1 p-else>{{ r.short }} rose {{ num(r.gain) }} points but is still {{ num(r.gap) }} below the world average</h1>
```

The titles are claims, so their wording stays in the markup where a reviewer reads it, and only the numbers are expressions.

- `p-else-if` and `p-else` must be on the siblings that directly follow the `p-if` element. Whitespace may come between them, but any other element ends the chain. A `p-else` with no `p-if` before it stops the build with `orphan p-else branch (expected an adjacent p-if branch)`.
- Inside a loop, as in each overview panel's note, the chain is evaluated again for every item.
- When `p-for` and `p-if` appear on the same element, `p-for` executes first. The `p-if` expression can reference the loop variable. A `p-else` after such an element is evaluated for each item too, so `<li p-for="r in rows" p-if="r.gain > 50">…</li><li p-else>…</li>` writes one item per row, in row order. See [`p-else-if` and `p-else`](../js-templates.md#p-else-if-and-p-else) for branches with loops of their own.

![Preview of the overview slide: eight small line charts of internet use from 2005 to 2024, one per World Bank region ranked by 2024 and one for the world, each region drawn in its own colour against the grey world line](../images/guide/05-data-driven-decks/regional-overview.png)
*Slide preview rendered by presentlib: the overview. `p-for` makes the eight panels, the title comes from `laggard`, and `p-if` picks the bold note for the region with the largest rise.*

## Generating dynamic slides

Applying `p-for` directly to a `<slide>` generates one complete slide per item in the data collection:

```html
<!-- One slide per region, in rank order -->
<slide p-for="r in ranked" name="{{ r.short }}">
  <!-- The title is a claim, so its wording stays here. The first branch that holds is kept. -->
  <h1 p-if="r.isFastest">{{ r.short }} added {{ num(r.gain) }} points since {{ FIRST }}, more than any other region</h1>
  <h1 p-else-if="r.isLeader">{{ r.short }} has the highest internet use of any region: {{ pct(r.latest) }} of people in {{ LATEST }}</h1>
  <h1 p-else-if="r.isLaggard">{{ r.short }} has the lowest internet use, {{ num(r.gap) }} points below the world average</h1>
  <h1 p-else-if="r.gap > 0">{{ r.short }} rose {{ num(r.gain) }} points to {{ pct(r.latest) }}, {{ num(r.gap) }} above the world average</h1>
  <h1 p-else>{{ r.short }} rose {{ num(r.gain) }} points but is still {{ num(r.gap) }} below the world average</h1>
  <p class="lead">{{ r.name }}: internet users went from {{ pct(r.first) }} to {{ pct(r.latest) }} of the population between {{ FIRST }} and {{ LATEST }}, while access to electricity reached {{ pct(r.electricity[1]) }}.</p>
  <row flex="1" gap="26pt">
    <chart kind="line" flex="3" categories="{{ yearLabels }}"
           alt="Line chart of internet users as a share of the population, {{ FIRST }} to {{ LATEST }}. {{ r.name }} rose from {{ pct(r.first) }} to {{ pct(r.latest) }}; the world rose from {{ pct(world.first) }} to {{ pct(world.latest) }}.">
      <series p-for="s in lines(r)" name="{{ s.short }}" color="{{ s.color }}" values="{{ s.values }}"
              marker="none" label-points="{{ years.length - 1 }}" format='"{{ s.short }} "0.0"%"' />
      <axis pos="left" min="0" max="100" major-interval="25" />
      <!-- The plot stops short of the right edge, so the end labels sit beside the lines, not on them -->
      <plot-area x="0.08" y="0.08" w="0.64" h="0.82" />
      <legend visible="false" />
    </chart>
    <column flex="2" gap="10pt">
      <fact-card value="{{ pct(r.latest) }}" label="used the internet in {{ LATEST }}">
        <p slot="note" class="fact-note">{{ ordinal(r.rank) }} of {{ ranked.length }} regions</p>
      </fact-card>
      <fact-card value="{{ pts(r.gain) }} pts" label="change since {{ FIRST }}">
        <p slot="note" class="fact-note" p-if="r.isFastest">The largest rise of any region</p>
      </fact-card>
      <fact-card value="{{ pts(r.gap) }} pts" label="against the world average">
        <p slot="note" class="fact-note">World: {{ pct(world.latest) }} in {{ LATEST }}</p>
      </fact-card>
      <table class="profile" borders="horizontal" col-widths="2.3, 1, 1, 1">
        <thead><tr><th>Indicator</th><th align="right">{{ FIRST }}</th><th align="right">{{ LATEST }}</th><th align="right">World</th></tr></thead>
        <tbody>
          <tr p-for="row in profileRows(r)"><td>{{ row.label }}</td><td align="right">{{ row.a }}</td><td align="right">{{ row.b }}</td><td align="right">{{ row.w }}</td></tr>
        </tbody>
      </table>
    </column>
  </row>
  <source-note />
</slide>
```

`ranked` holds the seven regions in order of 2024 internet use, so the deck has seven region slides between the overview and the French summary. A region added to both data files gets its own slide with no change to the slide markup, once the script's `COLOR` and `FR` tables have an entry for it. Until then, a check stops the build with `data does not reconcile: <region> has no colour`.

`p-for` also works on chart children. `lines(r)` returns the region and the world, so one `<series>` element writes both lines. On the overview's world panel, the same element writes the world alone. The `format` code (`"South Asia "0.0"%"` on the South Asia slide) puts the series name into the label at the last point, which `label-points` selects, so each line is named where it ends instead of in a legend.

![Preview of the generated South Asia slide: a line chart of South Asia against the world from 2005 to 2024 with labelled end points, three fact cards and a table of internet use, electricity access and GDP per capita](../images/guide/05-data-driven-decks/region-slide.png)
*Slide preview rendered by presentlib: the South Asia slide, the fifth of the seven slides that one `<slide p-for>` generates. The title, chart, cards and table are all computed from the region's data.*

## Components and slots

Define reusable markup templates with `<component>` and invoke them as custom HTML tags. Each region slide shows three facts with one component:

```html
<!-- A fact with a value, a label and an optional note. Without a note, the fallback prints. -->
<component name="fact-card">
  <row class="fact">
    <p class="fact-value">{{ value }}</p>
    <column class="fact-text">
      <p class="fact-label">{{ label }}</p>
      <slot name="note"><p class="fact-note">Percentage points of the population</p></slot>
    </column>
  </row>
</component>
```

```html
<fact-card value="{{ pct(r.latest) }}" label="used the internet in {{ LATEST }}">
  <p slot="note" class="fact-note">{{ ordinal(r.rank) }} of {{ ranked.length }} regions</p>
</fact-card>
<fact-card value="{{ pts(r.gain) }} pts" label="change since {{ FIRST }}">
  <p slot="note" class="fact-note" p-if="r.isFastest">The largest rise of any region</p>
</fact-card>
<fact-card value="{{ pts(r.gap) }} pts" label="against the world average">
  <p slot="note" class="fact-note">World: {{ pct(world.latest) }} in {{ LATEST }}</p>
</fact-card>
```

The first and third cards always fill the `note` slot. The second fills it only on the East Asia & Pacific slide, the region with the largest rise. On the other six slides, `p-if` removes the note, nothing is left for the slot, and the fallback inside `<slot name="note">` prints instead.

Component behavior and conventions:

- **Tag names:** The `name` attribute is lowercased. Use hyphens for multi-word components (such as `fact-card`).
- **Props:** Attributes passed at the use site become props. They are exposed both as bare variables (`value`, `label`) and on the `props` object (`props.label`). Hyphenated attribute names map to underscores (`value-color` becomes `value_color`).
- **Numeric props:** Attribute values that parse as valid numbers arrive as JavaScript numbers. Other attributes arrive as strings.
- **Slots:** The `<slot />` element is replaced by the use site's children that have no `slot` attribute. A named `<slot name="footer">` takes the children marked `slot="footer"`. Content written inside a `<slot>...</slot>` is the fallback when the use site supplies nothing for that slot.
- **Forwarded attributes:** When a component has a single root element, that root receives the call site's `id`, `class`, `style`, `x`, `y`, `width`, `height`, `morph-id`, `data-*` and `aria-*` attributes. Classes are merged with the root's own, and the inline style is appended to the root's. A component with several root elements receives none of them. To choose a class from data, pass a prop and map it to a class inside the component.
- **Templates:** A `<template id="badge">` defines markup that is used as its own tag, `<badge x="40pt" y="30pt" />`. Its single root receives the same forwarded attributes. A template with several roots expands as siblings, and when the call site carries any of those attributes, presentlib wraps the roots in an editable group to receive them.
- **External component files:** Components can be defined in separate files and imported using `<link rel="component" href="components.html">`. Local definitions override imported ones of the same name.
- **Removal:** `<component>` definition blocks are removed from final slide output.

The example's source line is a template. It is defined once, and every English slide ends with `<source-note />`:

```html
<!-- The source line every English slide ends with. -->
<template id="source-note">
  <p class="source">Source: World Bank, World Development Indicators, via Our World in Data (CC BY 4.0). Internet users: International Telecommunication Union. GDP per capita is in constant 2021 international dollars. MENAAP is the Middle East, North Africa, Afghanistan and Pakistan.</p>
</template>
```

It contains no expressions, so it also expands in WebAssembly builds.

## Modules, typed props and style variables

[`modules/deck.html`](../../examples/guide/05-data-driven-decks/modules/deck.html) is a two-slide deck that loads its data through an ES module and draws one bar per branch.

### ES modules

```html
<script type="module" namespace="library" src="scripts/summary.js"></script>
```

[`scripts/summary.js`](../../examples/guide/05-data-driven-decks/modules/scripts/summary.js) imports its rows from a second module, with a path relative to itself:

```js
import rows from "./visits.js";

export default loadJSON("data/metadata.json").title;
export const visits = rows;
export const total = rows.reduce((sum, row) => sum + row.visits, 0);
```

- `type="module"` runs the file as an ES module, so `import` and `export default` work. Relative imports resolve from the importing file. `loadJSON` and `loadCSV` paths still resolve from the main deck.
- `namespace="library"` keeps the exports out of the global scope. Templates read them as `moduleExports.library.total` and `moduleExports.library.default`. Without `namespace`, named exports are deck variables, like those of a classic script.
- See [ES modules](../js-templates.md#es-modules) for the naming rules.

### Typed props, object loops and style variables

The second slide builds a plain object keyed by branch in a classic script, then loops over it:

```html
<script>
  // Scripts run in document order, so the module above has already run.
  const byBranch = Object.fromEntries(moduleExports.library.visits.map(row => [row.branch, row.visits]));
  const most = Math.max(...Object.values(byBranch));
</script>
```

```html
<component name="branch-bar">
  <row class="branch" p-style-vars="{{ { '--branch-fill': busiest ? 'primary' : 'muted' } }}">
    <p flex="1">{{ label }}</p>
    <p>{{ visits }} visits</p>
  </row>
</component>
```

```html
<branch-bar p-for="(visits, branch) in byBranch" label="{{ branch }}" visits="{{ visits }}"
            bind:busiest="{{ visits === most }}" />
```

- **Object loops.** `(visits, branch) in byBranch` iterates a plain object: the first name takes each value, the second its key, in JavaScript key order.
- **Typed props.** `bind:busiest` passes the boolean itself. Written as `busiest="{{ … }}"`, the prop would be the string `"false"`, which is truthy. A `bind:` value must be exactly one `{{ expression }}`, and only a component call accepts it.
- **Style variables.** `p-style-vars` sets the custom property `--branch-fill` on the row, and the deck's `.branch { background: var(--branch-fill); }` rule paints it. The stylesheet itself is never interpolated. Only names that start with `--` are kept.
- Scripts run in document order. The classic script comes after the module, so it can read `moduleExports`; before it, `moduleExports is not defined`.

## Built-in components

presentlib provides four built-in components available without prior declaration:

| Component | Key props | Default slot content |
|---|---|---|
| `<stat>` | `value`, `label`, `detail`, `layout` (`stacked` or `inline`), `value_color`, `value_size` | None |
| `<callout>` | `value`, `title`, `value_color`, `value_size`, `value_width` | Body description text |
| `<legend-item>` | `color`, `marker` (`circle` or `square`), `size`, `text_color` | Legend label text |
| `<process-step>` | `title`, `color`, `kind` (`chevron`) | Step description text |

The overview's key for the grey world line is a `legend-item`:

```html
<legend-item color="subtle" marker="square">World average</legend-item>
```

The French summary leads with three `stat` figures:

```html
<row justify="space-around">
  <stat value="{{ fr(world.latest) }}&nbsp;%" label="Monde" detail="part de la population en {{ LATEST }}" value-size="30" />
  <stat value="+{{ fr(fastest.gain) }} points" label="{{ frName(fastest) }}" detail="plus forte hausse depuis {{ FIRST }}" value-size="30" />
  <stat value="{{ fr(laggard.latest) }}&nbsp;%" label="{{ frName(laggard) }}" detail="taux le plus bas en {{ LATEST }}" value-size="30" />
</row>
```

`stat` centres its text and does not wrap it, so keep its label and detail short.

You can override any built-in component by declaring a `<component>` with the same name.

The built-in `<callout>` shares its name with the chart `<callout>` that labels one data point ([chapter 4](04-data-visualization.md#charts)). A `<callout>` written directly inside `<chart>` is the chart label, even when the deck overrides the `callout` component. Anywhere else, `<callout>` is the component.

## Before and after

Without the script, each of the seven region slides needs its facts typed by hand. This is the South Asia slide's first two cards written that way:

```html
<!-- Before: typed on each of seven slides, and again after every data refresh -->
<row class="fact">
  <p class="fact-value">62.8%</p>
  <column class="fact-text">
    <p class="fact-label">used the internet in 2024</p>
    <p class="fact-note">5th of 7 regions</p>
  </column>
</row>
<row class="fact">
  <p class="fact-value">+60.7 pts</p>
  <column class="fact-text">
    <p class="fact-label">change since 2005</p>
    <p class="fact-note">Percentage points of the population</p>
  </column>
</row>
```

The example writes the cards once, inside `<slide p-for="r in ranked">`:

```html
<fact-card value="{{ pct(r.latest) }}" label="used the internet in {{ LATEST }}">
  <p slot="note" class="fact-note">{{ ordinal(r.rank) }} of {{ ranked.length }} regions</p>
</fact-card>
<fact-card value="{{ pts(r.gain) }} pts" label="change since {{ FIRST }}">
  <p slot="note" class="fact-note" p-if="r.isFastest">The largest rise of any region</p>
</fact-card>
<fact-card value="{{ pts(r.gap) }} pts" label="against the world average">
  <p slot="note" class="fact-note">World: {{ pct(world.latest) }} in {{ LATEST }}</p>
</fact-card>
```

| Dimension | Manual maintenance | Data-driven template |
|---|---|---|
| **Data updates** | Retype every figure on nine slides | Rerun `fetch_data.py` and rebuild |
| **New categories** | Copy a slide and retype its chart, cards and table | Add the region to both data files and give it a colour; the loop adds its slide |
| **Design adjustments** | Edit every copy of the card | Update `<component name="fact-card">` once |
| **Integrity** | Ranks, gaps and totals can drift apart | The script reconciles the files and derives every figure |

## Sandbox rules and limits

JavaScript execution is sandboxed to ensure fast, deterministic, and safe builds:

| Boundary | Restriction |
|---|---|
| **Engine** | QuickJS (ES2020 standard features supported) |
| **Execution time** | 500 ms by default across all scripts and template expansion. Set `--script-timeout-ms` to change it. |
| **Loop iterations** | 5,000 per `p-for` by default. Set `--template-iterations` to change it. Node and byte budgets also apply. |
| **Memory limit** | 32 MB heap space |
| **Stack limit** | 1 MB execution stack |
| **File system** | Read-only access via `loadCSV`, `loadJSON`, and `<script src>` |
| **Path constraints** | Relative paths within deck tree only (no absolute paths, no `..`) |

### What is not available in the sandbox

- **No network access:** `fetch`, `XMLHttpRequest`, and socket APIs are disabled.
- **No Node.js or browser globals:** `window`, `document`, `process`, `require`, and `fs` do not exist.
- **No asynchronous timers:** `setTimeout`, `setInterval`, and `setImmediate` are unavailable.
- **No file writes:** Scripts cannot create, modify, or delete files on disk.
- **No parent directory traversal:** Passing paths containing `..` or absolute paths stops the build with `asset is unavailable`, the same error as a missing file.

## Edge cases and considerations

- **Component props evaluate as strings:** Passing a boolean expression like `below="{{ r.gap < 0 }}"` passes the string `"true"` or `"false"`. In JavaScript, non-empty strings are truthy, so `"false"` evaluates as true. Use `bind:below="{{ r.gap < 0 }}"` to pass the boolean itself; see [Typed props, object loops and style variables](#typed-props-object-loops-and-style-variables).
- **A leading `+` is lost.** A prop that parses as a number arrives as a number, so `value="+60.7"` becomes `60.7`. The example appends a unit (`value="{{ pts(r.gain) }} pts"`), which keeps the value a string. A value that starts with the minus sign `−` (U+2212) is not a number, so it stays as written.
- **Loop items keep their identity.** `item === leader` works inside a loop, and so do item methods and circular references between items ([`p-for`](#p-for)).
- **Component prop scope.** Use `props.class` for a reserved name and `props.label` when a script variable named `label` already exists.
- **A misspelt component tag builds as a box.** `<fact-crad>` prints `Undefined component <fact-crad> was lowered as a generic box` and does not fail `--strict`, so read the advisories.
- **`<script>` belongs on the deck.** A `<script>` inside a `<slide>` still runs, in the same global scope as the others, and prints `<script> inside <slide> has no slide scope. Move it to deck level.`
- **Paths resolve relative to main deck:** `loadCSV` and `loadJSON` resolve relative to the main deck file directory, regardless of whether the call appears in an included sub-file.
- **`{{ }}` in `<style>` blocks:** Stylesheets are parsed as static CSS before template evaluation. Interpolation expressions inside `<style>` are not evaluated. Pass dynamic colors or sizes through [`p-style-vars`](#typed-props-object-loops-and-style-variables), which sets custom properties that the stylesheet reads with `var()`, or through element attributes or inline `style="..."`.
- **Empty CSV values:** Missing or empty cells in CSV rows parse as empty strings `""` rather than `null` or `0`. Use `Number(r.val) || 0` when performing arithmetic on optional columns.
- **Loop limit:** A `p-for` over more than 5,000 items, or a number above 5,000, stops the build. Raise the limit with `--template-iterations`, or aggregate the data in the script.
- **WebAssembly limitations:** The [Playground](../playground.md) and its SDK expand scripts in an isolated worker, with the Playground's tighter limits. The direct `presentlib-wasm` exports do not: `<script>` and `p-*` attributes are `unsupported-script` errors, and `{{ }}` is printed literally with a warning. Static `<template id>` definitions still expand there, and so do components whose definition and use sites have no `{{ }}`, `bind:` or `p-*`: literal attributes are forwarded to the root and children fill the slots. `fact-card` reads `{{ value }}`, so it needs script expansion. Use the CLI, Python or the Playground SDK for data-driven decks.

## Debugging with inspect

Use `presentlib inspect` to dump the compiled intermediate representation (DocumentIR) as JSON. This prints the expanded deck after all scripts, loops, components, and template expressions have finished:

```bash
presentlib inspect examples/guide/05-data-driven-decks/deck.html
```

To inspect the post-layout geometry with computed bounding boxes, add `--layout`:

```bash
presentlib inspect examples/guide/05-data-driven-decks/deck.html --layout
```

### Common build errors

Each message starts with `error: Script error:`.

| Error output | Cause | Fix |
|---|---|---|
| `JavaScript error: ...: <name> is not defined` | A variable referenced in `{{ }}` or `<script>` was not declared. The message names the file, line and column. | Ensure top-level variables are declared in `<script>`. |
| `Error converting from js 'string' into type 'file': asset is unavailable` | `loadCSV` or `loadJSON` received an absolute path, a path with `..`, or a file that does not exist. | Place data files inside the deck folder and use relative paths. |
| `Script execution exceeded its time budget` | An infinite loop or heavy computation exceeded the sandbox time limit. | Simplify calculations, pre-process data before compilation, or raise `--script-timeout-ms`. |
| `template expansion limit exceeded: p-for iteration count` (or `p-for array length`) | A `p-for` ran past the iteration limit. | Aggregate the data in the script, or raise `--template-iterations`. |
| `Invalid p-for syntax` | The directive was not formatted as `item in expr` or `(item, i) in expr`. | Correct the loop expression syntax. |
| `JavaScript error: element at deck.html:…: orphan p-else branch (expected an adjacent p-if branch)` | A `p-else` or `p-else-if` does not directly follow a `p-if` sibling. | Move it next to the `p-if` element, or turn it into a `p-if`. |
| `JavaScript error: ...: data/internet-use.csv record 1: duplicate header ...` | The CSV has a repeated header, a row with more fields than the header, or broken quoting. The record number counts the header as 1. | Fix the file at that record. |

## See also

- [JavaScript and templates reference](../js-templates.md)
- [HTML reference: element dictionary](../html-reference.md)
- [CSS reference: variables and tokens](../css-reference.md)
- [API reference: CLI commands](../api-reference.md#command-line)
- Previous: [4. Data visualization](04-data-visualization.md)
- Next: [6. Structure and presentation behavior](06-structure-and-presentation.md)
