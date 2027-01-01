"""Generate five migration examples; only the baseline needs python-pptx."""

import csv
from argparse import ArgumentParser
from base64 import b64decode
from io import BytesIO, StringIO
from pathlib import Path
from xml.etree import ElementTree
from zipfile import ZipFile

DATA = "region,plan,actual\nEast,100,112\nWest,104,106\n"
TITLE = "Regional sales"
ROOT = Path(__file__).resolve().parents[3]
TEMPLATE = ROOT / "test-support/templates/fixture-rev1.potx"
LOGO = b64decode(
    "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mNk+A8AAQUBAScY42YAAAAASUVORK5CYII="
)


def records() -> list[dict[str, str | int]]:
    return [
        {
            "region": row["region"],
            "plan": int(row["plan"]),
            "actual": int(row["actual"]),
        }
        for row in csv.DictReader(StringIO(DATA))
    ]


def presentlib_reports(output: Path) -> None:
    import presentlib as pl

    title_style = pl.Style(color="#145967", bold=True)

    # 1. Basic authoring with shape, image, notes, and explicit positioning
    basic = pl.Deck(TITLE, assets={"logo.png": LOGO})
    with basic.slide() as s:
        s.notes = "Open with the year-over-year comparison."
        pl.h1(TITLE, style=title_style)
        pl.text("Review the quarter")
        pl.shape(fill="#145967", width=96, height=12)
        pl.image("logo.png", width=80, height=48, left=790, top=40)
    basic.save(output / "basic.pptx")

    # 2. CSV reporting with native editable chart and table
    rows = records()
    report = pl.Deck("Plan versus actual")
    with report.slide():
        pl.h1(TITLE, style=title_style)
        pl.chart(rows, x="region", y=["plan", "actual"], kind="column", height=220)
    with report.slide():
        pl.h1("Source figures")
        pl.table(
            rows,
            columns=["region", "plan", "actual"],
            headers=["Region", "Plan", "Actual"],
        )
    report.save(output / "data.pptx")

    # 3. Company template inheritance and placeholder binding
    templated = pl.Deck(TITLE, template=TEMPLATE)
    with templated.slide(layout="Light/Title and Content"):
        pl.placeholder("title", TITLE, heading=True)
        pl.text("Finance")
    templated.save(output / "template.pptx")

    # 4. Responsive grid layouts with strict layout validation
    responsive = pl.Deck(
        "Regional detail", stylesheet="slide { padding: 32pt; gap: 16pt; }"
    )
    for size in (2, 8):
        with responsive.slide():
            pl.h1(TITLE, style=title_style)
            with pl.grid(columns=2, gap=10):
                for index in range(size):
                    status = (
                        "On plan"
                        if index % 2
                        else "Delivery costs were under plan this quarter."
                    )
                    pl.text(f"Region {index + 1}: {status}")
            pl.shape(fill="#145967", width=44, height=6, left=850, top=510)
    responsive_result = responsive.compile(
        outputs=("pptx", "svg", "layout"), strict=True
    )
    responsive_result.save_pptx(output / "responsive.pptx")

    # 5. Technical slide: native math, transition, and appear animation in pure Python
    technical = pl.Deck("Growth model", transition="fade")
    with technical.slide():
        pl.h1("Growth model", id="model", animate="appear")
        pl.math(r"x^2 + y^2 = z^2", size=22)
    technical.validate(strict=True)
    tech = technical.compile(outputs=("pptx", "svg"), strict=True)
    tech.save_pptx(output / "technical.pptx")
    assert tech.svgs is not None
    (output / "technical.svg").write_text(tech.svgs[0], encoding="utf-8")


