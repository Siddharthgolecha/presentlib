"""Re-pin caption-anchored reveals in data/*.json to the spoken word they illustrate.

  python tools/pin_words.py            # dry run: list what would be pinned, and what is kept
  python tools/pin_words.py --words    # also show when each matched word is said (audio/words.json)
  python tools/pin_words.py --apply    # rewrite the "at" values in data/*.json

"at": [i, ms] becomes "at": [i, "phrase"] when the item's own number or name is spoken in
caption i. Dry run by default; --apply rewrites the files in place (only those "at" values).
Needs narrate.py's numpy and scipy.
"""
from __future__ import annotations

import json
import re
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import align  # noqa: E402
import narrate  # noqa: E402

ROOT = narrate.ROOT
APPLY = "--apply" in sys.argv
WORDS = None
if "--words" in sys.argv:
    WORDS = json.loads((ROOT / "audio" / "words.json").read_text())["clips"]
plan = json.loads((ROOT / "data" / "spoken.json").read_text())
ov, arch = plan["overrides"], plan["archival"]
LISTS = {"raceDescent": "eagle", "orbStations": "orb-scale", "orbCost": "orb-price", "furService": "fur-hubble",
         "furSequels": "fur-deep", "furPlanets": "fur-voyager", "furProbes": "fur-voyager",
         "furEncounters": "fur-voyager", "furWebbSteps": "fur-webb", "retRockets": "ret-rockets", "retRoad": "ret-next"}
PLANET = {5.2: "jupiter", 9.54: "saturn", 19.2: "uranus", 30.1: "neptune", 30.07: "neptune"}
NUMWORDS = set("zero one two three four five six seven eight nine ten eleven twelve thirteen fourteen fifteen "
               "sixteen seventeen eighteen nineteen twenty thirty forty fifty sixty seventy eighty ninety hundred "
               "thousand million billion point and oh".split())
STOP = {"the", "and", "with", "from", "into", "first", "about", "after", "years", "orbit"}
beats = {}
for name in narrate.CHAPTERS:
    for b in json.loads((ROOT / "data" / f"{name}.json").read_text())["beats"]:
        beats[b["id"]] = b


def breaks(text):
    """For each spoken word, whether punctuation separates it from the word before."""
    out, pend = [], False
    for t in re.findall(r"[A-Za-z']+|[.,!?;:]", text.replace("-", " ")):
        if t in {".", ",", "!", "?", ";", ":"}:
            pend = True
        elif align.words(t):
            out += [pend] + [False] * (len(align.words(t)) - 1)
            pend = False
    return out


BRK = {}


def say(beat, i):
    k = f"{beat}/{i}"
    return arch[k].get("before", "") if k in arch else ov.get(k, narrate.spoken(beats[beat]["captions"][i]))


def first_number(v):
    v = re.sub(r"^[≈~<>]+", "", str(v)).strip()
    return re.split(r"\s*[–·]\s*|\s+to\s+", v)[0]


NUMB = NUMWORDS - {"and"}
SCALE = {"hundred", "thousand", "million", "billion"}


def joins(w, k):
    """Whether w[k] == "and" joins two parts of one number (only after hundred, thousand...)."""
    return w[k] == "and" and k > 0 and w[k - 1] in SCALE and k + 1 < len(w) and w[k + 1] in NUMB


def sp(x):
    return align.words(narrate.spoken(str(x)))


def number_forms(text):
    """A value like '110.6 m' or '≈1,440': spoken with its unit, then without."""
    m = re.match(r"^[≈~<>]?\s*([\d][\d.,]*)\s*(.*)$", str(text).strip())
    if not m:
        return []
    n, rest = m.group(1).rstrip(".,"), re.split(r"\s*[–·]\s*", m.group(2))[0].strip()
    rest = re.sub(r"^M\b", "million", re.sub(r"^B\+?(?=\s|$)", "billion", rest))
    scale = rest.split()[0] if rest.split() and rest.split()[0] in SCALE else ""
    forms = [sp(f"{n} {rest}") if rest else None, sp(f"{n} {scale}") if scale else None, sp(n)]
    return [w for w in forms if w]


def find(seq, cw):
    for k in range(len(cw) - len(seq) + 1):
        if cw[k:k + len(seq)] != seq:
            continue
        # a number must be whole: don't match "three" inside "forty-three" or "two thousand" in "two thousand and nine"
        brk = BRK.get(id(cw), [False] * len(cw))
        if seq[0] in NUMWORDS and k > 0 and not brk[k] and (cw[k - 1] in NUMB or k > 1 and joins(cw, k - 1)):
            continue
        e = k + len(seq)
        if seq[-1] in NUMWORDS and e < len(cw) and not brk[e] and (cw[e] in NUMB or joins(cw, e)):
            continue
        return k
    return -1


