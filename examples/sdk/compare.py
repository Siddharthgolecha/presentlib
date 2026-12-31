"""Compare package contents while ignoring archive timestamps."""

import sys
from zipfile import ZipFile

with ZipFile(sys.argv[1]) as first, ZipFile(sys.argv[2]) as second:
    assert first.testzip() is None and second.testzip() is None
    assert sorted(first.namelist()) == sorted(second.namelist())
    for part in first.namelist():
        assert first.read(part) == second.read(part), part
    assert b"Revenue grew" in first.read("ppt/slides/slide1.xml")
    slide = first.read("ppt/slides/slide2.xml")
    assert b"<a:tbl>" in slide and b"<c:chart" in slide
    print(f"{len(first.namelist())} matching package parts")
