"""Render the audition lines with Chatterbox (Resemble AI), 24 kHz WAVs.

  python tools/audition/audition_chatterbox.py <lines.json> <out dir> <name>[:<reference.wav>] ...

Writes <out dir>/chatterbox-<name>/<beat>-<i>.wav per line. A name without a reference uses
Chatterbox's built-in voice. exaggeration and cfg_weight stay at the defaults (0.5), which Resemble
suggests for general narration. Needs narrate.py's environment; the first run downloads the
weights, about 3 GB.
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
try:
    model = ChatterboxTTS.from_pretrained(device=device)
except Exception as e:  # noqa: BLE001
    print("mps failed, using cpu:", e, flush=True)
    device = "cpu"
    model = ChatterboxTTS.from_pretrained(device=device)
print("device", device, flush=True)
for spec in sys.argv[3:]:
    name, _, ref = spec.partition(":")
    d = out / f"chatterbox-{name}"
    d.mkdir(parents=True, exist_ok=True)
    for key, text in lines.items():
        torch.manual_seed(1)
        wav = model.generate(text, audio_prompt_path=ref or None, exaggeration=0.5, cfg_weight=0.5)
        ta.save(str(d / (key.replace("/", "-") + ".wav")), wav.cpu(), model.sr)
    print(name, "done", flush=True)
