"""Pick the best take of each auditioned line: clean transcript first, then a natural pace.

  python tools/takes_choose.py <takes dir>

Reads <takes dir>/pace.json (takes_pace.py) and <takes dir>/wer.json (takes_wer.py), prints every
take of every line with the chosen one starred, and writes <takes dir>/choice.json: the take number
per line. Take 0 is kept unless another scores clearly better. Copy the non-zero choices into
"takes" in data/spoken.json and re-run tools/narrate.py. Needs only Python.
"""
from __future__ import annotations

import json
import sys
from pathlib import Path

if len(sys.argv) != 2:
    sys.exit(__doc__)
d = Path(sys.argv[1])
pace, wer = json.load(open(d / "pace.json")), json.load(open(d / "wer.json"))
lines = {}
for f, p in pace.items():
    lines.setdefault(p["key"], {})[p["take"]] = dict(p, **wer[f])


def score(t: dict) -> float:
    return (t["wer"] + 0.004 * max(0, t["wpm"] - 210) + (0.05 if t["midPause"] > 600 else 0)
            + (0.05 if t["minConf"] < 0.15 else 0))


choice = {}
for key, takes in lines.items():
    s = {n: score(t) for n, t in takes.items()}
    best = min(s, key=s.get)
    if 0 in s and s[0] - s[best] <= 0.02:
        best = 0
    choice[key] = best
    cells = "  ".join(f"t{n}: {t['wer']:.2f} {t['wpm']}wpm {t['midPause']}ms" + ("*" if n == best else " ")
                      for n, t in sorted(takes.items()))
    print(f"{key:18} {cells}")
    if best != 0 or key == "ret-artemis/1":
        print(f"{'':18} -> {takes[best]['hyp'][:120]}")
json.dump(choice, open(d / "choice.json", "w"), indent=1)
print(sum(1 for v in choice.values() if v), "lines change take")
