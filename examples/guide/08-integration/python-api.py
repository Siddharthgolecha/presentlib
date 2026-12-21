"""Build, lint and render decks from Python with the presentlib_rs module.

Run from the repository root with the module installed:

    python examples/guide/08-integration/python-api.py
"""

import csv
import tempfile
from html import escape
from pathlib import Path

import presentlib_rs

HERE = Path(__file__).resolve().parent
OUT = Path(tempfile.mkdtemp(prefix="presentlib-integration-"))
print(f"writing to {OUT}")

# 1. Generate a deck from Python data and build it in memory.
# solar-leaders.csv: the ten largest solar producers of 2025 (Ember via Our World in Data).
with (HERE / "solar-leaders.csv").open(newline="", encoding="utf-8") as handle:
    rows = [(row["country"], float(row["solar_share_pct"])) for row in csv.DictReader(handle)]
if any("," in country for country, _ in rows):
    raise ValueError("Chart category names cannot contain commas")
rows.sort(key=lambda row: row[1])  # a bar chart draws its first category at the bottom
top_name, top_share = rows[-1]
categories = escape(", ".join(country for country, _ in rows), quote=True)
values = ", ".join(f"{share:.1f}" for _, share in rows)
listed = escape(", ".join(f"{country} {share:.1f}%" for country, share in reversed(rows)), quote=True)

html = f"""
<deck title="Solar share of electricity, 2025" size="16:9">
  <style>
    slide {{ padding: 30pt 44pt; gap: 12pt; }}
    .source {{ font-size: 10.5pt; color: muted; }}
  </style>
  <slide name="Solar share">
    <h1>{escape(top_name)} made {top_share:.0f}% of its electricity from solar in 2025</h1>
    <p color="muted">Solar share of electricity generation in the ten largest solar producers.</p>
    <chart flex="1" kind="bar" categories="{categories}" show-values="true" format="0.0"
           show-legend="false" alt="Solar share of electricity in 2025: {listed}.">
      <series name="Solar share (%)" color="primary" values="{values}" />
      <axis pos="left" min="0" max="25" major-interval="5" />
    </chart>
    <p class="source">Source: Ember (2026), processed by Our World in Data. CC BY 4.0.</p>
  </slide>
</deck>
"""

# The generated string reads no files and runs no scripts, so the strictest profile fits.
data = presentlib_rs.build_str(html, strict=True, security="untrusted")  # bytes of the .pptx
(OUT / "generated.pptx").write_bytes(data)
print(f"build_str: {len(data)} bytes")

# 2. Render the SVG previews, one string per slide.
svgs = presentlib_rs.render_svgs(html, security="untrusted")
for index, svg in enumerate(svgs, start=1):
    (OUT / f"slide-{index}.svg").write_text(svg, encoding="utf-8")
print(f"render_svgs: {len(svgs)} slide(s)")

# 3. Build a multi-file deck from disk. Paths resolve from the deck file. The restricted
# profile still runs its scripts and reads files from the deck's directory.
deck = HERE / "multifile" / "deck.html"
warnings = presentlib_rs.build_file(
    str(deck), str(OUT / "multifile.pptx"), strict=True, security="restricted"
)
print(f"build_file warnings: {warnings}")
print(f"lint_file problems: {presentlib_rs.lint_file(str(deck), security='restricted')}")

# 4. A string that includes files needs base_dir. Paths resolve from it.
# The cover slide reads data.js values, so the string also loads the script and styles.
fragment = (
    '<deck><script src="scripts/data.js"></script>'
    '<link rel="stylesheet" href="styles/brand.css" />'
    '<include src="slides/01-cover.html" /></deck>'
)
with_base = presentlib_rs.build_str(fragment, base_dir=str(HERE / "multifile"))
print(f"build_str with base_dir: {len(with_base)} bytes")

# 5. The untrusted profile reads no files at all, even with base_dir.
try:
    presentlib_rs.build_str(fragment, base_dir=str(HERE / "multifile"), security="untrusted")
except ValueError as err:
    print("untrusted build refused:", err)
else:
    raise AssertionError("Expected the untrusted profile to refuse the include")

# 6. Strict mode turns any warning into ValueError and writes nothing.
overflowing = '<deck><slide><p size="40">' + "word " * 200 + "</p></slide></deck>"
try:
    presentlib_rs.build_str(overflowing, strict=True)
except ValueError as err:
    print("strict build refused:", str(err).splitlines()[0])
else:
    raise AssertionError("Expected the overflowing deck to fail")

# 7. Build errors are ValueError too.
try:
    presentlib_rs.build_str("<deck><slide><p>{{ missing }}</p></slide></deck>")
except ValueError as err:
    print("build error:", err)
else:
    raise AssertionError("Expected the undefined template variable to fail")
