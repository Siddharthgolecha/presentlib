"""Build, lint and render decks from Python with the presentlib_rs module.

Run from the repository root with the module installed:

    python examples/guide/08-integration/python-api.py
"""

import tempfile
from html import escape
from pathlib import Path

import presentlib_rs

HERE = Path(__file__).resolve().parent
OUT = Path(tempfile.mkdtemp(prefix="presentlib-integration-"))
print(f"writing to {OUT}")

# 1. Generate a deck from Python data and build it in memory.
rows = [("Q1", 12), ("Q2", 18), ("Q3", 24), ("Q4", 31)]
if any("," in quarter for quarter, _ in rows):
    raise ValueError("Chart category names cannot contain commas")
categories = escape(", ".join(quarter for quarter, _ in rows), quote=True)
values = ", ".join(str(value) for _, value in rows)

html = f"""
<deck title="Generated from Python" size="16:9">
  <style>
    slide {{ padding: 30pt 44pt; gap: 12pt; }}
  </style>
  <slide name="Revenue">
    <h1>Revenue by quarter</h1>
    <chart flex="1" kind="column" categories="{categories}" show-values="true"
           alt="Revenue grows from 12 million dollars in Q1 to 31 million in Q4.">
      <series name="Revenue ($M)" color="primary" values="{values}" />
      <legend visible="false" />
    </chart>
  </slide>
</deck>
"""

data = presentlib_rs.build_str(html, strict=True)  # bytes of the .pptx
(OUT / "generated.pptx").write_bytes(data)
print(f"build_str: {len(data)} bytes")

# 2. Render the SVG previews, one string per slide.
svgs = presentlib_rs.render_svgs(html)
for index, svg in enumerate(svgs, start=1):
    (OUT / f"slide-{index}.svg").write_text(svg, encoding="utf-8")
print(f"render_svgs: {len(svgs)} slide(s)")

# 3. Build a multi-file deck from disk. Paths resolve from the deck file.
deck = HERE / "multifile" / "deck.html"
warnings = presentlib_rs.build_file(str(deck), str(OUT / "multifile.pptx"), strict=True)
print(f"build_file warnings: {warnings}")
print(f"lint_file problems: {presentlib_rs.lint_file(str(deck))}")

# 4. A string that includes files needs base_dir. Paths resolve from it.
# The cover slide reads deckMeta, so the string also loads the script and styles.
fragment = (
    '<deck><script src="scripts/data.js"></script>'
    '<link rel="stylesheet" href="styles/brand.css" />'
    '<include src="slides/01-cover.html" /></deck>'
)
with_base = presentlib_rs.build_str(fragment, base_dir=str(HERE / "multifile"))
print(f"build_str with base_dir: {len(with_base)} bytes")

# 5. Strict mode turns any warning into ValueError and writes nothing.
overflowing = '<deck><slide><p size="40">' + "word " * 200 + "</p></slide></deck>"
try:
    presentlib_rs.build_str(overflowing, strict=True)
except ValueError as err:
    print("strict build refused:", str(err).splitlines()[0])
else:
    raise AssertionError("Expected the overflowing deck to fail")

# 6. Build errors are ValueError too.
try:
    presentlib_rs.build_str("<deck><slide><p>{{ missing }}</p></slide></deck>")
except ValueError as err:
    print("build error:", err)
else:
    raise AssertionError("Expected the undefined template variable to fail")
