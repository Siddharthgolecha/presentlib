# Charts v0.4.0 workstream handoff

The legacy chart path now carries series `<error-bars>` and chart `<data-table>` through SVG rendering and HTML decompile/emit. Custom plus/minus error values are stored in separate embedded workbook columns and the chart XML references those cells.

## Verified legacy compatibility subset

- SVG error bars are drawn for non-stacked `column` and `line` charts, for nonnegative data points with fixed, percentage, or custom values. Other layouts retain native OOXML error bars but do not yet draw SVG error bars.
- SVG data tables render for category charts: bar, column, line, and area variants. They show category headers and series values in a compact grid.
- Native custom error bars use editable workbook columns with `c:numRef` references and cached values. Fixed and percentage bars remain scalar values in chart markup.
- Custom plus/minus arrays must each match the series value count and contain finite nonnegative magnitudes. Fixed and percentage magnitudes must also be finite and nonnegative. Invalid feature input is rejected by the chart builder.
- Decompile preserves y-direction `both` and `plus` error bars and custom values carried in `numCache`. Unsupported x-direction/minus-only error bars are omitted from recovered HTML because the IR only represents y-direction both/plus behavior.

## Remaining requirements

- Wire `<callout>` through IR, HTML, native editable chart user-shapes and the SVG renderer, including point anchoring and decompile roundtrip.
- Implement native ChartEx parts for waterfall (including explicit subtotal/total points), funnel, hierarchical treemap, histogram (`clusteredColumn` with `binning`), box-and-whisker (`boxWhisker`), and hierarchical sunburst, with `cx:` relationships/content types, editable workbooks, vector previews, and decompile roundtrips.
- Validate emitted packages with an Open XML schema/Office-compatible reader; current checks cover focused generation and a PPTX decompile roundtrip but not an external schema/Office reader.

## Format boundary

These layouts use the Microsoft Office 2016 ChartDrawing namespace (`http://schemas.microsoft.com/office/drawing/2014/chartex`), rather than standard DrawingML `c:` plot kinds. The Open Specifications list `boxWhisker`, `sunburst`, `treemap`, `waterfall`, and other values in `ST_SeriesLayout`: [MS-ODRAWXML ST_SeriesLayout](https://learn.microsoft.com/en-us/openspecs/office_standards/ms-odrawxml/2ea3f228-fe39-4f55-b8ec-cee89596e926). ChartEx histograms use `clusteredColumn` plus the `CT_Binning` layout property, including `binSize`; the layout ID itself is not `histogram`. Standard data tables are `c:dTable` children of `c:plotArea`, according to the [Open XML SDK DataTable reference](https://learn.microsoft.com/en-us/dotnet/api/documentformat.openxml.drawing.charts.datatable?view=openxml-3.0.1).

Keep the existing standard-chart package path and HTML defaults stable while adding ChartEx as its own explicitly dispatched part kind. Do not emit SVG raster pictures as substitutes for native chart parts.
