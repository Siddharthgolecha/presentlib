"""Build a test deck from chosen slides of one chapter, to check its sound in PowerPoint quickly.

  python tools/subdeck.py <chapter> <out.pptx> <slide> [<slide>...] [--nomusic] [--nosfx] [--novoice]

<chapter> is a file name in chapters/ without .html (01-race), and each <slide> a slide name in it.
The deck keeps those slides in the given order and trims act track ranges to fit. --nomusic drops
the act tracks, including their narration and mixed effects. --nosfx silences the effects that
play on their elements. --novoice rebuilds the selected act tracks without narration while keeping
their music, mixed effects and original ducking. It needs score.py's dependencies unless --nomusic
is also set. The output deck embeds the audio, and the temporary sources and tracks are removed.
"""
from __future__ import annotations

import json
import re
import subprocess
import sys
from pathlib import Path
from tempfile import TemporaryDirectory

sys.path.insert(0, str(Path(__file__).resolve().parent))
import timeline  # noqa: E402
from timeline import ROOT, presentlib_bin  # noqa: E402

ACT_TRACK = re.compile(r' background-audio="(audio/acts/([\w-]+)\.mp3)"')


def without_narration(body: str, work: Path) -> str:
    import score

    names = {match[2] for match in ACT_TRACK.finditer(body)}
    if not names:
        return body
    tl = timeline.build()
    quotes = json.loads((ROOT / "audio" / "narration.json").read_text()).get("quotes", {})
    tracks = {}
    for index, slides in enumerate(score.acts(tl)):
        name = slides[0]["name"]
        if name in names:
            track = work / f"{name}.mp3"
            score.write_act_track(score.Act(slides, tl["sounds"], quotes), name, index, track, narration=False)
            tracks[name] = track.relative_to(ROOT).as_posix()
    if missing := names - tracks.keys():
        sys.exit(f"No score for: {', '.join(sorted(missing))}")
    return ACT_TRACK.sub(lambda match: f' background-audio="{tracks[match[2]]}"', body)


if len(sys.argv) < 4:
    sys.exit(__doc__)
chapter, out, *rest = sys.argv[1:]
flags = {a for a in rest if a.startswith("--")}
names = [a for a in rest if not a.startswith("--")]
if not names or flags - {"--nomusic", "--nosfx", "--novoice"}:
    sys.exit(__doc__)
src = (ROOT / "chapters" / f"{chapter}.html").read_text()
head = src[:src.index("<slide")]
blocks = {n: b for b, n in re.findall(r'(<slide name="([a-z0-9-]+)".*?</slide>)', src, flags=re.S)}
deck = (ROOT / "deck.html").read_text()
deck = re.sub(r'  <include src="chapters/[^"]+" />\n', "", deck)
body = "\n".join(blocks[n] for n in names)
if "--nomusic" in flags:
    body = re.sub(r' background-audio="[^"]*" background-audio-slides="\d+"', "", body)
else:
    body = re.sub(r'background-audio-slides="(\d+)"',
                  lambda m: f'background-audio-slides="{min(int(m.group(1)), len(names))}"', body)
film = (ROOT / "film.js").read_text()
if "--nosfx" in flags:
    film = film.replace('function sfx(name, extra) {', 'function sfx(name, extra) { name = null;', 1)

with TemporaryDirectory(prefix="audiotest-", dir=ROOT) as directory:
    work = Path(directory)
    chapter_tmp = ROOT / "chapters" / f"{chapter}.{work.name}.html"
    deck_tmp = ROOT / f"deck.{work.name}.html"
    film_tmp = ROOT / f"film.{work.name}.js"
    if "--novoice" in flags and "--nomusic" not in flags:
        body = without_narration(body, work)
    try:
        chapter_tmp.write_text(head + body + "\n")
        deck_tmp.write_text(deck.replace("</deck>", f'  <include src="chapters/{chapter_tmp.name}" />\n</deck>')
                            .replace('<script src="film.js"></script>', f'<script src="{film_tmp.name}"></script>'))
        film_tmp.write_text(film)
        sys.exit(subprocess.run([presentlib_bin(), "build", str(deck_tmp), "-o", out]).returncode)
    finally:
        for path in (chapter_tmp, deck_tmp, film_tmp):
            path.unlink(missing_ok=True)
