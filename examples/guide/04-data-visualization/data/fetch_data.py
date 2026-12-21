#!/usr/bin/env python3
"""Regenerate the data files for the chapter 4 example decks.

    python3 -I fetch_data.py

Uses only the standard library. The downloads are parsed in memory and never written to disk; the
script writes the derived files next to itself. The decks read those files, so building them stays
offline. See SOURCES.md for the datasets, licences and what is derived.

    electricity.csv   Ember yearly electricity data: generation by source, demand and emissions
    acs-income.csv    US Census Bureau ACS 1-year median household income with 90% margins of error
    co2-mauna-loa.csv NOAA GML annual mean CO2 at Mauna Loa
    ae-scotland.csv   Public Health Scotland monthly A&E activity, Scotland totals by department type
    ae-boards.csv     the same by NHS board, for the latest 13 months
"""

import csv
import io
import json
import pathlib
import urllib.request

HERE = pathlib.Path(__file__).resolve().parent
USER_AGENT = "Mozilla/5.0 (compatible; data-fetch/1.0)"

EMBER = "https://files.ember-energy.org/public-downloads/generation/outputs/release_generation_yearly_global.csv"
ACS = "https://www2.census.gov/programs-surveys/acs/summary_file/{year}/table-based-SF/data/1YRData/acsdt1y{year}-{table}.dat"
ACS_YEAR = 2025
NOAA = "https://gml.noaa.gov/webdata/ccgg/trends/co2/co2_annmean_mlo.csv"
PHS_API = "https://www.opendata.nhs.scot/api/3/action/package_show?id="

# Electricity: the areas the slides use, from 2000 to the latest year.
AREAS = ["World", "EU", "China", "United States", "India", "Russia", "Japan", "Brazil", "Canada",
         "South Korea", "France", "Germany", "United Kingdom"]
FIRST_YEAR = 2000
SOURCES = {  # Ember source name -> column
    "Coal": "coal", "Gas": "gas", "Other fossil": "other_fossil", "Nuclear": "nuclear", "Hydro": "hydro",
    "Wind": "wind", "Solar": "solar", "Bioenergy": "bioenergy", "Other renewables": "other_renewables",
}

# ACS: states by FIPS code, and the five New York City boroughs by county FIPS code.
STATES = {
    "01": "Alabama", "02": "Alaska", "04": "Arizona", "05": "Arkansas", "06": "California", "08": "Colorado",
    "09": "Connecticut", "10": "Delaware", "11": "District of Columbia", "12": "Florida", "13": "Georgia",
    "15": "Hawaii", "16": "Idaho", "17": "Illinois", "18": "Indiana", "19": "Iowa", "20": "Kansas",
    "21": "Kentucky", "22": "Louisiana", "23": "Maine", "24": "Maryland", "25": "Massachusetts",
    "26": "Michigan", "27": "Minnesota", "28": "Mississippi", "29": "Missouri", "30": "Montana",
    "31": "Nebraska", "32": "Nevada", "33": "New Hampshire", "34": "New Jersey", "35": "New Mexico",
    "36": "New York", "37": "North Carolina", "38": "North Dakota", "39": "Ohio", "40": "Oklahoma",
    "41": "Oregon", "42": "Pennsylvania", "44": "Rhode Island", "45": "South Carolina", "46": "South Dakota",
    "47": "Tennessee", "48": "Texas", "49": "Utah", "50": "Vermont", "51": "Virginia", "53": "Washington",
    "54": "West Virginia", "55": "Wisconsin", "56": "Wyoming",
}
BOROUGHS = {"36005": "Bronx", "36047": "Brooklyn", "36061": "Manhattan", "36081": "Queens", "36085": "Staten Island"}

NOAA_FIRST = 1975  # NOAA's own Mauna Loa record; the 1958-1974 values come from Scripps.

BOARD_MONTHS = 13  # the latest month and the same month a year earlier, and every month between
DEPARTMENT = {"Type 1": "ED", "Type 3": "MIU"}


def fetch(url):
    request = urllib.request.Request(url, headers={"User-Agent": USER_AGENT})
    with urllib.request.urlopen(request, timeout=120) as response:
        return response.read().decode("utf-8-sig")


def write_csv(name, header, rows):
    with open(HERE / name, "w", newline="", encoding="utf-8") as f:
        out = csv.writer(f, lineterminator="\n")
        out.writerow(header)
        out.writerows(rows)
    print(f"wrote {name}: {len(rows)} rows")


def number(text):
    value = float(text)
    return int(value) if value.is_integer() else round(value, 3)


