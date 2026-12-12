# Presentlib v0.4 examples

Build the reporting deck to try cell formatting, data bars, sparklines, chart
error bars, a chart data table, an editable callout, and the three ChartEx
layouts.

```sh
presentlib build examples/v040/reporting.html -o /tmp/reporting.pptx --png /tmp/reporting-png --pdf /tmp/reporting.pdf
```

Build the training deck to try Slide, Section, and Summary Zoom, then move a
process box in PowerPoint to check its attached connectors. Open the same deck
with `presentlib dev` to try section navigation and presenter mode.

```sh
presentlib build examples/v040/training.html -o /tmp/training.pptx
presentlib dev examples/v040/training.html
```
