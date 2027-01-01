"""Benchmark equivalent title/body decks in fresh processes; emit JSON per trial."""

import argparse
import json
import platform
from io import BytesIO
from pathlib import Path
from tempfile import TemporaryDirectory
from time import perf_counter


def measure(backend: str, count: int) -> None:
    start = perf_counter()
    if backend in ("presentlib", "presentlib-batch"):
        from presentlib import Presentation, Slide, Text
    elif backend == "phase21":
        from presentlib_rs import Presentation
    else:
        from pptx import Presentation

    imported = perf_counter()
    deck = (
        Presentation()
        if backend == "python-pptx"
        else Presentation("Quarterly results")
    )
    specs = []
    for index in range(count):
        title, body = (
            f"Regional results {index + 1}",
            "Revenue increased 12% this quarter.",
        )
        if backend == "presentlib":
            deck.slides.append(Slide(Text(title, heading=True), Text(body)))
        elif backend == "presentlib-batch":
            specs.append(Slide(Text(title, heading=True), Text(body)))
        elif backend == "phase21":
            slide = deck.add_slide(f"slide-{index}")
            slide.add_title(f"title-{index}", title)
            slide.add_text(f"body-{index}", body)
        else:
            slide = deck.slides.add_slide(deck.slide_layouts[1])
            slide.shapes.title.text = title
            slide.placeholders[1].text = body
    if backend == "presentlib-batch":
        deck.slides.extend(specs)
    built = perf_counter()

    def export() -> bytes:
        if backend in ("presentlib", "presentlib-batch"):
            package = deck.compile().pptx
            assert package is not None
            return package
        if backend == "phase21":
            return deck.pptx_bytes()
        stream = BytesIO()
        deck.save(stream)
        return stream.getvalue()

    payload = export()
    exported = perf_counter()
    with TemporaryDirectory() as temp:
        saving = perf_counter()
        (Path(temp) / "deck.pptx").write_bytes(payload)
        saved = perf_counter()
    warm = []
    for _ in range(5):
        before = perf_counter()
        export()
        warm.append(round((perf_counter() - before) * 1000, 3))
    try:
        import resource

        peak_rss = resource.getrusage(resource.RUSAGE_SELF).ru_maxrss
    except ImportError:
        peak_rss = None
    times = [imported - start, built - imported, exported - built, saved - saving]
    print(
        json.dumps(
            dict(
                backend=backend,
                slides=count,
                machine=platform.machine(),
                system=platform.system(),
                python=platform.python_version(),
                bytes=len(payload),
                peak_rss=peak_rss,
                peak_rss_unit={"Darwin": "bytes", "Linux": "KiB"}.get(
                    platform.system()
                ),
                warm_export_ms=warm,
                **dict(
                    zip(
                        ("import_ms", "construct_ms", "export_ms", "save_ms"),
                        (round(value * 1000, 3) for value in times),
                    )
                ),
            )
        )
    )


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "backend", choices=("presentlib", "presentlib-batch", "phase21", "python-pptx")
    )
    parser.add_argument("slides", type=int, choices=(1, 10, 50))
    args = parser.parse_args()
    measure(args.backend, args.slides)
