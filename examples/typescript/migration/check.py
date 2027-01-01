"""Inspect actual editable objects in both migration exports."""
from pathlib import Path
from zipfile import ZipFile
from xml.etree import ElementTree as ET
import re

for engine in ("native", "pptxgenjs"):
    for case in ("data", "basic"):
        for count in (1, 10, 50):
            path = Path(f"{engine}-{case}-{count}.pptx")
            with ZipFile(path) as deck:
                names = deck.namelist()
                def parts(pattern):
                    return [name for name in names if re.fullmatch(pattern, name)]
                slides = parts(r"ppt/slides/slide[0-9]+\.xml")
                assert len(slides) == count, path
                assert len(parts(r"ppt/notesSlides/notesSlide[0-9]+\.xml")) == count
                for name in slides:
                    root = ET.fromstring(deck.read(name))
                    assert root.find(".//{*}sp") is not None
                    expected = "tbl" if case == "data" else "pic"
                    assert root.find(".//{*}" + expected) is not None
                if case == "data":
                    charts = parts(r"ppt/charts/chart[0-9]+\.xml")
                    assert len(charts) == count
                    assert len(parts(r"ppt/embeddings/.*\.xlsx")) == count
                    for name in charts:
                        chart = ET.fromstring(deck.read(name))
                        series = chart.findall(".//{*}ser")
                        assert len(series) == 2
                        for i, item in enumerate(series):
                            assert item.find(".//{*}tx//{*}v").text == ("Plan","Actual")[i]
                            assert item.find(".//{*}cat//{*}v").text == "Paris, France"
                            assert float(item.find(".//{*}val//{*}v").text) == 10+i
                print(path, len(slides))
