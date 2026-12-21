"""What wav2vec2 hears in a clip, decoded greedily: a quick second opinion on a garbled word.

  python video/greedy.py <clip.wav>[@<start_s>,<dur_s>] ...

Needs torch and torchaudio (the chatterbox environment)."""
import sys, numpy as np, torch, torchaudio
from scipy.io import wavfile
from scipy.signal import resample_poly
b = torchaudio.pipelines.WAV2VEC2_ASR_BASE_960H
m, labels = b.get_model().eval(), b.get_labels()
for p in sys.argv[1:]:
    path, _, win = p.partition("@")
    r, y = wavfile.read(path); y = y.astype(np.float64) / 32768
    if win:
        a, d = map(float, win.split(",")); y = y[int(a*r):int((a+d)*r)]
    y = resample_poly(y, 16000, r) if r != 16000 else y
    with torch.inference_mode():
        e, _ = m(torch.from_numpy(y.astype(np.float32))[None])
    ids = e[0].argmax(-1).tolist()
    out, prev = [], None
    for i in ids:
        if i != prev and i != 0: out.append(labels[i])
        prev = i
    print(p.split("/")[-1], ":", "".join(out).replace("|", " ").strip().lower())
