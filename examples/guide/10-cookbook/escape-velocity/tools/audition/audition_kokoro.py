"""Render the audition lines with Kokoro-82M (hexgrad's PyTorch pipeline), 24 kHz WAVs.

  python tools/audition/audition_kokoro.py <lines.json> <out dir> <voice>=<speed> ...

Writes <out dir>/kokoro-<voice>/<beat>-<i>.wav per line. A voice name's first letter picks the
accent (a = American, b = British). Needs `pip install kokoro soundfile numpy`; the first run
downloads hexgrad/Kokoro-82M from Hugging Face.
"""
from __future__ import annotations

import json
import sys
from pathlib import Path

import numpy as np
import soundfile as sf
from kokoro import KPipeline

if len(sys.argv) < 4:
    sys.exit(__doc__)
lines = json.loads(Path(sys.argv[1]).read_text())
out = Path(sys.argv[2])
pipes = {}
for spec in sys.argv[3:]:
    voice, speed = spec.split("=")
    lang = voice[0]  # a = American, b = British
    pipe = pipes.setdefault(lang, KPipeline(lang_code=lang, repo_id="hexgrad/Kokoro-82M"))
    d = out / f"kokoro-{voice}"
    d.mkdir(parents=True, exist_ok=True)
    for key, text in lines.items():
        parts = [np.asarray(a, dtype=np.float32) for _, _, a in pipe(text, voice=voice, speed=float(speed),
                                                                       split_pattern=None)]
        sf.write(d / (key.replace("/", "-") + ".wav"), np.concatenate(parts), 24000)
    print(voice, speed, "done", flush=True)
