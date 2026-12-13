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

The running example is [`examples/guide/05-data-driven-decks/deck.html`](../../examples/guide/05-data-driven-decks/deck.html), supported by [`data/sales.csv`](../../examples/guide/05-data-driven-decks/data/sales.csv) and [`data/meta.json`](../../examples/guide/05-data-driven-decks/data/meta.json). It loads 12 quarterly regional records alongside report metadata, computes margins, and generates a summary slide, three regional breakdown slides, and a strategic review slide.

## When templates run

Template expansion runs after `<include>` files are merged and before CSS styling or layout calculations begin. The compiler activates the embedded QuickJS engine only when the deck contains at least one of the following:

- A `<script>` tag
- A `<component>` definition or usage
- A `p-for` or `p-if` attribute
- A `{{ ... }}` template expression in text or attributes

Plain static slide decks skip JavaScript initialization entirely.

Template expansion is supported in the CLI and Python bindings. In WebAssembly builds (`presentlib-wasm`), `<script>` elements are stripped and `{{ ... }}` expressions remain as literal text.

```mermaid
flowchart TD
  subgraph DataSources[External Data Files]
    CSV[data/sales.csv]
    JSON[data/meta.json]
  end

  subgraph ScriptStage[Script Execution & Transformation]
    Script[deck script block: loadCSV and loadJSON]
    Aggregate[JS Aggregations: filter, map, reduce, compute margins]
  end

  subgraph TemplateStage[Build-Time Template Expansion]
    Interpolate[Expressions: evaluate double-brace values]
    Directives[Directives: p-for loops and p-if conditions]
    Components[Components: expand custom tags and default slots]
  end

  subgraph RenderStage[Compile and Emit]
    DOM[Evaluated HTML and CSS DOM]
    Compiler[Layout Engine and OpenXML Generator]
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

Place `<script>` tags at the deck level to load datasets, validate inputs, and compute derived variables. All `<script>` blocks run in document order within a single shared global scope.

```html
<script>
  export const meta = loadJSON("data/meta.json");
  export const rows = loadCSV("data/sales.csv");

  const quarters = ["Q1", "Q2", "Q3", "Q4"];

  if (rows.length === 0) {
    throw new Error("Sales file has no data rows");
  }

  for (const row of rows) {
    if (!row.region || !quarters.includes(row.quarter) ||
        !Number.isFinite(row.revenue) || !Number.isFinite(row.cost)) {
      throw new Error("Each sales row requires region, quarter, numeric revenue and numeric cost");
    }
  }

  export const regions = [...new Set(rows.map(r => r.region))];

  export const byRegion = regions.map(name => {
    const regionRows = quarters.map(quarter => {
      const match = rows.filter(r => r.region === name && r.quarter === quarter);
      if (match.length !== 1) {
        throw new Error(`Expected exactly one sales row for ${name} ${quarter}`);
      }
      return match[0];
    });

    const totalRev = regionRows.reduce((sum, r) => sum + r.revenue, 0);
    const totalCost = regionRows.reduce((sum, r) => sum + r.cost, 0);
    const marginPct = Math.round(((totalRev - totalCost) / totalRev) * 100);

    return {
      name,
      color: regionRows[0].color,
      revenue: totalRev.toFixed(1),
      margin: marginPct,
      series: regionRows.map(r => r.revenue).join(", "),
    };
  });

  export const totalRevenue = rows.reduce((sum, r) => sum + r.revenue, 0).toFixed(1);
  export const quarterList = quarters.join(", ");
