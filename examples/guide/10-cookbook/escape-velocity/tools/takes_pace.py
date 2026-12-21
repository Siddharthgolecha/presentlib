"""Pace of each audition take: words a minute and the longest mid-sentence pause, via tools/align.py.

  python tools/takes_pace.py <takes dir>

Force-aligns every <beat>-<i>-t<n>.wav that audition_takes.py wrote in <takes dir> against the
line's spoken text and writes <takes dir>/pace.json for takes_choose.py: words a minute, the longest
pause between words with no punctuation between them (ms), and the lowest confidence of any word of
four letters or more. Needs align.py's environment (torch, torchaudio, numpy, scipy); the first run
downloads torchaudio's WAV2VEC2_ASR_BASE_960H model, about 360 MB.
"""
from __future__ import annotations

import json
import re
import sys
from pathlib import Path

import numpy as np
import torchaudio
from scipy.io import wavfile

sys.path.insert(0, str(Path(__file__).resolve().parent))
import align  # noqa: E402
import narrate  # noqa: E402

if len(sys.argv) != 2:
    sys.exit(__doc__)
d = Path(sys.argv[1])
plan = json.loads((narrate.ROOT / "data" / "spoken.json").read_text())
ov = plan["overrides"]
caps = {f"{b}/{i}": t for b, i, t in narrate.captions()}
b = torchaudio.pipelines.WAV2VEC2_ASR_BASE_960H
m = b.get_model().eval()
labels = list(b.get_labels())
out = {}
for f in sorted(d.glob("*-t[0-9].wav")):
    beat_i, t = f.stem.rsplit("-t", 1)
    beat, i = beat_i.rsplit("-", 1)
    key = f"{beat}/{i}"
    say = ov.get(key, narrate.spoken(caps[key]))
    rate, y = wavfile.read(f)
    ws = align.align(m, labels, y.astype(np.float64) / 32768, rate, align.words(say))
    toks = re.findall(r"[A-Za-z']+|[.,!?]", say.replace("-", " "))
    punct, k = [""] * len(ws), -1
    for tk in toks:
        if tk in {".", ",", "!", "?"}:
            if k >= 0:
                punct[k] = tk
        elif align.words(tk):
            k += 1
    mid = max([ws[n + 1][1] - ws[n][2] for n in range(len(ws) - 1) if not punct[n]] or [0])
    wpm = len(ws) / ((ws[-1][2] - ws[0][1]) / 1000) * 60
    long_words = [p for w, _, _, p in ws if len(w) >= 4]
    out[f.name] = {"key": key, "take": int(t), "wpm": round(wpm), "midPause": mid,
                   "minConf": round(min(long_words), 2) if long_words else 1}
json.dump(out, open(d / "pace.json", "w"), indent=1)
print(len(out), "takes measured")
