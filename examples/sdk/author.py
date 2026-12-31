"""Run with a clean environment containing the locally built wheel."""
from pathlib import Path
from presentlib_rs import Presentation, sdk_info

deck = Presentation("Quarterly review", size="16:9", author="Finance")
slide = deck.add_slide("overview", fade=True)
slide.notes = "Review the two measures before discussing next quarter."
slide.add_title("title", "Quarterly review")
metrics = slide.row("metrics", gap=18)
sales = metrics.column("sales")
sales.add_text("sales-label", "Revenue", bold=True, color="#166555", font_size=20)
sales.add_text("sales-value", "12% growth", font_size=32)
margin = metrics.column("margin")
margin.add_text("margin-label", "Operating margin", bold=True, font_size=20)
margin.add_text("margin-value", "Up two points", font_size=32)

data = deck.add_slide("quarterly-data")
data.add_title("chart-heading", "Revenue by quarter")
data.add_chart("revenue-chart", "column", ["Q1", "Q2"], {"Revenue": [100, 112]})
data.add_table("figures", [["Quarter", "Revenue"], ["Q1", "100"], ["Q2", "112"]])

pptx = deck.pptx_bytes()
assert isinstance(pptx, bytes) and pptx.startswith(b"PK")
Path("quarterly.pptx").write_bytes(pptx)
for page, svg in enumerate(deck.render_svgs(), start=1):
    Path(f"quarterly-{page}.svg").write_text(svg, encoding="utf8")
print("SDK", sdk_info()["engine"], len(pptx), "bytes")
