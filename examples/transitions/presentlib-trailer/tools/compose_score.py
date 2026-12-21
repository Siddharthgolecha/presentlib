#!/usr/bin/env python3
"""
Compose and render the original 130 BPM flagship launch score (v11) + slide-relative SFX
for the presentlib launch trailer (`examples/transitions/presentlib-trailer/`).

Beat grid: 130 BPM from T0 = 0.482 s (beat n = 0.482 + n * 60/130 s), locking every major
musical transition within ~1-13 ms of PowerPoint's movie export.
Key: C minor (A-section: Cm9 -> Abmaj7#11 -> Fm9 -> Gm9; B-section lift: Ebmaj9 -> Bb9sus4 -> Abmaj9 -> Gm9).

v11 refinements:
  - Successive beat-locked rhythmic chops across `beat-1` ("NATIVE Charts") through `beat-9`
    into `beat-10` ("Built in Rust.") around 1:13-1:20.
  - Controlled headroom & natural dynamics (-15.5 LUFS, two-pass linear mastering) so loud
    drops hit cleanly without harshness or brickwall fatigue.
  - Expanded, studio-grade animation-synced SFX across all scenes with momentary music
    micro-ducking and a gentle 2.5 kHz presence pocket so every SFX reads clearly over the bed.

Outputs (from examples/transitions/presentlib-trailer/):
  - audio/soundtrack.mp3          (music-only mastered background track, 192 kbps)
  - local-export/soundtrack.wav   (music + all animation-synced C-minor SFX, 48 kHz stereo)

Run from the trailer directory with Python, NumPy, SciPy and FFmpeg available:
  python3 tools/compose_score.py
"""

from __future__ import annotations

import json
import math
import re
import subprocess
import sys
from pathlib import Path

import numpy as np
from scipy.io import wavfile
from scipy.signal import butter, sosfilt

FILM_DIR = Path(__file__).resolve().parent.parent
AUDIO_DIR = FILM_DIR / "audio"
LOCAL_DIR = FILM_DIR / "local-export"

SR = 48000
BPM = 130.0
BEAT = 60.0 / BPM          # 0.46153846 s
BAR = 4.0 * BEAT           # 1.84615385 s
T0 = 0.482                 # Matches PowerPoint export beat-0 alignment (beat n = 0.482 + n * BEAT)
DURATION = 95.0            # Full trailer duration including generous 6.8s end-card resolve
N_SAMPLES = int(DURATION * SR)

rng = np.random.default_rng(1010)

# PowerPoint export scene start times (seconds), matching tools/soundtrack/index.html
SCENES: dict[str, float] = {
    "mark": 0.033,
    "hook": 2.343,
    "snap": 6.006,
    "html": 8.778,
    "pptx": 12.012,
    "tag": 15.246,
    "meet": 17.094,
    "editor": 19.866,
    "output": 24.024,
    "explain": 26.796,
    "visualize": 30.030,
    "animate": 32.340,
    "reveal": 35.112,
    "objects": 37.851,
    "real-chart": 40.623,
    "real-table": 42.009,
    "real-math": 42.933,
    "real-diagram": 43.857,
    "motion": 45.738,
    "data": 48.477,
    "data-gen": 51.249,
    "data-new": 53.097,
    "brand-a": 55.407,
    "brand-b": 57.255,
    "ai": 59.565,
    "build-on": 63.261,
    "cli": 66.957,
    "everywhere": 70.620,
    "beat-1": 73.392,
    "beat-2": 75.240,
    "beat-3": 75.702,
    "beat-4": 76.164,
    "beat-5": 76.626,
    "beat-6": 77.088,
    "beat-7": 77.550,
    "beat-8": 78.012,
    "beat-9": 78.474,
    "beat-10": 78.936,
    "meta": 80.784,
    "verbs": 84.480,
    "end": 87.252,
}

# C natural minor scale degrees (1-indexed: 1=C5, 3=Eb5, 5=G5, 7=Bb5, 8=C6)
C_MINOR_SCALE = {1: 72, 2: 74, 3: 75, 4: 77, 5: 79, 6: 80, 7: 82, 8: 84}


def b2t(beat_idx: float) -> float:
    return T0 + beat_idx * BEAT


def b2s(beat_idx: float) -> int:
    return int(round(b2t(beat_idx) * SR))


def s_at(scene: str, dt: float = 0.0) -> int:
    return int(round((SCENES[scene] + dt) * SR))


def midi_to_hz(m: float) -> float:
    return 440.0 * (2.0 ** ((m - 69.0) / 12.0))


def add_stereo(buf: np.ndarray, sig: np.ndarray, start_idx: int, gain: float = 1.0, pan: float = 0.0):
    if start_idx >= N_SAMPLES:
        return
    if sig.ndim == 1:
        angle = (pan + 1.0) * 0.25 * math.pi
        l_g = math.cos(angle) * gain
        r_g = math.sin(angle) * gain
        end_idx = min(N_SAMPLES, start_idx + len(sig))
        s0 = max(0, -start_idx)
        d0 = max(0, start_idx)
        length = end_idx - d0
        if length <= 0:
            return
        chunk = sig[s0:s0 + length]
        buf[d0:end_idx, 0] += chunk * l_g
        buf[d0:end_idx, 1] += chunk * r_g
    else:
        end_idx = min(N_SAMPLES, start_idx + sig.shape[0])
        s0 = max(0, -start_idx)
        d0 = max(0, start_idx)
        length = end_idx - d0
        if length <= 0:
            return
        buf[d0:end_idx] += sig[s0:s0 + length] * gain


def butter_filter(sig: np.ndarray, cutoff, btype: str = "low", order: int = 2) -> np.ndarray:
    nyq = 0.5 * SR
    if isinstance(cutoff, (list, tuple)):
        wn = [max(1e-4, min(0.999, c / nyq)) for c in cutoff]
    else:
        wn = max(1e-4, min(0.999, cutoff / nyq))
    sos = butter(order, wn, btype=btype, output="sos")
    if sig.ndim == 1:
        return sosfilt(sos, sig)
    out = np.empty_like(sig)
    out[:, 0] = sosfilt(sos, sig[:, 0])
    out[:, 1] = sosfilt(sos, sig[:, 1])
    return out


# ---------------------------------------------------------------------------
# Percussion & Musical Instruments (v10 Flagship 130 BPM Palette)
# ---------------------------------------------------------------------------

def synth_floor_stomp_kick(dur: float = 0.34, punch: float = 1.15, stomp_amt: float = 0.85) -> np.ndarray:
    n = int(dur * SR)
    t = np.arange(n) / SR
    f_env = 42.0 + (148.0 * punch) * np.exp(-t * 52.0) + 18.0 * np.exp(-t * 13.0)
    sub = np.tanh(np.sin(2.0 * np.pi * np.cumsum(f_env) / SR) * 1.75) / 1.30
    amp = np.exp(-t * 10.2) * (1.0 - np.exp(-t * 900.0))

    stomp_n = rng.normal(0, 1, n)
    stomp_lo = butter_filter(stomp_n * np.exp(-t * 48.0), [110, 480], btype="band", order=2) * 0.34 * stomp_amt
    stomp_mid = butter_filter(stomp_n * np.exp(-t * 82.0), [480, 1600], btype="band", order=2) * 0.28 * stomp_amt
    click = butter_filter(rng.normal(0, 1, n) * np.exp(-t * 360.0), [1600, 4600], btype="band", order=2) * 0.19 * punch
    return (sub * amp + stomp_lo + stomp_mid + click) * 1.02


def synth_ensemble_clap(dur: float = 0.22, size: float = 1.0, tight: bool = False) -> np.ndarray:
    n = int(dur * SR)
    t = np.arange(n) / SR
    spread = 0.55 if tight else 1.0

    palm_l = butter_filter(rng.normal(0, 1, n) * np.exp(-t * 35.0), [520, 1800], btype="band", order=2) * 0.60
    palm_r = butter_filter(rng.normal(0, 1, n) * np.exp(-t * 35.0), [520, 1800], btype="band", order=2) * 0.60

    strikes = [
        (0.0, 0.5, 0.38, 48.0),
        (3.8 * spread, 5.1 * spread, 0.44, 44.0),
        (8.2 * spread, 9.8 * spread, 0.52, 40.0),
        (13.0 * spread, 14.5 * spread, 0.60, 38.0),
        (17.5 * spread, 19.2 * spread, 0.68, 34.0),
        (22.0 * spread, 23.4 * spread, 0.85, 22.0),
        (26.5 * spread, 27.8 * spread, 0.95, 18.0),
    ]
    cl = np.zeros(n)
    cr = np.zeros(n)
    for dl, dr, amp, dec in strikes:
        el = np.exp(-np.maximum(0.0, t - dl * 1e-3) * dec) * (t >= dl * 1e-3)
        er = np.exp(-np.maximum(0.0, t - dr * 1e-3) * dec) * (t >= dr * 1e-3)
        cl += rng.normal(0, 1, n) * el * amp
        cr += rng.normal(0, 1, n) * er * amp

    cl = butter_filter(cl, [800, 7000], btype="band", order=2) * 0.48
    cr = butter_filter(cr, [800, 7000], btype="band", order=2) * 0.48

    out = np.zeros((n, 2))
    out[:, 0] = (palm_l + cl) * size
    out[:, 1] = (palm_r + cr) * size
    return out * 0.84


def synth_tight_snare(dur: float = 0.16, pitch: float = 1.0) -> np.ndarray:
    n = int(dur * SR)
    t = np.arange(n) / SR
    f_body = 195.0 * pitch + 140.0 * np.exp(-t * 120.0)
    body = np.sin(2.0 * np.pi * np.cumsum(f_body) / SR) * np.exp(-t * 28.0) * 0.65
    wire = butter_filter(rng.normal(0, 1, n), [1100, 7600], btype="band", order=2) * np.exp(-t * 23.0) * 0.74
    crack = butter_filter(rng.normal(0, 1, n), [680, 2200], btype="band", order=2) * np.exp(-t * 68.0) * 0.56
    return (body + wire + crack) * 0.76


def synth_finger_snap(dur: float = 0.085, pitch: float = 1.0) -> np.ndarray:
    n = int(dur * SR)
    t = np.arange(n) / SR
    f = (1640.0 * pitch) + 1600.0 * np.exp(-t * 320.0)
    tone = np.sin(2.0 * np.pi * np.cumsum(f) / SR) * np.exp(-t * 115.0)
    n1 = rng.normal(0, 1, n) * np.exp(-t * 240.0)
    n2 = rng.normal(0, 1, n) * np.exp(-np.maximum(0.0, t - 0.008) * 145.0) * (t >= 0.008)
    crack = butter_filter(n1 * 0.5 + n2 * 0.90, [1350, 7200], btype="band", order=2)
    return (tone * 0.48 + crack * 0.72) * 0.78


def synth_wood_rim(dur: float = 0.055, pitch: float = 1.0) -> np.ndarray:
    n = int(dur * SR)
    t = np.arange(n) / SR
    f = 780.0 * pitch + 480.0 * np.exp(-t * 190.0)
    body = np.sin(2.0 * np.pi * np.cumsum(f) / SR) * np.exp(-t * 72.0)
    crack = butter_filter(rng.normal(0, 1, n) * np.exp(-t * 220.0), [1150, 5200], btype="band", order=2) * 0.45
    return (body * 0.76 + crack) * 0.62


def synth_low_tom(dur: float = 0.24, freq: float = 115.0) -> np.ndarray:
    n = int(dur * SR)
    t = np.arange(n) / SR
    f = freq + freq * 0.85 * np.exp(-t * 36.0)
    body = np.tanh(np.sin(2.0 * np.pi * np.cumsum(f) / SR) * 1.5) * np.exp(-t * 12.5)
    skin = butter_filter(rng.normal(0, 1, n) * np.exp(-t * 95.0), [340, 2000], btype="band", order=2) * 0.34
    return (body * 0.82 + skin) * 0.84


def synth_hat(dur: float = 0.042, open_amt: float = 0.0, bright: float = 1.0) -> np.ndarray:
    d = dur + open_amt * 0.14
    n = int(d * SR)
    t = np.arange(n) / SR
    noise = rng.normal(0, 1, n)
    shimmer = (
        np.sin(2.0 * np.pi * 6290.0 * t)
        + np.sin(2.0 * np.pi * 8430.0 * t)
        + np.sin(2.0 * np.pi * 10680.0 * t)
    ) * 0.05
    filt = butter_filter(noise + shimmer, [6200.0, min(15500.0, 11000.0 + 3600.0 * bright)], btype="band", order=2)
    decay = 78.0 - 52.0 * open_amt
    env = np.exp(-t * decay) * (1.0 - np.exp(-t * 1800.0))
    return filt * env * 0.54


def synth_climax_crash(dur: float = 1.8) -> np.ndarray:
    n = int(dur * SR)
    t = np.arange(n) / SR
    wl = butter_filter(rng.normal(0, 1, n), [5200, 13800], btype="band", order=2)
    wr = butter_filter(rng.normal(0, 1, n), [5200, 13800], btype="band", order=2)
    env = (1.0 - np.exp(-t * 280.0)) * np.exp(-t * 2.2)
    return np.stack([wl * env, wr * env], axis=1) * 0.24


def synth_shaker(dur: float = 0.036) -> np.ndarray:
    n = int(dur * SR)
    t = np.arange(n) / SR
    env = np.sin(np.pi * np.clip(t / dur, 0, 1)) ** 1.3
    sig = butter_filter(rng.normal(0, 1, n), [5200, 13000], btype="band", order=2)
    return sig * env * 0.32


def synth_foley_tick(dur: float = 0.026, pitch: float = 1.0) -> np.ndarray:
    n = int(dur * SR)
    t = np.arange(n) / SR
    noise = rng.normal(0, 1, n) * np.exp(-t * 280.0)
    tone = np.sin(2.0 * np.pi * (2350.0 * pitch) * t) * np.exp(-t * 220.0) * 0.44
    sig = butter_filter(noise + tone, [1450 * pitch, min(11500, 5800 * pitch)], btype="band", order=2)
    return sig * 0.60


def synth_woodblock_foley(pitch: float = 1.0) -> np.ndarray:
    """Warm hollow acoustic woodblock foley for organic intro & breakdown pockets."""
    n = int(0.075 * SR)
    t = np.arange(n) / SR
    f1 = 720.0 * pitch + 180.0 * np.exp(-t * 240.0)
    f2 = 1480.0 * pitch
    body = np.sin(2.0 * np.pi * np.cumsum(f1) / SR) * np.exp(-t * 68.0) * 0.72
    ov = np.sin(2.0 * np.pi * f2 * t) * np.exp(-t * 115.0) * 0.28
    mallet = butter_filter(rng.normal(0, 1, n) * np.exp(-t * 320.0), [1400, 4800], btype="band", order=2) * 0.30
    return (body + ov + mallet) * (1.0 - np.exp(-t * 1400.0)) * 0.56


def synth_clave_foley(pitch: float = 1.0) -> np.ndarray:
    """Crisp muted wooden clave tap for subtle syncopated foley."""
    n = int(0.048 * SR)
    t = np.arange(n) / SR
    f = 2150.0 * pitch
    ring = np.sin(2.0 * np.pi * f * t) * np.exp(-t * 105.0) * 0.65
    click = butter_filter(rng.normal(0, 1, n) * np.exp(-t * 380.0), [1800, 6200], btype="band", order=2) * 0.38
    return (ring + click) * (1.0 - np.exp(-t * 1600.0)) * 0.48


