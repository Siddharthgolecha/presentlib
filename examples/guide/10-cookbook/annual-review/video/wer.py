"""Cut each clip into its sentences (from words.json) and compare Whistle's transcript with the script.

  1. python video/wer.py cut      (chatterbox environment)  writes <work>/stt/*.wav and list.txt
  2. python scripts/video/stt.py --keywords video/keywords.txt --list <work>/stt/list.txt > <work>/stt/out.tsv
                                  (an environment with Whistle, the needle package)
  3. python video/wer.py score    (chatterbox environment)  overall word error rate, and each
                                  sentence above 8%

<work> is the work folder described in paths.py. Dollar words are left out of the comparison, because
the script says "dollars" only on a slide's first amount."""
import json, re, sys
from pathlib import Path
import numpy as np
from scipy.io import wavfile
import paths  # noqa: E402
import align, narrate
from script import SCRIPT, spoken, tokens
HERE = paths.HERE
D = paths.STT
D.mkdir(parents=True, exist_ok=True)
words = json.loads((HERE / "words.json").read_text())
clips = json.loads((HERE / "clips.json").read_text())


def sentence_windows(name):
    i, out = 0, []
    for s in narrate.sentences(clips[name]["spoken"]):
        n = len(align.words(s))
        w = words[name][i:i + n]
        out.append((s, w[0][1], w[-1][2]))
        i += n
    return out


DROP = {"dollars", "dollar"}


def clean(ws):
    return [w for w in ws if w not in DROP]


def norm(text):
    t = re.sub(r"(?i)per cent", "percent", text).replace("%", "% ").replace("$", " ")
    t = re.sub(r"(?i)\bi ?phone", "iphone", t)
    t = re.sub(r"(\d),(\d{3})", r"\1\2", t)
    out = []
    for tok in t.split():
        core = re.sub(r"^[^\w$]+|[^\w%¢]+$", "", tok)
        try:
            out.append(spoken(core) if re.search(r"\d", core) else core)
        except SystemExit:
            out.append(core)
    return align.words(" ".join(out))


def wer(ref, hyp):
    d = list(range(len(hyp) + 1))
    for i, r in enumerate(ref, 1):
        prev, d[0] = d[0], i
        for j, h in enumerate(hyp, 1):
            prev, d[j] = d[j], min(d[j] + 1, d[j - 1] + 1, prev + (r != h))
    return d[-1] / max(1, len(ref))


if sys.argv[1] == "cut":
    paths = []
    for name in clips:
        rate, y = wavfile.read(paths.CLIPS / f"{name}.wav")
        for k, (s, a, b) in enumerate(sentence_windows(name)):
            p = D / f"{name}-{k}.wav"
            wavfile.write(p, rate, y[max(0, int((a - 150) * rate / 1000)):int((b + 250) * rate / 1000)])
            paths.append(str(p))
    (D / "list.txt").write_text("\n".join(paths))
    print(len(paths), "sentences")
else:
    got = dict(l.split("\t", 1) for l in (D / "out.tsv").read_text().splitlines() if "\t" in l)
    bad, tot_e, tot_n = [], 0, 0
    for name in clips:
        for k, (s, a, b) in enumerate(sentence_windows(name)):
            hyp = got.get(str(D / f"{name}-{k}.wav"), "")
            ref, h = clean(align.words(s)), clean(norm(hyp))
            e = wer(ref, h)
            tot_e += e * len(ref); tot_n += len(ref)
            if e > 0.08:
                bad.append(f"{name}-{k} WER {e:.0%}\n   said: {s}\n   heard: {hyp}")
    print(f"overall WER {tot_e / tot_n:.1%} over {tot_n} words")
    print("\n".join(bad))
