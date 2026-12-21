#!/usr/bin/env python3
"""Rebuild data/*.csv for the climate indicators explorer from the published files.

Standard library only. Two ways to run it, from the recipe folder:

  python3 -I tools/fetch-data.py --download DIR   download the six source files into DIR, a new empty
                                                  folder, then derive data/*.csv from them
  python3 -I tools/fetch-data.py --from DIR       derive data/*.csv from files already in DIR

The sources, their licences and what each one is used for are listed in SOURCES.md. The script prints
the SHA-256 of every source file it reads. The deck itself never touches the network.

Outputs, one row per observation, values as published:

  data/co2-monthly.csv   year, month, ppm         Mauna Loa monthly mean CO2 (dry air mole fraction)
  data/co2-annual.csv    year, ppm                Mauna Loa annual mean CO2
  data/temperature.csv   year, m1..m12, annual    GISTEMP v4 global anomaly in °C against 1951-1980;
                                                  empty cells for months not yet published
  data/sea-level.csv     time, mm, mission        global mean sea level anomaly, annual signals removed
  data/sea-ice.csv       year, march, september,  Arctic sea ice extent and September area, million km²
                         september_area
"""
import csv
import hashlib
import os
import sys
import urllib.request

SOURCES = {
    "co2_mm_mlo.csv": "https://gml.noaa.gov/webdata/ccgg/trends/co2/co2_mm_mlo.csv",
    "co2_annmean_mlo.csv": "https://gml.noaa.gov/webdata/ccgg/trends/co2/co2_annmean_mlo.csv",
    "GLB.Ts+dSST.csv": "https://data.giss.nasa.gov/gistemp/tabledata_v4/GLB.Ts+dSST.csv",
    "slr_sla_gbl_free_ref_90.csv": "https://www.star.nesdis.noaa.gov/socd/lsa/SeaLevelRise/slr/slr_sla_gbl_free_ref_90.csv",
    "N_03_extent_v4.0.csv": "https://noaadata.apps.nsidc.org/NOAA/G02135/north/monthly/data/N_03_extent_v4.0.csv",
    "N_09_extent_v4.0.csv": "https://noaadata.apps.nsidc.org/NOAA/G02135/north/monthly/data/N_09_extent_v4.0.csv",
}
USER_AGENT = "Mozilla/5.0 (compatible; example-data-fetch)"
HERE = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
OUT = os.path.join(HERE, "data")


def download(folder):
    os.makedirs(folder, exist_ok=True)
    if os.listdir(folder):
        sys.exit(f"fetch-data.py: {folder} must be a new, empty folder")
    for name, url in SOURCES.items():
        request = urllib.request.Request(url, headers={"User-Agent": USER_AGENT})
        with urllib.request.urlopen(request, timeout=60) as response, open(os.path.join(folder, name), "wb") as f:
            f.write(response.read())
        print(f"downloaded {url}")


def read(folder, name):
    path = os.path.join(folder, name)
    with open(path, "rb") as f:
        data = f.read()
    print(f"{hashlib.sha256(data).hexdigest()}  {name}")
    lines = [line for line in data.decode("utf-8-sig").splitlines() if line.strip() and not line.startswith("#")]
    return [[cell.strip() for cell in row] for row in csv.reader(lines)]


def write(name, header, rows):
    with open(os.path.join(OUT, name), "w", newline="", encoding="utf-8") as f:
        writer = csv.writer(f, lineterminator="\n")
        writer.writerow(header)
        writer.writerows(rows)
    print(f"wrote data/{name}: {len(rows)} rows")


def number(text):
    """A published value, or None for the files' missing-value markers."""
    if text in ("", "***", "****") or text.startswith("-999"):
        return None
    return float(text)


def co2(folder):
    monthly = read(folder, "co2_mm_mlo.csv")
    if monthly[0][:4] != ["year", "month", "decimal date", "average"]:
        sys.exit("fetch-data.py: unexpected columns in co2_mm_mlo.csv")
    write("co2-monthly.csv", ["year", "month", "ppm"], [[r[0], r[1], r[3]] for r in monthly[1:]])
    annual = read(folder, "co2_annmean_mlo.csv")
    if annual[0][:2] != ["year", "mean"]:
        sys.exit("fetch-data.py: unexpected columns in co2_annmean_mlo.csv")
    write("co2-annual.csv", ["year", "ppm"], [[r[0], r[1]] for r in annual[1:]])


def temperature(folder):
    table = read(folder, "GLB.Ts+dSST.csv")
    header = table[1]  # the first line is the title "Land-Ocean: Global Means"
    if header[:14] != ["Year", "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec", "J-D"]:
        sys.exit("fetch-data.py: unexpected columns in GLB.Ts+dSST.csv")
    rows = []
    for r in table[2:]:
        values = [number(x) for x in r[1:14]]
        rows.append([r[0]] + ["" if v is None else f"{v:.2f}" for v in values])
    write("temperature.csv", ["year"] + [f"m{i}" for i in range(1, 13)] + ["annual"], rows)


def sea_level(folder):
    table = read(folder, "slr_sla_gbl_free_ref_90.csv")
    missions = table[0][1:]
    if table[0][0] != "year" or "TOPEX/Poseidon" not in missions:
        sys.exit("fetch-data.py: unexpected columns in slr_sla_gbl_free_ref_90.csv")
    rows = []
    for r in table[1:]:
        for mission, value in zip(missions, r[1:]):
            if value != "":
                rows.append([f"{float(r[0]):.4f}", f"{float(value):.2f}", mission])
    write("sea-level.csv", ["time", "mm", "mission"], rows)


def sea_ice(folder):
    def month(name, mo):
        table = read(folder, name)
        if table[0][:6] != ["year", "mo", "source_dataset", "region", "extent", "area"]:
            sys.exit(f"fetch-data.py: unexpected columns in {name}")
        out = {}
        for r in table[1:]:
            if int(r[1]) != mo or r[3] != "N":
                sys.exit(f"fetch-data.py: {name} holds a row for another month or region")
            out[int(r[0])] = (number(r[4]), number(r[5]))
        return out

    march, september = month("N_03_extent_v4.0.csv", 3), month("N_09_extent_v4.0.csv", 9)
    fmt = lambda v: "" if v is None else f"{v:.2f}"
    rows = [[y, fmt(march.get(y, (None, None))[0]), fmt(september[y][0]), fmt(september[y][1])] for y in sorted(september)]
    write("sea-ice.csv", ["year", "march", "september", "september_area"], rows)


def main(argv):
    if len(argv) != 3 or argv[1] not in ("--download", "--from"):
        sys.exit(__doc__)
    folder = argv[2]
    if argv[1] == "--download":
        download(folder)
    os.makedirs(OUT, exist_ok=True)
    co2(folder)
    temperature(folder)
    sea_level(folder)
    sea_ice(folder)


if __name__ == "__main__":
    main(sys.argv)
