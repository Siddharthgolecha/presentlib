"""Inspect actual editable objects in both migration exports."""
from pathlib import Path
from zipfile import ZipFile
from xml.etree import ElementTree as ET
import re

def check_pair(engine, case, count):
    path = Path(f"{engine}-{case}-{count}.pptx")
    with ZipFile(path) as archive:
        slides = [ET.fromstring(archive.read(f"ppt/slides/slide{i+1}.xml")) for i in range(count)]
        assert len([p for p in archive.namelist() if re.fullmatch(r"ppt/slides/slide\d+\.xml",p)]) == count
        for slide in slides:
            labels = [item.text for item in slide.findall(".//{*}t")]
            if case == "basic":
                runs = {r.findtext("{*}t"):r.find("{*}rPr") for r in slide.findall(".//{*}r")}
                assert runs["Plan "].get("b") == "1"
                assert runs["versus actual"].get("i") == "1"
                assert slide.find(".//{*}pic") is not None
            elif case == "technical":
                if engine == "native":
                    for tag in ("oMath", "relIds", "timing", "transition"):
                        assert slide.find(".//{*}"+tag) is not None, tag
                    assert "ppt/diagrams/data1.xml" in archive.namelist()
                else:
                    assert {"Review","Approve","E = mc²"} <= set(labels)
            elif case == "corporate":
                assert "Quarterly review" in labels
                group = "ppt/slideLayouts/" if engine == "pptxgenjs" else "ppt/slides/"
                assert any(b"173e43" in archive.read(name).lower() for name in archive.namelist()
                           if name.startswith(group) and name.endswith(".xml"))
            elif case in ("data","responsive"):
                assert slide.find(".//{*}chart") is not None
                assert slide.find(".//{*}tbl") is not None
            else:
                assert slide.find(".//{*}tbl") is not None
        if case == "pagination":
            cities = [row.findtext(".//{*}t") for slide in slides for row in slide.findall(".//{*}tr")[1:]]
            assert len(cities) == 12 and cities[0] == "Paris, France" and cities[-1] == "Oslo", cities
        print(path, "verified")


if __name__ == "__main__":
    import sys
    if "--pairs" in sys.argv:
        for engine in ("native", "pptxgenjs"):
            for case, count in (("basic",2), ("data",2), ("responsive",2), ("technical",1),
                                ("corporate",2), ("pagination",3), ("overflow",1)):
                check_pair(engine, case, count)
    else:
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
