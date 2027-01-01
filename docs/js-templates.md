# JavaScript and Templates

presentlib embeds a sandboxed JavaScript engine (QuickJS) and a small template language. They let you load data, repeat elements, show or hide elements, and define reusable components. All of this runs **at build time**. The output `.pptx` contains no JavaScript.

Related pages: [HTML Reference](html-reference.md), [CSS Reference](css-reference.md), [API Reference](api-reference.md).

- [When it runs](#when-it-runs)
- [Scripts](#scripts)
- [Loading data](#loading-data)
- [Expressions](#expressions)
- [Loops and conditions](#loops-and-conditions)
- [Components](#components)
- [Built-in components](#built-in-components)
- [Motion helpers](#motion-helpers)
- [Sandbox](#sandbox)
- [Worked example](#worked-example)
- [Errors](#errors)

## When it runs

Template expansion happens after `<include>` files are merged and before the deck is styled. It only runs when the deck contains at least one of: a `<script>`, a `<component>`, a use of a known component, a `p-for` or `p-if` attribute, or `{{ ... }}` in text or an attribute. Plain static decks skip the JavaScript engine entirely.

```mermaid
flowchart LR
    A[HTML source] --> B[Parse and resolve include]
    B --> C{Script, component, p-for, p-if or double braces?}
    C -->|no| H[Style and layout]
    C -->|yes| D[Run scripts in QuickJS and collect components]
    D --> F[Expand p-for, p-if, components and slots, evaluating double-brace expressions]
    F --> H
```

The CLI, Python module, and [Playground](playground.md) run template expansion. The Playground runs QuickJS in a separate worker and reads project-local JavaScript, CSV and JSON. The low-level WebAssembly exports (`compile_to_svgs`, `compile_to_pptx`, `lint_html`) use the static compiler directly. See the [API Reference](api-reference.md#webassembly).

## Scripts

```html
<script>
  export const quarter = "Q4 2026";
  export const regions = [{ name: "EMEA", value: 4.2 }, { name: "APAC", value: 2.4 }];
</script>

<script src="scripts/data.js"></script>
```

- Scripts can be inline or loaded with `src`. They run in document order, in one shared global scope. Put `<script>` at deck level. A script inside a slide receives a placement advisory and still runs in the shared scope.
- Every top-level `const`, `let`, `var`, and `function` is available to expressions in the template.
- For compatibility, a classic script accepts up to 128 leading `export` keywords on declaration lines, so `export const x = 1` and `const x = 1` behave the same. Put each `export` on its own line. Text inside strings and comments is unchanged. For ES `import` and `export default`, use a module script.
- The language is the QuickJS ES2020-level engine, so `map`, `filter`, `reduce`, arrow functions, destructuring, template literals and `??` all work. There is no `window`, `document`, `fetch`, `require`, timers or network.
- `<script>` elements are removed from the output.

### ES modules

Use `<script type="module" src="scripts/summary.js"></script>` or an inline
`<script type="module">` to load an entry module. Entries run in script order.
An import such as `import rows from "./visits.js";` resolves from the importing
module's directory. Inline modules resolve from the main deck directory. Use
explicit project-relative file names and extensions.

Module declarations and imports stay local. Named entry exports can be used
directly in deck expressions. `moduleExports` exposes all entry exports,
including `moduleExports.default`. Export names must be unique among entries.
A named export that collides with an existing global property is an error.

Use `namespace="sales"` on a module script to access its exports as
`moduleExports.sales.total` and `moduleExports.sales.default` without adding
globals. Different namespaces may export the same names. A namespace must be a
valid identifier and cannot reuse a namespace or unnamespaced export name.

See the [library visits example](../examples/guide/05-data-driven-decks/modules/deck.html).

## Loading data

File paths must be **relative**, and are resolved from the directory of the main deck file.

| Function | Returns |
|---|---|
| `loadJSON("data/q4.json")` | The parsed JSON value. |
| `loadJSONBlock("q4-data")` | The parsed contents of an inline `<script type="application/json" id="q4-data">` block. |
| `loadCSV("metrics.csv")` | An array of objects, one per row, keyed by the header row. |
| `loadCSV("accounts.csv", { strings: ["account_id"] })` | The same, but the listed columns stay strings, so `00412` keeps its leading zeros. |

JSON blocks are inert and never run as JavaScript. A deck with only inert blocks does not need the script worker. To read a block, call `loadJSONBlock` from a script or template expression. Use a unique ID for each block in a scripted deck. Malformed JSON is reported when read, with the block's source location.

`loadCSV` details: the first non-empty line is the header. Fields can be quoted with `"` and a doubled `""` is a literal quote. Values that parse as numbers become numbers (so `r.solar_2025` can be summed), except in the columns named in `strings`. Empty cells stay `""`, and a row with fewer fields than the header gets `""` for the rest. Blank lines are skipped.

These stop the build with the file and the CSV record number (the header is record 1):

- A duplicate header: `data/dup.csv record 1: duplicate header 'a' at columns 1 and 3`.
- A `strings` name that is not a header: `strings selector 'acount_id' does not match a header`. Another option name: `unknown option 'x'`.
- A row with more fields than the header: `record 4: record has 5 fields; header has 4`.
- Malformed quoting: `unterminated quoted CSV field`, `unexpected quote in CSV field`, or `unexpected text after quoted CSV field` (as in `"x"y`).

```csv
area,solar_2024,solar_2025,total_2025,color
China,839.04,1173.24,10505.74,primary
United States,303.75,388.82,4519.79,purple
```

```html
<script>
  export const rows = loadCSV("metrics.csv");
  export const total = rows.reduce((sum, r) => sum + r.solar_2025, 0).toFixed(1);
</script>
```

## Expressions

`{{ expression }}` can be used in any text and in any attribute value.

```html
<h1>{{ quarter }} Highlights</h1>
<p color="{{ r.color }}" size="{{ big ? 40 : 14 }}">{{ r.region }}: ${{ r.revenue }}M</p>
```

- The expression is JavaScript. Its value is converted to text. `null` and `undefined` become an empty string. Objects and arrays are printed as JSON.
- There is no separate `${{ }}` syntax. In `${{ r.revenue }}M` the `$` is plain text, so it prints `$4.8M`.
- An unclosed `{{` is left as written.
- To show a literal `{{`, write one of its two braces as a character reference: `&#123;{ name }}` (or `&lbrace;`) prints `{{ name }}` and is not evaluated. `presentlib decompile` writes literal braces this way.
- The contents of `<style>` are never interpolated. Use `p-style-vars` on an element to supply custom properties to stylesheet rules without repeating inline values:

  ```html
  <box class="card" p-style-vars="{{ { '--series-color': row.color } }}">
    <p>Selected series</p>
  </box>
  ```

  A rule such as `.card { color: var(--series-color); }` can use the bound value. The attribute must be exactly one `{{ expression }}`, and the expression must return a plain object with custom property names and scalar values (strings, finite numbers, or booleans). Keys that are not custom property names (starting with `--`) are ignored, and a value that is not one safe CSS value is an error. Do not also set the same name in that element's inline `style`.
- In `<codeblock>` and `<pre>`, write `{{` literally in the code. The block's attributes still support interpolation.

## Loops and conditions

### `p-for`

Repeats the element it is on, once per item.

```html
<li p-for="item in items">{{ item }}</li>
<box p-for="(row, i) in rows">{{ i + 1 }}. {{ row.region }}</box>
<p p-for="(count, region) in byRegion">{{ region }}: {{ count }}</p>
<p p-for="n in 3">Row {{ n }}</p>
```

| Form | Meaning |
|---|---|
| `item in expr` | `expr` is an array or plain object; binds each value. |
| `(item, i) in expr` | Also gives the zero-based array index or the object's string key, in JavaScript own enumerable key order. |
| `n in 5` | A number repeats `0..4` (limit 5,000 by default). |

Loop bindings retain the JavaScript value and its identity. You can call an item method such as `item.label()` or compare an item to a saved object with `===`.

Unsupported values such as `null` produce an error, not an empty loop. Invalid syntax is also an error.

### `p-if`

Keeps the element only when the JavaScript expression is truthy.

```html
<p p-if="r.growth >= 20">Fast growth</p>
```

When both are present on one element, `p-for` runs first, so `p-if` can use the loop variable:

```html
<p p-for="(it, i) in items" p-if="it.ok">{{ i }}:{{ it.name }}</p>
```

### `p-else-if` and `p-else`

Put `p-else-if="expr"` and `p-else` on the siblings that directly follow a `p-if` element. The first branch whose condition is truthy is kept, and the others are removed. Only whitespace may come between the branches; any other element or text ends the chain.

```html
<p p-if="r.growth >= 30">Fast growth</p>
<p p-else-if="r.growth >= 10">Steady growth</p>
<p p-else>Flat</p>
```

- Inside a `p-for` element, the chain is evaluated again for each item.
- When the `p-if` element itself has `p-for`, the chain is evaluated once per item, and the loop variable is in scope in every branch. The kept elements come out in loop order:

  ```html
  <li p-for="r in rows" p-if="r.growth >= 20">{{ r.region }}: fast</li>
  <li p-else>{{ r.region }}: slow</li>
  ```

- A later branch can have a `p-for` of its own, with its own loop variable. A `p-else-if` with a loop is chosen when its condition holds for at least one item, and repeats only those items. A `p-else` with a loop repeats every item.
- A `p-else-if` or `p-else` without a `p-if` before it stops the build: `orphan p-else branch (expected an adjacent p-if branch)`.

## Components

A component is a reusable fragment, defined once and used as a custom tag.

```html
<component name="kpi-card">
  <box class="card">
    <p class="kicker" color="{{ accent }}">{{ label }}</p>
    <p class="big-num">{{ value }}</p>
    <slot />
  </box>
</component>

<kpi-card label="Revenue" value="$4.8M" accent="primary">
  <p class="sub">+34% YoY</p>
</kpi-card>
```

- `name` is lowercased. Use it as the tag name. It can contain hyphens.
- Attributes on the use site become **props**. Use `props.label` to access a prop explicitly. The bare variable `label` works when the name is a JavaScript identifier and is free in the enclosing script or template scope. Hyphens in attribute names become underscores: `value-color="red"` is `value_color` and `props.value_color`.
- Attribute values that look like numbers become numbers. Others are strings. Attribute values can themselves contain `{{ }}` and are evaluated first, in the caller's scope.
- To keep the JavaScript type, use `bind:prop="{{ expression }}"` on a component call. The value must be exactly one `{{ expression }}`, and `bind:` on an element that is not a component call is an error. For example, `bind:below="{{ row.gap < 0 }}"` passes a boolean; ordinary `below="{{ row.gap < 0 }}"` passes text. Supply each prop only once.
- `<slot />` is replaced by the default (unnamed) children of the use site, and `<slot name="...">` matches children with a matching `slot="..."` attribute. Any children inside `<slot>...</slot>` act as fallback content when no matching children are provided.
- Components can use `p-for`, `p-if` and other components. A use site can have `p-for` and `p-if` too.
- `<template>` and `<component>` definitions are expanded even without QuickJS, including in the direct `presentlib-wasm` exports, when neither the definition nor the use site has `{{ }}`, `bind:` or `p-` attributes. Literal attributes on the use site are forwarded to the root, and the use site's children fill the slots. Props read with `{{ label }}`, and `{{ }}` in slot content, are `unsupported-script` errors there, so compile those decks through the CLI, Python or the Playground's script worker.
- Use a template ID as the invocation tag, for example `<template id="badge">…</template>` and `<badge x="40pt" y="30pt" />`. One root receives the call site’s `class`, `id`, `style`, `x`, `y`, `width`, `height`, `morph-id`, `data-*`, and `aria-*`. A multi-root template expands as siblings. When the invocation carries root attributes, Presentlib wraps those roots in an editable group so the attributes have a target.
- Access props with reserved names through the object, for example `props.class` or `props["display.name"]`. Hyphenated attributes use underscores in the object, so `value-color` becomes `props.value_color`.
- Components can be defined in the deck, or in a separate file loaded with `<link rel="component" href="components.html">`. A deck's own definition overrides a linked one, which overrides a built-in with the same name.
- A `<component>` is removed from the output.

## Built-in components

These ship with presentlib and can be used with no setup. Define a component with the same name to override one.

| Component | Props | Slot |
|---|---|---|
| `stat` | `value`, `label`, `detail`, `layout` (`inline` or stacked), `value_size` (40), `label_size` (13), `detail_size` (11), `value_color` (`text`), `label_color` (`text`) | none |
| `callout` | `value`, `title`, `value_width` (90), `value_size` (32), `value_color` (`primary`), `title_size` (16) | body text |
| `legend-item` | `color` (`primary`), `marker` (`circle` or square), `size` (11.5), `text_color` (`text`) | label |
| `process-step` | `kind` (`chevron`), `color` (`primary`), `title` | body text |

```html
<row gap="24pt">
  <stat value="96%" label="satisfaction" value-color="primary" />
  <callout value="3.2x" title="Faster delivery">Median cycle time fell from 14 days to 4.3.</callout>
</row>
<row><legend-item color="teal" marker="circle">Active</legend-item></row>
<row><process-step title="Plan" color="navy">Scope the work</process-step></row>
```

Source: `crates/presentlib-script/src/stdlib.html`.

## Motion helpers

`presentlib.motion` builds the JSON that [`animate-sequence`](animations.md) takes. Every step it makes runs With Previous at an absolute delay from the start of the slide. The slide's automatic effects then form one timeline, which PowerPoint, Studio and Playground play the same way, and `end()` can say how long the slide needs.

Times are milliseconds. Geometry is slide points. Take the functions you need at the top of a script:

```html
<script>
  const { enter, leave, along, seq, end, track, svgPath, ellipse } = presentlib.motion;
  const narration = track(["Liftoff at 13:32 UTC.", "Twelve minutes later it is in orbit."]);
  const orbit = ellipse(480, 270, 200, 90, { startDeg: 180, turns: 0.5 });
  const craft = seq(enter(400, "zoom", 400), along(900, 3000, orbit));
  export const slideMs = end(craft, narration.endMs) + 400;
</script>
<slide advance-after="{{ slideMs }}ms">
  <svg x="0pt" y="0pt" width="960pt" height="540pt" viewBox="0 0 960 540" decorative>
    <path d="{{ svgPath(orbit) }}" fill="none" stroke="#6f8fb8" stroke-width="1.5" />
  </svg>
  <shape kind="ellipse" x="270pt" y="260pt" width="20pt" height="20pt" fill="#f2c14e" animate-sequence="{{ craft }}" />
  <p p-for="c in narration.items" x="40pt" y="470pt" width="880pt" animate-sequence="{{ c.seq }}">{{ c.text }}</p>
</slide>
```

The craft is centred on the first point of the orbit, so it travels along the line that is drawn.

| Function | Returns |
|---|---|
| `fx(effect, at, duration, extra?)` | One step for a full preset name, such as `"entrance-fade"`. `extra` adds fields such as `direction`, `options`, or `sound: "chime.wav"`. |
| `enter(at, kind = "fade", duration = 500, extra?)` | A list with one `entrance-<kind>` step. |
| `leave(at, kind = "fade", duration = 500, extra?)` | A list with one exit step. `float-in` maps to `exit-float-out`. |
| `emphasis(kind, at, duration = 500, extra?)` | A list with one `emphasis-<kind>` step. |
| `life(in, out, kind = "fade", duration = 500, extra?)` | An entrance at `in` and an exit starting at `out`. Throws if the exit would start before the entrance ends. |
| `loop(effect, at, duration, times, extra?)` | A repeating step. `times` is a count, `"slide-end"` or `"next-click"`. |
| `kenburns(at, duration, amount = 108, extra?)` | A slow grow to `amount` percent, for a photograph. |
| `glide(at, duration, dx, dy, extra?)` | A straight motion path by `dx`, `dy` points. |
| `along(at, duration, points, extra?)` | A smooth motion path through `[x, y]` slide points. The object should be centred on the first point. |
| `seq(...parts)` | One flat list. Falsy parts are skipped, so `seq(a, show && b)` works. |
| `shift(list, ms)` | The steps, `ms` later. |
| `end(...parts)` | When the last finite step ends. Numbers count as times, so `end(steps, narration.endMs)` also waits for the last caption. Steps that repeat until the slide ends are left out. |
| `readMs(text, { wpm = 200, minMs = 3000, padMs = 1100 })` | How long a caption takes to read. |
| `track(captions, { leadMs = 900, linger = [], fadeMs = 320 })` | Captions timed back to back: `{ items, endMs, cue(i) }`. Each item has `text`, `start`, `end` and a `seq` that fades it in and, except for the last, out again. `linger[i]` holds caption `i` longer. |
| `smooth(points, closed = false)` | Catmull-Rom curve segments through the points. |
| `svgPath(points, { origin = [0, 0], closed, curve = true })` | Path data for an `<svg>` whose `viewBox` starts at `origin`, with 1 unit per point. |
| `motionPath(points, { closed, curve = true })` | A motion path relative to the first point, in slide pixels. |
| `ellipse(cx, cy, rx, ry, { startDeg = 0, steps = 24, turns = 1 })` | Points on an ellipse. 0° is 3 o'clock, and angles run clockwise. |
| `memo(fn)` | `fn` with its results cached by argument. Template expressions call the same helpers many times, and scripts run under a time budget. |
| `px(pt)` | Slide pixels for a length in points (4/3 px per pt). |

Important considerations:

- Set `advance-after` from `end()` when a slide plays on its own. The timer starts after the incoming transition and cuts off anything still running. `presentlib lint` warns when it does, but it cannot add reading time for a caption that only fades in.
- Use `sound` for a PCM WAV cue at an effect’s start. Bind a transition cue and background music to the corresponding slide attributes, as in the [scripted audio example](../examples/animations/audio/scripted.html).
- Every helper writes an explicit `durationMs`, so the timing does not depend on preset defaults.
- The helpers run wherever deck scripts run: the CLI, Python and the Playground's script worker. The direct WebAssembly exports have no script engine; there, write the steps as CSS `animation` properties or as literal `animate-sequence` JSON.
- The [Escape Velocity film](guide/10-cookbook.md#scenario-2-self-running-cinematic-film) builds all 33 of its scenes this way.

## Sankey diagrams

`presentlib.sankey(spec)` lays out a Sankey flow diagram and times its entrance. It returns geometry for templates: a bar per node and a ribbon per link. Draw the bars with `<shape>` and each ribbon as its own `<svg>`. The diagram then stays editable in PowerPoint, and each ribbon can have its own entrance.

```html
<script>
  const { enter } = presentlib.motion;
  const flow = presentlib.sankey({
    columns: [120, 420, 720], top: 100, scale: 0.5,
    nodes: [
      { id: "web", label: "Web", color: "#2f6fb0" }, { id: "store", label: "Stores", color: "#c2410c" },
      { id: "sales", label: "Sales", color: "#1f2937" },
      { id: "kept", label: "Kept", color: "#1f2937" }, { id: "costs", label: "Costs", color: "#9ca3af", gap: 12 },
    ],
    links: [
      { from: "web", to: "sales", value: 300 }, { from: "store", to: "sales", value: 200 },
      { from: "sales", to: "kept", value: 180 }, { from: "sales", to: "costs", value: 320, color: "#d1d5db", opacity: 0.9 },
    ],
  });
</script>
<slide>
  <shape p-for="n in flow.nodes" x="{{ n.x }}pt" y="{{ n.y }}pt" width="{{ n.w }}pt" height="{{ n.h }}pt"
         fill="{{ n.railColor }}" animate-sequence="{{ n.railSeq }}" decorative />
  <svg p-for="r in flow.ribbons" viewBox="{{ r.x }} {{ r.y }} {{ r.w }} {{ r.h }}" x="{{ r.x }}pt" y="{{ r.y }}pt"
       width="{{ r.w }}pt" height="{{ r.h }}pt" animate-sequence="{{ r.seq }}" decorative>{{ r.svg }}</svg>
  <shape p-for="n in flow.nodes" x="{{ n.x }}pt" y="{{ n.y }}pt" width="{{ n.w }}pt" height="{{ n.h }}pt"
         fill="{{ n.color }}" animate-sequence="{{ n.seq }}" decorative />
  <p p-for="n in flow.nodes" x="{{ n.x + n.w + 4 }}pt" y="{{ n.y }}pt" width="120pt" animate-sequence="{{ enter(n.at) }}">{{ n.label }} {{ n.value }}</p>
</slide>
```

The flow pours from left to right. Every node first appears as a faint rail. Then each column's ribbons grow out of their sources one after another, and a node fills as its first ribbon arrives. A wipe covers its object's bounds, so a ribbon needs a picture of its own to grow from its source to its target. `r.svg` is drawn for a `viewBox` equal to the ribbon's bounds.

| Option | Default | Meaning |
|---|---|---|
| `nodes` | required | `{ id, color, column, value, gap, align, y }`. Only `id` is required. Fields of your own, such as `label`, come back on the node. |
| `links` | required | `{ from, to, value, color, opacity }`. A node's links stack down from its top in the order they are listed. |
| `columns` | | The x of each column, in points. Or give `x` and `width` to spread the columns evenly. |
| `top` | `0` | The y of the first node in each column. |
| `scale` | | Points per unit of value. Or give `height` to fit the fullest column into that many points. |
| `gap` | `6` | Space above each node after the first in its column. A node's own `gap` overrides it. |
| `nodeWidth` | `10` | Width of the bars. |
| `color` | `#8f969e` | Colour of nodes that set none. A ribbon takes its source node's colour unless the link sets one. |
| `opacity` | `0.35` | Ribbon opacity unless the link sets one. |
| `rail` | `#ece8e2` | Rail colour, returned as each node's `railColor`. |
| `pour` | on | Timing in ms, or `false` for no entrances: `at` 450, `column` 480, `stagger` 70, `ms` 600, `lead` 120, `ease` 60, `rails` 150, `railStep` 60, `fill` 250. |

Node fields:

- `column` defaults to one past the node's furthest source, so nodes without incoming links are in column 0. Every link must go to a later column.
- `value` defaults to the larger of the node's incoming and outgoing totals. Set it when a node holds more than its links show, such as net income that includes other income.
- `align: "id"` places the node level with the top of an earlier node, plus its `gap`. `y` places it at an exact top.

The result has:

- `nodes`: your fields plus `column`, `value`, `x`, `y`, `w`, `h`, `mid` (the vertical centre), `color`, `railColor`, `at` (when it fills), `seq` (its fill) and `railSeq`.
- `ribbons`: `from`, `to`, `value`, `color`, `opacity`, the bounds `x`, `y`, `w` and `h`, `d` (path data in slide points), `svg`, `at` and `seq`.
- `columns`, `scale`, `done` (when the pour ends), `node(id)` and `at(id)`.

How the pour is timed:

- Rails fade in at `rails + railStep × column`.
- A link from column c starts at `at + column × c`, plus `stagger` for each earlier link from the same column. It wipes in from the left over `ms` and eases out by `ease` percent.
- A node fills `lead` ms before its first ribbon finishes. Nodes without incoming links appear with the rails.

Important considerations:

- Labels are yours to place. Use `node(id)` for positions and `at(id)` to time each label with its node.
- Each ribbon is a separate picture, so a diagram adds one object per link.
- Like the motion helpers, `presentlib.sankey` runs in the CLI, Python and the Playground's script worker, but not in the direct WebAssembly exports.
- The [annual results review](guide/10-cookbook.md#scenario-1-annual-results-review-from-published-statements) draws its income and cash flows this way.

## Sandbox

```mermaid
flowchart LR
    subgraph Sandbox [QuickJS sandbox]
        S[Scripts and expressions]
    end
    D[Data files inside the deck directory] -->|loadJSON, loadCSV, script src| S
    S -->|expanded elements| O[Deck]
    N[Network, timers, window, document, absolute paths, dotdot paths] -.->|not available| S
```


| Limit | Value |
|---|---|
| Memory | 32 MB |
| Stack | 1 MB |
| Time | 500 ms by default for scripts and expansion. Set `--script-timeout-ms` for a local build. The Playground also restarts its script worker if one request runs past 4 seconds. |
| Loop iterations | 5,000 per `p-for` by default, 500 in the Playground. Set `--template-iterations` for a local build. Node and byte budgets also apply. |
| File access | Relative paths only, through `loadJSON`, `loadCSV` and `<script src>` |

- Absolute paths and any path containing `..` are rejected, so data files must live inside the deck's directory tree.
- Data and script paths are relative to the **main deck file's directory**, even when called from an included or `src` slide file. `<include src>`, `<slide src>`, `<link href>` are different. They are relative to the file that contains them.
- Scripts can read files. They cannot write files or use the network.
- QuickJS decimal formatting supports `Number.prototype.toLocaleString` with English, Indian English and Hindi grouping, German, and French conventions. Use `minimumFractionDigits`, `maximumFractionDigits`, `minimumIntegerDigits`, and `useGrouping` as needed. Other locale tags fall back to US English when none in the requested list are supported.

- QuickJS `Date.prototype.toLocaleDateString` formats the default numeric date for `en-GB`, `fr-FR`, `en-IN`, `hi-IN`, and `de-DE`. For longer date formats, use the locale data supplied by your deck.

## Worked example

Based on [`examples/data_driven.html`](../examples/data_driven.html) and [`examples/metrics.csv`](../examples/metrics.csv).

![Preview of a slide generated from metrics.csv: a computed title, two headline figures, four cards for the areas where solar generation grew by more than 20%, a column chart of all six areas and a box listing the two that grew more slowly](images/reference/data-driven.png)

*Preview of the slide this example produces. The title, the headline figures, the cards, the chart and the side box are all computed from `metrics.csv` at build time. The data is solar generation from Ember's Yearly Electricity Data (CC BY 4.0). Previews approximate PowerPoint.*

A shortened version of the deck:

```html
<!doctype html>
<deck title="Solar generation in 2025" theme="default" size="16:9">
  <link rel="stylesheet" href="data_driven.css" />

  <script>
    export const rows = loadCSV("metrics.csv").map((r) => ({
      ...r,
      growth: r.solar_2025 / r.solar_2024 - 1,
      share: r.solar_2025 / r.total_2025,
    }));
    export const twh = (x) => Math.round(x).toLocaleString("en-US");
    export const pct = (x) => (100 * x).toFixed(1) + "%";
    export const fast = rows.filter((r) => r.growth >= 0.2);
    export const areasCsv = rows.map((r) => r.area).join(", ");
    export const solarCsv = rows.map((r) => r.solar_2025.toFixed(1)).join(", ");
    export const colorsCsv = rows.map((r) => (r.growth >= 0.2 ? r.color : "subtle")).join(", ");
  </script>

  <component name="kpi-card">
    <box class="card">
      <p class="area" color="{{ accent }}">{{ label }}</p>
      <p class="big-num">{{ value }}</p>
      <slot />
    </box>
  </component>

  <slide name="Solar in 2025" transition="fade">
    <h1 class="title">Solar generation grew by more than 20% in {{ fast.length }} of these {{ rows.length }} areas in 2025</h1>

    <grid columns="{{ fast.length }}" gap="14pt">
      <kpi-card p-for="r in rows" p-if="r.growth >= 0.2"
                label="{{ r.area }}" value="{{ twh(r.solar_2025) }} TWh" accent="{{ r.color }}">
        <p class="sub">+{{ pct(r.growth) }} on 2024</p>
        <p class="sub">{{ pct(r.share) }} of its electricity</p>
      </kpi-card>
    </grid>

    <chart flex="1" kind="column" categories="{{ areasCsv }}" show-legend="false" alt="Solar generation in 2025 by area">
      <series name="Solar, 2025 (TWh)" values="{{ solarCsv }}" colors="{{ colorsCsv }}" show-values="true" format="#,##0" />
      <axis pos="left" min="0" max="1400" major-interval="200" title="TWh" />
    </chart>
  </slide>
</deck>
```

How it works:

1. The script loads the CSV once and adds two computed columns, `growth` and `share`, to every row.
2. `p-for` makes one `kpi-card` per row, and `p-if` drops the areas that grew by less than 20%. The grid has as many columns as there are cards.
3. Chart data is passed as comma-separated strings built in the script, because chart attributes take lists as text. `colors` gives each bar its area's colour, and grey for the areas without a card.
4. The value axis stops at 1,400 TWh, above China's 1,173, so the value label on the tallest bar has room.

## Errors

Script and template errors stop the build with a message starting `error: Script error:`.

| Message | Cause |
|---|---|
| `JavaScript error: <message>` | A syntax or runtime error in a script or expression, for example `unexpected token in expression: ')'`. |
| `Script execution exceeded its time budget` | A script or loop ran past the time limit, for example `while (true) {}`. |
| `I/O error loading '<path>': ...` | The `<script src>` file is missing, or its path is absolute or contains `..` (`parent directory traversal ('..') is not allowed in sandboxed scripts`). |
| `Error converting from js 'string' into type 'file': asset is unavailable` | `loadJSON` or `loadCSV` was given a missing file, an absolute path or a path with `..`. |
| `template expansion limit exceeded: p-for iteration count` | A `p-for` ran past its iteration limit. `p-for array length` names the same limit for an array. |
| `Invalid p-for syntax '...'` | The `p-for` value is not `item in expr` or `(item, i) in expr`. |
| `Unsupported p-for input type '...'` | The loop expression is `null`, `undefined`, a string or another value that is not an array, plain object or nonnegative integer. |
| `JavaScript error: bind: attributes can only be used on a component` | A `bind:` attribute is on an ordinary element. |
| `JavaScript error: expected a binding expression written as {{ expression }}` | A `bind:` or `p-style-vars` value is not a single `{{ … }}`. |
| `JavaScript error: element at deck.html:7:5: orphan p-else branch (expected an adjacent p-if branch)` | A `p-else` or `p-else-if` does not directly follow a `p-if` sibling. |
| `JavaScript error: ...: data/accounts.csv record 1: duplicate header ...` | A CSV problem, with the record number. See [Loading data](#loading-data). |
| `JavaScript error: ...: Unknown JSON data block 'q4-data'` | No `<script type="application/json">` has that `id`. Malformed JSON reports the block's source location. |

Debugging tips:

- Run `presentlib inspect deck.html` to print the expanded deck as JSON, and check the text values.
- A variable that is not defined causes a JavaScript error. A property that is missing on an object gives an empty string.
- Declarations inside a `<script>` that is inside a `<component>` are not run. Put scripts at deck level.

## Native compiler extensions

Native Rust hosts can register synchronous JavaScript functions, data providers,
custom elements, and transforms with `presentlib_parse::ExtensionRegistry`.
Pass the registry in `CompilerOptions` to `parse_deck_file_with_options` or
`parse_deck_str_with_options`. Use `namespace.name` for functions and providers
and `namespace-element` for elements. A callback can return a diagnostic message
by returning `Err`. Data providers can read UTF-8 project assets through
`ExtensionContext::read_text`, which uses the existing script asset policy.

Deck scripts call `presentlib.call(name, args)` and
`presentlib.data(name, args)`. Arguments and return values cross the runtime as
JSON. Names are registered by the host. Duplicate registrations of the same
kind fail at registration. Native Rust callbacks run in the compiler process
with the host's authority. Register code you would trust as a Rust dependency.

After JavaScript and template expansion, a registered element receives its
resolved attributes and children. Return a structured replacement using ordinary
PresentLib elements. The compiler then calls transforms once in registration
order before lowering the resulting markup to the deck model. Mark custom
elements with `p-extension` so browser users get a specific diagnostic.
WebAssembly uses the static authoring pipeline.

Run the electric car sales review through the CLI, or compile it with a
custom Rust host that uses the same public registry:

```sh
presentlib build examples/guide/08-integration/extensions/deck.html -o review.pptx
cargo run -p presentlib-cli --example review_host -- examples/guide/08-integration/extensions/deck.html review-host.pptx
```

The example includes JavaScript type declarations. The stock CLI and Python
binding register `review.metrics`, `review.growth`, and `<review-kpi>` so authors
can run the example directly.
