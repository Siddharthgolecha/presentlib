"""Warm in-process PPTX export including JSON decoding and session setup."""
import json
from pathlib import Path
from statistics import median
from time import perf_counter

from presentlib_rs import build_document, build_str, render_svgs, export_project, preview_project

source = json.loads(Path(__file__).with_name("results.json").read_text())
for count in (1, 10, 50):
    slides = []
    for index in range(count):
        slide = json.loads(json.dumps(source["slides"][0]))
        pending = [slide]
        while pending:
            element = pending.pop()
            element["id"] += f"_{index}"
            pending.extend(element.get("children", []))
        slides.append(slide)
    payload = json.dumps(dict(source, slides=slides))
    markup = '<deck size="16:9" title="Quarterly results">' + "".join(
        f'<slide id="overview_{i}" name="overview_{i}" transition="fade">'
        f'<h1 id="heading_{i}">Quarterly results</h1>'
        f'<row id="metrics_{i}" gap="16pt">'
        f'<p id="revenue_{i}" flex="1">Revenue grew by 12%</p>'
        f'<p id="margin_{i}" flex="1">Operating margin increased</p>'
        '</row><notes>Review both metrics.</notes></slide>'
        for i in range(count)
    ) + "</deck>"
    project = json.dumps({"entry": "deck.html", "files": {"deck.html": markup}})
    for name, function, value in (
        ("legacy-pptx", build_str, markup),
        ("project-pptx", export_project, project),
        ("legacy-svg", render_svgs, markup),
        ("project-svg", preview_project, project),
        ("document-pptx", build_document, payload),
    ):
        start = perf_counter()
        output = function(value)
        first = (perf_counter() - start) * 1000
        samples = []
        for _ in range(5):
            start = perf_counter()
            output = function(value)
            samples.append((perf_counter() - start) * 1000)
        size = sum(len(svg.encode()) for svg in output) if isinstance(output, list) else len(output)
        print(count, name, size, round(first, 2), round(median(samples), 2), round(max(samples), 2))