def baseline_reports(output: Path) -> None:
    from pptx import Presentation
    from pptx.chart.data import CategoryChartData
    from pptx.enum.chart import XL_CHART_TYPE
    from pptx.enum.shapes import MSO_SHAPE
    from pptx.util import Inches, Pt

    def blank_deck():
        deck = Presentation()
        deck.slide_width, deck.slide_height = Inches(13.333), Inches(7.5)
        return deck

    def heading(deck, title):
        slide = deck.slides.add_slide(deck.slide_layouts[5])
        slide.shapes.title.text = title
        return slide

    basic = blank_deck()
    slide = heading(basic, TITLE)
    textbox = slide.shapes.add_textbox(Inches(1), Inches(2), Inches(8), Inches(1))
    run = textbox.text_frame.paragraphs[0].add_run()
    run.text, run.font.bold, run.font.size = "Review the quarter", True, Pt(20)
    slide.shapes.add_shape(
        MSO_SHAPE.RECTANGLE, Inches(1), Inches(3), Inches(1.3), Inches(0.18)
    )
    slide.shapes.add_picture(BytesIO(LOGO), Inches(11), Inches(0.55), width=Inches(1.1))
    slide.notes_slide.notes_text_frame.text = "Open with the year-over-year comparison."
    basic.save(output / "basic.pptx")

    rows = records()
    report = blank_deck()
    slide = heading(report, TITLE)
    chart_data = CategoryChartData()
    chart_data.categories = [row["region"] for row in rows]
    chart_data.add_series("Plan", [row["plan"] for row in rows])
    chart_data.add_series("Actual", [row["actual"] for row in rows])
    slide.shapes.add_chart(
        XL_CHART_TYPE.COLUMN_CLUSTERED,
        Inches(1),
        Inches(2),
        Inches(11),
        Inches(4),
        chart_data,
    )
    slide = heading(report, "Source figures")
    table = slide.shapes.add_table(
        len(rows) + 1, 3, Inches(1), Inches(2), Inches(10), Inches(3)
    ).table
    for row_index, values in enumerate(
        [
            ("Region", "Plan", "Actual"),
            *((r["region"], r["plan"], r["actual"]) for r in rows),
        ]
    ):
        for col_index, value in enumerate(values):
            table.cell(row_index, col_index).text = str(value)
    report.save(output / "data.pptx")

    template = Presentation(TEMPLATE)
    slide = template.slides.add_slide(template.slide_layouts[1])
    slide.shapes.title.text = TITLE
    slide.placeholders[1].text = "Finance"
    template.save(output / "template.pptx")

    responsive = blank_deck()
    for size in (2, 8):
        slide = heading(responsive, TITLE)
        for index in range(size):
            left = Inches(1 + (index % 2) * 5.8)
            top = Inches(1.8 + (index // 2) * 1.1)
            box = slide.shapes.add_textbox(left, top, Inches(5.3), Inches(0.8))
            box.text = f"Region {index + 1}"
    responsive.save(output / "responsive.pptx")

    technical = blank_deck()
    slide = heading(technical, "Growth model")
    equation = slide.shapes.add_textbox(Inches(1), Inches(2.2), Inches(8), Inches(1))
    equation.text = "x^2 + y^2 = z^2"
    technical.save(output / "technical.pptx")


def check_structure(directory: Path, backend: str) -> None:
    def read(name: str) -> ZipFile:
        return ZipFile(directory / f"{name}.pptx")

    with read("basic") as archive:
        xml = archive.read("ppt/slides/slide1.xml").decode("utf-8")
        assert TITLE in xml and "Review the quarter" in xml
        assert any(name.startswith("ppt/media/") for name in archive.namelist())
        assert "year-over-year" in archive.read(
            "ppt/notesSlides/notesSlide1.xml"
        ).decode("utf-8")
    with read("data") as archive:
        assert any(
            name.startswith("ppt/charts/chart") and name.endswith(".xml")
            for name in archive.namelist()
        )
        assert any(name.startswith("ppt/embeddings/") for name in archive.namelist())
        assert "<a:tbl>" in archive.read("ppt/slides/slide2.xml").decode("utf-8")
    with read("template") as archive:
        rels = archive.read("ppt/slides/_rels/slide1.xml.rels").decode("utf-8")
        assert "slideLayout" in rels
        assert TITLE in archive.read("ppt/slides/slide1.xml").decode("utf-8")
    with read("responsive") as archive:
        assert "ppt/slides/slide2.xml" in archive.namelist()
    with read("technical") as archive:
        xml = archive.read("ppt/slides/slide1.xml").decode("utf-8")
        if backend == "presentlib":
            assert "<p:transition" in xml
            assert "m:oMath" in xml
            assert "<p:timing" in xml
            root = ElementTree.fromstring(xml)
            shape_ids = {
                el.attrib["id"] for el in root.findall(".//{*}cNvPr") if "id" in el.attrib
            }
            targets = {
                el.attrib["spid"]
                for el in root.findall(".//{*}spTgt")
                if "spid" in el.attrib
            }
            assert targets and targets <= shape_ids


def main() -> None:
    parser = ArgumentParser(description=__doc__)
    parser.add_argument("output", type=Path)
    parser.add_argument(
        "--backend", choices=("presentlib", "python-pptx"), default="presentlib"
    )
    args = parser.parse_args()
    args.output.mkdir(parents=True, exist_ok=True)
    if args.backend == "presentlib":
        presentlib_reports(args.output)
    else:
        baseline_reports(args.output)
    check_structure(args.output, args.backend)
    print(f"Generated and checked 5 {args.backend} reports in {args.output}")


if __name__ == "__main__":
    main()
