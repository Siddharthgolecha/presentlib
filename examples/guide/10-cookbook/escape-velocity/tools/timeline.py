"""When every slide and every sound plays in PowerPoint's movie export of the film.

  python tools/timeline.py            # summary; fails if a sound outlives its slide or PowerPoint
                                      # would see more than 100 sounds
  python tools/timeline.py --json     # the full timeline for the other tools

Reads the compiled deck through `presentlib inspect` (set PRESENTLIB to the binary, otherwise the
repo's target/debug build or `presentlib` on PATH). Times follow PowerPoint's movie clock,
measured on this deck's exports: frames are 33 ms, the first slide starts on frame 1, transitions,
delays and advance timers round up to whole frames, a slide with a transition gets one extra frame
before it, and background audio starts when the transition has finished.

PowerPoint's movie export fails on a presentation with more than 100 sounds, counting each
background track as one, so film.js mixes the narration and its repeated effects into each act's
track. To learn when those play, this script also compiles a copy of the deck with
SOUND_REFERENCE_BUILD set, where every sound sits on its element. Each sound in the timeline says
whether PowerPoint plays it on the element ("element") or tools/score.py mixes it into the act's
track ("track").
"""
from __future__ import annotations

import json
import os
import shutil
import subprocess
import sys
import wave
from pathlib import Path
from tempfile import NamedTemporaryFile

ROOT = Path(__file__).resolve().parent.parent
FRAME_MS = 33
PPT_SOUND_LIMIT = 100


def frames(ms: float) -> int:
    """Milliseconds rounded up to whole 33 ms frames."""
    return -(-round(ms) // FRAME_MS) * FRAME_MS


def presentlib_bin() -> str:
    if os.environ.get("PRESENTLIB"):
        return os.environ["PRESENTLIB"]
    repo = ROOT.parents[3] / "target" / "debug" / "presentlib"
    if repo.exists():
        return str(repo)
    found = shutil.which("presentlib")
    if found:
        return found
    sys.exit("presentlib not found: set PRESENTLIB to the binary")


def wav_ms(path: Path) -> int:
    with wave.open(str(path)) as w:
        return round(w.getnframes() * 1000 / w.getframerate())


def effects(node, out: list) -> None:
    if isinstance(node, dict):
        seq = (node.get("attrs") or {}).get("animate-sequence")
        if seq:
            out.extend(json.loads(seq))
        for v in node.values():
            effects(v, out)
    elif isinstance(node, list):
        for v in node:
            effects(v, out)


def inspect(reference: bool) -> dict:
    path = ROOT / "deck.html"
    reference_file = None
    try:
        if reference:
            html = path.read_text(encoding="utf-8")
            marker = '<script src="film.js"></script>'
            if marker not in html:
                sys.exit("deck.html no longer loads film.js the way timeline.py expects")
            reference_file = NamedTemporaryFile(mode="w", dir=ROOT, prefix=".deck.reference-", suffix=".html",
                                                encoding="utf-8", delete=False)
            with reference_file as source:
                path = Path(source.name)
                source.write(html.replace(marker, "<script>var SOUND_REFERENCE_BUILD = true;</script>\n  " + marker, 1))
        return json.loads(subprocess.run([presentlib_bin(), "inspect", str(path)],
                                         check=True, capture_output=True, encoding="utf-8").stdout)
    finally:
        if reference_file is not None:
            Path(reference_file.name).unlink(missing_ok=True)


def timeline(ir: dict) -> tuple[list, list, int]:
    slides, sounds = [], []
    clock = FRAME_MS
    raw = ir["slides"]
    for i, s in enumerate(raw):
        trans = (s.get("transition") or {}).get("duration_ms") or 0
        if (s.get("transition") or {}).get("kind") in (None, "none"):
            trans = 0
        adv = (s.get("advance") or {}).get("afterMs") or 0
        attrs = (s.get("root") or {}).get("attrs") or {}
        content = clock + frames(trans)
        nxt = raw[i + 1] if i + 1 < len(raw) else None
        nxt_trans = nxt and (nxt.get("transition") or {}).get("kind") not in (None, "none")
        end = content + frames(adv) + (FRAME_MS if nxt_trans else 0)
        slides.append({"name": s["name"], "start": clock, "content": content, "end": end,
                       "transition": trans, "transitionKind": (s.get("transition") or {}).get("kind"),
                       "transitionOption": (s.get("transition") or {}).get("option"),
                       "advance": adv, "music": attrs.get("background-audio"),
                       "musicSlides": attrs.get("background-audio-slides")})
        fx: list = []
        effects(s["root"], fx)
        for e in fx:
            snd = e.get("sound")
            if not snd:
                continue
            at = content + frames(e.get("delayMs", 0))
            sounds.append({"slide": s["name"], "at": at, "file": snd, "ms": wav_ms(ROOT / snd),
                           "kind": "voice" if snd.startswith("audio/narration/") else "sfx"})
        clock = end
    sounds.sort(key=lambda x: (x["at"], x["file"]))
    return slides, sounds, clock


def build() -> dict:
    slides, on_elements, total = timeline(inspect(reference=False))
    ref_slides, sounds, ref_total = timeline(inspect(reference=True))
    if [(s["name"], s["start"], s["end"]) for s in slides] != [(s["name"], s["start"], s["end"]) for s in ref_slides]:
        sys.exit("the reference build's timing differs from the deck's")
    keys = {(x["slide"], x["at"], x["file"]) for x in on_elements}
    for x in sounds:
        x["where"] = "element" if (x["slide"], x["at"], x["file"]) in keys else "track"
    missing = len(keys) - sum(1 for x in sounds if x["where"] == "element")
    if missing:
        sys.exit(f"{missing} element sounds are missing from the reference build")
    tracks = sum(1 for s in slides if s["music"])
    return {"frameMs": FRAME_MS, "totalMs": total, "slides": slides, "sounds": sounds,
            "pptSounds": len(on_elements) + tracks, "pptSoundLimit": PPT_SOUND_LIMIT}


def main() -> int:
    tl = build()
    if "--json" in sys.argv:
        print(json.dumps(tl, indent=1))
        return 0
    ends = {s["name"]: s["end"] for s in tl["slides"]}
    late = [x for x in tl["sounds"] if x["at"] + x["ms"] > ends[x["slide"]]]
    voice = [x for x in tl["sounds"] if x["kind"] == "voice"]
    mixed = [x for x in tl["sounds"] if x["kind"] == "sfx" and x["where"] == "track"]
    element = [x for x in tl["sounds"] if x["where"] == "element"]
    tracks = sum(1 for s in tl["slides"] if s["music"])
    total = tl["totalMs"] / 1000
    print(f"{len(tl['slides'])} slides, {total // 60:.0f}:{total % 60:04.1f}; {len(voice)} narration lines and "
          f"{len(mixed)} effects mixed into {tracks} act tracks; {len(element)} effects on their elements")
    print(f"PowerPoint sees {tl['pptSounds']} sounds (its movie export fails above {PPT_SOUND_LIMIT})")
    for x in late:
        print(f"  cut off: {x['file']} on {x['slide']} runs {x['at'] + x['ms'] - ends[x['slide']]} ms past the slide")
    if tl["pptSounds"] > PPT_SOUND_LIMIT:
        print("  too many sounds: add effects to MIXED_SFX in film.js")
    return 1 if late or tl["pptSounds"] > PPT_SOUND_LIMIT else 0


if __name__ == "__main__":
    sys.exit(main())
