"""Build, lint and render a deck from Python.

Run from the repository root after installing the wheel (see docs/api-reference.md):

    python examples/guide/07-python.py
"""

import tempfile
from pathlib import Path

import presentlib_rs

HERE = Path(__file__).resolve().parent
OUT = Path(tempfile.mkdtemp(prefix="presentlib-guide-"))
print(f"writing to {OUT}")

# 1. Build a deck from a string. Data comes from Python, and the template
#    expressions are plain text, so no <script> engine is involved.
rows = [("Q1", 12), ("Q2", 18), ("Q3", 24), ("Q4", 31)]
categories = ", ".join(q for q, _ in rows)
values = ", ".join(str(v) for _, v in rows)

html = f"""
<deck title="Generated from Python" size="16:9">
  <style>
    slide {{ padding: 30pt 44pt; gap: 12pt; }}
  </style>
  <slide name="Revenue">
    <h1>Revenue by quarter</h1>
    <chart flex="1" kind="column" categories="{categories}" show-values="true">
      <series name="Revenue ($M)" color="primary" values="{values}" />
      <legend visible="false" />
    </chart>
  </slide>
</deck>
"""

data = presentlib_rs.build_str(html)          # bytes of the .pptx
(OUT / "generated.pptx").write_bytes(data)
print(f"built {len(data)} bytes")

# 2. The SVG previews, one string per slide.
svgs = presentlib_rs.render_svgs(html)
print(f"rendered {len(svgs)} svg slide(s)")

# 3. Build a file on disk. Relative paths in the deck resolve from that file,
#    so the multi-file example works unchanged. Warnings are returned.
deck = HERE / "07-multifile" / "deck.html"
warnings = presentlib_rs.build_file(str(deck), str(OUT / "multifile.pptx"))
print(f"multifile warnings: {warnings}")

# 4. Lint without writing anything.
print(f"lint problems: {presentlib_rs.lint_file(str(deck))}")

# 5. Strict mode turns any warning into an exception and writes nothing.
overflowing = '<deck><slide><p size="40">' + "word " * 200 + "</p></slide></deck>"
try:
    presentlib_rs.build_str(overflowing, strict=True)
except ValueError as err:
    print("strict build refused:", str(err).splitlines()[0])

# 6. A build error is also a ValueError.
try:
    presentlib_rs.build_str("<deck><slide><p>{{ missing }}</p></slide></deck>")
except ValueError as err:
    print("build error:", err)
