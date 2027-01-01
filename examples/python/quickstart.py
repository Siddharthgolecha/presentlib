"""Create an editable sales brief and SVG previews with the Pythonic PresentLib SDK."""

from argparse import ArgumentParser
from pathlib import Path

import presentlib as pl


def main(output: Path) -> None:
    deck = pl.Deck(
        "Regional sales brief",
        size="16:9",
        author="Finance",
        theme=pl.Theme(background="#f6f8f7", primary="#173e43", accent="#17665b"),
        stylesheet="slide { padding: 42pt; gap: 16pt; }",
    )
    heading = pl.Style(size=32, bold=True, color="#173e43")
    metric = pl.Style(size=22, bold=True, color="#17665b")

    def kpi_card(label: str, value: str) -> pl.Card:
        with pl.card(padding=16, fill="#ffffff", radius=8) as card:
            pl.text(label, size=12, color="#556668")
            pl.text(value, style=metric)
        return card

    rows = [
        {"region": "Paris, France", "plan": 100, "actual": 112},
        {"region": "東京", "plan": 104, "actual": 106},
    ]

    with deck.slide(id="summary", transition="fade") as summary:
        summary.notes = (
            "Start with the variance, then review the editable chart and table."
        )
        title = pl.h1("Both regions beat plan", style=heading)
        with pl.row(gap=24):
            kpi_card("Paris, France", "+$12M")
            kpi_card("東京", "+$2M")
        pl.p(
            "Paris accounted for ",
            pl.b("86%"),
            " of the ",
            pl.span("$14M", color="#17665b", bold=True),
            " beat.",
        )

    with deck.slide(id="results"):
        pl.h1("Plan versus actual", style=heading)
        pl.chart(rows, x="region", y=["plan", "actual"], kind="column", height=250)
        pl.table(
            rows,
            columns=["region", "plan", "actual"],
            headers=["Region", "Plan ($M)", "Actual ($M)"],
        )

    try:
        result = deck.compile(outputs=("pptx", "svg", "layout"), strict=True)
    except pl.CompileError as error:
        for item in error.diagnostics:
            print(f"{item.severity}: {item.code}: {item.message}")
        raise SystemExit(1) from error

    title_box = result.box_of(title)
    if title_box is not None:
        print(
            f"Summary title placed at ({title_box.x:.1f}, {title_box.y:.1f}) pt"
        )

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
