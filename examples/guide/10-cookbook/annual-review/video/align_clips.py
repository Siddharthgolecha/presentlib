"""Force-align each narration clip against its spoken text with the film's aligner: words.json.

  python video/align_clips.py

Captions and the speech check use the word times. Needs torch and torchaudio (the chatterbox
environment); the first run downloads torchaudio's WAV2VEC2_ASR_BASE_960H model, about 360 MB."""
import json, sys
from pathlib import Path
import numpy as np
from scipy.io import wavfile
import paths  # noqa: E402
import align
import torch, torchaudio
HERE = paths.HERE
clips = json.loads((HERE / "clips.json").read_text())
torch.set_num_threads(4)
bundle = torchaudio.pipelines.WAV2VEC2_ASR_BASE_960H
model, labels = bundle.get_model().eval(), list(bundle.get_labels())
out, unsure = {}, []
for name, c in clips.items():
    rate, y = wavfile.read(paths.CLIPS / f"{name}.wav")
    y = y.astype(np.float64) / 32768.0
    said = align.words(c["spoken"])
    timed = align.align(model, labels, y, rate, said)
    unsure += [f"{name}: {w!r} at {a/1000:.2f} s ({p:.2f})" for w, a, _, p in timed if p < align.UNSURE and len(w) >= 4]
    out[name] = [[w, a, b] for w, a, b, _ in timed]
    gaps = [timed[i+1][1] - timed[i][2] for i in range(len(timed) - 1)]
    print(f"{name}: {len(timed)} words, longest gap {max(gaps or [0])} ms")
(HERE / "words.json").write_text(json.dumps(out))
print("unsure:\n  " + "\n  ".join(unsure) if unsure else "no unsure words")
