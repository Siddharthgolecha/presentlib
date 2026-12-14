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

Expansion is available in the CLI and the Python module. **It is not available in the WebAssembly build** (`compile_to_svgs`, `compile_to_pptx`, `lint_html`). There, `<script>` is dropped, and `{{ ... }}` stays as literal text. See the [API Reference](api-reference.md#webassembly).

## Scripts

```html
<script>
  export const quarter = "Q4 2026";
  export const regions = [{ name: "EMEA", value: 4.2 }, { name: "APAC", value: 2.4 }];
</script>

<script src="scripts/data.js"></script>
```

- Scripts can be inline or loaded with `src`. They run in document order, in one shared global scope. `<script>` can appear anywhere in the deck except inside a `<component>`.
- Every top-level `const`, `let`, `var`, and `function` is available to expressions in the template.
- A leading `export ` at the start of a line is removed, so `export const x = 1` and `const x = 1` behave the same. Put each `export` on its own line. A second `export` later on the same line is a `JavaScript error: unsupported keyword: export`. ES `import` statements and `export default` are **not** supported. Put shared code in a `<script src>` file and use globals.
- The language is the QuickJS ES2020-level engine, so `map`, `filter`, `reduce`, arrow functions, destructuring, template literals and `??` all work. There is no `window`, `document`, `fetch`, `require`, timers or network.
- `<script>` elements are removed from the output.

## Loading data

Two global functions are available. Paths must be **relative**, and are resolved from the directory of the main deck file.

| Function | Returns |
|---|---|
| `loadJSON("data/q4.json")` | The parsed JSON value. |
| `loadCSV("metrics.csv")` | An array of objects, one per row, keyed by the header row. |

`loadCSV` details: the first non-empty line is the header. Fields can be quoted with `"` and a doubled `""` is a literal quote. Values that parse as numbers become numbers (so `r.revenue` can be summed). Empty cells stay `""`. Blank lines are skipped.

```csv
region,revenue,growth,color
North America,4.8,34,primary
Europe,3.1,26,purple
```

```html
<script>
  export const rows = loadCSV("metrics.csv");
  export const total = rows.reduce((sum, r) => sum + r.revenue, 0).toFixed(1);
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
- The contents of `<style>` are never interpolated. To use data in CSS, set the value in an attribute or inline `style`.

## Loops and conditions

### `p-for`

Repeats the element it is on, once per item.

```html
<li p-for="item in items">{{ item }}</li>
<box p-for="(row, i) in rows">{{ i + 1 }}. {{ row.region }}</box>
<p p-for="n in 3">Row {{ n }}</p>
```

| Form | Meaning |
|---|---|
| `item in expr` | `expr` is an array. |
| `(item, i) in expr` | Also gives a zero-based index. |
| `n in 5` | A number repeats `0..4` (limit 500). |

Any other value, such as `null` or an object, produces no output. Invalid syntax is an error: `Invalid p-for syntax '...' (expected 'item in expr' or '(item, i) in expr')`.

### `p-if`

Keeps the element only when the JavaScript expression is truthy.

```html
<p p-if="r.growth >= 20">Fast growth</p>
```

When both are present on one element, `p-for` runs first, so `p-if` can use the loop variable:

```html
<p p-for="(it, i) in items" p-if="it.ok">{{ i }}:{{ it.name }}</p>
```

There is no `else`. Use two `p-if` elements with opposite conditions.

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
- Attributes on the use site become **props**. They are available as `props.label` and as the bare variable `label`. Hyphens in attribute names become underscores: `value-color="red"` is `value_color` and `props.value_color`.
- Attribute values that look like numbers become numbers. Others are strings. Attribute values can themselves contain `{{ }}` and are evaluated first, in the caller's scope.
- `<slot />` is replaced by the children of the use site. There is one unnamed slot, and no named slots.
- Components can use `p-for`, `p-if` and other components. A use site can have `p-for` and `p-if` too.
- Attributes such as `class`, `id` and `style` on the use site are **not** forwarded to the output. To style a component instance, pass the value under another name and apply it inside the component: `<kpi-card variant="hot">` with `<box class="{{ variant }}">`.
- **Known bug: do not use a JavaScript reserved word as an attribute name on a component use site.** This includes `class`, `for`, `default`, `new`, `if`, `return` and `var`. Every attribute is also bound as a bare variable, and the generated code destructures it, so a reserved word is a syntax error. Observed results, which change from run to run:
  - `JavaScript error: invalid destructuring target`, which stops the build.
  - A build that succeeds but reads the attribute as an empty string, because the other attributes made the error not occur.
  - `props.class` does **not** work around it. The failure happens before the expression runs.

  Rename the attribute to something else, such as `variant`, `kind` or `accent`. `id` and `style` are not reserved words. They work as props (`props.id`, `props.style`) but are not forwarded to the output. Hyphenated names are converted to underscores and are safe (`value-color` is `value_color`). Starting a name with a digit or putting a `.` in it is also an error.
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
| Time | 500 ms for the whole expansion (all scripts and expressions together) |
| File access | Relative paths only, through `loadJSON`, `loadCSV` and `<script src>` |

- Absolute paths and any path containing `..` are rejected, so data files must live inside the deck's directory tree.
- Data and script paths are relative to the **main deck file's directory**, even when called from an included or `src` slide file. `<include src>`, `<slide src>`, `<link href>` are different. They are relative to the file that contains them.
- Scripts can read files. They cannot write files or use the network.

## Worked example

Based on [`examples/data_driven.html`](../examples/data_driven.html) and [`examples/metrics.csv`](../examples/metrics.csv).

![Preview of a slide generated from metrics.csv with components, KPI cards and a chart](images/reference/data-driven.png)

*Preview of the slide this example produces. The three cards, the headline figures and the chart are all computed from `metrics.csv` at build time. Previews approximate PowerPoint.*

```html
<!doctype html>
<deck title="Q4 Data-Driven Review" theme="default" size="16:9">
  <link rel="stylesheet" href="data_driven.css" />

  <script>
    export const rows = loadCSV("metrics.csv");
    export const totalRev = rows.reduce((acc, r) => acc + r.revenue, 0).toFixed(1);
    export const regionsCsv = rows.map(r => r.region).join(", ");
    export const revenuesCsv = rows.map(r => r.revenue).join(", ");
  </script>

  <component name="kpi-card">
    <box class="card">
      <p class="kicker" color="{{ accent }}">{{ label }}</p>
      <p class="big-num">{{ value }}</p>
      <slot />
    </box>
  </component>

  <slide name="Regional Highlights" transition="fade">
    <row align="center">
      <h1 class="title">Q4 Regional Performance</h1>
      <spacer />
      <stat value="${{ totalRev }}M" label="total revenue" value-color="primary" />
    </row>

    <grid columns="3" gap="16pt" flex="1">
      <kpi-card p-for="r in rows" p-if="r.growth >= 20"
                label="{{ r.region }}" value="${{ r.revenue }}M" accent="{{ r.color }}">
        <p class="sub">+{{ r.growth }}% YoY growth</p>
      </kpi-card>
    </grid>

    <chart flex="1" kind="column" categories="{{ regionsCsv }}" show-values="true">
      <series name="Revenue ($M)" color="primary" values="{{ revenuesCsv }}" />
    </chart>
  </slide>
</deck>
```

How it works:

1. The script loads the CSV and computes totals once.
2. `p-for` makes one `kpi-card` per row, and `p-if` drops rows under 20% growth.
3. Chart data is passed as comma-separated strings built in the script, because chart attributes take lists as text.

## Errors

Script and template errors stop the build with a message starting `error: Script error:`.

| Message | Cause |
|---|---|
| `JavaScript error: <message>` | A syntax or runtime error in a script or expression, for example `unexpected token in expression: ')'`. |
| `Script execution timed out (>500ms)` | A script or loop ran past the time limit, for example `while (true) {}`. |
| `I/O error loading '<path>': ...` | `<script src>` file missing, or a disallowed path. |
| `Error converting from js 'string' into type 'path': disallowed path` | `loadJSON` or `loadCSV` was given an absolute path or a path with `..`. |
| `JavaScript error: invalid destructuring target` | Usually a component attribute named with a reserved word such as `class` or `for`. See [Components](#components). Intermittent. |
| `Invalid p-for syntax '...'` | The `p-for` value is not `item in expr` or `(item, i) in expr`. |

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

Run the quarterly operations review through the CLI, or compile it with a
custom Rust host that uses the same public registry:

```sh
presentlib build examples/v070-review/deck.html -o review.pptx
cargo run -p presentlib-cli --example review_host -- examples/v070-review/deck.html review-host.pptx
```

The example includes JavaScript type declarations. The stock CLI and Python
binding register `review.metrics`, `review.growth`, and `<review-kpi>` so authors
can run the example directly.
