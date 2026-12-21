"""Lossless stereo soundtrack for the YouTube master, mixed exactly as the deck plays it.

  python tools/final_mix.py <music-wav dir> <out.wav> [<offset ms>] [<act>=<offset ms> ...]

Same stems, times and gains as the deck in PowerPoint (effects x0.5, act tracks at 80%): every
narration line and effect at x0.5 on the model clock, and each act's music from its stereo master
at x0.757. <music-wav dir> is where `python tools/score.py --wav DIR` kept each act's
<act>-music-stereo.wav. The stereo music is level-matched to the mono track it was folded into, so
the voice-to-music balance is the deck's. <offset ms> shifts everything (to land on the video's
frames), and <act>=<offset ms> shifts one act instead (first slide names). The result is a 32-bit
float WAV for scripts/video/master.py. Needs numpy, scipy, and presentlib for tools/timeline.py.
"""
from __future__ import annotations

import sys
from pathlib import Path

import numpy as np
from scipy.io import wavfile
from scipy.signal import resample_poly

sys.path.insert(0, str(Path(__file__).resolve().parent))
from narrate import ROOT, k_weight, loudness  # noqa: E402
import score  # noqa: E402
import timeline  # noqa: E402

if len(sys.argv) < 3:
    sys.exit(__doc__)
music_dir, out = Path(sys.argv[1]), Path(sys.argv[2])
offset = next((float(a) for a in sys.argv[3:] if "=" not in a), 0.0)
per_act = {a.split("=")[0]: float(a.split("=")[1]) for a in sys.argv[3:] if "=" in a}

SR = 44100
tl = timeline.build()
n = int((tl["totalMs"] + 2000) / 1000 * SR)
mix = np.zeros((2, n))
act_of = {s["name"]: a[0]["name"] for a in score.acts(tl) for s in a}
unknown = set(per_act) - set(act_of.values())
assert not unknown, f"no such act: {unknown}"


def shift_of(act: str) -> int:
    return int(round(per_act.get(act, offset) / 1000 * SR))


def add(i: int, y: np.ndarray) -> None:
    """Add (2, m) or (m,) samples at index i, trimming anything before 0 or past the end."""
    y = np.atleast_2d(y)
    if i < 0:
        y, i = y[:, -i:], 0
    y = y[:, : n - i]
    mix[:, i:i + y.shape[1]] += y


def wav(path: Path) -> np.ndarray:
    rate, y = wavfile.read(path)
    y = y.astype(np.float64) / 32768
    if y.ndim == 1 and rate != SR:
        y = resample_poly(y, SR, rate)
    return y


for x in tl["sounds"]:  # every narration line and effect, wherever the deck carries it
    y = wav(ROOT / x["file"]) * 0.5
    i = int(x["at"] / 1000 * SR) + shift_of(act_of[x["slide"]])
    add(i, y)

for slides in score.acts(tl):
    name = slides[0]["name"]
    m = wav(music_dir / f"{name}-music-stereo.wav").T  # (2, samples), act clock
    mono = m.mean(0)
    zm = np.mean(k_weight(mono, SR) ** 2)
    zs = np.mean(k_weight(m[0], SR) ** 2) + np.mean(k_weight(m[1], SR) ** 2)
    m = m * np.sqrt(2 * zm / zs) * 10 ** (score.PPT_BED_GAIN_DB / 20)
    shift = shift_of(name)
    a = int(slides[0]["content"] / 1000 * SR) + shift
    stop = int(slides[-1]["end"] / 1000 * SR) + shift
    add(a, m[:, : stop - a])

mix = mix[:, : int(tl["totalMs"] / 1000 * SR) + SR]
wavfile.write(out, SR, mix.T.astype(np.float32))
print(f"{out}: {mix.shape[1] / SR:.1f} s stereo, {loudness(mix.mean(0), SR):.1f} LUFS (mono fold), "
      f"peak {20 * np.log10(np.abs(mix).max()):.1f} dBFS, offset {offset:+.1f} ms, per act {per_act}")