</script>
```

Key rules for loading data:

- **`loadCSV(path)`** parses CSV text into an array of objects keyed by the header row. Values that parse as numbers are automatically cast to JavaScript numbers. Empty cells remain empty strings `""`.
- **`loadJSON(path)`** parses JSON files into structured objects or arrays.
- **Paths are relative** to the directory containing the main deck file, even when called from an included partial. Absolute paths and paths containing `..` are rejected by the sandbox.
- **Top-level declarations are globals.** Top-level `const`, `let`, `var`, and `function` declarations become accessible across all slide expressions. A leading `export ` at the beginning of a line is stripped automatically. Put each `export` on its own line.
- **Validate before rendering.** Throw descriptive JavaScript errors during data transformation to halt the build if rows are missing or malformed.
- **Pre-format complex strings.** Pre-join chart categories and series arrays into comma-separated strings (`"Q1, Q2, Q3, Q4"`) in the script block, as chart attributes accept comma-separated text.

## Expressions

Use `{{ expression }}` anywhere in element text or attribute values.

```html
<h1>{{ meta.title }}</h1>
<p class="big" color="{{ r.color }}">${{ r.revenue }}M</p>
<stat value="{{ regions.length }}" label="active regions" />
```

- Expressions evaluate in JavaScript. Results are converted to text. `null` and `undefined` become empty strings. Objects and arrays format as JSON.
- Literal characters around expressions are preserved. In `${{ r.revenue }}M`, the leading `$` and trailing `M` remain plain text, producing `$19.8M`.
- Unclosed expressions like `{{ unclosed` are left as literal text without stopping the build.
- Content inside `<style>` tags is never interpolated. To parameterize styles from data, apply values via element attributes or inline `style` properties.

## Loops and conditions

### `p-for`

The `p-for` attribute repeats its host element once per collection item.

```html
<!-- Array iteration -->
<region-card p-for="r in byRegion" name="{{ r.name }}" revenue="{{ r.revenue }}" />

<!-- Indexed iteration -->
<li p-for="(h, i) in meta.highlights">
  <b color="{{ h.good ? 'green' : 'red' }}">{{ i + 1 }}. {{ h.text }}</b>
</li>

<!-- Numeric iteration (0 to N-1) -->
<process-step p-for="n in 3" title="Step {{ n + 1 }}">Phase {{ n + 1 }} execution</process-step>
```

| Directive Form | Behavior |
|---|---|
| `p-for="item in expr"` | Iterates over each element in an array expression. |
| `p-for="(item, i) in expr"` | Provides both the current item and a zero-based index `i`. |
| `p-for="n in 5"` | Iterates numeric indices `0..4` (capped at 500 iterations). |

If the expression evaluates to `null`, `undefined`, or an object, no elements are rendered. Invalid loop syntax raises a build error: `Invalid p-for syntax`.

### `p-if`

The `p-if` attribute conditionally includes the host element when the JavaScript expression evaluates to a truthy value.

```html
<p class="note" p-if="r.margin < meta.targetMargin * 100">Below {{ meta.targetMargin * 100 }}% target</p>
<p class="note" p-if="r.margin >= meta.targetMargin * 100">On target</p>
```

- When `p-for` and `p-if` appear on the same element, `p-for` executes first. The `p-if` expression can reference the loop variable.
- There is no `p-else` directive. Use two sibling elements with inverted `p-if` conditions.

## Generating dynamic slides

Applying `p-for` directly to a `<slide>` generates one complete slide per item in the data collection:

```html
<slide p-for="r in byRegion" name="{{ r.name }}">
  <p class="kicker">Region {{ regions.indexOf(r.name) + 1 }} of {{ regions.length }}</p>
  <h1>{{ r.name }} Performance</h1>
  <chart flex="1" kind="column" categories="{{ quarterList }}" show-values="true">
    <series name="Revenue ($M)" color="{{ r.color }}" values="{{ r.series }}" />
    <legend visible="false" />
  </chart>
</slide>
```

In the running example, three regions exist in `data/sales.csv`, producing three region slides between the executive summary and the highlights slide. Adding or removing regions in the CSV automatically scales the output deck without editing HTML markup.

![Dynamic regional slide preview](../images/guide/05-data-driven-decks/dynamic-region-slide.png)
*Slide preview rendered by presentlib, showing a regional performance slide generated dynamically via p-for loop over dataset rows.*

## Components and slots

Define reusable markup templates with `<component>` and invoke them as custom HTML tags.

```html
<component name="region-card">
  <box class="{{ alert == 1 ? 'card-alert' : 'card' }}">
    <p class="note">{{ name }}</p>
    <p class="big" color="{{ accent }}">${{ revenue }}M</p>
    <p class="note">{{ margin }}% margin</p>
    <slot />
  </box>
</component>

<grid columns="3" gap="14pt">
  <region-card p-for="r in byRegion"
               name="{{ r.name }}"
               revenue="{{ r.revenue }}"
               margin="{{ r.margin }}"
               accent="{{ r.color }}"
               alert="{{ r.margin < meta.targetMargin * 100 ? 1 : 0 }}">
    <p class="note" p-if="r.margin < meta.targetMargin * 100">Below target</p>
    <p class="note" p-if="r.margin >= meta.targetMargin * 100">On target</p>
  </region-card>
</grid>
```

Component behavior and conventions:

- **Tag names:** The `name` attribute is lowercased. Use hyphens for multi-word components (such as `region-card`).
- **Props:** Attributes passed at the use site become props. They are exposed both as bare variables (`name`, `revenue`) and on the `props` object (`props.name`). Hyphenated attribute names map to underscores (`value-color` becomes `value_color`).
- **Numeric props:** Attribute values that parse as valid numbers arrive as JavaScript numbers. Other attributes arrive as strings.
- **Slots:** The `<slot />` element is replaced by child nodes provided at the use site. Components support a single default slot.
- **Attributes not forwarded:** Attributes like `class`, `id`, and `style` on a component call site are not forwarded to internal container elements automatically. Pass styling flags under explicit prop names (such as `alert` or `variant`) and map them to classes inside the component.
- **External component files:** Components can be defined in separate files and imported using `<link rel="component" href="components.html">`. Local definitions override imported ones of the same name.
- **Removal:** `<component>` definition blocks are removed from final slide output.

![Executive summary slide preview](../images/guide/05-data-driven-decks/executive-summary.png)
*Slide preview rendered by presentlib, showing executive summary KPI cards and alert borders generated from data and components.*

## Built-in components

presentlib provides four built-in components available without prior declaration:

| Component | Key Props | Default Slot Content |
|---|---|---|
| `<stat>` | `value`, `label`, `detail`, `layout` (`stacked` or `inline`), `value_color`, `value_size` | None |
| `<callout>` | `value`, `title`, `value_color`, `value_size`, `value_width` | Body description text |
| `<legend-item>` | `color`, `marker` (`circle` or `square`), `size`, `text_color` | Legend label text |
| `<process-step>` | `title`, `color`, `kind` (`chevron`) | Step description text |

Example usage:

```html
<row gap="16pt">
  <stat value="$19.8M" label="total revenue" value-color="primary" />
  <callout value="4.2x" title="Execution Speed">Automated pipelines reduced cycle time.</callout>
</row>

<row gap="12pt">
  <legend-item color="teal" marker="circle">Production</legend-item>
  <legend-item color="purple" marker="square">Staging</legend-item>
</row>

<row gap="12pt">
  <process-step title="Extract" color="primary">Load CSV datasets</process-step>
  <process-step title="Transform" color="teal">Aggregate metrics</process-step>
  <process-step title="Render" color="purple">Compile native deck</process-step>
</row>
```

You can override any built-in component by declaring a `<component>` with the same name.

## Before and after

Compare manually maintaining repeated card structures against using a data-driven component loop:

```html
<!-- Before: Hand-duplicated card markup -->
<box class="card">
  <p class="note">EMEA</p>
  <p class="big" color="primary">$19.8M</p>
  <p class="note">31% margin</p>
  <p class="note">On target</p>
</box>
<box class="card">
  <p class="note">APAC</p>
  <p class="big" color="teal">$13.3M</p>
  <p class="note">31% margin</p>
  <p class="note">On target</p>
</box>
<box class="card-alert">
  <p class="note">Americas</p>
  <p class="big" color="purple">$18.6M</p>
  <p class="note">13% margin</p>
  <p class="note">Below target</p>
</box>

<!-- After: Reusable component combined with p-for -->
<region-card p-for="r in byRegion"
             name="{{ r.name }}"
             revenue="{{ r.revenue }}"
             margin="{{ r.margin }}"
             accent="{{ r.color }}"
             alert="{{ r.margin < meta.targetMargin * 100 ? 1 : 0 }}">
  <p class="note" p-if="r.margin < meta.targetMargin * 100">Below target</p>
  <p class="note" p-if="r.margin >= meta.targetMargin * 100">On target</p>
</region-card>
```

| Dimension | Manual Maintenance | Data-Driven Template |
|---|---|---|
| **Data updates** | Edit every number across slides by hand | Replace or refresh `sales.csv` |
| **New categories** | Copy-paste boxes, adjust grid columns, add slides | Rebuild; loops expand automatically |
| **Design adjustments** | Modify styling attributes on every duplicate element | Update `<component name="region-card">` once |
| **Integrity** | High risk of mismatched totals or inconsistent rounding | Calculations run in script assertions |

## Sandbox rules and limits

JavaScript execution is sandboxed to ensure fast, deterministic, and safe builds:

| Boundary | Restriction |
|---|---|
| **Engine** | QuickJS (ES2020 standard features supported) |
| **Execution Timeout** | 500 ms total across all scripts and expressions |
| **Memory Limit** | 32 MB heap space |
| **Stack Limit** | 1 MB execution stack |
| **File System** | Read-only access via `loadCSV`, `loadJSON`, and `<script src>` |
| **Path Constraints** | Relative paths within deck tree only (no absolute paths, no `..`) |

### What is not available in the sandbox

- **No network access:** `fetch`, `XMLHttpRequest`, and socket APIs are disabled.
- **No Node.js or browser globals:** `window`, `document`, `process`, `require`, and `fs` do not exist.
- **No asynchronous timers:** `setTimeout`, `setInterval`, and `setImmediate` are unavailable.
- **No file writes:** Scripts cannot create, modify, or delete files on disk.
- **No parent directory traversal:** Passing paths containing `..` or absolute paths raises a security error: `disallowed path`.

## Edge cases and considerations

- **Component props evaluate as strings:** Passing a boolean expression like `alert="{{ r.margin < 30 }}"` passes the string `"true"` or `"false"`. In JavaScript, non-empty strings are truthy, so `"false"` evaluates as true. Pass numbers (`alert="{{ condition ? 1 : 0 }}"`) or compare string values explicitly (`alert === 'true'`).
- **Reserved words in component props fail:** Never use JavaScript reserved keywords as prop names on component use sites (`class`, `for`, `default`, `new`, `if`, `return`, `var`). Props are destructured into local scope; reserved words cause syntax errors like `Unexpected token ')'` or `invalid destructuring target`. Use alternatives such as `variant`, `kind`, `accent`, or `alert`.
- **Paths resolve relative to main deck:** `loadCSV` and `loadJSON` resolve relative to the main deck file directory, regardless of whether the call appears in an included sub-file.
- **`{{ }}` in `<style>` blocks:** Stylesheets are parsed as static CSS before template evaluation. Interpolation expressions inside `<style>` are not evaluated. Pass dynamic colors or sizes via element attributes or inline `style="..."`.
- **Empty CSV values:** Missing or empty cells in CSV rows parse as empty strings `""` rather than `null` or `0`. Use `Number(r.val) || 0` when performing arithmetic on optional columns.
- **Numeric loop iteration cap:** Numeric loops (`p-for="n in count"`) are capped at 500 iterations.
- **WebAssembly limitations:** In WebAssembly environments (`presentlib-wasm`), `<script>` blocks are dropped and template expressions remain unexpanded. Compile data-driven decks using the CLI or Python library before distribution.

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

| Error Output | Root Cause | Fix |
|---|---|---|
| `JavaScript error: <name> is not defined` | A variable referenced in `{{ }}` or `<script>` was not declared. | Ensure top-level variables are declared in `<script>`. |
| `disallowed path` | `loadCSV` or `loadJSON` received an absolute path or path with `..`. | Place data files inside the deck folder and use relative paths. |
| `Script execution timed out (>500ms)` | An infinite loop or heavy computation exceeded the sandbox time limit. | Simplify calculations or pre-process data before compilation. |
| `Invalid p-for syntax` | The directive was not formatted as `item in expr` or `(item, i) in expr`. | Correct the loop expression syntax. |
| `JavaScript error: Unexpected token ')'` | A component attribute used a reserved word like `class="card"`. | Rename the prop to `variant="card"` or `kind="card"`. |

## See also

- [JavaScript and templates reference](../js-templates.md)
- [HTML reference: element dictionary](../html-reference.md)
- [CSS reference: variables and tokens](../css-reference.md)
- [API reference: CLI commands](../api-reference.md#command-line)
- Previous: [4. Data visualization](04-data-visualization.md)
- Next: [6. Structure and presentation behavior](06-structure-and-presentation.md)
