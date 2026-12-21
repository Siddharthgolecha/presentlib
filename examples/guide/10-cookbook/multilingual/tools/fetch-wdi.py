"""Rebuild data/wdi.json from the World Bank's World Development Indicators (WDI).

Usage, from the recipe folder:

    python3 -I tools/fetch-wdi.py data/wdi.json [--api v2|data360] [--cache DIR]

Standard library only. The deck reads data/wdi.json and never downloads anything. The data is
licensed CC BY 4.0 (see SOURCES.md) and the APIs need no key.

  --api v2       the indicators API at api.worldbank.org/v2 (the default)
  --api data360  the same WDI values from data360api.worldbank.org, for when the v2 indicator
                 service is down; it returned HTTP 502 for most of 19 December 2026
  --cache DIR    keep every response in DIR, an empty folder of its own, to resume a broken run

Region membership, the WDI update date and each indicator's licence always come from
api.worldbank.org/v2. The script stops if any indicator's metadata gives a licence other than
CC BY-4.0.

What it keeps:
  - the World and the seven World Bank regions, every year from 1990 to the latest year that all
    seven indicators report for all eight of them;
  - every economy's under-5 mortality rate in 2000, 2015 and that latest year, with its region.
The deck derives every figure on its slides from these numbers and checks that they reconcile.
"""

import argparse
import hashlib
import json
import os
import sys
import time
import urllib.parse
import urllib.request
from concurrent.futures import ThreadPoolExecutor

V2 = "https://api.worldbank.org/v2"
DATA360 = "https://data360api.worldbank.org/data360/data"
HEADERS = {"User-Agent": "Mozilla/5.0 (compatible; example-data-fetch)"}
FIRST = 1990
WORLD = "WLD"
REGIONS = ["EAS", "ECS", "LCN", "MEA", "NAC", "SAS", "SSF"]
INDICATORS = {
    "u5": "SH.DYN.MORT",        # under-5 mortality rate, per 1,000 live births
    "nmr": "SH.DYN.NMRT",       # neonatal mortality rate, per 1,000 live births
    "u5Deaths": "SH.DTH.MORT",  # number of under-5 deaths
    "nDeaths": "SH.DTH.NMRT",   # number of neonatal deaths
    "cbr": "SP.DYN.CBRT.IN",    # crude birth rate, per 1,000 people
    "pop": "SP.POP.TOTL",       # population, total
    "le": "SP.DYN.LE00.IN",     # life expectancy at birth, years
}
DIGITS = {"u5": 1, "nmr": 1, "u5Deaths": 0, "nDeaths": 0, "cbr": 3, "pop": 0, "le": 2}
COUNTRY_YEARS = [2000, 2015]  # plus the latest year


def get(url, cache, tries=12):
    """Parsed JSON from a URL, retried, and kept in the cache folder when there is one."""
    keep = cache and os.path.join(cache, hashlib.sha256(url.encode()).hexdigest()[:20] + ".json")
    if keep and os.path.exists(keep):
        with open(keep, encoding="utf-8") as handle:
            return json.load(handle)
    for attempt in range(tries):
        try:
            with urllib.request.urlopen(urllib.request.Request(url, headers=HEADERS), timeout=90) as res:
                body = json.loads(res.read().decode("utf-8"))
            break
        except Exception as err:  # noqa: BLE001 - network errors of every kind are retried
            if attempt == tries - 1:
                raise
            print(f"  retrying ({err})", file=sys.stderr)
            time.sleep(min(60, 5 * (attempt + 1)))
    if keep:
        with open(keep, "w", encoding="utf-8") as handle:
            json.dump(body, handle)
    return body


def v2_pages(path, cache):
    """Every row of a paged v2 query."""
    url = f"{V2}/{path}{'&' if '?' in path else '?'}format=json&per_page=1000"
    body = get(url, cache)
    if not isinstance(body, list) or len(body) < 2 or body[1] is None:
        raise ValueError(f"unexpected response from {url}: {str(body)[:200]}")
    meta, rows = body
    for page in range(2, int(meta["pages"]) + 1):
        rows = rows + get(f"{url}&page={page}", cache)[1]
    if len(rows) != int(meta["total"]):
        raise ValueError(f"{url}: expected {meta['total']} rows, got {len(rows)}")
    return rows


def values_v2(code, indicator, years, cache):
    """{economy: {year: value}} for one economy (or "all") from the v2 API."""
    print(f"fetching {indicator} for {code} (v2)", file=sys.stderr)
    out = {}
    for row in v2_pages(f"country/{code}/indicator/{indicator}?date={years[0]}:{years[1]}", cache):
        if row["value"] is not None:
            out.setdefault(row["countryiso3code"] or row["country"]["id"], {})[int(row["date"])] = float(row["value"])
    return out


