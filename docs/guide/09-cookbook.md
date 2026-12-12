# 9. Cookbook

## Seed pitch

The [Northwind pitch deck](../../examples/guide/09-cookbook/pitch-deck.html) tells a short story from the problem through the funding ask. It uses a dark theme, a reusable benefit card, an editable flowchart, and a traction chart.

```sh
presentlib lint examples/guide/09-cookbook/pitch-deck.html --strict
presentlib build examples/guide/09-cookbook/pitch-deck.html -o pitch.pptx
```

Edit the shared styles to change the deck's appearance. Update the flowchart on the «How it works» slide to match your own workflow. Use the notes for the spoken details that do not need to appear on the slide.

## Quarterly report

The [half-year report](../../examples/guide/09-cookbook/quarterly-report/deck.html) uses a local [metrics CSV](../../examples/guide/09-cookbook/quarterly-report/metrics.csv) to generate summary figures, charts, and the detail table. Keep the CSV alongside the deck so `loadCSV` can find it.

```sh
presentlib lint examples/guide/09-cookbook/quarterly-report/deck.html --strict
presentlib build examples/guide/09-cookbook/quarterly-report/deck.html -o report.pptx
```

Replace the CSV rows and rebuild to update the report. See the [data-driven decks chapter](05-data-driven-decks.md) for the expressions and loops that connect the data to the slides.
