#!/usr/bin/env python3
"""Regenerate journeys.csv for the London ridership report.

    python3 -I data/fetch_data.py

Uses only the standard library. It reads Transport for London's "Public Transport Journeys by Type of
Transport" from the London Datastore, parses the download in memory and writes journeys.csv next to
itself. The deck reads only that file, so building it stays offline. See ../SOURCES.md for the
dataset, its licence and what is derived.

TfL reports by financial year (1 April to 31 March) in 13 reporting periods of about four weeks. The
download has two known faults, which this script corrects and reports:

- the 13 periods of 2020/21 are labelled 19/20, so the financial year is taken from each period's
  start date, not from its label;
- some "Days in period" values disagree with the period's own dates, so the day count is taken from
  the dates.
"""

import csv
import datetime as dt
import io
import json
import pathlib
import urllib.request

HERE = pathlib.Path(__file__).resolve().parent
OUT = HERE / "journeys.csv"
USER_AGENT = "Mozilla/5.0 (compatible; example-data-fetch)"
DATASET = "https://data.london.gov.uk/api/dataset/ep8ow"

# 2018/19 is the first year kept: its period 13 (March 2019) is the baseline for period 13, because
# period 13 of 2019/20 (March 2020) ran into the first lockdown.
FIRST_YEAR = 2018
MODES = {  # source column -> column in journeys.csv
    "Bus journeys (m)": "bus",
    "Underground journeys (m)": "underground",
    "TfL Rail Journeys (m)": "elizabeth",  # TfL Rail until the Elizabeth line opened on 24 May 2022
    "Overground Journeys (m)": "overground",
    "DLR Journeys (m)": "dlr",
    "Tram Journeys (m)": "tram",
    "London Cable Car Journeys (m)": "cable_car",
}
LABEL, PERIOD, DAYS, START, END = (
    "Period and Financial year", "Reporting Period", "Days in period", "Period beginning", "Period ending")


def fetch(url):
    request = urllib.request.Request(url, headers={"User-Agent": USER_AGENT})
    with urllib.request.urlopen(request, timeout=120) as response:
        return response.read().decode("utf-8-sig")


def csv_url():
    """The current CSV download, found through the Datastore's API, after checking the licence."""
    meta = json.loads(fetch(DATASET))
    licence = meta.get("licence", {}).get("title", "")
    if "Open Government Licence" not in licence:
        raise SystemExit(f"licence changed to {licence!r}: check it before using the data")
    for resource in meta["resources"].values():
        if resource.get("format") == "csv":
            return resource["url"]
    raise SystemExit("no CSV resource in the dataset")


def day(text):
    return dt.datetime.strptime(text.strip(), "%d-%b-%y").date()


def main():
    rows = list(csv.DictReader(io.StringIO(fetch(csv_url()))))
    missing = [c for c in [LABEL, PERIOD, DAYS, START, END, *MODES] if c not in rows[0]]
    if missing:
        raise SystemExit(f"columns missing from the download: {missing}")

    out, relabelled, recounted, previous = [], [], [], None
    for r in rows:
        start, end = day(r[START]), day(r[END])
        year = start.year if start.month >= 4 else start.year - 1
        period, days = int(r[PERIOD]), (end - start).days + 1
        label = f"{period:02d}_{year % 100:02d}/{(year + 1) % 100:02d}"
        if previous and start != previous + dt.timedelta(days=1):
            raise SystemExit(f"{r[LABEL]} does not start the day after the previous period ends")
        previous = end
        if r[LABEL].strip() != label:
            relabelled.append(f"{r[LABEL]} -> {label}")
        if int(r[DAYS]) != days:
            recounted.append(f"{label}: {r[DAYS]} -> {days}")
        if year < FIRST_YEAR:
            continue
        values = [r[c].strip() for c in MODES]
        if "" in values:
            raise SystemExit(f"{label} has an empty cell: decide how the deck should treat it")
        out.append([year, period, start.isoformat(), end.isoformat(), days, *values])

    with open(OUT, "w", newline="", encoding="utf-8") as f:
        writer = csv.writer(f, lineterminator="\n")
        writer.writerow(["year", "period", "start", "end", "days", *MODES.values()])
        writer.writerows(out)
    print(f"wrote {OUT.name}: {len(out)} periods, {out[0][2]} to {out[-1][3]}")
    print(f"relabelled {len(relabelled)} periods: {', '.join(relabelled) or 'none'}")
    print(f"recounted days in {len(recounted)} periods: {', '.join(recounted) or 'none'}")


if __name__ == "__main__":
    main()
