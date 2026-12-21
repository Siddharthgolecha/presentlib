"""Check PowerPoint's movie export against the timeline the tools predict.

  python tools/check_export.py <export.mp4>

Runs tools/mix.py to simulate the soundtrack, writing $FILM_WORK/film-mix.wav (FILM_WORK defaults to
~/Library/Caches/presentlib-ev/film), then prints: the global offset, each narration clip's measured
offset (cross-correlation within +-300 ms of where timeline.py says it plays), each act's narration
offset, each score cue's offset, how closely the simulated mix matches the export, and the export's
loudness. Each act's narration offset is where its track plays in the export: the <act>=<lag ms>
that element_sync.py and caption_sync.py take. Needs numpy, scipy and ffmpeg.
"""
from __future__ import annotations

import os
import runpy
import subprocess
import sys
from pathlib import Path

import numpy as np
from scipy.signal import fftconvolve

TOOLS = Path(__file__).resolve().parent
WORK = Path(os.environ.get("FILM_WORK") or Path.home() / "Library" / "Caches" / "presentlib-ev" / "film")
sys.path.insert(0, str(TOOLS))
from narrate import ROOT  # noqa: E402
import score  # noqa: E402

if len(sys.argv) != 2:
    sys.exit(__doc__)
mp4 = Path(sys.argv[1])
WORK.mkdir(parents=True, exist_ok=True)
sys.argv = ["mix.py", str(WORK / "film-mix.wav")]
g = runpy.run_path(str(TOOLS / "mix.py"))
voice, fx, bed, SR, tl, loudness, load = g["voice"], g["fx"], g["bed"], g["SR"], g["tl"], g["loudness"], g["load"]
sim = voice + fx + bed

raw = subprocess.run(["ffmpeg", "-v", "error", "-i", str(mp4), "-vn", "-f", "f32le", "-ac", "1", "-ar", str(SR), "-"],
                     check=True, capture_output=True).stdout
ex = np.frombuffer(raw, dtype=np.float32).astype(np.float64)
print(f"export audio {len(ex) / SR:.1f} s, timeline {tl['totalMs'] / 1000:.1f} s")


def lag_of(ref: np.ndarray, at: int, search: int) -> tuple[float, float]:
    """Best lag (ms) of ref inside ex around sample `at`, and the normalized correlation there."""
    a, b = max(0, at - search), min(len(ex), at + len(ref) + search)
    seg = ex[a:b]
    if len(seg) < len(ref):
        return float("nan"), 0.0
    c = fftconvolve(seg, ref[::-1], mode="valid")
    e = np.sqrt(np.convolve(seg ** 2, np.ones(len(ref)), mode="valid") * np.sum(ref ** 2)) + 1e-12
    k = int(np.argmax(c / e))
    return (a + k - at) * 1000 / SR, float((c / e)[k])


# global offset, from 2 s to 40 s
lag, corr = lag_of(sim[SR * 2: SR * 40], SR * 2, SR)
print(f"global offset {lag:+.1f} ms (corr {corr:.2f})")

rows = []
for x in tl["sounds"]:
    if x["kind"] != "voice":
        continue
    clip = load(ROOT / x["file"]) * 0.5
    at = int(x["at"] / 1000 * SR)
    lag, corr = lag_of(clip, at, int(0.3 * SR))
    rows.append((x["file"].split("/")[-1], lag, corr))
lags = np.array([r[1] for r in rows])
print(f"narration: {len(rows)} clips; offset median {np.nanmedian(lags):+.1f} ms, min {np.nanmin(lags):+.1f}, "
      f"max {np.nanmax(lags):+.1f}; outside +-40 ms: {int(np.sum(np.abs(lags) > 40))}; "
      f"corr min {min(r[2] for r in rows):.2f}")
for r in sorted(rows, key=lambda r: -abs(r[1]))[:6]:
    print(f"  {r[0]:22s} {r[1]:+7.1f} ms corr {r[2]:.2f}")

# per act: narration rides in the act tracks, so its lag is the track's alignment
by_file = {r[0]: r for r in rows}
for slides in score.acts(tl):
    names = {s["name"] for s in slides}
    lg = [by_file[x["file"].split("/")[-1]][1] for x in tl["sounds"] if x["kind"] == "voice" and x["slide"] in names]
    print(f"  act {slides[0]['name']:15s} {len(lg):3d} lines, median {np.median(lg):+6.1f} ms, "
          f"spread {np.ptp(lg):5.1f} ms")

slides = tl["slides"]
for i, s in enumerate(slides):
    if not s["music"]:
        continue
    a = int(s["content"] / 1000 * SR)
    for off in (5, 30):
        ref = bed[a + off * SR: a + (off + 8) * SR]
        if len(ref) < 8 * SR or np.abs(ref).max() == 0:
            continue
        lag, corr = lag_of(ref, a + off * SR, int(0.3 * SR))
        print(f"score {s['name']:15s} +{off:2d}s offset {lag:+6.1f} ms corr {corr:.2f}")

n = min(len(ex), len(sim))
res = ex[:n] - sim[:n]
print(f"export {loudness(ex, SR):.1f} LUFS, simulated {loudness(sim, SR):.1f} LUFS, "
      f"residual {loudness(res, SR):.1f} LUFS")
print(f"export peak {20 * np.log10(np.abs(ex).max()):.1f} dBFS")
