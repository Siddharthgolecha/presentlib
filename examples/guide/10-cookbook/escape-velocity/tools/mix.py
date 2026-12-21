"""Simulate PowerPoint's movie soundtrack for the film from its timeline (mono, 44.1 kHz).

  python tools/mix.py <out.wav> [--report]

Every sound plays when tools/timeline.py says it does and is cut at the end of its slide. Each act's
track (audio/acts/*.mp3) starts at its slide's content time and is cut at the end of the last slide
it spans. Gains measured on PowerPoint's exports: effect sounds x0.5, background audio x0.757
(volume 80000). The narration and the effects score.py mixes into an act's track are already in
that track, so the mix adds only the sounds that play on their own elements. --report prints the
mix's loudness, then, slide by slide, the narration against the act track that carries it.

tools/check_export.py runs this script and compares its mix with an exported movie. Needs numpy,
scipy and ffmpeg.
"""
from __future__ import annotations

import subprocess
import sys
from pathlib import Path

import numpy as np
from scipy.io import wavfile
from scipy.signal import resample_poly

sys.path.insert(0, str(Path(__file__).resolve().parent))
from narrate import ROOT, loudness  # noqa: E402
import timeline  # noqa: E402

if len(sys.argv) < 2:
    sys.exit(__doc__)
out = Path(sys.argv[1])

SR = 44100
FX_GAIN, BED_GAIN = 0.5, 0.757
tl = timeline.build()
n = int(tl["totalMs"] / 1000 * SR) + SR
voice = np.zeros(n)
fx = np.zeros(n)
on_elements = np.zeros(n)
bed = np.zeros(n)


def load(path: Path) -> np.ndarray:
    if path.suffix == ".mp3":
        raw = subprocess.run(["ffmpeg", "-v", "error", "-i", str(path), "-f", "f32le", "-ac", "1", "-ar", str(SR), "-"],
                             check=True, capture_output=True).stdout
        return np.frombuffer(raw, dtype=np.float32).astype(np.float64)
    rate, y = wavfile.read(path)
    y = y.astype(np.float64) / (32768 if y.dtype == np.int16 else 1)
    if y.ndim > 1:
        y = y.mean(1)
    if rate != SR:
        from math import gcd
        g = gcd(rate, SR)
        y = resample_poly(y, SR // g, rate // g)
    return y


cache: dict = {}
for x in tl["sounds"]:
    y = cache.setdefault(x["file"], load(ROOT / x["file"]))
    i = int(x["at"] / 1000 * SR)
    end = int(next(s["end"] for s in tl["slides"] if s["name"] == x["slide"]) / 1000 * SR)
    y = y[: max(0, end - i)]
    (voice if x["kind"] == "voice" else fx)[i:i + len(y)] += y * FX_GAIN
    if x["where"] == "element":
        on_elements[i:i + len(y)] += y * FX_GAIN

slides = tl["slides"]
starts = [i for i, s in enumerate(slides) if s["music"]]
for k, i in enumerate(starts):
    span = int(slides[i]["musicSlides"])
    stop_ms = slides[i + span - 1]["end"]
    y = load(ROOT / slides[i]["music"])
    a = int(slides[i]["content"] / 1000 * SR)
    b = int(stop_ms / 1000 * SR)
    y = y[: b - a]
    bed[a:a + len(y)] += y * BED_GAIN

mix = on_elements + bed
wavfile.write(out, SR, mix.astype(np.float32))
if "--report" in sys.argv:
    print(f"total {tl['totalMs'] / 1000:.1f} s; mix {loudness(mix, SR):.1f} LUFS, "
          f"peak {20 * np.log10(np.abs(mix).max()):.1f} dBFS")
    print(f"voice {loudness(voice, SR):.1f}, effects {loudness(fx, SR):.1f}, act tracks {loudness(bed, SR):.1f} LUFS")
    # the narration against the act track that carries it (score, voice and mixed effects), in 3 s windows
    win = 3 * SR
    rows = []
    for s in slides:
        a, b = int(s["content"] / 1000 * SR), int(s["end"] / 1000 * SR)
        v, m_ = voice[a:b], bed[a:b]
        if b - a < win:
            continue
        lv, lm = loudness(v, SR), loudness(m_, SR)
        rows.append((s["name"], lv, lm, loudness(fx[a:b], SR) if np.abs(fx[a:b]).max() > 0 else float("nan")))
    for name, lv, lm, lf in rows:
        print(f"  {name:15s} voice {lv:6.1f}  track {lm:6.1f}  (voice - track {lv - lm:5.1f} LU)  effects {lf:6.1f}")
