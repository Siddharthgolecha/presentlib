#!/usr/bin/env python3
"""Score the published MP4 of the presentlib launch film with music and effects that stay out of git.

deck.html and deck.pptx carry only six understated original cues (tools/native_cues.py). The film
published as an MP4 gets a real music track and up to six effects instead. Put them in
local-export/, which git ignores, so licensed audio is never committed:

    local-export/silent.mp4      the film, exported from deck.pptx (any audio in it is dropped)
    local-export/music.*         one music track (any format ffmpeg reads)
    local-export/sfx/<name>.*    key-tap, ui-click, air-whoosh, sub-thump, compile-confirm,
                                 logo-resolve. A missing effect falls back to the cue in audio/.

Then, from examples/transitions/presentlib-trailer/:

    ./tools/master_audio.py mux-mp4 --video local-export/silent.mp4 --music local-export/music \
        --cues tools/mp4-cues.json -o local-export/presentlib-trailer.mp4

tools/mp4-cues.json places each effect and the music's entry by slide name and seconds from that
slide's cut, so cues follow the deck when its timing changes. PowerPoint's movie export runs each
slide slightly longer than its timer; --timing powerpoint (the sheet's default) uses offsets
measured from PowerPoint for Mac, and --timing nominal uses the plain sums of transition-duration
and advance-after, for recordings of Studio or Playground (add --offset for the recording's lead-in).
Print the resolved times with:

    ./tools/master_audio.py timeline --cues tools/mp4-cues.json

Other commands master single files: sfx (low-pass, trim, loudness), music (warmth, loudness) and
inspect (loudness, true peak, range, duration). Requires Python 3.10+ and ffmpeg on PATH.
"""

from __future__ import annotations

import argparse
import json
import re
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

FILM = Path(__file__).resolve().parent.parent
DEFAULT_DECK = FILM / "deck.html"
LOCAL = FILM / "local-export"  # ignored by git: licensed music and effects live here
AUDIO_EXTS = (".wav", ".mp3", ".m4a", ".aac", ".flac", ".aif", ".aiff", ".ogg")

# PowerPoint for Mac's movie export runs on a 33 ms frame clock, measured frame by frame on the film (December
# 2026). The first slide's transition starts on frame 1. Each slide then lasts its transition and its
# advance-after, each rounded up to whole frames, plus one frame when the next slide has a transition.
# This predicts all 40 slide changes of the film to the frame.
POWERPOINT_FRAME_MS = 33

# Restraint-first SFX presets (all output 24 kHz mono 16-bit PCM WAV for PowerPoint cues).
SFX_PRESETS: dict[str, dict[str, object]] = {
    "click": {
        "desc": "Dry mechanical tap or UI click (rolls off harsh highs above 4.5 kHz)",
        "eq": "highpass=f=80,lowpass=f=4500",
        "lufs": -24.0,
        "tp": -8.0,
        "lra": 7.0,
        "trim_silence": True,
        "fade_in": 0.004,
        "fade_out": 0.015,
    },
    "whoosh": {
        "desc": "Breathy low-mid air movement for Morph/Push transitions (no harsh hiss)",
        "eq": "highpass=f=110,lowpass=f=1800",
        "lufs": -22.0,
        "tp": -7.0,
        "lra": 9.0,
        "trim_silence": True,
        "fade_in": 0.020,
        "fade_out": 0.040,
    },
    "sub": {
        "desc": "Deep warm low-end thump (55-160 Hz) for polarity flip / logo zoom impact",
        "eq": "highpass=f=32,lowpass=f=160",
        "lufs": -18.0,
        "tp": -5.0,
        "lra": 9.0,
        "trim_silence": False,
        "fade_in": 0.005,
        "fade_out": 0.050,
    },
    "confirm": {
        "desc": "Understated warm interval (muted Rhodes / marimba) for build confirmation",
        "eq": "highpass=f=80,lowpass=f=4000",
        "lufs": -21.0,
        "tp": -7.0,
        "lra": 8.0,
        "trim_silence": True,
        "fade_in": 0.005,
        "fade_out": 0.040,
    },
    "resolve": {
        "desc": "Warm harmonic chord tail for the closing presentlib wordmark",
        "eq": "highpass=f=55,lowpass=f=5000",
        "lufs": -18.0,
        "tp": -4.0,
        "lra": 10.0,
        "trim_silence": False,
        "fade_in": 0.025,
        "fade_out": 0.150,
    },
}


