"""Synthesize the film's sound effects: every one is made here from noise and oscillators.

  python tools/sfx.py            # writes audio/sfx/<name>.wav (44.1 kHz mono PCM16)

Each effect belongs to an element (film.js sfx()): it plays on that element's animation, or, for
the repeated effects film.js lists in MIXED_SFX, tools/score.py mixes it into the act's track at
the same moment and gain. PowerPoint plays animation sounds at one fixed gain, so the loudness
written here is the mix: effects sit
well under the narrator (tools/narrate.py targets -15 LUFS), and the few that play over a line
are band-limited away from the voice. Output is deterministic (fixed seeds). Needs numpy, scipy.
"""
from __future__ import annotations

import sys
from pathlib import Path

import numpy as np
from scipy.io import wavfile
from scipy.signal import butter, sosfilt

sys.path.insert(0, str(Path(__file__).resolve().parent))
from narrate import ROOT, loudness  # noqa: E402

SR = 44100
OUT = ROOT / "audio" / "sfx"


# ---------------------------------------------------------------- building blocks
def t(secs: float) -> np.ndarray:
    return np.arange(int(secs * SR)) / SR


def rng(seed: int) -> np.random.Generator:
    return np.random.default_rng(seed)


def noise(secs: float, seed: int, color: str = "white") -> np.ndarray:
    n = int(secs * SR)
    w = rng(seed).standard_normal(n)
    if color == "white":
        return w
    spec = np.fft.rfft(w)
    f = np.fft.rfftfreq(n, 1 / SR)
    f[0] = f[1]
    spec /= np.sqrt(f) if color == "pink" else f
    y = np.fft.irfft(spec, n)
    return y / (np.abs(y).max() + 1e-12)


def band(y: np.ndarray, lo: float | None, hi: float | None, order: int = 4) -> np.ndarray:
    if lo and hi:
        sos = butter(order, [lo, hi], btype="band", fs=SR, output="sos")
    elif lo:
        sos = butter(order, lo, btype="high", fs=SR, output="sos")
    else:
        sos = butter(order, hi, btype="low", fs=SR, output="sos")
    return sosfilt(sos, y)


