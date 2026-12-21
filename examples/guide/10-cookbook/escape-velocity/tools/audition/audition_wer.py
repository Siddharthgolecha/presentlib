"""Whistle word error rate of each audition voice, line by line.

  python tools/audition/audition_wer.py <lines.json> <raw dir> [<voice dir name> ...]

Transcribes <raw dir>/<name>/<beat>-<i>.wav for every line in <lines.json> and every voice folder
(all of them by default), prints each voice's WER and the lines above 8%. Both sides go through
narrate.py's spoken() first, so numbers are compared as words. Uses scripts/video/stt.py, so run it
with a Python environment that has `needle`, `numpy` and `scipy`; tools/keywords.txt lists the
names Whistle is told to expect.
"""
from __future__ import annotations

import json
import re
import sys
from pathlib import Path

TOOLS = Path(__file__).resolve().parent.parent
REPO = TOOLS.parent.parents[3]
sys.path.insert(0, str(TOOLS))
sys.path.insert(1, str(REPO / "scripts" / "video"))
from stt import load16, read_keywords  # noqa: E402  (sets Whistle up offline, telemetry off)
import needle  # noqa: E402
import narrate as nar  # noqa: E402

if len(sys.argv) < 3:
    sys.exit(__doc__)
KEYWORDS = read_keywords(TOOLS / "keywords.txt")
lines = json.loads(Path(sys.argv[1]).read_text())
raw = Path(sys.argv[2])
US = {"kilometers": "kilometres", "meters": "metres", "centimeters": "centimetres", "kilometer": "kilometre",
      "aluminum": "aluminium", "center": "centre", "naught": "nought"}


def norm(t):
    t = nar.spoken(t).lower().replace("-", " ").replace("’", "'")
    return [US.get(w, w) for w in re.sub(r"[^a-z' ]", " ", t).split()]


def wer(ref, hyp):
    d = list(range(len(hyp) + 1))
    for i, r in enumerate(ref, 1):
        prev, d[0] = d[0], i
        for j, h in enumerate(hyp, 1):
            cur = min(d[j] + 1, d[j - 1] + 1, prev + (r != h))
            prev, d[j] = d[j], cur
    return d[len(hyp)] / max(1, len(ref))


w = needle.Whistle()
names = sys.argv[3:] or sorted(p.name for p in raw.iterdir() if p.is_dir())
for name in names:
    errs, words, notes = 0.0, 0, []
    for key, ref in lines.items():
        hyp = w.transcribe(load16(str(raw / name / (key.replace("/", "-") + ".wav"))), language="en",
                           keywords=KEYWORDS)["text"].strip()
        r, h = norm(ref), norm(hyp)
        e = wer(r, h)
        errs += e * len(r)
        words += len(r)
        if e > 0.08:
            notes.append(f"{key} {e:.0%}: {hyp}")
    print(f"{name:22s} WER {errs / words:5.1%}", flush=True)
    for n in notes:
        print("    " + n, flush=True)