def require_ffmpeg() -> None:
    if not shutil.which("ffmpeg") or not shutil.which("ffprobe"):
        sys.exit("error: ffmpeg and ffprobe must be installed and on PATH")


def run_ffmpeg(args: list[str]) -> subprocess.CompletedProcess[str]:
    proc = subprocess.run(
        ["ffmpeg", "-hide_banner", "-y", *args],
        stdout=subprocess.PIPE,
        stderr=subprocess.PIPE,
        text=True,
    )
    if proc.returncode != 0:
        sys.exit(f"ffmpeg failed:\n{proc.stderr.strip()}")
    return proc


def probe_duration(path: Path) -> float:
    proc = subprocess.run(
        [
            "ffprobe",
            "-v",
            "error",
            "-show_entries",
            "format=duration",
            "-of",
            "default=noprint_wrappers=1:nokey=1",
            str(path),
        ],
        stdout=subprocess.PIPE,
        stderr=subprocess.PIPE,
        text=True,
        check=True,
    )
    return float(proc.stdout.strip())


def measure_loudness(path: Path, pre_filter: str | None = None, target_lufs: float = -15.0, target_tp: float = -1.5, target_lra: float = 11.0) -> dict[str, str]:
    """Run pass-1 loudnorm analysis and return the JSON metrics dict."""
    ln = f"loudnorm=I={target_lufs}:TP={target_tp}:LRA={target_lra}:print_format=json"
    af = f"{pre_filter},{ln}" if pre_filter else ln
    proc = run_ffmpeg(["-i", str(path), "-af", af, "-f", "null", "-"])
    match = re.search(r"\{[^{}]*\"input_i\"[^{}]*\}", proc.stderr, re.DOTALL)
    if not match:
        sys.exit(f"error: could not parse loudnorm JSON for {path}\n{proc.stderr[-600:]}")
    return json.loads(match.group(0))


def is_finite_metric(value: str) -> bool:
    try:
        v = float(value)
        return abs(v) < 90.0
    except (TypeError, ValueError):
        return False


def linear_gain(stats: dict[str, str], target_lufs: float, target_tp: float) -> str:
    """A fixed gain to the loudness target, then a peak limiter.

    loudnorm's single-pass mode is an AGC that flattens a track's intro and breakdowns, and its
    linear mode silently falls back to that whenever the true-peak target can't be met; a plain
    gain keeps the arrangement's dynamics. Cues too short to measure (-inf LUFS) are normalised
    by their true peak instead. The limiter sits 0.5 dB under the target to cover inter-sample
    peaks and the AAC encode."""
    limit = target_tp - 0.5
    if is_finite_metric(stats.get("input_i", "-inf")):
        gain = target_lufs - float(stats["input_i"])
    elif is_finite_metric(stats.get("input_tp", "-inf")):
        gain = limit - float(stats["input_tp"])
    else:
        gain = 0.0
    return f"volume={gain:.2f}dB,alimiter=limit={limit:.2f}dB:attack=2:release=60:level=false"


def process_sfx(
    src: Path,
    dst: Path,
    preset_name: str,
    lufs_override: float | None = None,
    lowpass_override: float | None = None,
    max_duration: float | None = None,
) -> None:
    preset = SFX_PRESETS[preset_name]
    target_lufs = lufs_override if lufs_override is not None else float(preset["lufs"])
    target_tp = float(preset["tp"])
    target_lra = float(preset["lra"])
    eq = str(preset["eq"])
    if lowpass_override is not None:
        eq = re.sub(r"lowpass=f=\d+", f"lowpass=f={int(lowpass_override)}", eq)

    chain: list[str] = [eq]
    if preset["trim_silence"]:
        chain.append("silenceremove=start_periods=1:start_silence=0.005:start_threshold=-55dB")
    if max_duration is not None:
        chain.append(f"atrim=0:{max_duration:.3f}")
    pre_filter = ",".join(chain)

    stats = measure_loudness(src, pre_filter=pre_filter, target_lufs=target_lufs, target_tp=target_tp, target_lra=target_lra)
    ln2 = linear_gain(stats, target_lufs, target_tp)

    fade_in = float(preset["fade_in"])
    fade_out = float(preset["fade_out"])
    dur = probe_duration(src)
    if max_duration is not None:
        dur = min(dur, max_duration)
    fade_filters = [f"afade=t=in:st=0:d={fade_in:.4f}"]
    if dur > fade_in + fade_out + 0.02:
        fade_filters.append(f"areverse,afade=t=in:st=0:d={fade_out:.4f},areverse")

    full_af = ",".join([pre_filter, ln2, *fade_filters])
    dst.parent.mkdir(parents=True, exist_ok=True)
    run_ffmpeg(
        [
            "-i",
            str(src),
            "-af",
            full_af,
            "-ac",
            "1",
            "-ar",
            "24000",
            "-c:a",
            "pcm_s16le",
            str(dst),
        ]
    )
    out_dur = probe_duration(dst)
    print(f"sfx [{preset_name}] {src.name} -> {dst} ({out_dur:.2f}s, target {target_lufs:.1f} LUFS)")


