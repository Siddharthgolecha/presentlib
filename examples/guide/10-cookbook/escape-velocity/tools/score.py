"""Write each act's track: the original score with the narration and the repeated effects mixed in.

  python tools/score.py               # writes audio/acts/<first-slide>.mp3, one per act (mono, 128 kbps)
  python tools/score.py --wav DIR     # also keep the 44.1 kHz WAVs in DIR (the track, and the music in stereo)
  python tools/score.py --only finale # re-render the named acts only (first slide names)

An act starts at the film's first slide and at every fade through black; each act's track is that
act's first slide's background audio and plays across its slides. PowerPoint's movie export fails
on a presentation with more than 100 sounds, so the 147 narration lines and the effects film.js
lists in MIXED_SFX are mixed in here, at the moments tools/timeline.py says their elements appear
and at the gain PowerPoint would have played them with. The other effects stay on their elements.

PowerPoint can't lower music under speech, so the music is written with the narration already
ducked out of it and fades out before PowerPoint cuts the track at the next black. Accents land
on the timeline (the title, liftoff, Webb's mirror, Perseverance's touchdown, the SLS launch),
where the music also eases up under the voice for a few seconds.

The music is synthesized here from oscillators and noise: pads, bells, plucks, a pulse and a sub,
with one four-note motif that starts as Sputnik's call (D A E F) and resolves at the end (D A E F#).
Needs numpy, scipy and ffmpeg (libmp3lame).
"""
from __future__ import annotations

import json
import subprocess
import sys
import tempfile
from pathlib import Path

import numpy as np
from scipy.io import wavfile
from scipy.ndimage import minimum_filter1d, uniform_filter1d
from scipy.signal import butter, fftconvolve, lfilter, resample_poly, sosfilt

sys.path.insert(0, str(Path(__file__).resolve().parent))
from narrate import ROOT, k_weight, loudness  # noqa: E402
import timeline  # noqa: E402

SR = 44100
OUT = ROOT / "audio" / "acts"
PPT_BED_GAIN_DB = -2.4    # PowerPoint plays background audio at 80% volume (measured)
PPT_SOUND_GAIN_DB = -6.0  # ...and animation sounds, the narration among them, at 50%
DUCK_DB = -9.0            # music under the narrator
DUCK_MERGE_S = 3.5        # gaps shorter than this stay ducked, so the bed doesn't pump
ACCENT_DB = -4.0          # ...except at an accent, where it swells to this for a few seconds
UNDER_VOICE_LU = 8.0      # wherever the narrator speaks, the music stays at least this far below
PEAK_CEILING = 10 ** (-6 / 20)  # the music alone, leaving room for the voice and effects on top
TRACK_CEILING = 10 ** (-1 / 20)  # the whole track
LEAD_MS = 13  # PowerPoint starts an MP3 track 13 ms late against its effect sounds (measured)
TAIL_FADE_S = 1.6
MP3_KBPS = 128
NOTE = {"C": 0, "C#": 1, "Db": 1, "D": 2, "D#": 3, "Eb": 3, "E": 4, "F": 5, "F#": 6, "Gb": 6,
        "G": 7, "G#": 8, "Ab": 8, "A": 9, "A#": 10, "Bb": 10, "B": 11}


def m(name: str) -> int:
    return 12 * (int(name[-1]) + 1) + NOTE[name[:-1]]


def hz(midi: float) -> float:
    return 440.0 * 2 ** ((midi - 69) / 12)


def chord(text: str) -> list[int]:
    return [m(x) for x in text.split()]


MOTIF = ["D5", "A5", "E6", "F6"]
MOTIF_HOME = ["D5", "A5", "E6", "F#6"]


# ---------------------------------------------------------------- voices
_TABLES: dict[tuple[int, float], np.ndarray] = {}


def table(harmonics: int, tilt: float) -> np.ndarray:
    key = (harmonics, tilt)
    if key not in _TABLES:
        x = np.arange(4096) / 4096
        k = np.arange(1, harmonics + 1)[:, None]
        tab = (np.sin(2 * np.pi * k * x) / k ** tilt).sum(0)
        _TABLES[key] = np.append(tab / np.abs(tab).max(), tab[0] / np.abs(tab).max())
    return _TABLES[key]


def osc(freq: float, n: int, harmonics: int = 12, tilt: float = 1.4, cents: float = 0.0,
        phase: float = 0.0, vib: tuple[float, float] = (0.0, 0.0)) -> np.ndarray:
    f = freq * 2 ** (cents / 1200)
    if vib[1]:
        f = f * 2 ** (vib[1] * np.sin(2 * np.pi * vib[0] * np.arange(n) / SR + phase * 6.28) / 1200)
        ph = (phase + np.cumsum(f) / SR) % 1.0
    else:
        ph = (phase + f * np.arange(n) / SR) % 1.0
    h = max(1, min(harmonics, int(SR / 2.2 / max(freq, 1))))
    return np.interp(ph * 4096, np.arange(4097), table(h, tilt))


