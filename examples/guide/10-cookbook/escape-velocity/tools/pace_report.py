"""Pace and pauses per clip from audio/words.json and the spoken text.

  python tools/pace_report.py

Prints the film's median speaking rate and its gaps after full stops and commas, then every clip
that runs faster than 215 or slower than 140 words a minute, pauses more than 450 ms where the text
has no punctuation, or leaves less than 350 ms after a full stop, and the commas with no audible
gap. Run tools/align.py first. Needs narrate.py's numpy and scipy.
"""
from __future__ import annotations

import json
import re
import statistics as st
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import align  # noqa: E402

ROOT = align.ROOT
W = json.load(open(ROOT / "audio" / "words.json"))["clips"]
N = json.load(open(ROOT / "audio" / "narration.json"))["clips"]
rows, stops, commas = [], [], []
for key, c in W.items():
    words = c["words"]
    say = N[key]["spoken"]
    # punctuation after each spoken word, in order
    toks = re.findall(r"[A-Za-z']+|[.,!?]", re.sub(r"-", " ", say))
    punct, k = [""] * len(words), -1
    for t in toks:
        if t in {".", ",", "!", "?"}:
            if k >= 0:
                punct[k] = t
        elif align.words(t):
            k += 1
    dur = (words[-1][2] - words[0][1]) / 1000
    wpm = len(words) / dur * 60
    gaps = [(words[n + 1][1] - words[n][2], punct[n], words[n][0], words[n + 1][0]) for n in range(len(words) - 1)]
    long_mid = [g for g in gaps if g[1] == "" and g[0] > 450]
    tight_stop = [g for g in gaps if g[1] in {".", "!", "?"} and g[0] < 350]
    tight_comma = [g for g in gaps if g[1] == "," and g[0] < 60]
    commas += [g[0] for g in gaps if g[1] == ","]
    stops += [g[0] for g in gaps if g[1] in {".", "!", "?"}]
    rows.append((key, len(words), wpm, long_mid, tight_stop, tight_comma))
print(f"pace: median {st.median(r[2] for r in rows):.0f} wpm, range {min(r[2] for r in rows):.0f}-"
      f"{max(r[2] for r in rows):.0f}")
print(f"gap after a full stop: median {st.median(stops):.0f} ms, min {min(stops)} ms; after a comma: median "
      f"{st.median(commas):.0f} ms, {sum(1 for g in commas if g < 60)} of {len(commas)} under 60 ms")
for key, n, wpm, lm, ts, tc in sorted(rows, key=lambda r: -r[2]):
    if wpm > 215 or wpm < 140 or lm or ts:
        print(f"{key}: {n} words, {wpm:.0f} wpm" + "".join(f"; pause {g[0]} ms in '{g[2]} {g[3]}'" for g in lm)
              + "".join(f"; only {g[0]} ms after '{g[2]}.'" for g in ts))
print("commas with no audible gap:", ", ".join(f"{k} '{g[2]},'" for k, *_, tc in rows for g in tc[:1]))
