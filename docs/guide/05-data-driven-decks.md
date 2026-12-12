# 5. Data-driven decks

A data-driven deck separates what the slides say from how they look. You load data, compute what you need with ordinary JavaScript, and let templates repeat and filter elements. Everything runs at build time, and the `.pptx` contains no JavaScript.

- [What runs when](#what-runs-when)
- [Loading and shaping data](#loading-and-shaping-data)
- [Expressions](#expressions)
- [Loops and conditions](#loops-and-conditions)
- [Generating slides](#generating-slides)
- [Components](#components)
- [Before and after](#before-and-after)
- [Edge cases](#edge-cases)
- [Debugging](#debugging)
- [See also](#see-also)

The running example is [`examples/guide/05-data-driven.html`](../../examples/guide/05-data-driven.html), with its data in [`examples/guide/data/`](../../examples/guide/data/sales.csv). It reads a 12-row sales CSV and a JSON file, and builds five slides: a summary, one slide per region, and a highlights list.

## What runs when

Template expansion happens after `<include>` files are merged and before styling. It only runs when the deck contains a `<script>`, a `<component>`, a `p-for` or `p-if` attribute, or `{{ }}`. A plain static deck never starts the JavaScript engine.

It is available in the CLI and in the Python module. It is **not** available in the WebAssembly build, where `<script>` is dropped and `{{ }}` stays as literal text (chapter 7).

## Loading and shaping data

```html
<script>
  export const meta = loadJSON("data/meta.json");
  export const rows = loadCSV("data/sales.csv");

  export const regions = [...new Set(rows.map(r => r.region))];
  export const byRegion = regions.map(name => {
    const mine = rows.filter(r => r.region === name);
    const revenue = mine.reduce((sum, r) => sum + r.revenue, 0);
    const cost = mine.reduce((sum, r) => sum + r.cost, 0);
    return {
      name,
      color: mine[0].color,
      revenue: revenue.toFixed(1),
      margin: Math.round(((revenue - cost) / revenue) * 100),
      series: mine.map(r => r.revenue).join(", "),
    };
  });
</script>
```

- **`loadCSV(path)`** returns an array of objects keyed by the header row. Numeric-looking values become numbers, so `r.revenue` can be summed. Empty cells stay `""`. `loadJSON(path)` returns the parsed value.
- **Paths are relative** and resolve from the directory of the main deck file, even when called from an included file. Absolute paths and any path containing `..` are rejected, so data must live inside the deck's folder tree.
- **Top-level declarations are globals.** Every `const`, `let`, `var` and `function` is visible in expressions. A leading `export ` is stripped, so `export const x` and `const x` behave the same. Keep each `export` on its own line.
- **The language** is ES2020-level (QuickJS). `map`, `filter`, `reduce`, destructuring, spread, template literals and `??` all work. There is no `window`, `document`, `fetch`, `require` or timers. Scripts can read files, not write them or use the network.
- **Do the aggregation in the script, not in the template.** The `byRegion` array carries finished strings (`revenue`, `series`), so the markup stays free of arithmetic.

## Expressions

`{{ expression }}` works in any text and in any attribute value.

```html
<h1>{{ meta.title }}</h1>
<p class="big" color="{{ accent }}">${{ revenue }}M</p>
<stat value="{{ regions.length }}" label="regions" />
```

- The result is converted to text. `null` and `undefined` become an empty string, and objects and arrays print as JSON.
- There is no special `${{ }}` syntax. In `${{ revenue }}M`, the `$` is plain text, so it prints `$19.8M`.
- `<style>` content is never interpolated. To use data in CSS, set the value in an attribute or an inline `style`.

## Loops and conditions

```html
<region-card p-for="r in byRegion" ...>
  <p p-if="r.margin < meta.targetMargin * 100">Below the {{ meta.targetMargin * 100 }}% target</p>
  <p p-if="r.margin >= meta.targetMargin * 100">On target</p>
</region-card>

<li p-for="(h, i) in meta.highlights"><b color="{{ h.good ? 'green' : 'red' }}">{{ i + 1 }}. {{ h.text }}</b></li>
```

| Form | Meaning |
|---|---|
| `p-for="item in expr"` | Repeat for each element of an array |
| `p-for="(item, i) in expr"` | Also gives a zero-based index |
| `p-for="n in 5"` | Repeat `0..4` (limit 500) |
| `p-if="expr"` | Keep the element only when the expression is truthy |

- When both are on one element, `p-for` runs first, so `p-if` can use the loop variable.
- There is no `else`. Write two `p-if` elements with opposite conditions, as the example does.
- Any other value in `p-for`, such as `null`, produces no output. Bad syntax stops the build with `Invalid p-for syntax`.

## Generating slides

`p-for` works on `<slide>` too. One element in the source becomes one slide per item:

```html
<slide p-for="r in byRegion" name="{{ r.name }}">
  <p class="kicker">Region {{ regions.indexOf(r.name) + 1 }} of {{ regions.length }}</p>
  <h1>{{ r.name }}</h1>
  <chart flex="1" kind="column" categories="{{ quarterList }}" show-values="true">
    <series name="Revenue ($M)" color="{{ r.color }}" values="{{ r.series }}" />
  </chart>
</slide>
```

The example has three regions in the CSV, so it produces three slides. Add a fourth region to `sales.csv` and rebuild: a fourth slide appears, and the summary grid gains a card, with no markup edit. Charts take their data as comma-separated text, which is why the script builds `series` and `quarterList` as joined strings.

## Components

A component is a fragment defined once and used as a custom tag. A `<slot />` marks where the use site's children go.

```html
<component name="region-card">
  <box class="{{ hot == 1 ? 'card-hot' : 'card' }}">
    <p class="note">{{ name }}</p>
    <p class="big" color="{{ accent }}">${{ revenue }}M</p>
    <p class="note">{{ margin }}% margin</p>
    <slot />
  </box>
</component>

<region-card p-for="r in byRegion"
             name="{{ r.name }}" revenue="{{ r.revenue }}" margin="{{ r.margin }}"
             accent="{{ r.color }}" hot="{{ r.margin < meta.targetMargin * 100 ? 1 : 0 }}">
  <p class="note">Below the target</p>
</region-card>
```

- Attributes on the use site are **props**. They are available as `props.name` and as the bare variable `name`. Hyphens become underscores (`value-color` is `value_color`). Values that look like numbers become numbers.
- There is one unnamed slot, and no named slots.
- Components can use `p-for`, `p-if` and other components.
- `class`, `id` and `style` on a use site are not forwarded to the output. To style an instance, pass the value under another name and apply it inside, as `hot` does here.
- **Do not name a prop with a JavaScript reserved word** (`class`, `for`, `default`, `new`, `if`, `return`, `var`). Every prop is also bound as a variable, so a reserved word is a syntax error. The failure can be intermittent. Use `variant`, `kind` or `accent`.
- A component can live in its own file, loaded with `<link rel="component" href="components.html">`. A deck's definition overrides a linked one, which overrides a built-in of the same name.
- The built-ins `stat`, `callout`, `legend-item` and `process-step` need no setup. The summary slide uses `stat` three times.

## Before and after

The same three region cards, written by hand and with the template:

```html
<!-- Before: three copies. Change the card and you edit it three times. -->
<box class="card"><p class="note">EMEA</p><p class="big">$19.8M</p><p class="note">31% margin</p></box>
<box class="card"><p class="note">APAC</p><p class="big">$13.3M</p><p class="note">31% margin</p></box>
<box class="card-hot"><p class="note">Americas</p><p class="big">$18.6M</p><p class="note">13% margin</p></box>

<!-- After: one definition, one loop, numbers computed from the CSV. -->
<region-card p-for="r in byRegion" name="{{ r.name }}" revenue="{{ r.revenue }}" ... />
```

| | By hand | Data-driven |
|---|---|---|
| Numbers | Typed, copied from a spreadsheet | Computed from `sales.csv` |
| New region | Copy a card, add a slide, edit the totals | Add rows to the CSV |
| Restyle the card | Edit every copy | Edit the component |
| Risk | A total that no longer matches the rows | None, the total is the sum |

## Edge cases

- **Prop values are text.** A prop given as `hot="{{ x < y }}"` arrives as the string `"true"` or `"false"`, and both are truthy. In the first version of this example, every card got the warning border for that reason. Pass `1` or `0` and test `hot == 1`, or test the string (`hot === 'true'`). A prop that looks like a number does arrive as a number.
- **`color` on `<li>` does nothing visible.** Put the colour on an inline element inside it, such as `<b color="...">`.
- **Time limit.** The whole expansion must finish within 500 ms, and scripts get 32 MB of memory. A runaway loop stops with `Script execution timed out`.
- **A missing variable is an error, a missing property is not.** `{{ nothing }}` stops the build. `{{ row.nothing }}` prints an empty string.
- **Include and slide files.** Data and script paths are relative to the main deck file. `<include src>`, `<slide src>` and `<link href>` are relative to the file that contains them.
- **Scripts belong at deck level.** A `<script>` inside a `<component>` is not run.
- **WebAssembly.** None of this runs there. Expand the deck with the CLI or Python first.
- **Chart attributes take text lists.** Join arrays with `", "` before passing them in.

## Debugging

Run `presentlib inspect deck.html` to print the expanded deck as JSON and check the text values. Errors stop the build with a message that starts `error: Script error:`. Two seen while writing this chapter:

```text
error: Script error: JavaScript error: missingVar is not defined
error: Script error: JavaScript error: Error converting from js 'string' into type 'path': disallowed path
```

The second one is `loadCSV("../outside.csv")`: a path containing `..` is refused.

## See also

- [JS and templates reference](../js-templates.md)
- [`examples/data_driven.html`](../../examples/data_driven.html) for a compact version
- Previous: [4. Data visualization](04-data-visualization.md)
- Next: [6. Structure and polish](06-structure-and-polish.md)
