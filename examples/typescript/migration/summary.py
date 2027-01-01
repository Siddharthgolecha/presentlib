"""Aggregate the warm observations from run.cjs without discarding anomalous trials."""
import json
import statistics
import sys
from collections import defaultdict
from pathlib import Path

samples = defaultdict(list)
for line in Path(sys.argv[1]).read_text(encoding="utf-8-sig").splitlines():
    record = json.loads(line)
    if record["iteration"]:
        samples[record["scenario"],record["count"],record["engine"]].append(record)
print("| Case | Slides | Engine | Compile median / max ms | Total median ms | Peak MiB | Bytes |")
print("| --- | ---: | --- | ---: | ---: | ---: | ---: |")
for (case, count, engine), rows in sorted(samples.items()):
    assert len(rows) == 5
    def median(field):
        return statistics.median(row[field] for row in rows)
    tail = max(row["compile"] for row in rows)
    peak = max(row["peakKiB"] for row in rows)/1024
    print(f"| {case} | {count} | {engine} | {median('compile'):.1f} / {tail:.1f} | {median('total'):.1f} | {peak:.1f} | {median('bytes')} |")
