"""Where PowerPoint actually played each element sound: subtract the act tracks from the export's
audio and cross-correlate each element sound against what remains.

  python tools/element_sync.py <export.mp4> [<act>=<track lag ms> ...]

Each offset says where an act's track plays against the model, as check_export.py prints it.
Use the first slide name of the act. Omitted offsets default to 0 ms. The act tracks are read from audio/acts/*.mp3, the
files the deck carries. Needs numpy, scipy, ffmpeg, and presentlib for tools/timeline.py.
"""
from __future__ import annotations

import subprocess
import sys
from math import isfinite
from pathlib import Path

import numpy as np
from scipy.io import wavfile
from scipy.signal import fftconvolve, resample_poly

sys.path.insert(0, str(Path(__file__).resolve().parent))
from narrate import ROOT  # noqa: E402
import score  # noqa: E402
import timeline  # noqa: E402

if len(sys.argv) < 2:
    sys.exit(__doc__)
SR = 44100
offsets = {}
for arg in sys.argv[2:]:
    name, sep, raw_offset = arg.partition("=")
    try:
        offset = float(raw_offset)
    except ValueError:
        sys.exit(f"Expected <act>=<lag ms>, got {arg!r}")
    if not name or not sep or not isfinite(offset) or name in offsets:
        sys.exit(f"Expected a unique act name and finite lag, got {arg!r}")
    offsets[name] = offset
tl = timeline.build()
acts = score.acts(tl)
lag = {slides[0]["name"]: 0.0 for slides in acts}
if unknown := offsets.keys() - lag.keys():
    sys.exit(f"Unknown act(s): {', '.join(sorted(unknown))}")
if assumed := [name for name in lag if name not in offsets]:
    print(f"Assuming 0 ms track offset for: {', '.join(assumed)}")
lag.update(offsets)
raw = subprocess.run(["ffmpeg", "-v", "error", "-i", sys.argv[1], "-vn", "-f", "f32le", "-ac", "1", "-ar", str(SR), "-"],
                     check=True, capture_output=True).stdout
ex = np.frombuffer(raw, dtype=np.float32).astype(np.float64)
act_of = {s["name"]: a[0]["name"] for a in acts for s in a}


def wav(p: Path) -> np.ndarray:
    r, y = wavfile.read(p)
    y = y.astype(np.float64) / 32768
    return resample_poly(y, SR, r) if r != SR else y


# the act tracks exactly as the deck carries them (mono MP3s), at their measured lag
T = np.zeros(len(ex))
for slides in acts:
    name = slides[0]["name"]
    raw = subprocess.run(["ffmpeg", "-v", "error", "-i", str(ROOT / "audio/acts" / f"{name}.mp3"), "-f", "f32le",
                          "-ac", "1", "-ar", str(SR), "-"], check=True, capture_output=True).stdout
    y = np.frombuffer(raw, dtype=np.float32).astype(np.float64)
    a = int(round((slides[0]["content"] + score.LEAD_MS + lag[name]) / 1000 * SR))  # file sample 0 is act time LEAD_MS
    b = int(slides[-1]["end"] / 1000 * SR) + SR // 10
    start, stop = max(0, a), min(len(T), b, a + len(y))
    if start < stop:
        T[start:stop] += y[start - a:stop - a]
power = np.dot(T, T)
if power == 0:
    sys.exit("No act-track audio overlaps the export at these offsets")
g = float(np.dot(ex, T) / power)
R = ex - g * T
print(f"track gain in export {20 * np.log10(g):+.2f} dB vs file; residual after removing tracks "
      f"{10 * np.log10(np.mean(R ** 2) / np.mean(ex ** 2)):.1f} dB")
rows = []
for x in tl["sounds"]:
    if x["where"] != "element":
        continue
    y = wav(ROOT / x["file"])[: int(0.6 * SR)] * 0.5
    at = int(x["at"] / 1000 * SR)
    s0 = int(0.25 * SR)
    seg = R[at - s0: at + len(y) + s0]
    c = fftconvolve(seg, y[::-1], mode="valid")
    e = np.sqrt(np.convolve(seg ** 2, np.ones(len(y)), mode="valid") * np.sum(y ** 2)) + 1e-12
    k = int(np.argmax(c / e))
    got = seg[k:k + len(y)]
    gain = np.dot(got, y) / np.dot(y, y)
    rows.append((x["file"].split("/")[-1], act_of[x["slide"]], x["slide"], (k - s0) * 1000 / SR, float((c / e)[k]),
                 20 * np.log10(max(gain, 1e-6))))
good = [r for r in rows if r[4] > 0.6]
print(f"{len(rows)} element sounds, {len(good)} with corr > 0.6")
for a in dict.fromkeys(r[1] for r in rows):
    gg = [r for r in good if r[1] == a]
    if gg:
        v = np.array([r[3] for r in gg])
        gn = np.array([r[5] for r in gg])
        print(f"  {a:15s} {len(gg):2d}/{sum(r[1] == a for r in rows):2d}  lag vs model median {np.median(v):+6.1f} "
              f"[{v.min():+6.1f}, {v.max():+6.1f}] ms  (track {lag[a]:+.0f})  gain {np.median(gn):+5.2f} dB")
for r in [r for r in rows if r[4] <= 0.6]:
    print(f"  weak {r[0]:22s} {r[2]:15s} lag {r[3]:+6.1f} corr {r[4]:.2f}")
