"""Regenerate the derived data files of the chapter 8 examples.

Standard library only. Run from anywhere:

    python3 -I examples/guide/08-integration/make-data.py

With no arguments the script downloads the five Our World in Data CSV files into a new temporary
directory. Pass local copies instead with --solar, --wind, --solar-share, --wind-share and --ev.
The decks themselves never download anything. Sources and licences are in SOURCES.md.

Writes:
    multifile/data/electricity.csv   world solar and wind generation and shares, 2015-2025
    solar-leaders.csv                the ten largest solar producers of 2025, read by python-api.py
    extensions/metrics.json          world and regional electric car sales, read by the extension deck

and checks that the figures typed into wasm-status.html match the IEA data.
"""

import argparse
import csv
import json
import re
import tempfile
import urllib.request
from pathlib import Path

HERE = Path(__file__).resolve().parent
GRAPHER = "https://ourworldindata.org/grapher/"
QUERY = "v=1&csvType=full&useColumnShortNames=true"
ELECTRICITY = GRAPHER + "electricity-mix.csv?frequency=annual&metric={metric}&source={source}&" + QUERY
URLS = {
    "solar": ELECTRICITY.format(metric="generation", source="solar"),
    "wind": ELECTRICITY.format(metric="generation", source="wind"),
    "solar_share": ELECTRICITY.format(metric="share_of_generation", source="solar"),
    "wind_share": ELECTRICITY.format(metric="share_of_generation", source="wind"),
    "ev": GRAPHER + "electric-car-sales.csv?" + QUERY,
}
COLUMNS = {
    "solar": "solar_generation__twh",
    "wind": "wind_generation__twh",
    "solar_share": "solar_share_of_electricity__pct",
    "wind_share": "wind_share_of_electricity__pct",
    "ev": "ev_sales",
}
TREND_YEARS = range(2015, 2026)
EV_YEARS = range(2020, 2026)
EV_REGIONS = ["China", "Europe", "United States"]


def download(name: str) -> Path:
    folder = Path(tempfile.mkdtemp(prefix=f"owid-{name}-"))
    path = folder / "data.csv"
    request = urllib.request.Request(URLS[name], headers={"User-Agent": "data-fetch/1.0"})
    with urllib.request.urlopen(request, timeout=60) as response:
        path.write_bytes(response.read())
    return path


def load(path: Path, name: str) -> dict:
    """Map (entity, year) to the value, and keep each entity's code."""
    column = COLUMNS[name]
    values, codes = {}, {}
    with path.open(newline="", encoding="utf-8") as handle:
        for row in csv.DictReader(handle):
            if row.get(column, "") == "":
                continue
            values[(row["entity"], int(row["year"]))] = float(row[column])
            codes[row["entity"]] = row["code"]
    if not values:
        raise SystemExit(f"{path}: no {column} column")
    return {"values": values, "codes": codes}


def world(data: dict, year: int) -> float:
    return data["values"][("World", year)]


def write_electricity(solar, wind, solar_share, wind_share) -> None:
    rows = [["year", "solar_twh", "wind_twh", "solar_share_pct", "wind_share_pct"]]
    for year in TREND_YEARS:
        rows.append([
            year,
            f"{world(solar, year):.1f}",
            f"{world(wind, year):.1f}",
            f"{world(solar_share, year):.3f}",
            f"{world(wind_share, year):.3f}",
        ])
    write_csv(HERE / "multifile" / "data" / "electricity.csv", rows)


def write_solar_leaders(solar, solar_share) -> None:
    # Countries carry a three-letter ISO code. Regions and income groups have none, or an OWID_ code.
    countries = [
        (entity, value)
        for (entity, year), value in solar["values"].items()
        if year == 2025 and len(solar["codes"][entity]) == 3
    ]
    countries.sort(key=lambda item: -item[1])
    rows = [["country", "solar_twh", "solar_share_pct"]]
    for entity, value in countries[:10]:
        rows.append([entity, f"{value:.1f}", f"{solar_share['values'][(entity, 2025)]:.1f}"])
    write_csv(HERE / "solar-leaders.csv", rows)


def write_ev_metrics(ev) -> dict:
    sales = ev["values"]
    metrics = {
        "unit": "new electric cars sold, battery-electric and plug-in hybrid",
        "source": "IEA, Global EV Outlook 2026, via Our World in Data",
        "years": [str(year) for year in EV_YEARS],
        "world": [round(sales[("World", year)]) for year in EV_YEARS],
        "regions": [
            {"name": name, "sales": [round(sales[(name, year)]) for year in EV_YEARS]}
            for name in EV_REGIONS
        ],
    }
    path = HERE / "extensions" / "metrics.json"
    text = json.dumps(metrics, indent=2)
    # Keep each list of numbers or years on one line.
    text = re.sub(r"\[\s+([^\[\]{}]+?)\s+\]", lambda m: "[" + re.sub(r",\s+", ", ", m.group(1)) + "]", text)
    path.write_text(text + "\n", encoding="utf-8")
    print(f"wrote {path.relative_to(HERE)}")
    return metrics


def check_wasm_deck(metrics: dict) -> None:
    """wasm-status.html has no script engine, so its 2025 figures are typed in. Check them."""
    world = metrics["world"][-1]
    sales = {region["name"]: region["sales"][-1] for region in metrics["regions"]}
    sales["Rest of the world"] = world - sum(sales.values())
    # A bar chart draws its first category at the bottom, so list the smallest first.
    order = sorted(sales, key=sales.get)
    share = {name: round(100 * value / world) for name, value in sales.items()}
    expected = [
        f'categories="{", ".join(order)}"',
        f'values="{", ".join(f"{sales[name] / 1e6:.2f}" for name in order)}"',
        f"China bought {share['China']}% of",
        f">{share['China']}%<",
        f">{share['Europe']}%<",
        f">{100 - share['China'] - share['Europe']}%<",
    ]
    html = (HERE / "wasm-status.html").read_text(encoding="utf-8")
    missing = [snippet for snippet in expected if snippet not in html]
    if missing:
        raise SystemExit(f"wasm-status.html does not match the data: {missing}")
    print("checked wasm-status.html")


def write_csv(path: Path, rows: list) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    with path.open("w", newline="", encoding="utf-8") as handle:
        csv.writer(handle, lineterminator="\n").writerows(rows)
    print(f"wrote {path.relative_to(HERE)}")


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    for name in URLS:
        parser.add_argument("--" + name.replace("_", "-"), type=Path, help=f"local copy of {URLS[name]}")
    args = parser.parse_args()
    data = {name: load(getattr(args, name) or download(name), name) for name in URLS}
    write_electricity(data["solar"], data["wind"], data["solar_share"], data["wind_share"])
    write_solar_leaders(data["solar"], data["solar_share"])
    check_wasm_deck(write_ev_metrics(data["ev"]))


if __name__ == "__main__":
    main()