def values_data360(code, indicator, years, cache):
    """The same, from the Data360 API, which names indicators WB_WDI_<code with underscores>."""
    print(f"fetching {indicator} for {code} (Data360)", file=sys.stderr)
    query = {"DATABASE_ID": "WB_WDI", "INDICATOR": "WB_WDI_" + indicator.replace(".", "_")}
    if code != "all":
        query["REF_AREA"] = code
    if years[0] == years[1]:
        query["TIME_PERIOD"] = years[0]
    out, skip = {}, 0
    while True:
        body = get(f"{DATA360}?{urllib.parse.urlencode({**query, 'skip': skip})}", cache)
        rows = body["value"]
        for row in rows:
            year = int(row["TIME_PERIOD"])
            if row["OBS_VALUE"] not in (None, "") and years[0] <= year <= years[1]:
                out.setdefault(row["REF_AREA"], {})[year] = float(row["OBS_VALUE"])
        skip += len(rows)
        if not rows or skip >= int(body["count"]):
            return out


def licence(indicator, cache):
    """(licence, licence URL) from the WDI metadata of one indicator."""
    body = get(f"{V2}/sources/2/series/{indicator}/metadata?format=json", cache)
    fields = {m["id"]: m["value"] for m in body["source"][0]["concept"][0]["variable"][0]["metatype"]}
    return fields.get("License_Type"), fields.get("License_URL")


def parallel(jobs):
    """Run (function, args) jobs four at a time, in order. Each request is slow, not heavy."""
    with ThreadPoolExecutor(max_workers=4) as pool:
        return list(pool.map(lambda job: job[0](*job[1]), jobs))


def main():
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    parser.add_argument("output")
    parser.add_argument("--api", choices=["v2", "data360"], default="v2")
    parser.add_argument("--cache")
    args = parser.parse_args()
    fetch = values_v2 if args.api == "v2" else values_data360

    # The licence first: the deck may only use indicators the World Bank licenses CC BY 4.0.
    licences = dict(zip(INDICATORS.values(), parallel([(licence, (code, args.cache)) for code in INDICATORS.values()])))
    other = {code: kind for code, (kind, _) in licences.items() if kind != "CC BY-4.0"}
    if other:
        sys.exit(f"error: these indicators are not licensed CC BY-4.0: {other}")
    licence_url = licences[INDICATORS["u5"]][1]

    span = (FIRST, time.gmtime().tm_year)
    pairs = [(key, code) for key in INDICATORS for code in [WORLD] + REGIONS]
    raw = {key: {} for key in INDICATORS}
    for (key, _), values in zip(pairs, parallel([(fetch, (code, INDICATORS[key], span, args.cache)) for key, code in pairs])):
        raw[key].update(values)
    latest = min(max(raw[key][code]) for key in raw for code in [WORLD] + REGIONS)
    years = list(range(FIRST, latest + 1))
    aggregates = {}
    for code in [WORLD] + REGIONS:
        aggregates[code] = {}
        for key in INDICATORS:
            values = [raw[key][code].get(y) for y in years]
            if None in values:
                raise ValueError(f"{code} {key}: missing years {[y for y, v in zip(years, values) if v is None]}")
            aggregates[code][key] = [round(v, DIGITS[key]) if DIGITS[key] else int(round(v)) for v in values]

    # Economies and their regions. Aggregates have region id "NA" and are left out.
    region_of = {e["id"]: e["region"]["id"] for e in v2_pages("country", args.cache) if e["region"]["id"] in REGIONS}
    keep_years = COUNTRY_YEARS + [latest]
    rates = {}
    for values in parallel([(fetch, ("all", INDICATORS["u5"], (y, y), args.cache)) for y in keep_years]):
        for iso3, by_year in values.items():
            rates.setdefault(iso3, {}).update(by_year)
    countries = []
    for iso3 in sorted(region_of):
        by_year = rates.get(iso3, {})
        if all(y in by_year for y in keep_years):
            countries.append({"iso3": iso3, "region": region_of[iso3], "u5": [round(by_year[y], 1) for y in keep_years]})
    wdi = v2_pages("sources/2", args.cache)[0]

    doc = {
        "source": {
            "dataset": wdi["name"],
            "publisher": "World Bank",
            "api": V2 if args.api == "v2" else DATA360,
            "indicators": INDICATORS,
            "licence": "CC BY 4.0",
            "licenceUrl": licence_url,
            "lastUpdated": wdi["lastupdated"],
            "retrieved": time.strftime("%Y-%m-%d"),
        },
        "years": years,
        "regions": REGIONS,
        "aggregates": aggregates,
        "countryYears": keep_years,
        "economies": len(region_of),
        "countries": countries,
    }
    with open(args.output, "w", encoding="utf-8") as handle:
        json.dump(doc, handle, ensure_ascii=False, separators=(",", ":"))
        handle.write("\n")
    print(f"wrote {args.output}: {len(years)} years ({FIRST}-{latest}), {len(countries)} of {len(region_of)} economies")


if __name__ == "__main__":
    main()
