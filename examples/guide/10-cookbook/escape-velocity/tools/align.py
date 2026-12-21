"""Find when each narrated word is spoken, so a reveal can land on the word it illustrates.

tools/narrate.py knows what each clip says but not when inside the clip each word falls. This
script force-aligns every clip in audio/narration.json against its own spoken text and writes
audio/words.json: for each caption, its words in spoken form with their start and end in ms
from the start of the clip. film.js's said(beat, i, "phrase") returns the moment a phrase
starts in caption i, and a data item can pin its reveal with "at": [i, "phrase"]. When a line
is re-narrated, re-running this script moves its reveals with the voice.

  python tools/align.py            # align the clips that changed
  python tools/align.py --force    # align every clip

Needs: pip install torch torchaudio numpy scipy (narrate.py's environment has them). The first
run downloads torchaudio's WAV2VEC2_ASR_BASE_960H English model, about 360 MB. It runs on the
CPU in about a minute for the whole film. The archival recordings aren't aligned: only the
narrator's words in a clip are. Words the aligner is unsure of are listed at the end, because a
garbled take is often the reason; listen to those lines.
"""
from __future__ import annotations

import argparse
import hashlib
import json
import re
import sys
import unicodedata
from pathlib import Path

import numpy as np
from scipy.io import wavfile
from scipy.signal import resample_poly

ROOT = Path(__file__).resolve().parent.parent
MODEL = "torchaudio WAV2VEC2_ASR_BASE_960H"
UNSURE = 0.2  # a word of four letters or more whose letters average below this probability is reported


def words(text: str) -> list[str]:
    """Spoken text as the words film.js matches: lower case, letters and apostrophes only.
    Hyphens and other punctuation split words, as they do in film.js's said()."""
    ascii_ = unicodedata.normalize("NFKD", text).encode("ascii", "ignore").decode()
    return [w.strip("'") for w in re.findall(r"[a-z']+", ascii_.lower()) if w.strip("'")]


def align(model, labels: list[str], y: np.ndarray, rate: int, said: list[str]):
    import torch
    import torchaudio.functional as F

    index = {c: k for k, c in enumerate(labels)}
    y16 = resample_poly(y, 16000, rate) if rate != 16000 else y
    with torch.inference_mode():
        emission, _ = model(torch.from_numpy(y16.astype(np.float32))[None])
        emission = torch.log_softmax(emission, dim=-1)
    # Characters with a word separator between words; the separator absorbs inter-word frames.
    tokens, owner = [], []
    for n, w in enumerate(said):
        if n:
            tokens.append(index["|"])
            owner.append(-1)
        for c in w.upper():
            tokens.append(index[c])
            owner.append(n)
    path, scores = F.forced_align(emission, torch.tensor([tokens], dtype=torch.int32), blank=0)
    spans = F.merge_tokens(path[0], scores[0].exp())
    sec_per_frame = len(y16) / 16000 / emission.shape[1]
    first, last, probs = {}, {}, {}
    for span, n in zip(spans, owner):
        if n < 0:
            continue
        first.setdefault(n, span.start)
        last[n] = span.end
        probs.setdefault(n, []).append(span.score)
    out = []
    for n, w in enumerate(said):
        out.append([w, round(first[n] * sec_per_frame * 1000), round(last[n] * sec_per_frame * 1000),
                    float(np.mean(probs[n]))])
    return out


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    ap.add_argument("--force", action="store_true", help="align every clip")
    args = ap.parse_args()

    narration = json.loads((ROOT / "audio" / "narration.json").read_text())
    if narration.get("incomplete"):
        print("audio/narration.json is incomplete; finish tools/narrate.py first", file=sys.stderr)
        return 2
    out_path = ROOT / "audio" / "words.json"
    old = json.loads(out_path.read_text()).get("clips", {}) if out_path.exists() else {}
    model = labels = None
    clips, unsure = {}, []
    for key, clip in narration["clips"].items():
        said = words(clip.get("spoken", ""))
        if not said:  # an archival clip with no narrator: nothing to align
            continue
        wav_path = ROOT / "audio" / "narration" / (key.replace("/", "-") + ".wav")
        source = hashlib.sha256(wav_path.read_bytes() + clip["spoken"].encode()).hexdigest()[:16]
        if not args.force and old.get(key, {}).get("source") == source:
            clips[key] = old[key]
            continue
        if model is None:
            import torch
            import torchaudio

            torch.set_num_threads(4)
            bundle = torchaudio.pipelines.WAV2VEC2_ASR_BASE_960H
            model, labels = bundle.get_model().eval(), list(bundle.get_labels())
        rate, y = wavfile.read(wav_path)
        y = y.astype(np.float64) / 32768.0
        if "quoteAt" in clip:  # only the narrator's words, before the NASA recording
            y = y[: round(clip["quoteAt"] * rate / 1000)]
        timed = align(model, labels, y, rate, said)
        # short words (and, of, a) are often swallowed in fluent speech; they say little about the take
        unsure += [f"{key}: \"{w}\" at {a / 1000:.2f} s ({p:.2f})" for w, a, _, p in timed if p < UNSURE and len(w) >= 4]
        clips[key] = {"source": source, "words": [[w, a, b] for w, a, b, _ in timed]}
        print(f"{key}: {len(timed)} words")

    body = ",\n".join(f"  {json.dumps(k)}: {json.dumps(v, separators=(',', ':'))}" for k, v in clips.items())
    out_path.write_text("{\n \"about\": \"When each narrated word starts and ends, in ms from the start of its "
                        "caption's clip. Written by tools/align.py; film.js's said() reads it.\",\n"
                        f" \"model\": {json.dumps(MODEL)},\n \"clips\": {{\n{body}\n }}\n}}\n")
    print(f"{len(clips)} clips -> {out_path.relative_to(ROOT)}")
    if unsure:
        print("the aligner is unsure of these words; listen to the lines:\n  " + "\n  ".join(unsure))
    return 0


if __name__ == "__main__":
    sys.exit(main())
