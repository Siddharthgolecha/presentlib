# 4. Data visualization

This chapter covers the three native ways to show structured information: charts, tables and SmartArt. All three stay editable in PowerPoint. A chart keeps its data behind "Edit Data", a table is a real table, and SmartArt opens in the Text Pane.

- [Choosing a form](#choosing-a-form)
- [Charts](#charts)
- [Combo charts and trendlines](#combo-charts-and-trendlines)
- [Parts of a whole](#parts-of-a-whole)
- [Tables](#tables)
- [SmartArt](#smartart)
- [Previewing and checking](#previewing-and-checking)
- [Edge cases](#edge-cases)
- [See also](#see-also)

The examples are [`examples/guide/04-charts-tables.html`](../../examples/guide/04-charts-tables.html) and [`examples/guide/04-smartart.html`](../../examples/guide/04-smartart.html). For every chart kind, see [`examples/charts_gallery.html`](../../examples/charts_gallery.html). For every SmartArt layout, see [`examples/smartart_gallery.html`](../../examples/smartart_gallery.html).

## Choosing a form

| You want to show | Use | Why |
|---|---|---|
| A comparison, a trend or a share | `<chart>` | Position and length are read faster than numbers |
| Exact values the reader will look up | `<table>` | No guessing from a bar height |
| Steps, hierarchy, cycles or relationships | `<smartart>` | Text-first diagrams the author can restructure in PowerPoint |
| Free-form boxes and arrows | `<diagram>` or `<shape>` | See [chapter 3](03-text-media-shapes.md) |

## Charts

```html
<chart kind="column" flex="1" categories="Q1, Q2, Q3, Q4" show-values="true">
  <series name="2025" color="neutral" values="12, 18, 24, 31" />
  <series name="2026" color="primary" values="15, 22, 29, 38" />
  <legend pos="bottom" />
</chart>

<chart kind="line" flex="1" categories="Jan, Feb, Mar, Apr, May, Jun">
  <series name="Users" color="teal" values="40, 46, 55, 61, 74, 88" />
  <axis pos="left" title="Users (k)" />
  <ref-line axis="left" value="60" label="Target" color="red" />
  <legend visible="false" />
</chart>
```

- **Data is text.** `categories` and `values` are comma-separated strings. This is what makes charts easy to drive from a script (chapter 5).
- **`kind`** selects `column`, `bar`, `stacked_column`, `stacked_bar`, the `_100` stacked forms, `line`, `area`, `stacked_area`, `pie`, `doughnut`, `scatter`, `bubble`, `radar` or `combo`. Hyphens work in place of underscores. An unknown value gives `column`, with no warning.
- **Colour** takes a theme token (`primary`, `teal`, `neutral`) or a hex value, so the chart follows the deck theme.
- **Give the chart a size.** `flex="1"` in a column or row lets it fill the space left over. Without it the chart has only its default size.
- **Axes and guides.** `<axis pos="left" title="...">` titles an axis and can set `min`, `max`, `scale="log"` and `gridlines`. `<ref-line>` draws a horizontal or vertical reference.
- **Shorthand.** A single series can be written as attributes on the chart: `values="..." name="..."`.

## Combo charts and trendlines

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

The two series have different units, so each one gets its own value axis: `axis="right"` puts the margin line on a secondary axis. Plotted on one axis, the margin line would sit flat at the bottom.

- In a `combo` chart each series sets its own `kind` (`column`, `line` or `area`).
- `<trendline>` goes inside the series it fits. `type` is `linear`, `exponential`, `logarithmic`, `polynomial` (with `order`), `power` or `moving-average` (with `period`). `display-eq` and `display-r2` print the equation and R squared on the chart.
- The compiled chart for this slide contains the trendline, two value axes and a legend. The SVG preview draws all of them.

## Parts of a whole

```html
<stack flex="1">
  <chart kind="doughnut" hole="65">
    <series labels="Product, Services, Licences" colors="primary, purple, teal"
            values="62, 25, 13" show-values="true" label-color="white" />
    <legend pos="bottom" />
  </chart>
  <col align="center" justify="center">
    <p class="center-num">$38M</p>
    <p class="note">Q4 total</p>
  </col>
</stack>
```

This shows how features compose. A `<stack>` layers a text block over a doughnut, which puts a headline number in the hole. The chart stays a native chart, and the number stays editable text.

- For pie and doughnut charts, `labels` and `colors` on the series name each slice. `hole` sets the doughnut hole size, and `first-angle` rotates the start.
- `show-percent="true"` labels slices with percentages instead of values.
- Stacked kinds such as `stacked-bar` take a `gap-width` to set bar spacing.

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

- `borders` is `all` or `none`. Any other value, including `horizontal`, gives horizontal rules, which is also the default.
- `col-widths` takes relative weights. `header-fill` takes a colour or token. `zebra` shades alternate rows.
- Cells take `colspan`, `rowspan`, `bg`, `color`, `border-color` and `align`. Right-align numbers so digits line up.
- A cell holds inline markup in a single paragraph. For lists or nested layout inside a grid of data, use a `<grid>` of boxes instead.
- Colour is a good place for the theme tokens: `green` and `red` here follow the theme.
- A table's height comes from its rows. In the example it sits in a `row` with `align="start"` so it keeps that height and is not stretched to fill the slide.

## SmartArt

There are three equivalent ways to author the same diagram, shown on the first slide of the SmartArt example:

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

Pick the one that matches where your content lives: the explicit element for authored diagrams, the list attribute when a plain bullet list should become a diagram, and the CSS rule when a data-driven loop already produces boxes.

Layouts fall into families. The names are case-insensitive and `_` counts as `-`.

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

Things the examples demonstrate:

- **Nesting makes hierarchy.** In the `org-chart`, nested `<item>` elements are reports and `role="assistant"` makes a side branch (see "Chief of Staff").
- **`titled-matrix`** takes `x-axis` and `y-axis` labels.
- **`quick-style`** (`flat`, `subtle`, `elevated`, `outline`, `gradient`) sets the look. **`color-scheme`** (`colorful`, `monochrome`, `accent-gradient`, `dark-outline`) sets the palette. The funnel uses `monochrome`. `colors="navy, primary, ..."` colours items in turn.
- **Picture layouts need images.** Give each item `img="..."` (a path relative to the deck). An item without one is drawn as an empty tile.
- **Size it.** Give the diagram a `height`, or `flex="1"` inside a column. With `height="auto"` the layout's default height is used.

## Previewing and checking

Run `presentlib build deck.html --svg out` for a quick look. The SVG preview draws the legend, value labels, axis numbers and axis titles, following the same rules as the `.pptx`: the legend appears for several series (or for pie and doughnut slices) and respects `pos`, and value labels follow `data-labels`, `show-values` and `label-points`.

The preview is still an approximation of PowerPoint's own chart engine:

- Axis numbers sit at fixed steps (quarters of the axis, or powers of the base on a log axis). PowerPoint picks its own "nice" steps, so the numbers can differ.
- Legend and label widths are estimated, so long names may wrap or be cut off differently.
- Radar previews draw no value labels, although the `.pptx` radar chart can show them.
- Scatter and bubble charts have no value labels or axis titles, in the preview or in the `.pptx`.

For an exact check, `presentlib verify` (which needs LibreOffice) or opening the `.pptx` is the reliable test.

`presentlib lint --strict` reports SmartArt text that does not fit its shapes. Shorten the text or give the diagram more room.

## Edge cases

- **Silent fallbacks.** An unknown chart `kind`, `quick-style` or `color-scheme` is ignored and the default is used, with no warning. Check the result after changing them.
- **`<legend>`, `<axis>` and friends are only valid inside `<chart>`.** Elsewhere they are generic containers. For a manual legend entry, use the `legend-item` component.
- **Data lists must match.** `values`, `categories` and `labels` are matched by position. A short list gives missing points, not an error.
- **Chart attributes take text.** When generating charts from data, build the comma-separated strings in the script first (chapter 5).
- **Tables hold inline content.** A cell is one paragraph of inline markup.
- **Picture SmartArt without `img`** draws empty tiles.
- **A reference line's label** is in the file, but the LibreOffice render drew the line without its label. Check the label in the viewer your audience uses.

## See also

- [HTML reference: tables](../html-reference.md#tables), [charts](../html-reference.md#charts), [SmartArt](../html-reference.md#smartart)
- [CSS reference: SmartArt properties](../css-reference.md#smartart-properties)
- Previous: [3. Text, media and shapes](03-text-media-shapes.md)
- Next: [5. Data-driven decks](05-data-driven-decks.md)
