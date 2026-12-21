#!/usr/bin/env python3
"""Regenerate data/access.csv from World Bank indicators re-published by Our World in Data.

    python3 examples/guide/02-layout-and-styling/fetch_data.py

Standard library only. It downloads four grapher CSVs (World Development Indicators, CC BY 4.0),
keeps the World and the seven World Bank regions for 2000 onwards, and writes one wide CSV with a
column per indicator. The deck reads only that file, so builds stay offline. See SOURCES.md.
"""
import csv
import io
import pathlib
import urllib.request

HERE = pathlib.Path(__file__).resolve().parent
OUT = HERE / "data" / "access.csv"
URL = "https://ourworldindata.org/grapher/{}.csv?v=1&csvType=full&useColumnShortNames=true"
HEADERS = {"User-Agent": "Mozilla/5.0 (compatible; data-fetch)"}

# grapher slug -> {column in the grapher CSV: column in access.csv}
INDICATORS = {
    "share-of-the-population-with-access-to-electricity": {"eg_elc_accs_zs": "electricity"},
    "access-to-electricity-urban-vs-rural": {"eg_elc_accs_ur_zs": "electricity_urban",
                                             "eg_elc_accs_ru_zs": "electricity_rural"},
    "number-of-people-with-and-without-electricity-access": {"eg_elc_accs_zs_without_number": "without_electricity"},
    "share-of-individuals-using-the-internet": {"it_net_user_zs": "internet"},
}
ENTITIES = [
    "World",
    "East Asia and Pacific (WB)",
    "Europe and Central Asia (WB)",
    "Latin America and Caribbean (WB)",
    "Middle East, North Africa, Afghanistan and Pakistan (WB)",
    "North America (WB)",
    "South Asia (WB)",
    "Sub-Saharan Africa (WB)",
]
FIRST_YEAR = 2000


def fetch(slug):
    request = urllib.request.Request(URL.format(slug), headers=HEADERS)
    with urllib.request.urlopen(request, timeout=60) as response:
        return list(csv.DictReader(io.StringIO(response.read().decode("utf-8"))))


def main():
    table = {}  # (entity, year) -> row
    columns = []
    for slug, mapping in INDICATORS.items():
        rows = fetch(slug)
        for source, target in mapping.items():
            if rows and source not in rows[0]:
                raise SystemExit(f"{slug}: column {source} is missing")
            columns.append(target)
        for row in rows:
            year = int(row["year"])
            if row["entity"] not in ENTITIES or year < FIRST_YEAR:
                continue
            out = table.setdefault((row["entity"], year), {"entity": row["entity"], "year": year})
            for source, target in mapping.items():
                if row[source] != "":
                    # People are whole numbers; shares keep two decimals, finer than any slide shows.
                    value = float(row[source])
                    out[target] = str(round(value)) if target == "without_electricity" else f"{value:.2f}"
    missing = [e for e in ENTITIES if not any(k[0] == e for k in table)]
    if missing:
        raise SystemExit(f"entities not found: {missing}")
    OUT.parent.mkdir(exist_ok=True)
    with OUT.open("w", newline="", encoding="utf-8") as f:
        writer = csv.DictWriter(f, fieldnames=["entity", "year"] + columns, restval="", lineterminator="\n")
        writer.writeheader()
        for key in sorted(table, key=lambda k: (ENTITIES.index(k[0]), k[1])):
            writer.writerow(table[key])
    print(f"wrote {OUT.name}: {len(table)} rows, {OUT.stat().st_size} bytes")


if __name__ == "__main__":
    main()
