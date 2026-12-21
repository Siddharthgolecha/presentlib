"""Where the annual review's video tools read and write.

What took judgement to make is kept next to the scripts: the narration text, the chosen takes, the
narration clips that passed the speech check, their word timings, and the timeline and effect cues
they were mixed on. Everything that can be regenerated goes to a work folder outside the
repository: the timed copy of the deck, the effects, the sentence cuts for the speech check, and the
exported and mastered movies. Set ANNUAL_REVIEW_WORK to move it; the default is
~/Library/Caches/presentlib-ev/annual-review.

Importing this module also puts the film's tools (narration, alignment, effects and PowerPoint's
movie clock, in ../../escape-velocity/tools) on the import path, after this folder.
"""
from __future__ import annotations

import os
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
DECK = HERE.parent
REPO = DECK.parents[3]
FILM_TOOLS = DECK.parent / "escape-velocity" / "tools"
VIDEO_TOOLS = REPO / "scripts" / "video"

WORK = Path(os.environ.get("ANNUAL_REVIEW_WORK") or Path.home() / "Library/Caches/presentlib-ev/annual-review")
TIMED = WORK / "deck-timed"
SFX = WORK / "sfx"
STT = WORK / "stt"
EXPORT = WORK / "export"

CLIPS = HERE / "clips"

if str(FILM_TOOLS) not in sys.path:
    sys.path.insert(1, str(FILM_TOOLS))


def presentlib() -> str:
    """The compiler: $PRESENTLIB, then the repository's debug or release build, then PATH."""
    if os.environ.get("PRESENTLIB"):
        return os.environ["PRESENTLIB"]
    for build in ("debug", "release"):
        exe = REPO / "target" / build / "presentlib"
        if exe.exists():
            return str(exe)
    return "presentlib"