def sweep_band(y: np.ndarray, f0: float, f1: float, q: float = 1.5, steps: int = 48) -> np.ndarray:
    """Band-pass whose centre glides from f0 to f1 (log), crossfaded in short blocks."""
    out = np.zeros_like(y)
    edges = np.linspace(0, len(y), steps + 1).astype(int)
    win_len = (edges[1] - edges[0]) * 2
    for k in range(steps):
        fc = f0 * (f1 / f0) ** (k / max(1, steps - 1))
        lo, hi = fc / (1 + 1 / q), min(fc * (1 + 1 / q), SR / 2 - 100)
        a, b = max(0, edges[k] - win_len // 4), min(len(y), edges[k + 1] + win_len // 4)
        seg = band(y[a:b], lo, hi, 2)
        w = np.hanning(len(seg))
        out[a:b] += seg * w
    return out


def env(n: int, attack: float, decay: float, curve: float = 4.0) -> np.ndarray:
    """Linear attack, exponential decay over the rest."""
    a = max(1, int(attack * SR))
    e = np.ones(n)
    e[:a] = np.linspace(0, 1, a)
    rest = n - a
    if rest > 0:
        e[a:] = np.exp(-curve * np.arange(rest) / max(1, decay * SR))
    return e


def fade(y: np.ndarray, fin: float = 0.004, fout: float = 0.03) -> np.ndarray:
    y = y.copy()
    a, b = int(fin * SR), int(fout * SR)
    if a:
        y[:a] *= np.linspace(0, 1, a)
    if b:
        y[-b:] *= np.linspace(1, 0, b)
    return y


def room(y: np.ndarray, secs: float, seed: int, mix: float = 0.25, bright: float = 4000) -> np.ndarray:
    """Small diffuse tail: convolution with decaying filtered noise."""
    ir = band(noise(secs, seed), None, bright, 2) * np.exp(-6 * t(secs) / secs)
    ir /= np.sqrt(np.sum(ir ** 2)) + 1e-12
    wet = np.convolve(y, ir)[: len(y) + len(ir) - 1]
    dry = np.concatenate([y, np.zeros(len(ir) - 1)])
    return dry + mix * wet


def tone(freq, secs: float, phase: float = 0.0) -> np.ndarray:
    f = np.broadcast_to(np.asarray(freq, dtype=float), (int(secs * SR),))
    return np.sin(2 * np.pi * np.cumsum(f) / SR + phase)


def bell(freq: float, secs: float, partials=((1, 1.0), (2.76, 0.45), (5.4, 0.25), (8.93, 0.12))) -> np.ndarray:
    tt = t(secs)
    y = np.zeros_like(tt)
    for ratio, amp in partials:
        y += amp * np.sin(2 * np.pi * freq * ratio * tt) * np.exp(-tt * (2.5 + 1.8 * ratio))
    return y


def place(total: float, parts: list[tuple[float, np.ndarray]]) -> np.ndarray:
    out = np.zeros(int(total * SR))
    for at, y in parts:
        i = int(at * SR)
        n = min(len(y), len(out) - i)
        out[i:i + n] += y[:n]
    return out


# ---------------------------------------------------------------- the effects
def beeps(period: float, count: int, length: float, seed: int) -> np.ndarray:
    """Sputnik's signal as a short-wave listener heard it: a ~1 kHz beat note in radio hiss."""
    total = period * count + 0.3
    beep = tone(1000 + 3 * np.sin(2 * np.pi * 5 * t(length)), length) * fade(np.ones(int(length * SR)), 0.012, 0.03)
    y = place(total, [(k * period, beep) for k in range(count)])
    hiss = band(noise(total, seed), 400, 3200) * 0.05
    return band(y + hiss, 300, 3400) * fade(np.ones(len(y)), 0.05, 0.2)


def thump(freq: float, secs: float, drop: float = 0.5) -> np.ndarray:
    f = freq * (1 + drop * np.exp(-t(secs) * 30))
    return tone(f, secs) * env(int(secs * SR), 0.003, secs * 0.35)


def make() -> dict[str, tuple[np.ndarray, float]]:
    """name -> (signal, target loudness in LUFS)."""
    s: dict[str, tuple[np.ndarray, float]] = {}

    s["beep-520"] = (beeps(0.52, 6, 0.26, 1), -27)
    s["beep-700"] = (beeps(0.70, 9, 0.30, 2), -31)  # under the narrator's line about the beeps

    boom = thump(52, 1.4, 0.8) + 0.5 * band(noise(1.4, 3), None, 900) * env(int(1.4 * SR), 0.002, 0.18)
    s["cannon-boom"] = (room(boom, 1.2, 4, 0.35, 2500), -24)

    w = sweep_band(noise(1.6, 5), 300, 2600, 1.2) * np.hanning(int(1.6 * SR)) ** 1.5
    s["whoosh"] = (w, -28)
    ws = sweep_band(noise(1.1, 6), 500, 1800, 1.0) * np.hanning(int(1.1 * SR)) ** 2
    s["whoosh-soft"] = (ws, -33)

    hit = thump(41, 4.5, 1.2) * 1.0 + 0.4 * band(noise(4.5, 7, "pink"), None, 400) * env(int(4.5 * SR), 0.01, 1.2)
    shimmer = sum(bell(f, 4.5) for f in (880, 1318.5, 1760, 2637)) * 0.12
    s["title-hit"] = (room(hit + place(4.5, [(0.05, shimmer)]), 2.0, 8, 0.4), -22)

    click = band(noise(0.06, 9), 1800, 7000) * env(int(0.06 * SR), 0.0005, 0.012)
    body = tone(820, 0.06) * env(int(0.06 * SR), 0.0005, 0.02) * 0.6
    s["chip-tick"] = (room(click + body, 0.25, 10, 0.2), -32)

    tick = band(noise(0.05, 11), 2500, 9000) * env(int(0.05 * SR), 0.0003, 0.006) + 0.4 * tone(1900, 0.05) * env(int(0.05 * SR), 0.0003, 0.01)
    s["count-tick"] = (room(tick, 0.2, 12, 0.15), -30)

    blip = tone(1320, 0.14) * env(int(0.14 * SR), 0.004, 0.05) + 0.3 * tone(2640, 0.14) * env(int(0.14 * SR), 0.004, 0.03)
    s["blip"] = (fade(blip, 0.003, 0.02), -31)

    chirp = tone(np.linspace(900, 2400, int(0.28 * SR)), 0.28) * np.hanning(int(0.28 * SR)) ** 0.7
    s["chirp"] = (band(chirp + 0.08 * noise(0.28, 13), 500, 4000), -31)

    ping = bell(1480, 1.2, ((1, 1.0), (2.0, 0.2))) + 0.15 * bell(2960, 1.2, ((1, 1.0),))
    s["ping"] = (room(ping, 1.0, 14, 0.4), -31)

    for k, f in enumerate((1568, 1760, 2093)):
        s[f"ting-{k + 1}"] = (room(bell(f, 1.1) * 0.8, 0.8, 15 + k, 0.35), -35)
    pad = sum(bell(f, 3.0, ((1, 1.0), (2.0, 0.3), (3.0, 0.1))) for f in (1046.5, 1318.5, 1568, 2093)) * 0.25
    s["shimmer"] = (room(pad * np.hanning(int(3.0 * SR)) ** 0.3, 1.6, 18, 0.5), -30)

    rumble = band(noise(2.8, 19, "brown"), 25, 220) * np.hanning(int(2.8 * SR)) ** 0.6
    s["launch-far"] = (rumble, -27)

    build_n = int(8.6 * SR)
    grow = np.linspace(0, 1, build_n) ** 2.2
    ib = band(noise(8.6, 20, "brown"), 20, 260) * grow + 0.25 * band(noise(8.6, 21), 300, 1200) * grow ** 2
    s["ignition-build"] = (fade(ib, 0.2, 0.05), -27)

    rn = int(7.5 * SR)
    roar_env = env(rn, 0.08, 4.5, 2.6)
    low = band(noise(7.5, 22, "brown"), 18, 180) * 1.0
    mid = band(noise(7.5, 23, "pink"), 120, 700) * 0.45
    crackle = band((rng(24).random(rn) > 0.9965).astype(float) * rng(25).standard_normal(rn), 200, 1600) * 0.45
    s["launch-roar"] = (fade((low + mid + crackle) * roar_env, 0.02, 0.6), -23)

    clunk = thump(95, 0.6, 0.3) + 0.5 * band(noise(0.6, 26), 700, 2600) * env(int(0.6 * SR), 0.001, 0.06)
    clunk += 0.25 * sum(np.sin(2 * np.pi * f * t(0.6)) * np.exp(-t(0.6) * 9) for f in (433, 611, 1187))
    s["stage-clunk"] = (room(clunk, 0.6, 27, 0.25), -28)
    sep = place(1.4, [(0.0, thump(60, 0.9, 0.6)), (0.04, clunk * 0.7), (0.1, band(noise(1.2, 28), 800, 5000) * env(int(1.2 * SR), 0.02, 0.5) * 0.25)])
    s["stage-sep"] = (sep, -26)

    rb = band(noise(1.3, 29, "pink"), 150, 3000) * env(int(1.3 * SR), 0.03, 0.55)
    s["retro-burst"] = (rb, -28)
    s["burn"] = (band(noise(1.8, 30, "pink"), 90, 1400) * (np.hanning(int(1.8 * SR)) ** 0.8), -30)

    lc = band(noise(0.5, 31), 1500, 6000) * env(int(0.5 * SR), 0.0005, 0.03)
    lc += 0.4 * sum(np.sin(2 * np.pi * f * t(0.5)) * np.exp(-t(0.5) * 14) for f in (1210, 1745, 2890))
    s["latch-clank"] = (room(lc, 0.4, 32, 0.25), -30)
    small = band(noise(0.18, 33), 2500, 9000) * env(int(0.18 * SR), 0.0003, 0.008) + 0.35 * tone(3100, 0.18) * env(int(0.18 * SR), 0.0003, 0.01)
    s["latch-click"] = (fade(small, 0.0005, 0.02), -34)

    pop = band(noise(0.9, 34), 200, 2500) * env(int(0.9 * SR), 0.002, 0.05)
    flutter = band(noise(0.9, 35, "pink"), 150, 1200) * (0.5 + 0.5 * np.sin(2 * np.pi * 22 * t(0.9))) * env(int(0.9 * SR), 0.06, 0.5) * 0.5
    s["chute-pop"] = (pop + flutter, -29)

    s["dock-clunk"] = (room(thump(110, 0.7, 0.2) + 0.6 * np.pad(lc, (0, int(0.7 * SR) - len(lc))), 0.5, 37, 0.3), -29)
    s["contact-thud"] = (thump(48, 1.0, 0.5) + 0.3 * band(noise(1.0, 38), 300, 2500) * env(int(1.0 * SR), 0.02, 0.6), -28)

    hiss = band(noise(5.0, 39, "pink"), 250, 2200) * np.hanning(int(5.0 * SR)) ** 0.7
    s["engine-hiss"] = (hiss, -34)

    # Apollo master alarm: a warbling two-tone in the crew's headsets.
    warble = np.where((t(1.6) * 2.5) % 1 < 0.5, 750.0, 2000.0)
    s["master-alarm"] = (band(tone(warble, 1.6) * fade(np.ones(int(1.6 * SR)), 0.01, 0.1), 300, 3400), -30)

    sp = band(noise(1.6, 40, "pink"), 120, 3200) * env(int(1.6 * SR), 0.005, 0.7) + 0.5 * thump(70, 1.6, 0.3)
    s["splash"] = (room(sp, 0.8, 41, 0.3), -28)

    cr = band(noise(0.5, 42), 600, 5000) * env(int(0.5 * SR), 0.002, 0.08) + 0.3 * band(noise(0.5, 43, "brown"), 60, 400) * env(int(0.5 * SR), 0.01, 0.15)
    s["boot-crunch"] = (cr, -32)

    one = thump(38, 0.9, 1.0) + 0.5 * band(noise(0.9, 44), None, 600) * env(int(0.9 * SR), 0.001, 0.12)
    s["sonic-boom"] = (room(place(1.8, [(0.0, one), (0.42, one * 0.85)]), 1.0, 45, 0.35, 1800), -25)

    servo_f = 180 + 60 * np.sin(np.linspace(0, np.pi, int(1.3 * SR)))
    servo = (np.sign(np.sin(2 * np.pi * np.cumsum(servo_f) / SR)) * 0.3 + band(noise(1.3, 46), 1000, 4000) * 0.2)
    s["servo"] = (band(servo, 150, 3500) * np.hanning(int(1.3 * SR)) ** 0.5, -33)

    sh = place(0.4, [(0.0, band(noise(0.05, 47), 1500, 8000) * env(int(0.05 * SR), 0.0003, 0.01)),
                     (0.09, band(noise(0.08, 48), 1000, 6000) * env(int(0.08 * SR), 0.0003, 0.02))])
    s["shutter"] = (room(sh, 0.3, 49, 0.2), -33)

    uf = band(noise(2.0, 50, "pink"), 300, 5000) * (0.6 + 0.4 * np.abs(np.sin(2 * np.pi * 3.3 * t(2.0)))) * np.hanning(int(2.0 * SR))
    s["unfurl"] = (uf, -33)

    rot = band(noise(1.6, 51), 80, 1500) * (0.5 + 0.5 * np.sign(np.sin(2 * np.pi * 42 * t(1.6)))) * np.hanning(int(1.6 * SR)) ** 0.5
    s["rotor"] = (rot, -32)

    er = band(noise(3.2, 52, "pink"), 80, 2500) * (np.linspace(0, 1, int(3.2 * SR)) ** 1.5) * env(int(3.2 * SR), 2.2, 0.6)
    s["entry-roar"] = (fade(er, 0.05, 0.3), -27)

    crackle_n = int(4.0 * SR)
    vinyl = band((rng(53).random(crackle_n) > 0.998).astype(float) * rng(54).standard_normal(crackle_n), 800, 6000) * 0.8
    vinyl += 0.03 * band(noise(4.0, 55), 1000, 5000)
    s["record"] = (vinyl * np.hanning(crackle_n) ** 0.3, -36)

    return s


# Loudness meters under-read short transients, so each effect also gets a peak ceiling (dBFS).
# The narrator peaks near -1 dBFS; ticks and clicks stay far below it.
PEAK_DB = {"count-tick": -20, "chip-tick": -20, "latch-click": -20, "blip": -20, "shutter": -18,
           "boot-crunch": -18, "chirp": -20, "launch-roar": -4, "title-hit": -6, "sonic-boom": -9}


def main() -> int:
    OUT.mkdir(parents=True, exist_ok=True)
    made = make()
    for name, (y, lufs) in made.items():
        y = y - np.mean(y)
        y = y * 10 ** ((lufs - loudness(y, SR)) / 20)
        ceiling = 10 ** (PEAK_DB.get(name, -11) / 20)
        peak = np.abs(y).max()
        if peak > ceiling:
            y *= ceiling / peak
        y = fade(y, 0.0, 0.02)
        wavfile.write(OUT / f"{name}.wav", SR, (np.clip(y, -1, 1) * 32767).round().astype(np.int16))
    print(f"{len(made)} effects -> {OUT.relative_to(ROOT)}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
