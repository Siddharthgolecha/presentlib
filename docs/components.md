# presentlib Component Reference

`presentlib` builds native, editable `.pptx` slides from a declarative YAML/JSON spec or Python builder. Every layout is resolved in points (`1 pt = 1/72 in`, `16:9 = 960 x 540 pt`) using real `fontTools` font metrics before rendering.

## Containers

- **`slide`**: Top-level container (`layout: column | row | grid | stack`, `padding`, `gap`, `background`, `notes`).
- **`row`**: Horizontal flexbox (`gap`, `align: start | center | end | stretch | baseline`, `justify: start | center | end | space-between | space-around | space-evenly`).
- **`column`**: Vertical flexbox (`gap`, `align`, `justify`).
- **`grid`**: Multi-column grid (`columns: int | list[float]`, `gap`, `row_gap`, `equal_rows`); children use `span: int`.
- **`stack`**: Overlaid layers in z-order (`halign`, `valign`).

## Primitives

- **`text`**: Rich text block (`**bold**`, `*italic*`, `{color:text}`, `[label](url)`, `^{sup}`, `_{sub}`). Supports `style`, `size`, `weight`, `color`, `align`, `valign`, `wrap`, `autofit`.
- **`bullets`**: Bulleted or numbered list (`items`, `marker: bullet | number | dash | none`, `indent`, `item_gap`).
- **`shape`**: Native PowerPoint shape (`rect`, `rounded`, `ellipse`, `circle`, `chevron`, `pentagon`, `arrow`, `triangle`, `diamond`, `line`).
- **`image`**: Picture (`src`, `fit: contain | cover | stretch`, `halign`, `valign`).
- **`chart`**: Native OOXML chart (`bar`, `column`, `stacked_bar`, `stacked_column`, `stacked_bar_100`, `stacked_column_100`, `line`, `area`, `pie`, `doughnut`). Supports `point_colors`, `hole`, `first_angle`, `show_values` (chart & per-series), `label_color` (chart & per-series), `min_label_fraction`, `number_format`, `plot_area` (`c:manualLayout`).
- **`table`**: Native table (`columns`, `rows`, `borders: all | horizontal | body | none`, `header_fill`, `zebra`, `column_gap`, `space_after`).
- **`divider`**: Horizontal or vertical rule (`color`, `thickness`, `dash`).
- **`spacer`**: Flexible empty space (`flex=1` by default when unsized).

## Composite Components

- **`stat`**: Big KPI number + label (`layout: stacked | inline`, `value`, `label`, `detail`, `gap`).
- **`callout`**: Big number beside a heading and supporting sentence (`value`, `title`, `text`, `gap`, `title_gap`).
- **`callout_list`**: Vertical group of `CalloutItem`s compiled into ONE native `N×2` borderless table (`items`, `value_width`, `gap`, `row_gap`, `title_gap`).
- **`legend`**: Row or column of colour swatches and labels (`items`, `marker: square | circle | line`, `item_gap`, `line_spacing`).
- **`stacked_bars`**: 100%-style horizontal stacked bars (`mode: chart | shapes`, `label_position: auto | above | left`, `gap_width`, per-series `show_values`, `min_label_fraction`, row `total`).
- **`donut`**: Native doughnut chart with tight `c:manualLayout`, optional `center` / `center_label` (`center_gap`), and `legend` (`legend_align`).
- **`process`**: Left-to-right chevron/pentagon flow (`steps`).
