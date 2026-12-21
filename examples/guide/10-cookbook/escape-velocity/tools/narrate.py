"""Narrate every caption of Escape Velocity with Chatterbox (Resemble AI), in its built-in voice.

Each caption in data/*.json becomes audio/narration/<beat>-<i>.wav (22.05 kHz mono PCM16),
and audio/narration.json records how long each clip runs so film.js can hold the caption
until the voice has finished. The caption text stays as written on screen; this script
turns it into words a voice can read (times, dates, units, designations, acronyms), and
data/spoken.json overrides the few lines the rules can't phrase well. Two captions quote
Apollo 11 air-to-ground audio: their clips use NASA's recordings from audio/archival/.

  python tools/narrate.py                              # synthesize what changed
  python tools/narrate.py --model-dir <checkpoint>     # use a local copy of ResembleAI/chatterbox
  python tools/narrate.py --dry-run                    # print the spoken text only

Needs: pip install chatterbox-tts "setuptools<81" numpy scipy (its Perth watermarker still
imports pkg_resources). Without --model-dir the weights, about 3 GB, download from Hugging Face.
Clips whose spoken text and settings haven't changed are kept, so re-runs only synthesize
the lines you edited. Chatterbox samples its speech: each line's seed comes from its recipe, but
a different device can still give a different take, so the committed WAVs are the reference. A
take that comes out wrong is re-rolled by bumping its number under "takes" in data/spoken.json.
Chatterbox marks everything it makes with Resemble's inaudible Perth watermark.
"""
from __future__ import annotations

import argparse
import gc
import hashlib
import json
import re
import sys
from pathlib import Path

import numpy as np
from scipy.io import wavfile
from scipy.ndimage import minimum_filter1d, uniform_filter1d
from scipy.signal import resample_poly

ROOT = Path(__file__).resolve().parent.parent
CHAPTERS = ["00-prologue", "01-race", "02-orbit", "03-further", "04-return", "05-finale"]
ENGINE = "Chatterbox (Resemble AI), built-in voice"
EXAGGERATION, CFG_WEIGHT, TEMPERATURE = 0.5, 0.2, 0.8  # drama, pacing guidance (lower = slower), sampling
PACE_WPM = (110, 260)  # a take outside this, or pausing longer than MAX_PAUSE_S, is reported for a re-roll
MAX_PAUSE_S = 1.0
# Each sentence is synthesized on its own and the sentences are joined with this much silence
# (plus the LEAD_S and TAIL_S each keeps), because in one pass Chatterbox can run them together.
SENTENCE_GAP_S = 0.30
OUT_RATE = 22050
TARGET_LUFS = -15.0
PEAK_CEILING = 10 ** (-1.0 / 20)
LEAD_S, TAIL_S = 0.04, 0.12
GAP_S = 0.35  # between the narrator's words and an archival clip

# ---------------------------------------------------------------- numbers as words (British)
ONES = ("zero one two three four five six seven eight nine ten eleven twelve thirteen fourteen "
        "fifteen sixteen seventeen eighteen nineteen").split()
TENS = "_ _ twenty thirty forty fifty sixty seventy eighty ninety".split()
ORD = {"one": "first", "two": "second", "three": "third", "five": "fifth", "eight": "eighth",
       "nine": "ninth", "twelve": "twelfth"}
MONTHS = ("January February March April May June July August September October November "
          "December").split()


def under100(n: int) -> str:
    if n < 20:
        return ONES[n]
    t, o = divmod(n, 10)
    return TENS[t] + ("-" + ONES[o] if o else "")


def under1000(n: int) -> str:
    h, r = divmod(n, 100)
    if not h:
        return under100(r)
    return ONES[h] + " hundred" + (" and " + under100(r) if r else "")


