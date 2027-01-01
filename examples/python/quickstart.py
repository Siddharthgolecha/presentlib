"""Create an editable sales brief and SVG previews with the installed SDK."""

from argparse import ArgumentParser
from pathlib import Path

from presentlib import (
    Chart,
    ChartData,
    ChartSeries,
    CompileError,
    Frame,
    Presentation,
    Row,
    Slide,
    Table,
    TableData,
    Text,
    TextStyle,
)


def main(output: Path) -> None:
    deck = Presentation(
        "Regional sales brief",
        size="16:9",
        author="Finance",
        stylesheet="slide { padding: 42pt; gap: 16pt; background: #f6f8f7; }",
    )
    heading = TextStyle(font_size=32, bold=True, color="#173e43")
    metric = TextStyle(font_size=22, bold=True, color="#17665b")
    regions = ("Paris, France", "東京")
    plan = (100, 104)
    actual = (112, 106)
    summary, _ = deck.slides.extend(
        [
            Slide(
                Text("Both regions beat plan", heading=True, style=heading),
                Row(
                    Text("Paris: +$12M", style=metric),
                    Text("Tokyo: +$2M", style=metric),
                    gap=32,
                ),
                Text("Paris accounted for most of the $14M above plan."),
                id="summary",
                fade=True,
            ),
            Slide(
                Text("Plan versus actual", heading=True, style=heading),
                Chart(
                    ChartData(
                        regions,
                        [ChartSeries("Plan", plan), ChartSeries("Actual", actual)],
                    ),
                    frame=Frame(height=250),
                ),
                Table(
                    TableData(
                        [
                            ("Region", "Plan ($M)", "Actual ($M)"),
                            *zip(regions, plan, actual),
                        ]
                    )
                ),
                id="results",
            ),
        ]
    )
    summary.notes = "Start with the variance, then review the editable chart and table."

    try:
        result = deck.compile(outputs=("pptx", "svg", "layout"), strict=True)
    except CompileError as error:
        for item in error.diagnostics:
            print(f"{item.severity}: {item.code}: {item.message}")
        raise SystemExit(1) from error

    output.mkdir(parents=True, exist_ok=True)
    result.save_pptx(output / "sales-brief.pptx")
    for index, svg in enumerate(result.svgs or (), start=1):
        (output / f"sales-brief-{index}.svg").write_text(svg, encoding="utf-8")
    print(f"Wrote {result.slide_count} slides to {output / 'sales-brief.pptx'}")


if __name__ == "__main__":
    parser = ArgumentParser(description=__doc__)
    parser.add_argument(
        "output", type=Path, help="Directory for the PPTX and SVG files"
    )
    main(parser.parse_args().output)
