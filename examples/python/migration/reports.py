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


def records():
    return [
        (row["region"], int(row["plan"]), int(row["actual"]))
        for row in csv.DictReader(StringIO(DATA))
    ]


def presentlib_reports(output: Path) -> None:
    from presentlib import (
        Chart,
        ChartData,
        ChartSeries,
        Frame,
        Grid,
        Image,
        Presentation,
        Shape,
        Slide,
        SourceProject,
        Table,
        TableData,
        Text,
        TextStyle,
    )

    title = Text(TITLE, heading=True, style=TextStyle(color="#145967", bold=True))
    basic = Presentation(TITLE, assets={"logo.png": LOGO})
    basic.slides.append(
        Slide(
            title,
            Text("Review the quarter"),
            Shape(fill="#145967", frame=Frame(width=96, height=12)),
            Image("logo.png", frame=Frame(width=80, height=48, left=790, top=40)),
            notes="Open with the year-over-year comparison.",
        )
    )
    basic.save(output / "basic.pptx")

    rows = records()
    data = ChartData(
        (row[0] for row in rows),
        (
            ChartSeries("Plan", (row[1] for row in rows)),
            ChartSeries("Actual", (row[2] for row in rows)),
        ),
    )
    report = Presentation("Plan versus actual")
    report.slides.append(Slide(title, Chart(data, frame=Frame(height=220))))
    report.slides.append(
        Slide(
            Text("Source figures", heading=True),
            Table(TableData([("Region", "Plan", "Actual"), *rows])),
        )
    )
    report.save(output / "data.pptx")

    template = Presentation(
        TITLE, template="brand.potx", assets={"brand.potx": TEMPLATE.read_bytes()}
    )
    template.slides.append(
        Slide(
            Text(TITLE, heading=True, placeholder="title"),
            Text("Finance"),
            layout="Light/Title and Content",
        )
    )
    template.save(output / "template.pptx")

    responsive = Presentation(
        "Regional detail", stylesheet="slide { padding: 32pt; gap: 16pt; }"
    )
    for size in (2, 8):
        responsive.slides.append(
            Slide(
                title,
                Grid(
                    *(
                        Text(
                            f"Region {index + 1}: "
                            + (
                                "On plan"
                                if index % 2
                                else "Delivery costs were under plan this quarter."
                            )
                        )
                        for index in range(size)
                    ),
                    columns=2,
                    gap=10,
                ),
                Shape(
                    fill="#145967", frame=Frame(width=44, height=6, left=850, top=510)
                ),
            )
        )
    responsive_result = responsive.compile(
        outputs=("pptx", "svg", "layout"), strict=True
    )
    responsive_result.save_pptx(output / "responsive.pptx")

    markup = '<deck transition="fade"><slide><h1 id="model" animate="appear">Growth model</h1><math size="22">x^2 + y^2 = z^2</math></slide></deck>'
    technical = SourceProject("deck.html", {"deck.html": markup})
    technical.compile(outputs=("lint",), strict=True)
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
    chart = CategoryChartData()
    chart.categories = [row[0] for row in rows]
    chart.add_series("Plan", [row[1] for row in rows])
    chart.add_series("Actual", [row[2] for row in rows])
    slide.shapes.add_chart(
        XL_CHART_TYPE.COLUMN_CLUSTERED,
        Inches(1),
        Inches(1.5),
        Inches(10),
        Inches(4),
        chart,
    )
    slide = heading(report, "Source figures")
    table = slide.shapes.add_table(
        len(rows) + 1, 3, Inches(1), Inches(1.8), Inches(10), Inches(2)
    ).table
    for row_index, row in enumerate([("Region", "Plan", "Actual"), *rows]):
        for column, value in enumerate(row):
            table.cell(row_index, column).text = str(value)
    report.save(output / "data.pptx")

    responsive = blank_deck()
    for size in (2, 8):
        slide = heading(responsive, TITLE)
        for index in range(size):
            box = slide.shapes.add_textbox(
                Inches(0.5 + (index % 2) * 6),
                Inches(1.5 + (index // 2)),
                Inches(5.6),
                Inches(0.8),
            )
            box.text_frame.word_wrap = True
            box.text_frame.text = f"Region {index + 1}: " + (
                "On plan"
                if index % 2
                else "Delivery costs were under plan this quarter."
            )
        slide.shapes.add_shape(
            MSO_SHAPE.RECTANGLE, Inches(11.8), Inches(7.08), Inches(0.6), Inches(0.08)
        )
    responsive.save(output / "responsive.pptx")

    template_stream = BytesIO()
    with ZipFile(TEMPLATE) as source, ZipFile(template_stream, "w") as target:
        for item in source.infolist():
            contents = source.read(item)
            if item.filename == "[Content_Types].xml":
                contents = contents.replace(
                    b"presentationml.template.main+xml",
                    b"presentationml.presentation.main+xml",
                )
            target.writestr(item, contents)
    template_stream.seek(0)
    template = Presentation(template_stream)
    layout = next(
        layout
        for layout in template.slide_masters[0].slide_layouts
        if layout.name == "Title and Content"
    )
    slide = template.slides.add_slide(layout)
    slide.shapes.title.text = TITLE
    slide.placeholders[1].text = "Finance"
    template.save(output / "template.pptx")

    technical = blank_deck()
    slide = heading(technical, "Growth model")
    slide.shapes.add_textbox(
        Inches(1), Inches(2), Inches(8), Inches(1)
    ).text = "x² + y² = z²"
    technical.save(output / "technical.pptx")


def verify_reports(output: Path, *, native_technical: bool) -> None:
    with ZipFile(output / "basic.pptx") as archive:
        slide = ElementTree.fromstring(archive.read("ppt/slides/slide1.xml"))
        assert (
            slide.find(".//{*}pic") is not None and slide.find(".//{*}sp") is not None
        )
        assert b"year-over-year" in archive.read("ppt/notesSlides/notesSlide1.xml")
    with ZipFile(output / "data.pptx") as archive:
        assert any(name.endswith(".xlsx") for name in archive.namelist())
        slide = ElementTree.fromstring(archive.read("ppt/slides/slide2.xml"))
        assert slide.find(".//{*}tbl") is not None
    with ZipFile(output / "template.pptx") as archive:
        slide = ElementTree.fromstring(archive.read("ppt/slides/slide1.xml"))
        assert slide.find(".//{*}ph") is not None
        rels = ElementTree.fromstring(archive.read("ppt/slides/_rels/slide1.xml.rels"))
        assert any(rel.attrib["Type"].endswith("/slideLayout") for rel in rels)
    if native_technical:
        with ZipFile(output / "technical.pptx") as archive:
            slide = ElementTree.fromstring(archive.read("ppt/slides/slide1.xml"))
            assert slide.find(".//{*}oMath") is not None
            assert slide.find(".//{*}transition/{*}fade") is not None
            shapes = {item.attrib["id"] for item in slide.findall(".//{*}cNvPr")}
            targets = slide.findall(".//{*}timing//{*}spTgt")
            assert targets and all(item.attrib["spid"] in shapes for item in targets)


if __name__ == "__main__":
    parser = ArgumentParser(description=__doc__)
    parser.add_argument("output", type=Path)
    parser.add_argument(
        "--backend", choices=("presentlib", "python-pptx"), default="presentlib"
    )
    args = parser.parse_args()
    args.output.mkdir(parents=True, exist_ok=True)
    (presentlib_reports if args.backend == "presentlib" else baseline_reports)(
        args.output
    )
    verify_reports(args.output, native_technical=args.backend == "presentlib")
