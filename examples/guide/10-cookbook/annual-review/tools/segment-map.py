# Usage: python3 -I tools/segment-map.py <ne_110m_admin_0_countries.geojson> <runs.json> 3
# Download the Natural Earth file (public domain) into its own folder first. The deck reads data/segment-map.json,
# which wraps this script's output with a short provenance note.
# Rasterises Natural Earth admin-0 countries onto an equirectangular grid (lon -180..180, lat 76..-56) and
# assigns each land cell to an Apple reportable segment, following Apple's segment definitions:
#   Americas: North and South America. Europe: European countries, India, the Middle East and Africa.
#   Greater China: China mainland, Hong Kong, Taiwan. Japan. Rest of Asia Pacific: Australia and the
#   Asian countries not in another segment (Oceania included).
# Output: {"cols", "rows", "cell", "lat0", "runs": {segment: [[row, col, length], ...]}}
import json, sys

src, out, cell = sys.argv[1], sys.argv[2], float(sys.argv[3])
LAT0, LAT1 = 76.0, -56.0
cols, rows = int(round(360 / cell)), int(round((LAT0 - LAT1) / cell))
MIDDLE_EAST = {"TUR", "IRN", "IRQ", "SYR", "LBN", "ISR", "PSX", "JOR", "SAU", "YEM", "OMN", "ARE", "QAT", "KWT",
               "BHR", "CYP", "N. Cyprus", "GEO", "ARM", "AZE", "CYN"}

def segment(pr):
    a3, cont = pr.get("ADM0_A3"), pr.get("CONTINENT")
    if a3 in ("CHN", "HKG", "TWN", "MAC"):
        return "Greater China"
    if a3 == "JPN":
        return "Japan"
    if cont in ("North America", "South America"):
        return "Americas"
    if cont in ("Europe", "Africa") or a3 == "IND" or a3 in MIDDLE_EAST:
        return "Europe"
    if cont in ("Asia", "Oceania"):
        return "Rest of Asia Pacific"
    return None   # Antarctica, Seven seas

def rings(geom):
    if geom["type"] == "Polygon":
        return [geom["coordinates"]]
    if geom["type"] == "MultiPolygon":
        return geom["coordinates"]
    return []

def inside(x, y, ring):
    c, n = False, len(ring)
    j = n - 1
    for i in range(n):
        xi, yi = ring[i][0], ring[i][1]
        xj, yj = ring[j][0], ring[j][1]
        if (yi > y) != (yj > y) and x < (xj - xi) * (y - yi) / (yj - yi) + xi:
            c = not c
        j = i
    return c

polys = []
for f in json.load(open(src, encoding="utf-8"))["features"]:
    seg = segment(f["properties"])
    if seg is None:
        continue
    for poly in rings(f["geometry"]):
        xs = [p[0] for p in poly[0]]; ys = [p[1] for p in poly[0]]
        polys.append((seg, (min(xs), min(ys), max(xs), max(ys)), poly))

def hit(lon, lat):
    for seg, (x0, y0, x1, y1), poly in polys:
        if x0 <= lon <= x1 and y0 <= lat <= y1 and inside(lon, lat, poly[0]) and not any(inside(lon, lat, h) for h in poly[1:]):
            return seg
    return None

# 3x3 samples per cell: land when at least 3 samples hit; Japan's narrow islands claim any cell they touch.
grid = [[None] * cols for _ in range(rows)]
for r in range(rows):
    for c in range(cols):
        counts = {}
        for i in range(3):
            for j in range(3):
                seg = hit(-180 + (c + (j + 0.5) / 3) * cell, LAT0 - (r + (i + 0.5) / 3) * cell)
                if seg:
                    counts[seg] = counts.get(seg, 0) + 1
        if "Japan" in counts:
            grid[r][c] = "Japan"
        elif sum(counts.values()) >= 3:
            grid[r][c] = max(counts, key=counts.get)

runs = {}
for r in range(rows):
    c = 0
    while c < cols:
        seg = grid[r][c]
        if seg is None:
            c += 1; continue
        s = c
        while c < cols and grid[r][c] == seg:
            c += 1
        runs.setdefault(seg, []).append([r, s, c - s])
json.dump({"cols": cols, "rows": rows, "cell": cell, "lat0": LAT0, "runs": runs}, open(out, "w"))
print(cols, rows, {k: (len(v), sum(x[2] for x in v)) for k, v in runs.items()})