def process_music(
    src: Path,
    dst: Path,
    target_lufs: float = -15.0,
    target_tp: float = -1.5,
    start: float = 0.0,
    duration: float | None = None,
    fade_in: float = 0.08,
    fade_out: float = 0.45,
    warm: bool = True,
) -> None:
    chain: list[str] = []
    if start > 0 or duration is not None:
        trim_parts = [f"start={start:.3f}"]
        if duration is not None:
            trim_parts.append(f"duration={duration:.3f}")
        chain.append("atrim=" + ":".join(trim_parts))
        chain.append("asetpts=PTS-STARTPTS")
    # Subtle studio warmth: clean sub-rumble below 30 Hz and gently tame bright top end >6.5 kHz.
    if warm:
        chain.append("highpass=f=30,treble=g=-2.0:f=6500:t=s")

    pre_filter = ",".join(chain) if chain else None
    stats = measure_loudness(src, pre_filter=pre_filter, target_lufs=target_lufs, target_tp=target_tp, target_lra=11.0)
    ln2 = linear_gain(stats, target_lufs, target_tp)

    post: list[str] = []
    if pre_filter:
        post.append(pre_filter)
    post.append(ln2)
    if fade_in > 0:
        post.append(f"afade=t=in:st=0:d={fade_in:.3f}")
    if fade_out > 0:
        post.append(f"areverse,afade=t=in:st=0:d={fade_out:.3f},areverse")

    dst.parent.mkdir(parents=True, exist_ok=True)
    run_ffmpeg(
        [
            "-i",
            str(src),
            "-af",
            ",".join(post),
            "-ac",
            "2",
            "-ar",
            "44100",
            *(["-c:a", "pcm_s16le"] if dst.suffix == ".wav" else ["-c:a", "aac", "-b:a", "192k", "-movflags", "+faststart"]),
            str(dst),
        ]
    )
    out_dur = probe_duration(dst)
    print(f"music {src.name} [{start:.2f}s+{out_dur:.2f}s] -> {dst} (target {target_lufs:.1f} LUFS)")


def find_audio(path: Path) -> Path | None:
    """The file itself, or a file with the same name and any audio extension."""
    if path.is_file():
        return path
    for ext in AUDIO_EXTS:
        candidate = path.with_suffix(ext) if path.suffix.lower() in AUDIO_EXTS else Path(f"{path}{ext}")
        if candidate.is_file():
            return candidate
    return None


def deck_slides(deck_path: Path) -> list[dict[str, object]]:
    """Each slide's name, transition and advance-after in seconds, in deck order."""

    def seconds(value: str | None) -> float:
        if not value:
            return 0.0
        if value.endswith("ms"):
            return float(value[:-2]) / 1000.0
        return float(value.removesuffix("s"))

    slides = []
    for attrs in re.findall(r"<slide\b([^>]*)>", deck_path.read_text(encoding="utf-8")):

        def attr(key: str, attrs: str = attrs) -> str | None:
            m = re.search(rf'(?<![\w-]){key}="([^"]*)"', attrs)
            return m.group(1) if m else None

        slides.append(
            {
                "name": attr("name") or f"slide-{len(slides) + 1}",
                "trans": seconds(attr("transition-duration")) if attr("transition") else 0.0,
                "adv": seconds(attr("advance-after")),
            }
        )
    return slides