def adsr(n: int, a: float, r: float, sustain_n: int | None = None) -> np.ndarray:
    e = np.ones(n)
    an, rn = max(1, int(a * SR)), max(1, int(r * SR))
    e[:an] = np.sin(np.linspace(0, np.pi / 2, an)) ** 2
    hold = n - rn if sustain_n is None else sustain_n
    hold = max(an, min(hold, n))
    tail = n - hold
    if tail > 0:
        e[hold:] = e[hold - 1] * np.cos(np.linspace(0, np.pi / 2, tail)) ** 2
    return e


def lowpass(y: np.ndarray, hz_: float, order: int = 2) -> np.ndarray:
    return sosfilt(butter(order, min(hz_, SR / 2 - 200), btype="low", fs=SR, output="sos"), y)


def highpass(y: np.ndarray, hz_: float, order: int = 2) -> np.ndarray:
    return sosfilt(butter(order, hz_, btype="high", fs=SR, output="sos"), y)


class Mix:
    def __init__(self, secs: float, seed: int):
        self.n = int(secs * SR)
        self.dry = np.zeros((2, self.n + SR * 8), dtype=np.float64)
        self.wet = np.zeros_like(self.dry)
        self.rng = np.random.default_rng(seed)

    def put(self, t: float, y: np.ndarray, pan: float = 0.0, gain: float = 1.0, send: float = 0.4) -> None:
        i = int(max(0.0, t) * SR)
        if i >= self.dry.shape[1]:
            return
        y = y[: self.dry.shape[1] - i] * gain
        if y.ndim == 1:
            left, right = np.cos((pan + 1) * np.pi / 4), np.sin((pan + 1) * np.pi / 4)
            y = np.vstack([y * left, y * right]) * np.sqrt(2)
        self.dry[:, i:i + y.shape[1]] += y * (1 - send * 0.5)
        self.wet[:, i:i + y.shape[1]] += y * send

    # -- instruments -------------------------------------------------------------------------
    def pad(self, t0: float, t1: float, notes: list[int], amp: float = 0.08, bright: float = 1800,
            attack: float = 2.5, release: float = 3.0, harmonics: int = 10, vib: float = 4.0, send: float = 0.5) -> None:
        n = int((t1 - t0 + release) * SR)
        if n <= 0:
            return
        for k, note in enumerate(notes):
            f = hz(note)
            ph = self.rng.random(3)
            left = osc(f, n, harmonics, 1.5, -7, ph[0], (0.21 + 0.03 * k, vib)) + osc(f, n, harmonics, 1.5, 2, ph[1])
            right = osc(f, n, harmonics, 1.5, 7, ph[2], (0.19 + 0.03 * k, vib)) + osc(f, n, harmonics, 1.5, -2, ph[1] + 0.3)
            e = adsr(n, attack, release, int((t1 - t0) * SR))
            y = np.vstack([lowpass(left, bright), lowpass(right, bright)]) * e * amp / np.sqrt(len(notes))
            self.put(t0, y, send=send)

    def strings(self, t0: float, t1: float, notes: list[int], amp: float = 0.06, attack: float = 3.5) -> None:
        self.pad(t0, t1, notes, amp, bright=3200, attack=attack, release=3.5, harmonics=18, vib=7.0, send=0.55)

    def drone(self, t0: float, t1: float, note: int, amp: float = 0.10) -> None:
        n = int((t1 - t0 + 3) * SR)
        tt = np.arange(n) / SR
        f = hz(note)
        y = np.sin(2 * np.pi * f * tt) + 0.35 * np.sin(2 * np.pi * 2 * f * tt + 0.7) + 0.12 * np.sin(2 * np.pi * 3 * f * tt)
        y *= (0.85 + 0.15 * np.sin(2 * np.pi * 0.07 * tt)) * adsr(n, 4.0, 3.0, int((t1 - t0) * SR))
        self.put(t0, np.tanh(y * 1.2) * amp, send=0.25)

    def bell(self, t: float, note: int, amp: float = 0.05, pan: float = 0.0, decay: float = 3.5, send: float = 0.6) -> None:
        n = int(decay * 1.6 * SR)
        tt = np.arange(n) / SR
        f = hz(note)
        y = np.zeros(n)
        for ratio, a in ((1, 1.0), (2.0, 0.35), (3.01, 0.12), (4.17, 0.08), (5.43, 0.04)):
            y += a * np.sin(2 * np.pi * f * ratio * tt) * np.exp(-tt * (1.4 + 1.1 * ratio) / decay * 2.2)
        y[: int(0.002 * SR)] *= np.linspace(0, 1, int(0.002 * SR))
        self.put(t, y * amp, pan=pan, send=send)

    def pluck(self, t: float, note: int, amp: float = 0.05, pan: float = 0.0, decay: float = 1.2, bright: float = 3500, send: float = 0.4) -> None:
        n = int(decay * 2.5 * SR)
        tt = np.arange(n) / SR
        f = hz(note)
        y = np.zeros(n)
        for k in range(1, 12):
            if f * k > SR / 2.2:
                break
            y += np.sin(2 * np.pi * f * k * tt) / k ** 1.2 * np.exp(-tt * (1 / decay) * (1 + 0.35 * k))
        y[: int(0.003 * SR)] *= np.linspace(0, 1, int(0.003 * SR))
        self.put(t, lowpass(y, bright) * amp, pan=pan, send=send)

    def pulse(self, t0: float, t1: float, notes: list[int], bpm: float, amp: float = 0.04, cutoff=(500, 1600),
              swell: tuple[float, float] = (1.0, 1.0)) -> None:
        """Eighth-note ostinato through a filter that opens across the span."""
        step = 60 / bpm / 2
        count = int((t1 - t0) / step)
        for k in range(count):
            u = k / max(1, count - 1)
            note = notes[k % len(notes)]
            n = int(0.28 * SR)
            tt = np.arange(n) / SR
            y = osc(hz(note), n, 14, 1.0) * np.exp(-tt * 11)
            y[: int(0.004 * SR)] *= np.linspace(0, 1, int(0.004 * SR))
            y = lowpass(y, cutoff[0] + (cutoff[1] - cutoff[0]) * u)
            self.put(t0 + k * step, y * amp * (swell[0] + (swell[1] - swell[0]) * u), pan=0.25 if k % 2 else -0.25, send=0.25)

    def sub(self, t: float, amp: float = 0.25, f0: float = 62, f1: float = 34, secs: float = 3.5) -> None:
        n = int(secs * SR)
        tt = np.arange(n) / SR
        f = f1 + (f0 - f1) * np.exp(-tt * 3)
        y = np.sin(2 * np.pi * np.cumsum(f) / SR) * np.exp(-tt * 1.3)
        y[: int(0.004 * SR)] *= np.linspace(0, 1, int(0.004 * SR))
        self.put(t, y * amp, send=0.15)

    def riser(self, t_end: float, secs: float, amp: float = 0.05) -> None:
        n = int(secs * SR)
        u = np.linspace(0, 1, n)
        y = self.rng.standard_normal(n)
        out = np.zeros(n)
        blocks = 24
        for b in range(blocks):
            a, z = b * n // blocks, (b + 1) * n // blocks
            seg = y[max(0, a - 2000):z]
            out[a:z] = lowpass(seg, 300 + 5000 * (b / blocks) ** 2)[-(z - a):]
        shape = u ** 2.5
        shape[-int(0.08 * SR):] *= np.linspace(1, 0, int(0.08 * SR))
        self.put(t_end - secs, np.vstack([out, np.roll(out, 900)]) * shape * amp, send=0.5)

    def motif(self, t: float, notes: list[str], gap: float = 0.55, amp: float = 0.05, octave: int = 0, voice: str = "bell") -> None:
        for k, name in enumerate(notes):
            fn = self.bell if voice == "bell" else self.pluck
            fn(t + k * gap, m(name) + 12 * octave, amp, pan=-0.3 + 0.2 * k)

    def progression(self, t0: float, t1: float, chords: list[str], seg: float, amp: float = 0.08,
                    bright: float = 1800, bass: bool = True, bass_amp: float = 0.042, voice: str = "pad") -> None:
        t, k = t0, 0
        while t < t1 - 1.0:
            end = min(t + seg, t1)
            notes = chord(chords[k % len(chords)])
            if voice == "strings":
                self.strings(t, end + 0.6, notes, amp)
            else:
                self.pad(t, end + 0.6, notes, amp, bright)
            if bass:
                self.drone(t, end + 0.4, notes[0] - 12, bass_amp)
            t, k = end, k + 1

    def arp(self, t0: float, t1: float, chords: list[str], seg: float, bpm: float, amp: float = 0.035,
            pattern=(0, 1, 2, 3, 2, 1), octave: int = 12, decay: float = 1.4) -> None:
        step = 60 / bpm / 2
        t, k = t0, 0
        while t < t1 - step:
            notes = chord(chords[int((t - t0) // seg) % len(chords)])
            idx = pattern[k % len(pattern)] % len(notes)
            self.pluck(t, notes[idx] + octave, amp, pan=np.sin(k * 0.9) * 0.5, decay=decay)
            t, k = t + step, k + 1

    # -- render ----------------------------------------------------------------------------
    def render(self, reverb_s: float = 3.6) -> np.ndarray:
        n = int(reverb_s * SR)
        tt = np.arange(n) / SR
        ir = []
        for c in range(2):
            noise = self.rng.standard_normal(n) * np.exp(-6.9 * tt / reverb_s)
            noise = lowpass(noise, 5500)
            noise[: int(0.018 * SR)] = 0
            ir.append(noise / np.sqrt(np.sum(noise ** 2)))
        wet = np.vstack([fftconvolve(self.wet[c], ir[c])[: self.dry.shape[1]] for c in range(2)])
        y = self.dry + wet * 0.9
        return highpass(y, 28)[:, : self.n]


# ---------------------------------------------------------------- the acts
class Act:
    def __init__(self, slides: list[dict], sounds: list[dict], quotes: dict):
        self.slides = slides
        self.t0 = slides[0]["content"]
        self.end = slides[-1]["end"]
        self.secs = (self.end - self.t0) / 1000
        self.names = [s["name"] for s in slides]
        self.sounds = [x for x in sounds if x["slide"] in self.names]
        self.quotes = quotes
        self.accents: list[tuple[float, float]] = []  # (time, hold): the duck eases to ACCENT_DB here

    def at(self, ms: float) -> float:
        return (ms - self.t0) / 1000

    def slide(self, name: str) -> tuple[float, float]:
        s = next(x for x in self.slides if x["name"] == name)
        return self.at(s["content"]), self.at(s["end"])

    def cue(self, file_part: str, slide: str | None = None, nth: int = 0) -> float:
        hits = [x for x in self.sounds if file_part in x["file"] and (slide is None or x["slide"] == slide)]
        return self.at(hits[nth]["at"])

    def voice(self, beat: str, i: int) -> float:
        return self.cue(f"audio/narration/{beat}-{i}.wav")

    def duck_regions(self) -> list[tuple[float, float]]:
        spans = sorted((self.at(x["at"]), self.at(x["at"] + x["ms"])) for x in self.sounds if x["kind"] == "voice")
        merged: list[list[float]] = []
        for a, b in spans:
            if merged and a - merged[-1][1] < DUCK_MERGE_S:
                merged[-1][1] = max(merged[-1][1], b)
            else:
                merged.append([a, b])
        return [(a, b) for a, b in merged]


def compose(name: str, act: Act, mx: Mix) -> float:
    """Write one act into mx; returns its bed loudness target in LUFS as PowerPoint plays it, before ducking."""
    T = act.secs
    if name == "cold-open":
        s1, _ = act.slide("sputnik")
        s2, _ = act.slide("cannon")
        mx.drone(0.0, T, m("D2"), 0.066)
        mx.progression(1.5, s1, ["D3 A3 E4", "Bb2 F3 D4", "G2 D3 A3 Bb3", "A2 E3 G3 D4"], 8.0, 0.06, 1200, bass=False)
        mx.motif(act.cue("beep-520") + 3.6, MOTIF, 0.6, 0.035)
        mx.progression(s1, s2, ["D3 A3 E4 F4", "Bb2 F3 D4 A4", "C3 G3 E4", "A2 E3 C#4 A4"], 7.5, 0.06, 1500, bass=False)
        mx.arp(s1 + 4, s2 - 1, ["D4 F4 A4 E5", "Bb3 D4 F4 A4", "C4 E4 G4 D5", "A3 C#4 E4 A4"], 7.5, 84, 0.022)
        mx.progression(s2, T, ["D3 A3 F4", "F3 C4 A4", "G3 D4 Bb4", "A3 E4 C#5"], 6.5, 0.065, 1700, bass=False)
        esc = act.cue("whoosh.wav", "cannon")
        mx.riser(esc + 0.6, 4.0, 0.035)
        mx.strings(esc + 0.6, T, chord("D3 A3 D4 F4 A4"), 0.06, 2.0)
        mx.motif(esc + 2.5, MOTIF, 0.5, 0.04)
        return -24.5
    if name == "title":
        hit = act.cue("title-hit")
        mx.sub(hit, 0.22)
        mx.progression(hit, T, ["D3 A3 D4 F4", "Bb2 F3 D4 F4", "F3 C4 F4 A4", "C3 G3 E4 G4"], max(3.5, (T - hit) / 4), 0.09, 2600, voice="strings")
        mx.drone(hit, T, m("D2"), 0.06)
        mx.motif(hit + 0.4, MOTIF, 0.42, 0.06)
        mx.motif(hit + 0.4, MOTIF, 0.42, 0.04, octave=-1, voice="pluck")
        act.accents = [(hit, 6.0)]
        return -21.5
    if name == "race":
        vo, _ = act.slide("vostok")
        sv, _ = act.slide("saturn-v")
        lo, _ = act.slide("liftoff")
        asc, _ = act.slide("ascent")
        count = act.voice("liftoff", 2)  # NASA's commentary starts the count at T-15 s
        lift = act.cue("launch-roar")
        bar = 60 / 100 * 8

        def grid(t: float) -> float:  # one beat grid across the three scenes
            return 0.5 + round((t - 0.5) / (bar / 16)) * (bar / 16)

        mx.pulse(0.5, grid(vo), chord("D3 D3 F3 D3 A3 D3 G3 D3"), 100, 0.03, (500, 1100), (0.7, 0.85))
        mx.progression(0.5, vo, ["D3 A3 F4", "C3 G3 E4", "Bb2 F3 D4", "A2 E3 C#4"], bar, 0.055, 1500)
        mx.motif(vo + 1.0, MOTIF, 0.48, 0.035)
        mx.pulse(grid(vo), grid(sv), chord("D3 F3 A3 F3 C4 A3 G3 F3"), 100, 0.03, (600, 1400), (0.8, 0.9))
        mx.progression(vo, sv, ["Bb2 F3 D4", "C3 G3 E4", "D3 A3 F4", "A2 E3 C#4"], bar, 0.055, 1700)
        mx.arp(vo + bar, sv - 1, ["Bb4 D5 F5", "C5 E5 G5", "D5 F5 A5", "C#5 E5 A5"], bar, 100, 0.016, octave=0)
        mx.pulse(grid(sv), grid(lo), chord("D2 D3 D2 D3 F2 F3 G2 G3"), 100, 0.034, (350, 1800), (0.8, 1.1))
        mx.progression(sv, lo, ["D3 A3 F4", "Bb2 F3 D4", "G2 D3 Bb3", "A2 E3 C#4 G4"], bar, 0.06, 1900)
        mx.progression(lo, count, ["D3 A3 F4", "Bb2 F3 D4"], 3.5, 0.05, 1200)  # held breath before the count
        mx.pulse(count - 1.0, lift, [m("D2"), m("D3")], 120, 0.03, (300, 2600), (0.5, 1.2))
        mx.riser(lift, 9.0, 0.06)
        mx.sub(lift, 0.30)
        mx.strings(lift, asc + 2, chord("D3 A3 D4 F#4 A4"), 0.09, 1.2)
        mx.drone(lift, asc + 2, m("D2"), 0.072)
        mx.motif(lift + 1.5, MOTIF_HOME, 0.55, 0.05)
        mx.progression(asc, T, ["D3 A3 F#4", "A2 E3 C#4", "B2 F#3 D4", "G2 D3 B3"], 7.0, 0.065, 2200, voice="strings")
        mx.arp(asc + 2, T - 2, ["D4 F#4 A4 D5", "C#4 E4 A4 C#5", "B3 D4 F#4 B4", "G3 B3 D4 G4"], 7.0, 96, 0.022)
        act.accents = [(lift, 6.0)]
        return -23.5
    if name == "apollo-profile":
        eg, _ = act.slide("eagle")
        mw, _ = act.slide("moonwalk")
        tw, _ = act.slide("twelve")
        contact = act.cue("contact-thud", "eagle")
        landed = act.voice("eagle", 4)
        quote = act.voice("moonwalk", 0) + act.quotes.get("moonwalk/0", 0) / 1000
        mx.progression(0.0, eg, ["D3 A3 F#4", "G2 D3 B3", "B2 F#3 D4", "A2 E3 C#4"], 8.0, 0.055, 1800)
        mx.arp(1.0, eg - 1, ["D4 F#4 A4 E5", "G3 B3 D4 A4", "B3 D4 F#4 C#5", "A3 C#4 E4 B4"], 8.0, 88, 0.022)
        mx.drone(eg, contact, m("D2"), 0.06)
        mx.pad(eg, contact - 0.3, chord("D3 A3 E4"), 0.05, 900, attack=3)
        mx.pulse(eg + 2, contact - 0.5, [m("D2"), m("A2")], 60, 0.025, (250, 600))
        mx.pad(contact - 0.6, landed + 0.8, chord("A4 D5 E5"), 0.022, 2600, attack=1.5, release=2.0)  # held breath
        mx.strings(landed - 0.2, mw + 1, chord("G2 D3 B3 D4 A4"), 0.06, 2.5)
        mx.progression(mw, tw, ["D3 A3 F#4 A4", "B2 F#3 D4 F#4", "G2 D3 B3 D4", "A2 E3 C#4 E4"], 8.5, 0.07, 2600, voice="strings")
        mx.motif(quote + 9.0, MOTIF_HOME, 0.7, 0.045)
        mx.progression(tw, T, ["B2 F#3 D4", "G2 D3 B3", "D3 A3 F#4", "A2 E3 C#4"], 7.0, 0.06, 1900)
        mx.arp(tw + 2, T - 2, ["B3 D4 F#4", "G3 B3 D4", "D4 F#4 A4", "A3 C#4 E4"], 7.0, 80, 0.018)
        return -24.5
    if name == "orb-scale":
        sh, _ = act.slide("orb-shuttle")
        boom = act.cue("sonic-boom")
        mx.progression(0.0, T, ["D3 A3 C#4 F#4", "G2 D3 B3 F#4", "E3 B3 D4 G4", "A2 E3 C#4 F#4"], 9.0, 0.06, 2200)
        mx.arp(1.0, T - 2, ["D4 F#4 A4 C#5", "G3 B3 D4 F#4", "E4 G4 B4 D5", "A3 C#4 E4 F#4"], 9.0, 72, 0.02, (0, 2, 1, 3, 2, 1, 3, 0))
        for k in range(int(T // 18)):
            mx.bell(6 + k * 18, m(["A5", "F#5", "E5", "C#6"][k % 4]), 0.025, pan=0.4 * ((-1) ** k))
        mx.pulse(sh + 2, boom - 0.5, [m("D3"), m("A3")], 92, 0.018, (500, 900))
        return -25.0
    if name == "fur-ladder":
        hub, _ = act.slide("fur-hubble")
        mx.progression(0.0, T, ["D3 A3 E4 G#4", "B2 F#3 C#4 A4", "G2 D3 A3 F#4", "D3 A3 E4 F#4"], 8.0, 0.055, 2400)
        for k in range(int(hub // 1.1)):
            mx.bell(1.0 + k * 1.1, m(["D5", "E5", "F#5", "G#5", "A5", "C#6", "E6"][k % 7]), 0.02, pan=-0.6 + 0.2 * (k % 7))
        mx.arp(hub + 1, T - 2, ["D4 E4 A4 G#4", "B3 C#4 F#4 A4", "G3 A3 D4 F#4", "D4 E4 F#4 A4"], 8.0, 80, 0.02)
        return -25.0
    if name == "fur-patch":
        deep, _ = act.slide("fur-deep")
        mx.drone(0.0, T, m("A1"), 0.054)
        mx.pad(0.0, deep + 2, chord("A3 E4 B4"), 0.045, 3600, attack=4, release=4)
        mx.pad(deep, T, chord("F3 C4 G4 A4"), 0.045, 3600, attack=4, release=4)
        for k in range(int(T // 7)):
            mx.bell(3 + k * 7, m(["E6", "B5", "A5", "G6"][k % 4]), 0.018, pan=0.7 * ((-1) ** k), decay=5)
        return -27.0
    if name == "fur-voyager":
        turn, _ = act.slide("fur-turn")
        dot, _ = act.slide("fur-dot")
        mx.progression(0.0, turn, ["D3 A3 F#4", "C3 G3 E4", "G2 D3 B3", "A2 E3 C#4"], 7.5, 0.055, 2000)
        mx.arp(0.5, turn - 1, ["D4 F#4 A4 D5", "C4 E4 G4 C5", "G3 B3 D4 G4", "A3 C#4 E4 A4"], 7.5, 104, 0.02, (0, 1, 2, 3, 1, 2))
        mx.pad(turn, dot + 1, chord("D3 A3 E4"), 0.045, 1500, attack=3, release=3)
        mx.pad(dot, T, chord("A4"), 0.03, 2500, attack=4, release=3)  # near-silence at the dot
        mx.drone(dot, T, m("D2"), 0.03)
        mx.motif(act.voice("fur-dot", 2) + 0.5, MOTIF_HOME, 0.9, 0.022)
        return -27.0
    if name == "fur-webb":
        reveal = act.cue("shimmer", "fur-webb")
        mx.progression(0.0, reveal, ["D3 A3 E4", "E3 B3 G4", "G2 D3 A3 F#4", "A2 E3 B3"], 6.0, 0.05, 1800)
        mx.arp(1.0, reveal, ["D4 E4 A4 D5", "E4 G4 B4 E5", "G3 A3 D4 F#4", "A3 B3 E4 A4"], 6.0, 96, 0.02, (0, 1, 2, 3, 2, 3, 1, 2))
        mx.riser(reveal, 4.0, 0.035)
        mx.strings(reveal, T, chord("D3 A3 D4 F#4 A4 E5"), 0.08, 1.5)
        mx.motif(reveal + 0.8, MOTIF_HOME, 0.5, 0.045)
        act.accents = [(reveal, 5.0)]
        return -24.0
    if name == "ret-rovers":
        tr, _ = act.slide("ret-transfer")
        terror = act.voice("ret-transfer", 2)
        touchdown = act.voice("ret-transfer", 5)
        mx.pulse(0.5, tr, [m("D3"), m("A3"), m("F#3"), m("A3")], 92, 0.022, (600, 1100))
        mx.progression(0.0, tr, ["D3 A3 F#4", "B2 F#3 D4", "G2 D3 B3", "A2 E3 C#4"], 60 / 92 * 8, 0.055, 2000)
        mx.progression(tr, terror, ["D3 A3 F#4", "G2 D3 B3"], 7.0, 0.05, 1600)
        mx.pulse(terror, touchdown - 0.4, [m("B2"), m("B2"), m("D3"), m("B2"), m("F#3"), m("B2"), m("E3"), m("B2")], 112, 0.03, (400, 2000), (0.7, 1.2))
        mx.pad(terror, touchdown - 0.3, chord("B2 F#3 D4"), 0.05, 1200)
        mx.sub(touchdown, 0.16, 50, 34, 2.5)
        mx.strings(touchdown, T, chord("D3 A3 D4 F#4 A4"), 0.07, 1.5)
        act.accents = [(touchdown, 4.0)]
        return -24.0
    if name == "ret-rockets":
        art, _ = act.slide("ret-artemis")
        nxt, _ = act.slide("ret-next")
        sls = act.cue("launch-roar", "ret-rockets")
        mx.progression(0.0, sls - 1, ["G2 D3 B3", "D3 A3 F#4", "E3 B3 G4", "A2 E3 C#4"], 7.0, 0.055, 1800)
        mx.riser(sls, 6.0, 0.05)
        mx.sub(sls, 0.24)
        mx.progression(art - 1.5, nxt, ["D3 A3 F#4 A4", "G2 D3 B3 D4", "B2 F#3 D4 F#4", "A2 E3 C#4 E4"], 7.0, 0.07, 2600, voice="strings")
        mx.arp(art, nxt - 1, ["D4 F#4 A4 D5", "G3 B3 D4 G4", "B3 D4 F#4 B4", "A3 C#4 E4 A4"], 7.0, 100, 0.02)
        mx.progression(nxt, T, ["G2 D3 B3 D4", "D3 A3 F#4", "E3 B3 G4", "A2 E3 C#4 A4"], 7.5, 0.065, 2400)
        act.accents = [(sls, 6.0)]
        return -23.5
    if name == "finale":
        cr, _ = act.slide("credits")
        mx.progression(0.0, cr, ["B2 F#3 D4", "G2 D3 B3", "D3 A3 F#4", "A2 E3 C#4"], 7.0, 0.07, 2400, voice="strings")
        mx.arp(1.0, cr - 1, ["B3 D4 F#4 B4", "G3 B3 D4 G4", "D4 F#4 A4 D5", "A3 C#4 E4 A4"], 7.0, 84, 0.022)
        mx.motif(act.voice("finale", 4) + 0.5, MOTIF_HOME, 0.6, 0.05)
        mx.progression(cr, T - 6, ["D3 A3 F#4 A4", "G2 D3 B3 D4", "B2 F#3 D4 F#4", "A2 E3 C#4 E4"], 8.0, 0.065, 2400, voice="strings")
        mx.strings(T - 9, T, chord("D3 A3 D4 F#4 A4 D5"), 0.08, 3.0)
        mx.drone(T - 9, T, m("D2"), 0.06)
        mx.motif(T - 7.5, MOTIF_HOME, 0.75, 0.05)
        return -23.0
    raise SystemExit(f"no music written for act {name}")


def through_black(slide: dict) -> bool:
    return slide.get("transitionKind") == "fade" and slide.get("transitionOption") == "through-black"


def acts(tl: dict) -> list[list[dict]]:
    out: list[list[dict]] = []
    for i, s in enumerate(tl["slides"]):
        if i == 0 or through_black(s):
            out.append([])
        out[-1].append(s)
    return out


def duck_env(act: Act, n: int) -> np.ndarray:
    """Unity gain, dipping DUCK_DB under each stretch of narration: down 350 ms early, back up over 1.2 s."""
    tt = np.arange(n) / SR
    g = 10 ** (DUCK_DB / 20)
    env = np.ones(n)
    for a, b in act.duck_regions():
        knots = [max(0.0, a - 0.35), max(0.0, a - 0.05) + 1e-6, b + 0.2 + 2e-6, b + 1.4 + 3e-6]
        env = np.minimum(env, np.interp(tt, knots, [1.0, g, g, 1.0], left=1.0, right=1.0))
    lift = 10 ** (ACCENT_DB / 20)
    for t, hold in act.accents:
        knots = [t - 2.5, t - 0.2, t + hold, t + hold + 2.5]
        env = np.maximum(env, np.interp(tt, knots, [g, lift, lift, g], left=0.0, right=0.0))
    return env


def low_shelf(y: np.ndarray, f0: float, gain_db: float) -> np.ndarray:
    """RBJ low shelf, so the drones don't swamp small speakers."""
    a_ = 10 ** (gain_db / 40)
    w = 2 * np.pi * f0 / SR
    alpha = np.sin(w) / 2 * np.sqrt(2)
    c, sq = np.cos(w), 2 * np.sqrt(a_) * alpha
    b = [a_ * ((a_ + 1) - (a_ - 1) * c + sq), 2 * a_ * ((a_ - 1) - (a_ + 1) * c), a_ * ((a_ + 1) - (a_ - 1) * c - sq)]
    a = [(a_ + 1) + (a_ - 1) * c + sq, -2 * ((a_ - 1) + (a_ + 1) * c), (a_ + 1) + (a_ - 1) * c - sq]
    return lfilter(np.array(b) / a[0], np.array(a) / a[0], y, axis=-1)


def limit(y: np.ndarray, ceiling: float) -> np.ndarray:
    """Look-ahead peak limiter: 10 ms window, so a peak is met by a smooth dip, not a clip."""
    need = np.minimum(1.0, ceiling / np.maximum(np.abs(y).max(0), 1e-9))
    w = int(0.010 * SR) | 1
    g = uniform_filter1d(minimum_filter1d(need, w), w)
    return y * np.minimum(g, need)


def clip(path: Path) -> np.ndarray:
    rate, y = wavfile.read(ROOT / path)
    y = y.astype(np.float64) / 32768
    return resample_poly(y, SR, rate) if rate != SR else y


def place(act: Act, n: int, keep) -> np.ndarray:
    """The act's sounds that `keep` selects, on the act's clock, at the level PowerPoint plays effects."""
    v = np.zeros(n)
    for x in act.sounds:
        i = int(act.at(x["at"]) * SR)
        if not keep(x) or i >= n:
            continue
        y = clip(x["file"])
        v[i:i + len(y)] += y[: n - i]
    return v * 10 ** (PPT_SOUND_GAIN_DB / 20)


def voice_track(act: Act, n: int) -> np.ndarray:
    """The act's narration on its own clock, at the level PowerPoint plays it."""
    return place(act, n, lambda x: x["kind"] == "voice")


def under_voice(y: np.ndarray, act: Act) -> np.ndarray:
    """Hold the music UNDER_VOICE_LU below the narrator (K-weighted power, 1.5 s voice window)."""
    n = y.shape[1]
    v = uniform_filter1d(k_weight(voice_track(act, n), SR) ** 2, int(1.5 * SR))
    m_ = uniform_filter1d(k_weight(y.mean(0) * 10 ** (PPT_BED_GAIN_DB / 20), SR) ** 2, int(0.4 * SR))
    speaking = v > 10 ** (-45 / 10)
    need = np.ones(n)
    need[speaking] = np.minimum(1.0, np.sqrt(v[speaking] / np.maximum(m_[speaking], 1e-12)) / 10 ** (UNDER_VOICE_LU / 20))
    w = int(1.0 * SR)
    g = uniform_filter1d(minimum_filter1d(need, w), w)
    return y * np.minimum(g, 1.0)


def master(y: np.ndarray, act: Act, target: float) -> np.ndarray:
    y = low_shelf(y, 110, -5.0)
    y = y * 10 ** ((target - PPT_BED_GAIN_DB - loudness(y.mean(0), SR)) / 20)
    y = under_voice(y * duck_env(act, y.shape[1]), act)
    n_fade = int(TAIL_FADE_S * SR)
    y[:, -n_fade:] *= np.cos(np.linspace(0, np.pi / 2, n_fade)) ** 2
    y[:, : int(0.05 * SR)] *= np.linspace(0, 1, int(0.05 * SR))
    return limit(y, PEAK_CEILING)


def decode(path: Path) -> np.ndarray:
    raw = subprocess.run(["ffmpeg", "-v", "error", "-i", str(path), "-f", "f32le", "-ac", "1", "-ar", str(SR), "-"],
                         check=True, capture_output=True).stdout
    return np.frombuffer(raw, dtype=np.float32).astype(np.float64)


def encode(track: np.ndarray, out: Path, name: str, keep_wav: Path | None) -> None:
    """MP3 at MP3_KBPS. LAME comes out about 0.45 dB quiet here, so the gain is checked by decoding
    the result and the input is rescaled once to match."""
    if keep_wav is not None:
        wavfile.write(keep_wav, SR, (np.clip(track, -1, 1) * 32767).round().astype(np.int16))
    gain = 1.0
    for _ in range(2):
        with tempfile.TemporaryDirectory() as tmp:
            wav = Path(tmp) / f"{name}.wav"
            wavfile.write(wav, SR, (np.clip(track * gain, -1, 1) * 32767).round().astype(np.int16))
            subprocess.run(["ffmpeg", "-v", "error", "-y", "-i", str(wav), "-codec:a", "libmp3lame", "-b:a", f"{MP3_KBPS}k",
                            "-id3v2_version", "3", "-metadata", "title=Escape Velocity: " + name, str(out)], check=True)
        got = decode(out)[: len(track)]
        ratio = float(np.dot(got, track[: len(got)]) / max(np.dot(track[: len(got)], track[: len(got)]), 1e-12))
        if abs(20 * np.log10(ratio)) < 0.05:
            return
        gain /= ratio


def write_act_track(act: Act, name: str, index: int, out: Path, *,
                    keep: Path | None = None, narration: bool = True) -> None:
    """Render an act on the original timing and ducking, optionally omitting the narration stem."""
    mx = Mix(act.secs, seed=100 + index)
    target = compose(name, act, mx)
    y = master(mx.render(), act, target)
    if keep is not None:
        wavfile.write(keep / f"{name}-music-stereo.wav", SR, (np.clip(y, -1, 1).T * 32767).round().astype(np.int16))
    # Match PowerPoint's effect gain relative to its background gain.
    mixed = place(act, y.shape[1], lambda x: x["where"] == "track" and (narration or x["kind"] != "voice"))
    mixed *= 10 ** (-PPT_BED_GAIN_DB / 20)
    track = limit((y.mean(0) + mixed)[None, :], TRACK_CEILING)[0][int(LEAD_MS / 1000 * SR):]
    encode(track, out, name, None if keep is None else keep / f"{name}.wav")


def main() -> int:
    keep = None
    if "--wav" in sys.argv:
        keep = Path(sys.argv[sys.argv.index("--wav") + 1])
        keep.mkdir(parents=True, exist_ok=True)
    only = set()
    if "--only" in sys.argv:
        only = {a for a in sys.argv[sys.argv.index("--only") + 1:] if not a.startswith("--")}
    tl = timeline.build()
    quotes = json.loads((ROOT / "audio" / "narration.json").read_text()).get("quotes", {})
    OUT.mkdir(parents=True, exist_ok=True)
    wrong = [f"{s[0]['name']}: has {s[0]['music']!r} x {s[0]['musicSlides']}, wants audio/acts/{s[0]['name']}.mp3 x {len(s)}"
             for s in acts(tl) if s[0]["music"] != f"audio/acts/{s[0]['name']}.mp3" or s[0]["musicSlides"] != str(len(s))]
    if wrong:
        print("the chapters don't attach the act tracks where the acts begin:\n  " + "\n  ".join(wrong))
    for k, slides in enumerate(acts(tl)):
        act = Act(slides, tl["sounds"], quotes)
        name = slides[0]["name"]
        if only and name not in only:
            continue
        write_act_track(act, name, k, OUT / f"{name}.mp3", keep=keep)
        print(f"{name}: {act.secs:6.1f} s, {len(slides)} slides -> audio/acts/{name}.mp3")
    return 1 if wrong else 0


if __name__ == "__main__":
    sys.exit(main())
