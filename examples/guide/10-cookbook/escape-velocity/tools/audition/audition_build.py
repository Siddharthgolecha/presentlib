"""One audition WAV per voice: the four lines, each trimmed and matched to -23 LUFS, 0.8 s apart.
No limiting or peak capping, so every voice is heard as the model made it.

  python tools/audition/audition_build.py <lines.json> <raw dir> <out dir> <name>=<label> ...

<raw dir>/<name>/ holds one WAV per line, as audition_chatterbox.py, audition_chatterbox_tune.py
and audition_kokoro.py write them; each <name>=<label> becomes <out dir>/<nn>-<label>.wav, numbered
in the order given. Needs narrate.py's numpy and scipy.
"""
from __future__ import annotations

import json
import sys
from pathlib import Path

import numpy as np
from scipy.io import wavfile
from scipy.signal import resample_poly

sys.path.insert(0, str(Path(__file__).resolve().parent.parent))
from narrate import loudness, trim  # noqa: E402

if len(sys.argv) < 5:
    sys.exit(__doc__)
SR, TARGET = 44100, -23.0
lines = json.loads(Path(sys.argv[1]).read_text())
raw, out = Path(sys.argv[2]), Path(sys.argv[3])
out.mkdir(parents=True, exist_ok=True)
for n, spec in enumerate(sys.argv[4:], 1):
    name, label = spec.split("=")
    parts = []
    for key in lines:
        r, y = wavfile.read(raw / name / (key.replace("/", "-") + ".wav"))
        y = y.astype(np.float64) / (32768 if y.dtype == np.int16 else 1)
        y = trim(y.mean(1) if y.ndim > 1 else y, r)
        y = resample_poly(y, SR, r) if r != SR else y
        parts += [y * 10 ** ((TARGET - loudness(y, SR)) / 20), np.zeros(int(0.8 * SR))]
    y = np.concatenate(parts)
    peak = np.abs(y).max()
    assert peak < 0.95, f"{name} would clip at {TARGET} LUFS (peak {20 * np.log10(peak):.1f} dBFS)"
    path = out / f"{n:02d}-{label}.wav"
    wavfile.write(path, SR, (y * 32767).round().astype(np.int16))
    print(f"{path.name:40s} {len(y) / SR:5.1f} s, peak {20 * np.log10(peak):5.1f} dBFS")
