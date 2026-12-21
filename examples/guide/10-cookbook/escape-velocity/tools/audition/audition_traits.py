"""Pace and pitch of audition voices.

  python tools/audition/audition_traits.py <lines.json> <raw dir> <name> ...

Prints each voice's words a minute and its median pitch and pitch range (10th to 90th percentile,
in semitones), from <raw dir>/<name>/. Needs librosa (the Chatterbox environment has it).
"""
from __future__ import annotations

import json
import sys
from pathlib import Path

import librosa
import numpy as np

if len(sys.argv) < 4:
    sys.exit(__doc__)
lines = json.loads(Path(sys.argv[1]).read_text())
raw = Path(sys.argv[2])
words = sum(len(t.split()) for t in lines.values())
for name in sys.argv[3:]:
    secs, f0s = 0.0, []
    for k in lines:
        y, sr = librosa.load(raw / name / (k.replace("/", "-") + ".wav"), sr=16000)
        yt, _ = librosa.effects.trim(y, top_db=45)
        secs += len(yt) / sr
        f0, vf, _ = librosa.pyin(yt, fmin=60, fmax=400, sr=sr, frame_length=1024)
        f0s.append(f0[vf])
    f = np.concatenate(f0s)
    print(f"{name:20s} {words / secs * 60:5.0f} WPM  ({secs:4.1f} s)   pitch median {np.median(f):4.0f} Hz, "
          f"range {12 * np.log2(np.percentile(f, 90) / np.percentile(f, 10)):4.1f} semitones", flush=True)