def whole_numbers(w):
    """Index spans of the complete numbers in a word list."""
    spans, k = [], 0
    while k < len(w):
        if w[k] in NUMB:
            e = k
            while e + 1 < len(w) and (w[e + 1] in NUMB or joins(w, e + 1)):
                e += 1
            spans.append((k, e))
            k = e + 1
        else:
            k += 1
    return spans


def cuts_number(w, a, b):
    return any(s < a <= e or s <= b < e for s, e in whole_numbers(w))


def content(seq):
    return any(x not in NUMWORDS and x not in STOP and len(x) >= 4 for x in seq)


def match(o, cw):
    # 1. the item's own value
    vals = []
    if "v" in o:
        vals.append([f for f in number_forms(f"{first_number(o['v'])} {o.get('u', '')}")])
    for k in ("svText", "slsText"):
        if k in o:
            vals.append(number_forms(o[k]))
    hits = []
    for forms in vals:
        for w in forms:
            if len(w) == 1 and len(w[0]) < 5:
                continue
            k = find(w, cw)
            if k >= 0:
                hits.append((k, " ".join(w)))
                break
    if hits:
        k, phrase = min(hits)
        return phrase, k
    # 2. its whole name; 3. its whole label
    names = [sp(o[k]) for k in ("b", "name", "n", "id") if isinstance(o.get(k), str)]
    if isinstance(o.get("y"), str) and re.fullmatch(r"\d{4}", o["y"]):
        names.append(sp(o["y"]))
    if "au" in o and o["au"] in PLANET and "id" not in o:
        names.append([PLANET[o["au"]]])
    labels = [sp(o[k]) for k in ("l", "label") if isinstance(o.get(k), str)]
    for w in names + [x for x in labels if len(x) >= 2 and content(x) or len(x) == 1 and len(x[0]) >= 6]:
        if w and (len(w) > 1 or len(w[0]) >= 3 and w[0] not in STOP):
            k = find(w, cw)
            if k >= 0:
                return " ".join(w), k
    # 4. a complete phrase from its description: two or more words, with a content word or a whole number
    for key in ("t",):
        if not isinstance(o.get(key), str):
            continue
        w = sp(o[key])
        for n in range(len(w), 1, -1):
            for a in range(len(w) - n + 1):
                seq = w[a:a + n]
                if (seq[0] in ("and", "of", "the", "a", "to", "by", "on", "in")
                        or seq[-1] in ("and", "of", "the", "a", "to", "on", "in", "at")):
                    continue
                if cuts_number(w, a, a + n - 1):
                    continue
                if not (content(seq) or all(x in NUMWORDS for x in seq[:-1])):
                    continue
                k = find(seq, cw)
                if k >= 0:
                    return " ".join(seq), k
    return None


plans = {}  # file -> list of (index of "at" in file order, new phrase)


def walk(o, beat, file, counter, path):
    if isinstance(o, dict):
        if "captions" in o and "id" in o:
            beat = o["id"]
        at = o.get("at")
        if isinstance(at, list) and (len(at) < 2 or isinstance(at[1], (int, float))):
            # count only the pins the rewrite regex matches (numeric ones), so the indices line up
            n = counter[0]
            counter[0] += 1
            if beat:
                text = say(beat, at[0])
                cw = align.words(text)
                BRK[id(cw)] = breaks(text)
                assert len(BRK[id(cw)]) == len(cw), (beat, at[0])
                m = match(o, cw)
                old = at[1] if len(at) > 1 else 0
                desc = " · ".join(str(o[k]) for k in ("v", "u", "l", "b", "name", "n", "label", "t", "au") if k in o)[:60]
                if m:
                    phrase, k = m
                    est = ""
                    if WORDS and f"{beat}/{at[0]}" in WORDS:
                        ws = WORDS[f"{beat}/{at[0]}"]["words"]
                        est = f" word@{ws[k][1]}ms"
                    print(f"PIN  {beat}/{at[0]} {old:>5} -> {phrase!r} (w{k}/{len(cw)}{est}) | {desc}")
                    plans.setdefault(file, []).append((n, phrase))
                else:
                    print(f"KEEP {beat}/{at[0]} {old:>5} | {desc}")
        for k, v in o.items():
            walk(v, LISTS.get(k, beat) if k in LISTS else beat, file, counter, path + "." + k)
    elif isinstance(o, list):
        for v in o:
            walk(v, beat, file, counter, path)


for name in narrate.CHAPTERS:
    f = ROOT / "data" / f"{name}.json"
    walk(json.loads(f.read_text()), None, f, [0], name)
if APPLY:
    for f, edits in plans.items():
        text = f.read_text()
        want = dict(edits)
        count = [0]

        def sub(m):
            n = count[0]
            count[0] += 1
            return f'"at": [{m.group(1)}, {json.dumps(want[n])}]' if n in want else m.group(0)
        text = re.sub(r'"at":\s*\[\s*(\d+)\s*(?:,\s*-?\d+\s*)?\]', sub, text)
        f.write_text(text)
        print(f"rewrote {sum(1 for _ in edits)} pins in {f.name}")
