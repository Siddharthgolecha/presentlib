"""List every caption-pinned reveal in data/*.json with a suggested spoken phrase.

  python tools/pin_survey.py

For each item with "at": [i, ...], prints its caption's spoken text and the longest run of words
from the item's value, label or text that the narrator says, with a rough time (300 ms a word).
Read-only; pin_words.py does the pinning. Needs narrate.py's numpy and scipy.
"""
from __future__ import annotations

import json
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import align  # noqa: E402
import narrate  # noqa: E402

ROOT = narrate.ROOT
plan = json.loads((ROOT / "data" / "spoken.json").read_text())
ov, arch = plan["overrides"], plan["archival"]


def say(beat, i, text):
    k = f"{beat}/{i}"
    return arch[k].get("before", "") if k in arch else ov.get(k, narrate.spoken(text))


def best(cands, cw):
    hit = None
    for c in cands:
        w = align.words(c)
        for n in range(len(w), 0, -1):
            for s in range(0, len(w) - n + 1):
                sub = w[s:s + n]
                if n == 1 and (len(sub[0]) < 4 or sub[0] in ("the", "and", "with", "from", "into")):
                    continue
                for k in range(len(cw) - n + 1):
                    if cw[k:k + n] == sub:
                        if not hit or n > hit[0]:
                            hit = (n, " ".join(sub), k)
                        break
    return hit


beats = {}
for name in narrate.CHAPTERS:
    d = json.loads((ROOT / "data" / f"{name}.json").read_text())
    for b in d["beats"]:
        beats[b["id"]] = b


def walk(o, path, beat):
    if isinstance(o, dict):
        if "captions" in o and "id" in o:
            beat = o["id"]
        if isinstance(o.get("at"), list) and beat:
            i, off = o["at"][0], o["at"][1] if len(o["at"]) > 1 else 0
            cap = beats[beat]["captions"][i]
            s = say(beat, i, cap)
            cw = align.words(s)
            fields = [str(o[k]) for k in ("v", "u", "l", "b", "t", "label", "name", "text", "y", "year")
                      if k in o and isinstance(o[k], (str, int, float))]
            cands = []
            if "v" in o:
                cands.append(narrate.spoken(f"{o['v']} {o.get('u', '')}".strip()))
            cands += [narrate.spoken(f) for f in fields]
            h = best(cands, cw)
            print(f"{beat}/{i} {path} at={off} | {' · '.join(fields)[:70]}")
            print(f"    say[{len(cw)}w]: {s[:150]}")
            print(f"    -> {h[1]!r} (word {h[2]}, ~{h[2] * 300 + 100} ms)" if h else "    -> no match")
        for k, v in o.items():
            walk(v, f"{path}.{k}", beat)
    elif isinstance(o, list):
        for n, v in enumerate(o):
            walk(v, f"{path}[{n}]", beat)


for name in narrate.CHAPTERS:
    walk(json.loads((ROOT / "data" / f"{name}.json").read_text()), name, None)