def electricity():
    table = {}
    for row in csv.DictReader(io.StringIO(fetch(EMBER))):
        area, year, source = row["Area"], int(row["Year"]), row["Electricity source"]
        if area not in AREAS or year < FIRST_YEAR or row["Generation (TWh)"] == "":
            continue
        entry = table.setdefault((area, year), {})
        if source in SOURCES:
            entry[SOURCES[source]] = number(row["Generation (TWh)"])
        elif source == "Total generation":
            entry["total"] = number(row["Generation (TWh)"])
            entry["emissions"] = number(row["Emissions (MtCO2e)"])
        elif source == "Demand":
            entry["demand"] = number(row["Generation (TWh)"])
    latest = max(year for _, year in table)
    columns = list(SOURCES.values()) + ["total", "demand", "emissions"]
    rows = []
    for area in AREAS:
        for year in range(FIRST_YEAR, latest + 1):
            entry = table.get((area, year), {})
            missing = [c for c in columns if c not in entry and c not in SOURCES.values()]
            if missing:
                raise SystemExit(f"Ember has no {missing} for {area} {year}")
            rows.append([area, year] + [entry.get(c, 0) for c in columns])
    write_csv("electricity.csv", ["area", "year"] + columns, rows)


def acs_table(table):
    """{GEO_ID: [estimate, margin]} for one ACS table-based summary file (first line of the table)."""
    text = fetch(ACS.format(year=ACS_YEAR, table=table))
    reader = csv.reader(io.StringIO(text), delimiter="|")
    header = next(reader)
    e = header.index(f"{table.upper()}_E001")
    m = header.index(f"{table.upper()}_M001")
    return {row[0]: (int(row[e]), int(row[m])) for row in reader if row}


def acs():
    income = acs_table("b19013")      # median household income in the past 12 months
    population = acs_table("b01003")  # total population
    rows = []
    for fips, name in STATES.items():
        geo = "0400000US" + fips
        rows.append([geo, name, "state", income[geo][0], income[geo][1], population[geo][0]])
    for fips, name in BOROUGHS.items():
        geo = "0500000US" + fips
        rows.append([geo, name, "nyc-borough", income[geo][0], income[geo][1], population[geo][0]])
    write_csv("acs-income.csv", ["geo_id", "name", "kind", "income", "moe90", "population"], rows)


def co2():
    lines = [line for line in fetch(NOAA).splitlines() if line and not line.startswith("#")]
    rows = [[int(r["year"]), float(r["mean"]), float(r["unc"])]
            for r in csv.DictReader(lines) if int(r["year"]) >= NOAA_FIRST]
    write_csv("co2-mauna-loa.csv", ["year", "ppm", "uncertainty"], rows)


def phs_resource(package, name):
    result = json.loads(fetch(PHS_API + package))["result"]
    for resource in result["resources"]:
        if resource["name"] == name:
            return resource["url"]
    raise SystemExit(f"no resource '{name}' in {package}")


def ae():
    boards = {r["HB"]: r["HBName"] for r in csv.DictReader(io.StringIO(fetch(
        phs_resource("geography-codes-and-labels", "Health Board 2014 - Health Board 2019")))) if not r["HBDateArchived"]}
    activity = csv.DictReader(io.StringIO(fetch(
        phs_resource("monthly-accident-and-emergency-activity-and-waiting-times", "Monthly Accident and Emergency Activity"))))
    count = lambda text: int(text) if text != "" else 0
    totals, by_board, partial = {}, {}, set()
    for row in activity:
        if row["AttendanceCategory"] != "All":
            continue
        dept = DEPARTMENT[row["DepartmentType"]]
        ed = dept == "ED"
        # The 8- and 12-hour counts come from episode records. Until March 2012 some EDs sent only
        # aggregate returns, so those months get no 8- and 12-hour figures.
        if ed and count(row["NumberOfAttendancesEpisode"]) != count(row["NumberOfAttendancesAll"]):
            partial.add(row["Month"])
        values = [count(row["NumberOfAttendancesAll"]), count(row["NumberWithin4HoursAll"]), count(row["NumberOver4HoursAll"]),
                  count(row["NumberOver8HoursEpisode"]) if ed else 0, count(row["NumberOver12HoursEpisode"]) if ed else 0]
        for key, table in (((row["Month"], dept), totals), ((row["Month"], boards[row["HBT"]], dept), by_board)):
            table[key] = [a + b for a, b in zip(table.get(key, [0] * 5), values)]
    month = lambda m: f"{m[:4]}-{m[4:]}"
    months = sorted({m for m, _ in totals})
    waits = lambda m, d, values: values if d == "ED" and m not in partial else values[:3] + ["", ""]
    write_csv("ae-scotland.csv", ["month", "dept", "attendances", "within_4h", "over_4h", "over_8h", "over_12h"],
              [[month(m), d] + waits(m, d, totals[(m, d)]) for m in months for d in ("ED", "MIU") if (m, d) in totals])
    recent = months[-BOARD_MONTHS:]
    if partial & set(recent):
        raise SystemExit(f"ED episode counts are incomplete in {sorted(partial & set(recent))}")
    write_csv("ae-boards.csv", ["month", "board", "dept", "attendances", "within_4h", "over_4h", "over_8h", "over_12h"],
              [[month(m), b, d] + waits(m, d, by_board[(m, b, d)])
               for m in recent for b in sorted(set(boards.values())) for d in ("ED", "MIU") if (m, b, d) in by_board])


if __name__ == "__main__":
    electricity()
    acs()
    co2()
    ae()
