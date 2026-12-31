"""Run with a clean environment containing the locally built wheel."""

from pathlib import Path
from presentlib_rs import Presentation, sdk_info

deck = Presentation(
    "Quarterly review",
    size="16:9",
    author="Finance",
    stylesheet="""
        slide { padding: 48pt 52pt; gap: 14pt; background: #F9FAF8; }
        h1 { font-size: 34pt; color: #142D33; }
        #metrics { gap: 24pt; padding: 18pt 0; }
        #sales, #margin { flex: 1; padding: 22pt; gap: 12pt; background: #E5F3EF; }
        #revenue-chart { height: 202pt; }
        #figures { font-size: 16pt; }
    """,
)
slide = deck.add_slide("overview", fade=True)
slide.notes = "Review the two measures before discussing next quarter."
slide.add_text("period", "FINANCE   /   Q2", bold=True, color="#166555", font_size=14)
slide.add_title("title", "Earnings grew faster than costs")
metrics = slide.row("metrics", gap=18)
sales = metrics.column("sales")
sales.add_text("sales-label", "Revenue", bold=True, color="#166555", font_size=20)
sales.add_text("sales-value", "12% growth", font_size=32)
margin = metrics.column("margin")
margin.add_text("margin-label", "Operating margin", bold=True, font_size=20)
margin.add_text("margin-value", "Up two points", font_size=32)

slide.add_text(
    "summary",
    "The operating margin rose as sales outpaced delivery costs.",
    font_size=18,
)

data = deck.add_slide("quarterly-data")
data.add_title("chart-heading", "Revenue grew from 100 to 112")
data.add_chart("revenue-chart", "column", ["Q1", "Q2"], {"Revenue": [100, 112]})
data.add_table("figures", [["Quarter", "Revenue"], ["Q1", "100"], ["Q2", "112"]])

pptx = deck.pptx_bytes()
assert isinstance(pptx, bytes) and pptx.startswith(b"PK")
Path("quarterly.pptx").write_bytes(pptx)
for page, svg in enumerate(deck.render_svgs(), start=1):
    Path(f"quarterly-{page}.svg").write_text(svg, encoding="utf8")
print("SDK", sdk_info()["engine"], len(pptx), "bytes")