def cardinal(n: int) -> str:
    if n == 0:
        return "zero"
    parts, scales = [], [(10**9, "billion"), (10**6, "million"), (1000, "thousand")]
    for size, name in scales:
        if n >= size:
            parts.append(under1000(n // size) + " " + name)
            n %= size
    if n:
        parts.append(("and " if parts and n < 100 else "") + under1000(n))
    return " ".join(parts)


def ordinal(n: int) -> str:
    words = cardinal(n)
    head, _, last = words.rpartition("-") if "-" in words else ("", "", words)
    if last in ORD:
        last = ORD[last]
    elif last.endswith("y"):
        last = last[:-1] + "ieth"
    else:
        last += "th"
    return (head + "-" if head else "") + last


def year(n: int) -> str:
    if n == 2000:
        return "two thousand"
    if 2001 <= n <= 2009:
        return "two thousand and " + ONES[n - 2000]
    hi, lo = divmod(n, 100)
    if lo == 0:
        return under100(hi) + " hundred"
    return under100(hi) + " " + ("oh " + ONES[lo] if lo < 10 else under100(lo))


def number(text: str) -> str:
    """'1,440' -> words, '83.6' -> 'eighty-three point six'."""
    whole, _, frac = text.replace(",", "").partition(".")
    words = cardinal(int(whole))
    if frac:
        words += " point " + " ".join(ONES[int(d)] for d in frac)
    return words


def clock(hh: str, mm: str, ss: str | None) -> str:
    hour = ("oh " + ONES[int(hh)]) if hh.startswith("0") else cardinal(int(hh))
    if mm == "00" and not ss:
        minute = "hundred"
    elif mm.startswith("0"):
        minute = "oh " + ONES[int(mm)]
    else:
        minute = cardinal(int(mm))
    words = hour + " " + minute
    if ss:
        words += " and " + cardinal(int(ss)) + " seconds"
    return words


# ---------------------------------------------------------------- caption -> spoken text
UNITS = {  # unit: (singular, plural)
    # US spellings on purpose: the voice reads "metre" oddly, and nobody sees this text.
    "km/s": ("kilometer a second", "kilometers a second"),
    "km/h": ("kilometer an hour", "kilometers an hour"),
    "km": ("kilometer", "kilometers"), "kg": ("kilogram", "kilograms"),
    "cm": ("centimeter", "centimeters"), "mm": ("millimeter", "millimeters"),
    "m³": ("cubic meter", "cubic meters"), "m": ("meter", "meters"),
    "MHz": ("megahertz", "megahertz"), "°C": ("degree Celsius", "degrees Celsius"),
    "°": ("degree", "degrees"), "%": ("percent", "percent"),
}
UNIT_RE = "|".join(re.escape(u) for u in sorted(UNITS, key=len, reverse=True))
NUM = r"(?:\d{1,3}(?:,\d{3})+|\d+)(?:\.\d+)?"
ROMAN = {"I": "one", "II": "two", "III": "three", "IV": "four", "V": "five"}
# Acronyms stay as written: Chatterbox reads ISS, UTC, SLS and US letter by letter.


def spoken(text: str) -> str:
    s = text.replace("−", "minus ").replace("“", '"').replace("”", '"')
    # durations written as clocks: "2 h 32 min", "11 min 49 s"
    s = re.sub(r"\b(\d+) h (\d+) min\b", lambda m: f"{cardinal(int(m[1]))} hours {cardinal(int(m[2]))} minutes", s)
    s = re.sub(r"\b(\d+) min (\d+) s\b", lambda m: f"{cardinal(int(m[1]))} minutes {cardinal(int(m[2]))} seconds", s)
    s = re.sub(r"\b(\d{2}):(\d{2})(?::(\d{2}))?\b", lambda m: clock(m[1], m[2], m[3]), s)
    # dates: "12 April 1961" -> "the twelfth of April nineteen sixty-one"
    s = re.sub(r"\b(\d{1,2}) (" + "|".join(MONTHS) + r")\b", lambda m: f"the {ordinal(int(m[1]))} of {m[2]}", s)
    s = re.sub(r"\b(19[0-9]{2}|20[0-9]{2})\b(?![,.]\d)", lambda m: year(int(m[1])), s)
    # designations: R-7, F-1, J-2, T-8.9, 39A, L2, Saturn V, Artemis II
    s = re.sub(r"\bT-(" + NUM + r")", lambda m: "T minus " + number(m[1]), s)
    s = re.sub(r"\b([A-Z])-(\d+)\b", lambda m: f"{m[1]} {number(m[2])}", s)
    s = re.sub(r"\b(\d+)([AB])\b", lambda m: f"{number(m[1])} {m[2]}", s)
    s = re.sub(r"\bL(\d)\b", lambda m: "L " + number(m[1]), s)
    s = re.sub(r"\b(Saturn|Artemis) (IV|V|I{1,3})\b", lambda m: f"{m[1]} {ROMAN[m[2]]}", s)
    s = re.sub(r"\$(" + NUM + ")", lambda m: number(m[1]) + " dollars", s)

    def unit(m: re.Match) -> str:
        article, value, scale, sym = m[1] or "", m[2], m[3] or "", m[4]
        single, plural = UNITS[sym]
        one = value == "1" and not scale
        name = single if (article or one) else plural  # "a 2.4 m mirror" reads "metre"
        return f"{article}{number(value)}{scale} {name}"

    s = re.sub(r"\b((?:a|an) )?(" + NUM + r")((?: million| billion)?) ?(" + UNIT_RE + r")(?=[\s,.;:!?)]|$)", unit, s)
    s = re.sub(r"\b(\d+)-(?=[a-z])", lambda m: number(m[1]) + "-", s)  # 267-tonne, 24-millionth
    s = re.sub(NUM, lambda m: number(m[0]), s)
    s = s.replace("John P. Murtha", "John P Murtha")  # an initial's full stop would end the sentence
    # Chatterbox turns ":" and ";" into commas and "—" into a hyphen, which runs clauses together.
    # A colon or semicolon becomes a full stop, so the voice takes a real breath there.
    s = re.sub(r"\s*[;:]\s+", ". ", s)
    s = re.sub(r"\s*—\s*", ", ", s)
    s = re.sub(r"\b(kilo|centi|milli|micro)?metre(s?)\b", lambda m: (m[1] or "") + "meter" + m[2], s)
    s = re.sub(r"\s+", " ", s).strip()
    return re.sub(r"(^|[.!?] )([a-z])", lambda m: m[1] + m[2].upper(), s)


# ---------------------------------------------------------------- loudness (ITU-R BS.1770)
def k_weight(y: np.ndarray, rate: int) -> np.ndarray:
    """BS.1770 K-weighting: a +4 dB high shelf at 1.5 kHz, then a 38 Hz high-pass."""
    from scipy.signal import lfilter
    big_a, w0 = 10 ** (4.0 / 40), 2 * np.pi * 1500 / rate
    alpha, c, r = np.sin(w0) / (2 / np.sqrt(2)), np.cos(w0), np.sqrt(10 ** (4.0 / 40))
    b = [big_a * ((big_a + 1) + (big_a - 1) * c + 2 * r * alpha),
         -2 * big_a * ((big_a - 1) + (big_a + 1) * c),
         big_a * ((big_a + 1) + (big_a - 1) * c - 2 * r * alpha)]
    a = [(big_a + 1) - (big_a - 1) * c + 2 * r * alpha,
         2 * ((big_a - 1) - (big_a + 1) * c),
         (big_a + 1) - (big_a - 1) * c - 2 * r * alpha]
    y = lfilter(b, a, y)
    w0 = 2 * np.pi * 38 / rate
    alpha, c = np.sin(w0) / (2 * 0.5), np.cos(w0)
    return lfilter([(1 + c) / 2, -(1 + c), (1 + c) / 2], [1 + alpha, -2 * c, 1 - alpha], y)


def loudness(y: np.ndarray, rate: int) -> float:
    z = k_weight(y, rate)
    block, hop = int(0.4 * rate), int(0.1 * rate)
    if len(z) < block:
        z = np.pad(z, (0, block - len(z)))
    power = np.array([np.mean(z[i:i + block] ** 2) for i in range(0, len(z) - block + 1, hop)])
    lufs = -0.691 + 10 * np.log10(power + 1e-12)
    gated = power[lufs > -70]
    rel = -0.691 + 10 * np.log10(gated.mean() + 1e-12) - 10
    gated = power[lufs > max(-70, rel)]
    return float(-0.691 + 10 * np.log10(gated.mean() + 1e-12))


# ---------------------------------------------------------------- clip shaping
def trim(y: np.ndarray, rate: int) -> np.ndarray:
    win = int(0.01 * rate)
    n = len(y) // win
    db = 20 * np.log10(np.sqrt((y[:n * win].reshape(n, win) ** 2).mean(1)) + 1e-9)
    on = np.flatnonzero(db > db.max() - 45)
    a = max(0, on[0] * win - int(LEAD_S * rate))
    b = min(len(y), (on[-1] + 1) * win + int(TAIL_S * rate))
    y = y[a:b].copy()
    f = int(0.01 * rate)
    y[:f] *= np.linspace(0, 1, f)
    y[-f:] *= np.linspace(1, 0, f)
    return y


def limit(y: np.ndarray, rate: int) -> np.ndarray:
    """Look-ahead peak limiter at PEAK_CEILING: the gain dips over 3 ms before a peak and recovers
    over 80 ms, so loud vowels keep their shape instead of being clipped."""
    need = np.minimum(1.0, PEAK_CEILING / np.maximum(np.abs(y), 1e-9))
    look = int(0.003 * rate) | 1
    attack = uniform_filter1d(minimum_filter1d(need, 2 * look + 1), look)  # never above need
    log_k = -1 / (0.08 * rate)
    n = np.arange(len(y), dtype=np.float64)
    # release: the deepest recent reduction, decaying by log_k per sample
    held = np.exp(np.maximum.accumulate(np.log(1.0 - attack + 1e-12) - n * log_k) + n * log_k)
    return y * np.minimum(1.0 - held, attack)


def level(y: np.ndarray, rate: int) -> np.ndarray:
    """Bring the line to TARGET_LUFS with its peaks under PEAK_CEILING."""
    for _ in range(3):  # limiting takes a little loudness off; put it back and limit again
        y = limit(y * 10 ** ((TARGET_LUFS - loudness(y, rate)) / 20), rate)
    return y


def sentences(text: str) -> list[str]:
    """Split spoken text at full stops, question marks and exclamation marks."""
    return [s for s in re.split(r"(?<=[.!?])\s+(?=[A-Z\"'])", text.strip()) if s]


def pace_check(y: np.ndarray, rate: int, words: int) -> list[str]:
    """Signs of a bad take: an odd speaking rate (dropped or repeated words) or a long pause."""
    win = int(0.02 * rate)
    db = 20 * np.log10(np.sqrt((y[: len(y) // win * win].reshape(-1, win) ** 2).mean(1)) + 1e-9)
    quiet = db < db.max() - 40
    longest = run = 0
    for q in quiet:
        run = run + 1 if q else 0
        longest = max(longest, run)
    wpm = words / (len(y) / rate) * 60
    notes = []
    if not PACE_WPM[0] <= wpm <= PACE_WPM[1]:
        notes.append(f"{wpm:.0f} words a minute")
    if longest * 0.02 > MAX_PAUSE_S:
        notes.append(f"a {longest * 0.02:.1f} s pause")
    return notes


def to_out(y: np.ndarray, rate: int) -> np.ndarray:
    if rate != OUT_RATE:
        from math import gcd
        g = gcd(rate, OUT_RATE)
        y = resample_poly(y, OUT_RATE // g, rate // g)
    return y


def write_wav(path: Path, y: np.ndarray) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    wavfile.write(path, OUT_RATE, (np.clip(y, -1, 1) * 32767).round().astype(np.int16))


def read_wav(path: Path) -> np.ndarray:
    rate, y = wavfile.read(path)
    y = y.astype(np.float64) / 32768 if y.dtype == np.int16 else y.astype(np.float64)
    if y.ndim > 1:
        y = y.mean(1)
    return to_out(y, rate)


# ---------------------------------------------------------------- main
def captions() -> list[tuple[str, int, str]]:
    out = []
    for name in CHAPTERS:
        for beat in json.loads((ROOT / "data" / f"{name}.json").read_text())["beats"]:
            out += [(beat["id"], i, c) for i, c in enumerate(beat["captions"])]
    return out


def recipe_digest(say: str, arch: dict | None, clip_sha: str | None, take: int) -> str:
    """What a clip is made from. A clip whose recipe hasn't changed is kept; the digest also seeds it."""
    recipe = json.dumps([say, arch, clip_sha, ENGINE, EXAGGERATION, CFG_WEIGHT, TEMPERATURE, take, SENTENCE_GAP_S,
                         OUT_RATE, TARGET_LUFS], sort_keys=True)
    return hashlib.sha256(recipe.encode()).hexdigest()[:16]


def load_model(model_dir: Path | None):
    import os
    os.environ.setdefault("HF_HUB_OFFLINE", "1" if model_dir else "0")
    # On Apple GPUs every generated token leaves a slightly larger attention-cache buffer
    # behind, and PyTorch's MPS allocator keeps them until it nears 1.4x the GPU's working
    # set (about 30 GB on a 32 GB Mac), which swaps the machine to a crawl. Reclaim early.
    os.environ.setdefault("PYTORCH_MPS_LOW_WATERMARK_RATIO", "0.3")
    import torch
    from chatterbox.tts import ChatterboxTTS
    device = "cuda" if torch.cuda.is_available() else "mps" if torch.backends.mps.is_available() else "cpu"
    model = ChatterboxTTS.from_local(model_dir, device) if model_dir else ChatterboxTTS.from_pretrained(device=device)
    return model, device


def voice_line(model, device: str, say: str, digest: str) -> tuple[np.ndarray, list[str]]:
    """One caption's narration: each sentence synthesized on its own, seeded from the recipe,
    loudness-matched and joined with SENTENCE_GAP_S of silence. Returns the clip and pace notes."""
    import torch
    voiced, notes = [], []
    for j, sentence in enumerate(sentences(say)):
        torch.manual_seed(int(digest[:8], 16) + j)
        wav = model.generate(sentence, exaggeration=EXAGGERATION, cfg_weight=CFG_WEIGHT, temperature=TEMPERATURE)
        rate = int(model.sr)
        y = trim(wav.squeeze(0).cpu().numpy().astype(np.float64), rate)
        del wav
        if device == "mps":  # PyTorch's MPS allocator otherwise keeps every buffer: tens of GB over the film
            gc.collect()
            torch.mps.empty_cache()
        words = len(sentence.split())
        found = pace_check(y, rate, words) if words >= 4 else []
        if found:
            notes.append(f"sentence {j + 1} ({', '.join(found)})")
        y = to_out(y, rate)
        if voiced:
            voiced.append(np.zeros(int(SENTENCE_GAP_S * OUT_RATE)))
        voiced.append(y * 10 ** ((TARGET_LUFS - loudness(y, OUT_RATE)) / 20))
    return level(np.concatenate(voiced), OUT_RATE), notes


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    ap.add_argument("--model-dir", type=Path, help="local ResembleAI/chatterbox checkpoint folder (otherwise downloaded)")
    ap.add_argument("--dry-run", action="store_true", help="print spoken text, synthesize nothing")
    ap.add_argument("--only", nargs="*", default=[], help="beat/i keys to re-synthesize")
    ap.add_argument("--force", action="store_true", help="re-synthesize every clip")
    args = ap.parse_args()

    plan = json.loads((ROOT / "data" / "spoken.json").read_text())
    overrides, archival, takes = plan.get("overrides", {}), plan.get("archival", {}), plan.get("takes", {})
    lines = []
    for beat, i, text in captions():
        key = f"{beat}/{i}"
        arch = archival.get(key)
        say = arch.get("before", "") if arch else overrides.get(key, spoken(text))
        lines.append((key, beat, i, text, say, arch))
    if args.dry_run:
        for key, _, _, text, say, arch in lines:
            tag = f"  + {arch['clip']}" if arch else ""
            print(f"{key}\n  {text}\n  > {say}{tag}")
        return 0

    manifest_path = ROOT / "audio" / "narration.json"
    old = json.loads(manifest_path.read_text()).get("clips", {}) if manifest_path.exists() else {}
    model = None
    clips, missing, retake = {}, [], []
    for key, beat, i, text, say, arch in lines:
        wav_path = ROOT / "audio" / "narration" / f"{beat}-{i}.wav"
        clip_sha = None
        if arch:
            clip = ROOT / arch["clip"]
            if not clip.exists():
                missing.append(arch["clip"])
                continue
            clip_sha = hashlib.sha256(clip.read_bytes()).hexdigest()[:16]
        take = int(takes.get(key, 0))
        digest = recipe_digest(say, arch, clip_sha, take)
        prev = old.get(key)
        fresh = args.force or key in args.only or not wav_path.exists() or not prev or prev.get("recipe") != digest
        if fresh:
            parts = []
            if say:
                if model is None:
                    model, device = load_model(args.model_dir)
                y, notes = voice_line(model, device, say, digest)
                retake += [f"{key}, {n}" for n in notes]
                parts.append(y)
            if arch:
                if parts:
                    parts.append(np.zeros(int(GAP_S * OUT_RATE)))
                parts.append(read_wav(ROOT / arch["clip"]))
            y = np.concatenate(parts)
            write_wav(wav_path, y)
            print(f"{key}: {len(y) / OUT_RATE:.2f} s")
        rate, y = wavfile.read(wav_path)
        clips[key] = {"ms": round(len(y) * 1000 / rate), "recipe": digest, "spoken": say}
        if take:
            clips[key]["take"] = take
        if arch:  # the NASA recording is the end of the clip; note where its words begin
            clip_rate, clip = wavfile.read(ROOT / arch["clip"])
            clips[key]["archival"] = arch["clip"]
            clips[key]["quoteAt"] = clips[key]["ms"] - round(len(clip) * 1000 / clip_rate)
        if fresh:  # save progress, so an interrupted run resumes where it stopped
            manifest_path.write_text(json.dumps({"incomplete": True, "clips": {**old, **clips}}, indent=1,
                                                ensure_ascii=False) + "\n")

    if missing:  # keep what was made so the next run only synthesizes the rest
        manifest_path.write_text(json.dumps({"incomplete": True, "clips": clips}, indent=1) + "\n")
        print("missing archival clips (run tools/archival.py first): " + ", ".join(missing), file=sys.stderr)
        return 2
    beats: dict[str, list[int]] = {}
    for key, beat, i, *_ in lines:
        beats.setdefault(beat, []).append(clips[key]["ms"])
    quotes = {k: c["quoteAt"] for k, c in clips.items() if "quoteAt" in c}
    manifest = {"voice": ENGINE, "exaggeration": EXAGGERATION, "cfgWeight": CFG_WEIGHT, "temperature": TEMPERATURE,
                "rate": OUT_RATE, "beats": beats, "quotes": quotes, "clips": clips}
    manifest_path.write_text(json.dumps(manifest, indent=1, ensure_ascii=False) + "\n")
    total = sum(c["ms"] for c in clips.values()) / 1000
    print(f"{len(clips)} clips, {total:.1f} s of narration -> {manifest_path.relative_to(ROOT)}")
    if retake:
        print("listen to these takes; re-roll any that are wrong with \"takes\" in data/spoken.json:\n  "
              + "\n  ".join(retake))
    return 0


if __name__ == "__main__":
    sys.exit(main())
