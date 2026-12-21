"""Whistle word error rate (numbers left out) for each audition take.

  python tools/takes_wer.py <takes dir>

Transcribes every <beat>-<i>-t<n>.wav that audition_takes.py wrote in <takes dir>, scores it
against the line's spoken text with wer_check.py's rules, and writes <takes dir>/wer.json for
takes_choose.py. Run it with a Python environment that has `needle`, `numpy` and `scipy`.
"""
from __future__ import annotations

import json
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from wer_check import KEYWORDS, ROOT, load16, norm, wer  # noqa: E402  (imports stt, which sets Whistle up)
import needle  # noqa: E402
import narrate  # noqa: E402

if len(sys.argv) != 2:
    sys.exit(__doc__)
d = Path(sys.argv[1])
w = needle.Whistle()
plan = json.loads((ROOT / "data" / "spoken.json").read_text())
ov = plan["overrides"]
caps = {f"{b}/{i}": t for b, i, t in narrate.captions()}
out = {}
for f in sorted(d.glob("*-t[0-9].wav")):
    beat_i, t = f.stem.rsplit("-t", 1)
    beat, i = beat_i.rsplit("-", 1)
    key = f"{beat}/{i}"
    ref = ov.get(key, narrate.spoken(caps[key]))
    hyp = w.transcribe(load16(str(f)), language="en", keywords=KEYWORDS)["text"].strip()
    out[f.name] = {"key": key, "take": int(t), "wer": round(wer(norm(ref), norm(hyp)), 3), "hyp": hyp}
json.dump(out, open(d / "wer.json", "w"), indent=1)
print(len(out), "takes transcribed")
