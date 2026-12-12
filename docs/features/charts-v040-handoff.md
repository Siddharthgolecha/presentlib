# Charts v0.4.0 workstream handoff

This branch adds IR and HTML parsing for series `<error-bars>` and chart `<data-table>`, plus standard `c:errBars` serialization and a native category-chart `c:dTable` plot-area element. The current change is intentionally a partial workstream checkpoint, not a complete v0.4.0 chart implementation.

## Remaining requirements

- Wire `<callout>` through IR, HTML, native editable chart user-shapes and the SVG renderer, including point anchoring and decompile roundtrip.
- Implement ChartEx package parts for waterfall (including explicit subtotal/total points), funnel and hierarchical treemap, with native `cx:` relationships/content types, editable workbook data, matching SVG, and decompile roundtrip.
- Preserve and decompile error bar and data table metadata. At present the chart decompiler does not restore these new features.
- Add renderer parity for error bars and data tables, validate malformed custom arrays and visibly report unsupported chart/type combinations.
- Validate emitted packages with an Open XML schema/Office-compatible reader and add HTML parse, roundtrip and PPTX package tests.

## Format boundary

Waterfall, funnel and treemap are ChartEx series layouts in the Microsoft Office 2016 ChartDrawing namespace (`http://schemas.microsoft.com/office/drawing/2014/chartex`), rather than standard DrawingML `c:` plot kinds. The Open Specifications list `waterfall`, `funnel` and `treemap` as `ST_SeriesLayout` values: [MS-ODRAWXML ST_SeriesLayout](https://learn.microsoft.com/en-us/openspecs/office_standards/ms-odrawxml/2ea3f228-fe39-4f55-b8ec-cee89596e926). Standard data tables are `c:dTable` children of `c:plotArea`, according to the [Open XML SDK DataTable reference](https://learn.microsoft.com/en-us/dotnet/api/documentformat.openxml.drawing.charts.datatable?view=openxml-3.0.1).

Keep the existing standard-chart package path and HTML defaults stable while adding ChartEx as its own explicitly dispatched part kind. Do not emit SVG raster pictures as substitutes for native chart parts.
