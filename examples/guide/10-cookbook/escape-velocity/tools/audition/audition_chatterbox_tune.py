"""Chatterbox tuning grid: render the audition lines per setting, 24 kHz WAVs.

  python tools/audition/audition_chatterbox_tune.py <lines.json> <out dir> <label>:<exaggeration>:<cfg_weight>[:<reference.wav>] ...

Writes <out dir>/cb-<label>/<beat>-<i>.wav per line. No reference = Chatterbox's built-in voice.
The seed is fixed per line, so settings are compared on the same draw where the sampler allows it.
Needs narrate.py's environment; the first run downloads the weights, about 3 GB.
"""
from __future__ import annotations

import json
import sys
from pathlib import Path

import torch
import torchaudio as ta
from chatterbox.tts import ChatterboxTTS

if len(sys.argv) < 4:
    sys.exit(__doc__)
lines = json.loads(Path(sys.argv[1]).read_text())
out = Path(sys.argv[2])
device = "mps" if torch.backends.mps.is_available() else "cpu"
model = ChatterboxTTS.from_pretrained(device=device)
builtin = model.conds
for spec in sys.argv[3:]:
    label, exag, cfg, *ref = spec.split(":")
    d = out / f"cb-{label}"
    d.mkdir(parents=True, exist_ok=True)
    if not ref:
        model.conds = builtin
    for key, text in lines.items():
        torch.manual_seed(1)
        wav = model.generate(text, audio_prompt_path=ref[0] if ref else None, exaggeration=float(exag),
                             cfg_weight=float(cfg))
        ta.save(str(d / (key.replace("/", "-") + ".wav")), wav.cpu(), model.sr)
    print(label, exag, cfg, "done", flush=True)
