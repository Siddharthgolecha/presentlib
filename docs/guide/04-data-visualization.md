# 4. Data visualization

This chapter covers the three native ways to show structured information: charts, tables and SmartArt. All three compile to native PowerPoint objects. A chart keeps its data behind "Edit Data", a table is a real table, and SmartArt opens in the Text Pane. The chapter ends with a decision table for choosing between them and a diagram.

- [The problem](#the-problem)
- [Choosing a form](#choosing-a-form)
- [Charts](#charts)
- [Combo charts, trendlines and error bars](#combo-charts-trendlines-and-error-bars)
- [Parts of a whole](#parts-of-a-whole)
- [The embedded workbook](#the-embedded-workbook)
- [Tables](#tables)
- [Before and after: a table against a chart](#before-and-after-a-table-against-a-chart)
- [In-cell visuals](#in-cell-visuals)
- [SmartArt](#smartart)
- [ChartEx kinds: waterfall, funnel and treemap](#chartex-kinds-waterfall-funnel-and-treemap)
- [Full example: an operations review](#full-example-an-operations-review)
- [Previewing and checking](#previewing-and-checking)
- [Edge cases](#edge-cases)
- [See also](#see-also)

The examples for this chapter are in [`examples/guide/04-data-visualization/`](../../examples/guide/04-data-visualization/):

| File | Contents |
|---|---|
| [`charts-tables.html`](../../examples/guide/04-data-visualization/charts-tables.html) | Charts, error bars, trendlines, tables, a table-against-chart comparison, data bars and sparklines |
| [`smartart.html`](../../examples/guide/04-data-visualization/smartart.html) | The three SmartArt authoring forms, hierarchy, matrix, cycle, funnel, quick styles, colour schemes, picture layout |
| [`operations-review.html`](../../examples/guide/04-data-visualization/operations-review.html) | A scorecard table, a line chart with uncertainty, and the waterfall, funnel and treemap kinds |

For every chart kind, see [`examples/charts_gallery.html`](../../examples/charts_gallery.html). For every SmartArt layout, see [`examples/smartart_gallery.html`](../../examples/smartart_gallery.html).

## The problem

A slide that shows data usually goes wrong in one of two ways. The author pastes a screenshot of a chart, which cannot be edited or restyled, or the author draws bars by hand with shapes and has to move every one of them when a number changes. presentlib instead compiles a short text description into a native object that PowerPoint can edit:

```html
<chart kind="column" categories="Q1, Q2, Q3" values="12, 18, 24" name="Revenue" />
```

This is the smallest useful chart. `values` and `name` are a shorthand for a single series. The result is a native chart with an embedded workbook, not a picture.

## Choosing a form

```mermaid
flowchart TD
  Start{What structured information do you want to show?}
  
  Start -->|Quantitative values| Quant{Do readers need exact numbers or visual trends?}
  Quant -->|Exact numbers to look up| TabDecision{Need in-cell visual cues?}
  TabDecision -->|Numbers only| TableNode[table: Clean structured tabular data]
  TabDecision -->|Numbers with visual context| InCellNode[table with data-bar or sparkline: In-cell indicators]
  
  Quant -->|Trends, comparisons, or shares| ChartDecision{Specialized chart structure?}
  ChartDecision -->|Standard trends or rankings| ChartNode[chart: Column, bar, line, combo, pie, or doughnut]
  ChartDecision -->|Bridges, funnels, or hierarchical shares| ChartExNode[chart kind waterfall, funnel, or treemap]
  
  Start -->|Qualitative steps or relationships| Qual{Text-first structure or custom flow?}
  Qual -->|Steps, hierarchies, cycles, matrices| SmartArtNode[smartart: Native SmartArt with Text Pane support]
  Qual -->|Custom network or code-defined graph| DiagramNode[diagram with Mermaid or shape with connector]
```

| You want to show | Use | Why |
|---|---|---|
| A comparison, a trend or a share | `<chart>` | Position and length are read faster than numbers |
| Exact values the reader will look up | `<table>` | No guessing from a bar height |
| Exact values plus a quick visual cue per row | `<table>` with `<data-bar>` or `<sparkline>` | The table stays native and each cell gets a visual |
| Steps, hierarchy, cycles or relationships made of short text | `<smartart>` | Text-first diagrams that the author can restructure in PowerPoint |
| Free-form boxes and arrows, or flow charts written as code | `<diagram>` or `<shape>` with `<connector>` | Full control of placement and routing. See [chapter 3](03-content.md) |
| A bridge, a conversion or a hierarchical share | `<chart kind="waterfall">`, `funnel` or `treemap` | Dedicated chart kinds, with a viewer compatibility note below |

Two rules of thumb. If the reader needs the numbers, use a table, and if the reader needs the shape of the numbers, use a chart. If the content is words in boxes with a relationship between them, use SmartArt before drawing it by hand.

## Charts

The first slide of `charts-tables.html` shows two ordinary charts side by side:

```html
<chart kind="column" flex="1" categories="Q1, Q2, Q3, Q4" show-values="true"
       alt="Revenue by quarter. 2026 is above 2025 in every quarter.">
  <series name="2025" color="neutral" values="12, 18, 24, 31" />
  <series name="2026" color="primary" values="15, 22, 29, 38" />
  <legend pos="bottom" />
</chart>

<chart kind="line" flex="1" categories="Jan, Feb, Mar, Apr, May, Jun"
       alt="Active users grow from 40 to 88 thousand and pass the target of 60 in April.">
  <series name="Users" color="teal" values="40, 46, 55, 61, 74, 88" />
  <axis pos="left" title="Users (k)" min="0" max="100" />
  <ref-line axis="left" value="60" label="Target" color="red" />
  <callout series="0" point="3" dx="-70pt" dy="-40pt">Target passed</callout>
  <legend visible="false" />
</chart>
```

What each part does:

- **`kind`** selects the chart type: `column`, `bar`, `stacked_column`, `stacked_bar`, the `_100` stacked forms, `line`, `area`, `stacked_area`, `pie`, `doughnut`, `scatter`, `bubble`, `radar` or `combo`. Hyphens work in place of underscores.
- **Data is text.** `categories` and `values` are comma-separated strings. This is what makes charts easy to drive from a script ([chapter 5](05-data-driven-decks.md)).
- **`<series>`** carries `name`, `color` and `values`. A colour is a theme token (`primary`, `teal`, `neutral`) or a hex value, so the chart follows the deck theme.
- **`<legend>`** takes `pos` (`bottom`, `top`, `left`, `right`) or `visible="false"`.
- **`<axis>`** titles an axis and controls bounds and appearance: `pos` (`left`, `bottom`, `top`, `right`), `min`, `max`, `scale="log"`, `major-interval`, `minor-interval`, `tick-direction` (`none`, `inside`, `outside`, `cross`), `minor-tick-direction`, `major-gridlines`, `minor-gridlines`, and `autoscale` (`locked` default vs `auto`).
- **Styling gridlines with CSS:** Rules targeting `chart axis[pos="left"]` accept `gridline-color`, `gridline-width`, and `gridline-dash` (`solid`, `dashed`, `dotted`) plus `minor-gridline-*` equivalents, updating both the browser preview and the editable PowerPoint chart.

Presentlib uses the same value-axis scale and tick intervals in the preview and the exported chart by default (`autoscale="locked"`), so PowerPoint retains those bounds when you edit the chart data. Set `autoscale="auto"` on `<axis>` to leave unauthored bounds and intervals automatic in PowerPoint so charts rescale dynamically after **Edit Data** (note that in `auto` mode PowerPoint may choose a different scale from the browser preview).
- **`<series marker="...">`** supports `none`, `circle`, `square`, `diamond`, `triangle`, and `auto` for line and combo series, and `<plot-area x y w h>` lets you tune plot margins explicitly.
- **`<ref-line>`** draws a horizontal (`axis="left"`) or vertical (`axis="bottom"`) reference at a value, with an optional `label`.
- **`<callout>`** adds an editable label with a leader line at one point. `series` and `point` are zero-based, and `dx` and `dy` are offsets from the point. Here the callout marks April, which is point 3.
- **Data labels** come from `show-values="true"`, or from a `<datalabels visible="true" color="white" />` child. The stacked bar on the third slide uses the child form. `show-percent`, `format`, `label-color` and per-series `label-points` refine them.
- **Give the chart a size.** `flex="1"` in a `row` or `column` lets the chart fill the space left over. Without a size it has only its default size.
- **`alt`** is the description that screen readers read. See [chapter 9](09-quality-and-pitfalls.md) for the accessibility lint.

![Column and line charts preview](../images/guide/04-data-visualization/column-and-line-charts.png)
*Slide preview rendered by presentlib, showing side-by-side native column and line charts with values, target reference line, and callout.*

## Combo charts, trendlines and error bars

Two series with different units need two value axes. A `combo` chart gives each series its own `kind` and lets one series use the right-hand axis:

```html
<chart flex="1" kind="combo" categories="Q1, Q2, Q3, Q4">
  <series name="Revenue ($M)" kind="column" color="primary" values="42, 58, 74, 96" show-values="true">
    <trendline type="linear" color="navy" display-r2 />
  </series>
  <series name="Gross margin (%)" kind="line" axis="right" color="teal" values="51, 54, 59, 63" />
  <axis pos="left" title="Revenue ($M)" />
  <axis pos="right" title="Margin (%)" gridlines="false" />
  <legend pos="bottom" />
</chart>
```

Plotted on a single axis, the margin line would sit flat at the bottom of the chart, because its values are small next to the revenue values. `axis="right"` is what keeps both series readable.

- A series in a `combo` chart sets `kind` to `column`, `line` or `area`.
- **`<trendline>`** goes inside the series it fits. `type` is `linear`, `exponential`, `logarithmic`, `polynomial` (with `order` from 2 to 6), `power` or `moving-average` (with `period`). `display-eq` and `display-r2` print the equation and the R squared value on the chart, and `dashed` defaults to `true`.
- **`<error-bars>`** goes inside a series, as a fixed amount, a percentage, or custom values:

```html
<series name="Latency" color="primary" values="120, 135, 128">
  <error-bars type="custom" plus="8, 12, 6" minus="5, 9, 4" />
</series>
```

Custom error bars need one plus value and one minus value per point. `type="fixed" value="2"` and `type="percentage" value="10"` take a single amount. Ordinary column and line previews draw the bars.

Running the build on `charts-tables.html` and reading the compiled chart parts confirms what reached the file. The combo slide contains a `linear` trendline with `dispRSqr` set to `1` and `dispEq` set to `0`. The polynomial trendline on the fourth slide has `order` `2` and `dispEq` `1`. The custom error bars compile to `errBarType` `both`.

![Combo chart and trendline preview](../images/guide/04-data-visualization/combo-and-trendlines.png)
*Slide preview rendered by presentlib, showing a dual-axis combo chart with revenue columns, gross margin line, and linear trendline.*

## Parts of a whole

```html
<stack flex="1">
  <chart kind="doughnut" hole="65" alt="Revenue mix: product 62 percent, services 25, licences 13.">
    <series labels="Product, Services, Licences" colors="primary, purple, teal"
            values="62, 25, 13" show-values="true" label-color="white" />
    <legend pos="bottom" />
  </chart>
  <column align="center" justify="center">
    <p class="center-num">$38M</p>
    <p class="note">Q4 total</p>
  </column>
</stack>
```

This shows how features compose. A `<stack>` layers a text block over a doughnut, which puts a headline number in the hole. The chart stays a native chart and the number stays editable text.

- For `pie` and `doughnut`, `labels` and `colors` on the series name each slice. `hole` sets the doughnut hole size from 10 to 90, and `first-angle` rotates the start.
- `show-percent="true"` labels slices with percentages instead of values.
- Stacked kinds such as `stacked-bar` take `gap-width` to set bar spacing.

## The embedded workbook

Every chart in a built deck carries an embedded `.xlsx` workbook. In PowerPoint, "Edit Data" opens it, and the chart follows the cells. There is nothing to enable. Opening the built `charts-tables.html` package shows eight charts and eight workbooks under `ppt/embeddings/`. The first workbook holds the first chart's data as a table:

| Category | 2025 | 2026 |
|---|---|---|
| Q1 | 12 | 15 |
| Q2 | 18 | 22 |
| Q3 | 24 | 29 |
| Q4 | 31 | 38 |

Editing the workbook in PowerPoint changes the chart but not the HTML source. Keep the HTML as the source of truth and rebuild when numbers change. A callout, a data bar or a sparkline is a separate slide object, so reposition it after editing data in PowerPoint (see [In-cell visuals](#in-cell-visuals)).

## Tables

```html
<table borders="horizontal" header-fill="surface" zebra col-widths="2, 1, 1">
  <thead><tr><th>Region</th><th align="right">Revenue</th><th align="right">Growth</th></tr></thead>
  <tbody>
    <tr><td>EMEA</td><td align="right">$4.2M</td><td align="right" color="green">+12%</td></tr>
    <tr><td>Americas</td><td align="right">$4.8M</td><td align="right" color="red">-3%</td></tr>
    <tr><td colspan="3" bg="surface"><i>Growth is year over year.</i></td></tr>
  </tbody>
</table>
```

| Attribute | Effect |
|---|---|
| `borders` | `all` or `none`. Any other value, including `horizontal`, gives horizontal rules. This is also the default. |
| `header-fill` | Fill for the header row, as a colour or theme token |
| `zebra` | Shades alternate rows |
| `col-widths` | Relative weights such as `"2, 1, 1"`, or `auto` |

Cells take `colspan`, `rowspan`, `bg`, `color`, `border-color` and `align`. The second table on the tables slide uses `rowspan="2"` on the first body cell, a `header-fill="primary"` header with white text, and `borders="all"`:

```html
<tr><td rowspan="2">Platform</td><td align="center">4</td><td align="center">6</td></tr>
<tr><td align="center">5</td><td align="center">7</td></tr>
```

- Right-align numbers so digits line up.
- A table's height comes from its rows. In the example the tables sit in a `row` with `align="start"`, so they keep their own height and are not stretched to fill the slide.
- A cell holds inline markup in a single paragraph by default. For richer cells, the reference lists `col-widths="auto"`, `padding`, `valign`, per-side border colours and several `<p>` elements per cell.
- Use a template expression in `bg` for a conditional fill computed at build time. The operations review uses `bg="{{ targetMet ? '#DCFCE7' : '#FEE2E2' }}"`.

![Native tables preview](../images/guide/04-data-visualization/tables.png)
*Slide preview rendered by presentlib, showing native tables with horizontal rules, zebra striping, row spanning, and custom header fills.*

## Before and after: a table against a chart

The same three numbers are shown twice on the sixth slide of `charts-tables.html`:

```html
<table flex="1" borders="horizontal" header-fill="surface" col-widths="2, 1">
  <thead><tr><th>Region</th><th align="right">Revenue ($M)</th></tr></thead>
  <tbody>
    <tr><td>EMEA</td><td align="right">4.2</td></tr>
    <tr><td>APAC</td><td align="right">2.4</td></tr>
    <tr><td>Americas</td><td align="right">4.8</td></tr>
  </tbody>
</table>

<chart kind="bar" flex="1" height="200pt" categories="Americas, EMEA, APAC" show-values="true"
       alt="Revenue by region in millions: Americas 4.8, EMEA 4.2, APAC 2.4.">
  <series name="Revenue ($M)" color="primary" values="4.8, 4.2, 2.4" />
  <legend visible="false" />
</chart>
```

| | Table | Bar chart |
|---|---|---|
| Reader finds an exact value | Immediately | Needs the data label |
| Reader sees that APAC is about half of the others | Has to compare numbers | Sees it from the bar length |
| Reader sees the ranking | Has to sort mentally | Visible when categories are ordered by value |
| Lines of source | One row per region | One category and one value per region |

Both forms are native and editable, so the choice is about the reader and not about the tool. When both matter, put the chart next to the table, or use a table with in-cell visuals.

The chart lists the categories from largest to smallest, so it reads as a ranking. In the SVG and PNG preview the first category is drawn at the top of a `bar` chart. Check the order in the viewer you present with.

## In-cell visuals

A table can carry a visual in a cell:

```html
<tr>
  <td>Support</td><td align="right">91%</td>
  <td><data-bar value="91" max="100" color="primary" track="#DBEAFE" /></td>
  <td><sparkline values="78,84,83,88,91" color="primary" /></td>
</tr>
```

- **`<data-bar>`** draws a bar for `value` on a scale from `min` to `max` (the operations review sets both). `color` is the fill and `track` is the background.
- **`<sparkline>`** draws a small line from comma-separated `values`.
- The table stays native. The bars and sparklines are editable slide objects placed over the cells at build time. If you resize a cell in PowerPoint, move the visual by hand, or rebuild from source.
- Keep the number visible. The example shows `91%` next to the bar, so the visual supports the value and does not replace it.

![In-cell visuals preview](../images/guide/04-data-visualization/in-cell-visuals.png)
*Slide preview rendered by presentlib, showing data bars and sparklines embedded within native table cells.*

## SmartArt

SmartArt compiles to native, editable PowerPoint SmartArt. There are three ways to author the same diagram. The first slide of `smartart.html` shows them one above the other.

```html
<!-- 1. Explicit element -->
<smartart type="chevron" quick-style="gradient" height="95pt">
  <item title="1. Discover">Research <b>users</b></item>
  <item title="2. Build" class="highlight">Ship a slice</item>
  <item title="3. Measure">Check results</item>
</smartart>

<!-- 2. Attribute on a list -->
<ul smartart="arrow-process" quick-style="subtle" colors="navy, primary, purple, teal" height="95pt">
  <li><b>Parse</b></li> <li><b>Style</b></li> <li><b>Layout</b></li> <li><b>Emit</b></li>
</ul>

<!-- 3. CSS rule on a container -->
<row class="css-steps" height="95pt">
  <box><p>Phase 1</p></box> <box><p>Phase 2</p></box> <box><p>Phase 3</p></box>
</row>
```

```css
.css-steps { smartart: steps; smartart-style: outline; gap: 14pt; }
.highlight { background: #6929c4; color: #ffffff; }   /* per-item styling */
```

Pick the form that matches where your content lives:

| Form | Use when |
|---|---|
| `<smartart>` element | The diagram is authored on purpose. Only this form takes `type`, item `title`, `role`, `img` and nested items directly. |
| `smartart` attribute on a list | A plain bullet list should become a diagram, so the source stays readable as a list |
| CSS `smartart:` on a container | A loop already produces boxes ([chapter 5](05-data-driven-decks.md)) and you want to switch the look in the stylesheet |

### Families and layouts

Layout names are case-insensitive and `_` counts as `-`. The full table with aliases and default heights is in the [HTML reference](../html-reference.md#layouts).

| Family | Layouts | Use for |
|---|---|---|
| Process | `chevron`, `arrow-process`, `steps`, `timeline` | Sequences |
| List | `horizontal-list`, `vertical-list`, `accent-list` | Grouped points |
| Hierarchy | `org-chart`, `horizontal-hierarchy` | Reporting lines and trees |
| Cycle | `cycle`, `radial` | Loops and hub-and-spoke |
| Matrix | `matrix`, `titled-matrix` | Two-by-two comparisons |
| Pyramid | `pyramid`, `inverted-pyramid`, `funnel` | Levels and conversion |
| Relationship | `venn`, `converging`, `target`, `equation` | Overlaps and combinations |
| Picture | `picture-strips`, `captioned-pictures`, `picture-accent` | Items with images |

![SmartArt process layouts preview](../images/guide/04-data-visualization/smartart-process.png)
*Slide preview rendered by presentlib, showing chevron, arrow process, and step diagrams in native SmartArt format.*

The second and third slides of `smartart.html` show a hierarchy, a matrix, a cycle and a funnel:

```html
<smartart type="org-chart" quick-style="elevated" flex="1">
  <item title="Head of Product">
    <item title="Chief of Staff" role="assistant" />
    <item title="Design"><item title="Research" /><item title="Systems" /></item>
    <item title="Engineering"><item title="Web" /><item title="Platform" /></item>
  </item>
</smartart>

<smartart type="titled-matrix" x-axis="Effort" y-axis="Impact" flex="1">
  <item title="Quick wins">Ship first</item>
  <item title="Big bets">Plan a roadmap</item>
  <item title="Fill-ins">Automate</item>
  <item title="Defer">Cut scope</item>
</smartart>
```

- **Nesting makes hierarchy.** In the `org-chart`, nested `<item>` elements are reports, and `role="assistant"` makes a side branch ("Chief of Staff" in the example).
- **`titled-matrix`** takes `x-axis` and `y-axis` labels.
- **Item text.** `title` is the heading. The rest of the item's content is body text and supports inline markup such as `<b>`.
- **Size it.** Give the diagram a `height`, or `flex="1"` inside a column. With `height="auto"` the layout's default height is used.

### Quick styles and colour schemes

`quick-style` sets the look and `color-scheme` sets the palette:

| Setting | Values |
|---|---|
| `quick-style` | `flat`, `subtle`, `elevated`, `outline`, `gradient` |
| `color-scheme` | `colorful`, `monochrome`, `accent-gradient`, `dark-outline` |
| `colors` | Comma-separated theme tokens or hex colours, used to colour items in turn |

The fourth slide of `smartart.html` draws the same three-step process in each quick style. The `outline` row uses `color-scheme="dark-outline"` and the `gradient` row uses `color-scheme="accent-gradient"`. The funnel on the third slide uses `monochrome`. A per-item class, such as `.highlight` above, overrides one item's `background`, `color`, `border-color`, `border-width` and `border-radius`.

### Picture layouts

```html
<smartart type="captioned-pictures" color-scheme="monochrome" quick-style="subtle" flex="1">
  <item title="Dashboard" img="assets/sample.png">Native charts</item>
  <item title="Metrics" img="assets/sample.png">Exact layout</item>
  <item title="Export" img="assets/sample.png">Editable PPTX</item>
</smartart>
```

Picture layouts draw each item's `img`. The path resolves relative to the deck file, so `smartart.html` uses its own `assets/sample.png`. An item without an image is drawn as an empty tile.

## ChartEx kinds: waterfall, funnel and treemap

Three kinds use `<item>` children instead of series:

```html
<chart kind="waterfall" width="780pt" height="350pt" alt="Operating budget grows from 100 to 123.">
  <item label="Opening" value="100" total />
  <item label="New projects" value="30" />
  <item label="Savings" value="-7" />
  <item label="Closing" value="123" total />
</chart>

<chart kind="funnel" width="400pt" height="330pt" alt="90 submissions narrowed to 15 accepted projects.">
  <item label="Submitted" value="90" />
  <item label="Reviewed" value="46" />
  <item label="Accepted" value="15" />
</chart>

<chart kind="treemap" width="400pt" height="330pt" alt="Project allocations by team and activity.">
  <item path="Operations/Automation" value="28" />
  <item path="Engineering/Data" value="25" />
</chart>
```

- A waterfall marks totals and subtotals with `total`. Other items are signed movements.
- Funnel and treemap values are nonnegative. A treemap uses `path="Group/Item"` to express the hierarchy and needs at least one positive value.
- **Viewer compatibility.** These kinds compile to ChartEx parts. The built operations review contains `chartEx2.xml`, `chartEx3.xml` and `chartEx4.xml` with embedded workbooks. Recent PowerPoint versions show native charts with an embedded workbook, and earlier versions display a placeholder. Other viewers may not draw them. Check support in the viewer that will present the deck, and keep a standalone table or an ordinary bar chart as a fallback for reports that must open anywhere.
- The SVG and PNG previews draw these three kinds as plain blocks that approximate the chart, with default colours and no styling. They are a layout check, not the final look.

![ChartEx waterfall and advanced kinds preview](../images/guide/04-data-visualization/waterfall-and-chartex.png)
*Slide preview rendered by presentlib, illustrating a ChartEx headcount waterfall chart alongside funnel and treemap layouts.*

## Full example: an operations review

[`operations-review.html`](../../examples/guide/04-data-visualization/operations-review.html) combines the pieces above in three slides: a native scorecard table with a conditional fill, a data bar and a sparkline, a line chart with fixed error bars, a chart data table and a callout, and then a waterfall, a funnel and a treemap.

```bash
presentlib lint examples/guide/04-data-visualization/operations-review.html --strict --accessibility
presentlib build examples/guide/04-data-visualization/operations-review.html --strict -o operations.pptx \
  --svg operations-svg --png operations-png --pdf operations.pdf
```

| Question | What the deck uses | What to check |
|---|---|---|
| Did the service meet its target? | A conditional fill, a data bar scaled from 0 to 100, and a sparkline in a native table | Keep the numerical result visible. Derive the status and bar from the same value in a recurring report. |
| How large is the uncertainty in demand? | Fixed error bars, a chart data table (`<data-table />`) and a callout on point 2 of series 0 | Replace the illustrative margin with the appropriate uncertainty measure. Custom bars need one plus and one minus value per point. |
| How did the budget change? | A waterfall with signed movements and explicit opening and closing totals | Reconcile the closing total with the opening balance and the movements. |
| How many submissions advanced? | A funnel with one nonnegative count per stage | Present the stages in the same order as the underlying process. |
| How is work allocated within teams? | A treemap with slash-delimited group and item paths | Use a bar chart if precise comparisons are the main goal. |

`presentlib build` only needs `-o`. The `--svg` and `--png` options are optional previews. The `--pdf` option was not run for this chapter, because it needs LibreOffice, so treat that part of the command as not executed.

The sparklines, data bars and the chart callout are separate slide objects. Review their positions if you resize a table cell or change chart values in PowerPoint. In the PNG preview of this deck, the chart's `<data-table />` labels were drawn stretched below the plot. If a review copy must be legible in every viewer, use a standalone `<table>` below the chart instead of `<data-table />`.

## Previewing and checking

Run `presentlib build deck.html --svg out` or `--png out` for a quick look at layout. These previews are an approximation of PowerPoint's chart engine, so use them to check placement and overlap, not final chart styling. Things seen when reviewing this chapter's decks:

- Axis numbers sit at fixed steps, which can differ from the steps PowerPoint chooses.
- The callout leader and label were drawn in the preview, and their position follows the `dx` and `dy` offsets from the point.
- Waterfall, funnel and treemap previews are plain blocks (see above).
- In `charts-tables.html` the polynomial trendline is on a `line` chart. An earlier attempt on a `scatter` chart drew the points but no trendline in the preview, so the example uses a line chart.

Run these checks on every deck:

```bash
presentlib lint charts-tables.html --strict --accessibility
presentlib build charts-tables.html --strict -o charts.pptx --svg charts-svg
```

Both commands succeeded for all three example decks. The charts and SmartArt objects carry an `alt` description because `lint --accessibility` reported the list and row SmartArt in an earlier draft of `smartart.html` as informative visuals without alt text. `presentlib verify` renders the deck a second time with LibreOffice and was not run for this chapter.

## Edge cases

These were checked by running the CLI on small decks.

- **Unknown chart `kind`.** `kind="sparkly"` compiled to a column chart (`barDir` `col` in the chart part). Strict lint and strict build both passed with no message, so check the result after changing `kind`.
- **Unknown `quick-style` or `color-scheme`.** `quick-style="fancy"` and `color-scheme="rainbow"` passed strict lint and strict build with no message. The reference says the default is used instead.
- **SmartArt text that does not fit.** SmartArt shrinks text to fit down to an 8pt floor. A long title and body in a 60pt-tall `chevron` produced `SmartArt (chevron) item '...' overflows its node box (307x60pt) even at 8pt autofit floor`. The same warning was printed four times for the one item. `lint` exits 0 and `lint --strict` and `build --strict` exit 1. A moderately long item in a taller diagram shrank its text and gave no warning. Shorten the text or give the diagram more height or width.
- **SmartArt with no items** is an error: `SmartArt (cycle) has no items — add <item> or <li> elements`.
- **Picture SmartArt without `img`** passed strict lint and draws empty tiles, so no message warns you.
- **Short data lists.** A `values` list of two numbers for four categories passed strict lint and strict build with no message. Data lists are matched by position, so count them yourself, or build them in a script.
- **Treemap with no positive value** is an error: `<chart>: treemap values must have a positive total`. It stops both lint and build.
- **`<legend>`, `<axis>` and friends are only valid inside `<chart>`.** A `<legend>` directly in a slide passed strict lint, because it is treated as a generic container. For a manual legend entry, use the `legend-item` component.
- **Table visuals are placed at build time.** Rebuild from source when a layout change should update cells and their visuals together.

## See also

- [HTML reference: tables](../html-reference.md#tables), [charts](../html-reference.md#charts), [SmartArt](../html-reference.md#smartart)
- [CSS reference: SmartArt properties](../css-reference.md#smartart-properties)
- [JavaScript templates](../js-templates.md): build chart and table data in a script
- [API reference](../api-reference.md): `lint`, `build`, `--svg`, `--png`, `--pdf`
- Previous: [3. Content](03-content.md)
- Next: [5. Data-driven decks](05-data-driven-decks.md)
