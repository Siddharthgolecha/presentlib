"""Four-slide showcase deck combining Milestones 1–3 of the Pythonic PresentLib SDK."""

from argparse import ArgumentParser
from pathlib import Path

import presentlib as pl


def build_showcase() -> pl.Deck:
    deck = pl.Deck(
        "PresentLib Python SDK Showcase",
        size="16:9",
        author="PresentLib",
        theme=pl.Theme.corporate(),
        transition=pl.Transition.fade(duration=400),
    )

    # Slide 1: Section divider with corporate theme preset
    with deck.slide(id="cover", notes="Opening title slide."):
        pl.components.section_divider(
            "Quarterly Performance",
            eyebrow="Executive Review",
            subtitle="Native charts, styled tables, components, and motion from pure Python.",
        )

    # Slide 2: KPI strip, callout, and interleaved inline rich text
    with deck.slide(id="highlights"):
        pl.h1("Highlights", size=28, bold=True)
        pl.components.kpi_strip(
            [
                ("Revenue", "$135M", "+14% YoY"),
                ("Gross Margin", "68.2%", "+180 bps"),
                ("Net Retention", "124%", "+4 pts"),
                ("Customers", "2,410", "+310 net"),
            ]
        )
        pl.components.callout(
            "Key Driver",
            "Enterprise expansion drove the majority of Q3 upside with zero headcount growth.",
            tone="success",
        )
        pl.p(
            "All metrics compile to ",
            pl.b("native editable PowerPoint"),
            " via a single ",
            pl.code("deck.compile()"),
            " call.",
            size=12,
        )

    # Slide 3: Combo chart + styled table
    with deck.slide(id="financials"):
        pl.h1("Revenue vs Margin", size=26, bold=True)
        chart_data = pl.ChartData(
            ["Q1", "Q2", "Q3"],
            [
                pl.ChartSeries(
                    "Revenue ($M)",
                    [100, 120, 135],
                    kind="column",
                    color="#173e43",
                    trendlines=[pl.Trendline("linear", color="#17665b", display_r2=True)],
                ),
                pl.ChartSeries(
                    "Margin %",
                    [18, 21, 24],
                    kind="line",
                    axis="right",
                    smooth=True,
                    color="#d97706",
                ),
            ],
        )
        pl.chart(
            chart_data,
            kind="combo",
            legend=pl.Legend(pos="top"),
            data_labels=pl.DataLabels(position="above"),
            axes=[
                pl.Axis("left", title="$M", gridlines=True),
                pl.Axis("right", title="%", min=0, max=40),
            ],
            ref_lines=[pl.RefLine(110, label="Target", color="#dc2626")],
            height=210,
        )
        pl.table(
            [
                ["Quarter", "Revenue ($M)", "Margin (%)"],
                ["Q1", 100, 18],
                ["Q2", 120, 21],
                ["Q3", 135, 24],
            ],
            col_widths=[180, 140, 140],
            header_style=pl.Style(bold=True, color="#ffffff", background="#173e43"),
            stripe_fill="#f1f5f9",
            cell_padding=(5, 10),
        )

    # Slide 4: Code with notes, side-by-side comparison, and motion
    with deck.slide(id="sdk"):
        pl.h1(
            "Built for Python Workflows",
            size=26,
            bold=True,
            animate=pl.Animation.fly_in(direction="left", duration=500),
        )
        pl.components.code_with_notes(
            (
                "deck = pl.Deck('Q3', theme=pl.Theme.corporate())\n"
                "with deck.slide():\n"
                "    pl.h1('Highlights')\n"
                "    pl.components.kpi_strip([('Rev', '$135M', '+14%')])\n"
                "deck.save('q3.pptx', strict=True)"
            ),
            [
                "Sub-millisecond tree construction",
                "Zero browser or PowerPoint dependency",
                "Theme CSS variables adapt every component",
            ],
            title="showcase.py",
        )
        pl.components.comparison(
            "Before",
            ["Manual coordinate math", "Static chart snapshots"],
            "With PresentLib",
            ["Flex/Grid layout + strict lint", "Native editable OOXML charts"],
        )

    return deck


def main(output: Path) -> None:
    deck = build_showcase()
    result = deck.compile(outputs=("pptx", "svg", "layout"), strict=True)
    output.mkdir(parents=True, exist_ok=True)
    result.save_pptx(output / "showcase.pptx")
    for idx, svg in enumerate(result.svgs or (), start=1):
        (output / f"showcase-{idx}.svg").write_text(svg, encoding="utf-8")
    print(f"Wrote {result.slide_count} slides to {output / 'showcase.pptx'}")


if __name__ == "__main__":
    parser = ArgumentParser(description=__doc__)
    parser.add_argument("output", type=Path)
    main(parser.parse_args().output)
