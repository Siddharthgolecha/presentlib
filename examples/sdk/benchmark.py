"""First and repeated in-process PPTX export including JSON decoding and session setup."""

import json
from pathlib import Path
from statistics import median
from time import perf_counter

import os
import platform
import subprocess
import sys


def peak_bytes():
    if os.name == "nt":
        import ctypes as c

        # PROCESS_MEMORY_COUNTERS stores PeakWorkingSetSize after two DWORDs.
        class Counters(c.Structure):
            _fields_ = [
                ("size", c.c_ulong),
                ("faults", c.c_ulong),
                ("peak", c.c_size_t),
                ("other", c.c_size_t * 7),
            ]

        counters = Counters()
        counters.size = c.sizeof(counters)
        if c.windll.psapi.GetProcessMemoryInfo(
            c.c_void_p(-1), c.byref(counters), counters.size
        ):
            return counters.peak
        return None
    import resource

    return resource.getrusage(resource.RUSAGE_SELF).ru_maxrss * (
        1 if sys.platform == "darwin" else 1024
    )


if len(sys.argv) == 1:
    print(
        "os",
        platform.platform(),
        "CPU",
        platform.processor(),
        "Python",
        platform.python_version(),
        flush=True,
    )
    print(
        "slides method bytes first_ms warm_median_ms warm_max_ms peak_process_bytes import_ms",
        flush=True,
    )
    for count in (1, 10, 50):
        for operation in (
            "legacy-pptx",
            "project-pptx",
            "legacy-svg",
            "project-svg",
            "document-pptx",
        ):
            subprocess.run(
                [sys.executable, "-I", __file__, str(count), operation], check=True
            )
    sys.exit(0)

import_start = perf_counter()
from presentlib_rs import (  # noqa: E402 - measure native module import separately
    build_document,
    build_str,
    render_svgs,
    export_project,
    preview_project,
)

import_ms = round((perf_counter() - import_start) * 1000, 2)
source = json.loads(Path(__file__).with_name("results.json").read_text())
for count in (int(sys.argv[1]),):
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
    markup = (
        '<deck size="16:9" title="Quarterly results">'
        + "".join(
            f'<slide id="overview_{i}" name="overview_{i}" transition="fade">'
            f'<h1 id="heading_{i}">Quarterly results</h1>'
            f'<row id="metrics_{i}" gap="16pt">'
            f'<p id="revenue_{i}" flex="1">Revenue grew by 12%</p>'
            f'<p id="margin_{i}" flex="1">Operating margin increased</p>'
            "</row><notes>Review both metrics.</notes></slide>"
            for i in range(count)
        )
        + "</deck>"
    )
    project = json.dumps({"entry": "deck.html", "files": {"deck.html": markup}})
    for name, function, value in (
        ("legacy-pptx", build_str, markup),
        ("project-pptx", export_project, project),
        ("legacy-svg", render_svgs, markup),
        ("project-svg", preview_project, project),
        ("document-pptx", build_document, payload),
    ):
        if name != sys.argv[2]:
            continue
        start = perf_counter()
        output = function(value)
        first = (perf_counter() - start) * 1000
        samples = []
        for _ in range(5):
            start = perf_counter()
            output = function(value)
            samples.append((perf_counter() - start) * 1000)
        size = (
            sum(len(svg.encode()) for svg in output)
            if isinstance(output, list)
            else len(output)
        )
        print(
            count,
            name,
            size,
            round(first, 2),
            round(median(samples), 2),
            round(max(samples), 2),
            peak_bytes(),
            import_ms,
            flush=True,
        )
