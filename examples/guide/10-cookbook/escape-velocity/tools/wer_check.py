"""Transcribe every narration clip with Whistle and compare it with the text it should say.

  python tools/wer_check.py [<threshold>]                    # every clip in audio/narration.json
  python tools/wer_check.py [<threshold>] --since <epoch s>  # only clips written after that time

Prints the mean word error rate, then each clip above <threshold> (default 0.10) and the five
next worst, with what it should say and what Whistle heard. Numbers are left out of the
comparison: Whistle writes them as digits in its own style, and tools/align.py's word confidence
covers how they were read. The two archival clips are checked against the narrator's words plus
the NASA quote.

--since checks a narrate.py run that hasn't finished: it takes only the WAVs in audio/narration/
modified after <epoch s> (as `date +%s` prints it), and works out what each should say from
data/spoken.json as narrate.py does, because audio/narration.json isn't complete yet.

Uses scripts/video/stt.py, so run it with a Python environment that has `needle`, `numpy` and
`scipy`. tools/keywords.txt lists the names Whistle is told to expect.
"""
from __future__ import annotations

import json
import re
import sys
from pathlib import Path

TOOLS = Path(__file__).resolve().parent
REPO = TOOLS.parent.parents[3]
sys.path.insert(0, str(TOOLS))
sys.path.insert(1, str(REPO / "scripts" / "video"))
from stt import load16, read_keywords  # noqa: E402  (sets Whistle up offline, telemetry off)
import needle  # noqa: E402
import narrate  # noqa: E402

ROOT = narrate.ROOT
KEYWORDS = read_keywords(TOOLS / "keywords.txt")
US = {"kilometers": "kilometres", "meters": "metres", "meter": "metre", "centimeters": "centimetres",
      "centimeter": "centimetre", "millimeter": "millimetre", "micrometers": "micrometres", "kilometer": "kilometre",
      "aluminum": "aluminium", "fueled": "fuelled", "center": "centre", "gray": "grey", "color": "colour",
      "kilograms": "kilograms", "favor": "favour", "toward": "toward", "naught": "nought", "ok": "okay"}
NUM = set("zero oh one two three four five six seven eight nine ten eleven twelve thirteen fourteen fifteen sixteen "
          "seventeen eighteen nineteen twenty thirty forty fifty sixty seventy eighty ninety hundred thousand million "
          "billion point and first second third fourth fifth sixth seventh eighth ninth tenth eleventh twelfth "
          "thirteenth fourteenth fifteenth sixteenth seventeenth eighteenth nineteenth twentieth thirtieth".split())
QUOTES = {"eagle/4": "Houston, Tranquility Base here. The Eagle has landed.",
          "moonwalk/0": "That's one small step for man, one giant leap for mankind."}


def norm(t: str) -> list[str]:
    t = t.lower().replace("-", " ").replace("’", "'")
    t = re.sub(r"[^a-z' ]", " ", t)
    # numbers are left out: Whistle writes them as digits in its own style ("1332", "12th"),
    # and align.py's word confidence covers how they were read
    return [US.get(w, w) for w in t.split() if w not in NUM and not re.fullmatch(r"\d+(st|nd|rd|th)?", w)]


def wer(ref: list[str], hyp: list[str]) -> float:
    d = list(range(len(hyp) + 1))
    for i, r in enumerate(ref, 1):
        prev, d[0] = d[0], i
        for j, h in enumerate(hyp, 1):
            cur = min(d[j] + 1, d[j - 1] + 1, prev + (r != h))
            prev, d[j] = d[j], cur
    return d[len(hyp)] / max(1, len(ref))


def written_since(since: float) -> dict:
    """The clips an unfinished narrate.py run has written since `since`, with the text each should say."""
    plan = json.loads((ROOT / "data" / "spoken.json").read_text())
    ov, arch = plan["overrides"], plan["archival"]
    clips = {}
    for beat, i, text in narrate.captions():
        k = f"{beat}/{i}"
        p = ROOT / "audio" / "narration" / f"{beat}-{i}.wav"
        if p.exists() and p.stat().st_mtime > since:
            clips[k] = {"spoken": arch[k].get("before", "") if k in arch else ov.get(k, narrate.spoken(text))}
    return clips


def main(argv: list[str]) -> int:
    since = None
    if "--since" in argv:
        k = argv.index("--since")
        since, argv = float(argv[k + 1]), argv[:k] + argv[k + 2:]
    thr = float(argv[0]) if argv else 0.10
    if since is None:
        clips = json.loads((ROOT / "audio" / "narration.json").read_text())["clips"]
    else:
        clips = written_since(since)
    if not clips:
        print("no clips to check")
        return 1
    w = needle.Whistle()
    rows = []
    for key, c in clips.items():
        beat, i = key.rsplit("/", 1)
        path = ROOT / "audio" / "narration" / f"{beat}-{i}.wav"
        hyp = w.transcribe(load16(path), language="en", keywords=KEYWORDS)["text"].strip()
        ref = (c["spoken"] + " " + QUOTES.get(key, "")).strip()
        e = wer(norm(ref), norm(hyp))
        rows.append((e, key, ref, hyp))
    rows.sort(reverse=True)
    bad = [r for r in rows if r[0] > thr]
    print(f"{len(rows)} clips; mean WER {sum(r[0] for r in rows) / len(rows):.3f}; above {thr:.0%}: {len(bad)}")
    for e, key, ref, hyp in bad + rows[len(bad):len(bad) + 5]:
        print(f"\n{e:.2f} {key}\n  ref: {ref}\n  hyp: {hyp}")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
