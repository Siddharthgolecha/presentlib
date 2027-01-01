"""Run from a neutral directory with the wheel installed."""

from concurrent.futures import ThreadPoolExecutor
from io import BytesIO
import json
from pathlib import Path
from tempfile import TemporaryDirectory
from zipfile import ZipFile

from presentlib_rs import CompileError, Presentation, compile_source


def main() -> None:
    deck = Presentation("Regional sales", size="16:9")
    slide = deck.add_slide("summary", notes="Review both regions.", fade=True)
    slide.add_title("heading", "Regional sales")
    slide.add_table("sales", [["Region", "Sales"], ["East", "$112M"]])
    restored = Presentation.from_json(deck.to_json())
    result = restored.compile(outputs=("pptx", "svg", "layout"), strict=True)
    assert result.ok and result.slide_count == result.version == 1
    assert result.pptx and result.svgs and result.layout is not None
    assert any(node["id"] == "heading" for node in result.layout["slides"][0]["nodes"])
    assert "Regional sales" in result.svgs[0]
    slide.add_text("later", "Later revision")
    assert "Later revision" not in result.svgs[0]
    current = deck.compile(outputs=("svg",))
    assert current.svgs and "Later revision" in current.svgs[0]

    stream = BytesIO()
    result.save_pptx(stream)
    assert not stream.closed and stream.getvalue() == result.pptx
    with ZipFile(stream) as archive:
        xml = archive.read("ppt/slides/slide1.xml")
        assert b"Regional sales" in xml and b"<a:tbl>" in xml and b"<p:fade" in xml
        assert b"Review both regions." in archive.read("ppt/notesSlides/notesSlide1.xml")

    with TemporaryDirectory() as temp:
        destination = Path(temp) / "summary.pptx"
        destination.write_bytes(b"previous")
        lint = deck.compile(outputs=("lint",))
        assert lint.pptx is lint.svgs is lint.layout is None
        try:
            lint.save_pptx(destination)
        except ValueError:
            assert destination.read_bytes() == b"previous"
        else:
            raise AssertionError("lint generated a PPTX")
        result.save_pptx(destination)
        assert destination.read_bytes() == result.pptx
        assert list(Path(temp).iterdir()) == [destination]

    entry = "deck.html"
    with ThreadPoolExecutor(max_workers=2) as pool:
        files = {entry: "<deck><slide><p>Static source</p></slide></deck>"}
        reports = list(pool.map(lambda _: compile_source(entry, files), range(2)))
    assert all(report.pptx and report.slide_count == 1 for report in reports)

    warning_files = {entry: "<deck><slide><p>{{ example }}</p></slide></deck>"}
    warnings = compile_source(entry, warning_files, outputs=("lint",)).diagnostics
    assert any(item.severity == "warning" for item in warnings)
    try:
        compile_source(entry, warning_files, outputs=("pptx", "svg"), strict=True)
    except CompileError as error:
        assert any(item.severity == "warning" for item in error.diagnostics)
    else:
        raise AssertionError("strict compile accepted a warning")

    deck.add_slide("missing").add_image("logo", "logo.png")
    try:
        deck.compile(outputs=("pptx", "svg", "layout"), strict=True)
    except CompileError as error:
        wire = json.loads(str(error))
        assert error.diagnostics[0].code == wire[0]["code"] == "missing-asset"
        assert error.diagnostics[0].node_id == wire[0]["nodeId"] == "logo"
    else:
        raise AssertionError("missing virtual asset accepted")


if __name__ == "__main__":
    main()
