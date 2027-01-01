# 4. Data visualization

This chapter covers the three native ways to show structured information: charts, tables and SmartArt. All three compile to native PowerPoint objects. A chart keeps its data behind "Edit Data", a table is a real table, and SmartArt opens in the Text Pane. The second section has a decision table and a diagram for choosing between them.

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
- [ChartEx kinds: waterfalls, funnels, treemaps and statistical charts](#chartex-kinds)
- [Full example: an operations review](#full-example-an-operations-review)
- [Previewing and checking](#previewing-and-checking)
- [Edge cases](#edge-cases)
- [See also](#see-also)

The examples for this chapter are in [`examples/guide/04-data-visualization/`](../../examples/guide/04-data-visualization/):

| File | Contents |
|---|---|
| [`charts-tables.html`](../../examples/guide/04-data-visualization/charts-tables.html) | Twelve slides of electricity, income and CO₂ data: column and line charts, small multiples, a combo chart with a trendline, a doughnut and a 100% stacked bar, a stacked area, a log axis, a waterfall, error bars from published margins of error, a fitted curve, two tables, a table against a chart, and data bars and sparklines |
| [`smartart.html`](../../examples/guide/04-data-visualization/smartart.html) | The three SmartArt authoring forms, every layout family from process to picture, quick styles and colour schemes |
| [`operations-review.html`](../../examples/guide/04-data-visualization/operations-review.html) | Five slides on A&E waiting times in NHS Scotland: headline figures with a derived status, the trend against the standard, a table of boards, a waterfall and a funnel, and a treemap |
| [`dispatch-review.html`](../../examples/guide/04-data-visualization/dispatch-review.html) | One slide of illustrative depot data: a histogram, box-and-whisker plots and a sunburst |

All the data in the charts, tables and operations review decks is real and openly licensed; the dispatch review says on its slide that its data is illustrative. [`data/SOURCES.md`](../../examples/guide/04-data-visualization/data/SOURCES.md) lists each dataset with its publisher, licence and retrieval date, and `data/fetch_data.py` downloads the data again and rewrites the small files in `data/`. Builds read only those files, so they work offline. Each data deck has a script, `charts-tables.js` or `operations-review.js`, that computes every figure on the slides. The script stops the build with a message if the data does not reconcile or a claim in a heading no longer holds. [Chapter 5](05-data-driven-decks.md) covers deck scripts.

For every chart kind, see [`examples/charts_gallery.html`](../../examples/charts_gallery.html): all 21 kinds on four slides, one per card, each captioned with the markup it uses. For every SmartArt layout, see [`examples/smartart_gallery.html`](../../examples/smartart_gallery.html). For slide density, use the [annual results review](../../examples/guide/10-cookbook/annual-review/) ([chapter 10](10-cookbook.md#scenario-1-annual-results-review-from-published-statements)) as the reference: its slides combine charts, flow diagrams, waffles and a key-figures table, and a deck script derives every figure from the published statements.

## The problem

A slide that shows data usually goes wrong in one of two ways. The author pastes a screenshot of a chart, which cannot be edited or restyled, or the author draws bars by hand with shapes and has to move every one of them when a number changes. presentlib instead compiles a short text description into a native object that PowerPoint can edit:

```html
<chart kind="column" categories="Q1, Q2, Q3" values="12, 18, 24" name="Revenue" />
```

This is the smallest useful chart, written out by hand. It is not taken from the examples, which build their categories and values in a script. `values` and `name` are a shorthand for a single series. The result is a native chart with an embedded workbook, not a picture.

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
| Flows from sources to uses, such as sales to costs and profit | `presentlib.sankey` in a deck script | Editable bars and ribbons with a left-to-right entrance. See [Sankey diagrams](../js-templates.md#sankey-diagrams) |

Two rules of thumb. If the reader needs the numbers, use a table, and if the reader needs the shape of the numbers, use a chart. If the content is words in boxes with a relationship between them, use SmartArt before drawing it by hand.

## Charts

The first slide of `charts-tables.html` shows two ordinary charts side by side. The deck script fills in every value from `data/electricity.csv`:

```html
<row class="panels" flex="1">
  <column class="panel" flex="1">
    <p class="panel-title">Wind and solar share of generation, %</p>
    <chart kind="column" flex="1" categories="{{ shares.categories }}"
           alt="Wind and solar share of generation in {{ BASE }} and {{ YEAR }} for eight markets, led by {{ short(shares.leader.area) }} at {{ shares.leader.now.toFixed(1) }}%. The world reached {{ shares.world }}%.">
      <series name="{{ BASE }}" color="neutral" values="{{ shares.then }}" />
      <series name="{{ YEAR }}" color="primary" values="{{ shares.now }}" show-values="true" format="0" />
      <ref-line axis="left" value="{{ shares.world }}" label="World {{ YEAR }}: {{ shares.world }}%" color="muted" />
      <legend pos="top" />
    </chart>
  </column>

  <column class="panel" flex="1">
    <p class="panel-title">World generation from solar and wind, TWh</p>
    <chart kind="line" flex="1" categories="{{ growth.years }}"
           alt="World solar generation rose to {{ growth.solarNow }} TWh in {{ YEAR }} and passed wind, at {{ growth.windNow }} TWh, in {{ growth.passed }}.">
      <series name="Solar" color="primary" values="{{ growth.solar }}" />
      <series name="Wind" color="teal" values="{{ growth.wind }}" />
      <callout series="0" point="{{ growth.passedAt }}" dx="-330pt" dy="50pt">Solar passes wind: {{ growth.solarNow }} against {{ growth.windNow }} TWh</callout>
      <axis pos="bottom" label-interval="3" />
      <legend pos="top" />
    </chart>
  </column>
</row>
```

What each part does:

- **`kind`** selects the chart type: `column`, `bar`, `stacked_column`, `stacked_bar`, the `_100` stacked forms, `line`, `area`, `stacked_area`, `pie`, `doughnut`, `scatter`, `bubble`, `radar` or `combo`. Hyphens work in place of underscores.
- **Data is text.** `categories` and `values` are comma-separated strings, so a script can build them. Here `{{ shares.categories }}` becomes `Germany, UK, EU, Brazil, China, US, India, Japan`, ranked by the 2025 share. This is what makes charts easy to drive from data ([chapter 5](05-data-driven-decks.md)).
- **`<series>`** carries `name`, `color` and `values`. A colour is a theme token (`primary`, `teal`, `neutral`) or a hex value, so the chart follows the deck theme. Give each entity one colour and keep it: solar is `primary` and wind is `teal` wherever a chart colours them by source.
- **`<legend>`** takes `pos` (`bottom`, `top`, `left`, `right`) or `visible="false"`.
- **`<axis>`** titles an axis and controls bounds and appearance: `pos` (`left`, `bottom`, `top`, `right`), `min`, `max`, `scale="log"`, `major-interval`, `minor-interval`, `tick-direction` (`none`, `inside`, `outside`, `cross`), `minor-tick-direction`, `major-gridlines`, `minor-gridlines`, and `autoscale` (`locked` default vs `auto`). `format` sets the number format of a value axis's tick labels, such as `#,##0`, `0%` or `0E+0`, without changing the values. PowerPoint stores the Excel format and the preview follows it.
- **Styling gridlines with CSS:** Rules targeting `chart axis[pos="left"]` accept `gridline-color`, `gridline-width`, and `gridline-dash` (`solid`, `dashed`, `dotted`) plus `minor-gridline-*` equivalents, updating both the browser preview and the editable PowerPoint chart.
- **Axis scale.** presentlib uses the same value-axis scale and tick intervals in the preview and the exported chart by default (`autoscale="locked"`), so PowerPoint retains those bounds when you edit the chart data. Set `autoscale="auto"` on `<axis>` to leave unauthored bounds and intervals automatic in PowerPoint so charts rescale after **Edit Data**. In `auto` mode PowerPoint may choose a different scale from the browser preview.
- **`title`** on `<chart>` adds a title above the plot in PowerPoint and the previews. The example slides put the title in a paragraph above the chart instead, so it matches the other text on the slide.
- **`<series marker="...">`** supports `none`, `circle`, `square`, `diamond`, `triangle`, and `auto` for line, combo and scatter series, in PowerPoint and the previews, and `<plot-area x y w h>` lets you tune plot margins explicitly. A scatter series draws markers only. Add `connect-points` to join its points with a line as well, in the order they are listed, as in `<series connect-points marker="circle" x="…" values="…" />`. `marker="none"` draws the line alone.
- **`<ref-line>`** draws a horizontal (`axis="left"`) or vertical (`axis="bottom"`) reference at a value, with an optional `label`. Here it marks the world share in 2025. `color` sets the line and label colour, `dashed="false"` draws a solid line, and `label-size="10pt"` sizes the label apart from the axis labels. On horizontal bar and stacked bar charts, use the bottom value axis for a vertical line. The line appears in the PowerPoint chart without adding a series.
- **`<callout>`** adds an editable label with a leader line at one point. `series` and `point` are zero-based, and `dx` and `dy` are offsets from the point. Here `point` is the index of 2025, the year solar passed wind, and the label sits 330pt to the left of the point and 50pt below it.
- Use `label-interval="2"` on a category axis to show every second label. On a crowded line chart, an explicit interval keeps the preview and PowerPoint on the same set of labels. Use `<data-labels position="below" />` to place line or scatter values below their points. The other positions are `above`, `left` and `right`. Line series default to `right` and scatter series to `above`. `label-position` on one line, scatter, bubble or radar `<series>` overrides the chart's position for that series, as on the log axis chart below.
- **Missing values** keep their category positions. For example, `values="1,,2,,3"` leaves the second and fourth workbook cells blank, and a line chart breaks at those points in the preview.
- **Data labels** come from `show-values="true"` on the chart or on one series, as on the 2025 series here, or from a `<datalabels visible="true" color="white" />` child. `show-percent`, `format`, `label-color` and per-series `label-points` refine them. `format` is a number format code such as `0.0`, set on the chart or on one series, and the preview labels follow it. The 2025 series uses `format="0"` to label whole percentages.
- **`<data-table />`** inside a chart adds PowerPoint's data table under the plot. The preview draws its text at its natural width and shrinks labels that exceed their cells.
- **Give the chart a size.** `flex="1"` in a `row` or `column` lets the chart fill the space left over. Without a size it has only its default size.
- **Builds.** `animation-build` on a chart reveals it part by part in PowerPoint, by `series`, `category`, `series-element` or `category-element`. `animation: pptx-entrance-wipe 400ms; animation-build: series` wipes in one series after another. See the [animation reference](../animations.md#effect-options-and-builds).
- **`alt`** is the description that screen readers read. Here it is built from the same figures as the chart, so it stays true when the data changes. See [chapter 9](09-quality-and-pitfalls.md) for the accessibility lint.

![Preview of the column and line chart slide](../images/guide/04-data-visualization/column-and-line-charts.png)
*Slide preview rendered by presentlib: the wind and solar share of generation in eight markets in 2015 and 2025, against a reference line at the world's 17.4%, and world solar and wind generation from 2010 to 2025, with a callout where solar passes wind.*

A log axis compares growth rates. The sixth slide draws the same solar series twice: on a linear axis, where only China's growth is visible, and on a log axis, where equal slopes mean equal percentage growth:

```html
<chart kind="line" flex="1" categories="{{ solar.years }}"
       alt="The same solar generation on a log axis. China's and India's lines rise with the same slope.">
  <series p-for="s in solar.series" name="{{ s.name }}" color="{{ s.color }}" values="{{ s.values }}" label-points="{{ solar.lastPoint }}"
          label-position="{{ s.position }}" format="#,##0" />
  <axis pos="left" scale="log" min="1" max="10000" format="#,##0" />
  <!-- The plot stops short of the right edge, so the end labels sit beside their points,
       and starts below the legend: the fractions are of the whole chart -->
  <plot-area x="0.09" y="0.09" w="0.83" h="0.84" />
  <legend pos="top" />
</chart>
```

`p-for` on `<series>` writes one series per market. `label-points` labels the last point of each line. The US and EU lines end close together, so their labels would overlap at the default `right` position. The script gives the US `label-position="above"` and the other three `right`. With `min="1"` and `max="10000"`, the gridlines fall on the powers of ten, and `format="#,##0"` writes them as 1, 10, 100, 1,000 and 10,000; the linear chart's axis uses the same format. Without `<plot-area>` the plot runs to the chart's right edge, and PowerPoint and the preview both pull a label that doesn't fit back over its point.

![Preview of the log axis slide](../images/guide/04-data-visualization/log-axis.png)
*Slide preview rendered by presentlib: solar generation in China, the US, the EU and India from 2015 to 2025 on a linear axis and on a log axis, where China and India rise with the same slope.*

### Chart typography

Default chart text sizes scale with slide width. A 1920 pt slide uses 17 pt value-axis labels and 20 pt column-chart category labels. Set `font-size` on `<chart>` to give the whole chart an explicit size. Set it on an `<axis>`, `<legend>`, or `<data-labels>` to override that part. The sizes are used in the editable PowerPoint chart and the SVG and PNG previews.

```html
<chart kind="column" title="Orders by quarter" categories="Q1, Q2, Q3" style="font-size: 20pt">
  <series name="Online" values="12, 19, 24" />
  <series name="In store" values="8, 10, 12" />
  <axis pos="left" style="font-size: 18pt" />
  <legend pos="bottom" style="font-size: 16pt" />
  <data-labels style="font-size: 18pt" />
</chart>
```

`lint --typography` flags chart text below 8 pt per 960 pt of slide width.

## Combo charts, trendlines and error bars

Two series with different units are easiest to read as small multiples: separate charts, each with its own axis and title. The second slide shows UK generation and its carbon intensity this way. All three charts on the slide set `label-interval="3"`, so the 16 years from 2010 to 2025 start and end on a label:

```html
<column flex="1" gap="10pt">
  <column class="panel" flex="1">
    <p class="panel-title">Generation, TWh</p>
    <chart kind="column" flex="1" categories="{{ uk.years }}" gap-width="40"
           alt="UK electricity generation by year, {{ uk.first }} to {{ YEAR }}, down {{ uk.genDrop }}%.">
      <series name="Generation (TWh)" color="primary" values="{{ uk.generation }}" />
      <axis pos="bottom" label-interval="3" />
      <legend visible="false" />
    </chart>
  </column>
  <column class="panel" flex="1">
    <p class="panel-title">Carbon intensity, g CO₂e per kWh</p>
    <chart kind="line" flex="1" categories="{{ uk.years }}"
           alt="UK carbon intensity of electricity fell from {{ uk.intThen }} to {{ uk.intNow }} grams per kilowatt-hour.">
      <series name="Carbon intensity (g/kWh)" color="teal" values="{{ uk.intensity }}" />
      <axis pos="left" min="0" />
      <axis pos="bottom" label-interval="3" />
      <legend visible="false" />
    </chart>
  </column>
</column>
```

If the question is how fast each series changed, index them to a common base and plot them on one axis. The right-hand chart on the same slide indexes generation, carbon intensity and emissions to 2010 = 100, so the reader sees at once that emissions fell fastest:

```html
<chart kind="line" flex="1" categories="{{ uk.years }}"
       alt="Indexed to {{ uk.first }} = 100, UK generation fell to {{ 100 - uk.genDrop }}, carbon intensity to {{ 100 - uk.intDrop }} and emissions to {{ 100 - uk.emDrop }}.">
  <series name="Generation" color="primary" values="{{ uk.genIndex }}" label-points="{{ uk.lastPoint }}" />
  <series name="Carbon intensity" color="teal" values="{{ uk.intIndex }}" label-points="{{ uk.lastPoint }}" />
  <series name="Emissions" color="purple" values="{{ uk.emIndex }}" label-points="{{ uk.lastPoint }}" />
  <axis pos="left" min="0" max="120" major-interval="20" />
  <axis pos="bottom" label-interval="3" />
  <legend pos="top" />
</chart>
```

![Preview of the small multiples slide](../images/guide/04-data-visualization/small-multiples.png)
*Slide preview rendered by presentlib: UK generation and carbon intensity as two small charts with their own axes, beside one chart that indexes generation, intensity and emissions to 2010 = 100.*

A secondary axis invites the reader to compare two lines that share no scale. Where they cross, and how steep each looks, depends only on the ranges chosen for the two axes. When a dual-axis chart is unavoidable, set `axis="right"` on the second `<series>` and add an `<axis pos="right">` with its own title. Title both axes with their units, and name the unit in each series name. None of the example decks uses a second axis.

A `combo` chart gives each series its own `kind`. On the third slide, Germany's generation and demand share a unit, so one axis serves both. The gap between the demand line and the generation columns is net imports, which turned positive in 2023:

```html
<chart flex="1" kind="combo" categories="{{ de.years }}"
       alt="Germany's electricity generation and demand in TWh from {{ de.years.split(', ')[0] }} to {{ YEAR }}. Demand has been above generation since {{ de.since }}.">
  <series name="Generation (TWh)" kind="column" color="primary" values="{{ de.generation }}">
    <trendline type="linear" color="navy" display-r2 />
  </series>
  <series name="Demand (TWh)" kind="line" color="purple" values="{{ de.demand }}" />
  <axis pos="left" title="TWh" min="0" max="700" major-interval="100" />
  <legend pos="top" />
</chart>
```

- A series in a `combo` chart sets `kind` to `column`, `line` or `area`.
- **`<trendline>`** goes inside the series it fits. `type` is `linear`, `exponential`, `logarithmic`, `polynomial` (with `order` from 2 to 6), `power` or `moving-average` (with `period`). `display-eq` and `display-r2` print the equation and the R squared value on the chart, and `dashed` defaults to `true`.
- **`<error-bars>`** goes inside a series, as a fixed amount, a percentage, or custom values. The eighth slide draws the published 90% margins of error of the American Community Survey on a horizontal bar chart:

```html
<chart kind="bar" flex="1" categories="{{ income.states }}" gap-width="50"
       alt="Median household income in the ten least-populous states with 90% margins of error. {{ income.tie }} overlap.">
  <series name="Median household income ($ thousands)" color="primary" values="{{ income.stateValues }}">
    <error-bars type="custom" plus="{{ income.stateMoe }}" minus="{{ income.stateMoe }}" />
  </series>
  <axis pos="bottom" min="0" max="120" major-interval="20" />
  <legend visible="false" />
</chart>
```

Two survey estimates differ significantly at the 90% level when the gap between them is larger than the square root of the sum of their squared margins of error. The deck script applies that test to every pair of states, and the heading reports the result: no gap between Maine, North Dakota, Wyoming and South Dakota is significant, so those four cannot be ranked. Overlapping error bars alone do not settle the question, because two estimates can differ significantly while their bars overlap.

The SVG preview draws error bars along the value axis, including horizontal bars and each series' own axis in combo charts. Stacks place preview error bars at the end of each segment. In a 100% stack the preview divides the error amount by the total for that sign and category. Area charts get preview error bars too. The editable PowerPoint chart stores the authored values, and on a horizontal `bar` chart its error bars stay horizontal.

`color` on `<error-bars>` sets the stroke. Without it, error bars on clustered columns take a darker shade of the series colour, and value labels move to the base of the column, away from the caps. On a scatter series, add one `<error-bars>` with `axis="x"` and another with `axis="y"` for horizontal and vertical uncertainty. `direction="plus"` or `direction="minus"` draws one side only; `both` is the default:

```html
<series name="Samples" x="1.2, 2.4, 3.1" values="4.0, 5.5, 7.2">
  <error-bars axis="x" type="fixed" value="0.2" />
  <error-bars axis="y" type="custom" plus="0.4, 0.3, 0.6" direction="plus" color="muted" />
</series>
```

Custom error bars need one plus value and one minus value per point. `type="fixed" value="2"` and `type="percentage" value="10"` take a single amount. In PowerPoint, **Edit Data** opens each chart with its workbook, and custom error amounts are part of it. They sit in their own columns after the series values, here `Median household income ($ thousands) Error +` and `Median household income ($ thousands) Error -`, so they can be edited with the rest of the data.

In the compiled chart parts of `charts-tables.html`, the combo slide's trendline is `linear` with `dispRSqr` set to `1` and `dispEq` set to `0`. The second-order polynomial on the ninth slide, `<trendline type="polynomial" order="2" color="navy" display-r2 />`, compiles to `trendlineType` `poly` with `order` `2` and `dispRSqr` `1`. The custom error bars have `errBarType` `both`.

![Preview of the combo chart slide](../images/guide/04-data-visualization/combo-and-trendlines.png)
*Slide preview rendered by presentlib: Germany's electricity generation as columns with a dashed linear trendline labelled R² = 0.6392, and demand as a line, on one axis in TWh from 2010 to 2025.*

![Preview of the error bars slide](../images/guide/04-data-visualization/error-bars.png)
*Slide preview rendered by presentlib: median household income in the ten least-populous US states as horizontal bars, and in the five New York City boroughs as columns, each with its published 90% margin of error.*

## Parts of a whole

The fourth slide shows the world's generation mix as a doughnut with the total in the hole:

```html
<stack width="210pt">
  <chart kind="doughnut" hole="62" alt="World electricity generation in {{ YEAR }}: fossil fuels {{ mix.worldFossil }}%, then hydro, solar, nuclear, wind and bioenergy.">
    <series labels="{{ mix.labels }}" colors="{{ mix.colors }}" values="{{ mix.world }}" />
    <legend visible="false" />
  </chart>
  <column align="center" justify="center">
    <p class="hole-value">{{ mix.total }}</p>
    <p class="hole-label">TWh</p>
  </column>
</stack>
<column class="key" flex="1">
  <row class="key-row" p-for="k in mix.key">
    <legend-item color="{{ k.color }}">{{ k.name }}</legend-item>
    <spacer />
    <p class="key-value">{{ k.share }}%</p>
  </row>
</column>
```

This shows how features compose. A `<stack>` layers a text block over the doughnut, which puts the total in the hole. The chart stays a native chart and the number stays editable text. The chart's own legend is off, and a column of `legend-item` rows beside it gives each source its share, so the key reads as a small table.

- On a single-series bar or column chart, set `colors` to assign a colour to each point in category order. With several series, `colors` assigns a colour to each series.
- For `pie` and `doughnut`, `labels` and `colors` on the series name each slice. `hole` sets the doughnut hole size from 10 to 90, and `first-angle` rotates the start.
- `show-percent="true"` labels slices with percentages instead of values.
- Stacked kinds such as `stacked-bar` take `gap-width` to set bar spacing.

The 100% stacked bar beside the doughnut compares the mix in ten markets. `p-for` writes one series per source, and `show-values="{{ i === 0 }}"` labels only the first series, fossil fuels, so each bar carries one number:

```html
<chart kind="stacked-bar-100" flex="1" gap-width="45" categories="{{ mix.categories }}"
       alt="Generation mix in {{ YEAR }} for ten markets, from {{ mix.cleanest }} at {{ mix.cleanestFossil }}% fossil to {{ mix.dirtiest }} at {{ mix.dirtiestFossil }}% fossil.">
  <series p-for="(s, i) in mix.series" name="{{ s.name }}" color="{{ s.color }}" values="{{ s.values }}"
          show-values="{{ i === 0 }}" format="0" label-color="text" />
  <legend pos="bottom" />
</chart>
```

Each source keeps its colour on every slide. Fossil fuels are grey in the doughnut, in the bars and in the UK stacked area, so colour picks out the low-carbon sources.

![Preview of the parts of a whole slide](../images/guide/04-data-visualization/parts-of-a-whole.png)
*Slide preview rendered by presentlib: world generation by source in 2025 as a doughnut with 31,985 TWh in the hole and a key of shares, beside 100% stacked bars of the mix in ten markets, labelled with the fossil share.*

For parts of a whole over time, a `stacked-area` chart shows how each part changes. The fifth slide stacks UK generation by source from 2005 to 2025:

```html
<chart kind="stacked-area" flex="1" categories="{{ ukMix.years }}"
       alt="UK generation by source, {{ ukMix.first }} to {{ YEAR }}. Coal shrinks to almost nothing while wind, solar and bioenergy grow.">
  <series p-for="s in ukMix.series" name="{{ s.name }}" color="{{ s.color }}" values="{{ s.values }}" />
  <legend pos="bottom" />
</chart>
```

## The embedded workbook

Every chart in a built deck carries an embedded `.xlsx` workbook. In PowerPoint, "Edit Data" opens it, and the chart follows the cells. There is nothing to enable. The built `charts-tables.html` package has 17 charts and 17 workbooks under `ppt/embeddings/`: 16 standard charts and one ChartEx chart, the waterfall. The first workbook holds the first chart's data as a table:

| Category | 2015 | 2025 |
|---|---|---|
| Germany | 18.6 | 44.7 |
| UK | 14.1 | 36 |
| EU | 12.7 | 30.2 |
| Brazil | 3.7 | 26.7 |
| China | 3.9 | 21.9 |
| US | 5.6 | 18.9 |
| India | 3 | 14.8 |
| Japan | 3.9 | 12 |

Custom error amounts are columns in the same workbook, as described under [error bars](#combo-charts-trendlines-and-error-bars).

Editing the workbook in PowerPoint changes the chart but not the HTML source. Keep the HTML as the source of truth and rebuild when numbers change. A callout, a data bar or a sparkline is a separate slide object, so reposition it after editing data in PowerPoint (see [In-cell visuals](#in-cell-visuals)).

## Tables

The tenth slide of `charts-tables.html` uses standard table markup:

```html
<table flex="3" height="380pt" borders="horizontal" header-fill="surface">
  <caption>Electricity generation by country, {{ YEAR }}</caption>
  <colgroup><col width="20%" /><col width="14%" /><col width="15%" /><col width="15%" /><col width="14%" /><col width="22%" /></colgroup>
  <thead>
    <tr><th scope="col">Country</th><th scope="col" align="right">TWh</th><th scope="col" align="right">World share</th><th scope="col" align="right">Since {{ BASE }}</th><th scope="col" align="right">Fossil</th><th scope="col" align="right">Wind and solar</th></tr>
  </thead>
  <tbody>
    <tr p-for="r in producers.rows"><th scope="row">{{ r.name }}</th><td align="right">{{ r.twh }}</td><td align="right">{{ r.share }}%</td><td align="right">{{ r.growth }}%</td><td align="right">{{ r.fossil }}%</td><td align="right">{{ r.ws }}%</td></tr>
  </tbody>
  <tfoot>
    <tr><th scope="row">{{ producers.top.name }}</th><td align="right">{{ producers.top.twh }}</td><td align="right">{{ producers.top.share }}%</td><td align="right">{{ producers.top.growth }}%</td><td align="right">{{ producers.top.fossil }}%</td><td align="right">{{ producers.top.ws }}%</td></tr>
    <tr><th scope="row">{{ producers.world.name }}</th><td align="right">{{ producers.world.twh }}</td><td align="right">100.0%</td><td align="right">{{ producers.world.growth }}%</td><td align="right">{{ producers.world.fossil }}%</td><td align="right">{{ producers.world.ws }}%</td></tr>
  </tfoot>
</table>
```

| Attribute | Effect |
|---|---|
| `borders` | `all` or `none`. Any other value, including `horizontal`, gives horizontal rules. This is also the default. |
| `header-fill` | Fill for the header row, as a colour or theme token |
| `zebra` | Shades alternate rows |
| `col-widths` | Relative weights such as `"2, 1, 1"`, or `auto` |

- SVG and PNG previews wrap text within each cell using the table's column weights, including `col-widths`.
- Standard table markup works as in HTML. `<caption>` adds an editable caption above the table, or below it with CSS `caption-side: bottom`. `<colgroup>` with `<col width="...">` sets proportional column widths when `col-widths` is omitted. Rows in `<tfoot>` become PowerPoint's total row (`lastRow`). Here `<tfoot>` holds the rows for the ten largest producers and the world. A header cell takes `scope="col"` or `scope="row"`.
- A `<th scope="row">` in the body is a row header: its text is bold, and it does not take the table's `header-fill`, which belongs to the column headers. The country names here are bold on a white ground. Give a row header `bg` to shade it. A body `<th>` without `scope="row"` still takes `header-fill`.
- Right-align numbers so digits line up.

Cells take `colspan`, `rowspan`, `bg`, `color`, `border-color` and `align`. The second table on the slide groups sources with `rowspan`, has a `header-fill="primary"` header with white text, and uses `borders="all"`:

```html
<table flex="2" height="380pt" borders="all" header-fill="primary" col-widths="3, 4, 3, 3">
  <caption>UK generation by source, TWh</caption>
  <thead><tr><th color="white" colspan="2">Source</th><th color="white" align="right">{{ ukGroups.from }}</th><th color="white" align="right">{{ ukGroups.to }}</th></tr></thead>
  <tbody>
    <tr p-for="(l, i) in ukGroups.fossil"><td p-if="i === 0" rowspan="{{ ukGroups.fossil.length }}" valign="top">Fossil</td><td>{{ l.label }}</td><td align="right">{{ l.then }}</td><td align="right">{{ l.now }}</td></tr>
    <tr p-for="(l, i) in ukGroups.clean"><td p-if="i === 0" rowspan="{{ ukGroups.clean.length }}" valign="top">Low-carbon</td><td>{{ l.label }}</td><td align="right">{{ l.then }}</td><td align="right">{{ l.now }}</td></tr>
  </tbody>
  <tfoot><tr><td colspan="2"><b>Total</b></td><td align="right"><b>{{ ukGroups.total.then }}</b></td><td align="right"><b>{{ ukGroups.total.now }}</b></td></tr></tfoot>
</table>
```

`p-for` writes one row per source, and `p-if="i === 0"` writes the group cell only in the first row of each group, where `rowspan` stretches it over the group.

- A table's height comes from its rows unless you set `height`, which spreads the rows over that height, caption included. Both tables here set `height="380pt"`, so they end level. They sit in a `row` with `align="start"`, so they are not stretched to fill the slide.
- A cell holds inline markup in a single paragraph by default. For richer cells, the reference lists `col-widths="auto"`, `padding`, `valign`, per-side border colours and several `<p>` elements per cell.
- Use a template expression in `bg` for a conditional fill computed at build time. The operations review sets `bg="{{ r.status.fill }}"` and `color="{{ r.status.ink }}"` from a status that its script derives, so the fill and its label always agree.

![Preview of the tables slide](../images/guide/04-data-visualization/tables.png)
*Slide preview rendered by presentlib: a captioned table of the ten largest electricity producers in 2025 with row headers and total rows for the ten and the world, beside a table of UK generation by source with grouped rows, all borders and a filled header.*

## Before and after: a table against a chart

The same six numbers are shown twice on the eleventh slide of `charts-tables.html`:

```html
<table flex="2" height="330pt" borders="horizontal" header-fill="surface" col-widths="3, 2">
  <thead><tr><th scope="col">Country</th><th scope="col" align="right">Generation, TWh</th></tr></thead>
  <tbody>
    <tr p-for="r in producers.six"><td>{{ r.name }}</td><td align="right">{{ r.twh }}</td></tr>
  </tbody>
</table>

<chart kind="bar" flex="3" height="330pt" categories="{{ sixUp.categories }}" show-values="true" format="#,##0" gap-width="45"
       alt="Electricity generation in {{ YEAR }} for the six largest producers, from {{ producers.first }} at the top to {{ producers.six[5].name }} at the bottom.">
  <series name="Generation (TWh)" color="primary" values="{{ sixUp.values }}" />
  <axis pos="bottom" visible="false" />
  <legend visible="false" />
</chart>
```

| | Table | Bar chart |
|---|---|---|
| Reader finds an exact value | Immediately | From the data label |
| Reader sees that China generated more than twice as much as the US | Has to divide two numbers | Sees it from the bar lengths |
| Reader sees the ranking | Reads the rows from the top | Reads the bars from the top |
| Lines of source | One row per country | One category and one value per country |

Both forms are native and editable, so the choice is about the reader and not about the tool. When both matter, put the chart next to the table, or use a table with in-cell visuals.

A `bar` chart draws its first category at the bottom, in the SVG and PNG preview as in PowerPoint. The table lists the countries from the largest down, so the script reverses the list for the chart (`sixUp`). China comes last in `categories` and draws at the top. Every bar carries its value, so `<axis pos="bottom" visible="false" />` hides the value axis.

![Preview of the table versus chart slide](../images/guide/04-data-visualization/table-versus-chart.png)
*Slide preview rendered by presentlib: electricity generation in 2025 for the six largest producers, as a table and as a labelled bar chart ranked from China at the top.*

## In-cell visuals

The twelfth slide puts a data bar and a sparkline in each row of a native table:

```html
<tr p-for="r in trend.rows">
  <td>{{ r.name }}</td><td align="right">{{ r.now }}%</td>
  <td><data-bar value="{{ r.now }}" max="50" color="primary" track="border" /></td>
  <td><sparkline values="{{ r.points }}" color="primary" /></td>
  <td align="right">{{ r.rise }}</td>
</tr>
```

- **`<data-bar>`** draws a bar for `value` on a scale from `min` to `max`, which default to 0 and 1, so set `max` for a percentage. The example sets `max="50"` to match its column heading, "Share of generation, 0 to 50%", and the operations review sets `min="0" max="100"`. `color` is the fill and `track` is the background. `track="border"` uses the theme's border colour.
- **`<sparkline>`** draws a small line from comma-separated `values`. `stroke-width` sets the line width in points and defaults to 1.5. Each sparkline scales to its own lowest and highest value, so it shows one row's trend and not a comparison between rows. The source line on the slide says so.
- The table stays native. The bars and sparklines are editable slide objects placed over the cells at build time. If you resize a cell in PowerPoint, move the visual by hand, or rebuild from source.
- Keep the number visible. The example shows `44.7%` next to Germany's bar, so the visual supports the value and does not replace it.

![Preview of the in-cell visuals slide](../images/guide/04-data-visualization/in-cell-visuals.png)
*Slide preview rendered by presentlib: a native table of the wind and solar share in twelve markets, with a data bar from 0 to 50% and a sparkline from 2015 to 2025 in each row.*

## SmartArt

SmartArt compiles to native, editable PowerPoint SmartArt. It stays editable after export: nodes added in PowerPoint stay visible alongside the authored ones. There are three ways to author the same diagram. The first slide of `smartart.html` writes the same four items in each form:

```html
<p class="label">1. A smartart element with item children</p>
<smartart type="chevron" quick-style="subtle" gap="10pt" height="100pt" alt="Four steps of an A&amp;E attendance: arrival, assessment, treatment, then admission, discharge or transfer.">
  <item title="Arrival">The clock starts</item>
  <item title="Assessment">Triage and tests</item>
  <item title="Treatment">In the department</item>
  <item title="Leaving">Admission, discharge or transfer</item>
</smartart>

<p class="label">2. A smartart attribute on a list</p>
<ol smartart="chevron" quick-style="subtle" gap="10pt" height="100pt" alt="Four steps of an A&amp;E attendance: arrival, assessment, treatment, then admission, discharge or transfer.">
  <li><p>Arrival</p><p>The clock starts</p></li>
  <li><p>Assessment</p><p>Triage and tests</p></li>
  <li><p>Treatment</p><p>In the department</p></li>
  <li><p>Leaving</p><p>Admission, discharge or transfer</p></li>
</ol>

<p class="label">3. A CSS smartart rule on a row of boxes</p>
<row class="pathway" height="100pt" alt="Four steps of an A&amp;E attendance: arrival, assessment, treatment, then admission, discharge or transfer.">
  <box><p>Arrival</p><p>The clock starts</p></box>
  <box><p>Assessment</p><p>Triage and tests</p></box>
  <box><p>Treatment</p><p>In the department</p></box>
  <box><p>Leaving</p><p>Admission, discharge or transfer</p></box>
</row>
```

The third form takes its layout from the stylesheet:

```css
.pathway { smartart: chevron; smartart-style: subtle; gap: 10pt; }
```

All three compile to the same SmartArt. In the built deck, the three diagrams have identical layout, quick-style, colour and drawing parts, and their data parts differ only in the ID that links each one to its own drawing. In the list and CSS forms, the first paragraph of each item becomes its title and the rest becomes its body.

![Preview of the one diagram, three spellings slide](../images/guide/04-data-visualization/smartart-process.png)
*Slide preview rendered by presentlib: the same four-step chevron process, from arrival to leaving, written as a smartart element, as a list and as a CSS rule, and drawn identically three times.*

Pick the form that matches where your content lives:

| Form | Use when |
|---|---|
| `<smartart>` element | The diagram is authored on purpose. Only this form takes `type`, item `title`, `role`, `img` and nested items directly. |
| `smartart` attribute on a list | A plain bullet list should become a diagram, so the source stays readable as a list |
| CSS `smartart:` on a container | A loop already produces boxes ([chapter 5](05-data-driven-decks.md)) and you want to switch the look in the stylesheet |

### Families and layouts

Layout names are case-insensitive and `_` counts as `-`. The full table with aliases and default heights is in the [HTML reference](../html-reference.md#layouts). Every layout in this table appears in `smartart.html`.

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

![Preview of the pyramid and relationship layouts slide](../images/guide/04-data-visualization/smartart-pyramid-and-relationship.png)
*Slide preview rendered by presentlib: pyramid, inverted pyramid and Venn layouts above converging, target and equation layouts, each labelled with what it shows.*

The second slide of `smartart.html` shows a hierarchy and a titled matrix:

```html
<smartart type="org-chart" quick-style="elevated" flex="1" alt="The chapter 4 examples folder: fetch_data.py supports three decks; charts-tables.html reads Ember, Census and NOAA data, and operations-review.html reads Public Health Scotland data.">
  <item title="Chapter 4 examples">
    <item title="fetch_data.py" role="assistant" />
    <item title="Charts and tables">
      <item title="Ember" />
      <item title="Census" />
      <item title="NOAA" />
    </item>
    <item title="Operations review">
      <item title="PHS" />
    </item>
    <item title="SmartArt">
      <item title="PHS" />
    </item>
  </item>
</smartart>
```

```html
<smartart type="titled-matrix" x-axis-labels="Same unit | Different units" y-axis-labels="Levels | Growth" flex="1"
          alt="A two-by-two matrix. Same unit, compare levels: one axis. Different units, compare levels: small multiples. Same unit, compare growth: a log axis. Different units, compare growth: index both to a base year.">
  <item title="One axis">Plot both series</item>
  <item title="Small multiples">One chart per unit</item>
  <item title="Log axis">Equal slopes, equal growth</item>
  <item title="Index to a base year">Base year = 100</item>
</smartart>
```

- **Nesting makes hierarchy.** In the `org-chart`, nested `<item>` elements are reports, and `role="assistant"` makes a side branch (`fetch_data.py` in the example).
- **`titled-matrix`** labels its columns with `x-axis-labels` and its rows with `y-axis-labels`, two labels each, separated by `|`. The example heads the columns "Same unit" and "Different units" and the rows "Levels" and "Growth". The labels are written into the SmartArt's data with the four items. `x-axis` and `y-axis` instead give one label to a whole axis.
- **Item text.** `title` is the heading. The rest of the item's content is body text and supports inline markup such as `<b>`.
- **Size it.** Give the diagram a `height`, or `flex="1"` inside a column. With `height="auto"` the layout's default height is used.
- **Builds.** `animation-build` on SmartArt reveals it `one-by-one`, by `level`, by `branch` or `level-one-by-one`, as in `animation: pptx-entrance-fade 300ms; animation-build: one-by-one`. Animate the diagram itself, not its items.

![Preview of the hierarchy and matrix slide](../images/guide/04-data-visualization/smartart-hierarchy-and-matrix.png)
*Slide preview rendered by presentlib: an org chart of this chapter's examples with the data script as an assistant, beside a titled matrix of four ways to show two measures, its columns headed "Same unit" and "Different units" and its rows "Levels" and "Growth".*

### Quick styles and colour schemes

`quick-style` sets the look and `color-scheme` sets the palette:

| Setting | Values |
|---|---|
| `quick-style` | `flat`, `subtle`, `elevated`, `outline`, `gradient` |
| `color-scheme` | `colorful`, `monochrome`, `accent-gradient`, `dark-outline` |
| `colors` | Comma-separated theme tokens or hex colours, used to colour items in turn |

The fourth slide of `smartart.html` draws the same four-step process in each quick style. The `outline` row uses `color-scheme="dark-outline"`, the `gradient` row uses `color-scheme="accent-gradient"`, and the others use the default, `colorful`. The funnel on the third slide uses `monochrome` and marks its last item with a class:

```css
.highlight { background: navy; color: white; }
```

A per-item class such as `.highlight` overrides one item's `background`, `color`, `border-color`, `border-width` and `border-radius`. The default `colorful` scheme takes the theme accents in turn, and with six nodes it reaches the theme's orange and red. The six-node radial diagram on the sixth slide sets `colors="primary, teal, purple, navy, primary_light"`, which leaves orange and red for status.

![Preview of the quick styles slide](../images/guide/04-data-visualization/smartart-quick-styles.png)
*Slide preview rendered by presentlib: the same four-step arrow process drawn in the flat, subtle, elevated, outline and gradient quick styles.*

### Picture layouts

```html
<smartart type="captioned-pictures" color-scheme="monochrome" quick-style="subtle" flex="3" alt="Three captioned previews: a native chart slide, a native table slide and a table with in-cell visuals.">
  <item title="Charts" img="assets/chart-slide.png">Column and line, with a reference line</item>
  <item title="Tables" img="assets/table-slide.png">A board table with derived status</item>
  <item title="In-cell visuals" img="assets/in-cell-slide.png">Data bars and sparklines</item>
</smartart>
```

Picture layouts draw each item's `img`. The path resolves relative to the deck file, so `smartart.html` uses its own `assets/` folder, which holds previews of three of this chapter's slides. An item without an image is drawn as an empty tile.

![Preview of the picture layouts slide](../images/guide/04-data-visualization/smartart-picture-layouts.png)
*Slide preview rendered by presentlib: captioned pictures, picture strips and picture accent layouts, each showing previews of this chapter's chart, table and in-cell visual slides.*

## ChartEx kinds

Six kinds compile to PowerPoint's ChartEx parts instead of ordinary chart parts: waterfall, funnel, treemap, histogram, box-and-whisker and sunburst. The first three use `<item>` children instead of series. The seventh slide of `charts-tables.html` bridges UK generation from 2010 to 2025 by source:

```html
<chart kind="waterfall" flex="1"
       alt="UK generation falls from {{ bridge.start }} TWh in {{ bridge.from }} to {{ bridge.end }} TWh in {{ bridge.to }}. Coal, gas and nuclear fall; wind, bioenergy and solar rise.">
  <item label="{{ bridge.from }}" value="{{ bridge.start }}" total />
  <item p-for="i in bridge.items" label="{{ i.label }}" value="{{ i.value }}" />
  <item label="{{ bridge.to }}" value="{{ bridge.end }}" total />
</chart>
```

The operations review adds a funnel and a treemap:

```html
<chart kind="funnel" flex="1" format="#,##0"
       alt="Of emergency department attendances in {{ latest.month }}, {{ funnel.over4 }} waited over four hours, {{ funnel.over8 }} over eight and {{ funnel.over12 }} over twelve.">
  <item p-for="s in funnel.stages" label="{{ s.label }}" value="{{ s.value }}" />
</chart>
```

```html
<chart kind="treemap" flex="1" show-values format="#,##0"
       alt="A&amp;E attendances over 12 months by department type and board: emergency departments take {{ where.edShare }}%, led by {{ where.top }}.">
  <item p-for="i in where.items" path="{{ i.path }}" value="{{ i.value }}" />
</chart>
```

- A waterfall marks totals and subtotals with `total`. Other items are signed movements. Both deck scripts check that the opening total plus the movements equals the closing total before the chart is built.
- Funnel and treemap values are nonnegative. A treemap uses `path="Group/Item"` to express the hierarchy and needs at least one positive value. Its workbook has one column per level, the group before the item, then the value, so Edit Data lists the hierarchy from left to right.
- **Labels and formats.** Waterfalls and funnels label their values by default. `format` sets the number format of those labels, in PowerPoint and the previews: the operations review sets `format="#,##0"`, so 45861 reads 45,861. PowerPoint leaves out a funnel value that is wider than its bar, and so does the preview: the funnel's twelve-hour stage has no label. `show-values` on a treemap adds each value to its tile's label, as in "Lothian · 264,060" in the preview.
- **Viewer compatibility.** These kinds compile to ChartEx parts. The built operations review contains `chartEx3.xml`, `chartEx4.xml` and `chartEx5.xml`, and the built `charts-tables.html` contains `chartEx12.xml`, each with an embedded workbook. Recent PowerPoint versions show native charts with an embedded workbook, and earlier versions display a placeholder. Other viewers may not draw them. Check support in the viewer that will present the deck, and keep a standalone table or an ordinary bar chart as a fallback for reports that must open anywhere.
- The SVG and PNG previews use the deck accents and body font. Waterfalls show values, a value axis and running-total connectors. Funnels show stage names and values. Treemaps show group headers and labelled, coloured leaf tiles.

### Histogram

Give a histogram one raw value series and a positive `bin-width`. The workbook stores one observation per row. The native ChartEx part uses the `clusteredColumn` layout with its `binning` property, so PowerPoint can recalculate the bins when the workbook changes. The preview shows interval boundaries and counts.

```html
<chart kind="histogram" title="Travel time in minutes" bin-width="5"
       alt="Travel times grouped into five-minute intervals.">
  <series name="Minutes" values="-2, 0, 1, 5, 9, 10" />
</chart>
```

### Box and whisker

Add one `<item>` for each raw observation. Repeat its `label` for observations in the same named sample. PowerPoint calculates quartiles and outliers from the editable measurements; `quartile-method` accepts `inclusive` (the default) or `exclusive`.

```html
<chart kind="box-whisker" title="Response times by ward" quartile-method="inclusive"
       alt="Response-time distributions for Ward A and Ward B, including outliers.">
  <item label="Ward A" value="10" /><item label="Ward A" value="11" />
  <item label="Ward A" value="12" /><item label="Ward A" value="13" />
  <item label="Ward A" value="14" /><item label="Ward A" value="15" />
  <item label="Ward A" value="100" />
  <item label="Ward B" value="3" /><item label="Ward B" value="5" />
  <item label="Ward B" value="7" />
</chart>
```

### Sunburst

Nest `<item>` elements to name groups and assign a `value` only to leaves. The native ChartEx series aggregates parent values from the editable leaf values; the preview draws the same hierarchy as concentric rings. You can also write a flat series of leaves with slash-delimited paths such as `path="Food/Fruit/Apples"`. Use one form per chart.

```html
<chart kind="sunburst" title="Sales mix" show-values
       alt="Sales split by department, category and product.">
  <item label="Food">
    <item label="Fruit">
      <item label="Apples" value="12" />
      <item label="Pears" value="8" />
    </item>
    <item label="Vegetables"><item label="Carrots" value="6" /></item>
  </item>
  <item label="Drink"><item label="Tea"><item label="Black" value="9" /></item></item>
</chart>
```

All three kinds compile to native ChartEx parts with editable workbooks. As with waterfall, funnel and treemap, recent PowerPoint versions support them; older PowerPoint versions and some other viewers may show a placeholder.

The [dispatch review example](../../examples/guide/04-data-visualization/dispatch-review.html) uses the same illustrative queue observations in a histogram and a box-and-whisker plot, then shows shipment volume by destination in a sunburst. The fourth slide of the [chart gallery](../../examples/charts_gallery.html) draws the three kinds from published data: under-5 mortality in 196 countries in bins of 5, September Arctic sea ice by decade, and world electricity generation by source.

![Dispatch review slide with a queue-time histogram, a box-and-whisker plot by shift, and a shipment mix sunburst](../images/guide/04-data-visualization/dispatch-review.png)

![Preview of the UK generation waterfall slide](../images/guide/04-data-visualization/waterfall.png)
*Slide preview rendered by presentlib: a waterfall from 382.1 TWh of UK generation in 2010 to 293.7 TWh in 2025, with falls in coal, gas and nuclear and rises in wind, bioenergy and solar, beside the totals for fossil fuels, nuclear and renewables.*

![Preview of the bridge and funnel slide](../images/guide/04-data-visualization/waterfall-and-chartex.png)
*Slide preview rendered by presentlib: a waterfall of the rise in patients waiting over four hours in NHS Scotland from October 2025 to October 2026, by board, beside a funnel of emergency department attendances and waits over four, eight and twelve hours. Values carry a thousands separator. The twelve-hour stage is too narrow for its value, so it has no label.*

## Full example: an operations review

[`operations-review.html`](../../examples/guide/04-data-visualization/operations-review.html) reviews A&E waiting times in NHS Scotland from Public Health Scotland's monthly open data, in five slides. `operations-review.js` first reconciles the files: waits within and over four hours add up to attendances, and the boards add up to Scotland in each of the 13 months of board data. Then it derives every figure and every status. A status comes from the 95% standard and the same month a year earlier, and always carries its label:

```js
const STATUS = {
  met: { label: "Meets standard", fill: "green", ink: "white" },
  up: { label: "Improving", fill: "orange", ink: "text" },
  down: { label: "Worse", fill: "red", ink: "text" },
};
function status(now, then) {
  if (now >= STANDARD) return STATUS.met;
  return now > then ? STATUS.up : STATUS.down;
}
```

The table of boards uses the same object for the fill, the text colour and the label of its status cell:

```html
<td align="center" bg="{{ r.status.fill }}" color="{{ r.status.ink }}"><b>{{ r.status.label }}</b></td>
```

```bash
presentlib lint examples/guide/04-data-visualization/operations-review.html --strict --accessibility
presentlib build examples/guide/04-data-visualization/operations-review.html --strict -o operations.pptx \
  --svg operations-svg --png operations-png --pdf operations.pdf
```

| Question | What the deck uses | What to check |
|---|---|---|
| How did the latest month compare with the standard? | Four headline figures with status chips, and a 13-month line with a reference line at 95% | Derive each status from the value it labels, and keep the label on the chip |
| How long has the standard been missed? | A line of calendar-year shares with a callout at the last year at the standard, beside three key figures | Mark a partial year, as `2026*` is here, and explain it in the source line |
| Which boards met the standard? | A native table with a data bar from 0 to 100, a sparkline and a status cell for each board, and NHS Scotland in `<tfoot>` | Each sparkline has its own scale, so say so on the slide |
| Where did long waits grow? | A waterfall of the change in waits over four hours by board, with the eight smallest movements grouped | Reconcile the closing total with the opening total and the movements |
| How many patients waited longest? | A funnel of emergency department attendances and waits over four, eight and twelve hours | Each stage must be part of the one before |
| Where do patients attend? | A treemap of attendances by department type, then by board | Use a bar chart if precise comparisons are the main goal |

`presentlib build` only needs `-o`. The `--svg`, `--png` and `--pdf` options write optional previews.

The sparklines, data bars and the chart callout are separate slide objects. Review their positions if you resize a table cell or change chart values in PowerPoint.

![Preview of the headline slide of the operations review](../images/guide/04-data-visualization/operations-review-headline.png)
*Slide preview rendered by presentlib: four headline figures for NHS Scotland A&E in October 2026 with labelled status chips, a 13-month line of the share seen within four hours against the 95% standard, and the rules that set each status.*

![Preview of the table of boards in the operations review](../images/guide/04-data-visualization/operations-review-boards.png)
*Slide preview rendered by presentlib: a native table of the 14 NHS boards ranked by the share seen within four hours, with a data bar, a sparkline and a labelled status for each board, and NHS Scotland in the total row.*

![Preview of the treemap slide of the operations review](../images/guide/04-data-visualization/treemap.png)
*Slide preview rendered by presentlib: a treemap of 12 months of A&E attendances, grouped into emergency departments and minor injuries units, then by NHS board, with each board's attendances in its label.*

## Previewing and checking

Run `presentlib build deck.html --svg out` or `--png out` for a quick look at layout. These previews are an approximation of PowerPoint's chart engine, so use them to check placement and overlap, not final chart styling:

- Value-axis bounds and steps match PowerPoint by default, because the exported chart keeps the preview's scale (`autoscale="locked"`). With `autoscale="auto"`, PowerPoint chooses its own steps.
- The preview draws the callout leader and label, placed by the `dx` and `dy` offsets from the point.
- The preview draws trendlines on column, line, area, combo, scatter and bubble charts, with the R squared label that `display-r2` adds, as on the combo and CO₂ slides. It does not draw the equation that `display-eq` adds in PowerPoint.
- Scatter and bubble trendlines fit against the numeric x-values in both PowerPoint and the preview.
- A chart `title` appears above the plot, with space reserved for it in the chart frame.

Run these checks on every deck:

```bash
presentlib lint charts-tables.html --strict --accessibility --typography
presentlib build charts-tables.html --strict -o charts.pptx --svg charts-svg
```

All four example decks pass both commands. `lint --accessibility` reports informative visuals without alt text, including SmartArt written as a list or a row, so every chart and SmartArt object in the examples carries an `alt` description. `lint --typography` flags short text that wraps in the previews and numbers split from their units. `presentlib verify` builds the deck and renders a PDF with LibreOffice when it is installed, and `presentlib verify --native` also checks the package's native features and compares a decompile and rebuild.

## Edge cases

- **Unknown chart `kind`.** `kind="sparkly"` compiles to a column chart (`barDir` `col` in the chart part). Lint and build print the advisory `Unknown kind='sparkly' on <chart> (using column)` and exit 0, including in strict mode.
- **Unknown SmartArt `type`, `quick-style` or `color-scheme`.** Each falls back to its default with an advisory, and lint and build exit 0, including in strict mode. `type="zigzag"` prints `Unknown type='zigzag' on <smartart> (using chevron)`, `quick-style="fancy"` prints `Unknown quick-style='fancy' on <smartart> (using the default quick style)`, and `color-scheme="rainbow"` prints `Unknown color-scheme='rainbow' on <smartart> (using the default colour scheme)`.
- **SmartArt text that does not fit.** SmartArt shrinks text to fit down to an 8pt floor. A long title and body in a short `chevron` produce a warning such as `SmartArt (chevron) item '...' overflows its node box (103x60pt) even at 8pt autofit floor`. `lint` exits 0, and `lint --strict` and `build --strict` exit 1. A moderately long item in a taller diagram shrinks its text with no warning. Shorten the text or give the diagram more height or width.
- **SmartArt with no items** is an error: `SmartArt (cycle) has no items — add <item> or <li> elements`. `build` exits 1 and writes nothing, and `lint` exits 1 with or without `--strict`.
- **Picture SmartArt without `img`** passes strict lint and draws empty tiles, so no message warns you.
- **Short data lists.** A `values` list of two numbers for four categories passes strict lint and strict build with no message. Data lists are matched by position, so count them yourself, or build them in a script.
- **Treemap with no positive value** is an error: `<chart>: treemap values must have a positive total`. As with empty SmartArt, `build` stops and `lint` also fails.
- **Reference lines on ChartEx kinds.** A `<ref-line>` inside a histogram passes strict lint and strict build, and neither PowerPoint nor the preview draws it. Say the threshold in the title or a caption, as the chart gallery's histogram does with the 2030 target.
- **Waterfall axis bounds.** A waterfall honours `min`, `max` and `major-interval` on `<axis pos="left">`, in PowerPoint and the previews. Keep `min` at zero. A higher minimum, such as `min="40000"` under totals of about 46,000, makes the movements look larger but cuts off the total bars, so their lengths no longer compare. Both example waterfalls start at zero and label each movement instead.
- **`<legend>`, `<axis>` and friends are only valid inside `<chart>`.** A `<legend>` directly in a slide passes strict lint, because it is treated as a generic container. For a manual legend entry, use the `legend-item` component, as the doughnut key on the parts-of-a-whole slide does.
- **Table visuals are placed at build time.** Rebuild from source when a layout change should update cells and their visuals together.

## See also

- [HTML reference: tables](../html-reference.md#tables), [charts](../html-reference.md#charts), [SmartArt](../html-reference.md#smartart)
- [CSS reference: SmartArt properties](../css-reference.md#smartart-properties)
- [JavaScript templates](../js-templates.md): build chart and table data in a script
- [API reference](../api-reference.md): `lint`, `build`, `--svg`, `--png`, `--pdf`
- Previous: [3. Content](03-content.md)
- Next: [5. Data-driven decks](05-data-driven-decks.md)
