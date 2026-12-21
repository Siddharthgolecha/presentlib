"""Intro and outro effects for the annual review video, synthesized in code (no samples).

  python video/effects.py

Writes <work>/sfx/<name>.wav (stereo, 44.1 kHz) and sfx.json, [[name, at_ms], ...], placed on the
slide times in timeline.json. Deterministic. Run it after timing.py; needs numpy and scipy."""
import json
import sys
from pathlib import Path

import numpy as np
from scipy.io import wavfile

import paths  # noqa: E402
from sfx import SR, band, bell, noise, place, room, sweep_band, t, thump  # noqa: E402
from narrate import loudness  # noqa: E402

HERE = paths.HERE
OUT = paths.SFX
OUT.mkdir(parents=True, exist_ok=True)
tl = {s["name"]: s for s in json.loads((HERE / "timeline.json").read_text())["slides"]}
total_ms = json.loads((HERE / "timeline.json").read_text())["totalMs"]
voice = json.loads((HERE / "starts.json").read_text())
clips = json.loads((HERE / "clips.json").read_text())

# D major 9: warm and unhurried
D2, D3, A3, Fs4, Cs5, E5 = 73.42, 146.83, 220.0, 369.99, 554.37, 659.26
CHORD = (D3, A3, Fs4, Cs5, E5)


def pad(secs, attack, decay, detune=0.0, chord=CHORD):
    """A soft chord: sines with a little second harmonic and slow vibrato; attack then exponential decay."""
    tt = t(secs)
    y = np.zeros_like(tt)
    for k, f in enumerate(chord):
        f = f + detune * (1 if k % 2 else -1)
        phase = 2 * np.pi * np.cumsum(f * (1 + 0.002 * np.sin(2 * np.pi * (0.3 + 0.07 * k) * tt + k))) / SR
        y += (np.sin(phase) + 0.25 * np.sin(2 * phase)) / (1 + 0.35 * k)
    return y * np.minimum(1, tt / attack) ** 2 * np.exp(-np.maximum(0, tt - attack) / decay)


def whoosh(secs, f0, f1, peak_at, seed, tail=0.35):
    """Air moving past: pink noise through a gliding band, swelling to peak_at (0..1 of secs), then falling away."""
    n = noise(secs + tail, seed, "pink")
    y = sweep_band(n, f0, f1, q=1.3) + 0.5 * band(noise(secs + tail, seed + 50, "pink"), None, 140, 2)
    x = t(secs + tail) / secs
    return y * np.clip(x / peak_at, 0, 1) ** 2.2 * np.exp(-np.maximum(0, x - peak_at) * secs / 0.22)


def sparkle(notes, gap, secs):
    return place(secs, [(k * gap, bell(f, secs - k * gap) * (0.8 ** k)) for k, f in enumerate(notes)])


def stereo(make):
    """Two decorrelated renders of one sound, one per channel."""
    a, b = make(0), make(1)
    n = max(len(a), len(b))
    return np.stack([np.pad(a, (0, n - len(a))), np.pad(b, (0, n - len(b)))], 1)


def level(y, lufs, peak_db):
    y = y * 10 ** ((lufs - loudness(y.mean(1), SR)) / 20)
    p = np.abs(y).max()
    if p > 10 ** (peak_db / 20):
        y *= 10 ** (peak_db / 20) / p
    f = int(0.03 * SR)
    y[-f:] *= np.linspace(1, 0, f)[:, None]
    return y


def dur(name):
    s = tl[name]
    return (s["content"] - s["start"]) / 1000


made, cues = {}, []

# 1. fade from black: an airy swell that blooms into the chord as the night map arrives
fade_in = tl["open"]["content"] / 1000
made["intro-swell"] = level(stereo(lambda c: room(place(fade_in + 4.0, [
    (0, 0.45 * whoosh(fade_in, 400, 4500, 0.97, 10 + c, tail=0.5)),
    (max(0, fade_in - 0.8), pad(4.8, 0.8, 0.9, detune=0.5 * (2 * c - 1))),
    (fade_in - 0.02, 0.35 * sparkle((1174.66, 1479.98, 1760.0), 0.09, 3.2))]),
    1.8, 3 + c, 0.5)), -23, -9)
cues.append(["intro-swell", 0])

# 2. the zoom into the largest block: a rising whoosh that peaks as the block fills the frame
made["zoom-in"] = level(stereo(lambda c: room(whoosh(dur("title"), 300, 5200, 0.9, 20 + c), 0.9, 5 + c, 0.35)), -24, -9)
cues.append(["zoom-in", tl["title"]["start"]])

# 3. the title lands: a soft low hit with a bell shimmer (the narrator starts 300 ms later, so it decays fast)
def hit(c):
    body = 0.9 * thump(D2 * 0.75, 1.4, 0.6)
    click = 0.25 * band(noise(0.09, 31 + c), 150, 2200) * np.exp(-t(0.09) * 40)
    shimmer = 0.22 * sparkle((587.33, 880.0, 1174.66), 0.05, 2.6)
    return room(place(2.6, [(0, body), (0, click), (0.01, shimmer)]), 1.6, 7 + c, 0.4)
made["title-hit"] = level(stereo(hit), -23, -8)
cues.append(["title-hit", tl["title"]["content"]])

# 4. the pull-back to the cover: the zoom reversed
made["pull-back"] = level(stereo(lambda c: room(whoosh(dur("cover"), 4200, 350, 0.45, 40 + c), 0.9, 9 + c, 0.35)), -26, -11)
cues.append(["pull-back", tl["cover"]["start"]])

# 5. into the closing page: a lighter whoosh
made["close-in"] = level(stereo(lambda c: room(whoosh(dur("close"), 500, 3800, 0.8, 60 + c), 0.8, 11 + c, 0.35)), -28, -13)
cues.append(["close-in", tl["close"]["start"]])

# 6. the white page shrinks back into the treemap, then dissolves into the five blocks
made["zoom-out"] = level(stereo(lambda c: room(whoosh(dur("end"), 4500, 300, 0.75, 80 + c), 0.9, 13 + c, 0.35)), -25, -10)
cues.append(["zoom-out", tl["end"]["start"]])
made["dissolve"] = level(stereo(lambda c: room(sparkle((1760.0, 1479.98, 1174.66, 880.0), 0.07, 2.4), 1.4, 15 + c, 0.5)), -29, -15)
cues.append(["dissolve", tl["end"]["content"] + 250])

# 7. after the last line: the chord again, ringing out to the end of the video
end_voice = voice["end"] + clips["end"]["ms"]
ring = (total_ms - end_voice) / 1000 - 0.1
def outro(c):
    chord = pad(ring, 0.35, 1.3, detune=0.5 * (2 * c - 1), chord=(D2, D3, A3, Fs4, Cs5, E5))
    bells = 0.3 * sparkle((587.33, 739.99, 880.0, 1108.73), 0.12, ring)
    y = room(chord + bells, 1.2, 17 + c, 0.45)[: int(ring * SR)]
    y[-int(1.2 * SR):] *= np.linspace(1, 0, int(1.2 * SR)) ** 2  # gone by the last frame
    return y
made["outro"] = level(stereo(outro), -23, -9)
cues.append(["outro", end_voice + 120])

for name, y in made.items():
    wavfile.write(OUT / f"{name}.wav", SR, y.astype(np.float32))
(HERE / "sfx.json").write_text(json.dumps(cues))
for name, at in cues:
    print(f"{name:12} at {at / 1000:7.2f} s, {len(made[name]) / SR:4.1f} s")