def apply_dead_air_cut(buf: np.ndarray, t_drop: float, cut_dur: float = 0.18, floor_gain: float = 0.04) -> None:
    """Carve a crisp pre-drop 'dead-air' breath right before a major reveal or polarity flip."""
    s_end = int(round(t_drop * SR))
    s_start = max(0, s_end - int(round(cut_dur * SR)))
    fade_out = int(0.025 * SR)
    fade_in = int(0.008 * SR)
    if s_end <= s_start or s_end >= len(buf):
        return
    env = np.full(s_end - s_start, floor_gain, dtype=np.float64)
    fo = min(fade_out, len(env) // 2)
    fi = min(fade_in, len(env) // 2)
    if fo > 0:
        env[:fo] = np.linspace(1.0, floor_gain, fo)
    if fi > 0:
        env[-fi:] = np.linspace(floor_gain, 1.0, fi)
    buf[s_start:s_end] *= env[:, None]


def apply_filter_dive(buf: np.ndarray, t_target: float, dive_dur: float = 0.34, cutoff: float = 340.0) -> None:
    """Silky low-pass filter dive ('underwater' dip) leading into a quiet breakdown."""
    s_end = int(round(t_target * SR))
    s_start = max(0, s_end - int(round(dive_dur * SR)))
    if s_end <= s_start or s_end >= len(buf):
        return
    pad = int(0.05 * SR)
    p0 = max(0, s_start - pad)
    p1 = min(len(buf), s_end + pad)
    lp = butter_filter(buf[p0:p1], cutoff, btype="low", order=2)
    lp_seg = lp[s_start - p0:s_end - p0]
    wet = np.linspace(0.0, 0.92, s_end - s_start) ** 1.4
    buf[s_start:s_end] = buf[s_start:s_end] * (1.0 - wet[:, None]) + lp_seg * wet[:, None]


def synth_reverse_suck(dur: float = 0.20, gain: float = 0.20) -> np.ndarray:
    n = int(dur * SR)
    t = np.arange(n) / SR
    prog = t / max(1e-6, dur)
    env = (prog ** 2.6) * (1.0 - np.exp(-(dur - t) * 180.0))
    wl = butter_filter(rng.normal(0, 1, n), [750, 4800], btype="band", order=2)
    wr = butter_filter(rng.normal(0, 1, n), [750, 4800], btype="band", order=2)
    return np.stack([wl * env, wr * env], axis=1) * gain


def synth_rosewood_xylophone(midi: float, dur: float = 0.24, vel: float = 0.72) -> np.ndarray:
    f = midi_to_hz(midi)
    n = int(dur * SR)
    t = np.arange(n) / SR
    ov1 = np.sin(2.0 * np.pi * (f * 3.0) * t) * np.exp(-t * 42.0) * 0.32
    ov2 = np.sin(2.0 * np.pi * (f * 6.02) * t) * np.exp(-t * 85.0) * 0.10
    fund = np.sin(2.0 * np.pi * f * t) * np.exp(-t * 16.5)
    mallet = butter_filter(rng.normal(0, 1, n) * np.exp(-t * 340.0), [1600, 5400], btype="band", order=2) * 0.24
    atk = 1.0 - np.exp(-t * 950.0)
    sig = (fund + ov1 + ov2 + mallet) * atk * vel
    sig = butter_filter(sig, [420.0, 5600.0], btype="band", order=2)
    return sig * 0.34


def synth_water_drop(dur: float = 0.085, base_hz: float = 760.0, sweep_ratio: float = 2.45, vel: float = 0.85) -> np.ndarray:
    n = int(dur * SR)
    t = np.arange(n) / SR
    prog = np.clip(t / 0.048, 0.0, 1.0)
    f_env = base_hz * (sweep_ratio ** (prog ** 1.35))
    ph = 2.0 * np.pi * np.cumsum(f_env) / SR
    bubble = np.sin(ph) * (1.0 - np.exp(-t * 600.0)) * np.exp(-t * 58.0)
    pop = butter_filter(rng.normal(0, 1, n) * np.exp(-t * 480.0), [1800, 5200], btype="band", order=2) * 0.12
    return (bubble + pop) * vel * 0.56


def synth_808_glide_bass(midi: float, dur: float, vel: float = 0.92, glide_from: float | None = None, grit: float = 0.35) -> np.ndarray:
    f1 = midi_to_hz(midi)
    n = int((dur + 0.09) * SR)
    t = np.arange(n) / SR
    if glide_from is not None:
        f0 = midi_to_hz(glide_from)
        f_env = f1 + (f0 - f1) * np.exp(-t * 16.0)
    else:
        f_env = f1 * (1.0 + 0.14 * np.exp(-t * 48.0))
    ph = 2.0 * np.pi * np.cumsum(f_env) / SR
    raw = np.sin(ph) + (0.28 + 0.18 * grit) * np.sin(2.0 * ph) + (0.10 + 0.10 * grit) * np.sin(3.0 * ph)
    sig = np.tanh(raw * (1.30 + 0.45 * grit))
    atk = 1.0 - np.exp(-t * 130.0)
    rel = np.where(t > dur, np.exp(-(t - dur) * 24.0), 1.0)
    env = atk * rel * vel
    sig = butter_filter(sig * env, 340.0 + 220.0 * grit, btype="low", order=2)
    return sig * 0.54


def synth_dark_rhodes_stab(midis: list[float], dur: float = 0.75, vel: float = 0.80, dark: float = 1.0, wide: float = 1.0) -> np.ndarray:
    n = int((dur + 0.95) * SR)
    t = np.arange(n) / SR
    out = np.zeros((n, 2))
    det = 0.0012 * wide
    for idx, m in enumerate(midis):
        f = midi_to_hz(m)
        stagger = idx * 0.004
        tt = np.maximum(0.0, t - stagger)
        mask = (t >= stagger).astype(np.float64)

        tine = np.sin(2.0 * np.pi * (f * 3.0) * tt) * np.exp(-tt * 14.0) * 0.14
        w2 = np.sin(2.0 * np.pi * (f * 2.0) * tt) * np.exp(-tt * 3.2) * 0.36
        wl = np.tanh((np.sin(2.0 * np.pi * (f * (1.0 - det)) * tt) + w2 + tine) * 1.25)
        wr = np.tanh((np.sin(2.0 * np.pi * (f * (1.0 + det)) * tt) + w2 + tine) * 1.25)

        atk = (1.0 - np.exp(-tt * 140.0)) * mask
        decay = np.exp(-tt * 1.05)
        rel = np.where(tt > dur, np.exp(-(tt - dur) * 4.5), 1.0)
        env = atk * decay * rel * vel

        pw = 0.24 + 0.52 * (idx / max(1, len(midis) - 1))
        out[:, 0] += wl * env * (1.0 - pw * 0.38)
        out[:, 1] += wr * env * (0.62 + pw * 0.38)

    out /= max(1, len(midis) * 1.55)
    out = butter_filter(out, [220.0, 2700.0 / dark], btype="band", order=2)
    return out * 0.60


def synth_vocal_chop(midi: float, dur: float = 0.24, vel: float = 0.78, vowel: str = "ah") -> np.ndarray:
    f = midi_to_hz(midi)
    n = int((dur + 0.12) * SR)
    t = np.arange(n) / SR
    f_env = f * (1.0 - 0.042 * np.exp(-t * 32.0))
    raw_l = np.zeros(n)
    raw_r = np.zeros(n)
    for det, pw in [(-0.004, 0.25), (0.0, 0.50), (0.004, 0.75)]:
        ph = 2.0 * np.pi * np.cumsum(f_env * (1.0 + det)) / SR + rng.uniform(0, 6.28)
        s = sum((1.0 / (k ** 1.18)) * np.sin(k * ph) for k in range(1, 10))
        raw_l += s * (1.0 - pw)
        raw_r += s * pw

    breath = butter_filter(rng.normal(0, 1, n), [1200, 3200], btype="band", order=2) * 0.10
    raw_l += breath
    raw_r += breath

    if vowel == "ah":
        formants = [(680.0, 210.0, 1.0), (1140.0, 260.0, 0.80), (2350.0, 340.0, 0.20)]
    elif vowel == "eh":
        formants = [(520.0, 190.0, 1.0), (1620.0, 280.0, 0.70), (2380.0, 320.0, 0.18)]
    else:
        formants = [(450.0, 170.0, 1.0), (900.0, 220.0, 0.78), (2200.0, 300.0, 0.16)]

    out = np.zeros((n, 2))
    for fc, bw, g in formants:
        lo = max(80.0, fc - bw * 0.5)
        hi = min(6000.0, fc + bw * 0.5)
        out[:, 0] += butter_filter(raw_l, [lo, hi], btype="band", order=2) * g
        out[:, 1] += butter_filter(raw_r, [lo, hi], btype="band", order=2) * g

    atk = 1.0 - np.exp(-t * 100.0)
    rel = np.where(t > dur, np.exp(-(t - dur) * 24.0), 1.0)
    env = atk * rel * vel
    out[:, 0] *= env
    out[:, 1] *= env
    out = butter_filter(out, 3100.0, btype="low", order=2)
    return out * 0.50


def synth_dark_kalimba_pluck(midi: float, dur: float = 0.44, vel: float = 0.74) -> np.ndarray:
    f = midi_to_hz(midi)
    n = int(dur * SR)
    t = np.arange(n) / SR
    ov = np.sin(2.0 * np.pi * (f * 2.98) * t) * np.exp(-t * 26.0) * 0.24
    car_l = np.sin(2.0 * np.pi * (f * 0.9994) * t) + ov
    car_r = np.sin(2.0 * np.pi * (f * 1.0006) * t) + ov
    knock = butter_filter(rng.normal(0, 1, n) * np.exp(-t * 250.0), [850, 2900], btype="band", order=2) * 0.16
    env = (1.0 - np.exp(-t * 520.0)) * np.exp(-t * 8.2) * vel
    out = np.stack([(car_l + knock) * env, (car_r + knock) * env], axis=1)
    return butter_filter(out, 3200.0, btype="low", order=2) * 0.28


def synth_dark_sub_drone(midis: list[float], dur: float, vel: float = 0.48, cutoff: float = 1150.0, attack: float = 0.35, wide: float = 1.0) -> np.ndarray:
    n = int((dur + 2.2) * SR)
    t = np.arange(n) / SR
    out = np.zeros((n, 2))
    d = 0.0038 * wide
    for m in midis:
        f = midi_to_hz(m)
        for det, pw in [(-d, 0.12), (0.0, 0.50), (d, 0.88)]:
            ph = 2.0 * np.pi * f * (1.0 + det) * t + rng.uniform(0, 6.28)
            w = np.sin(ph) + 0.34 * np.sin(2.0 * ph) + 0.12 * np.sin(3.0 * ph)
            out[:, 0] += w * (1.0 - pw)
            out[:, 1] += w * pw
    out /= max(1, len(midis) * 2.4)
    atk = np.minimum(1.0, t / max(0.02, attack))
    atk = atk * atk * (3.0 - 2.0 * atk)
    rel = np.where(t > dur, np.exp(-(t - dur) * 1.4), 1.0)
    env = atk * rel * vel
    out[:, 0] *= env
    out[:, 1] *= env
    out = butter_filter(out, [210.0, cutoff], btype="band", order=2)
    return out * 0.36


def synth_trailer_boom(dur: float = 1.65, weight: float = 1.0) -> np.ndarray:
    n = int(dur * SR)
    t = np.arange(n) / SR
    f = 38.0 + 102.0 * np.exp(-t * 18.0)
    sub = np.tanh(np.sin(2.0 * np.pi * np.cumsum(f) / SR) * 1.85) * np.exp(-t * 2.1)
    chest = butter_filter(rng.normal(0, 1, n), [140, 1300], btype="band", order=2) * np.exp(-t * 5.2) * 0.38
    air_l = butter_filter(rng.normal(0, 1, n), [480, 2800], btype="band", order=2) * np.exp(-t * 4.5) * 0.22
    air_r = butter_filter(rng.normal(0, 1, n), [480, 2800], btype="band", order=2) * np.exp(-t * 4.5) * 0.22
    atk = 1.0 - np.exp(-t * 450.0)
    out = np.zeros((n, 2))
    out[:, 0] = (sub * 0.92 + chest + air_l) * atk
    out[:, 1] = (sub * 0.92 + chest + air_r) * atk
    return out * 0.90 * weight


def synth_whoosh(dur: float = 0.68, gain: float = 0.26) -> np.ndarray:
    n = int(dur * SR)
    t = np.arange(n) / SR
    prog = t / max(1e-6, dur)
    env = np.sin(np.pi * (prog ** 0.72)) ** 1.6
    wl = rng.normal(0, 1, n)
    wr = rng.normal(0, 1, n)
    lo_l = butter_filter(wl, [180, 900], btype="band", order=2)
    hi_l = butter_filter(wl, [750, 3000], btype="band", order=2)
    lo_r = butter_filter(wr, [180, 900], btype="band", order=2)
    hi_r = butter_filter(wr, [750, 3000], btype="band", order=2)
    out = np.zeros((n, 2))
    out[:, 0] = (lo_l * (1.0 - 0.5 * prog) + hi_l * prog) * env
    out[:, 1] = (lo_r * (1.0 - 0.5 * prog) + hi_r * prog) * env
    return out * gain


def synth_downlifter_wash(dur: float = 1.7, gain: float = 0.22) -> np.ndarray:
    n = int(dur * SR)
    t = np.arange(n) / SR
    prog = t / max(1e-6, dur)
    wl = rng.normal(0, 1, n)
    wr = rng.normal(0, 1, n)
    hi_l = butter_filter(wl, [1400, 4600], btype="band", order=2)
    mid_l = butter_filter(wl, [500, 1800], btype="band", order=2)
    lo_l = butter_filter(wl, [160, 650], btype="band", order=2)
    hi_r = butter_filter(wr, [1400, 4600], btype="band", order=2)
    mid_r = butter_filter(wr, [500, 1800], btype="band", order=2)
    lo_r = butter_filter(wr, [160, 650], btype="band", order=2)

    w_hi = np.exp(-prog * 3.8)
    w_mid = np.sin(prog * np.pi) * np.exp(-prog * 1.4)
    w_lo = np.clip(prog * 1.4, 0, 1) * np.exp(-prog * 2.2)
    env = (1.0 - np.exp(-t * 60.0)) * np.exp(-prog * 2.2)
    out = np.zeros((n, 2))
    out[:, 0] = (hi_l * w_hi + mid_l * w_mid + lo_l * w_lo) * env
    out[:, 1] = (hi_r * w_hi + mid_r * w_mid + lo_r * w_lo) * env
    return out * gain


def synth_air_riser(dur: float, gain: float = 0.22) -> np.ndarray:
    n = int(dur * SR)
    t = np.arange(n) / SR
    prog = t / max(1e-6, dur)
    wl = rng.normal(0, 1, n)
    wr = rng.normal(0, 1, n)
    low_l = butter_filter(wl, [220, 900], btype="band", order=2)
    mid_l = butter_filter(wl, [800, 2600], btype="band", order=2)
    hi_l = butter_filter(wl, [2000, 5600], btype="band", order=2)
    low_r = butter_filter(wr, [220, 900], btype="band", order=2)
    mid_r = butter_filter(wr, [800, 2600], btype="band", order=2)
    hi_r = butter_filter(wr, [2000, 5600], btype="band", order=2)

    w_lo = np.clip(1.0 - prog * 1.5, 0, 1)
    w_mid = np.sin(prog * np.pi)
    w_hi = np.clip((prog - 0.25) * 1.4, 0, 1)
    env = (prog ** 2.0) * (1.0 - np.exp(-(dur - t) * 55.0))
    out = np.zeros((n, 2))
    out[:, 0] = (low_l * w_lo + mid_l * w_mid + hi_l * w_hi) * env
    out[:, 1] = (low_r * w_lo + mid_r * w_mid + hi_r * w_hi) * env
    return out * gain


# ---------------------------------------------------------------------------
# Slide-Relative UI & Motion SFX (Tuned to C Minor, clear transient presence)
# ---------------------------------------------------------------------------

def sfx_ui_click(pitch: float = 1.0) -> np.ndarray:
    """Crisp tactile mechanical detent click (woody thock + clear high transient)."""
    n = int(0.042 * SR)
    t = np.arange(n) / SR
    thock = np.sin(2.0 * np.pi * (420.0 * pitch + 240.0 * np.exp(-t * 320.0)) * t) * np.exp(-t * 165.0) * 0.42
    tone = np.sin(2.0 * np.pi * (2250.0 * pitch) * t) * np.exp(-t * 210.0) * 0.52
    click = butter_filter(rng.normal(0, 1, n) * np.exp(-t * 280.0), [1600, 6400], btype="band", order=2) * 0.85
    return (thock + tone + click) * 0.78


def sfx_micro_tick(pitch: float = 1.0) -> np.ndarray:
    """Delicate, super-clean micro-tick for bar builds, chevrons, and nav cascades."""
    n = int(0.028 * SR)
    t = np.arange(n) / SR
    tone = np.sin(2.0 * np.pi * (2800.0 * pitch) * t) * np.exp(-t * 260.0) * 0.48
    crisp = butter_filter(rng.normal(0, 1, n) * np.exp(-t * 340.0), [2400, 7800], btype="band", order=2) * 0.62
    return (tone + crisp) * 0.68


def sfx_type_burst(dur: float = 0.30, n_keys: int = 5, enter_key: bool = False) -> np.ndarray:
    """Warm, restrained tactile keyboard typing burst (highs rolled off so it glues into the score)."""
    extra = 0.08 if enter_key else 0.04
    n = int((dur + extra) * SR)
    out = np.zeros((n, 2))
    step = dur / max(1, n_keys)
    for i in range(n_keys):
        pos = int((i * step + rng.uniform(0.0, 0.010)) * SR)
        key = sfx_ui_click(pitch=0.88 + rng.uniform(0.0, 0.24)) * rng.uniform(0.60, 0.95)
        pan = rng.uniform(-0.24, 0.24)
        angle = (pan + 1.0) * 0.25 * math.pi
        end = min(n, pos + len(key))
        chunk = key[:end - pos]
        out[pos:end, 0] += chunk * math.cos(angle)
        out[pos:end, 1] += chunk * math.sin(angle)
    if enter_key:
        pos = int((dur + 0.015) * SR)
        ent = sfx_ui_click(pitch=0.70) * 1.05
        end = min(n, pos + len(ent))
        out[pos:end, 0] += ent[:end - pos] * 0.72
        out[pos:end, 1] += ent[:end - pos] * 0.72
    # Warm low-pass above 3.8 kHz so typing feels tactile & expensive, never harsh/clicky
    out = butter_filter(out, 3800.0, btype="low", order=2)
    return out * 0.44


def sfx_pitched_pop(degree: int, gain: float = 1.0, bright: float = 0.65) -> np.ndarray:
    """Warm, woody C-minor marimba pop (restrained harmonics so it never sounds like a notification ding)."""
    midi = C_MINOR_SCALE[degree]
    f = midi_to_hz(midi)
    n = int(0.20 * SR)
    t = np.arange(n) / SR
    f_env = f * (1.0 + 0.06 * np.exp(-t * 170.0))
    ph = 2.0 * np.pi * np.cumsum(f_env) / SR
    body = (
        np.sin(ph)
        + 0.22 * bright * np.sin(2.0 * ph) * np.exp(-t * 22.0)
        + 0.08 * bright * np.sin(3.0 * ph) * np.exp(-t * 50.0)
    ) * (1.0 - np.exp(-t * 850.0)) * np.exp(-t * 24.0)
    mallet = butter_filter(rng.normal(0, 1, n) * np.exp(-t * 380.0), [1400, 4400], btype="band", order=2) * 0.26
    sig = butter_filter(body + mallet, [320.0, 4600.0], btype="band", order=2)
    return sig * 0.54 * gain


def sfx_chime_cminor(notes: list[tuple[float, float, float]] | None = None, dur: float = 0.95) -> np.ndarray:
    """Luminous C-minor harmonic chime (default G5 -> C6 for `meet`)."""
    if notes is None:
        notes = [(0.0, 79, -0.22), (0.08, 84, 0.22)]
    n = int(dur * SR)
    t = np.arange(n) / SR
    out = np.zeros((n, 2))
    for dt, m, p in notes:
        tt = np.maximum(0.0, t - dt)
        mask = (t >= dt).astype(np.float64)
        f = midi_to_hz(m)
        s = (
            np.sin(2.0 * np.pi * f * tt)
            + 0.32 * np.sin(2.0 * np.pi * (f * 2.0) * tt) * np.exp(-tt * 9.0)
            + 0.14 * np.sin(2.0 * np.pi * (f * 3.0) * tt) * np.exp(-tt * 22.0)
        )
        sparkle = butter_filter(rng.normal(0, 1, n) * np.exp(-tt * 240.0) * mask, [2400, 7500], btype="band", order=2) * 0.12
        env = (1.0 - np.exp(-tt * 550.0)) * np.exp(-tt * 4.5) * mask
        angle = (p + 1.0) * 0.25 * math.pi
        out[:, 0] += (s * env + sparkle) * math.cos(angle)
        out[:, 1] += (s * env + sparkle) * math.sin(angle)
    return butter_filter(out, [420.0, 7600.0], btype="band", order=2) * 0.52


def sfx_compile_ding() -> np.ndarray:
    """Crisp C-minor build-confirmation chord (G5 -> C6 + Eb6) for `output`."""
    return sfx_chime_cminor([(0.0, 79, -0.18), (0.045, 84, 0.0), (0.09, 87, 0.20)], dur=0.80) * 1.05


def sfx_stereo_whoosh(
    dur: float = 0.55,
    lo: float = 300.0,
    hi: float = 3600.0,
    pan_start: float = -0.55,
    pan_end: float = 0.55,
    gain: float = 0.52,
) -> np.ndarray:
    """Silky stereo-panning air whoosh that glides across the soundstage."""
    n = int(dur * SR)
    t = np.arange(n) / SR
    prog = t / max(1e-6, dur)
    env = (np.sin(np.pi * (prog ** 0.78)) ** 1.5) * (1.0 - np.exp(-t * 90.0))
    wl = rng.normal(0, 1, n)
    wr = rng.normal(0, 1, n)
    lo_b = butter_filter(wl, [lo, min(hi * 0.55, 1600.0)], btype="band", order=2)
    hi_b = butter_filter(wr, [max(lo * 2.0, 900.0), hi], btype="band", order=2)
    body = (lo_b * (1.0 - 0.55 * prog) + hi_b * (0.35 + 0.65 * prog)) * env
    pan = pan_start + (pan_end - pan_start) * prog
    angle = (pan + 1.0) * 0.25 * math.pi
    out = np.zeros((n, 2))
    out[:, 0] = body * np.cos(angle)
    out[:, 1] = body * np.sin(angle)
    return out * gain


def sfx_shimmer_sweep(
    dur: float = 0.45,
    f_start: float = 520.0,
    f_end: float = 1280.0,
    pan_start: float = -0.45,
    pan_end: float = 0.45,
    gain: float = 0.42,
) -> np.ndarray:
    """100% unpitched, silky filtered air swoosh (zero pitched sine glide / 'zwoop')."""
    n = int(dur * SR)
    t = np.arange(n) / SR
    prog = t / max(1e-6, dur)
    n_raw = rng.normal(0, 1, n)
    lo_air = butter_filter(n_raw, [240.0, 1100.0], btype="band", order=2)
    mid_air = butter_filter(n_raw, [750.0, 2600.0], btype="band", order=2)
    hi_air = butter_filter(n_raw, [1600.0, 3800.0], btype="band", order=2)
    rising = f_end >= f_start
    w_lo = (1.0 - 0.65 * prog) if rising else (0.35 + 0.65 * prog)
    w_mid = np.sin(np.pi * prog)
    w_hi = (prog ** 1.3) if rising else ((1.0 - prog) ** 1.3)
    env = (np.sin(np.pi * prog) ** 1.5) * (1.0 - np.exp(-t * 110.0))
    sig = (lo_air * w_lo * 0.65 + mid_air * w_mid * 0.70 + hi_air * w_hi * 0.38) * env
    pan = pan_start + (pan_end - pan_start) * prog
    angle = (pan + 1.0) * 0.25 * math.pi
    out = np.zeros((n, 2))
    out[:, 0] = sig * np.cos(angle)
    out[:, 1] = sig * np.sin(angle)
    return out * gain * 0.85


def sfx_crisp_snap(pitch: float = 1.0, stereo_spread: float = 0.005) -> np.ndarray:
    """Ultra-crisp, tactile studio finger snap (woody palm-cavity pop + sharp dry crack)."""
    n = int(0.095 * SR)
    t = np.arange(n) / SR
    out = np.zeros((n, 2))
    for ch, delay in enumerate([0.0, stereo_spread]):
        tt = np.maximum(0.0, t - delay)
        mask = (t >= delay).astype(np.float64)
        # Woody finger-against-palm cavity pop (~1.8-2.4 kHz pitch drop)
        f = (1780.0 * pitch) + 1450.0 * np.exp(-tt * 360.0)
        pop = np.sin(2.0 * np.pi * np.cumsum(f) / SR) * np.exp(-tt * 125.0) * mask
        # Two-stage friction + snap crack
        pre = rng.normal(0, 1, n) * np.exp(-tt * 290.0) * mask * 0.42
        crack = rng.normal(0, 1, n) * np.exp(-np.maximum(0.0, tt - 0.0065) * 160.0) * (tt >= 0.0065) * 0.95
        air = butter_filter(pre + crack, [1450.0, 7800.0], btype="band", order=2)
        body = butter_filter(pop, [800.0, 4200.0], btype="band", order=2)
        out[:, ch] = (body * 0.56 + air * 0.88) * (1.0 - np.exp(-tt * 1400.0))
    return out * 0.92


def sfx_dry_clap(tight: bool = True, wide: float = 1.0) -> np.ndarray:
    """Tight, modern dry studio clap for sharp visual reveals and punchline locks."""
    n = int(0.18 * SR)
    t = np.arange(n) / SR
    spread = 0.52 if tight else 0.92
    strikes = [
        (0.0, 0.7, 0.45, 58.0),
        (4.2 * spread, 5.6 * spread, 0.58, 50.0),
        (9.0 * spread, 10.4 * spread, 0.72, 44.0),
        (14.0 * spread, 15.2 * spread, 0.88, 36.0),
        (18.5 * spread, 19.6 * spread, 1.00, 26.0),
    ]
    cl = np.zeros(n)
    cr = np.zeros(n)
    for dl, dr, amp, dec in strikes:
        el = np.exp(-np.maximum(0.0, t - dl * 1e-3) * dec) * (t >= dl * 1e-3)
        er = np.exp(-np.maximum(0.0, t - dr * 1e-3) * dec) * (t >= dr * 1e-3)
        cl += rng.normal(0, 1, n) * el * amp
        cr += rng.normal(0, 1, n) * er * amp
    palm_l = butter_filter(rng.normal(0, 1, n) * np.exp(-t * 42.0), [620.0, 1900.0], btype="band", order=2) * 0.55
    palm_r = butter_filter(rng.normal(0, 1, n) * np.exp(-t * 42.0), [620.0, 1900.0], btype="band", order=2) * 0.55
    cl = butter_filter(cl, [1100.0, 7400.0], btype="band", order=2) * 0.62
    cr = butter_filter(cr, [1100.0, 7400.0], btype="band", order=2) * 0.62
    out = np.zeros((n, 2))
    out[:, 0] = (palm_l + cl) * wide
    out[:, 1] = (palm_r + cr) * wide
    return out * 0.86


def sfx_card_deal(pitch: float = 1.0) -> np.ndarray:
    """Crisp fanned-card flutter + shutter click for match cuts."""
    n = int(0.11 * SR)
    t = np.arange(n) / SR
    flutter = butter_filter(rng.normal(0, 1, n), [1100 * pitch, 5200 * pitch], btype="band", order=2)
    env = (np.exp(-t * 48.0) + 0.65 * np.exp(-np.maximum(0.0, t - 0.022) * 72.0) * (t >= 0.022)) * (1.0 - np.exp(-t * 900.0))
    tick = np.sin(2.0 * np.pi * (1650.0 * pitch) * t) * np.exp(-t * 180.0) * 0.42
    return (flutter * env * 0.72 + tick) * 0.64


def sfx_wobble_tap(pitch: float = 1.0) -> np.ndarray:
    """Playful double woody wobble tap for teeter animations."""
    n = int(0.22 * SR)
    t = np.arange(n) / SR
    out = np.zeros(n)
    for dt, p_mul, amp in [(0.0, 1.0, 1.0), (0.095, 1.14, 0.78)]:
        tt = np.maximum(0.0, t - dt)
        mask = (t >= dt).astype(np.float64)
        f = (680.0 * pitch * p_mul) + 220.0 * np.exp(-tt * 140.0)
        ph = 2.0 * np.pi * np.cumsum(f) / SR
        out += np.sin(ph) * np.exp(-tt * 48.0) * (1.0 - np.exp(-tt * 700.0)) * mask * amp
    return out * 0.48


def sfx_spin_whir(dur: float = 0.55) -> np.ndarray:
    """Crisp rotational air-whir for the spin animation track."""
    n = int(dur * SR)
    t = np.arange(n) / SR
    prog = t / max(1e-6, dur)
    mod = 0.55 + 0.45 * np.sin(2.0 * np.pi * (5.5 + 4.0 * prog) * t)
    air = butter_filter(rng.normal(0, 1, n), [900.0, 4200.0], btype="band", order=2)
    tone = np.sin(2.0 * np.pi * (480.0 + 380.0 * np.sin(np.pi * prog)) * t) * 0.25
    env = np.sin(np.pi * prog) ** 1.2
    sig = (air * 0.72 + tone) * mod * env
    pan = 0.42 * np.sin(2.0 * np.pi * 2.0 * prog)
    angle = (pan + 1.0) * 0.25 * math.pi
    return np.stack([sig * np.cos(angle), sig * np.sin(angle)], axis=1) * 0.50


def sfx_stage_stomp(heavy: bool = True) -> np.ndarray:
    """Deep wooden studio-stage stomp (boot impact + wood floor resonance + tight sub)."""
    dur = 0.30 if heavy else 0.22
    n = int(dur * SR)
    t = np.arange(n) / SR
    f_sub = (46.0 if heavy else 54.0) + (110.0 if heavy else 90.0) * np.exp(-t * 52.0)
    sub = np.tanh(np.sin(2.0 * np.pi * np.cumsum(f_sub) / SR) * 1.6) * np.exp(-t * (12.5 if heavy else 17.0))
    # Wooden stage floor body (110-360 Hz resonant thud) + boot sole slap (400-1900 Hz)
    n_l = rng.normal(0, 1, n)
    n_r = rng.normal(0, 1, n)
    wood_l = butter_filter(n_l * np.exp(-t * 36.0), [105.0, 380.0], btype="band", order=2) * 0.65
    wood_r = butter_filter(n_r * np.exp(-t * 36.0), [105.0, 380.0], btype="band", order=2) * 0.65
    slap_l = butter_filter(n_l * np.exp(-t * 88.0), [420.0, 2200.0], btype="band", order=2) * 0.45
    slap_r = butter_filter(n_r * np.exp(-t * 88.0), [420.0, 2200.0], btype="band", order=2) * 0.45
    atk = 1.0 - np.exp(-t * 1100.0)
    out = np.zeros((n, 2))
    out[:, 0] = (sub * 0.90 + wood_l + slap_l) * atk
    out[:, 1] = (sub * 0.90 + wood_r + slap_r) * atk
    return out * (1.02 if heavy else 0.84)


def sfx_stadium_clap(size: float = 1.0, tight: bool = False) -> np.ndarray:
    """Rich, wide multi-person acoustic hand clap with crisp palm body and natural stagger."""
    n = int(0.24 * SR)
    t = np.arange(n) / SR
    spread = 0.55 if tight else 1.0
    strikes = [
        (0.0, 0.8, 0.36, 52.0),
        (3.5 * spread, 4.9 * spread, 0.46, 46.0),
        (7.4 * spread, 9.1 * spread, 0.58, 42.0),
        (11.8 * spread, 13.5 * spread, 0.70, 36.0),
        (16.2 * spread, 17.8 * spread, 0.84, 30.0),
        (20.5 * spread, 22.0 * spread, 0.96, 24.0),
        (24.8 * spread, 26.2 * spread, 1.00, 19.0),
    ]
    cl = np.zeros(n)
    cr = np.zeros(n)
    for dl, dr, amp, dec in strikes:
        el = np.exp(-np.maximum(0.0, t - dl * 1e-3) * dec) * (t >= dl * 1e-3)
        er = np.exp(-np.maximum(0.0, t - dr * 1e-3) * dec) * (t >= dr * 1e-3)
        cl += rng.normal(0, 1, n) * el * amp
        cr += rng.normal(0, 1, n) * er * amp
    palm_l = butter_filter(rng.normal(0, 1, n) * np.exp(-t * 36.0), [560.0, 1750.0], btype="band", order=2) * 0.62
    palm_r = butter_filter(rng.normal(0, 1, n) * np.exp(-t * 36.0), [560.0, 1750.0], btype="band", order=2) * 0.62
    cl = butter_filter(cl, [950.0, 7400.0], btype="band", order=2) * 0.58
    cr = butter_filter(cr, [950.0, 7400.0], btype="band", order=2) * 0.58
    out = np.zeros((n, 2))
    out[:, 0] = (palm_l + cl) * size
    out[:, 1] = (palm_r + cr) * size
    return out * 0.92


def sfx_stick_rim(pitch: float = 1.0) -> np.ndarray:
    """Crisp wooden stick/rim knock for tight stomp-clap groove pockets."""
    n = int(0.065 * SR)
    t = np.arange(n) / SR
    f = 920.0 * pitch + 560.0 * np.exp(-t * 210.0)
    wood = np.sin(2.0 * np.pi * np.cumsum(f) / SR) * np.exp(-t * 78.0) * 0.72
    crack = butter_filter(rng.normal(0, 1, n) * np.exp(-t * 210.0), [1400.0, 6200.0], btype="band", order=2) * 0.68
    return (wood + crack) * (1.0 - np.exp(-t * 1400.0)) * 0.84


def build_real_stomp_chops() -> np.ndarray:
    """Identical loud 1-to-1 <BANG> stomp-chops (matching `beat-1..9`) locked DEAD-ON
    the exact 4/4 visual landing frames (`88.0, 90.0, 92.0, 94.0`) for
    'Real charts -> tables -> math -> diagrams'.
    """
    buf = np.zeros((N_SAMPLES, 2))
    hits = [
        ("real-chart", 0.462),  # lands right when 462ms Morph completes (beat 88.0 = 41.085s)
        ("real-table", 0.0),    # instant hard cut on beat 90.0 (42.009s)
        ("real-math", 0.0),     # instant hard cut on beat 92.0 (42.933s)
        ("real-diagram", 0.0),  # instant hard cut on beat 94.0 (43.857s)
    ]
    for idx, (name, dt) in enumerate(hits):
        prog = idx / 3.0
        pos = s_at(name, dt)
        is_last = (idx == 3)
        add_stereo(buf, sfx_stage_stomp(heavy=True), pos, gain=1.42 if is_last else (1.22 + 0.10 * prog))
        add_stereo(buf, sfx_stadium_clap(size=1.34 if is_last else (1.16 + 0.10 * prog), tight=not is_last), pos, gain=1.34 if is_last else (1.18 + 0.10 * prog))
        add_stereo(buf, sfx_stick_rim(pitch=1.16 if is_last else (0.98 + 0.14 * prog)), pos, gain=0.88 if is_last else (0.76 + 0.10 * prog), pan=0.0)
    out = studio_reverb(buf, rt60=0.36, wet=0.17)
    pk = np.max(np.abs(out)) + 1e-9
    out = np.tanh((out / pk) * 1.35) / math.tanh(1.35) * 0.92
    return out


def build_stomp_clap_montage() -> np.ndarray:
    """Loud, unmistakable 1-to-1 cinematic <BANG> stomp-chops layered OVER the driving
    130 BPM climax groove from `beat-1` ('NATIVE Charts') through `beat-9` ('Workflows'),
    into the huge <BAAAANG> on `beat-10` ('Built in Rust.').
    """
    stomp_buf = np.zeros((N_SAMPLES, 2))

    # 1. `beat-1` ("NATIVE Charts" lands at 74.328s): ONE bold <BANG> right on the wipe landing!
    s_charts = s_at("beat-1", 0.936)
    add_stereo(stomp_buf, sfx_stage_stomp(heavy=True), s_charts, gain=1.24)
    add_stereo(stomp_buf, sfx_stadium_clap(size=1.16, tight=True), s_charts, gain=1.18)
    add_stereo(stomp_buf, sfx_stick_rim(pitch=1.00), s_charts, gain=0.76, pan=0.0)

    # 2. `beat-2` .. `beat-9` ("Equations" .. "Workflows", exact 1.5-beat 130 BPM dotted-quarter grid):
    headings = ["beat-2", "beat-3", "beat-4", "beat-5", "beat-6", "beat-7", "beat-8", "beat-9"]
    for idx, name in enumerate(headings):
        prog = idx / 7.0
        pos = s_at(name, 0.0)
        add_stereo(stomp_buf, sfx_stage_stomp(heavy=True), pos, gain=1.16 + 0.16 * prog)
        add_stereo(stomp_buf, sfx_stadium_clap(size=1.12 + 0.16 * prog, tight=True), pos, gain=1.12 + 0.16 * prog)
        add_stereo(stomp_buf, sfx_stick_rim(pitch=0.98 + 0.24 * prog), pos, gain=0.72 + 0.14 * prog, pan=0.0)

    # Tight studio room tail so each <BANG> cuts loud and crisp right over the driving 130 BPM groove!
    out = studio_reverb(stomp_buf, rt60=0.36, wet=0.17)
    pk = np.max(np.abs(out)) + 1e-9
    out = np.tanh((out / pk) * 1.35) / math.tanh(1.35) * 0.92
    return out


def sfx_metal_latch() -> np.ndarray:
    """Clean, authoritative metallic resonant latch for 'Built in Rust.'."""
    n = int(0.55 * SR)
    t = np.arange(n) / SR
    # C-minor metallic bell-overtone stack (C5 + G5 + D6 + high metallic ring)
    ring = (
        0.55 * np.sin(2.0 * np.pi * midi_to_hz(72) * t) * np.exp(-t * 5.5)
        + 0.40 * np.sin(2.0 * np.pi * midi_to_hz(79) * t) * np.exp(-t * 7.0)
        + 0.25 * np.sin(2.0 * np.pi * midi_to_hz(86) * t) * np.exp(-t * 11.0)
        + 0.16 * np.sin(2.0 * np.pi * 3420.0 * t) * np.exp(-t * 22.0)
    )
    clack = butter_filter(rng.normal(0, 1, n) * np.exp(-t * 180.0), [1800, 7200], btype="band", order=2) * 0.85
    return (ring * 0.60 + clack) * (1.0 - np.exp(-t * 1100.0)) * 0.72


def sfx_count_ticks(dur: float = 0.69, count: int = 6) -> np.ndarray:
    n = int((dur + 0.05) * SR)
    out = np.zeros((n, 2))
    for i in range(count):
        pos = int((i * (dur / count)) * SR)
        tk = sfx_micro_tick(pitch=0.92 + 0.10 * i) * 0.95
        pan = -0.32 + 0.64 * (i / max(1, count - 1))
        angle = (pan + 1.0) * 0.25 * math.pi
        end = min(n, pos + len(tk))
        chunk = tk[:end - pos]
        out[pos:end, 0] += chunk * math.cos(angle)
        out[pos:end, 1] += chunk * math.sin(angle)
    return out


def stereo_ping_pong_delay(sig: np.ndarray, delay_beats: float = 0.75, feedback: float = 0.30, wet: float = 0.26) -> np.ndarray:
    d_samp = int(round(delay_beats * BEAT * SR))
    out = np.zeros_like(sig)
    tap = butter_filter(sig, [320, 3200], btype="band", order=2)
    g = feedback
    for k in range(1, 5):
        shift = k * d_samp
        if shift >= len(sig):
            break
        if k % 2 == 1:
            out[shift:, 0] += tap[:-shift, 1] * g
            out[shift:, 1] += tap[:-shift, 0] * g
        else:
            out[shift:, 0] += tap[:-shift, 0] * g
            out[shift:, 1] += tap[:-shift, 1] * g
        g *= feedback
        tap = butter_filter(tap, 2400.0, btype="low", order=1)
    return sig + out * wet


def studio_reverb(sig: np.ndarray, rt60: float = 1.45, wet: float = 0.22) -> np.ndarray:
    ir_len = int(min(2.8, rt60 * 1.4) * SR)
    t = np.arange(ir_len) / SR
    decay = np.exp(-t * (6.9 / max(0.3, rt60)))
    onset = np.clip((t - 0.012) / 0.022, 0.0, 1.0)
    ir = np.zeros((ir_len, 2))
    ir[:, 0] = rng.normal(0, 1, ir_len) * decay * onset
    ir[:, 1] = rng.normal(0, 1, ir_len) * decay * onset
    ir = butter_filter(ir, [200.0, 4400.0], btype="band", order=2)
    ir /= (np.sqrt(np.mean(ir ** 2)) * np.sqrt(ir_len) + 1e-9)

    n_fft = 1 << int(math.ceil(math.log2(len(sig) + ir_len)))
    rev = np.zeros_like(sig)
    for ch in range(2):
        S = np.fft.rfft(sig[:, ch], n_fft)
        H = np.fft.rfft(ir[:, ch], n_fft)
        rev[:, ch] = np.fft.irfft(S * H, n_fft)[:len(sig)]
    return sig * (1.0 - wet * 0.25) + rev * wet


RHODES_A = [
    [55, 58, 62, 63, 67],  # Cm9
    [51, 55, 60, 62, 67],  # Abmaj7#11
    [51, 55, 56, 60, 63],  # Fm9
    [53, 58, 62, 65, 67],  # Gm9
]
BASS_A = [36, 32, 29, 31]

RHODES_B = [
    [55, 58, 62, 65, 70],  # Ebmaj9
    [53, 56, 60, 63, 68],  # Bb9sus4
    [51, 55, 60, 62, 67],  # Abmaj9
    [53, 58, 62, 65, 67],  # Gm9
]
BASS_B = [39, 34, 32, 31]


def build_music() -> np.ndarray:
    drums_bus = np.zeros((N_SAMPLES, 2))
    perc_bus = np.zeros((N_SAMPLES, 2))
    bass_bus = np.zeros((N_SAMPLES, 2))
    keys_bus = np.zeros((N_SAMPLES, 2))
    xylo_bus = np.zeros((N_SAMPLES, 2))
    vox_bus = np.zeros((N_SAMPLES, 2))
    pad_bus = np.zeros((N_SAMPLES, 2))
    fx_bus = np.zeros((N_SAMPLES, 2))

    kick_times: list[int] = []

    def place_kick(beat_pos: float, gain: float = 1.0, punch: float = 1.15, stomp: float = 0.85):
        s = b2s(beat_pos)
        add_stereo(drums_bus, synth_floor_stomp_kick(0.34, punch=punch, stomp_amt=stomp), s, gain=gain, pan=0.0)
        kick_times.append(s)

    def place_clap_flam(beat_pos: float, gain: float = 0.90, size: float = 1.0):
        add_stereo(drums_bus, synth_ensemble_clap(0.14, size=0.65, tight=True), b2s(beat_pos - 0.25), gain=gain * 0.55)
        add_stereo(drums_bus, synth_ensemble_clap(0.22, size=size, tight=False), b2s(beat_pos), gain=gain)

    # Opening boom + silky whoosh right on Beat 0 (0.482 s), with a subtle 0.45s breath lead-in from 0.033s
    add_stereo(fx_bus, synth_reverse_suck(dur=0.42, gain=0.14), int(0.05 * SR), gain=1.0)
    add_stereo(fx_bus, synth_trailer_boom(dur=1.55, weight=1.0), b2s(0.0), gain=0.90)
    add_stereo(fx_bus, synth_whoosh(dur=0.62, gain=0.25), b2s(0.0) + int(0.03 * SR), gain=1.0)

    for bar in range(0, 44):
        b0 = bar * 4.0
        ci = bar % 4

        is_intro_1 = (0 <= bar <= 1)
        is_intro_2 = (2 <= bar <= 7)
        is_act1 = (8 <= bar <= 15)
        is_strip_back = (16 <= bar <= 17)
        is_showcase = (18 <= bar <= 19)
        is_twist = (20 <= bar <= 21)        # "Not pixels. Objects." (bar 20 groove -> bar 21 build into Real charts at 88.0!)
        is_real_stomp = (22 <= bar <= 23)   # Real charts(88), tables(90), math(92), diagrams(94) — 100% 4/4 locked!
        is_features = (24 <= bar <= 27)     # bar 24 beats 0..2 = clean 2-beat exhale pause after Real diagrams!
        is_templates = (28 <= bar <= 31)
        is_ai_break = (32 <= bar <= 35)
        is_cli_build = (36 <= bar <= 39)
        is_climax_land = (bar == 40)        # beat-1 ("NATIVE Charts", beats 160-161) + beat-2..3 (162-163)
        is_climax_chops = (41 <= bar <= 42) # beat-4..9 (beats 164-169 -> beat-10 at 170.0 = bar 42 + 2.0!)
        is_climax = is_climax_land or is_climax_chops

        rhodes = RHODES_B[ci] if is_templates else RHODES_A[ci]
        root = BASS_B[ci] if is_templates else BASS_A[ci]
        prev_root = (BASS_B[(bar - 1) % 4] if (is_templates and bar > 28) else BASS_A[(bar - 1) % 4])

        # --- DARK MUTED RHODES STABS ---
        if is_intro_2:
            prog = (bar - 2) / 5.0
            if bar % 2 == 0:
                add_stereo(keys_bus, synth_dark_rhodes_stab(rhodes, dur=1.6 * BEAT, vel=0.66 + 0.16 * prog, dark=1.15), b2s(b0), gain=0.96)
            else:
                add_stereo(keys_bus, synth_dark_rhodes_stab(rhodes, dur=1.1 * BEAT, vel=0.60 + 0.14 * prog, dark=1.10), b2s(b0 + 1.5), gain=0.88)
        elif is_act1 or is_showcase:
            add_stereo(keys_bus, synth_dark_rhodes_stab(rhodes, dur=(2.8 if bar == 15 else 1.5) * BEAT, vel=0.84, dark=1.0), b2s(b0), gain=1.02)
            if bar != 15 and bar % 2 == 0:
                add_stereo(keys_bus, synth_dark_rhodes_stab(rhodes, dur=0.95 * BEAT, vel=0.70, dark=1.08), b2s(b0 + 2.5), gain=0.90)
            # Warm sidechained pad swell underneath Act 1/2 (and bar 19 so 0:36-0:37 flows smoothly)
            if (is_act1 and 9 <= bar < 15) or bar == 19:
                add_stereo(pad_bus, synth_dark_sub_drone(rhodes[:4], dur=BAR * 0.96, vel=0.28, cutoff=1180.0, attack=0.30, wide=1.30), b2s(b0), gain=0.64)
        elif is_twist:
            if bar == 20:
                add_stereo(keys_bus, synth_dark_rhodes_stab(rhodes, dur=2.6 * BEAT, vel=0.84, dark=1.02), b2s(b0), gain=1.02)
                add_stereo(keys_bus, synth_dark_rhodes_stab(rhodes, dur=1.1 * BEAT, vel=0.72, dark=1.06), b2s(b0 + 2.5), gain=0.92)
                add_stereo(pad_bus, synth_dark_sub_drone(rhodes[:4], dur=BAR * 0.96, vel=0.30, cutoff=1160.0, attack=0.18, wide=1.30), b2s(b0), gain=0.68)
            else:
                # Bar 21: rising harmonic anticipation into `Real charts.` (beat 88.0)
                add_stereo(keys_bus, synth_dark_rhodes_stab(rhodes, dur=2.2 * BEAT, vel=0.86, dark=0.94), b2s(b0), gain=1.02)
                add_stereo(pad_bus, synth_dark_sub_drone(rhodes[:4], dur=BAR * 0.90, vel=0.34, cutoff=1340.0, attack=0.14, wide=1.35), b2s(b0), gain=0.74)
        elif is_real_stomp:
            # 2-beat chord changes locked 1-to-1 to the 4 'Real' cards (88=Cm9, 90=Ab, 92=Fm9, 94=Gm9)
            c0 = (bar - 22) * 2
            for half_i, off in enumerate([0.0, 2.0]):
                ch = RHODES_A[c0 + half_i]
                is_final_real = (bar == 23 and off == 2.0)
                add_stereo(
                    keys_bus,
                    synth_dark_rhodes_stab(ch, dur=(2.25 if is_final_real else 1.45) * BEAT, vel=0.88 if is_final_real else 0.86, dark=0.96 if is_final_real else 0.92, wide=1.38 if is_final_real else 1.0),
                    b2s(b0 + off),
                    gain=1.04 if is_final_real else 1.00,
                )
                add_stereo(
                    pad_bus,
                    synth_dark_sub_drone(ch[:4], dur=(2.40 if is_final_real else 1.95) * BEAT, vel=0.40 if is_final_real else 0.30, cutoff=1240.0, attack=0.14, wide=1.40),
                    b2s(b0 + off),
                    gain=0.84 if is_final_real else 0.70,
                )
        elif is_features:
            if bar == 24:
                # Warm lush absorb hold across beats 96..98 (Real diagrams.) -> smooth morph anticipation 98..100 -> Bar 25 drop!
                add_stereo(keys_bus, synth_dark_rhodes_stab(rhodes, dur=2.5 * BEAT, vel=0.84, dark=1.02, wide=1.45), b2s(b0), gain=1.06)
                add_stereo(pad_bus, synth_dark_sub_drone(rhodes[:4], dur=BAR * 0.98, vel=0.46, cutoff=1240.0, attack=0.14, wide=1.45), b2s(b0), gain=0.92)
                add_stereo(keys_bus, synth_dark_rhodes_stab(rhodes, dur=1.8 * BEAT, vel=0.84, dark=0.96, wide=1.25), b2s(b0 + 2.0), gain=1.02)
            else:
                for off, d_b, v in [(0.0, 0.90, 0.86), (1.75, 0.60, 0.72), (2.5, 0.85, 0.82)]:
                    add_stereo(keys_bus, synth_dark_rhodes_stab(rhodes, dur=d_b * BEAT, vel=v, dark=0.94), b2s(b0 + off), gain=1.04)
        elif is_templates:
            add_stereo(keys_bus, synth_dark_rhodes_stab(rhodes, dur=2.2 * BEAT, vel=0.90, dark=0.88, wide=1.4), b2s(b0), gain=1.08)
            add_stereo(keys_bus, synth_dark_rhodes_stab(rhodes, dur=1.3 * BEAT, vel=0.78, dark=0.96, wide=1.4), b2s(b0 + 2.5), gain=0.98)
            add_stereo(pad_bus, synth_dark_sub_drone(rhodes[:4], dur=BAR, vel=0.46, cutoff=1400.0, attack=0.24, wide=1.40), b2s(b0), gain=0.84)
        elif is_ai_break:
            add_stereo(keys_bus, synth_dark_rhodes_stab(rhodes, dur=3.2 * BEAT, vel=0.68, dark=1.25), b2s(b0), gain=0.96)
            add_stereo(vox_bus, synth_dark_sub_drone(rhodes[:4], dur=BAR, vel=0.52, cutoff=1050.0, attack=0.35), b2s(b0), gain=0.92)
        elif is_cli_build:
            prog = (bar - 36) / 3.0
            if bar < 39:
                add_stereo(keys_bus, synth_dark_rhodes_stab(rhodes, dur=1.4 * BEAT, vel=0.68 + 0.20 * prog, dark=1.1 - 0.2 * prog), b2s(b0), gain=0.96)
        elif is_climax_land or is_climax_chops:
            # Keep the full 130 BPM harmonic energy driving underneath the loud quarter-note <BANG> stomp-chops!
            if bar < 42:
                add_stereo(keys_bus, synth_dark_rhodes_stab(rhodes, dur=1.25 * BEAT, vel=0.84, dark=0.92), b2s(b0), gain=0.98)
                add_stereo(keys_bus, synth_dark_rhodes_stab(rhodes, dur=0.90 * BEAT, vel=0.76, dark=0.96), b2s(b0 + 2.5), gain=0.92)
                add_stereo(pad_bus, synth_dark_sub_drone(rhodes[:4], dur=BAR * 0.96, vel=0.34, cutoff=1280.0, attack=0.18, wide=1.35), b2s(b0), gain=0.74)
            else:
                # Bar 42 beats 0..1.75 lead straight into "Built in Rust." at beat 170.0 (bar 42 + 2.0)
                add_stereo(keys_bus, synth_dark_rhodes_stab(rhodes, dur=1.25 * BEAT, vel=0.88, dark=0.90), b2s(b0), gain=1.0)

        # --- SUBTLE ROSEWOOD XYLOPHONE & WATER-DROP ACCENTS ---
        if is_intro_1:
            if bar == 0:
                add_stereo(xylo_bus, synth_water_drop(base_hz=780.0, sweep_ratio=2.5, vel=0.88), b2s(b0 + 2.0), gain=0.95, pan=0.25)
            if bar == 1:
                for off, m, p in [(1.5, 79, -0.30), (2.0, 82, 0.30), (2.5, 84, -0.15)]:
                    add_stereo(xylo_bus, synth_rosewood_xylophone(m, dur=0.22, vel=0.52), b2s(b0 + off), gain=0.72, pan=p)
        elif is_act1 or is_showcase:
            if bar not in (15, 19):
                x_pat = [(0.5, rhodes[-1] + 12, -0.38), (2.25, rhodes[-2] + 12, 0.38)] if bar % 2 == 0 else [(0.5, rhodes[-2] + 12, 0.36), (1.75, rhodes[-1] + 12, -0.36), (3.5, rhodes[0] + 24, 0.25)]
                for off, m, p in x_pat:
                    add_stereo(xylo_bus, synth_rosewood_xylophone(m, dur=0.20, vel=0.58), b2s(b0 + off), gain=0.78, pan=p)
        elif is_features:
            if bar != 24:
                fx_pat = [(0.25, rhodes[-1] + 12, -0.35), (1.25, rhodes[-2] + 12, 0.35), (2.75, rhodes[-1] + 12, -0.30), (3.75, rhodes[0] + 24, 0.30)]
                for idx, (off, m, p) in enumerate(fx_pat):
                    if bar % 2 == 0 and idx == 1:
                        continue
                    add_stereo(xylo_bus, synth_rosewood_xylophone(m, dur=0.19, vel=0.64), b2s(b0 + off), gain=0.84, pan=p)
        elif is_templates:
            b_xylo = [
                [(0.0, 91), (2.75, 86)],
                [(0.0, 87), (2.75, 82)],
                [(0.0, 86), (2.75, 91)],
                [(0.0, 89), (3.0, 84)],
            ]
            for idx, (off, m) in enumerate(b_xylo[ci]):
                add_stereo(xylo_bus, synth_rosewood_xylophone(m, dur=0.26, vel=0.60), b2s(b0 + off), gain=0.80, pan=0.32 if idx == 0 else -0.32)
        elif is_climax_land or is_climax_chops:
            # Keep xylophone silent during the minimal snap/clap typography montage
            pass

        # --- VOCAL CHOPS & DARK KALIMBA ---
        if is_act1 or is_showcase:
            if bar not in (15, 19):
                if bar != 8:
                    v_note = 63 if ci in (0, 1) else (60 if ci == 2 else 62)
                    add_stereo(vox_bus, synth_vocal_chop(v_note, dur=0.22, vel=0.72, vowel="ah"), b2s(b0 + 1.5), gain=0.86, pan=-0.22)
                    if bar % 2 == 1:
                        add_stereo(vox_bus, synth_vocal_chop(v_note + 2, dur=0.18, vel=0.64, vowel="eh"), b2s(b0 + 3.25), gain=0.80, pan=0.26)
                add_stereo(keys_bus, synth_dark_kalimba_pluck(rhodes[-1] + 12, dur=0.38, vel=0.60), b2s(b0 + 0.75), gain=0.82, pan=0.32)
                if bar % 2 == 0:
                    add_stereo(keys_bus, synth_dark_kalimba_pluck(rhodes[-2] + 12, dur=0.36, vel=0.54), b2s(b0 + 2.75), gain=0.78, pan=-0.30)
        elif is_twist:
            if bar == 20:
                add_stereo(keys_bus, synth_dark_kalimba_pluck(79, dur=0.55, vel=0.70), b2s(b0 + 0.0), gain=0.86, pan=0.22)
                add_stereo(keys_bus, synth_dark_kalimba_pluck(75, dur=0.45, vel=0.64), b2s(b0 + 2.0), gain=0.82, pan=-0.22)
        elif is_features:
            if bar == 24:
                # One warm ambient chime on `Real diagrams.` absorb hold + soft pickup pluck before Bar 25 downbeat
                add_stereo(keys_bus, synth_dark_kalimba_pluck(79, dur=0.58, vel=0.58), b2s(b0 + 1.0), gain=0.80, pan=-0.24)
                add_stereo(keys_bus, synth_dark_kalimba_pluck(84, dur=0.42, vel=0.66), b2s(b0 + 3.5), gain=0.86, pan=0.24)
            else:
                k_pat = [(0.5, rhodes[-1] + 12), (2.25, rhodes[-2] + 12), (3.5, rhodes[-1] + 12)] if bar % 2 == 0 else [(0.75, rhodes[-2] + 12), (2.0, rhodes[-1] + 12)]
                for off, m in k_pat:
                    add_stereo(keys_bus, synth_dark_kalimba_pluck(m, dur=0.34, vel=0.66), b2s(b0 + off), gain=0.86, pan=-0.32 if off < 2.0 else 0.32)
        elif is_templates:
            b_motifs = [
                [(0.0, 79), (1.5, 77), (2.75, 74)],
                [(0.0, 75), (1.5, 72), (2.75, 70)],
                [(0.0, 74), (1.5, 75), (2.75, 79)],
                [(0.0, 77), (1.5, 74), (3.0, 72)],
            ]
            for idx, (off, m) in enumerate(b_motifs[ci]):
                add_stereo(keys_bus, synth_dark_kalimba_pluck(m, dur=0.52, vel=0.78), b2s(b0 + off), gain=0.96, pan=-0.26 if idx % 2 == 0 else 0.26)
            if bar % 2 == 1:
                add_stereo(vox_bus, synth_vocal_chop(67, dur=0.26, vel=0.62, vowel="oh"), b2s(b0 + 2.0), gain=0.78, pan=0.0)
        elif is_ai_break:
            for off, m, p in [(0.75, 75, -0.35), (2.25, 72, 0.35)]:
                add_stereo(keys_bus, synth_dark_kalimba_pluck(m, dur=0.55, vel=0.64), b2s(b0 + off), gain=0.90, pan=p)
            if bar % 2 == 0:
                add_stereo(vox_bus, synth_vocal_chop(63, dur=0.38, vel=0.58, vowel="oh"), b2s(b0 + 3.0), gain=0.80, pan=0.0)
                add_stereo(xylo_bus, synth_water_drop(base_hz=720.0 + 90.0 * (bar == 34), sweep_ratio=2.5, vel=0.84), b2s(b0 + 1.5), gain=0.92, pan=-0.35 if bar == 32 else 0.35)
            else:
                add_stereo(xylo_bus, synth_water_drop(base_hz=920.0, sweep_ratio=2.4, vel=0.72), b2s(b0 + 3.5), gain=0.82, pan=0.28)
        elif is_climax_land or is_climax_chops:
            # Keep vocal chops silent so the foreground SFX snaps & claps own the montage
            pass

        # --- DEEP GLIDING 808 SUB-BASS ---
        if is_intro_2:
            prog = (bar - 2) / 5.0
            if bar < 7:
                add_stereo(bass_bus, synth_808_glide_bass(root, dur=2.4 * BEAT, vel=0.66 + 0.22 * prog, grit=0.28), b2s(b0), gain=0.98)
                add_stereo(bass_bus, synth_808_glide_bass(root, dur=1.1 * BEAT, vel=0.58 + 0.18 * prog, grit=0.30), b2s(b0 + 2.5), gain=0.92)
            else:
                add_stereo(bass_bus, synth_808_glide_bass(root, dur=1.8 * BEAT, vel=0.84, grit=0.35), b2s(b0), gain=1.0)
        elif is_act1 or is_showcase:
            add_stereo(bass_bus, synth_808_glide_bass(root, dur=1.45 * BEAT, vel=0.94, glide_from=prev_root if bar > 8 else None, grit=0.38), b2s(b0), gain=1.06)
            add_stereo(bass_bus, synth_808_glide_bass(root, dur=0.85 * BEAT, vel=0.86, grit=0.40), b2s(b0 + 1.5), gain=1.02)
            slide_m = root + 7 if bar % 2 == 1 else root
            add_stereo(bass_bus, synth_808_glide_bass(slide_m, dur=1.25 * BEAT, vel=0.90, glide_from=root if bar % 2 == 1 else None, grit=0.44), b2s(b0 + 2.5), gain=1.04)
        elif is_twist:
            if bar == 20:
                add_stereo(bass_bus, synth_808_glide_bass(root, dur=2.2 * BEAT, vel=0.84, grit=0.30), b2s(b0), gain=0.96)
                add_stereo(bass_bus, synth_808_glide_bass(root, dur=1.2 * BEAT, vel=0.78, grit=0.32), b2s(b0 + 2.5), gain=0.92)
            else:
                # Bar 21: rising 8th-note bass build into `Real charts.` (stops cleanly at beat 3.0 for pickup roll)
                for step in range(6):
                    add_stereo(bass_bus, synth_808_glide_bass(root, dur=0.38 * BEAT, vel=0.72 + 0.04 * step, grit=0.34 + 0.03 * step), b2s(b0 + step * 0.5), gain=0.96)
        elif is_real_stomp:
            c0 = (bar - 22) * 2
            for half_i, off in enumerate([0.0, 2.0]):
                rt = BASS_A[c0 + half_i]
                is_final_real = (bar == 23 and off == 2.0)
                add_stereo(bass_bus, synth_808_glide_bass(rt, dur=(2.05 if is_final_real else 1.75) * BEAT, vel=0.88 if is_final_real else 0.92, grit=0.28 if is_final_real else 0.44), b2s(b0 + off), gain=0.98 if is_final_real else 1.00)
        elif is_features:
            if bar == 24:
                # Warm sustained G1 -> C2 resolving sub-bass across the absorb hold (zero dead-air dropout!) + clean Bar 25 pickup
                add_stereo(bass_bus, synth_808_glide_bass(root, dur=2.45 * BEAT, vel=0.82, glide_from=31, grit=0.22), b2s(b0), gain=0.98)
                add_stereo(bass_bus, synth_808_glide_bass(root, dur=0.82 * BEAT, vel=0.80, grit=0.34), b2s(b0 + 3.0), gain=0.94)
            else:
                for off, d_b, gr in [(0.0, 0.9, 0.44), (1.0, 0.45, 0.36), (1.5, 0.85, 0.42), (2.5, 1.1, 0.46)]:
                    add_stereo(bass_bus, synth_808_glide_bass(root, dur=d_b * BEAT, vel=0.92, grit=gr), b2s(b0 + off), gain=1.06)
        elif is_templates:
            add_stereo(bass_bus, synth_808_glide_bass(root, dur=2.4 * BEAT, vel=0.94, glide_from=prev_root, grit=0.34), b2s(b0), gain=1.06)
            add_stereo(bass_bus, synth_808_glide_bass(root + 12, dur=1.2 * BEAT, vel=0.76, glide_from=root, grit=0.40), b2s(b0 + 2.5), gain=0.96)
        elif is_ai_break:
            if bar >= 34:
                add_stereo(bass_bus, synth_808_glide_bass(root, dur=2.2 * BEAT, vel=0.68, grit=0.22), b2s(b0), gain=0.92)
        elif is_cli_build:
            prog = (bar - 36) / 3.0
            for step in range(8):
                if bar == 39 and step >= 6:
                    continue
                add_stereo(bass_bus, synth_808_glide_bass(root, dur=0.38 * BEAT, vel=(0.68 + 0.28 * prog) * (1.0 if step % 2 == 0 else 0.76), grit=0.35 + 0.22 * prog), b2s(b0 + step * 0.5), gain=1.06)
        elif is_climax_land or is_climax_chops:
            # Driving 130 BPM 808 sub-bass underneath the montage (stops cleanly at beat 170.0 = bar 42 + 2.0)
            for off, d_b, gr in [(0.0, 0.90, 0.44), (1.5, 0.85, 0.42), (2.5, 1.05, 0.46)]:
                if bar == 42 and off >= 2.0:
                    continue
                add_stereo(bass_bus, synth_808_glide_bass(root, dur=d_b * BEAT, vel=0.88, grit=gr), b2s(b0 + off), gain=0.98)

        # --- FLOOR-STOMP KICKS ---
        if is_intro_2:
            prog = (bar - 2) / 5.0
            kicks = [0.0, 2.5] if bar < 4 else [0.0, 1.5, 2.5]
            for kp in kicks:
                if bar == 7 and kp >= 2.5:
                    continue
                place_kick(b0 + kp, gain=0.72 + 0.26 * prog, punch=0.95 + 0.24 * prog, stomp=0.90)
        elif is_act1 or is_showcase or is_templates:
            kicks = [0.0, 1.5, 2.5] if bar % 2 == 0 else [0.0, 0.75, 1.5, 2.5, 3.5]
            for kp in kicks:
                g = 1.02 if kp in (0.0, 1.5, 2.5) else 0.72
                place_kick(b0 + kp, gain=g, punch=1.18, stomp=0.90)
        elif is_twist:
            if bar == 20:
                for kp in [0.0, 2.5]:
                    place_kick(b0 + kp, gain=0.84, punch=1.04, stomp=0.78)
            else:
                for kp in [0.0, 1.0, 2.0]:
                    place_kick(b0 + kp, gain=0.86 + 0.06 * kp, punch=1.08, stomp=0.85)
        elif is_real_stomp:
            # `<BANG>` stomp-chops own beats 88, 90, 92, 94; supporting kicks on 89, 91, 93 keep 130 BPM driving.
            # Stop immediately after beat 94 (`Real diagrams.` <BAAAANG!>) so the absorb hold begins cleanly!
            kps = [1.0, 3.0] if bar == 22 else [1.0]
            for kp in kps:
                place_kick(b0 + kp, gain=0.84, punch=1.08, stomp=0.72)
        elif is_features:
            if bar == 24:
                # Let Bar 24 breathe cleanly (absorb hold 96..98 -> morph pickup 98..100) so Bar 25 beat 0 (100.0) drops BIG!
                pass
            else:
                for kp in [0.0, 1.0, 1.5, 2.5, 3.25]:
                    g = 1.04 if kp in (0.0, 1.5, 2.5) else 0.78
                    place_kick(b0 + kp, gain=g, punch=1.22, stomp=1.02)
        elif is_cli_build:
            if bar >= 37:
                prog = (bar - 37) / 2.0
                for kp in [0.0, 1.0, 2.0, 3.0]:
                    if bar == 39 and kp >= 3.0:
                        continue
                    place_kick(b0 + kp, gain=0.76 + 0.28 * prog, punch=0.98 + 0.26 * prog, stomp=1.05)
        elif is_climax_land or is_climax_chops:
            # The quarter-note <BANG> stomp-chops ARE the main drums on beats 160 & 162..169 (zero double-kick flam!).
            # Place one supporting kick on beat 161 (bar 40 + 1.0) so the 130 BPM pulse never pauses during `beat-1`.
            if bar == 40:
                place_kick(b0 + 1.0, gain=0.84, punch=1.08, stomp=0.72)

        # --- ENSEMBLE CLAPS, SNAPS, RIMS, LOW TOMS & FOLEY ---
        if is_intro_1:
            for step in range(8):
                swing = 0.022 if step % 2 == 1 else 0.0
                add_stereo(perc_bus, synth_foley_tick(0.026, pitch=1.0 + 0.14 * (step % 3)), b2s(b0 + step * 0.5 + swing), gain=0.56 if step % 2 == 0 else 0.32, pan=-0.30 if step % 2 == 0 else 0.30)
            for off, p in [(0.5, -0.22), (1.0, 0.0), (2.25, 0.28), (3.0, 0.0)]:
                add_stereo(perc_bus, synth_finger_snap(0.085, pitch=1.0 + 0.05 * off), b2s(b0 + off), gain=0.86, pan=p)
            add_stereo(drums_bus, synth_ensemble_clap(0.20, size=0.82, tight=True), b2s(b0 + 1.0), gain=0.76)
            add_stereo(drums_bus, synth_ensemble_clap(0.22, size=0.95, tight=False), b2s(b0 + 3.0), gain=0.88)
            if bar == 1:
                place_clap_flam(b0 + 3.5, gain=0.78, size=0.90)
                add_stereo(perc_bus, synth_wood_rim(0.055, pitch=1.1), b2s(b0 + 1.75), gain=0.62, pan=0.35)
                add_stereo(perc_bus, synth_wood_rim(0.055, pitch=0.92), b2s(b0 + 2.75), gain=0.62, pan=-0.35)
            # Organic woodblock & clave foley in the opening
            add_stereo(perc_bus, synth_woodblock_foley(pitch=0.96 if bar == 0 else 1.08), b2s(b0 + 1.25), gain=0.58, pan=-0.42)
            add_stereo(perc_bus, synth_clave_foley(pitch=1.04), b2s(b0 + 2.50), gain=0.48, pan=0.44)

        if is_intro_2 and bar <= 5:
            # Subtle organic woodblock/clave accents carrying through the intro build
            add_stereo(perc_bus, synth_woodblock_foley(pitch=1.0 + 0.06 * (bar % 2)), b2s(b0 + 0.75), gain=0.46, pan=-0.40)
            add_stereo(perc_bus, synth_clave_foley(pitch=0.98 + 0.08 * (bar % 2)), b2s(b0 + 2.25), gain=0.42, pan=0.42)

        if is_strip_back or (is_twist and bar == 20):
            for step in range(8):
                swing = 0.022 if step % 2 == 1 else 0.0
                add_stereo(perc_bus, synth_foley_tick(0.026, pitch=1.05 + 0.12 * (step % 2)), b2s(b0 + step * 0.5 + swing), gain=0.46 if step % 2 == 0 else 0.26, pan=-0.32 if step % 2 == 0 else 0.32)
            for off, p in [(0.5, -0.28), (1.0, 0.0), (1.75, 0.30), (2.5, -0.24), (3.0, 0.0), (3.5, 0.26)]:
                add_stereo(perc_bus, synth_finger_snap(0.085), b2s(b0 + off), gain=0.82, pan=p)
            if not is_twist:
                add_stereo(drums_bus, synth_ensemble_clap(0.22, size=1.02), b2s(b0 + 1.0), gain=0.94)
                place_clap_flam(b0 + 3.0, gain=0.96, size=1.06)
                add_stereo(perc_bus, synth_low_tom(0.24, freq=108.0), b2s(b0 + 0.0), gain=0.82, pan=-0.18)
                add_stereo(perc_bus, synth_low_tom(0.22, freq=128.0), b2s(b0 + 2.25), gain=0.76, pan=0.22)
                if bar == 17:
                    add_stereo(perc_bus, synth_low_tom(0.20, freq=142.0), b2s(b0 + 3.5), gain=0.84, pan=0.0)
            else:
                add_stereo(drums_bus, synth_ensemble_clap(0.22, size=0.92), b2s(b0 + 1.0), gain=0.78)
                add_stereo(drums_bus, synth_ensemble_clap(0.22, size=0.96), b2s(b0 + 3.0), gain=0.84)
            add_stereo(perc_bus, synth_wood_rim(0.055, pitch=1.15), b2s(b0 + 0.75), gain=0.64, pan=0.35)
            add_stereo(perc_bus, synth_wood_rim(0.055, pitch=0.90), b2s(b0 + 2.25), gain=0.64, pan=-0.35)

        if is_intro_2 or is_act1 or is_showcase or (is_features and bar != 24) or is_templates:
            for bp in [1.0, 3.0]:
                if bar == 7 and bp >= 3.0:
                    continue
                g = 0.86 if not is_intro_2 else 0.76
                if bp == 3.0 and (is_features or bar % 2 == 1):
                    place_clap_flam(b0 + bp, gain=g, size=0.92)
                else:
                    add_stereo(drums_bus, synth_ensemble_clap(0.22, size=0.96 if not is_intro_2 else 0.85), b2s(b0 + bp), gain=g)
                if not is_intro_2:
                    add_stereo(drums_bus, synth_tight_snare(0.15, pitch=1.02 if bp == 3.0 else 0.98), b2s(b0 + bp), gain=0.56)

            if not is_intro_2 and bar not in (7, 19) and bar % 2 == 0:
                add_stereo(fx_bus, synth_reverse_suck(dur=0.20, gain=0.18), b2s(b0 + 3.0) - int(0.20 * SR), gain=1.0)

            if not is_intro_2 and bar not in (7, 19):
                add_stereo(perc_bus, synth_finger_snap(0.085), b2s(b0 + 0.75), gain=0.54, pan=-0.36)
                add_stereo(perc_bus, synth_wood_rim(0.055, pitch=1.14), b2s(b0 + 1.75), gain=0.50, pan=0.34)
                add_stereo(perc_bus, synth_finger_snap(0.085), b2s(b0 + 2.75), gain=0.56, pan=0.36)
                add_stereo(perc_bus, synth_wood_rim(0.055, pitch=0.92), b2s(b0 + 3.25), gain=0.48, pan=-0.34)
                if bar % 2 == 1 or is_features:
                    add_stereo(drums_bus, synth_ensemble_clap(0.16, size=0.84, tight=True), b2s(b0 + 3.5), gain=0.58)
                if is_features and bar % 2 == 1:
                    add_stereo(perc_bus, synth_low_tom(0.22, freq=112.0), b2s(b0 + 3.25), gain=0.70, pan=-0.22)
                    add_stereo(perc_bus, synth_low_tom(0.20, freq=132.0), b2s(b0 + 3.75), gain=0.74, pan=0.22)

        if bar == 24:
            # Bespoke airy pulse during `Real diagrams.` absorb hold (96..98) + smooth rising pickup during `motion` morph (98..100) into Bar 25 drop!
            add_stereo(perc_bus, synth_foley_tick(0.026, pitch=1.02), b2s(b0 + 0.0), gain=0.38, pan=-0.20)
            add_stereo(perc_bus, synth_finger_snap(0.085, pitch=0.96), b2s(b0 + 1.0), gain=0.46, pan=0.18)
            for idx, off in enumerate([2.5, 3.0, 3.5, 3.75]):
                prog = idx / 3.0
                add_stereo(perc_bus, synth_low_tom(0.18, freq=106.0 + 34.0 * prog), b2s(b0 + off), gain=0.36 + 0.34 * prog, pan=-0.22 + 0.44 * (idx % 2))
                add_stereo(drums_bus, synth_tight_snare(0.12, pitch=0.96 + 0.24 * prog), b2s(b0 + off), gain=0.28 + 0.36 * prog, pan=0.0)
                if idx >= 2:
                    add_stereo(drums_bus, synth_ensemble_clap(0.15, size=0.84 + 0.14 * prog, tight=True), b2s(b0 + off), gain=0.40 + 0.28 * prog)

        if is_ai_break:
            for step in range(8):
                swing = 0.022 if step % 2 == 1 else 0.0
                add_stereo(perc_bus, synth_foley_tick(0.026, pitch=1.05 + 0.14 * (step % 3)), b2s(b0 + step * 0.5 + swing), gain=0.46 if step % 2 == 0 else 0.24, pan=-0.32 if step % 2 == 0 else 0.32)
            add_stereo(perc_bus, synth_finger_snap(0.085), b2s(b0 + 1.0), gain=0.58, pan=-0.20)
            add_stereo(perc_bus, synth_finger_snap(0.085), b2s(b0 + 3.0), gain=0.64, pan=0.20)
            # Tactile hollow woodblock & clave foley in the quiet AI / build-on section
            add_stereo(perc_bus, synth_woodblock_foley(pitch=0.94 + 0.08 * (bar % 2)), b2s(b0 + 0.75), gain=0.52, pan=-0.42)
            add_stereo(perc_bus, synth_clave_foley(pitch=1.06), b2s(b0 + 2.25), gain=0.44, pan=0.42)

        if is_intro_2 or is_act1 or is_showcase or is_twist or is_real_stomp or (is_features and bar != 24) or is_templates or (is_cli_build and bar >= 37) or is_climax:
            for step in range(16):
                if (bar == 7 and step >= 12) or (bar == 21 and step >= 10) or (bar == 23 and step >= 8) or (bar == 39 and step >= 12) or (bar == 42 and step >= 8):
                    continue
                swing = 0.022 if step % 2 == 1 else 0.0
                is_open = (step in [2, 6, 10, 14] if (is_climax or is_real_stomp) else step in [2, 10]) and (is_act1 or is_real_stomp or is_features or is_templates or is_climax)
                base_g = 0.48 if step % 4 == 2 else (0.30 if step % 2 == 0 else 0.16)
                if is_climax:
                    base_g *= 1.04
                elif is_intro_2 or is_cli_build or is_twist:
                    base_g *= 0.76
                pan = 0.24 if step % 2 == 0 else -0.24
                add_stereo(drums_bus, synth_hat(0.042, open_amt=0.52 if is_open else 0.0, bright=1.08 if is_climax else 0.94), b2s(b0 + step * 0.25 + swing), gain=base_g, pan=pan)
                if not is_intro_2 and not is_cli_build and not is_twist:
                    add_stereo(perc_bus, synth_shaker(0.036), b2s(b0 + step * 0.25 + swing), gain=0.44 if step % 4 == 2 else 0.22, pan=-0.34 if step % 2 == 0 else 0.34)

        if bar in (7, 17, 21, 39):
            if bar == 21:
                # Tight pitch-rising snare/clap/tom pickup building straight into `Real charts.` at beat 88.0!
                roll_steps = [2.0, 2.5, 2.75, 3.0, 3.25, 3.5]
            elif bar == 39:
                roll_steps = [1.0, 1.5, 1.75, 2.0, 2.25, 2.5, 2.75]
            else:
                roll_steps = [2.0, 2.5, 2.75, 3.0, 3.25, 3.5]
            for idx, off in enumerate(roll_steps):
                prog = idx / max(1, len(roll_steps) - 1)
                add_stereo(drums_bus, synth_tight_snare(0.12, pitch=0.92 + 0.38 * prog), b2s(b0 + off), gain=(0.42 if bar == 21 else 0.48) + 0.40 * prog, pan=0.0)
                add_stereo(drums_bus, synth_ensemble_clap(0.16, size=0.80 + 0.25 * prog, tight=True), b2s(b0 + off), gain=(0.38 if bar == 21 else 0.42) + 0.42 * prog)
                add_stereo(perc_bus, synth_low_tom(0.18, freq=105.0 + 45.0 * prog), b2s(b0 + off), gain=0.38 + 0.36 * prog, pan=-0.2 + 0.4 * (idx % 2))
            if bar == 39:
                add_stereo(fx_bus, synth_whoosh(dur=0.42, gain=0.26), b2s(b0 + 3.05), gain=1.0)

    # -----------------------------------------------------------------------
    # PRO TRANSITIONS & STORY MOMENTS (BEAT-LOCKED TO SILENT.MP4!)
    # -----------------------------------------------------------------------
    # 1. Act 1 Drop (Bar 8 = beat 32 = 15.251s -> `tag` 15.246s!)
    add_stereo(fx_bus, synth_air_riser(dur=2.1, gain=0.22), b2s(32.0) - int(2.1 * SR), gain=1.0)
    add_stereo(fx_bus, synth_trailer_boom(dur=1.2, weight=0.70), b2s(32.0), gain=0.84)
    add_stereo(fx_bus, synth_downlifter_wash(dur=1.5, gain=0.20), b2s(32.0), gain=1.0)

    # 2. Strip-Back (Bar 16 = beat 64 = 30.020s -> `visualize` 30.030s!) & Return (Bar 18)
    add_stereo(fx_bus, synth_downlifter_wash(dur=1.7, gain=0.22), b2s(64.0), gain=1.0)
    add_stereo(fx_bus, synth_air_riser(dur=2.0, gain=0.20), b2s(72.0) - int(2.0 * SR), gain=1.0)
    add_stereo(fx_bus, synth_whoosh(dur=0.50, gain=0.22), b2s(72.0) - int(0.45 * SR), gain=1.0)
    add_stereo(fx_bus, synth_downlifter_wash(dur=1.3, gain=0.18), b2s(72.0), gain=1.0)

    # 3. Seamless transition into "Not pixels. Objects." (Bar 20 = beat 80 = 37.405s)
    add_stereo(fx_bus, synth_downlifter_wash(dur=1.4, gain=0.18), b2s(80.0), gain=1.0)

    # 4. Build & Drop onto `Real charts.` (beat 88 = 41.097s), `<BAAAANG!>` bloom on `Real diagrams.` (beat 94 = 43.866s),
    #    then smooth morph riser (beats 98..100) into crisp Bar 25 downbeat drop right as `motion` animations launch (beat 100 = 46.636s)!
    add_stereo(fx_bus, synth_air_riser(dur=1.8, gain=0.20), b2s(88.0) - int(1.8 * SR), gain=1.0)
    add_stereo(fx_bus, synth_trailer_boom(dur=1.15, weight=0.68), b2s(88.0), gain=0.76)
    add_stereo(fx_bus, synth_downlifter_wash(dur=1.1, gain=0.16), b2s(88.0), gain=1.0)
    add_stereo(fx_bus, synth_trailer_boom(dur=1.45, weight=0.68), b2s(94.0), gain=0.78)
    add_stereo(fx_bus, synth_downlifter_wash(dur=1.8, gain=0.22), b2s(94.0), gain=1.0)
    add_stereo(fx_bus, synth_air_riser(dur=0.92, gain=0.18), b2s(98.0), gain=1.0)
    add_stereo(fx_bus, synth_downlifter_wash(dur=1.0, gain=0.14), b2s(100.0), gain=1.0)

    # 5. Templates B-Section Lift (Bar 28 = beat 112 = 52.174s -> `data-new` / `brand-a`)
    add_stereo(fx_bus, synth_air_riser(dur=1.2, gain=0.16), b2s(112.0) - int(1.2 * SR), gain=1.0)
    add_stereo(fx_bus, synth_downlifter_wash(dur=1.4, gain=0.18), b2s(112.0), gain=1.0)

    # 6. AI Breakdown (Bar 32 = beat 128 = 59.559s -> `ai` 59.565s!)
    add_stereo(fx_bus, synth_downlifter_wash(dur=2.0, gain=0.24), b2s(128.0), gain=1.0)

    # 7. WIPE -> "NATIVE Charts" (Bar 40 = beat 160 = 74.328s): full energy drop into driving 130 BPM climax!
    add_stereo(fx_bus, synth_air_riser(dur=2.4, gain=0.20), b2s(160.0) - int(2.4 * SR), gain=1.0)
    add_stereo(fx_bus, synth_trailer_boom(dur=1.25, weight=0.72), b2s(160.0), gain=0.76)
    add_stereo(fx_bus, synth_downlifter_wash(dur=1.2, gain=0.18), b2s(160.0), gain=1.0)

    # Rising filtered air tension under `beat-2`..`beat-9` (75.24s -> 78.94s) into "Built in Rust."
    add_stereo(fx_bus, synth_air_riser(dur=3.70, gain=0.16), int(round(SCENES["beat-2"] * SR)), gain=1.0)

    # 8. "BUILT IN RUST." (beat 170 = 78.944s -> `beat-10` 78.936s!): HUGE <BAAAANG>!
    rust_s = b2s(170.0)
    add_stereo(fx_bus, synth_trailer_boom(dur=2.25, weight=1.12), rust_s, gain=1.06)
    add_stereo(fx_bus, synth_climax_crash(dur=1.8), rust_s, gain=0.72)
    add_stereo(fx_bus, synth_downlifter_wash(dur=1.7, gain=0.22), rust_s, gain=1.0)
    add_stereo(drums_bus, synth_ensemble_clap(0.24, size=1.12), rust_s, gain=0.98)
    add_stereo(keys_bus, synth_dark_rhodes_stab(RHODES_A[0] + [RHODES_A[0][0] + 12], dur=2.5, vel=0.92, dark=0.92, wide=1.5), rust_s, gain=1.08)

    # 9. "ONE MORE THING" (beat 174 = 80.790s -> `meta` 80.784s!)
    meta_s = b2s(174.0)
    add_stereo(vox_bus, synth_dark_sub_drone(RHODES_A[1][:4], dur=3.4, vel=0.56, cutoff=1050.0, attack=0.30), meta_s, gain=0.96)
    add_stereo(keys_bus, synth_dark_rhodes_stab(RHODES_A[1], dur=3.2, vel=0.66, dark=1.18), meta_s, gain=0.92)
    for i, dt_b in enumerate([0.0, 1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 6.5, 7.0]):
        add_stereo(perc_bus, synth_foley_tick(0.026, pitch=0.95 + 0.08 * (i % 2)), b2s(174.0 + dt_b), gain=0.44 + 0.04 * i, pan=-0.18 if i % 2 == 0 else 0.18)
        if dt_b in (2.0, 4.0, 6.0, 7.0):
            add_stereo(perc_bus, synth_low_tom(0.24, freq=96.0 + 6.0 * (dt_b / 2.0)), b2s(174.0 + dt_b), gain=0.45 + 0.08 * (dt_b / 2.0), pan=0.0)
    add_stereo(fx_bus, synth_whoosh(dur=0.50, gain=0.23), b2s(182.0) - int(0.45 * SR), gain=1.0)

    # 10. "Create. Compose. Compile." (beat 182 = 84.482s -> `verbs` 84.480s!)
    verbs_s = b2s(182.0)
    verb_hits = [
        (0.0, RHODES_A[1], 32),          # Ab
        (1.5 * BEAT, RHODES_A[3], 31),   # G
        (3.0 * BEAT, RHODES_A[0], 36),   # C
    ]
    for dt, ch, b_root in verb_hits:
        pos = verbs_s + int(dt * SR)
        add_stereo(drums_bus, synth_floor_stomp_kick(0.32, punch=1.22, stomp_amt=1.10), pos, gain=0.98, pan=0.0)
        add_stereo(drums_bus, synth_ensemble_clap(0.22, size=1.06), pos, gain=0.88)
        add_stereo(keys_bus, synth_dark_rhodes_stab(ch, dur=0.72, vel=0.90, dark=0.94), pos, gain=1.06)
        add_stereo(bass_bus, synth_808_glide_bass(b_root, dur=0.60, vel=0.90, grit=0.40), pos, gain=1.04)

    # 11. END CARD (beat 188 = 87.251s -> `end` 87.252s!! Generous 7.7s cinematic resolve + PresentLib sonic logo)
    end_s = b2s(188.0)
    add_stereo(fx_bus, synth_trailer_boom(dur=2.4, weight=0.90), end_s, gain=0.88)
    add_stereo(keys_bus, synth_dark_rhodes_stab(RHODES_A[0], dur=3.8, vel=0.86, dark=1.0, wide=1.4), end_s, gain=1.06)
    add_stereo(vox_bus, synth_dark_sub_drone(RHODES_A[0][:4], dur=3.5, vel=0.58, cutoff=1200.0, attack=0.10, wide=1.5), end_s, gain=0.96)
    add_stereo(bass_bus, synth_808_glide_bass(36, dur=3.0, vel=0.86, grit=0.28), end_s, gain=0.98)
    add_stereo(perc_bus, synth_finger_snap(0.085), end_s + int(0.02 * SR), gain=0.72, pan=0.0)

    # Sidechain & spatial mix
    sc = np.ones(N_SAMPLES, dtype=np.float64)
    sc_len = int(0.18 * SR)
    t_sc = np.arange(sc_len) / SR
    duck_curve = 1.0 - 0.72 * np.exp(-t_sc * 20.0) * (1.0 - np.exp(-t_sc * 550.0))
    for ks in kick_times:
        e = min(N_SAMPLES, ks + sc_len)
        l = e - ks
        if l > 0:
            sc[ks:e] = np.minimum(sc[ks:e], duck_curve[:l])

    bass_bus *= (0.24 + 0.76 * sc)[:, None]
    keys_bus *= (0.58 + 0.42 * sc)[:, None]
    vox_bus *= (0.46 + 0.54 * sc)[:, None]
    pad_bus *= (0.72 + 0.28 * sc)[:, None]

    vox_wet = stereo_ping_pong_delay(vox_bus, delay_beats=0.75, feedback=0.28, wet=0.26)
    keys_wet = stereo_ping_pong_delay(keys_bus, delay_beats=0.75, feedback=0.22, wet=0.18)
    xylo_wet = stereo_ping_pong_delay(xylo_bus, delay_beats=0.75, feedback=0.20, wet=0.20)
    melodic_bus = keys_wet * 1.24 + xylo_wet * 0.92 + vox_wet * 1.12 + pad_bus * 1.0 + fx_bus * 0.96
    melodic_rev = studio_reverb(melodic_bus, rt60=1.45, wet=0.20)

    perc_send = butter_filter(drums_bus + perc_bus, 320.0, btype="high", order=2)
    drums_rev = studio_reverb(perc_send, rt60=0.52, wet=0.14) - perc_send * (1.0 - 0.14 * 0.25)

    mix = drums_bus * 1.16 + perc_bus * 1.18 + drums_rev * 0.40 + bass_bus * 0.84 + melodic_rev
    mix = butter_filter(mix, 28.0, btype="high", order=2)

    # Silky low-pass filter dives leading into quiet breakdowns (`visualize`, `ai`, `meta`)
    apply_filter_dive(mix, SCENES["visualize"], dive_dur=0.34, cutoff=340.0)
    apply_filter_dive(mix, SCENES["ai"], dive_dur=0.36, cutoff=320.0)
    apply_filter_dive(mix, SCENES["meta"], dive_dur=0.32, cutoff=360.0)

    # Gentle pre-drop breath only before the final `end` card (no harsh mid-groove dead-air breaks!)
    apply_dead_air_cut(mix, SCENES["end"], cut_dur=0.16, floor_gain=0.22)

    fade_len = int(1.8 * SR)
    fade = np.linspace(1.0, 0.0, fade_len) ** 1.6
    mix[-fade_len:] *= fade[:, None]

    peak = np.max(np.abs(mix)) + 1e-9
    mix = mix / peak * 0.90
    mix = np.tanh(mix * 1.12) / math.tanh(1.12) * 0.88
    return mix


def build_sfx_layer() -> np.ndarray:
    """Rich, animation-synced UI & motion SFX across all 41 slides, tuned to C minor."""
    sfx = np.zeros((N_SAMPLES, 2))

    # 1. hook (2.343s, trans 923ms): zoom through P stem + kinetic words + teetering tiles
    add_stereo(sfx, sfx_stereo_whoosh(dur=0.68, lo=220, hi=3200, pan_start=-0.35, pan_end=0.35, gain=0.58), s_at("hook", 0.099), gain=1.0)
    add_stereo(sfx, sfx_pitched_pop(1, gain=0.58), s_at("hook", 1.056), gain=1.0, pan=-0.26)       # "Stop"
    add_stereo(sfx, sfx_pitched_pop(3, gain=0.62), s_at("hook", 1.287), gain=1.0, pan=0.0)         # "dragging"
    add_stereo(sfx, sfx_pitched_pop(5, gain=0.72), s_at("hook", 1.518), gain=1.0, pan=0.26)        # "boxes." pill
    add_stereo(sfx, sfx_crisp_snap(pitch=1.02), s_at("hook", 1.518), gain=0.88)                    # sparing snap on "boxes."
    add_stereo(sfx, sfx_wobble_tap(0.95), s_at("hook", 1.749), gain=0.55, pan=-0.32)               # tile-2 teeter
    add_stereo(sfx, sfx_wobble_tap(1.12), s_at("hook", 1.980), gain=0.55, pan=0.32)                # tile-4 teeter

    # 2. snap (6.006s, trans 462ms): tiles snap into row + 5 rising C-minor pops as row pulses L->R
    add_stereo(sfx, sfx_crisp_snap(pitch=1.08), s_at("snap", 0.0), gain=0.96)                      # hero snap as tiles align!
    add_stereo(sfx, sfx_ui_click(1.08), s_at("snap", 0.0), gain=0.65, pan=0.0)
    for dt, deg, p in zip([1.386, 1.517, 1.651, 1.749, 1.881], [1, 3, 5, 7, 8], [-0.40, -0.20, 0.0, 0.20, 0.40]):
        add_stereo(sfx, sfx_pitched_pop(deg, gain=0.82), s_at("snap", dt), gain=1.0, pan=p)

    # 3. html (8.778s, trans 692ms): tiles morph into 5 code-line bars
    add_stereo(sfx, sfx_stereo_whoosh(dur=0.48, lo=340, hi=3000, pan_start=-0.35, pan_end=0.45, gain=0.44), s_at("html", 0.05), gain=1.0)
    add_stereo(sfx, sfx_micro_tick(1.05), s_at("html", 0.56), gain=0.62, pan=0.28)

    # 4. pptx (12.012s, trans 692ms): code lines morph into slide card + 3 rising chart bars
    add_stereo(sfx, sfx_shimmer_sweep(dur=0.52, f_start=440, f_end=980, pan_start=-0.25, pan_end=0.40, gain=0.46), s_at("pptx", 0.06), gain=1.0)
    for i, dt in enumerate([0.46, 0.54, 0.62]):
        add_stereo(sfx, sfx_micro_tick(0.95 + 0.14 * i), s_at("pptx", dt), gain=0.64, pan=0.10 + 0.12 * i)

    # 5. tag (15.246s, trans 462ms): dark-stage flip + tight clap (music boom + downlifter carry the weight)
    add_stereo(sfx, sfx_stereo_whoosh(dur=0.42, lo=280, hi=2600, pan_start=-0.30, pan_end=0.30, gain=0.34), s_at("tag", 0.0), gain=1.0)
    add_stereo(sfx, sfx_dry_clap(tight=True, wide=0.90), s_at("tag", 0.01), gain=0.68)             # crisp clap on dark-stage flip

    # 6. meet (17.094s, trans 692ms): brackets open apart + wordmark chime
    add_stereo(sfx, sfx_stereo_whoosh(dur=0.45, lo=360, hi=3200, pan_start=0.0, pan_end=0.0, gain=0.42), s_at("meet", 0.05), gain=1.0)
    add_stereo(sfx, sfx_chime_cminor(), s_at("meet", 0.858), gain=0.96)

    # 7. editor (19.866s, trans 692ms): 6 lines of code typed + preview chart build + Build click
    for dt in [0.924, 1.386, 1.848, 2.211, 2.673, 3.135]:
        add_stereo(sfx, sfx_type_burst(dur=0.30, n_keys=5), s_at("editor", dt), gain=0.88)
    for i, dt in enumerate([3.00, 3.15, 3.30]):
        add_stereo(sfx, sfx_micro_tick(1.0 + 0.12 * i), s_at("editor", dt), gain=0.60, pan=0.32)
    add_stereo(sfx, sfx_ui_click(1.22), s_at("editor", 3.597), gain=1.05, pan=0.14)

    # 8. output (24.024s, trans 692ms): editor slides off left + native chart builds + confirm chord
    add_stereo(sfx, sfx_stereo_whoosh(dur=0.52, lo=280, hi=3000, pan_start=0.40, pan_end=-0.45, gain=0.48), s_at("output", 0.05), gain=1.0)
    for i, dt in enumerate([0.824, 0.974, 1.124]):
        add_stereo(sfx, sfx_micro_tick(1.02 + 0.15 * i), s_at("output", dt), gain=0.72, pan=0.15 + 0.10 * i)
    add_stereo(sfx, sfx_compile_ding(), s_at("output", 0.824), gain=0.98)
    add_stereo(sfx, sfx_crisp_snap(pitch=1.04), s_at("output", 1.154), gain=0.82)                  # crisp snap on "canvas."

    # 9. explain (26.796s, trans 692ms): "Explain." pop + rocket liftoff + stage separation + riser
    add_stereo(sfx, sfx_pitched_pop(5, gain=0.64), s_at("explain", 0.81), gain=1.0, pan=-0.30)
    add_stereo(sfx, synth_trailer_boom(dur=1.25, weight=0.52), s_at("explain", 1.089), gain=0.62)
    riser_dur = SCENES["visualize"] - (SCENES["explain"] + 1.089)
    add_stereo(sfx, synth_air_riser(dur=riser_dur, gain=0.26), s_at("explain", 1.089), gain=1.0)
    add_stereo(sfx, sfx_stereo_whoosh(dur=0.42, lo=420, hi=3800, pan_start=0.22, pan_end=0.22, gain=0.36), s_at("explain", 1.96), gain=1.0)

    # 10. visualize (30.030s, trans 462ms): Sankey bar grow + 3 curved ribbons wipe L->R + 3 right bars
    add_stereo(sfx, sfx_ui_click(0.92), s_at("visualize", 0.462), gain=0.70, pan=-0.15)
    for dt, f0, f1 in [(0.808, 420, 840), (1.038, 520, 1020), (1.269, 640, 1280)]:
        add_stereo(sfx, sfx_shimmer_sweep(dur=0.36, f_start=f0, f_end=f1, pan_start=-0.10, pan_end=0.45, gain=0.46), s_at("visualize", dt), gain=1.0)
    for i, dt in enumerate([1.154, 1.385, 1.615]):
        add_stereo(sfx, sfx_micro_tick(1.0 + 0.14 * i), s_at("visualize", dt), gain=0.68, pan=0.38)

    # 11. animate (32.340s, trans 462ms): orbit path draw + spacecraft orbital motion path (1.8s)
    add_stereo(sfx, sfx_shimmer_sweep(dur=0.65, f_start=480, f_end=1120, pan_start=0.05, pan_end=0.48, gain=0.42), s_at("animate", 0.577), gain=1.0)
    add_stereo(sfx, sfx_stereo_whoosh(dur=1.45, lo=360, hi=3400, pan_start=-0.15, pan_end=0.52, gain=0.46), s_at("animate", 0.808), gain=1.0)
    add_stereo(sfx, sfx_pitched_pop(7, gain=0.58), s_at("animate", 1.55), gain=1.0, pan=0.42)       # moon flyby apex

    # 12. reveal (35.112s, trans 923ms): film shrinks into slide + "It's PowerPoint." impact (zero audio break!)
    add_stereo(sfx, sfx_stereo_whoosh(dur=0.62, lo=240, hi=3200, pan_start=0.45, pan_end=-0.45, gain=0.54), s_at("reveal", 0.165), gain=1.0)
    add_stereo(sfx, sfx_ui_click(1.05), s_at("reveal", 1.04), gain=0.62, pan=0.0)                  # "It's not a video."
    add_stereo(sfx, synth_trailer_boom(dur=0.95, weight=0.60), s_at("reveal", 1.781), gain=0.68)   # "It's PowerPoint."
    add_stereo(sfx, sfx_dry_clap(tight=False, wide=1.05), s_at("reveal", 1.781), gain=0.90)        # studio clap on the big reveal!

    # 13. objects (37.851s, trans 462ms): selection box snap + Earth fill-color change + 2 chips pop
    add_stereo(sfx, sfx_crisp_snap(pitch=1.10), s_at("objects", 0.627), gain=0.90)                 # razor-sharp snap on selection box
    add_stereo(sfx, sfx_ui_click(1.16), s_at("objects", 0.627), gain=0.68, pan=0.0)                # selection handles snap
    add_stereo(sfx, sfx_shimmer_sweep(dur=0.30, f_start=580, f_end=1180, pan_start=-0.15, pan_end=0.15, gain=0.48), s_at("objects", 1.038), gain=1.0)  # fill color change
    add_stereo(sfx, sfx_pitched_pop(3, gain=0.74), s_at("objects", 1.154), gain=1.0, pan=-0.22)    # "shape" chip
    add_stereo(sfx, sfx_pitched_pop(5, gain=0.78), s_at("objects", 1.385), gain=1.0, pan=0.22)     # "motion path" chip

    # 14. real-chart -> real-diagram: 4 LOUD, razor-locked <BANG> stomp-chops on beats 88, 90, 92, 94 (zero clutter!)
    sfx += build_real_stomp_chops() * 1.12

    # 15. motion (45.738s, trans 462ms): silky morph whoosh + title pop + 5 frame-locked animation SFX!
    add_stereo(sfx, sfx_stereo_whoosh(dur=0.46, lo=280, hi=2900, pan_start=-0.35, pan_end=0.35, gain=0.40), s_at("motion", 0.04), gain=1.0)
    add_stereo(sfx, sfx_ui_click(1.06), s_at("motion", 0.64), gain=0.56, pan=0.0)                      # "Give ideas motion." pop (46.38s)
    add_stereo(sfx, sfx_spin_whir(dur=0.58), s_at("motion", 0.81), gain=0.74)                         # Track 1: spin (46.55s)
    add_stereo(sfx, sfx_wobble_tap(1.05), s_at("motion", 0.96), gain=0.76, pan=-0.20)                 # Track 2: teeter (46.70s)
    add_stereo(sfx, sfx_pitched_pop(5, gain=0.72), s_at("motion", 1.11), gain=1.0, pan=0.0)           # Track 3: pulse (46.85s)
    add_stereo(sfx, sfx_ui_click(1.18), s_at("motion", 1.26), gain=0.68, pan=0.22)                    # Track 4: color pulse (47.00s)
    add_stereo(sfx, sfx_shimmer_sweep(dur=0.80, f_start=520, f_end=1240, pan_start=0.38, pan_end=-0.28, gain=0.46), s_at("motion", 1.41), gain=1.0)  # Track 5: loop path (47.15s)

    # 16. data (48.477s, trans 692ms): 5 fast lines of `p-for` template code typed
    for dt in [0.923, 1.269, 1.615, 1.962, 2.423]:
        add_stereo(sfx, sfx_type_burst(dur=0.22, n_keys=4), s_at("data", dt), gain=0.78)

    # 17. data-gen (51.249s, trans 692ms): template expands into 3 region rows
    add_stereo(sfx, sfx_count_ticks(dur=0.66, count=6), s_at("data-gen", 0.02), gain=0.86)
    for i, dt in enumerate([0.22, 0.42, 0.62]):
        add_stereo(sfx, sfx_pitched_pop([1, 3, 5][i], gain=0.68), s_at("data-gen", dt), gain=1.0, pan=0.28)

    # 18. data-new (53.097s, trans 692ms): bars & numbers morph wider (`18->24`, `16->21`, `27->31`)
    add_stereo(sfx, sfx_shimmer_sweep(dur=0.55, f_start=460, f_end=1120, pan_start=-0.20, pan_end=0.38, gain=0.52), s_at("data-new", 0.06), gain=1.0)
    add_stereo(sfx, sfx_ui_click(1.18), s_at("data-new", 0.65), gain=0.78, pan=0.26)

    # 19. brand-a & brand-b (55.407s, 57.255s): slide restyles live to user brand
    add_stereo(sfx, sfx_card_deal(pitch=1.0), s_at("brand-a", 0.04), gain=0.68, pan=0.0)
    add_stereo(sfx, sfx_shimmer_sweep(dur=0.58, f_start=420, f_end=1040, pan_start=-0.42, pan_end=0.42, gain=0.48), s_at("brand-b", 0.04), gain=1.0)
    add_stereo(sfx, sfx_crisp_snap(pitch=1.06), s_at("brand-b", 0.62), gain=0.86)                  # crisp snap as brand theme locks in

    # 20. ai (59.565s, trans 692ms — quiet breakdown):
    # Restrained prompt typing + 4 soft pipeline ticks + 3 card deals + intimate snap on punchline
    add_stereo(sfx, sfx_type_burst(dur=0.58, n_keys=9, enter_key=True), s_at("ai", 0.923), gain=0.72)
    for dt, deg, p in zip([1.615, 1.731, 1.846, 1.962], [1, 3, 5, 8], [-0.36, -0.12, 0.12, 0.36]):
        add_stereo(sfx, sfx_pitched_pop(deg, gain=0.64), s_at("ai", dt), gain=1.0, pan=p)
    for dt, p in zip([2.192, 2.308, 2.423], [-0.32, 0.0, 0.32]):
        add_stereo(sfx, sfx_card_deal(pitch=1.12), s_at("ai", dt), gain=0.58, pan=p)              # 3 generated slide cards
    add_stereo(sfx, sfx_crisp_snap(pitch=0.98), s_at("ai", 2.654), gain=0.74)                      # intimate snap on AI punchline

    # 21. build-on (63.261s, trans 692ms): 5 lines of JS/component code + badge ticks
    for i, dt in enumerate([0.923, 1.269, 1.615, 1.962, 2.308]):
        add_stereo(sfx, sfx_type_burst(dur=0.22, n_keys=4), s_at("build-on", dt), gain=0.66)
        add_stereo(sfx, sfx_micro_tick(1.0 + 0.10 * (i % 3)), s_at("build-on", dt + 0.23), gain=0.52, pan=0.22)

    # 22. cli (66.957s, trans 692ms): 4 terminal commands typed (restrained so it sits inside the quiet EP groove)
    for dt in [0.99, 1.551, 2.112, 2.706]:
        add_stereo(sfx, sfx_type_burst(dur=0.36, n_keys=6, enter_key=True), s_at("cli", dt), gain=0.68)

    # 23. everywhere (70.620s, trans 692ms): 5 runtime pills pop in (C minor ascending)
    for dt, deg, p in zip([1.089, 1.188, 1.320, 1.419, 1.551], [1, 3, 5, 7, 8], [-0.40, -0.20, 0.0, 0.20, 0.40]):
        add_stereo(sfx, sfx_pitched_pop(deg, gain=0.88), s_at("everywhere", dt), gain=1.0, pan=p)

    # 24-25. beat-1 ("NATIVE Charts") through beat-9 ("Workflows"):
    # LOUD cinematic stomp-clap-rim hits layered OVER the full driving 130 BPM climax groove!
    add_stereo(sfx, synth_reverse_suck(dur=0.936, gain=0.36), s_at("beat-1", 0.0), gain=1.0)
    sfx += build_stomp_clap_montage() * 1.12

    # 26. beat-10 (79.860s): "Built in Rust." HUGE <BAAAANG> finale!
    add_stereo(sfx, sfx_stage_stomp(heavy=True), s_at("beat-10", 0.0), gain=1.08)
    add_stereo(sfx, sfx_stadium_clap(size=1.15, tight=False), s_at("beat-10", 0.0), gain=1.05)
    add_stereo(sfx, sfx_metal_latch(), s_at("beat-10", 0.0), gain=1.02, pan=0.0)

    # 27. meta (81.708s, trans 462ms): "ONE MORE THING" shimmer + warm reveal chime
    add_stereo(sfx, sfx_chime_cminor([(0.0, 87, 0.0)], dur=0.55), s_at("meta", 0.577), gain=0.56)
    add_stereo(sfx, sfx_chime_cminor([(0.0, 79, -0.20), (0.07, 84, 0.20)], dur=0.85), s_at("meta", 0.808), gain=0.72)

    # 28. verbs (85.404s, trans 692ms): Create. (snap) Compose. (snap) Compile. (clap)
    for idx, (dt, deg, p) in enumerate(zip([0.858, 1.188, 1.551], [1, 3, 5], [-0.28, 0.0, 0.28])):
        add_stereo(sfx, sfx_pitched_pop(deg, gain=0.90), s_at("verbs", dt), gain=1.0, pan=p)
        if idx < 2:
            add_stereo(sfx, sfx_crisp_snap(pitch=0.98 + 0.08 * idx), s_at("verbs", dt), gain=0.84)
        else:
            add_stereo(sfx, sfx_dry_clap(tight=True, wide=1.0), s_at("verbs", dt), gain=0.92)

    # 29. end (88.176s, trans 923ms): mark morphs into wordmark + 6 delicate cascading nav pill ticks
    add_stereo(sfx, sfx_stereo_whoosh(dur=0.60, lo=280, hi=2600, pan_start=0.35, pan_end=-0.35, gain=0.36), s_at("end", 0.06), gain=1.0)
    for i, dt in enumerate([1.962, 2.077, 2.192, 2.308, 2.423, 2.538]):
        add_stereo(sfx, sfx_micro_tick(0.95 + 0.08 * i), s_at("end", dt), gain=0.46, pan=-0.35 + 0.14 * i)

    # Tight, restrained room glue so transients stay crisp and clear
    sfx_wet = studio_reverb(sfx, rt60=0.48, wet=0.08)
    return sfx_wet


def compute_sfx_duck_curve(sfx: np.ndarray, depth_db: float = 3.2) -> np.ndarray:
    """Fast-attack, smooth-release gain envelope that subtly ducks the music bed under SFX."""
    mono_env = np.max(np.abs(sfx), axis=1)
    # Smooth envelope with ~8ms attack / ~75ms release via fast IIR/lowpass envelope follower
    env = butter_filter(mono_env, 18.0, btype="low", order=2)
    env = np.clip(env, 0.0, 1.0)
    # Map SFX energy cleanly into [0, 1] ducking factor (starts ducking above 0.025)
    norm = np.clip((env - 0.015) / 0.18, 0.0, 1.0)
    min_gain = 10.0 ** (-depth_db / 20.0)
    return 1.0 - (1.0 - min_gain) * norm


def run_ffmpeg(args: list[str]) -> subprocess.CompletedProcess[str]:
    proc = subprocess.run(["ffmpeg", "-hide_banner", "-y", *args], stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True)
    if proc.returncode != 0:
        sys.exit(f"ffmpeg failed:\n{proc.stderr.strip()}")
    return proc


def master_two_pass(src_wav: Path, dst_path: Path, pre_af: str, target_lufs: float = -15.5, target_tp: float = -1.5, codec_args: list[str] | None = None) -> None:
    """Apply gentle tonal polish + fixed linear gain to target LUFS + transparent limiter.

    Avoids single-pass loudnorm AGC pumping so quiet sections stay intimate and loud drops
    remain clean and punchy without ear fatigue.
    """
    ln_probe = f"{pre_af},loudnorm=I={target_lufs}:TP={target_tp}:LRA=11.0:print_format=json"
    proc = run_ffmpeg(["-i", str(src_wav), "-af", ln_probe, "-f", "null", "-"])
    match = re.search(r"\{[^{}]*\"input_i\"[^{}]*\}", proc.stderr, re.DOTALL)
    if not match:
        sys.exit(f"error: could not parse loudnorm stats for {src_wav}")
    stats = json.loads(match.group(0))
    input_i = float(stats["input_i"])
    gain_db = target_lufs - input_i
    limit_lin = 10.0 ** ((target_tp - 0.3) / 20.0)
    full_af = f"{pre_af},volume={gain_db:.2f}dB,alimiter=limit={limit_lin:.4f}:attack=2:release=55:level=false"
    out_args = codec_args or ["-c:a", "pcm_s16le"]
    run_ffmpeg(["-i", str(src_wav), "-af", full_af, "-ar", "48000", "-ac", "2", *out_args, str(dst_path)])
    print(f"  -> {dst_path.name}: input {input_i:.2f} LUFS, linear gain {gain_db:+.2f} dB -> target {target_lufs:.1f} LUFS")


def main() -> None:
    AUDIO_DIR.mkdir(parents=True, exist_ok=True)
    LOCAL_DIR.mkdir(parents=True, exist_ok=True)

    print("Synthesizing 130 BPM flagship score (v11, T0=0.482s, 95.0s)...")
    music_raw = build_music()

    print("Synthesizing animation-synced C-minor SFX across all 41 slides...")
    sfx_raw = build_sfx_layer()

    raw_music_wav = LOCAL_DIR / "_tmp_music_raw.wav"
    raw_full_wav = LOCAL_DIR / "_tmp_full_raw.wav"
    wavfile.write(raw_music_wav, SR, (np.clip(music_raw, -1.0, 1.0) * 32767.0).astype(np.int16))

    # Carve a subtle 2.5 kHz presence pocket in the music bed + apply momentary micro-ducking
    # so every UI click, typing burst, pop, whoosh, and chop cuts cleanly over the music!
    duck = compute_sfx_duck_curve(sfx_raw, depth_db=3.2)
    music_mid = butter_filter(music_raw, [1400.0, 4200.0], btype="band", order=2)
    music_for_sfx = (music_raw - music_mid * 0.16) * duck[:, None]

    full_mix = music_for_sfx + sfx_raw * 0.88
    full_peak = np.max(np.abs(full_mix)) + 1e-9
    if full_peak > 0.94:
        full_mix = full_mix / full_peak * 0.94
    wavfile.write(raw_full_wav, SR, (np.clip(full_mix, -1.0, 1.0) * 32767.0).astype(np.int16))

    # Smooth, studio-balanced mastering curve (no harsh mid/high EQ boosts, no AGC pumping!)
    master_pre_af = (
        "highpass=f=28,"
        "equalizer=f=65:t=q:w=1.1:g=0.5,"
        "equalizer=f=260:t=q:w=1.0:g=0.8,"
        "equalizer=f=2400:t=q:w=1.2:g=-0.6,"
        "equalizer=f=9500:t=q:w=0.9:g=1.0,"
        "acompressor=threshold=-16dB:ratio=1.8:attack=12:release=120:makeup=1.0"
    )

    music_mp3 = AUDIO_DIR / "soundtrack.mp3"
    full_wav = LOCAL_DIR / "soundtrack.wav"

    print(f"Mastering full soundtrack (music + SFX) for deck.pptx -> {music_mp3}...")
    master_two_pass(raw_full_wav, music_mp3, master_pre_af, target_lufs=-15.5, target_tp=-1.5, codec_args=["-b:a", "160k"])

    print(f"Mastering full film soundtrack (music + SFX) -> {full_wav}...")
    master_two_pass(raw_full_wav, full_wav, master_pre_af, target_lufs=-15.5, target_tp=-1.5, codec_args=["-c:a", "pcm_s16le"])

    raw_music_wav.unlink(missing_ok=True)
    raw_full_wav.unlink(missing_ok=True)
    print("Done!")


if __name__ == "__main__":
    main()
