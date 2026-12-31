"""Run in a fresh wheel environment outside the source checkout."""

from pathlib import Path
from zipfile import ZipFile
from io import BytesIO
import json
import presentlib_rs as pl

module = Path(pl.__file__).parent
assert (module / "__init__.pyi").is_file()
assert pl.sdk_info()["schemaVersion"] == 1
assert pl.sdk_info()["filesystem"] is False
deck = pl.Presentation("First", author="QA", size="4:3")
slide = deck.add_slide("overview", notes="Presenter note")
assert isinstance(slide, pl.Slide)
box = slide.row("metrics", gap=8).column("first")
deck.add_slide("closing").add_title("bye", "Summary")
deck.move_slide("overview", 1)
box.add_text("label", "Revenue grew", bold=True, color="#127782", font_size=20)
slide.notes = "Notes retained after reorder"
assert slide.notes.startswith("Notes")
snapshot = deck.to_json()
assert json.loads(snapshot)["slides"][1]["id"] == "overview"
data = deck.pptx_bytes()
assert isinstance(data, bytes)
with ZipFile(BytesIO(data)) as archive:
    assert b"Revenue grew" in archive.read("ppt/slides/slide2.xml")
    assert b"Notes retained" in archive.read("ppt/notesSlides/notesSlide2.xml")
    assert b"Summary" in archive.read("ppt/slides/slide1.xml")
assert len(deck.render_svgs()) == 2
assert isinstance(pl.build_document(snapshot), bytes)
layout = json.loads(
    pl.compile_request(
        json.dumps(
            {
                "version": 1,
                "input": {"type": "document", "document": json.loads(snapshot)},
                "outputs": ["layout", "lint"],
            }
        )
    )
)
assert layout["ok"] and "pptxBase64" not in layout
assert layout["layout"]["slides"][0]["width"] == 720
try:
    slide.add_text("label", "Duplicate")
    deck.pptx_bytes()
except pl.CompileError as exc:
    assert json.loads(str(exc))[0]["code"] == "invalid-document"
else:
    raise AssertionError("Duplicate ID accepted")
source = "<deck><slide><p>Legacy API</p></slide></deck>"
Path("compat.html").write_text(source, encoding="utf8")
assert isinstance(pl.build_str(source), bytes)
assert len(pl.render_svgs(source)) == 1
assert isinstance(pl.lint_file("compat.html"), list)
assert isinstance(pl.build_file("compat.html", "compat.pptx"), list)
assert Path("compat.pptx").read_bytes().startswith(b"PK")
custom = pl.Presentation("Styled", theme="default", stylesheet="h1 {color:#145967;}")
custom.add_slide("one").add_title("first", "Styled")
assert b"145967" in ZipFile(BytesIO(custom.pptx_bytes())).read("ppt/slides/slide1.xml")
sentinel = Path("protected.pptx")
sentinel.write_bytes(b"previous package")
Path("malformed.html").write_text(
    "<deck><slide><img src='absent.png'/></slide></deck>", encoding="utf8"
)
try:
    pl.build_file("malformed.html", str(sentinel), strict=True, security="untrusted")
except ValueError:
    assert sentinel.read_bytes() == b"previous package"
else:
    raise AssertionError("Strict legacy build accepted a missing asset")
print(
    "Python wheel passed builder, immutable export, diagnostics, type hints and all four legacy operations"
)
