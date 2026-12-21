#!/usr/bin/env python3
"""Regenerate internet-use.csv and regions.json from World Bank data published by Our World in Data.

    python3 -I fetch_data.py

Uses only the standard library. The downloads are parsed in memory and never written to disk; the
script writes the two derived files next to itself. The deck reads those files, so building it
stays offline. See SOURCES.md for the datasets, licences and what is derived.
"""

import csv
import datetime
import io
import json
import pathlib
import urllib.request

HERE = pathlib.Path(__file__).resolve().parent
GRAPHER = "https://ourworldindata.org/grapher/"
QUERY = "?v=1&csvType=full&useColumnShortNames=true"
USER_AGENT = "Mozilla/5.0 (compatible; data-fetch/1.0)"

FIRST, LATEST = 2005, 2024  # 2005 is the first year of internet data for every World Bank region.

# Our World in Data grapher slug, column short name and the World Development Indicators code.
INDICATORS = {
    "internet": ("share-of-individuals-using-the-internet", "it_net_user_zs", "IT.NET.USER.ZS"),
    "electricity": ("share-of-the-population-with-access-to-electricity", "eg_elc_accs_zs", "EG.ELC.ACCS.ZS"),
    "gdpPerCapita": ("gdp-per-capita-worldbank", "ny_gdp_pcap_pp_kd", "NY.GDP.PCAP.PP.KD"),
}

# The seven World Bank regions, as Our World in Data names them, with the short names the slides use.
REGIONS = {
    "East Asia and Pacific (WB)": "East Asia & Pacific",
    "Europe and Central Asia (WB)": "Europe & Central Asia",
    "Latin America and Caribbean (WB)": "Latin America & Caribbean",
    "Middle East, North Africa, Afghanistan and Pakistan (WB)": "MENAAP",
    "North America (WB)": "North America",
    "South Asia (WB)": "South Asia",
    "Sub-Saharan Africa (WB)": "Sub-Saharan Africa",
}
WORLD = "World"


def fetch(url):
    request = urllib.request.Request(url, headers={"User-Agent": USER_AGENT})
    with urllib.request.urlopen(request, timeout=60) as response:
        return response.read().decode("utf-8")


def load(slug, column):
    """Return {entity: {year: value}} for the World Bank regions and the world, and the metadata."""
    rows = csv.DictReader(io.StringIO(fetch(GRAPHER + slug + ".csv" + QUERY)))
    values = {}
    for row in rows:
        entity = row["entity"]
        if (entity in REGIONS or entity == WORLD) and row[column] != "":
            values.setdefault(entity, {})[int(row["year"])] = float(row[column])
    meta = json.loads(fetch(GRAPHER + slug + ".metadata.json" + QUERY))
    return values, meta["columns"][column]


def pick(values, entity, year, digits):
    try:
        value = round(values[entity][year], digits)
    except KeyError:
        raise SystemExit(f"{entity} has no value for {year}") from None
    return int(value) if digits == 0 else value


def main():
    data, sources = {}, []
    for key, (slug, column, code) in INDICATORS.items():
        values, meta = load(slug, column)
        data[key] = values
        sources.append({
            "indicator": key,
            "code": code,
            "title": meta["titleShort"],
            "unit": meta["unit"],
            "citation": meta["citationShort"],
            "url": GRAPHER + slug,
            "licence": "CC BY 4.0",
        })

    entities = list(REGIONS) + [WORLD]
    years = range(FIRST, LATEST + 1)

    # Long format, one row per region and year: what loadCSV reads.
    with open(HERE / "internet-use.csv", "w", encoding="utf-8", newline="") as f:
        out = csv.writer(f, lineterminator="\n")
        out.writerow(["region", "year", "share"])
        for entity in entities:
            name = entity.removesuffix(" (WB)")
            for year in years:
                out.writerow([name, year, pick(data["internet"], entity, year, 1)])

    # One record per region with the two context indicators: what loadJSON reads.
    def record(entity):
        return {
            "name": entity.removesuffix(" (WB)"),
            "short": REGIONS.get(entity, entity),
            "electricity": [pick(data["electricity"], entity, y, 1) for y in (FIRST, LATEST)],
            "gdpPerCapita": [pick(data["gdpPerCapita"], entity, y, 0) for y in (FIRST, LATEST)],
        }

    profile = {
        "retrieved": datetime.date.today().isoformat(),
        "years": [FIRST, LATEST],
        "sources": sources,
        "regions": [record(e) for e in REGIONS],
        "world": record(WORLD),
    }
    with open(HERE / "regions.json", "w", encoding="utf-8") as f:
        json.dump(profile, f, indent=2, ensure_ascii=False)
        f.write("\n")
    print(f"wrote internet-use.csv ({len(entities) * len(years)} rows) and regions.json")


if __name__ == "__main__":
    main()
