"""YouTube captions (SRT and WebVTT) from the script's display text and the aligned narration.

  python video/captions.py video/starts.json <out-basename>

starts.json: {slide: ms in the video when that slide's narration clip starts}. Cues hold at most
78 characters, in lines of at most 42."""
import json, re, sys
from pathlib import Path
import paths  # noqa: E402
import align
from script import SCRIPT, tokens

HERE = paths.HERE
LINE, CUE = 42, 78
words = json.loads((HERE / "words.json").read_text())
starts = json.loads(Path(sys.argv[1]).read_text())


def timed_tokens(name):
    w, i, out = words[name], 0, []
    for disp, say in tokens(SCRIPT[name][1]):
        n = len(align.words(say))
        out.append((disp, w[i][1], w[i + n - 1][2]))
        i += n
    assert i == len(w), name
    return out


def split_sentence(toks):
    """Cues of at most CUE characters, breaking after commas where possible."""
    cues, cur = [], []
    text = lambda ts: " ".join(t[0] for t in ts)
    for k, t in enumerate(toks):
        if cur and len(text(cur + [t])) > CUE:
            commas = [j for j in range(len(cur) - 1) if cur[j][0].endswith(",") and len(text(cur[:j + 1])) >= 24]
            j = commas[-1] + 1 if commas else len(cur)
            cues.append(cur[:j])
            cur = cur[j:]
        cur.append(t)
        rest = toks[k + 1:]
        if t[0].endswith(",") and len(text(cur)) >= 48 and len(text(rest)) > 20:
            cues.append(cur)
            cur = []
    if cur:
        cues.append(cur)
    return cues


def wrap(s):
    if len(s) <= LINE:
        return s
    ws = s.split()
    best = min(range(1, len(ws)), key=lambda k: max(len(" ".join(ws[:k])), len(" ".join(ws[k:]))))
    return " ".join(ws[:best]) + "\n" + " ".join(ws[best:])


cues = []
for name in SCRIPT:
    toks, sent = timed_tokens(name), []
    for t in toks:
        sent.append(t)
        if re.search(r"[.!?][\"')]*$", t[0]):
            cues += [(name, c) for c in split_sentence(sent)]
            sent = []
    if sent:
        cues += [(name, c) for c in split_sentence(sent)]

items = []
for name, c in cues:
    s = starts[name] + c[0][1] - 60
    e = starts[name] + c[-1][2] + 300
    items.append([s, e, wrap(" ".join(t[0] for t in c))])
for a, b in zip(items, items[1:]):
    a[1] = min(a[1], b[0] - 40)
    assert len(max(a[2].split("\n"), key=len)) <= LINE + 6, a[2]


def ts(ms, sep):
    h, r = divmod(int(ms), 3600000)
    m, r = divmod(r, 60000)
    s, r = divmod(r, 1000)
    return f"{h:02}:{m:02}:{s:02}{sep}{r:03}"


base = Path(sys.argv[2])
base.with_suffix(".srt").write_text("".join(f"{k}\n{ts(s, ',')} --> {ts(e, ',')}\n{t}\n\n" for k, (s, e, t) in enumerate(items, 1)))
base.with_suffix(".vtt").write_text("WEBVTT\n\n" + "".join(f"{ts(s, '.')} --> {ts(e, '.')}\n{t}\n\n" for s, e, t in items))
print(len(items), "cues; longest", max(e - s for s, e, _ in items), "ms; longest line", max(len(l) for *_, t in items for l in t.split("\n")))
