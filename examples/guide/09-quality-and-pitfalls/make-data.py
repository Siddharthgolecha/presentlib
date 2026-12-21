"""Regenerate the temperature data of the chapter 9 examples and check the decks against it.

Standard library only. Run from anywhere:

    python3 -I examples/guide/09-quality-and-pitfalls/make-data.py

With no argument the script downloads the Our World in Data CSV into a new temporary directory.
Pass a local copy instead with --hadcrut5. The decks never download anything. Sources and licences
are in SOURCES.md.

Writes temperature.csv (the world series, 1850 to 2025). The decks type their figures in, so that
the chapter can quote plain markup; the script checks every figure in them against the data.
"""

import argparse
import csv
import tempfile
import urllib.request
from pathlib import Path

HERE = Path(__file__).resolve().parent
URL = (
    "https://ourworldindata.org/grapher/temperature-anomaly.csv"
    "?v=1&csvType=full&useColumnShortNames=true"
)
COLUMN = "near_surface_temperature_anomaly"
LAST_YEAR = 2025  # the 2026 value covers part of the year
DECKS = ["accessibility.html", "broken.html", "fixed.html", "timing-and-wraps.html"]


def download() -> Path:
    path = Path(tempfile.mkdtemp(prefix="owid-hadcrut5-")) / "data.csv"
    request = urllib.request.Request(URL, headers={"User-Agent": "data-fetch/1.0"})
    with urllib.request.urlopen(request, timeout=60) as response:
        path.write_bytes(response.read())
    return path


def load(path: Path) -> dict:
    years = {}
    with path.open(newline="", encoding="utf-8") as handle:
        for row in csv.DictReader(handle):
            if row["entity"] == "World" and int(row["year"]) <= LAST_YEAR:
                years[int(row["year"])] = float(row[COLUMN])
    if sorted(years) != list(range(1850, LAST_YEAR + 1)):
        raise SystemExit(f"{path}: expected World values for 1850 to {LAST_YEAR}")
    return years


def figures(years: dict) -> dict:
    decades = {}
    for year, value in years.items():
        decades.setdefault(year // 10 * 10, []).append(value)
    means = {start: sum(values) / len(values) for start, values in decades.items()}
    label = lambda start: "2020–25" if start == 2020 else f"{start}s"
    two = lambda value: f"{value:.2f}"
    ranked = sorted(years, key=lambda year: -years[year])
    # The claims the decks make in words.
    if set(ranked[:11]) != set(range(2015, 2026)):
        raise SystemExit("the 11 warmest years are no longer 2015 to 2025")
    if any(means[start] <= means[start - 10] for start in range(1970, 2030, 10)):
        raise SystemExit("a decade since the 1960s was not warmer than the one before")
    if min(year for year in years if years[year] > 1.0) != 2010:
        raise SystemExit("2010 is no longer the first year above 1 °C")
    if [year for year in years if years[year] > 1.5] != [2024]:
        raise SystemExit("2024 is no longer the only year above 1.5 °C")
    if min(year for year in years if years[year] > 1.4) != 2023:
        raise SystemExit("2023 is no longer the first year above 1.4 °C")
    recent = range(1950, 2030, 10)
    rank_tiles = "".join(
        f'<column class="rank"><p class="label">{place}</p><p><b>{year}</b></p>'
        f'<p class="label">{two(years[year])}</p></column>\n      '
        for place, year in enumerate(ranked[:11], start=1)
    ).rstrip()
    return {
        "all decades": 'categories="' + ", ".join(label(s) for s in sorted(means)) + '"',
        "all decade values": 'values="' + ", ".join(two(means[s]) for s in sorted(means)) + '"',
        "recent decades": 'categories="' + ", ".join(label(s) for s in recent) + '"',
        "recent decade values": 'values="' + ", ".join(two(means[s]) for s in recent) + '"',
        "2010 to 2025": 'values="' + ", ".join(two(years[y]) for y in range(2010, 2026)) + '"',
        "top three": [f'{two(years[y])}&nbsp;°C' for y in (2024, 2023, 2025)],
        "gaps": [
            f"{two(years[2024] - years[2023])}&nbsp;°C warmer than 2023",
            f"{two(years[2024] - years[2025])}&nbsp;°C cooler than 2024",
            f"{two(means[2020] - means[2010])}&nbsp;°C more than the 2010s",
        ],
        "ranked tiles": rank_tiles,
    }


def check(found: dict) -> None:
    expected = {
        "accessibility.html": ["all decades", "all decade values"],
        "broken.html": ["recent decades", "recent decade values", "2010 to 2025", "top three", "ranked tiles"],
        "fixed.html": ["recent decades", "recent decade values", "2010 to 2025", "top three", "ranked tiles"],
        "timing-and-wraps.html": ["recent decades", "recent decade values", "top three", "ranked tiles"],
    }
    gaps = {"broken.html", "fixed.html"}
    for deck in DECKS:
        html = (HERE / deck).read_text(encoding="utf-8")
        snippets = []
        for key in expected[deck]:
            value = found[key]
            snippets.extend(value if isinstance(value, list) else [value])
        if deck in gaps:
            snippets.extend(found["gaps"])
        missing = [snippet for snippet in snippets if snippet not in html]
        if missing:
            raise SystemExit(f"{deck} does not match the data: {missing}")
        print(f"checked {deck}")


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    parser.add_argument("--hadcrut5", type=Path, help=f"local copy of {URL}")
    args = parser.parse_args()
    years = load(args.hadcrut5 or download())
    with (HERE / "temperature.csv").open("w", newline="", encoding="utf-8") as handle:
        writer = csv.writer(handle, lineterminator="\n")
        writer.writerow(["year", "anomaly_c"])
        writer.writerows([year, f"{value:.3f}"] for year, value in sorted(years.items()))
    print("wrote temperature.csv")
    check(figures(years))


if __name__ == "__main__":
    main()
