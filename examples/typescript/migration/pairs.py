"""Generate matched exports from a clean npm consumer."""
import csv
import json
import os
from pathlib import Path
import subprocess

report = Path(__file__).with_name("report.cjs")
with report.with_name("sales.csv").open(encoding="utf8", newline="") as f:
    reader = csv.reader(f)
    assert next(reader) == ["City", "Plan", "Actual"]
    rows = list(reader)
    assert len(rows) == 12 and all(len(row) == 3 for row in rows)
for engine in ["native", "pptxgenjs"]:
    for case, count in [("basic", 2), ("data", 2), ("corporate", 2), ("responsive", 2),
                        ("technical", 1), ("pagination", 3), ("overflow", 1)]:
        subprocess.run(["node", str(report), engine, case, str(count), "1"], check=True,
                       env=dict(os.environ, REPORT_ROWS=json.dumps(rows)))
