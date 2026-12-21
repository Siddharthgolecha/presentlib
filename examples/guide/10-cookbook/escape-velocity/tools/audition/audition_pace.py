"""Words per minute of each audition voice (edge silence trimmed as narrate.py does).

  python tools/audition/audition_pace.py <lines.json> <raw dir>

Prints one row per voice folder in <raw dir>. Needs narrate.py's numpy and scipy.
"""
from __future__ import annotations

import json
import sys
from pathlib import Path

import numpy as np
from scipy.io import wavfile

sys.path.insert(0, str(Path(__file__).resolve().parent.parent))
from narrate import trim  # noqa: E402

if len(sys.argv) != 3:
    sys.exit(__doc__)
lines = json.loads(Path(sys.argv[1]).read_text())
words = sum(len(t.split()) for t in lines.values())
for d in sorted(Path(sys.argv[2]).iterdir()):
    secs = 0.0
    for key in lines:
        r, y = wavfile.read(d / (key.replace("/", "-") + ".wav"))
        y = y.astype(np.float64) / (32768 if y.dtype == np.int16 else 1)
        secs += len(trim(y, r)) / r
    print(f"{d.name:22s} {words / secs * 60:6.1f} WPM ({secs:5.1f} s)")
