"""Compare a mix WAV (folded to mono) with an MP4's audio, act by act: lag, gain, residual.

  python tools/compare_mix.py <mix.wav> <movie.mp4>

<mix.wav> is a mono or stereo WAV on the film's clock, such as mix.py or final_mix.py writes. Use it to check
the soundtrack against PowerPoint's export before mastering, or the master after it. Needs numpy,
scipy, ffmpeg, and presentlib for tools/timeline.py.
"""
from __future__ import annotations

import subprocess
import sys
from math import gcd
from pathlib import Path

import numpy as np
from scipy.io import wavfile
from scipy.signal import fftconvolve, resample_poly

sys.path.insert(0, str(Path(__file__).resolve().parent))
import score  # noqa: E402
import timeline  # noqa: E402
from narrate import loudness  # noqa: E402

if len(sys.argv) != 3:
    sys.exit(__doc__)
SR = 44100
rate, samples = wavfile.read(sys.argv[1])
mx = samples.astype(np.float64)
if samples.dtype.kind in "iu":
    midpoint = 2 ** (np.iinfo(samples.dtype).bits - 1)
    if samples.dtype.kind == "u":
        mx -= midpoint
    mx /= midpoint
if mx.ndim == 2:
    mx = mx.mean(axis=1)
if rate != SR:
    divisor = gcd(rate, SR)
    mx = resample_poly(mx, SR // divisor, rate // divisor)
raw = subprocess.run(["ffmpeg", "-v", "error", "-i", sys.argv[2], "-vn", "-f", "f32le", "-ac", "1", "-ar", str(SR), "-"],
                     check=True, capture_output=True).stdout
ex = np.frombuffer(raw, dtype=np.float32).astype(np.float64)
tl = timeline.build()
print(f"mix {len(mx) / SR:.1f} s {loudness(mx, SR):.2f} LUFS; mp4 audio {len(ex) / SR:.1f} s {loudness(ex, SR):.2f} LUFS")
for slides in score.acts(tl):
    a, b = int(slides[0]["content"] / 1000 * SR) + SR, int(slides[-1]["end"] / 1000 * SR) - SR
    ref = mx[a:b]
    seg = ex[a - SR // 5: b + SR // 5]
    c = fftconvolve(seg, ref[::-1], mode="valid")
    k = int(np.argmax(c))
    lag = (k - SR // 5) * 1000 / SR
    e = seg[k:k + len(ref)]
    g = float(np.dot(e, ref) / np.dot(ref, ref))
    res = e - g * ref
    print(f"  {slides[0]['name']:15s} lag {lag:+6.1f} ms  gain {20 * np.log10(g):+5.2f} dB  "
          f"residual {10 * np.log10(np.mean(res ** 2) / np.mean(e ** 2)):6.1f} dB")
