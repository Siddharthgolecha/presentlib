"""Place each slide's narration at its time in the video, and the effects under it.

  python video/mix.py video/starts.json <total_ms> <out.wav> [video/sfx.json]

Writes a 44.1 kHz stereo float WAV for scripts/video/master.py; total_ms is timeline.json's totalMs.
With sfx.json, the effects from <work>/sfx are mixed in and ducked 9 dB while the narrator speaks,
and the effects alone are also written to <work>/export/fx-only.wav for checking."""
import json, sys
from pathlib import Path
import numpy as np
from scipy.io import wavfile
from scipy.signal import resample_poly
import paths
starts = json.loads(Path(sys.argv[1]).read_text())
SR = 44100
out = np.zeros(int(float(sys.argv[2]) * SR / 1000) + SR)
for name, at in starts.items():
    rate, y = wavfile.read(paths.CLIPS / f"{name}.wav")
    y = resample_poly(y.astype(np.float64) / 32768, SR // 22050, 1) if rate == 22050 else y.astype(np.float64) / 32768
    i = int(round(at * SR / 1000))
    out[i:i + len(y)] += y
out = out[:int(float(sys.argv[2]) * SR / 1000)]
out = np.stack([out, out], 1)  # mono voice on both channels
fx = np.zeros_like(out)
if len(sys.argv) > 4:  # effects: sfx.json [[name, at_ms], ...], stereo WAVs in sfx/
    for name, at in json.loads(Path(sys.argv[4]).read_text()):
        rate, y = wavfile.read(paths.SFX / f"{name}.wav")
        i = int(round(at * SR / 1000))
        n = min(len(y), len(fx) - i)
        fx[i:i + n] += y[:n]
    # duck the effects 9 dB while the narrator speaks: in place 100 ms before a phrase, back 300 ms after
    from scipy.ndimage import maximum_filter1d, uniform_filter1d
    w = int(0.02 * SR)
    v = out[:, 0]
    rms = np.sqrt(np.maximum(uniform_filter1d(v ** 2, w), 0))
    active = (rms > 10 ** (-40 / 20)).astype(float)
    shift = int(0.1 * SR)
    active = maximum_filter1d(active, int(0.4 * SR), origin=-(int(0.4 * SR) // 2) + shift)  # -100 ms .. +300 ms
    active = uniform_filter1d(active, int(0.08 * SR))
    fx *= (1 - (1 - 10 ** (-9 / 20)) * active)[:, None]
    paths.EXPORT.mkdir(parents=True, exist_ok=True)
    wavfile.write(paths.EXPORT / "fx-only.wav", SR, fx.astype(np.float32))
out = out + fx
wavfile.write(sys.argv[3], SR, out.astype(np.float32))
print(f"{len(starts)} clips, {len(out) / SR:.2f} s, peak {20 * np.log10(np.abs(out).max()):.1f} dBFS")