def slide_starts(slides: list[dict[str, object]], timing: str, offset: float = 0.0) -> dict[str, float]:
    """When each slide's transition starts in the video, in seconds."""
    starts: dict[str, float] = {}
    if timing == "powerpoint":
        frame = POWERPOINT_FRAME_MS

        def frames(seconds: object) -> int:  # milliseconds, rounded up to whole frames
            return -(-round(float(seconds) * 1000) // frame) * frame

        clock_ms = frame
        for i, slide in enumerate(slides):
            starts[str(slide["name"])] = round(offset + clock_ms / 1000, 3)
            next_has_transition = i + 1 < len(slides) and float(slides[i + 1]["trans"]) > 0
            clock_ms += frames(slide["trans"]) + frames(slide["adv"]) + (frame if next_has_transition else 0)
        return starts
    clock = 0.0
    for slide in slides:
        starts[str(slide["name"])] = round(offset + clock, 3)
        clock += float(slide["trans"]) + float(slide["adv"])
    return starts


def load_cues(path: Path, deck_path: Path, timing: str | None, offset: float) -> tuple[list[dict[str, object]], float | None, str]:
    """Read a cue sheet and return cues with absolute times, the music entry time and the timing used.

    A sheet is {"timing", "music": {"slide", "at"}, "cues": [{"slide", "at", "file", ...}]}, where
    "at" counts seconds from the slide's cut. A plain list of {"time", "file", ...} also works.
    Relative file paths resolve against the sheet's folder; "fallback" is used when "file" is missing.
    """
    data = json.loads(path.read_text(encoding="utf-8"))
    sheet = data if isinstance(data, dict) else {"cues": data}
    timing = timing or str(sheet.get("timing", "powerpoint"))
    if timing not in ("powerpoint", "nominal"):
        sys.exit(f"error: timing must be powerpoint or nominal, not {timing}")
    starts = slide_starts(deck_slides(deck_path), timing, offset)

    def when(entry: dict[str, object], label: str) -> float:
        if "time" in entry:
            return float(entry["time"])
        name = str(entry.get("slide"))
        if name not in starts:
            sys.exit(f"error: {label} names slide {name!r}, which is not in {deck_path.name}")
        return starts[name] + float(entry.get("at", 0.0))

    cues, missing = [], []
    for i, entry in enumerate(sheet.get("cues", [])):
        label = f"cue #{i + 1}"
        found = None
        for key in ("file", "fallback"):
            if key in entry:
                candidate = Path(str(entry[key]))
                if not candidate.is_absolute():
                    candidate = path.parent / candidate
                found = find_audio(candidate)
                if found:
                    break
        if not found:
            missing.append(f"{label}: {entry.get('file')}")
            continue
        cues.append({**entry, "time": round(when(entry, label), 3), "path": found})
    if missing:
        sys.exit("error: cue files not found:\n  " + "\n  ".join(missing))
    music = sheet.get("music")
    drop = round(when(music, "music"), 3) if isinstance(music, dict) else None
    return cues, drop, timing


def cmd_timeline(args: argparse.Namespace) -> None:
    deck_path = Path(args.deck)
    slides = deck_slides(deck_path)
    nominal, powerpoint = slide_starts(slides, "nominal", args.offset), slide_starts(slides, "powerpoint", args.offset)
    print(f"{'slide':<14} {'nominal':>8} {'powerpoint':>11}")
    for slide in slides:
        name = str(slide["name"])
        print(f"{name:<14} {nominal[name]:>8.3f} {powerpoint[name]:>11.3f}")
    if args.cues:
        cues, drop, timing = load_cues(Path(args.cues), deck_path, args.timing, args.offset)
        print(f"\n{timing} timing: music enters at {drop if drop is not None else 0.0:.3f} s")
        for cue in cues:
            where = f"{cue.get('slide')} {float(cue.get('at', 0.0)):+.2f}" if "slide" in cue else ""
            print(f"  {float(cue['time']):7.3f} s  {where:<16} {cue.get('preset', 'click'):<8} {Path(str(cue['path'])).name}")


def cmd_mux_mp4(args: argparse.Namespace) -> None:
    """Mix a silent video with trailer-only music + timestamped SFX cues into a mastered MP4."""
    video = Path(args.video)
    out = Path(args.output)
    vid_dur = probe_duration(video)

    cues: list[dict[str, object]] = []
    sheet_drop = None
    if args.cues:
        cues, sheet_drop, timing = load_cues(Path(args.cues), Path(args.deck), args.timing, args.offset)
        print(f"{len(cues)} cues placed with {timing} timing")

    if not args.music and not cues:
        sys.exit("error: provide at least --music or --cues to mux-mp4")

    with tempfile.TemporaryDirectory(prefix="presentlib_mux_") as tmp_str:
        tmp = Path(tmp_str)
        ffmpeg_inputs: list[str] = []
        filter_parts: list[str] = []
        mix_labels: list[str] = []
        idx = 0

        # 1) Music bed (warmed, normalized to target LUFS, trimmed to video length)
        if args.music:
            music_src = find_audio(Path(args.music))
            if music_src is None:
                sys.exit(f"error: music file not found: {args.music}")
            music_drop = max(0.0, float(args.music_drop if args.music_drop is not None else sheet_drop or 0.0))
            print(f"music enters at {music_drop:.3f} s")
            intro = max(0.0, float(args.music_intro))
            if intro > music_drop:
                sys.exit(f"error: --music-intro {intro:.2f} s is longer than the time before the music enters ({music_drop:.2f} s)")
            offset = float(args.music_offset)
            if intro > 0:
                # The track's own opening plays first and cuts to --music-offset exactly at the entry.
                edit = tmp / "music_edit.wav"
                run_ffmpeg([
                    "-i", str(music_src), "-filter_complex",
                    (
                        f"[0:a]atrim=0:{intro + 0.01:.3f},asetpts=PTS-STARTPTS[a];"
                        f"[0:a]atrim=start={offset - 0.01:.3f},asetpts=PTS-STARTPTS[b];"
                        "[a][b]acrossfade=d=0.02:c1=tri:c2=tri[out]"
                    ),
                    "-map", "[out]", "-c:a", "pcm_s24le", str(edit),
                ])
                print(f"music opens with its first {intro:.2f} s, then cuts to {offset:.2f} s at the entry")
                music_src, offset, music_drop = edit, 0.0, music_drop - intro
            bed_dur = max(0.5, vid_dur - music_drop)
            bed_wav = tmp / "music_bed.wav"
            available = probe_duration(music_src) - offset
            if available < bed_dur:
                print(f"warning: the music runs {available:.1f} s from its offset; the film needs {bed_dur:.1f} s")
            process_music(
                src=music_src,
                dst=bed_wav,
                target_lufs=float(args.lufs),
                target_tp=float(args.tp),
                start=offset,
                duration=bed_dur,
                fade_in=float(args.music_fade_in),
                fade_out=min(float(args.music_fade_out), bed_dur * 0.4),
                warm=not args.no_warm,
            )
            ffmpeg_inputs.extend(["-i", str(bed_wav)])
            delay_ms = int(round(music_drop * 1000))
            chain = f"[{idx}:a]aformat=sample_rates=48000:channel_layouts=stereo"
            if delay_ms > 0:
                chain += f",adelay={delay_ms}|{delay_ms}"
            chain += ",apad[m0]"
            filter_parts.append(chain)
            mix_labels.append("[m0]")
            idx += 1

        # 2) Timestamped SFX cues (each mastered with its preset, then delayed into place)
        for i, cue in enumerate(cues):
            cue_src = Path(str(cue["path"]))
            preset = str(cue.get("preset", "click"))
            if preset not in SFX_PRESETS:
                sys.exit(f"error: unknown preset '{preset}' in cue #{i + 1}; choose from {sorted(SFX_PRESETS)}")
            cue_wav = tmp / f"cue_{i:03d}.wav"
            process_sfx(
                src=cue_src,
                dst=cue_wav,
                preset_name=preset,
                lufs_override=float(cue["lufs"]) if "lufs" in cue else None,
                lowpass_override=float(cue["lowpass"]) if "lowpass" in cue else None,
                max_duration=float(cue["max_duration"]) if "max_duration" in cue else None,
            )
            ffmpeg_inputs.extend(["-i", str(cue_wav)])
            delay_ms = max(0, int(round(float(cue["time"]) * 1000)))
            gain_db = float(cue.get("gain_db", 0.0))
            lbl = f"[c{i}]"
            chain = f"[{idx}:a]aformat=sample_rates=48000:channel_layouts=stereo"
            if gain_db != 0.0:
                chain += f",volume={gain_db:.1f}dB"
            if delay_ms > 0:
                chain += f",adelay={delay_ms}|{delay_ms}"
            chain += f"{lbl}"
            filter_parts.append(chain)
            mix_labels.append(lbl)
            idx += 1

        # 3) Mix all stems without amix auto-attenuation, trim to exact video length, and true-peak limit
        if len(mix_labels) == 1:
            filter_parts.append(f"{mix_labels[0]}atrim=0:{vid_dur:.3f},alimiter=limit={args.tp}dB:level=false[mix]")
        else:
            joined = "".join(mix_labels)
            filter_parts.append(
                f"{joined}amix=inputs={len(mix_labels)}:duration=longest:dropout_transition=0:normalize=0,"
                f"atrim=0:{vid_dur:.3f},alimiter=limit={args.tp}dB:level=false[mix]"
            )

        mixed_wav = tmp / "master_mix.wav"
        run_ffmpeg(
            [
                *ffmpeg_inputs,
                "-filter_complex",
                ";".join(filter_parts),
                "-map",
                "[mix]",
                "-ac",
                "2",
                "-ar",
                "48000",
                "-c:a",
                "pcm_s16le",
                str(mixed_wav),
            ]
        )

        # 4) Gain the full mix to the loudness target, then mux onto the silent MP4 (video stream copied)
        stats = measure_loudness(mixed_wav, target_lufs=float(args.lufs), target_tp=float(args.tp), target_lra=11.0)
        ln2 = linear_gain(stats, float(args.lufs), float(args.tp))
        out.parent.mkdir(parents=True, exist_ok=True)
        run_ffmpeg(
            [
                "-i",
                str(video),
                "-i",
                str(mixed_wav),
                "-map",
                "0:v:0",
                "-map",
                "1:a:0",
                "-c:v",
                "copy",
                "-af",
                ln2,
                "-c:a",
                "aac",
                "-b:a",
                "192k",
                "-ar",
                "48000",
                "-shortest",
                "-movflags",
                "+faststart",
                str(out),
            ]
        )
    print(f"mux-mp4 -> {out} ({vid_dur:.2f}s, {len(cues)} SFX cues, target {args.lufs:.1f} LUFS)")


def cmd_inspect(args: argparse.Namespace) -> None:
    targets: list[Path] = []
    for raw in args.paths:
        p = Path(raw)
        if p.is_dir():
            targets.extend(sorted(x for x in p.iterdir() if x.suffix.lower() in {".wav", ".m4a", ".mp3", ".flac", ".ogg"}))
        else:
            targets.append(p)
    if not targets:
        sys.exit("No audio files found.")

    print(f"{'File':<28} {'Dur':>6} {'LUFS':>8} {'TruePeak':>9} {'LRA':>6}")
    print("-" * 62)
    for f in targets:
        dur = probe_duration(f)
        stats = measure_loudness(f)
        print(f"{f.name:<28} {dur:>5.2f}s {stats['input_i']:>8} {stats['input_tp']:>9} {stats['input_lra']:>6}")


def main() -> None:
    require_ffmpeg()
    parser = argparse.ArgumentParser(description="Master SFX and music for the presentlib trailer.")
    sub = parser.add_subparsers(dest="cmd", required=True)

    p_sfx = sub.add_parser("sfx", help="Low-pass, trim, and loudness-normalize SFX to 24 kHz mono WAV")
    p_sfx.add_argument("inputs", nargs="+", help="One or more input audio files")
    p_sfx.add_argument("-o", "--output", help="Output WAV path (for single input)")
    p_sfx.add_argument("--out-dir", default=str(LOCAL / "sfx"), help="Output directory (for multiple inputs)")
    p_sfx.add_argument("--preset", choices=sorted(SFX_PRESETS), default="click", help="Tone & level preset")
    p_sfx.add_argument("--lufs", type=float, default=None, help="Override target integrated LUFS")
    p_sfx.add_argument("--lowpass", type=float, default=None, help="Override low-pass cutoff in Hz")
    p_sfx.add_argument("--max-duration", type=float, default=None, help="Cap SFX length in seconds")

    p_mus = sub.add_parser("music", help="Warm and normalize a music track to -15 LUFS stereo M4A")
    p_mus.add_argument("input", help="Source music file (wav, mp3, flac, m4a)")
    p_mus.add_argument("-o", "--output", required=True, help="Output M4A path")
    p_mus.add_argument("--lufs", type=float, default=-15.0, help="Target loudness (default: -15.0 LUFS)")
    p_mus.add_argument("--tp", type=float, default=-1.5, help="True peak ceiling in dBTP (default: -1.5)")
    p_mus.add_argument("--start", type=float, default=0.0, help="Start offset in seconds")
    p_mus.add_argument("--duration", type=float, default=None, help="Segment duration in seconds")
    p_mus.add_argument("--fade-in", type=float, default=0.10, help="Fade-in seconds")
    p_mus.add_argument("--fade-out", type=float, default=0.45, help="Fade-out seconds")
    p_mus.add_argument("--no-warm", action="store_true", help="Disable gentle 6.5 kHz high-shelf warmth EQ")

    p_mux = sub.add_parser("mux-mp4", help="Mix trailer-only music + timestamped SFX cues onto a silent MP4")
    p_mux.add_argument("--video", required=True, help="Silent input MP4 (e.g. exported from PowerPoint or recorded)")
    p_mux.add_argument("-o", "--output", required=True, help="Final mastered MP4 output path")
    p_mux.add_argument("--music", default=None, help="Optional trailer-only music file (not committed to repo)")
    p_mux.add_argument("--music-offset", type=float, default=0.0, help="Start offset inside music file (seconds)")
    p_mux.add_argument("--music-drop", type=float, default=None, help="Seconds into the video where the music enters (default: the cue sheet's music entry)")
    p_mux.add_argument("--music-intro", type=float, default=0.0, help="Play the track's first N seconds before the entry, cutting to --music-offset at the entry")
    p_mux.add_argument("--music-fade-in", type=float, default=0.15, help="Music fade-in duration (seconds)")
    p_mux.add_argument("--music-fade-out", type=float, default=1.2, help="Music fade-out duration (seconds)")
    p_mux.add_argument("--cues", default=None, help="Cue sheet (tools/mp4-cues.json) or a JSON list of {time, file, preset?, gain_db?}")
    p_mux.add_argument("--deck", default=str(DEFAULT_DECK), help="deck.html whose slide timings place the cues")
    p_mux.add_argument("--timing", choices=("powerpoint", "nominal"), default=None, help="How the video was made (default: the sheet's timing)")
    p_mux.add_argument("--offset", type=float, default=0.0, help="Seconds before the first slide starts in the video")
    p_mux.add_argument("--lufs", type=float, default=-15.0, help="Target master loudness (default: -15.0 LUFS)")
    p_mux.add_argument("--tp", type=float, default=-1.5, help="True peak ceiling in dBTP (default: -1.5)")
    p_mux.add_argument("--no-warm", action="store_true", help="Disable gentle 6.5 kHz high-shelf warmth EQ on music")

    p_tl = sub.add_parser("timeline", help="Print each slide's start and the resolved cue times")
    p_tl.add_argument("--deck", default=str(DEFAULT_DECK), help="Path to deck.html")
    p_tl.add_argument("--cues", default=None, help="Cue sheet to resolve")
    p_tl.add_argument("--timing", choices=("powerpoint", "nominal"), default=None, help="Timing for the cue sheet")
    p_tl.add_argument("--offset", type=float, default=0.0, help="Seconds before the first slide starts in the video")

    p_ins = sub.add_parser("inspect", help="Measure LUFS, true peak, LRA, and duration of audio files")
    p_ins.add_argument("paths", nargs="+", help="Audio files or directories")

    args = parser.parse_args()
    if args.cmd == "sfx":
        if len(args.inputs) > 1 and args.output:
            sys.exit("error: use --out-dir instead of -o when processing multiple SFX files")
        for raw in args.inputs:
            src = Path(raw)
            dst = Path(args.output) if args.output else Path(args.out_dir) / f"{src.stem}.wav"
            process_sfx(src, dst, args.preset, args.lufs, args.lowpass, args.max_duration)
    elif args.cmd == "music":
        process_music(
            Path(args.input),
            Path(args.output),
            target_lufs=args.lufs,
            target_tp=args.tp,
            start=args.start,
            duration=args.duration,
            fade_in=args.fade_in,
            fade_out=args.fade_out,
            warm=not args.no_warm,
        )
    elif args.cmd == "timeline":
        cmd_timeline(args)
    elif args.cmd == "mux-mp4":
        cmd_mux_mp4(args)
    elif args.cmd == "inspect":
        cmd_inspect(args)


if __name__ == "__main__":
    main()
